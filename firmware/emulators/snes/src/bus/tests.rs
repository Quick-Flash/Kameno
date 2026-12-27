/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Times are from the documents that `bus.rs` and `dma.rs` name, and not from what the code does.

use crate::cpu::Bus as _;

use super::*;
use crate::cartridge::{Map, tests::rom};

const LINE: Time = 1364;

/// A bus for a game, without chips from another crate.
fn bus_of(file: &[u8], video: Video) -> Bus {
    let cartridge = Cartridge::load(file).expect("a game");
    let (map, size) = (cartridge.map(), cartridge.rom_size());
    let chip = cartridge
        .chip()
        .map(|kind| Chip::new(kind, video, map, size));
    let mut bus = Bus::new(cartridge, video, 0, chip);
    // The refresh is in the middle of the line then.
    bus.exact = true;
    bus
}

/// A bus with a ROM that starts with this data, at $00:8000 and, for DMA, $01:8000.
fn bus_with(data: &[u8], video: Video) -> Bus {
    let mut file = rom(0x1_0000, Map::LoRom, 0, 0);
    file[0x8000..0x8000 + data.len()].copy_from_slice(data);
    bus_of(&file, video)
}

fn bus() -> Bus {
    bus_with(&[], Video::Ntsc)
}

/// Writes a register, without the time that it takes.
fn set(bus: &mut Bus, address: u32, value: u8) {
    bus.store(address, value);
}

fn set_channel(bus: &mut Bus, channel: u32, values: &[u8]) {
    for (at, &value) in values.iter().enumerate() {
        set(bus, 0x4300 + channel * 0x10 + at as u32, value);
    }
}

/// Nothing else happens from here on.
fn stop_time(bus: &mut Bus) {
    (bus.line_end, bus.nmi_at, bus.irq_at, bus.pads_at) = (NEVER, NEVER, NEVER, NEVER);
    (bus.refresh_at, bus.hdma_at) = (NEVER, NEVER);
    bus.arm();
}

/// Goes on clock by clock with only events, until something holds, and says when.
fn when(bus: &mut Bus, limit: Time, mut holds: impl FnMut(&mut Bus) -> bool) -> Option<Time> {
    let end = bus.clock() + limit;
    while bus.clock() < end {
        bus.pass(1);
        bus.sync();
        if holds(bus) {
            return Some(bus.clock());
        }
    }
    None
}

#[test]
fn accesses_take_6_8_or_12_clocks() {
    let mut bus = bus();
    for (address, slow, fast) in [
        (0x00_0000, 8, 8),
        (0x3F_1FFF, 8, 8),
        (0x00_2100, 6, 6),
        (0x80_3FFF, 6, 6),
        (0x00_4000, 12, 12),
        (0x80_41FF, 12, 12),
        (0x00_4200, 6, 6),
        (0x3F_5FFF, 6, 6),
        (0x00_6000, 8, 8),
        (0x00_8000, 8, 8),
        (0x40_0000, 8, 8),
        (0x7E_0000, 8, 8),
        (0x80_6000, 8, 8),
        (0x80_8000, 8, 6),
        (0xBF_FFFF, 8, 6),
        (0xC0_0000, 8, 6),
        (0xFF_FFFF, 8, 6),
    ] {
        for (memsel, clocks) in [(0, slow), (1, fast)] {
            set(&mut bus, 0x00_420D, memsel);
            assert_eq!(bus.clocks(address), clocks, "{address:06X} with {memsel}");
        }
    }
    stop_time(&mut bus);
    let before = bus.clock();
    bus.idle();
    assert_eq!(bus.clock() - before, 6);
}

