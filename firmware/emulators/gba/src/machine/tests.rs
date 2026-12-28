/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;

use super::*;

#[test]
fn arc_tangents_match_the_directions() {
    for (x, y, angle) in [(1, 0, 0), (0, 5, 0x4000), (-3, 0, 0x8000), (0, -9, 0xc000)] {
        assert_eq!(arc_tan2(x, y), angle);
    }
    // 45 degrees apart, the eighths of a turn; and in between.
    for (x, y) in [(100i32, 100i32), (-100, 100), (-100, -100), (100, -100), (32767, 1), (-32768, -32768), (30, -70), (-7, 250)] {
        let exact = f64::from(y).atan2(f64::from(x)) / core::f64::consts::TAU * 65536.0;
        let error = f64::from(arc_tan2(x, y).wrapping_sub(exact.round() as i32 as u16) as i16);
        assert!(error.abs() < 16.0, "{x} {y}: {error}");
    }
}

/// The shortcut for a copy between addresses without memory takes the
/// time that the copy does, which a burst's end still goes through.
#[test]
fn copies_to_nowhere_only_take_time() {
    for (source, words) in [(0xeb01_1afc, 0x30), (0xeb01_ff40, 0x30), (0xeb01_ff40, 0x38), (0x4600_0000, 8)] {
        for (number, width) in [(0x0c, 4), (0x0b, 2)] {
            let mut machine = GameBoyAdvance::new([0u32; 0xc0 / 4], Boot::Cartridge).unwrap();
            let bus = &mut machine.cpu.bus;
            let mut registers = [0; 15];
            registers[..3].copy_from_slice(&[source, 0x46c0_56c0, words]);
            let (ticks, effects) = (bus.ticks, bus.effects);
            assert!(bus.firmware_call(number, &mut registers));
            let mut expected = 1; // the call itself
            for index in 0..words {
                let access = if index == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
                expected += bus.bus_cycles(source + index * width, access, width == 4)
                    + bus.bus_cycles(0x46c0_56c0 + index * width, access, width == 4);
            }
            assert_eq!((bus.ticks - ticks, bus.effects - effects), (expected, words), "{source:x} {words} {width}");
        }
    }
}

/// Timer interrupts taken in 200,000 cycles, half of them in one BIOS call.
fn interrupts_in_a_long_call(linked: bool) -> u32 {
    let mut rom = [0; 0x100 / 4];
    rom[..2].copy_from_slice(&[
        0xef0b_0000, // svc CpuSet
        0xeaff_fffe, // b .
    ]);
    rom[0x20 / 4..][..6].copy_from_slice(&[
        0xe3a0_0301, // mov r0, #0x04000000
        0xe3a0_1008, // mov r1, #8
        0xe280_2c02, // add r2, r0, #0x200
        0xe1c2_10b2, // strh r1, [r2, #2]
        0xe288_8001, // add r8, r8, #1
        0xe12f_ff1e, // bx lr
    ]);
    let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
    let bus = &mut machine.cpu.bus;
    bus.write_32(0x0300_7ffc, GAMEPAK + 0x20);
    bus.write_32(0x0400_0100, 0x00c0_0000 | (0x1_0000 - 1000));
    bus.write_16(0x0400_0200, 8);
    bus.write_16(0x0400_0208, 1);
    machine.cpu.cpsr.set(0x5f);
    machine.cpu.gpr[..3].copy_from_slice(&[0x0200_0000, 0x0200_0000, 0x0500_4000]);
    machine.cpu.pc = GAMEPAK;
    machine.cpu.reload_pipeline32();
    machine.connect_link(linked.then_some(false));
    machine.cpu.bus.serial.limit = u64::MAX;
    let end = machine.cycles() + 200_000;
    while machine.cycles() < end {
        machine.run((end - machine.cycles()) as u32);
        while machine.take_link_message().is_some() {}
    }
    assert_eq!(machine.cpu.bus.stall, 0);
    machine.cpu.gpr[8]
}

#[test]
fn a_linked_game_takes_interrupts_in_a_long_call() {
    assert!((190..=200).contains(&interrupts_in_a_long_call(true)));
    assert!(interrupts_in_a_long_call(false) < 120);
}

