/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::core::IoReg;
use crate::core::*;
use crate::system::{self, Step};

fn rom(_gb: &mut gb_s, address: u32) -> u8 {
    match address {
        0x100 | 0x104 => 0x10, // STOP 00; LD A,99; STOP 00
        0x102 => 0x3e,
        0x103 => 0x99,
        _ => 0,
    }
}

fn machine(cgb: u8, speed: u8, armed: u8) -> std::boxed::Box<gb_s> {
    let mut gb = std::boxed::Box::new(unsafe { ::core::mem::zeroed::<gb_s>() });
    gb.gb_rom_read = Some(rom);
    gb.cpu_reg.pc.reg = 0x100;
    gb.hram_io[IO_BOOT as usize] = IoReg(1);
    gb.hram_io[IO_JOYP as usize] = IoReg(0x3f);
    gb.direct.joypad = 0xff;
    gb.hram_io[IO_DIV as usize] = IoReg(0xab);
    gb.counter.div_count = 0xe0;
    gb.cgb.cgbMode = cgb;
    gb.cgb.doubleSpeed = speed;
    gb.cgb.doubleSpeedPrep = armed;
    gb
}

fn divider(gb: &gb_s) -> u32 {
    u32::from(gb.hram_io[IO_DIV as usize].0) * 256 + gb.counter.div_count as u32
}

fn step(gb: &mut gb_s) -> Step {
    // SAFETY: every test owns this initialized mapped state exclusively; its
    // immutable ROM callback covers the complete address space being fetched.
    unsafe { system::step(gb) }
}

fn switch_consumes_padding(speed: u8) {
    let mut gb = machine(1, speed, 1);
    assert_eq!(step(&mut gb), Step::Executed);
    assert_eq!(gb.cgb.doubleSpeed, speed ^ 1);
    assert_eq!(gb.cgb.doubleSpeedPrep, 0);
    assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x102);
    assert_eq!(divider(&gb), 0);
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
    step(&mut gb);
    assert_eq!(divider(&gb), 0);
}

#[test]
fn stopped_cpu_does_not_execute_without_input_wake() {
    let mut gb = machine(0, 0, 0);
    step(&mut gb);
    for _ in 0..3 {
        assert_eq!(step(&mut gb), Step::Stopped);
    }
    assert_eq!(gb.cpu_reg.a, 0);
    assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x102);
    assert_eq!(divider(&gb), 0);
}

#[test]
fn stopped_frame_call_returns_without_fabricating_a_frame() {
    let mut gb = machine(0, 0, 0);
    unsafe { gb_run_frame(&mut *gb) };
    assert!(!gb.flags.gb_frame);
    assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x102);
    assert_eq!(divider(&gb), 0);
}

#[test]
fn selected_button_wakes_and_allows_stop_reentry() {
    let mut gb = machine(0, 0, 0);
    gb.hram_io[IO_JOYP as usize] = IoReg(0x1f);
    step(&mut gb);
    gb.direct.joypad = 0xfe;
    assert_eq!(step(&mut gb), Step::Executed);
    assert_eq!(gb.cpu_reg.a, 0x99);
    assert_eq!(gb.hram_io[IO_IF as usize].0 & Interrupt::Joypad.mask() as u8, 0x10);
    gb.direct.joypad = 0xff;
    step(&mut gb);
    assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x106);
    assert_eq!(step(&mut gb), Step::Stopped);
    assert_eq!(divider(&gb), 0);
}

#[test]
fn unselected_input_and_nonjoypad_irq_do_not_wake_stop() {
    let mut gb = machine(0, 0, 0);
    gb.hram_io[IO_JOYP as usize] = IoReg(0x1f);
    step(&mut gb);
    gb.direct.joypad = 0xef; // Right, with only buttons selected.
    gb.hram_io[IO_IE as usize] = IoReg(Interrupt::VBlank.mask());
    gb.hram_io[IO_IF as usize] = IoReg(Interrupt::VBlank.mask());
    assert_eq!(step(&mut gb), Step::Stopped);
    assert_eq!(gb.cpu_reg.a, 0);
    assert_eq!(divider(&gb), 0);
}

#[test]
fn either_selected_input_group_can_wake_stop() {
    for (select, physical) in [(0x0f, 0xfe), (0x0f, 0xef), (0x2f, 0xef)] {
        let mut gb = machine(0, 0, 0);
        gb.hram_io[IO_JOYP as usize] = IoReg(select);
        step(&mut gb);
        gb.direct.joypad = physical;
        assert_eq!(step(&mut gb), Step::Executed);
        assert_eq!(gb.cpu_reg.a, 0x99);
    }
}

#[test]
fn held_button_enters_halt_and_suppresses_armed_switch() {
    let mut gb = machine(1, 0, 1);
    gb.hram_io[IO_JOYP as usize] = IoReg(0x1e);
    gb.direct.joypad = 0xfe;
    step(&mut gb);
    assert_eq!(gb.cgb.doubleSpeed, 0);
    assert_eq!(gb.cgb.doubleSpeedPrep, 1);
    assert_eq!(divider(&gb), 0xabe4);
    assert_eq!(step(&mut gb), Step::Advanced);
    assert_eq!(gb.cpu_reg.a, 0);
    gb.hram_io[IO_IE as usize] = IoReg(Interrupt::VBlank.mask());
    gb.hram_io[IO_IF as usize] = IoReg(Interrupt::VBlank.mask());
    assert_eq!(step(&mut gb), Step::Executed);
    assert_eq!(gb.cpu_reg.a, 0x99);
}