#[test]
fn a_dma_takes_as_long_as_in_the_four_documented_examples() {
    // One channel, 3 bytes, and a next cycle of 6 clocks.
    for (wait, total) in [(2, 48), (4, 48), (6, 48), (8, 54)] {
        let mut bus = bus();
        stop_time(&mut bus);
        bus.pass(8008 - wait - bus.clock());
        set_channel(&mut bus, 0, &[0x00, 0x18, 0x00, 0x80, 0x01, 3, 0]);
        bus.dma.start(0x01);
        let before = bus.clock();
        bus.run_dma(6);
        assert_eq!(bus.clock() - before, total, "with a wait of {wait}");
    }
}

#[test]
fn the_processor_does_one_more_cycle_before_a_dma() {
    let mut bus = bus();
    stop_time(&mut bus);
    set_channel(&mut bus, 0, &[0x00, 0x80, 0x00, 0x80, 0x01, 1, 0]);
    bus.write(0x00_420B, 1);
    let before = bus.clock();
    bus.read(0x00_8000);
    assert_eq!((bus.clock() - before, bus.dma.started), (8, 1));
    bus.read(0x00_8000);
    assert!(bus.clock() - before > 8 + 8 + 24, "{}", bus.clock() - before);
    assert_eq!(bus.dma.started, 0);
}

#[test]
fn a_dma_leaves_its_registers_as_documented() {
    let data: Vec<u8> = (1..=16).collect();
    for (step, address) in [(0x00, 0x800A), (0x08, 0x8005), (0x10, 0x8000), (0x18, 0x8005)] {
        let mut bus = bus_with(&data, Video::Ntsc);
        stop_time(&mut bus);
        set_channel(&mut bus, 3, &[step, 0x80, 0x05, 0x80, 0x01, 5, 0]);
        bus.dma.start(0x08);
        bus.run_dma(6);
        let expected: Vec<u8> = (0..5u8)
            .map(|byte| match step {
                0x00 => 6 + byte,
                0x10 => 6 - byte,
                _ => 6,
            })
            .collect();
        assert_eq!(bus.main[..5], expected);
        let registers: Vec<u8> = (2..7).map(|at| bus.dma.read(0x4330 + at).unwrap()).collect();
        let [low, high] = u16::to_le_bytes(address);
        assert_eq!(registers, [low, high, 1, 0, 0], "{step:02X}");
    }
}

#[test]
fn a_count_of_0_is_65536_bytes() {
    let mut bus = bus();
    stop_time(&mut bus);
    // It clears the first half of main memory from one byte of ROM.
    bus.main.fill(0xAA);
    set_channel(&mut bus, 0, &[0x08, 0x80, 0xFF, 0xFF, 0x01, 0, 0]);
    let value = bus.load(0x01_FFFF);
    assert_ne!(value, 0xAA);
    bus.dma.start(1);
    bus.run_dma(8);
    assert!(bus.main[..0x1_0000].iter().all(|&byte| byte == value));
    assert_eq!(bus.main[0x1_0000], 0xAA);
}

#[test]
fn main_memory_cannot_be_at_both_ends() {
    for control in [0x00, 0x80] {
        let mut bus = bus();
        stop_time(&mut bus);
        bus.main[..0x200].fill(0x11);
        (bus.open_bus, bus.main_address) = (0x77, 0x1000);
        set_channel(&mut bus, 0, &[control, 0x80, 0x00, 0x01, 0x7E, 4, 0]);
        bus.dma.start(1);
        bus.run_dma(8);
        let written = if control == 0 { 0x11 } else { 0x77 };
        assert_eq!(bus.main[0x100..0x104], [written; 4]);
        assert_eq!((bus.main[0x1000], bus.main_address), (0, 0x1000));
    }
}

#[test]
fn the_a_bus_does_not_reach_the_b_bus_or_dmas_registers() {
    for address in [0x00_2100, 0x3F_21FF, 0x80_4016, 0x00_420B, 0xBF_4300, 0x00_437F] {
        assert!(!Bus::a_bus_reaches(address), "{address:06X}");
    }
    for address in [0x00_2000, 0x00_2200, 0x00_4210, 0x00_4380, 0x40_2100, 0xC0_4300] {
        assert!(Bus::a_bus_reaches(address), "{address:06X}");
    }
}