#[test]
fn runs_unpack_to_both_kinds_of_memory() {
    let mut machine = GameBoyAdvance::new([0u32; 0xc0 / 4], Boot::Cartridge).unwrap();
    let bus = &mut machine.cpu.bus;
    // 9 bytes: five times 7, then 1, 2, 3, 4.
    for (i, byte) in [0x30, 9, 0, 0, 0x82, 7, 3, 1, 2, 3, 4].into_iter().enumerate() {
        bus.write_8(0x0200_0000 + i as u32, byte);
    }
    for (number, to) in [(0x14, 0x0200_1000), (0x15, 0x0600_0000)] {
        let mut registers = [0; 15];
        registers[..2].copy_from_slice(&[0x0200_0000, to]);
        assert!(bus.firmware_call(number, &mut registers));
        let bytes: std::vec::Vec<u8> = (0..9).map(|i| bus.load_8(to + i, MemoryAccess::Seq)).collect();
        assert_eq!(bytes, [7, 7, 7, 7, 7, 1, 2, 3, 4]);
    }
}

#[test]
fn pending_irq_stops_the_batch_when_cpsr_unmasks_it() {
    let mut rom = [0; 0xc0 / 4];
    rom[..3].copy_from_slice(&[
        0xe1a0_0000, // mov r0, r0
        0xe321_f05f, // msr cpsr_c, #0x5f
        0xe3a0_0055, // mov r0, #0x55
    ]);
    let mut bios = Box::new([0; BIOS_SIZE]);
    bios[0x18..0x1c].copy_from_slice(&0xeaff_fffeu32.to_le_bytes());
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(bios)).unwrap();
    machine.cpu.cpsr.set(0xdf);
    machine.cpu.pc = GAMEPAK;
    machine.cpu.reload_pipeline32();
    machine.cpu.bus.enabled_irq = 1;
    machine.cpu.bus.irq_flags = 1;
    machine.cpu.bus.irq_master = true;

    machine.run(100);

    assert_eq!(machine.cpu.get_next_pc(), 0x18);
    assert_eq!(
        machine.cpu.gpr[0], 0,
        "the IRQ must precede the next guest instruction"
    );
}

#[cfg(feature = "jit")]
#[test]
fn translated_cartridge_loads_follow_cache_eviction() {
    use crate::packed::{PAGE, PREFIX, SLOTS, Tail};
    let mut rom = alloc::vec![0; PREFIX + PAGE * (SLOTS + 1)];
    // ldr r1,[r0]; ldrb r2,[r0,#1]; ldrh r3,[r0,#2]; b start
    for (i, op) in [0xe590_1000u32, 0xe5d0_2001, 0xe1d0_30b2, 0xeaff_fffb].into_iter().enumerate() {
        rom[4 * i..4 * i + 4].copy_from_slice(&op.to_le_bytes());
    }
    let mut tail = Tail::new(&rom[..PREFIX]).unwrap();
    let mut scratch = alloc::vec![0; Tail::scratch_size()];
    for i in 0..=SLOTS {
        let pos = PREFIX + i * PAGE;
        rom[pos + PAGE - 4..pos + PAGE].copy_from_slice(&(0x1234_5678u32 + i as u32 * 0x10101).to_le_bytes());
        tail.push(&rom[pos - 16..pos + PAGE], &mut scratch).unwrap();
    }
    let mut jit = GameBoyAdvance::new(rom_words(&rom[..PREFIX]), Boot::Cartridge).unwrap();
    jit.attach_tail(tail);
    jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
    jit.set_jit_exact(true);
    let mut reference = GameBoyAdvance::new(rom_words(&rom), Boot::Cartridge).unwrap();
    for i in (0..=SLOTS).chain([0, SLOTS]) {
        let addr = GAMEPAK + (PREFIX + (i + 1) * PAGE - 4) as u32;
        for machine in [&mut jit, &mut reference] {
            machine.cpu.gpr[0] = addr;
            machine.run(4096);
        }
        assert_eq!(jit.cycles(), reference.cycles());
        assert_eq!(jit.registers(), reference.registers());
        assert_eq!(jit.registers()[1], 0x1234_5678 + i as u32 * 0x10101);
    }
    assert!(jit.work().interpreted < reference.work().interpreted / 2);
}

