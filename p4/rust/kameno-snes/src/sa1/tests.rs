/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Random programs do the same in stretches as in single steps, and both processors find each other while
//! the chip runs ahead.

use super::*;

/// Numbers that look random, and are the same each time (xorshift).
struct Random(u64);

impl Random {
    fn byte(&mut self) -> u8 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u8
    }

    fn pick(&mut self, choices: &[u8]) -> u8 {
        choices[usize::from(self.byte()) % choices.len()]
    }
}

struct Machine {
    chip: Sa1,
    rom: Vec<u8>,
    ram: Vec<u8>,
}

impl Machine {
    /// The program starts at $8000, at clock 8.
    fn new(program: &[u8]) -> Self {
        let mut rom = vec![0xDB; 0x8000];
        rom[..program.len()].copy_from_slice(program);
        let mut machine = Self { chip: Sa1::new(Region::Ntsc), rom, ram: vec![0; 0x2000] };
        for (register, value) in [(0x2203, 0x00), (0x2204, 0x80), (0x2226, 0x80), (0x2228, 0), (0x2229, 0xFF)] {
            machine.write(register, value, 0);
        }
        machine.write(0x2200, 0, 8);
        machine
    }

    fn write(&mut self, address: u32, value: u8, clock: u64) {
        self.chip.turn_back(clock);
        self.chip.write(address, value, clock, &self.rom, &mut self.ram);
    }

    fn poll(&mut self, address: u32, clock: u64) -> Option<u8> {
        self.chip.poll(address, clock, &self.rom, &mut self.ram)
    }
}

/// Native mode, the stack and the direct page in I-RAM, and I-RAM and BW-RAM can be written.
const START: [u8; 21] = [
    0x18, 0xFB, 0xC2, 0x30, 0xA2, 0xF0, 0x07, 0x9A, 0xA9, 0x00, 0x30, 0x5B, 0xE2, 0x20, 0xA9, 0xFF, 0x8D, 0x2A, 0x22,
    0xC2, 0x38,
];

/// An instruction of one of many kinds, with addresses in the memories.
fn instruction(random: &mut Random, code: &mut Vec<u8>) {
    const IMPLIED: &[u8] = &[
        0xE8, 0xC8, 0xCA, 0x88, 0xAA, 0xA8, 0x8A, 0x98, 0x9B, 0xBB, 0x1A, 0x3A, 0x0A, 0x2A, 0x4A, 0x6A, 0xEB, 0x18,
        0x38, 0xB8, 0x48, 0xDA, 0x5A, 0x08, 0x8B, 0x0B, 0x3B, 0x7B, 0xEA,
    ];
    const DIRECT: &[u8] = &[
        0xA5, 0xB5, 0x85, 0x95, 0x65, 0x75, 0xE5, 0xF5, 0x25, 0x35, 0x05, 0x15, 0x45, 0x55, 0xC5, 0xD5, 0x24, 0x34,
        0xE6, 0xC6, 0x06, 0x26, 0x46, 0x66, 0x04, 0x14, 0x64, 0x74, 0xA6, 0xA4, 0x86, 0x84, 0x96, 0xD4,
    ];
    const ABSOLUTE: &[u8] = &[
        0xAD, 0xBD, 0xB9, 0x8D, 0x9D, 0x99, 0x6D, 0x7D, 0xED, 0xFD, 0x2D, 0x0D, 0x4D, 0x5D, 0x59, 0xCD, 0xDD, 0x2C,
        0xEE, 0xCE, 0x0E, 0x2E, 0x4E, 0x6E, 0x0C, 0x1C, 0x9C, 0xAE, 0xAC, 0x8E, 0x8C, 0xF4,
    ];
    let [low, high] = [random.byte(), random.byte()];
    match random.byte() % 9 {
        0..=2 => code.push(random.pick(IMPLIED)),
        // Not I, and never decimal mode.
        3 => code.extend([random.pick(&[0xC2, 0xE2]), low & 0xF3]),
        4 | 5 => code.extend([random.pick(DIRECT), low]),
        6 => code.extend([random.pick(ABSOLUTE), low, random.pick(&[0x30, 0x31, 0x33, 0x60, 0x65, 0x68])]),
        // A block move with 16-bit registers, between all memories.
        7 => {
            let mut place = || (random.byte(), random.pick(&[0x30, 0x34, 0x60, 0x61, 0x65, 0x68]));
            let ((from, from_page), (to, to_page)) = (place(), place());
            let banks = [random.pick(&[0x00, 0x40]), random.pick(&[0x00, 0x40, 0xC0])];
            code.extend([0xC2, 0x30, 0xA9, low & 0x7F, 0, 0xA2, from, from_page, 0xA0, to, to_page, 0x54]);
            code.extend(banks);
        }
        // Forward over one instruction.
        _ => code.extend([random.pick(&[0x10, 0x30, 0x50, 0x70, 0x80, 0x90, 0xB0, 0xD0, 0xF0]), high & 1, 0xEA]),
    }
}

