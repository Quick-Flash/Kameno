/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::core::*;
use crate::system::Step;

/// STOP 00; LD A,99; STOP 00 at the entry point.
struct StopRom;

impl Host for StopRom {
    fn rom_read(&mut self, address: u32) -> u8 {
        match address {
            0x100 | 0x104 => 0x10,
            0x102 => 0x3e,
            0x103 => 0x99,
            _ => 0,
        }
    }
    fn rom_len(&self) -> u32 {
        0x8000
    }
}

/// Byte 0xab at address 0, zero elsewhere.
struct WrapRom;

impl Host for WrapRom {
    fn rom_read(&mut self, address: u32) -> u8 {
        if address == 0x0000 { 0xab } else { 0x00 }
    }
    fn rom_len(&self) -> u32 {
        0x8000
    }
}

/// A cartridge image with a declared size. When `banked` is set, reads above
/// 0x4000 return the bank number taken from the linear address.
struct TestRom {
    image: std::vec::Vec<u8>,
    len: u32,
    banked: bool,
}

impl TestRom {
    fn image(image: &[u8], len: u32) -> Self {
        TestRom {
            image: image.to_vec(),
            len,
            banked: false,
        }
    }
}

impl Host for TestRom {
    fn rom_read(&mut self, address: u32) -> u8 {
        if self.banked && address >= 0x4000 {
            return (address >> 14) as u8;
        }
        self.image.get(address as usize).copied().unwrap_or(0)
    }
    fn rom_len(&self) -> u32 {
        self.len
    }
}

fn machine(cgb: u8, speed: u8, armed: u8) -> std::boxed::Box<Gb<StopRom>> {
    machine_with(StopRom, cgb, speed, armed)
}

fn machine_with<H: Host>(host: H, cgb: u8, speed: u8, armed: u8) -> std::boxed::Box<Gb<H>> {
    let mut gb = std::boxed::Box::new(Gb::new(host));
    gb.cpu_reg.pc = 0x100;
    gb.io.boot = 1;
    gb.io.joyp = 0x3f;
    gb.direct.joypad = 0xff;
    gb.io.timer.div = 0xab;
    gb.counter.div_count = 0xe0;
    gb.cgb.cgb_mode = cgb != 0;
    gb.cgb.double_speed = speed;
    gb.cgb.double_speed_prep = armed != 0;
    gb
}

fn switch_consumes_padding(speed: u8) {
    let mut gb = machine(1, speed, 1);
    assert_eq!(gb.step(), Step::Executed);
    assert_eq!(gb.cgb.double_speed, speed ^ 1);
    assert!(!gb.cgb.double_speed_prep);
    assert_eq!({ gb.cpu_reg.pc }, 0x102);
    assert_eq!(gb.divider(), 0);
}

#[test]
fn normal_to_double_speed_consumes_stop_padding() {
    switch_consumes_padding(0);
}

#[test]
fn double_to_normal_speed_consumes_stop_padding() {
    switch_consumes_padding(1);
}

#[test]
fn dmg_stop_resets_divider() {
    let mut gb = machine(0, 0, 0);
    gb.step();
    assert_eq!(gb.divider(), 0);
}

#[test]
fn stopped_cpu_does_not_execute_without_input_wake() {
    let mut gb = machine(0, 0, 0);
    gb.step();
    for _ in 0..3 {
        assert_eq!(gb.step(), Step::Stopped);
    }
    assert_eq!(gb.cpu_reg.a, 0);
    assert_eq!({ gb.cpu_reg.pc }, 0x102);
    assert_eq!(gb.divider(), 0);
}

#[test]
fn stopped_frame_call_returns_without_fabricating_a_frame() {
    let mut gb = machine(0, 0, 0);
    gb.run_frame();
    assert!(!gb.flags.gb_frame);
    assert_eq!({ gb.cpu_reg.pc }, 0x102);
    assert_eq!(gb.divider(), 0);
}

#[test]
fn selected_button_wakes_and_allows_stop_reentry() {
    let mut gb = machine(0, 0, 0);
    gb.io.joyp = 0x1f;
    gb.step();
    gb.direct.joypad = 0xfe;
    assert_eq!(gb.step(), Step::Executed);
    assert_eq!(gb.cpu_reg.a, 0x99);
    assert_eq!(gb.io.interrupt.flag & Interrupt::Joypad.mask(), 0x10);
    gb.direct.joypad = 0xff;
    gb.step();
    assert_eq!({ gb.cpu_reg.pc }, 0x106);
    assert_eq!(gb.step(), Step::Stopped);
    assert_eq!(gb.divider(), 0);
}

