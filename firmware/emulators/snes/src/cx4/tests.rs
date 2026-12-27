/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use alloc::{vec, vec::Vec};

use super::{Cx4, tables::TABLES};

/// Runs a program from the start of the ROM with two registers, and gives the first three.
fn run(program: &[u16], r: [u32; 2]) -> (Cx4, [u32; 3]) {
    let mut rom: Vec<u8> = program.iter().flat_map(|word| word.to_le_bytes()).collect();
    rom.resize(0x8000, 0);
    let mut chip = Cx4::new();
    for (at, value) in r.into_iter().enumerate() {
        for (byte, value) in value.to_le_bytes().into_iter().take(3).enumerate() {
            chip.write((0x7F80 + at * 3 + byte) as u32, value, 0, &rom);
        }
    }
    for (port, value) in [(0x49, 0x00), (0x4A, 0x80), (0x4B, 0), (0x4D, 0), (0x4E, 0), (0x4F, 0)] {
        chip.write(0x7F00 + port, value, 100, &rom);
    }
    assert_eq!(chip.read(0x7F5E, 101), 0x40, "it is busy");
    assert_eq!(chip.read(0x7F5E, chip.busy_until), 0);
    let registers = core::array::from_fn(|at| {
        let byte = |n| u32::from(chip.read((0x7F80 + at * 3 + n) as u32, 0)) << (8 * n);
        byte(0) | byte(1) | byte(2)
    });
    (chip, registers)
}

/// fullsnes has some numbers of each table, and the wiki what the sum of all their bytes is on a real chip.
#[test]
fn tables_are_as_in_the_chip() {
    let known = [
        (0x000, 0xFF_FFFF), (0x001, 0x80_0000), (0x0FF, 0x00_8080), (0x100, 0), (0x1FF, 0xFF_7FDF), (0x200, 0),
        (0x27F, 0xFF_FB10), (0x280, 0), (0x2FF, 0x75_CEB4), (0x300, 0), (0x37F, 0x51_7BB5), (0x380, 0xFF_FFFF),
        (0x3FF, 0x03_243A),
    ];
    for (at, value) in known {
        assert_eq!(TABLES[at], value, "{at:03x}");
    }
    let sum: u32 = TABLES.iter().flat_map(|value| value.to_le_bytes()).map(u32::from).sum();
    assert_eq!(sum, 0x05_4336);
}

#[test]
fn a_sum_of_the_tables_in_a_loop() {
    // R0 = sum of the low bytes, with R1 as the counter from 1023 down to 0.
    let program = [
        0x6061, 0x7000, 0x6008, 0xB4FF, 0x8060, 0xE060, 0x6061, 0x9401, 0xE061, 0x2701, 0x0800, 0xFC00,
    ];
    let (_, r) = run(&program, [0, 0x3FF]);
    let sum: u32 = TABLES.iter().map(|value| value & 0xFF).sum();
    assert_eq!((r[0], r[1]), (sum, 0xFF_FFFF));
}

#[test]
fn products_have_a_sign() {
    // R0 times R1 to R1:R2.
    let program = [0x6060, 0x9861, 0x0000, 0x6002, 0xE062, 0x6001, 0xE061, 0xFC00];
    for (a, b) in [(3, 5), (-3, 5), (-0x7F_FFFF, -0x12_3456), (0x12_3456, -1)] {
        let (_, r) = run(&program, [a as u32 & 0xFF_FFFF, b as u32 & 0xFF_FFFF]);
        let product = i64::from(a) * i64::from(b);
        assert_eq!(r[1..], [(product >> 24) as u32 & 0xFF_FFFF, product as u32 & 0xFF_FFFF], "{a} {b}");
    }
}

#[test]
fn calls_come_back() {
    // Two calls of a part that adds 3 to R0, the second only if R0 is 3.
    let program = [0x2806, 0x6060, 0x5403, 0x2C06, 0xFC00, 0, 0x6060, 0x8403, 0xE060, 0x3C00];
    assert_eq!(run(&program, [0, 0]).1[0], 6);
    assert_eq!(run(&program, [1, 0]).1[0], 4);
}

#[test]
fn copies_from_the_cartridge() {
    let mut rom = vec![0; 0x1_0000];
    rom[0x8010..0x8013].copy_from_slice(&[1, 2, 3]);
    let mut chip = Cx4::new();
    for (port, value) in [(0x40, 0x10), (0x41, 0x80), (0x42, 0x01), (0x43, 3), (0x44, 0), (0x45, 0x05), (0x46, 0x60), (0x47, 0)] {
        chip.write(0x7F00 + port, value, 0, &rom);
    }
    assert_eq!([0x6004, 0x6005, 0x6006, 0x6007, 0x6008].map(|at| chip.read(at, 0)), [0, 1, 2, 3, 0]);
}

/// Random programs, a page of them at a time.
#[cfg(feature = "jit")]
#[test]
fn translated_programs_do_the_same() {
    use super::{MOST_CYCLES, NUMBERS, Place, R};
    use alloc::boxed::Box;
    use kameno_gba::jit::{code::HeapCode, emu::CODE_BASE};

    let mut state = 1u32;
    let mut random = |below: u32| {
        state = state.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        (state >> 8) % below
    };
    let mut compared = 0;
    for round in 0..3000 {
        let mut rom = vec![0; 0x1_0000];
        for (at, word) in rom.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let mut opcode = random(0x1_0000) as u16;
            match opcode >> 10 {
                // Mostly on, and a page has more than one word that is not the end.
                0x02..=0x05 | 0x0A..=0x0D if random(8) != 0 => {
                    opcode = opcode & 0xFF00 | (at as u32 % 256 + random(20)).min(0xFF) as u16;
                }
                0x3F | 0x0F if random(4) != 0 => opcode = 0x6060 | random(16) as u16,
                // Places that have a register, or not.
                0x18 | 0x1A | 0x20..=0x3C if opcode & 0x400 == 0 => {
                    let place = [0, 1, 2, 3, 8, 0x0C, 0x13, 0x1C, 0x51, 0x58][random(10) as usize];
                    opcode = opcode & 0xFF00 | if random(2) == 0 { place } else { 0x60 + random(16) as u16 };
                }
                _ => {}
            }
            *word = opcode.to_le_bytes();
        }
        let mut chip = Cx4::new();
        for place in (0..NUMBERS).chain(R..0x70) {
            chip.places[place] = random(0x100_0000) >> [0, 0, 8, 16][random(4) as usize];
        }
        chip.ram[..0xC00].fill_with(|| random(256) as u8);
        let run = |is_translated: bool| {
            let mut chip = chip.clone();
            if is_translated {
                chip.translate(|size| Some(Box::new(HeapCode::new(size, CODE_BASE))));
            }
            let cycles = [1, 9, 17].map(|at| chip.run(&rom, Place { page: at.into(), at }));
            (cycles, chip.places, chip.ram, chip.result, chip.carry, chip.page, chip.calls, chip.depth % 8)
        };
        let (steps, whole) = (run(false), run(true));
        if steps.0.iter().all(|&cycles| cycles < MOST_CYCLES) {
            compared += 1;
            assert!(steps == whole, "{round}: {:?} {:?}", (steps.0, steps.3, steps.4, steps.5, steps.6, steps.7), (whole.0, whole.3, whole.4, whole.5, whole.6, whole.7));
        }
    }
    // Most of the others never end.
    assert!(compared > 500, "{compared}");
}