#[test]
fn stretches_do_the_same_as_single_steps() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..3000 {
        let mut program = START.to_vec();
        (0..40).for_each(|_| instruction(&mut random, &mut program));
        let mut machines = [(); 2].map(|()| Machine::new(&program));
        let ram: Vec<u8> = (0..0x2000).map(|_| random.byte()).collect();
        for machine in &mut machines {
            machine.ram.copy_from_slice(&ram);
        }
        let [fast, slow] = &mut machines;
        fast.chip.run::<true>(200_000, None, &fast.rom, &mut fast.ram);
        slow.chip.run::<false>(200_000, None, &slow.rom, &mut slow.ram);
        assert!(slow.chip.cpu.next == Next::Stopped, "{round}: {program:02x?}");
        assert_eq!(fast.chip.cpu, slow.chip.cpu, "{round}: {program:02x?}");
        assert_eq!(fast.chip.chip.clock, slow.chip.chip.clock, "{round}: {program:02x?}");
        assert!(fast.chip.chip.i_ram == slow.chip.chip.i_ram && fast.ram == slow.ram, "{round}: {program:02x?}");
    }
}

/// The loop that `cpu/scan.rs` knows, with other addresses, and one around it, as a sort has.
#[test]
fn a_scan_of_tables_does_the_same_as_single_steps() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut ends = 0;
    for round in 0..2000 {
        let mut program = START.to_vec();
        let end = 2 * (random.byte() & 63) + random.byte() % 2 + 1;
        // LDY #$FFFF; LDX #0; TXA
        program.extend([0xC2, 0x30, 0xA0, 0xFF, 0xFF, 0xA2, 0x00, 0x00, 0x8A]);
        program.extend([0x3C, 0x00, 0x61, 0x30, 0x2E, 0x3C, 0x00, 0x62, 0x30, 0x29, 0x70, 0x27, 0x3C, 0x00, 0x63]);
        program.extend([0x30, 0x22, 0xDD, 0x00, 0x64, 0x90, 0x19, 0xF0, 0x02, 0x80, 0x19]);
        // The same: the last of them wins if a fourth table says so.
        program.extend([0x85, 0x28, 0x84, 0x2C, 0x98, 0x30, 0x0E, 0xB9, 0x00, 0x65, 0xDD, 0x00, 0x65, 0x90, 0x06]);
        program.extend([0xA5, 0x28, 0xA4, 0x2C, 0x80, 0x04, 0xBD, 0x00, 0x64, 0x9B, 0xE8, 0xE8, 0xE0, end, 0x00]);
        program.extend([0x90, 0xC6]);
        // PHP; PHA; TYX; BMI to the end; the entry is done: LDA #$8000; STA $6100,X; and again.
        program.extend([0x08, 0x48, 0xBB, 0x30, 0x08, 0xA9, 0x00, 0x80, 0x9D, 0x00, 0x61, 0x80, 0xB2]);
        let mut machines = [(); 2].map(|()| Machine::new(&program));
        // Few values, so that some are the same.
        let ram: Vec<u8> = (0..0x2000)
            .map(|at| match at {
                0x100..0x400 if at % 2 == 1 => random.pick(&[0, 0, 0, 0, 0, 0, 0x40, 0x80]),
                0x400..0x500 if at % 2 == 1 => random.byte() & 0x83,
                _ => random.byte() & 3,
            })
            .collect();
        for machine in &mut machines {
            machine.ram.copy_from_slice(&ram);
        }
        let [fast, slow] = &mut machines;
        // Also when the clocks end in the middle of a loop.
        for until in [1000 + u64::from(random.byte()) * 40, 20_000, 3_000_000] {
            fast.chip.run::<true>(until, None, &fast.rom, &mut fast.ram);
        }
        slow.chip.run::<false>(3_000_000, None, &slow.rom, &mut slow.ram);
        assert_eq!(fast.chip.cpu, slow.chip.cpu, "{round}");
        assert_eq!(fast.chip.chip.clock, slow.chip.chip.clock, "{round}");
        assert!(fast.chip.chip.i_ram == slow.chip.chip.i_ram && fast.ram == slow.ram, "{round}");
        ends += u32::from(slow.chip.cpu.next == Next::Stopped);
    }
    assert!(ends > 1900, "{ends} came to the end");
}