#[test]
fn unselected_input_and_nonjoypad_irq_do_not_wake_stop() {
    let mut gb = machine(0, 0, 0);
    gb.io.joyp = 0x1f;
    gb.step();
    gb.direct.joypad = 0xef; // Right, with only buttons selected.
    gb.io.interrupt.enable = Interrupt::VBlank.mask();
    gb.io.interrupt.flag = Interrupt::VBlank.mask();
    assert_eq!(gb.step(), Step::Stopped);
    assert_eq!(gb.cpu_reg.a, 0);
    assert_eq!(gb.divider(), 0);
}

#[test]
fn either_selected_input_group_can_wake_stop() {
    for (select, physical) in [(0x0f, 0xfe), (0x0f, 0xef), (0x2f, 0xef)] {
        let mut gb = machine(0, 0, 0);
        gb.io.joyp = select;
        gb.step();
        gb.direct.joypad = physical;
        assert_eq!(gb.step(), Step::Executed);
        assert_eq!(gb.cpu_reg.a, 0x99);
    }
}

#[test]
fn held_button_enters_halt_and_suppresses_armed_switch() {
    let mut gb = machine(1, 0, 1);
    gb.io.joyp = 0x1e;
    gb.direct.joypad = 0xfe;
    gb.step();
    assert_eq!(gb.cgb.double_speed, 0);
    assert!(gb.cgb.double_speed_prep);
    assert_eq!(gb.divider(), 0xabe4);
    assert_eq!(gb.step(), Step::Advanced);
    assert_eq!(gb.cpu_reg.a, 0);
    gb.io.interrupt.enable = Interrupt::VBlank.mask();
    gb.io.interrupt.flag = Interrupt::VBlank.mask();
    assert_eq!(gb.step(), Step::Executed);
    assert_eq!(gb.cpu_reg.a, 0x99);
}

#[test]
fn pending_interrupt_uses_one_byte_stop_without_input_wake() {
    let mut gb = machine(0, 0, 0);
    gb.io.interrupt.enable = Interrupt::VBlank.mask();
    gb.io.interrupt.flag = Interrupt::VBlank.mask();
    gb.step();
    assert_eq!({ gb.cpu_reg.pc }, 0x101);
    assert_eq!(gb.divider(), 0);
    assert_eq!(gb.step(), Step::Stopped);
}

#[test]
fn speed_switch_wait_advances_devices_without_retiring_opcodes() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 1);
        gb.step();
        let before = gb.counter.speed_switch_remaining;
        assert_ne!(before, 0);
        assert_eq!(gb.step(), Step::Advanced);
        assert!(gb.counter.speed_switch_remaining < before);
        assert_eq!({ gb.cpu_reg.pc }, 0x102);
        assert_eq!(gb.cpu_reg.a, 0);
        gb.io.interrupt.enable = Interrupt::VBlank.mask();
        gb.io.interrupt.flag = Interrupt::VBlank.mask();
        assert_eq!(gb.step(), Step::Executed);
        assert_eq!(gb.cpu_reg.a, 0x99);
        assert_eq!(gb.counter.speed_switch_remaining, 0);
    }
}

#[test]
fn key1_arms_and_disarms_only_with_bit_zero() {
    let mut gb = machine(1, 0, 0);
    gb.write(0xff4d, 0xff);
    assert!(gb.cgb.double_speed_prep);
    assert_eq!(gb.cgb.double_speed, 0);
    assert_eq!({ gb.read(0xff4d) }, 0x7f);
    gb.write(0xff4d, 0xfe);
    assert!(!gb.cgb.double_speed_prep);
    assert_eq!({ gb.read(0xff4d) }, 0x7e);
}

#[test]
fn nop_clock_domains_follow_cpu_speed() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 0);
        gb.cpu_reg.pc = 0x200;
        gb.io.timer.div = 0;
        gb.counter.div_count = 0;
        gb.io.lcd.lcdc = LCDC_ENABLE;
        gb.io.lcd.stat = IO_STAT_MODE_OAM_SCAN;
        gb.io.timer.tac = 0x05;
        gb.flags.lcd_blank = true;
        for _ in 0..64 {
            gb.step();
        }
        assert_eq!(gb.divider(), 256);
        assert_eq!(gb.io.timer.tima, 16);
        assert_eq!(gb.counter.lcd_count, 256 >> speed);
    }
}