/// What HDMA writes to $2180 in each line.
fn hdma_lines(bus: &mut Bus, lines: usize) -> Vec<Vec<u8>> {
    bus.set_up_hdma();
    (0..lines)
        .map(|_| {
            let before = bus.main_address as usize;
            bus.run_hdma();
            bus.main[before..bus.main_address as usize].to_vec()
        })
        .collect()
}

#[test]
fn hdma_follows_its_table() {
    // Two lines with one transfer, two with one in each, and the end.
    let table = [0x02, 0xA1, 0x82, 0xB1, 0xB2, 0x00, 0xEE];
    let mut bus = bus_with(&table, Video::Ntsc);
    stop_time(&mut bus);
    set_channel(&mut bus, 2, &[0x00, 0x80, 0x00, 0x80, 0x01]);
    set(&mut bus, 0x420C, 0x04);
    let expected: [&[u8]; 6] = [&[0xA1], &[], &[0xB1], &[0xB2], &[], &[]];
    assert_eq!(hdma_lines(&mut bus, 6), expected);
    // It starts again in the next frame.
    bus.main_address = 0x100;
    assert_eq!(hdma_lines(&mut bus, 6), expected);
}

#[test]
fn indirect_hdma_takes_its_data_from_the_addresses_in_its_table() {
    let mut table = vec![0x01, 0x10, 0x80, 0x82, 0x20, 0x80, 0x00, 0x34, 0x12];
    table.resize(0x30, 0);
    table[0x10..0x12].copy_from_slice(&[0xC1, 0xC2]);
    table[0x20..0x24].copy_from_slice(&[0xD1, 0xD2, 0xD3, 0xD4]);
    // The unit has two bytes for the same address. When the last channel ends, only one byte
    // is read, as the high one.
    for (other, count) in [(0x00, 0x3400), (0x02, 0x1234)] {
        let mut bus = bus_with(&table, Video::Ntsc);
        stop_time(&mut bus);
        set_channel(&mut bus, 0, &[0x42, 0x80, 0x00, 0x80, 0x01, 0, 0, 0x01]);
        // This one is later, sends to nothing, and goes on.
        set_channel(&mut bus, 1, &[0x00, 0xFF, 0x23, 0x80, 0x01]);
        bus.store(0x420C, 0x01 | other);
        let lines = hdma_lines(&mut bus, 3);
        assert_eq!(lines, [[0xC1, 0xC2], [0xD1, 0xD2], [0xD3, 0xD4]]);
        let bytes = [0x4305, 0x4306].map(|address| bus.dma.read(address).unwrap());
        assert_eq!(u16::from_le_bytes(bytes), count);
    }
}

#[test]
fn hdma_takes_at_most_466_clocks_and_none_when_it_is_off() {
    let table: Vec<u8> = [0x01, 0x00, 0x90].repeat(20);
    let mut bus = bus_with(&table, Video::Ntsc);
    stop_time(&mut bus);
    let before = bus.clock();
    bus.set_up_hdma();
    bus.run_hdma();
    assert_eq!(bus.clock(), before);
    for channel in 0..8 {
        set_channel(&mut bus, channel, &[0x44, 0xF0, 0x00, 0x80, 0x01, 0, 0, 0x01]);
    }
    bus.store(0x420C, 0xFF);
    bus.set_up_hdma();
    assert_eq!(bus.clock() - before, 18 + 8 * 24);
    let before = bus.clock();
    bus.run_hdma();
    assert_eq!(bus.clock() - before, 466);
}