#[test]
fn pending_interrupt_uses_one_byte_stop_without_input_wake() {
    let mut gb = machine(0, 0, 0);
    gb.hram_io[IO_IE as usize] = IoReg(Interrupt::VBlank.mask());
    gb.hram_io[IO_IF as usize] = IoReg(Interrupt::VBlank.mask());
    step(&mut gb);
    assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x101);
    assert_eq!(divider(&gb), 0);
    assert_eq!(step(&mut gb), Step::Stopped);
}

#[test]
fn speed_switch_wait_advances_devices_without_retiring_opcodes() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 1);
        step(&mut gb);
        let before = gb.counter.speed_switch_remaining;
        assert_ne!(before, 0);
        assert_eq!(step(&mut gb), Step::Advanced);
        assert!(gb.counter.speed_switch_remaining < before);
        assert_eq!(unsafe { gb.cpu_reg.pc.reg }, 0x102);
        assert_eq!(gb.cpu_reg.a, 0);
        gb.hram_io[IO_IE as usize] = IoReg(Interrupt::VBlank.mask());
        gb.hram_io[IO_IF as usize] = IoReg(Interrupt::VBlank.mask());
        assert_eq!(step(&mut gb), Step::Executed);
        assert_eq!(gb.cpu_reg.a, 0x99);
        assert_eq!(gb.counter.speed_switch_remaining, 0);
    }
}

#[test]
fn key1_arms_and_disarms_only_with_bit_zero() {
    let mut gb = machine(1, 0, 0);
    unsafe { __gb_write(&mut *gb, 0xff4d, 0xff) };
    assert_eq!(gb.cgb.doubleSpeedPrep, 1);
    assert_eq!(gb.cgb.doubleSpeed, 0);
    assert_eq!(unsafe { __gb_read(&mut *gb, 0xff4d) }, 0x7f);
    unsafe { __gb_write(&mut *gb, 0xff4d, 0xfe) };
    assert_eq!(gb.cgb.doubleSpeedPrep, 0);
    assert_eq!(unsafe { __gb_read(&mut *gb, 0xff4d) }, 0x7e);
}

#[test]
fn nop_clock_domains_follow_cpu_speed() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 0);
        gb.cpu_reg.pc.reg = 0x200;
        gb.hram_io[IO_DIV as usize] = IoReg(0);
        gb.counter.div_count = 0;
        gb.hram_io[IO_LCDC as usize] = IoReg(LCDC_ENABLE);
        gb.hram_io[IO_STAT as usize] = IoReg(IO_STAT_MODE_OAM_SCAN);
        gb.hram_io[IO_TAC as usize] = IoReg(0x05);
        gb.flags.lcd_blank = (true);
        for _ in 0..64 {
            step(&mut gb);
        }
        assert_eq!(divider(&gb), 256);
        assert_eq!(gb.hram_io[IO_TIMA as usize].0, 16);
        assert_eq!(gb.counter.lcd_count, 256 >> speed);
    }
}

#[test]
fn unarmed_stop_does_not_change_cpu_speed() {
    for speed in [0, 1] {
        let mut gb = machine(1, speed, 0);
        step(&mut gb);
        assert_eq!(gb.cgb.doubleSpeed, speed);
    }
}

#[test]
fn reset_clears_stop_and_speed_transition_state() {
    let mut gb = machine(1, 0, 1);
    step(&mut gb);
    assert_ne!(gb.counter.speed_switch_remaining, 0);
    unsafe { gb_reset(&mut *gb) };
    assert_eq!(gb.counter.speed_switch_remaining, 0);
    assert_eq!(gb.counter.stop_state, 0);
    assert!(!gb.counter.stop_requested);
}

fn wrap_rom(_gb: &mut gb_s, address: u32) -> u8 {
    if address == 0x0000 { 0xab } else { 0x00 }
}

#[test]
fn read16_at_ffff_takes_high_byte_from_address_zero() {
    let mut gb = machine(0, 0, 0);
    gb.gb_rom_read = Some(wrap_rom);
    gb.set_interrupt_enable(0x5c);
    // SAFETY: the test owns this mapped machine exclusively.
    let value = unsafe { __gb_read16(&mut gb, 0xffff) };
    assert_eq!(value, 0xab5c);
}

#[test]
fn read32_in_rtc_bank_repeats_the_selected_register_byte() {
    let mut gb = machine(0, 0, 0);
    gb.mbc = Mbc::Mbc3;
    gb.cart_ram = 1;
    gb.enable_cart_ram = 1;
    gb.cart_mode_select = 1;
    gb.cart_ram_bank = 0x08;
    // SAFETY: the union is written through its byte view only.
    unsafe { gb.rtc_latched.bytes[0] = 0x2a };
    // SAFETY: the test owns this mapped machine exclusively.
    let byte = unsafe { __gb_read(&mut gb, 0xa000) };
    let word = unsafe { __gb_read32(&mut gb, 0xa000) };
    assert_eq!(byte, 0x2a);
    assert_eq!(word, u32::from_le_bytes([byte; 4]));
}
