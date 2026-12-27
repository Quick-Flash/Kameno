/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(feature = "jit")]
use alloc::boxed::Box;
use alloc::{vec, vec::Vec};

use super::Gsu;
use super::run::{Shape, write_pixels};

/// Runs a program at 00:8000 to its end.
fn run(program: &[u8], registers: &[(usize, u16)]) -> (Gsu, Vec<u8>) {
    let mut rom = vec![0; 0x1_0000];
    rom[..program.len()].copy_from_slice(program);
    let mut ram = vec![0; 0x8000];
    let mut gsu = Gsu::new(rom.len());
    let mut write = |gsu: &mut Gsu, at: u32, value: u8| gsu.write(at, value, 0, &rom, &mut ram);
    write(&mut gsu, 0x303A, 0x19);
    for &(register, value) in registers.iter().chain(&[(15, 0x8000)]) {
        let [low, high] = value.to_le_bytes();
        write(&mut gsu, 0x3000 + register as u32 * 2, low);
        write(&mut gsu, 0x3001 + register as u32 * 2, high);
    }
    let mut rounds = 0;
    while let Some(clock) = gsu.next_event() {
        assert_eq!(gsu.read(0x3030, clock - 1, &rom, &mut ram).map(|status| status & 0x20), Some(0x20));
        gsu.turn(clock, &rom, &mut ram);
        rounds += 1;
        assert!(rounds < 1000, "it never stops");
    }
    assert!(gsu.irq());
    (gsu, ram)
}

fn r(gsu: &Gsu, register: usize) -> u16 {
    gsu.core.r[register]
}

#[test]
fn a_loop_adds_numbers_and_the_byte_after_a_jump_counts() {
    // IWT R12,#10; MOVE R13,R15; WITH R1; ADD R12 .. LOOP; INC R2; STOP
    let program = [0xFC, 10, 0, 0x2F, 0x1D, 0x21, 0x5C, 0x3C, 0xD2, 0x00, 0x01];
    let (gsu, _) = run(&program, &[(1, 0), (2, 0)]);
    assert_eq!((r(&gsu, 1), r(&gsu, 2), r(&gsu, 12)), (55, 10, 0));
}

#[test]
fn stop_is_two_bytes_behind() {
    assert_eq!(r(&run(&[0x01, 0x00, 0x01], &[]).0, 15), 0x8003);
}

#[test]
fn arithmetic_and_flags() {
    // FROM R1; TO R3; SUB R2
    let sub = |a: u16, b: u16| {
        let (gsu, _) = run(&[0xB1, 0x13, 0x62, 0x00, 0x01], &[(1, a), (2, b)]);
        (r(&gsu, 3), gsu.core.shown_status() & 0x1E)
    };
    assert_eq!(sub(5, 5), (0, 0x06));
    assert_eq!(sub(4, 5), (0xFFFF, 0x08));
    assert_eq!(sub(0x8000, 1), (0x7FFF, 0x14));
    // LMULT to R3: R1 * R6, with the low half in R4.
    let (gsu, _) = run(&[0xB1, 0x13, 0x3D, 0x9F, 0x00, 0x01], &[(1, -300i16 as u16), (6, 1000)]);
    let product = -300_000i32;
    assert_eq!((r(&gsu, 3), r(&gsu, 4)), ((product >> 16) as u16, product as u16));
    // MULT #n and UMULT #n.
    let (gsu, _) = run(&[0xB1, 0x13, 0x3E, 0x8F, 0xB1, 0x14, 0x3F, 0x8F, 0x00, 0x01], &[(1, 0xFF)]);
    assert_eq!((r(&gsu, 3), r(&gsu, 4)), (-15i16 as u16, 255 * 15));
}

#[test]
fn branches_keep_prefixes() {
    // FROM R1; BRA +2; TO R3 (after the jump); -; -; ADD R1: R3 = R1 + R1.
    let (gsu, _) = run(&[0xB1, 0x05, 2, 0x13, 0x00, 0x51, 0x00, 0x01], &[(1, 21), (3, 0)]);
    assert_eq!(r(&gsu, 3), 42);
}

#[test]
fn memory_and_the_last_address() {
    // SM ($0102),R1; SMS ($08),R2; LMS R3,($08); ADD R0 (R0 = 2 * R0); FROM R2; SBK
    let program = [0x3E, 0xF1, 0x02, 0x01, 0x3E, 0xA2, 0x04, 0x3D, 0xA3, 0x04, 0x3D, 0xF4, 0x02, 0x01, 0xB2, 0x90, 0x00, 0x01];
    let (gsu, ram) = run(&program, &[(1, 0x1234), (2, 0xABCD)]);
    assert_eq!((r(&gsu, 3), r(&gsu, 4)), (0xABCD, 0x1234));
    assert_eq!((&ram[8..10], &ram[0x102..0x104]), (&[0xCD, 0xAB][..], &[0xCD, 0xAB][..]));
}

#[test]
fn pixels_are_tiles_in_the_ram() {
    // Colour 5 at (1, 2) and (2, 2), 0 is not drawn; RPIX at (2, 2) to R3.
    let program = [0xA0, 5, 0x4E, 0x4C, 0x4C, 0xA0, 0, 0x4E, 0x4C, 0xA1, 2, 0x13, 0x3D, 0x4C, 0x00, 0x01];
    let (gsu, ram) = run(&program, &[(1, 1), (2, 2)]);
    assert_eq!(r(&gsu, 3), 5);
    assert_eq!((ram[4], ram[5], ram[0x14], ram[0x15]), (0b0110_0000, 0, 0b0110_0000, 0));
}