#[test]
fn unarmed_stop_does_not_change_cpu_speed() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 0);
        gb.step();
        assert_eq!(gb.cgb.double_speed, speed);
    }
}

#[test]
fn reset_clears_stop_and_speed_transition_state() {
    let mut gb = machine(1, 0, 1);
    gb.step();
    assert_ne!(gb.counter.speed_switch_remaining, 0);
    gb.reset();
    assert_eq!(gb.counter.speed_switch_remaining, 0);
    assert_eq!(gb.counter.stop_state, 0);
    assert!(!gb.counter.stop_requested);
}

#[test]
fn read16_at_ffff_takes_high_byte_from_address_zero() {
    let mut gb = machine_with(WrapRom, 0, 0, 0);
    gb.io.interrupt.enable = 0x5c;
    let value = gb.read16(0xffff);
    assert_eq!(value, 0xab5c);
}

#[test]
fn read32_in_rtc_bank_repeats_the_selected_register_byte() {
    let mut gb = machine(0, 0, 0);
    gb.cart.mbc = Mbc::Mbc3;
    gb.cart.has_ram = true;
    gb.cart.ram_enabled = true;
    gb.cart.mode_select = true;
    gb.cart.ram_bank_reg = 0x08;
    gb.cart.rtc_latched[0] = 0x2a;
    let byte = gb.read(0xa000);
    let word = gb.read32(0xa000);
    assert_eq!(byte, 0x2a);
    assert_eq!(word, u32::from_le_bytes([byte; 4]));
}

#[test]
fn rtc_bank_reads_and_writes_stay_inside_the_registers() {
    let mut gb = machine(0, 0, 0);
    gb.cart.mbc = Mbc::Mbc3;
    gb.cart.has_ram = true;
    gb.cart.ram_enabled = true;
    gb.cart.ram_bank_reg = 0x0c;
    gb.cart.rtc_latched[4] = 0x41;
    assert_eq!(gb.read16(0xa000), 0x4141);
    for bank in 0x0d..=0x0f {
        gb.cart.ram_bank_reg = bank;
        gb.write(0xa000, 0x12);
        assert_eq!(gb.read(0xa000), 0xff);
    }
    assert_eq!(gb.cart.rtc_real, [0; 5]);
}

impl<H: Host> Gb<H> {
    fn divider(&mut self) -> u32 {
        u32::from(self.io.timer.div) * 256 + self.counter.div_count
    }
}

/// Builds a 32 KiB cartridge image with a valid header checksum.
const fn cartridge_image(mbc: u8, bank_code: u8, ram_code: u8) -> [u8; 0x8000] {
    let mut rom = [0u8; 0x8000];
    rom[0x147] = mbc;
    rom[0x148] = bank_code;
    rom[0x149] = ram_code;
    let mut checksum: u8 = 0;
    let mut i = 0x134;
    while i <= 0x14c {
        checksum = checksum.wrapping_sub(rom[i]).wrapping_sub(1);
        i += 1;
    }
    rom[0x14d] = checksum;
    rom
}

#[test]
fn init_accepts_valid_rom_only_header() {
    let image: [u8; 0x8000] = cartridge_image(0x00, 0x00, 0x00);
    let mut gb = machine_with(TestRom::image(&image, 0x8000), 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::NoError);
}

#[test]
fn init_rejects_rom_shorter_than_header() {
    let mut gb = machine_with(TestRom::image(&[0; 0x100], 0x100), 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::InvalidChecksum);
}

#[test]
fn init_rejects_unknown_mbc_byte() {
    for mbc in [0x04, 0x14] {
        let image = cartridge_image(mbc, 0x00, 0x00);
        let mut gb = machine_with(TestRom::image(&image, 0x8000), 0, 0, 0);
        assert_eq!(gb.init(), GbInitError::CartridgeUnsupported);
    }
}

#[test]
fn init_rejects_out_of_range_bank_count_byte() {
    let image: [u8; 0x8000] = cartridge_image(0x00, 0x09, 0x00);
    let mut gb = machine_with(TestRom::image(&image, 0x8000), 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::CartridgeUnsupported);
}

#[test]
fn init_rejects_out_of_range_ram_size_byte() {
    let image: [u8; 0x8000] = cartridge_image(0x00, 0x00, 0x06);
    let mut gb = machine_with(TestRom::image(&image, 0x8000), 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::CartridgeUnsupported);
}