#[test]
fn enabling_hdma_on_the_cycle_crossing_hdma_at_still_runs_that_line() {
    // Table: 2 lines sending 0x5A, 0xA5 to $2180 (WRAM port), then end.
    let setup = |write_offset: Time| {
        let mut bus = bus_with(&[0x82, 0x5A, 0xA5, 0x00], Video::Ntsc);
        set_channel(&mut bus, 0, &[0x00, 0x80, 0x00, 0x80, 0x01, 0, 0, 0]);
        bus.main_address = 0x10;
        bus.main[0x10] = 0x00;
        // Enable HDMA for line 0 setup, then disable it before line 0's HDMA transfer.
        bus.write(0x420C, 0x01);
        while bus.clock() < at::HDMA_SETUP + 64 {
            bus.idle();
        }
        bus.write(0x420C, 0x00);
        // Advance into line 1 right to `at::HDMA + write_offset`.
        let target = bus.line_end + at::HDMA + write_offset;
        while bus.clock() < target {
            bus.idle();
        }
        bus.pass(target - bus.clock());
        bus.arm();
        // Enable HDMA on a 6-clock cycle starting at `target`, then run one more cycle.
        bus.write(0x420C, 0x01);
        bus.idle();
        bus.main[0x10]
    };

    // Starting 4 clocks before `at::HDMA` ends 2 clocks after it: HDMA runs on line 1.
    assert_eq!(setup(-4), 0x5A);
    // Starting at `at::HDMA` means the idle HDMA slot passed before the write: no transfer.
    assert_eq!(setup(0), 0x00);
}

#[test]
fn hdma_ends_a_dma_on_its_channel_and_only_pauses_the_others() {
    for (hdma, sent) in [(0x01, false), (0x02, true)] {
        let mut bus = bus_with(&[0x7F, 0x00, 0x00], Video::Ntsc);
        stop_time(&mut bus);
        set_channel(&mut bus, 0, &[0x08, 0x80, 0x40, 0x80, 0x01, 0x00, 0x01]);
        for channel in [1, 0].into_iter().filter(|channel| hdma & 1 << channel != 0) {
            // HDMA sends to nothing. On channel 0, it uses the DMA's own registers.
            if channel == 1 {
                set_channel(&mut bus, channel, &[0x00, 0xFF, 0x00, 0x80, 0x01]);
            }
        }
        bus.store(0x420C, hdma);
        bus.set_up_hdma();
        bus.main_address = 0;
        // It comes in the middle of the DMA.
        bus.hdma_at = bus.clock() + 400;
        bus.arm();
        bus.dma.start(1);
        bus.run_dma(8);
        let count =
            bus.dma.read(0x4306).unwrap() as u16 * 256 + bus.dma.read(0x4305).unwrap() as u16;
        assert_eq!(count == 0, sent, "{count}");
        assert!(bus.main_address >= 30, "{}", bus.main_address);
    }
}

#[test]
fn ntsc_frames_have_262_lines_and_every_second_one_is_4_clocks_shorter() {
    for (video, lengths) in [
        (Video::Ntsc, [262 * LINE - 4, 262 * LINE, 262 * LINE - 4, 262 * LINE]),
        (Video::Pal, [312 * LINE; 4]),
    ] {
        let mut bus = bus_with(&[], video);
        let mut starts = Vec::new();
        for frame in 1..=5 {
            let limit = 400 * LINE;
            starts.push(when(&mut bus, limit, |bus| bus.frames == frame).expect("a frame"));
        }
        assert_eq!(starts[0], 225 * LINE);
        let mut found: Vec<Time> = starts.windows(2).map(|pair| pair[1] - pair[0]).collect();
        // V-blank begins before line 240, so a short line is in the time after it.
        if found[0] != lengths[0] {
            found.rotate_left(1);
        }
        assert_eq!(found, lengths);
    }
}

#[test]
fn refresh_is_at_538_and_534_in_turn() {
    let mut bus = bus();
    let mut times = Vec::new();
    while times.len() < 6 {
        let last = bus.last_refresh;
        bus.idle();
        if bus.last_refresh != last {
            times.push(bus.last_refresh - bus.line.start);
        }
    }
    assert_eq!(times, [538, 534, 538, 534, 538, 534]);
}