/// Code on the stack (Pokemon's flash routines) must not send every
/// push to the interpreter, but a push over that code must be seen.
#[cfg(feature = "jit")]
#[test]
fn pushes_beside_translated_code_stay_translated() {
    const CODE: u32 = 0x0300_7e40;
    const CODE_WORD: u32 = 0x4738_3501; // add r5, #1; bx r7
    let mut rom = [0; 0x100 / 4];
    rom[0] = 0xbc0f_b40f; // push {r0-r3}; pop {r0-r3}
    rom[1] = 0x4730_3401; // add r4, #1; bx r6
    rom[2] = 0xe7fa; // b 0
    let make = |sp| {
        let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
        let cpu = &mut machine.cpu;
        cpu.cpsr.set(0x3f);
        cpu.gpr = [0; 15];
        cpu.gpr[2] = CODE_WORD;
        cpu.gpr[6] = CODE | 1;
        cpu.gpr[7] = GAMEPAK + 9;
        cpu.gpr[13] = sp;
        cpu.pc = GAMEPAK;
        cpu.reload_pipeline16();
        cpu.bus.ticks = 0;
        cpu.bus.iwram.write_32(CODE, CODE_WORD);
        machine
    };
    // Below the code, across two bitmap words, right under it, over it.
    for (sp, over) in [(CODE - 0x20, false), (CODE - 0x38, false), (CODE, false), (CODE + 8, true)] {
        let (mut jit, mut interpreter) = (make(sp), make(sp));
        jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
        jit.set_jit_exact(true);
        for _ in 0..200 {
            jit.run(501);
            interpreter.run(501);
            assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "sp {sp:#x}");
        }
        assert!(jit.registers()[5] > 1000);
        let share = jit.work().interpreted as f32 / interpreter.work().interpreted as f32;
        assert!(if over { share > 0.1 } else { share < 0.01 }, "sp {sp:#x}: {share}");
    }
}

/// Code patched back and forth: each version is translated once, and
/// removing one block leaves the marks of the next in the same word.
#[cfg(feature = "jit")]
#[test]
fn patched_code_runs_as_written() {
    const CODE: u32 = 0x0300_1000;
    let mut rom = [0; 0x100 / 4];
    rom[0] = 0x4740_4730; // bx r6; bx r8
    rom[1] = 0xe7fc; // b 0
    let make = || {
        let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
        let cpu = &mut machine.cpu;
        cpu.cpsr.set(0x3f);
        cpu.gpr = [0; 15];
        cpu.gpr[6] = CODE | 1; // add r4, #1; add r4, #0; bx r7
        cpu.gpr[7] = GAMEPAK + 3;
        cpu.gpr[8] = (CODE + 6) | 1; // add r5, #1; bx r9
        cpu.gpr[9] = GAMEPAK + 5;
        cpu.pc = GAMEPAK;
        cpu.reload_pipeline16();
        cpu.bus.ticks = 0;
        cpu.bus.iwram.write_32(CODE, 0x3400_3401);
        cpu.bus.iwram.write_32(CODE + 4, 0x3501_4738);
        cpu.bus.iwram.write_32(CODE + 8, 0x4748);
        machine
    };
    let (mut jit, mut interpreter) = (make(), make());
    jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
    jit.set_jit_exact(true);
    // Removing the first block leaves the shared word marked.
    let mut runtime = jit.jit.take().unwrap();
    for key in [CODE | 1, (CODE + 6) | 1] {
        assert!(jit.jit_block(&mut runtime, key).is_some());
    }
    let code = &mut jit.cpu.bus.code;
    runtime.invalidate(core::slice::from_ref(&(CODE..CODE + 4)), &mut code.iw, &mut code.ew);
    let word = (CODE & 0x7fff) / 4;
    assert_eq!(code.iw[word as usize / 32] >> (word % 32) & 7, 0b110);
    jit.jit = Some(runtime);
    for step in 0..400u32 {
        for machine in [&mut jit, &mut interpreter] {
            machine.run(501);
            // The first block's own word when it has run, and the shared
            // word before it runs again.
            for (pc, addr, value) in [
                (GAMEPAK + 2, CODE, 0x3400_3401 + step % 2),
                (GAMEPAK + 4, CODE + 4, 0x3501_4738 + ((step % 3) << 16)),
            ] {
                while machine.cpu_status().pc != pc {
                    machine.run(1);
                }
                machine.cpu.bus.store_32(addr, value, MemoryAccess::Seq);
            }
        }
        assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "step {step}");
    }
    let stats = jit.jit_stats().unwrap();
    assert!(stats.blocks < 60 && stats.revived > 300, "{stats:?}");
}