#[test]
fn init_rejects_rom_smaller_than_declared_banks() {
    let image: [u8; 0x8000] = cartridge_image(0x00, 0x05, 0x00);
    let mut gb = machine_with(TestRom::image(&image, 0x8000), 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::CartridgeUnsupported);
}

/// A machine on MBC `mbc` with bank code `banks` and a 2 MiB image, whose
/// switchable window reads back the selected bank number.
fn banked_machine(mbc: u8, banks: u8) -> std::boxed::Box<Gb<TestRom>> {
    let rom = TestRom {
        image: cartridge_image(mbc, banks, 0x00).to_vec(),
        len: 0x0020_0000,
        banked: true,
    };
    let mut gb = machine_with(rom, 0, 0, 0);
    assert_eq!(gb.init(), GbInitError::NoError);
    gb
}

#[test]
fn mbc1_selects_bank_from_2000_register() {
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x2000, 0x03);
    assert_eq!(gb.read(0x4000), 3);
}

#[test]
fn mbc1_zero_write_aliases_to_bank_1() {
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x2000, 0x00);
    assert_eq!(gb.read(0x4000), 1);
}

#[test]
fn mbc1_zero_low_bits_alias_to_next_bank() {
    // 0x20 written to the low register leaves five zero bits, so bank 1 is used.
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x2000, 0x20);
    assert_eq!(gb.read(0x4000), 1);
}

#[test]
fn mbc1_upper_bits_with_zero_low_bits_alias_to_next_bank() {
    // Upper register 0x20 with a zero low register selects bank 0x20, which
    // aliases to 0x21 because its low five bits are zero.
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x4000, 0x01);
    gb.write(0x2000, 0x00);
    assert_eq!(gb.read(0x4000), 0x21);
}

#[test]
fn mbc1_selection_is_masked_to_rom_size() {
    let mut gb = banked_machine(0x01, 0x01);
    gb.write(0x2000, 0x05);
    assert_eq!(gb.read(0x4000), 1);
}

#[test]
fn mbc3_selects_bank_from_2000_register() {
    let mut gb = banked_machine(0x11, 0x06);
    gb.write(0x2000, 0x03);
    assert_eq!(gb.read(0x4000), 3);
}

#[test]
fn mbc3_zero_write_aliases_to_bank_1() {
    let mut gb = banked_machine(0x11, 0x06);
    gb.write(0x2000, 0x00);
    assert_eq!(gb.read(0x4000), 1);
}

#[test]
fn mbc3_selection_is_masked_to_rom_size() {
    let mut gb = banked_machine(0x11, 0x01);
    gb.write(0x2000, 0x05);
    assert_eq!(gb.read(0x4000), 1);
}

#[test]
fn mbc5_selects_bank_from_2000_register() {
    let mut gb = banked_machine(0x19, 0x06);
    gb.write(0x2000, 0x03);
    assert_eq!(gb.read(0x4000), 3);
}

#[test]
fn mbc5_zero_write_selects_bank_0_without_aliasing() {
    let mut gb = banked_machine(0x19, 0x06);
    gb.write(0x2000, 0x01);
    gb.write(0x2000, 0x00);
    // Bank 0 is read through the switchable window at offset 0: the callback
    // returns the image byte there, which is 0.
    assert_eq!(gb.read(0x4000), 0);
}

#[test]
fn mbc5_selection_is_masked_to_rom_size() {
    let mut gb = banked_machine(0x19, 0x01);
    gb.write(0x2000, 0x07);
    assert_eq!(gb.read(0x4000), 3);
}

#[test]
fn two_instances_own_independent_state() {
    let mut first = banked_machine(0x01, 0x06);
    let mut second = banked_machine(0x19, 0x06);
    first.write(0x2000, 0x05);
    second.write(0x2000, 0x07);
    first.wram[0] = 0x11;
    second.wram[0] = 0x22;
    assert_eq!(first.read(0x4000), 5);
    assert_eq!(second.read(0x4000), 7);
    assert_eq!((first.wram[0], second.wram[0]), (0x11, 0x22));
    assert_eq!(first.cart.mbc, Mbc::Mbc1);
    assert_eq!(second.cart.mbc, Mbc::Mbc5);
}