#[test]
fn refresh_stops_the_processor_for_40_clocks_in_each_line() {
    let mut bus = bus();
    let (clock, cycles) = (bus.clock(), bus.cycles);
    while bus.line.number < 100 {
        bus.idle();
    }
    let took = bus.clock() - clock - 6 * (bus.cycles - cycles) as Time;
    assert_eq!(took, 100 * 40);
}

#[test]
fn the_nmi_flag_is_set_2_clocks_into_v_blank_until_line_0() {
    let mut bus = bus();
    let set_at = when(&mut bus, 300 * LINE, |bus| bus.nmi_flag);
    assert_eq!(set_at, Some(225 * LINE + 2));
    assert_eq!(bus.load(0x4212) & 0x80, 0x80);
    // Nothing enabled it.
    assert!(!bus.interrupts().nmi);
    assert_eq!(when(&mut bus, 300 * LINE, |bus| !bus.nmi_flag), Some(262 * LINE));
    assert_eq!(bus.load(0x4212) & 0x80, 0);
}

#[test]
fn enabling_the_nmi_in_v_blank_gives_one_unless_its_flag_was_read() {
    let mut bus = bus();
    when(&mut bus, 300 * LINE, |bus| bus.nmi_flag);
    set(&mut bus, 0x4200, 0x80);
    assert!(bus.interrupts().nmi);
    bus.acknowledge_nmi();
    assert!(!bus.interrupts().nmi);
    set(&mut bus, 0x4200, 0x00);
    set(&mut bus, 0x4200, 0x80);
    assert!(bus.interrupts().nmi);
    bus.acknowledge_nmi();
    set(&mut bus, 0x4200, 0x00);
    bus.open_bus = 0xFF;
    assert_eq!([bus.load(0x4210), bus.load(0x4210)], [0xF2, 0x72]);
    set(&mut bus, 0x4200, 0x80);
    assert!(!bus.interrupts().nmi);
}

/// When IRQs come in the next clocks. Each one is acknowledged 20 clocks later.
fn irqs(bus: &mut Bus, clocks: Time) -> Vec<Time> {
    let end = bus.clock() + clocks;
    let mut times = Vec::new();
    while let Some(time) = when(bus, end.saturating_sub(bus.clock()), |bus| bus.irq_flag) {
        times.push(time);
        bus.pass(20);
        bus.sync();
        assert_eq!(bus.load(0x4211) & 0x80, 0x80);
        assert!(!bus.irq_flag);
    }
    times
}

fn set_times(bus: &mut Bus, enabled: u8, h: u16, v: u16) {
    for (address, time) in [(0x4207, h), (0x4209, v)] {
        set(bus, address, time as u8);
        set(bus, address + 1, (time >> 8) as u8);
    }
    set(bus, 0x4200, enabled);
}

#[test]
fn irqs_by_h_come_once_in_each_line() {
    for h in [1, 100, 200, 338, 339] {
        let mut bus = bus();
        set_times(&mut bus, 0x10, h, 0);
        let expected: Vec<Time> = (0..5).map(|line| line * LINE + 14 + 4 * Time::from(h)).collect();
        assert_eq!(irqs(&mut bus, 5 * LINE + 8), expected, "{h}");
    }
    // With 0, it is 1374 clocks after the start of the line before.
    let mut bus = bus();
    set_times(&mut bus, 0x10, 0, 0);
    when(&mut bus, 100, |bus| bus.clock() == 50);
    bus.irq_flag = false;
    assert_eq!(irqs(&mut bus, 3 * LINE), [1374, 1374 + LINE, 1374 + 2 * LINE]);
}

#[test]
fn irqs_by_v_come_once_in_a_frame() {
    for (enabled, h, offset) in [(0x20, 77, 10), (0x30, 0, 10), (0x30, 50, 214), (0x30, 339, 1370)]
    {
        let mut bus = bus();
        set_times(&mut bus, enabled, h, 120);
        let first = 120 * LINE + offset;
        assert_eq!(irqs(&mut bus, 262 * LINE), [first], "{enabled:02X} at {h}");
    }
}