#[test]
fn reads_past_the_cartridge_are_not_zero() {
    let mut machine = GameBoyAdvance::new(alloc::vec![0u32; 64], Boot::Cartridge).unwrap();
    let bus = &mut machine.cpu.bus;
    assert_eq!(bus.read_32(0xeaff_fffc), OPEN_BUS);
    assert_eq!(bus.read_16(0xeaff_fffe), 0x46c0);
    assert_eq!((bus.read_8(0xeaff_fffe), bus.read_8(0xeaff_ffff)), (0xc0, 0x46));
}

/// BIOS calls that only copy or compute run without leaving translated
/// code, with the same state and time as stepping through them.
#[cfg(feature = "jit")]
#[test]
fn bios_calls_stay_translated() {
    // add r4, #1; r0-r2 = r5-r7; bl 0x20; mov r3, r4; b 0
    let mut rom = [0; 0x100 / 4];
    rom[..4].copy_from_slice(&[0x1c28_3401, 0x1c3a_1c31, 0xf80a_f000, 0xe7f7_1c23]);
    for (call, r6, r7) in [(0x0bu32, 0x0200_0100, 16), (0x0c, 0x0600_0000, 8), (0x0b, 0x0300_0000, 1 << 24 | 40), (0x06, 7, 0)] {
        rom[8] = 0x4770_df00 | call; // svc call; bx lr
        let make = || {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            let cpu = &mut machine.cpu;
            cpu.cpsr.set(0x3f);
            cpu.gpr = [0; 15];
            (cpu.gpr[5], cpu.gpr[6], cpu.gpr[7]) = (GAMEPAK, r6, r7);
            cpu.pc = GAMEPAK;
            cpu.reload_pipeline16();
            cpu.bus.ticks = 0;
            machine
        };
        let (mut jit, mut interpreter) = (make(), make());
        jit.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
        jit.set_jit_exact(true);
        for _ in 0..200 {
            jit.run(5003);
            interpreter.run(5003);
            assert_eq!((jit.cycles(), jit.registers()), (interpreter.cycles(), interpreter.registers()), "call {call:#x}");
        }
        assert!(jit.registers()[4] > 1000);
        assert_eq!(jit.work().bios_calls, interpreter.work().bios_calls);
        let share = jit.work().interpreted as f32 / interpreter.work().interpreted as f32;
        assert!(share < 0.05, "call {call:#x}: {share}");
    }
}

/// VBlankIntrWait lets the handlers of other interrupts run when they are
/// due, and waits on after them.
#[test]
fn a_wait_for_vblank_runs_other_handlers_on_time() {
    let mut rom = [0; 0x100 / 4];
    rom[0] = 0x3401_df05; // swi 5; add r4, #1
    rom[1] = 0x46c0_e7fc; // b 0
    rom[0x80 / 4..0x80 / 4 + 6].copy_from_slice(&[
        0xe285_5001, // add r5, r5, #1
        0xe1d0_60b6, // ldrh r6, [r0, #6]
        0xe280_0c02, // add r0, r0, #0x200
        0xe1d0_10b2, // ldrh r1, [r0, #2]
        0xe1c0_10b2, // strh r1, [r0, #2]
        0xe12f_ff1e, // bx lr
    ]);
    let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
    let cpu = &mut machine.cpu;
    cpu.cpsr.set(0x3f);
    cpu.banks.gpr_banked_r13[CpuMode::Irq.bank_index()] = 0x0300_7fa0;
    cpu.gpr = [0; 15];
    cpu.gpr[13] = 0x0300_7f00;
    cpu.pc = GAMEPAK;
    cpu.reload_pipeline16();
    cpu.bus.ticks = 0;
    cpu.bus.iwram.write_32(0x0300_7ffc, GAMEPAK + 0x80);
    cpu.bus.video.dispstat.write(80 << 8 | 1 << 5 | 1 << 3); // VCount 80 and VBlank
    cpu.bus.enabled_irq = 5;
    for frame in 0..3 {
        while machine.cpu.bus.video.regs.vcount != 90 {
            machine.run(1000);
        }
        let r = machine.registers();
        assert_eq!((r[4], r[5], r[6]), (frame, 2 * frame + 1, 80));
        while machine.cpu.bus.video.regs.vcount != 170 {
            machine.run(1000);
        }
        let r = machine.registers();
        assert_eq!((r[4], r[5], r[6]), (frame + 1, 2 * frame + 2, 160));
    }
}