#[test]
fn a_write_reaches_a_program_that_waits_for_it_while_the_chip_is_ahead() {
    // Counts in $3001 how often $3000 was set, and clears it.
    let mut program = START.to_vec();
    program.extend([0xE2, 0x20]);
    program.extend([0xAD, 0x00, 0x30, 0xF0, 0xFB, 0x9C, 0x00, 0x30, 0xEE, 0x01, 0x30, 0x80, 0xF3]);
    let mut machine = Machine::new(&program);
    let mut clock = 3000;
    for count in 1..100 {
        machine.write(0x3000, 1, clock);
        let written = clock;
        while machine.poll(0x3001, clock) != Some(count) {
            clock += 40;
            assert!(clock < written + 400, "{count}: it came too late");
        }
        // The main processor goes on polling, and so the chip runs ahead.
        for _ in 0..5 {
            clock += 40;
            assert_eq!(machine.poll(0x3001, clock), Some(count));
        }
        assert!(machine.chip.chip.now > clock + 1000, "{count}");
    }
}

#[test]
fn a_write_that_a_waiting_program_does_not_read_leaves_it_waiting() {
    // When $3000 is set, it clears it and copies $3002 to $3003 and $6000 to $3004.
    let mut program = START.to_vec();
    program.extend([0xE2, 0x20]);
    program.extend([0xAD, 0x00, 0x30, 0xF0, 0xFB, 0x9C, 0x00, 0x30, 0xAD, 0x02, 0x30, 0x8D, 0x03, 0x30]);
    program.extend([0xAD, 0x00, 0x60, 0x8D, 0x04, 0x30, 0x80, 0xEA]);
    let mut machine = Machine::new(&program);
    let mut clock = 3000;
    for value in 1..100 {
        machine.chip.run_to(clock, &machine.rom, &mut machine.ram);
        for (address, value, is_unseen) in [(0x3002, value, true), (0x6000, value + 100, true), (0x3000, 1, false)] {
            clock += 40;
            let Machine { chip, rom, ram } = &mut machine;
            assert_eq!(chip.write_unseen(address, value.into(), false, clock, rom, ram), is_unseen, "{address:04x}");
            if !is_unseen {
                machine.write(address, value, clock);
            }
        }
        clock += 500;
        assert_eq!([0x3003, 0x3004].map(|address| machine.poll(address, clock)), [Some(value), Some(value + 100)]);
    }
}

#[test]
fn free_blocks_allow_all_writes() {
    for (enabled, from, to) in [(0xFF, 0x40, 0x41), (0xFF, 0x7F, 0x82), (0x5A, 0x7FF, 0x900), (0, 5, 9)] {
        let free = super::chip::free_blocks(enabled, from, to);
        for at in 0..0x7FF {
            let is_allowed = |at| super::map::can_write_i_ram(enabled, at) && !(from..to).contains(&at);
            assert!(free >> (at >> 6) & 1 == 0 || is_allowed(at) && is_allowed(at + 1), "{enabled:x} {from:x} {at:x}");
        }
    }
    assert_eq!(super::chip::free_blocks(0xFF, u32::MAX, 0), u32::MAX);
}