#[test]
fn times_that_do_not_come_give_no_irq() {
    for (enabled, h, v) in [(0x10, 340, 0), (0x20, 0, 262), (0x30, 10, 300), (0x00, 10, 10)] {
        let mut bus = bus();
        set_times(&mut bus, enabled, h, v);
        assert_eq!(irqs(&mut bus, 263 * LINE), [], "{enabled:02X} {h} {v}");
    }
}

#[test]
fn turning_irqs_off_clears_the_flag_and_a_read_right_after_it_is_set_does_not() {
    let mut bus = bus();
    set_times(&mut bus, 0x10, 100, 0);
    when(&mut bus, LINE, |bus| bus.irq_flag);
    assert_eq!((bus.load(0x4211) & 0x80, bus.interrupts().irq), (0x80, true));
    set(&mut bus, 0x4200, 0x00);
    assert!(!bus.interrupts().irq);
}

#[test]
fn the_pads_are_read_for_4224_clocks_at_a_multiple_of_256_after_the_last_time() {
    let mut bus = bus();
    set(&mut bus, 0x4200, 0x01);
    bus.pads.set([0x9010, 0x0FF0]);
    let mut last = 225 * LINE + 298;
    for frame in 0..6 {
        let start = when(&mut bus, 300 * LINE, |bus| bus.pads_busy).expect("a start");
        if frame == 0 {
            assert_eq!(start, last);
        }
        let offset = start - bus.line.start;
        assert!((130..=385).contains(&offset) && bus.line.number == 225, "{offset}");
        assert_eq!((start - last) % 256, 0);
        assert_eq!(bus.load(0x4212) & 1, 1);
        last = start;
        assert_eq!(when(&mut bus, 5000, |bus| !bus.pads_busy), Some(start + 4224));
        let read = [0x4218, 0x4219, 0x421A, 0x421B, 0x421C].map(|address| bus.load(address));
        assert_eq!(read, [0x10, 0x90, 0xF0, 0x0F, 0]);
    }
    // Not when it is off.
    set(&mut bus, 0x4200, 0x00);
    assert_eq!(when(&mut bus, 263 * LINE, |bus| bus.pads_busy), None);
}

#[test]
fn h_blank_is_from_dot_274_to_dot_1() {
    let mut bus = bus();
    when(&mut bus, 3 * LINE, |bus| bus.clock() == 2 * LINE);
    let mut changes = Vec::new();
    let mut last = bus.load(0x4212) & 0x40;
    for clock in 0..LINE {
        let now = bus.load(0x4212) & 0x40;
        if now != last {
            changes.push((clock, now));
        }
        last = now;
        bus.pass(1);
        bus.sync();
    }
    assert_eq!((last, changes), (0x40, vec![(4, 0), (1096, 0x40)]));
}

#[test]
fn what_nothing_answers_is_the_last_byte_on_the_bus() {
    let mut bus = bus();
    stop_time(&mut bus);
    bus.write(0x7E_0000, 0x5A);
    assert_eq!(bus.read(0x00_5000), 0x5A);
    assert_eq!(bus.read(0x00_2200), 0x5A);
    assert_eq!(bus.read(0x00_6000), 0x5A);
    assert_eq!(bus.read(0x00_4016) & 0xFC, 0x58);
    bus.open_bus = 0xFF;
    assert_eq!(bus.read(0x00_4017) & 0xFC, 0xFC);
    bus.open_bus = 0x00;
    assert_eq!(bus.read(0x00_4017) & 0xFC, 0x1C);
}

#[test]
fn the_port_for_main_memory_goes_through_all_of_it() {
    let mut bus = bus();
    stop_time(&mut bus);
    for (address, value) in [(0x2181, 0xFF), (0x2182, 0xFF), (0x2183, 0xFF)] {
        set(&mut bus, address, value);
    }
    set(&mut bus, 0x2180, 0x12);
    set(&mut bus, 0x2180, 0x34);
    assert_eq!((bus.load(0x7F_FFFF), bus.load(0x00_0000)), (0x12, 0x34));
}