/// Without a BIOS image the interrupt stub runs in one go: the same
/// state at every cycle count as stepping through the same code.
#[test]
fn native_irq_stub_matches_its_instructions() {
    let mut bios = Box::new([0; BIOS_SIZE]);
    for (addr, byte) in bios.iter_mut().enumerate() {
        *byte = firmware_irq_byte(addr as u32);
    }
    // Counts in r4 (Thumb); an HBlank interrupt handler counts in r5.
    let mut rom = [0; 0x100 / 4];
    rom[0] = 0x3401_3401; // add r4, #1 (twice)
    rom[1] = 0xe7fc_3401; // add r4, #1; b 0
    rom[0x80 / 4..0x80 / 4 + 5].copy_from_slice(&[
        0xe285_5001, // add r5, r5, #1
        0xe280_0c02, // add r0, r0, #0x200
        0xe3a0_1002, // mov r1, #2
        0xe1c0_10b2, // strh r1, [r0, #2]
        0xe12f_ff1e, // bx lr
    ]);
    let make = |boot| {
        let mut machine = GameBoyAdvance::new(rom, boot).unwrap();
        let cpu = &mut machine.cpu;
        cpu.cpsr.set(0x3f);
        cpu.banks.gpr_banked_r13[CpuMode::Irq.bank_index()] = 0x0300_7fa0;
        cpu.gpr = [0; 15];
        cpu.gpr[13] = 0x0300_7f00;
        cpu.pc = GAMEPAK;
        cpu.reload_pipeline16();
        cpu.bus.ticks = 0;
        cpu.bus.iwram.write_32(0x0300_7ffc, GAMEPAK + 0x80);
        cpu.bus.video.dispstat.write(1 << 4);
        cpu.bus.enabled_irq = 2;
        cpu.bus.irq_master = true;
        machine
    };
    let (mut native, mut stepped) = (make(Boot::Cartridge), make(Boot::Bios(bios)));
    for slice in 0..20_000 {
        let budget = 1 + slice * 7 % 97;
        assert!(native.run(budget) == stepped.run(budget));
        let state = |machine: &GameBoyAdvance<_>| {
            let cpu = &machine.cpu;
            (machine.cycles(), cpu.gpr, cpu.pc, cpu.cpsr.get(), cpu.spsr.get(), cpu.bus.effects)
        };
        assert_eq!(state(&native), state(&stepped), "slice {slice}");
        assert_eq!(native.cpu.next_fetch_access() as u8, stepped.cpu.next_fetch_access() as u8);
    }
    assert!(native.cpu.gpr[5] > 500);
    assert!(native.work().interpreted < stepped.work().interpreted);
}

#[test]
fn dma_runs_in_bulk_as_a_unit_at_a_time() {
    let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
    let bus = &mut machine.cpu.bus;
    const UNITS: u32 = 3000;
    for i in 0..UNITS {
        bus.iwram.write_16(0x0300_0000 + 2 * i, i as u16 ^ 0x5a5a);
    }
    bus.sync_clock();
    let start = bus.now();
    // DMA 3: halfwords from the end of the table backwards into VRAM,
    // now, with an interrupt at the end.
    bus.write_io(0x0400_00d4, (2 * (UNITS - 1)) as u16);
    bus.write_io(0x0400_00d6, 0x0300);
    bus.write_io(0x0400_00d8, 0);
    bus.write_io(0x0400_00da, 0x0600);
    bus.write_io(0x0400_00dc, UNITS as u16);
    bus.write_io(0x0400_00de, 0x8000 | 0x4000 | 0x80);
    while bus.dma_step() {}
    for i in 0..UNITS {
        assert_eq!(bus.video.renderer.vram.read_16(2 * i), (UNITS - 1 - i) as u16 ^ 0x5a5a, "unit {i}");
    }
    // The first unit is non-sequential (2 extra cycles); each reads
    // IWRAM and writes VRAM in a cycle apiece.
    assert_eq!(bus.now() - start, 2 + 2 * u64::from(UNITS));
    assert_eq!(bus.work.dma_units, UNITS);
    assert_eq!(bus.dma_latch, 0x5a5a_5a5a);
    assert_ne!(bus.irq_flags & 1 << 11, 0);
    assert_eq!(bus.dma_active, 0);

    // A fill: words from a fixed source over the whole of VRAM below its
    // mirror (0x6000 units, in runs up to each event).
    bus.iwram.write_32(0x0300_7000, 0x1234_abcd);
    bus.sync_clock();
    let start = bus.now();
    bus.write_io(0x0400_00d4, 0x7000);
    bus.write_io(0x0400_00d6, 0x0300);
    bus.write_io(0x0400_00d8, 0);
    bus.write_io(0x0400_00da, 0x0600);
    bus.write_io(0x0400_00dc, 0x6000);
    bus.write_io(0x0400_00de, 0x8000 | 0x400 | 0x100);
    while bus.dma_step() {}
    for offset in (0..0x1_8000).step_by(4) {
        assert_eq!(bus.video.renderer.vram.read_32(offset), 0x1234_abcd, "offset {offset:#x}");
    }
    // A word: one cycle from IWRAM, two into VRAM (16-bit bus).
    assert_eq!(bus.now() - start, 2 + 3 * 0x6000);
    assert_eq!(bus.work.dma_units, UNITS + 0x6000);
}