#[test]
fn apu_divider_edges_keep_length_rate_at_both_cpu_speeds() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 0);
        gb.io.timer.div = 0;
        gb.counter.div_count = 0;
        gb.write(0xff26, 0x80);
        gb.write(0xff12, 8);
        gb.write(0xff11, 63);
        gb.write(0xff14, 0xc0);
        gb.tick_timer((8192 << speed) - 1);
        assert_eq!(gb.read(0xff26) & 1, 1);
        gb.tick_timer(1);
        assert_eq!(gb.read(0xff26) & 1, 0);
    }
}

#[test]
fn div_reset_clocks_apu_only_when_selected_divider_bit_falls() {
    for speed in [0, 1] {
        for high in [false, true] {
            let mut gb = machine(1, speed, 0);
            gb.write(0xff26, 0x80);
            gb.write(0xff12, 8);
            gb.write(0xff11, 63);
            gb.write(0xff14, 0xc0);
            gb.io.timer.div = if high { 0x10 << speed } else { 0 };
            gb.counter.div_count = 0;
            gb.write(0xff04, 0);
            assert_eq!(gb.read(0xff26) & 1, u8::from(!high));
        }
    }
}

fn dma_machine() -> std::boxed::Box<Gb<WrapRom>> {
    let mut gb = machine_with(WrapRom, 1, 0, 0);
    gb.reset();
    gb.io.lcd.lcdc = 0;
    for (index, byte) in gb.wram[..48].iter_mut().enumerate() {
        *byte = index as u8 + 1;
    }
    gb.write(0xff51, 0xc0);
    gb.write(0xff52, 0x0f);
    gb.write(0xff53, 0x60);
    gb.write(0xff54, 0x0f);
    gb
}

#[test]
fn cgb_dma_masks_low_address_bits_and_continues_from_next_block() {
    let mut gb = dma_machine();
    gb.write(0xff55, 0);
    assert_eq!(&gb.vram[..16], &gb.wram[..16]);
    assert_eq!(gb.cgb.dma_source, 0xc010);
    assert_eq!(gb.cgb.dma_dest, 0x6010);
    gb.write(0xff55, 0);
    assert_eq!(&gb.vram[..32], &gb.wram[..32]);
    assert_eq!(gb.read(0xff55), 0xff);
}

#[test]
fn cgb_hdma_with_lcd_off_copies_one_block_and_can_cancel() {
    let mut gb = dma_machine();
    gb.write(0xff55, 0x83);
    assert_eq!(gb.read(0xff55), 2);
    assert_eq!(&gb.vram[..16], &gb.wram[..16]);
    assert_eq!(&gb.vram[16..32], &[0; 16]);
    gb.write(0xff55, 0);
    assert_eq!(gb.read(0xff55), 0x80);
    assert_eq!(&gb.vram[16..32], &[0; 16]);
}

#[test]
fn cgb_hdma_started_during_hblank_copies_first_block_immediately() {
    let mut gb = dma_machine();
    gb.io.lcd.lcdc = LCDC_ENABLE;
    gb.io.lcd.stat = IO_STAT_MODE_HBLANK;
    gb.counter.lcd_count = 300;
    gb.write(0xff55, 0x83);
    assert_eq!(gb.read(0xff55), 2);
    assert_eq!(&gb.vram[..16], &gb.wram[..16]);
    assert_eq!(&gb.vram[16..32], &[0; 16]);
}

#[test]
fn cgb_dma_destination_wrap_stops_at_full_address_overflow() {
    for (high, expected) in [(0xdf, 17), (0xff, 0)] {
        let mut gb = dma_machine();
        gb.write(0xff53, high);
        gb.write(0xff54, 0xff);
        gb.write(0xff55, 1);
        assert_eq!(gb.vram[0], expected);
        assert_eq!(&gb.vram[0x1ff0..0x2000], &gb.wram[..16]);
        assert_eq!(gb.read(0xff55), 0xff);
    }
}

#[test]
fn cgb_dma_address_registers_are_write_only() {
    let mut gb = dma_machine();
    for address in 0xff51..=0xff54 {
        assert_eq!(gb.read(address), 0xff);
    }
}

#[test]
fn mbc1_mode_one_maps_both_rom_windows() {
    // Mooneye mbc1/rom_16Mb: mode 1 selects 00/20/40/60 below
    // 4000; the upper window keeps both bank registers in either mode.
    let mut gb = banked_machine(0x01, 0x06);
    for high in 0..4u8 {
        gb.write(0x4000, high);
        for low in 0..32u8 {
            gb.write(0x2000, low);
            for mode in [0, 1] {
                gb.write(0x6000, mode);
                assert_eq!(gb.read(0x2000), if mode == 0 { 0 } else { high << 5 });
                assert_eq!(gb.read(0x4000), (high << 5) | low.max(1));
            }
        }
    }
}