#[test]
fn the_sound_ports_repeat_up_to_217f_and_are_apart_for_each_side() {
    let mut bus = bus();
    let ready = when(&mut bus, 100 * LINE, |bus| bus.load(0x2140) == 0xAA);
    assert!(ready.is_some());
    when(&mut bus, LINE, |_| false);
    assert_eq!([bus.load(0x217D), bus.load(0x2141)], [0xBB, 0xBB]);
    set(&mut bus, 0x2141, 0x01);
    assert_eq!(bus.load(0x2141), 0xBB);
}

#[test]
fn a_chip_that_has_the_cartridge_leaves_nothing_to_the_plain_map() {
    for (kind, sub, size) in [
        (0x35, 0, 0x10_0000),
    ] {
        let mut file = rom(size, Map::LoRom, kind, 5);
        file[0x7FBF] = sub;
        let bus = bus_of(&file, Video::Ntsc);
        let places = bus.places_vec();
        for (page, place) in places.iter().enumerate() {
            let address = page << PAGE_BITS;
            assert!(!matches!(place, Place::Rom(_) | Place::Ram(_)), "{kind:02X}: {address:06X}");
        }
        let is_chips =
            |place: &Place| matches!(place, Place::Chip | Place::ChipRom(_));
        assert!(places.iter().any(is_chips));
        assert!(places.contains(&Place::Open), "{kind:02X}");
    }
}

#[test]
fn a_game_without_a_chip_has_no_time_for_one() {
    let bus = bus();
    assert!(bus.chip.is_none() && bus.chip_at == NEVER);
    let is_chips =
        |place: &Place| matches!(place, Place::Chip | Place::ChipRom(_));
    assert!(!bus.places_vec().iter().any(is_chips));
}

#[test]
fn two_bytes_of_the_program_are_read_as_one_after_the_other_also_when_something_is_due() {
    let data: Vec<u8> = (0..0x8000_u32).map(|at| ((at * 0x9D) >> 3) as u8).collect();
    let mut bus = bus_with(&data, Video::Ntsc);
    // Each line, an HDMA from the ROM changes main memory where a program can be.
    set_channel(&mut bus, 7, &[0x00, 0x80, 0x00, 0x80, 0x01]);
    set(&mut bus, 0x420C, 0x80);
    set(&mut bus, 0x4207, 0x50);
    set(&mut bus, 0x4200, 0xB0);
    let (mut seed, mut changed, mut at_once) = (1_u32, 0, 0);
    let mut random = |below: u32| {
        seed = seed.wrapping_mul(0x915F_77F5).wrapping_add(0x3C6E_F35F);
        (seed >> 12) % below
    };
    for _ in 0..12_000 {
        if random(8) == 0 {
            set(&mut bus, 0x420D, random(2) as u8);
        }
        if random(50) == 0 {
            // A DMA to main memory, which starts after one more cycle.
            set_channel(&mut bus, 0, &[0x00, 0x80, random(256) as u8, 0x80, 0x01, 8, 0]);
            set(&mut bus, 0x420B, 0x01);
        }
        // Where both can change it, the start of memory, the ROM, all else, and the ends of pages.
        let port = bus.main_address;
        let address = match random(6) {
            0 | 1 => 0x7E_0000 + port.saturating_sub(random(3)) % 0xFFFF,
            2 => random(0x2000),
            3 => [0x00_8000, 0x80_8000][random(2) as usize] + random(0x8000),
            4 => random(0x800) << 13 | 0x1FFF,
            _ => [0x00_4016, 0x00_4210, 0x00_5000, 0x7F_FFFE][random(4) as usize],
        };
        let high = address & 0xFF_0000 | (address + 1) & 0xFFFF;
        let mut one = bus.clone();
        let in_memory = (address >> 16 == 0x7E).then_some(address as usize & 0xFFFF);
        let was = in_memory.map(|at| [bus.main[at], bus.main[at + 1]]);
        let is_plain =
            matches!(bus.place_at((address >> PAGE_BITS) as usize), Place::Main(_) | Place::Rom(_));
        let quiet = bus.clock() + (bus.clocks(address) as Time) < bus.next;
        at_once += u32::from(is_plain && quiet && address & OFFSET != OFFSET);
        let bytes = [one.read(address), one.read(high)];
        changed += u32::from(was.is_some_and(|was| was != bytes));
        assert_eq!(bus.read_program(address, high).to_le_bytes(), bytes, "{address:06X}");
        assert_eq!((bus.clock(), bus.cycles, bus.open_bus), (one.clock(), one.cycles, one.open_bus));
        assert_eq!((bus.next, bus.event, bus.frames), (one.next, one.event, one.frames));
        assert_eq!((bus.nmi_flag, bus.irq_flag), (one.nmi_flag, one.irq_flag));
        assert_eq!((&bus.dma, bus.main_address), (&one.dma, one.main_address));
        assert!(bus.main == one.main, "{address:06X}");
        (0..random(6)).for_each(|_| bus.idle());
    }
    // There were many of both kinds, and some bytes changed before they were read.
    assert!(changed > 20 && at_once > 3000, "{changed} {at_once}");
}