/// From the cartridge, across a 128 KiB boundary: the same bytes and
/// time as the units add up to, and no unit starts after an event.
#[test]
fn dma_from_rom_runs_in_bulk() {
    const FIRST: u32 = 0x1_f000;
    let mut rom = alloc::vec![0u32; 0x4_0000 / 4];
    for (i, word) in rom.iter_mut().enumerate() {
        *word = (i as u32).wrapping_mul(0x9e37_79b1);
    }
    for (word, destination) in [(true, 0x0600_0000u32), (false, 0x0600_0000), (true, 0x0200_0000), (false, 0x0300_0000)] {
        let mut machine = GameBoyAdvance::new(rom.clone(), Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
        let bus = &mut machine.cpu.bus;
        let (width, units) = if word { (4, 0x800) } else { (2, 0x1000) };
        let mut expected = 2;
        for i in 0..units {
            let access = if i == 0 { MemoryAccess::NonSeq } else { MemoryAccess::Seq };
            expected += bus.bus_cycles(GAMEPAK + FIRST + i * width, access, word)
                + bus.bus_cycles(destination + i * width, access, word);
        }
        bus.sync_clock();
        let start = bus.now();
        bus.write_io(0x0400_00d4, FIRST as u16);
        bus.write_io(0x0400_00d6, ((GAMEPAK + FIRST) >> 16) as u16);
        bus.write_io(0x0400_00d8, destination as u16);
        bus.write_io(0x0400_00da, (destination >> 16) as u16);
        bus.write_io(0x0400_00dc, units as u16);
        bus.write_io(0x0400_00de, 0x8000 | if word { 0x400 } else { 0 });
        let mut steps = 0;
        loop {
            let due = bus.next_event();
            if !bus.dma_step() {
                break;
            }
            assert!(bus.now() < due + 16, "a unit started after the event");
            bus.advance_timing();
            steps += 1;
        }
        assert!(steps < units / 8, "{steps} steps");
        assert_eq!(bus.now() - start, u64::from(expected));
        for i in 0..units * width / 4 {
            let at = destination + 4 * i;
            let value = bus.read_32(at);
            assert_eq!(value, rom[((FIRST + 4 * i) / 4) as usize], "{at:x}");
        }
    }
}

#[test]
fn quiet_sound_timer_overflows_wait_for_the_refill_request() {
    let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
    let bus = &mut machine.cpu.bus;
    bus.write_io(0x0400_0084, 0x80); // sound on
    bus.write_io(0x0400_0082, 0x0300); // FIFO A on both sides; both on timer 0
    bus.write_io(0x0400_00c0, 0x00a0); // DMA 1 refills A; nothing refills B
    bus.write_io(0x0400_00c2, 0x0400);
    bus.write_io(0x0400_00c6, 0xb600);
    for word in 0..8 {
        bus.write_io(0x0400_00a0, word);
        bus.write_io(0x0400_00a2, word);
    }
    bus.write_io(0x0400_0100, 0xff00); // an overflow every 256 cycles
    bus.write_io(0x0400_0102, 0x80);
    bus.sync_clock();
    let start = bus.timers_at;
    // 32 bytes: the 16th overflow leaves 16 and asks for more.
    assert_eq!((bus.next_overflow, bus.next_timer), (start + 256, start + 16 * 256));

    bus.cycles = start + 3 * 256 + 10;
    assert_eq!(bus.read_io(0x0400_0100), 0xff0a);
    assert_eq!(bus.audio.quiet_overflows(0, 1), 32 - 3 - 17);
    assert_eq!(bus.next_overflow, start + 4 * 256);

    // A sixth word in the FIFO puts the request further off.
    bus.write_io(0x0400_00a0, 0);
    assert_eq!(bus.next_timer, start + 18 * 256);
}

#[test]
fn a_counted_timer_is_an_event_when_the_counting_one_overflows() {
    let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
    let bus = &mut machine.cpu.bus;
    bus.write_io(0x0400_0104, 0xfffb); // timer 1: every 5 overflows of timer 0
    bus.write_io(0x0400_0106, 0xc4);
    bus.write_io(0x0400_0100, 0xff00); // an overflow every 256 cycles
    bus.write_io(0x0400_0102, 0x80);
    let start = bus.timers_at;
    assert_eq!((bus.next_overflow, bus.next_timer), (start + 256, start + 5 * 256));

    // Reads in between see the overflows that are not events.
    bus.cycles = start + 3 * 256 + 10;
    assert_eq!((bus.read_io(0x0400_0104), bus.irq_flags), (0xfffe, 0));
    assert_eq!(bus.next_timer, start + 5 * 256);
    bus.cycles = start + 5 * 256;
    bus.advance_timing();
    assert_eq!((bus.read_io(0x0400_0104), bus.irq_flags), (0xfffb, 1 << 4));
    assert_eq!(bus.next_timer, start + 10 * 256);
}

#[test]
fn put_off_line_end_shows_in_reads_and_returns_for_a_vcount_irq() {
    let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
    machine.cpu.pc = GAMEPAK;
    machine.cpu.reload_pipeline32();
    while machine.cpu.bus.line_end_at == u64::MAX {
        machine.run(100);
    }
    let bus = &mut machine.cpu.bus;
    bus.sync_clock();
    let (due, line) = (bus.line_end_at, bus.read_io(0x0400_0006));
    bus.cycles = due - 1;
    assert_eq!(bus.read_io(0x0400_0006), line, "before the line end");
    bus.cycles = due;
    assert_eq!(bus.read_io(0x0400_0006), line + 1, "at the line end");
    assert_eq!(bus.line_end_at, u64::MAX);

    // Asking for a VCOUNT interrupt at the next line makes its start an
    // event again.
    while machine.cpu.bus.line_end_at == u64::MAX {
        machine.run(100);
    }
    let bus = &mut machine.cpu.bus;
    let (due, next_line) = (bus.line_end_at, bus.video.regs.vcount as u16 + 1);
    bus.write_io(0x0400_0004, 1 << 5 | next_line << 8);
    assert_eq!((bus.next_video, bus.line_end_at), (due, u64::MAX));
}

#[test]
fn timer_polled_without_change_bounds_idle_skips() {
    let rom = [0xeaff_fffe; 0xc0 / 4]; // b .
    let mut machine = GameBoyAdvance::new(rom, Boot::Bios(Box::new([0; BIOS_SIZE]))).unwrap();
    let bus = &mut machine.cpu.bus;
    bus.sync_clock();
    bus.write_io(0x0400_010e, 0x81); // timer 3 on, 64 cycles a count
    let effects = bus.effects;
    let first = bus.read_io(0x0400_010c);
    assert_eq!(bus.effects, effects + 1, "a new value is an effect");
    assert_eq!(bus.skip_limit, u64::MAX);
    let second = bus.read_io(0x0400_010c);
    assert_eq!(second, first);
    assert_eq!(bus.effects, effects + 1, "the same value again is not");
    let limit = bus.skip_limit;
    assert!(limit > bus.now() && limit <= bus.now() + 64);

    // Past the limit the counter may differ: the loop is no longer idle.
    bus.cycles = limit;
    bus.expire_skip_limit();
    assert_eq!((bus.skip_limit, bus.effects), (u64::MAX, effects + 2));
    assert_eq!(bus.read_io(0x0400_010c), first.wrapping_add(1));
}

/// Unpacking into video RAM goes its own way: the same bytes, cycles and
/// effects as into work RAM of the same speed.
#[test]
fn unpacking_to_vram_matches_work_ram() {
    // Literals; an overlapping run from an odd and an even place at
    // offset 1; offsets 2, 3 and 13; an odd length, ending inside a run.
    let packed: [u8; 21] = [
        0x10, 47, 0, 0, 0b0001_1011, 1, 2, 3, 0x20, 0, 0x30, 1, 9, 0x50, 2, 0x10, 0, 0b1100_0000, 0x90, 12, 0xf0,
    ];
    let mut rom = [0; 0x100 / 4];
    for (at, byte) in packed.into_iter().enumerate() {
        rom[at / 4] |= u32::from(byte) << (8 * (at % 4));
    }
    let unpack = |destination| {
        let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
        let bus = &mut machine.cpu.bus;
        let (ticks, effects) = (bus.ticks, bus.effects);
        bus.decompress_lz77(GAMEPAK, destination, true);
        let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
        let bytes: [u8; 50] = core::array::from_fn(|at| bus.load_8(destination + at as u32, MemoryAccess::Seq));
        (used, bytes)
    };
    let (used, bytes) = unpack(0x0600_03f0);
    assert_eq!((used, bytes), unpack(0x0300_03f0));
    assert_eq!(bytes[..8], [1, 2, 3, 3, 3, 3, 3, 3]);
    // Bytes: in bulk, and one by one across the mirror.
    for (start, across) in [(0x0200_03f1, 0x0203_fff1), (0x0300_03f1, 0x0300_7ff1)] {
        let mut results = [start, across].map(|destination| {
            let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
            let bus = &mut machine.cpu.bus;
            let (ticks, effects) = (bus.ticks, bus.effects);
            bus.decompress_lz77(GAMEPAK, destination, false);
            let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
            (used, core::array::from_fn::<u8, 50, _>(|at| bus.load_8(destination + at as u32, MemoryAccess::Seq)))
        });
        assert_eq!(results[0], results[1]);
        results[0].1[47] = bytes[47];
        assert_eq!(results[0].1, bytes);
    }
}

/// Fills in bulk do what those store by store do, which cross the
/// mirror here.
#[test]
fn bulk_fills_match_single_stores() {
    for (region, size) in [(0x0200_0000, 0x4_0000), (0x0300_0000, 0x8000)] {
        for (offset, options) in [(0, 0x0500_0009), (2, 0x0100_0009), (4, 0x0100_0007), (2, 0x0100_0001), (6, 0x0100_0010)] {
            let fill = |destination: u32| {
                let mut machine = GameBoyAdvance::new([0x1234_5678; 0x100 / 4], Boot::Cartridge).unwrap();
                let bus = &mut machine.cpu.bus;
                let (ticks, effects) = (bus.ticks, bus.effects);
                bus.copy_firmware(GAMEPAK, destination, options, false);
                let used = (bus.ticks - ticks, bus.effects.wrapping_sub(effects));
                let at = destination - 8;
                (used, core::array::from_fn::<u8, 64, _>(|i| bus.load_8(at + i as u32, MemoryAccess::Seq)))
            };
            let (single, bulk) = (fill(region + size - 8 + offset), fill(region + 0x100 + offset));
            assert_eq!(single, bulk, "{region:x} {offset} {options:x}");
            assert_ne!(bulk.1[8..10], [0, 0]);
            assert_eq!(bulk.1[..8], [0; 8]);
        }
    }
}

/// Code learned in one session is translated before the game runs in
/// the next, and the game then runs the same.
#[cfg(feature = "jit")]
#[test]
fn learned_code_is_translated_ahead() {
    let mut rom = [0; 0x100 / 4];
    rom[0] = 0xe284_4001; // add r4, r4, #1
    rom[1] = 0xea00_0006; // b 0x24
    rom[9] = 0xe285_5001; // add r5, r5, #1
    rom[10] = 0xeaff_fff4; // b 0
    let make = || {
        let mut machine = GameBoyAdvance::new(rom, Boot::Cartridge).unwrap();
        machine.enable_jit(Box::new(crate::jit::code::HeapCode::new(1 << 20, crate::jit::emu::CODE_BASE)));
        machine.cpu.pc = GAMEPAK;
        machine.cpu.reload_pipeline32();
        machine
    };
    let mut first = make();
    first.run(5000);
    let learned = first.jit_learned().to_vec();
    assert!(learned.contains(&GAMEPAK) && learned.contains(&(GAMEPAK + 0x24)), "{learned:x?}");

    let mut second = make();
    // A damaged list: work RAM, and past the end of the cartridge.
    second.jit_learn([0x0300_0000, 0x09ff_fff0].into_iter().chain(learned.iter().copied()));
    second.jit_prefill(|| false);
    assert_eq!(second.jit_stats().unwrap().blocks, 0, "no time, no work");
    second.jit_prefill(|| true);
    let blocks = second.jit_stats().unwrap().blocks;
    assert!(blocks as usize >= learned.len());
    assert!(second.jit_stats().unwrap().links > 0, "link to the first block during prefill");
    second.run(5000);
    assert_eq!(second.registers(), first.registers());
    assert!(second.registers()[4] > 10);
}