#[test]
fn it_waits_while_the_main_processor_has_the_memory() {
    let rom = vec![0x01; 0x1_0000];
    let mut ram = vec![0; 0x8000];
    let mut gsu = Gsu::new(rom.len());
    for (at, value) in [(0x303A, 0x18), (0x301E, 0x00), (0x301F, 0x80)] {
        gsu.write(at, value, 100, &rom, &mut ram);
    }
    assert_eq!(gsu.read(0x8000, 101, &rom, &mut ram), Some(0));
    let due = gsu.next_event().expect("it runs");
    gsu.write(0x303A, 0x08, 200, &rom, &mut ram);
    assert_eq!(gsu.next_event(), None);
    assert_eq!(gsu.read(0x8000, 300, &rom, &mut ram), Some(1));
    gsu.write(0x303A, 0x18, 1200, &rom, &mut ram);
    assert_eq!(gsu.next_event(), Some(due + 1000));
    // Clearing the bit for that ends it.
    gsu.write(0x3030, 0, 1300, &rom, &mut ram);
    assert_eq!((gsu.next_event(), gsu.irq()), (None, false));
}

#[test]
fn dma_from_main_memory_is_not_the_chips() {
    let rom = vec![0; 0x1_0000];
    let mut ram = vec![7; 0x8000];
    let mut gsu = Gsu::new(rom.len());
    let mut bytes = [0; 4];
    assert!(!gsu.read_block(0x7F_0002, 0, &rom, &mut ram, &mut bytes));
    assert!(gsu.read_block(0x70_0002, 0, &rom, &mut ram, &mut bytes));
    assert_eq!(bytes, [7; 4]);
}

/// Also with prefixes in all places, and with jumps.
#[cfg(feature = "jit")]
#[test]
fn translated_programs_do_the_same_as_single_steps() {
    use super::run::{Core, Memory, Translated};
    use kameno_gba::jit::{code::HeapCode, emu::CODE_BASE};

    let mut state = 1u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        (state >> 8) as usize % below
    };
    let (mut compared, mut blocks) = (0, 0);
    for round in 0..20_000 {
        let mut program = Vec::new();
        while program.len() < 40 {
            for _ in 0..random(4) {
                program.push([0x10, 0x20, 0xB0, 0x3D][random(4)] + random(3) as u8);
            }
            let opcode = random(256) as u8;
            // Not R15, the end, or a jump back.
            match opcode {
                0x00 | 0x05..=0x0F | 0x3C | 0x98..=0x9D => program.extend([5 + random(11) as u8, random(6) as u8]),
                _ if opcode & 15 == 15 => program.push(0x01),
                _ => program.extend([opcode, random(100) as u8 & 0x7F]),
            }
        }
        program.extend([0x01; 8]);
        program.extend([0x00, 0x01, 0x00, 0x01]);
        let mut rom = vec![1; 0x1_0000];
        rom[..program.len()].copy_from_slice(&program);
        let mut core = Core::new();
        core.mode = random(256) as u8;
        for reg in &mut core.r[..15] {
            *reg = random(0x1_0000) as u16;
        }
        core.r[15] = 0x8000;
        let ram: Vec<u8> = (0..0x8000).map(|at| at as u8).collect();
        let run = |translated: &mut Translated| {
            let (mut core, mut ram) = (core.clone(), ram.clone());
            core.begin(&rom, &mut ram);
            let mut stopped = false;
            for _ in 0..100 {
                let mut memory = Memory { rom: &rom, ram: &mut ram, byte: core.byte() };
                stopped = stopped || core.run(translated, &mut memory, 1000, false).1;
            }
            (stopped, core.r, core.shown_status(), ram)
        };
        let steps = run(&mut Translated::default());
        let mut translated = Translated::default();
        translated.set(super::jit::Jit::new(Box::new(HeapCode::new(1 << 20, CODE_BASE))));
        // It has to come to a place some times first.
        for _ in 0..9 {
            run(&mut translated);
        }
        let whole = run(&mut translated);
        blocks += translated.get().map_or(0, |jit| jit.count());
        // An operand can be a jump to anywhere, and then it can take too long.
        if steps.0 && whole.0 {
            compared += 1;
            assert!(
                steps == whole,
                "{round}: {program:x?}\n{:x?}\n{:x?} {:x}\n{:x?} {:x}",
                core.r, steps.1, steps.2, whole.1, whole.2
            );
        }
    }
    assert!(compared > 10_000 && blocks > 20_000, "{compared} with {blocks} blocks");
}

/// Star Fox has its picture at the end of the RAM.
#[test]
fn the_last_tile_of_the_ram_can_be_drawn() {
    for (mode, planes) in [(0x20, 2), (0x21, 4), (0x23, 8)] {
        // The picture is 28 tiles wide here, and 24 high.
        let shape = Shape { options: 0, mode, screen: 0 };
        let mut ram = vec![0; 28 * 24 * planes * 8];
        write_pixels(&mut ram, shape, (27 * 8, 191), &[0xFF; 8], 0xFF, 1);
        let drawn = ram.iter().rev().take(planes * 8).filter(|&&byte| byte == 0xFF).count();
        assert_eq!((drawn, ram.iter().filter(|&&byte| byte != 0).count()), (planes, planes), "{planes}");
    }
}