#[test]
fn blocks_that_dma_keeps_in_memory_are_the_same_as_each_byte() {
    let mut file = rom(0x10_0000, Map::LoRom, 0x15, 0);
    file[0x7FBD] = 6;
    let mut random = 0x1234_5678u32;
    let mut below = |end: u32| {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        (random % end) as u8
    };
    let mut buses = [true, false].map(|exact| {
        let mut bus = bus_of(&file, Video::Ntsc);
        bus.exact = exact;
        stop_time(&mut bus);
        for (at, byte) in bus.main.iter_mut().enumerate() {
            *byte = (at >> 8) as u8 ^ at as u8;
        }
        bus
    });
    let mut changed = 0;
    for turn in 0..400 {
        // M7A times M7B is what is copied to memory.
        let factors = [below(256), below(128), below(256)];
        let bank = [0x70, 0x71, 0x7E, 0x7F, 0x00, 0x02][usize::from(below(6))];
        let (low, high, count) = (below(256), below(256), [below(256), below(24)]);
        let (port, control) = match below(2) {
            0 => (0x34 + below(3), 0x80 | [0x00, 0x02, 0x08, 0x10][usize::from(below(4))]),
            _ => (0x80, [0x00, 0x02, 0x08, 0x10][usize::from(below(4))]),
        };
        let to = [below(256), below(256), below(2)];
        let before = buses[1].main.clone();
        for bus in &mut buses {
            for (register, value) in [(0x1B, factors[0]), (0x1B, factors[1]), (0x1C, factors[2])] {
                bus.write_b(register, value);
            }
            (0..3).for_each(|at| bus.write_b(0x81 + at, to[usize::from(at)]));
            set_channel(bus, 0, &[control, port, low, high, bank, count[0], count[1]]);
            bus.dma.start(0x01);
            bus.run_dma(6);
        }
        changed += usize::from(before != buses[1].main);
        let [slow, fast] = &mut buses;
        assert!(slow.main == fast.main, "turn {turn}, port {port:02X}, control {control:02X}, bank {bank:02X}");
        assert!(slow.cartridge.memories().1 == fast.cartridge.memories().1, "RAM in turn {turn}");
        assert_eq!((slow.clock(), slow.open_bus, slow.main_address), (fast.clock(), fast.open_bus, fast.main_address));
        assert!((0..8).all(|at| slow.dma.read(0x4300 + at) == fast.dma.read(0x4300 + at)));
    }
    assert!(changed > 150, "{changed}");
    assert!(buses[1].cartridge.memories().1.iter().any(|&byte| byte != 0));
}