#[test]
fn mbc1_mode_one_word_and_dma_reads_match_byte_mapping() {
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x4000, 2);
    gb.write(0x2000, 3);
    gb.write(0x6000, 1);
    assert_eq!(gb.read16(0x2000), 0x4040);
    assert_eq!(gb.read32(0x2000), 0x40404040);
    assert_eq!(gb.read16(0x4000), 0x4343);
    assert_eq!(gb.read32(0x4000), 0x43434343);
}

#[test]
fn mbc1_wide_reads_resolve_each_side_of_rom_window_boundary() {
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x4000, 1);
    gb.write(0x2000, 3);
    gb.write(0x6000, 1);
    assert_eq!(gb.read16(0x3fff), 0x2320);
    assert_eq!(gb.read32(0x3ffe), 0x23232020);
    gb.vram[0] = 0xab;
    gb.vram[1] = 0xcd;
    assert_eq!(gb.read16(0x7fff), 0xab23);
    assert_eq!(gb.read32(0x7ffe), 0xcdab2323);
}

#[test]
fn mbc1_mode_one_masks_lower_window_to_cartridge_size() {
    for size in 0x00..=0x06 {
        let mut gb = banked_machine(0x01, size);
        gb.write(0x4000, 3);
        gb.write(0x2000, 2);
        gb.write(0x6000, 1);
        let mask = ((2u16 << size) - 1) as u8;
        assert_eq!(gb.read(0x2000), 0x60 & mask);
        assert_eq!(gb.read(0x4000), 0x62 & mask);
    }
}

#[test]
fn mbc1_mode_one_mapping_survives_save_restore() {
    let mut gb = banked_machine(0x01, 0x06);
    gb.write(0x4000, 1);
    gb.write(0x2000, 3);
    gb.write(0x6000, 1);
    let mut snapshot = std::vec::Vec::new();
    gb.save_state(&mut snapshot).unwrap();
    gb.write(0x4000, 0);
    gb.write(0x2000, 1);
    gb.write(0x6000, 0);
    gb.load_state(&snapshot).unwrap();
    assert_eq!(gb.read32(0x2000), 0x20202020);
    assert_eq!(gb.read32(0x4000), 0x23232323);
}

#[test]
fn mbc1_cgb_dma_uses_selected_bank_in_each_rom_window() {
    for (source, expected) in [(0x20, 0x40), (0x40, 0x43)] {
        let mut gb = banked_machine(0x01, 0x06);
        gb.write(0x4000, 2);
        gb.write(0x2000, 3);
        gb.write(0x6000, 1);
        gb.cgb.cgb_mode = true;
        gb.write(0xff51, source);
        gb.write(0xff52, 0);
        gb.write(0xff53, 0x80);
        gb.write(0xff54, 0);
        gb.write(0xff55, 0);
        assert_eq!(&gb.vram[..16], &[expected; 16]);
    }
}

#[test]
fn a_frame_run_in_slices_equals_a_whole_one() {
    // Counts in work RAM forever, with the timer's interrupt on.
    let mut image = std::vec![0u8; 0x8000];
    image[0x50] = 0xd9; // reti
    image[0x100..0x111].copy_from_slice(&[
        0x3e, 0x05, 0xe0, 0x07, 0x3e, 0x04, 0xe0, 0xff, 0xfb, // TAC = 5, IE = timer, EI
        0x21, 0x00, 0xc0, 0x34, 0x2c, 0x18, 0xfc, 0x00, // inc (hl); inc l; jr
    ]);
    let machine = || {
        let mut gb = Gb::new(TestRom::image(&image, 0x8000));
        gb.reset();
        gb
    };
    let (mut whole, mut sliced) = (machine(), machine());
    for _ in 0..10 {
        whole.run_frame();
        sliced.flags.gb_frame = false;
        let mut slices = 1;
        while !sliced.run_lines(9) {
            slices += 1;
        }
        assert!((15..=19).contains(&slices), "{slices}");
        assert_eq!(whole.wram[..256], sliced.wram[..256]);
        assert_eq!(whole.cpu_reg.pc, sliced.cpu_reg.pc);
        assert_eq!((whole.io.timer.tima, whole.io.timer.div), (sliced.io.timer.tima, sliced.io.timer.div));
    }
    assert_ne!(whole.wram[0], 0);
}
