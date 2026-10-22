/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core lifecycle API: initialization, reset, frame execution and host hooks.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;
use crate::cpu::*;

pub unsafe fn gb_run_frame(gb: &mut gb_s) {
    gb.flags.gb_frame = (false_0 != 0) as bool;
    while !gb.flags.gb_frame {
        if crate::system::step(gb) == crate::system::Step::Stopped {
            return;
        }
    }
}

pub unsafe fn gb_run_frame_dualfetch(gb: &mut gb_s) {
    gb.flags.gb_frame = (false_0 != 0) as bool;
    while !gb.flags.gb_frame {
        __gb_step_cpu(gb);
    }
}

pub unsafe fn gb_init_serial(
    gb: &mut gb_s,
    mut gb_serial_tx: Option<fn(&mut gb_s, u8) -> ()>,
    mut gb_serial_rx: Option<fn(&mut gb_s, &mut u8) -> gb_serial_rx_ret_e>,
) {
    gb.gb_serial_tx = gb_serial_tx;
    gb.gb_serial_rx = gb_serial_rx;
}

pub unsafe fn gb_colour_hash(gb: &mut gb_s) -> u8 {
    let mut x: u8 = 0;
    let mut i: u16 = 0;
    i = ROM_TITLE_START_ADDR as u16;
    while i as i32 <= ROM_TITLE_END_ADDR {
        x = (x as i32
            + gb.gb_rom_read.expect("non-null function pointer")(gb, i as u32)
                as i32) as u8;
        i = i.wrapping_add(1);
    }
    return x;
}

pub unsafe fn gb_set_bootrom(
    gb: &mut gb_s,
    mut gb_bootrom_read: Option<fn(&mut gb_s, u32) -> u8>,
) {
    gb.gb_bootrom_read = gb_bootrom_read;
}

pub unsafe fn gb_tick_rtc(gb: &mut gb_s) {}
pub unsafe fn gb_set_rtc(gb: &mut gb_s, time: &tm) {
    gb.rtc_real.bytes[0] = time.tm_sec as u8;
    gb.rtc_real.bytes[1] = time.tm_min as u8;
    gb.rtc_real.bytes[2] = time.tm_hour as u8;
    gb.rtc_real.bytes[3] =
        (time.tm_yday & 0xff) as u8;
    gb.rtc_real.bytes[4] =
        (time.tm_yday >> 8) as u8;
}

pub unsafe fn gb_reset(gb: &mut gb_s) {
    gb.counter.stop_requested = false;
    gb.counter.stop_state = 0;
    gb.counter.speed_switch_remaining = 0;
    gb.flags.gb_halt = (false_0 != 0) as bool;
    gb.flags.gb_ime = (true_0 != 0) as bool;
    gb.selected_rom_bank = 1;
    gb.cart_ram_bank = 0;
    gb.enable_cart_ram = 0;
    gb.cart_mode_select = 0;
    if gb.gb_bootrom_read.is_none() {
        let mut hdr_chk: u8 = 0;
        hdr_chk = (gb.gb_rom_read.expect("non-null function pointer")(
            gb,
            ROM_HEADER_CHECKSUM_LOC as u32,
        ) as i32
            != 0) as i32 as u8;
        gb.cpu_reg.a = 0x1;
        gb.cpu_reg.f.f_bits.set_z(1);
        gb.cpu_reg.f.f_bits.set_n(0);
        gb.cpu_reg.f.f_bits.set_h(hdr_chk as u8);
        gb.cpu_reg.f.f_bits.set_c(hdr_chk as u8);
        gb.cpu_reg.bc.reg = 0x13;
        gb.cpu_reg.de.reg = 0xd8;
        gb.cpu_reg.hl.reg = 0x14d;
        gb.cpu_reg.sp.reg = 0xfffe;
        gb.cpu_reg.pc.reg = 0x100;
        gb.set_div(0xab);
        gb.set_lcdc(0x91);
        gb.set_stat(0x85);
        gb.set_boot(0x1);
        __gb_write(gb, 0xff26, 0xf1);
        if gb.cgb.cgbMode != 0 {
            gb.cpu_reg.a = 0x11;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(hdr_chk as u8);
            gb.cpu_reg.f.f_bits.set_c(hdr_chk as u8);
            gb.cpu_reg.bc.reg = 0;
            gb.cpu_reg.de.reg = 0x8;
            gb.cpu_reg.hl.reg = 0x7c;
            gb.set_div(0xff);
        }
        gb.vram.fill(0);
    } else {
        gb.cpu_reg.pc.reg = 0;
        gb.set_div(0);
        gb.set_lcdc(0);
        gb.set_stat(0x84);
        gb.set_boot(0);
    }
    gb.counter.lcd_count = 0;
    gb.counter.div_count = 0;
    gb.counter.tima_count = 0;
    gb.counter.tima_reload_delay = 0;
    gb.counter.tima_reload_cycle = 0;
    gb.counter.ime_enable_delay = 0;
    gb.counter.serial_count = 0;
    gb.counter.rtc_count = 0;
    gb.counter.lcd_off_count = 0;
    gb.direct.joypad = 0xff;
    gb.set_joyp(0xcf);
    gb.set_sb(0);
    gb.set_sc(0x7e);
    if gb.cgb.cgbMode != 0 {
        gb.set_sc(0x7f);
    }
    gb.set_tima(0);
    gb.set_tma(0);
    gb.set_tac(0xf8);
    gb.set_interrupt_flag(0xe1);
    gb.set_scy(0);
    gb.set_scx(0);
    gb.set_ly(0);
    gb.set_lyc(0);
    __gb_write(gb, 0xff47, 0xfc);
    __gb_write(gb, 0xff48, 0xff);
    __gb_write(gb, 0xff49, 0xff);
    gb.set_wy(0);
    gb.set_wx(0);
    gb.set_interrupt_enable(0);
    gb.set_interrupt_flag(0xe1);
    gb.cgb.doubleSpeed = 0;
    gb.cgb.doubleSpeedPrep = 0;
    gb.cgb.wramBank = 1;
    gb.cgb.wramBankOffset = WRAM_0_ADDR as u16;
    gb.cgb.vramBank = 0;
    gb.cgb.vramBankOffset = VRAM_ADDR as u16;
    let mut i: i32 = 0;
    while i < 0x20 {
        gb.cgb.BGPalette[(i << 1) as usize] = 0x7f;
        gb.cgb.OAMPalette[(i << 1) as usize] =
            gb.cgb.BGPalette[(i << 1) as usize];
        gb.cgb.BGPalette[((i << 1) + 1) as usize] =
            0xff;
        gb.cgb.OAMPalette[((i << 1) + 1) as usize] =
            gb.cgb.BGPalette[((i << 1) + 1) as usize];
        i += 1;
    }
    gb.cgb.OAMPaletteID = 0;
    gb.cgb.BGPaletteID = 0;
    gb.cgb.OAMPaletteInc = 0;
    gb.cgb.BGPaletteInc = 0;
    gb.cgb.dmaActive = 1;
    gb.cgb.dmaMode = 0;
    gb.cgb.dmaSize = 0;
    gb.cgb.dmaSource = 0;
    gb.cgb.dmaDest = 0;
}

pub unsafe fn gb_init(
    gb: &mut gb_s,
    mut gb_rom_read: Option<fn(&mut gb_s, u32) -> u8>,
    mut gb_rom_read16: Option<fn(&mut gb_s, u32) -> u16>,
    mut gb_rom_read32: Option<fn(&mut gb_s, u32) -> u32>,
    mut gb_cart_ram_read: Option<fn(&mut gb_s, u32) -> u8>,
    mut gb_cart_ram_write: Option<fn(&mut gb_s, u32, u8) -> ()>,
    mut gb_error: Option<fn(&mut gb_s, gb_error_e, u16) -> ()>,
) -> gb_init_error_e {
    let cgb_flag: u16 = 0x143;
    let mbc_location: u16 = 0x147;
    let bank_count_location: u16 = 0x148;
    let ram_size_location: u16 = 0x149;
    let cart_mbc: [Option<Mbc>; 32] = [
        Some(Mbc::RomOnly),
        Some(Mbc::Mbc1),
        Some(Mbc::Mbc1),
        Some(Mbc::Mbc1),
        None,
        Some(Mbc::Mbc2),
        Some(Mbc::Mbc2),
        None,
        Some(Mbc::RomOnly),
        Some(Mbc::RomOnly),
        None,
        Some(Mbc::RomOnly),
        Some(Mbc::RomOnly),
        Some(Mbc::RomOnly),
        None,
        Some(Mbc::Mbc3),
        Some(Mbc::Mbc3),
        Some(Mbc::Mbc3),
        Some(Mbc::Mbc3),
        Some(Mbc::Mbc3),
        None,
        None,
        None,
        None,
        None,
        Some(Mbc::Mbc5),
        Some(Mbc::Mbc5),
        Some(Mbc::Mbc5),
        Some(Mbc::Mbc5),
        Some(Mbc::Mbc5),
        Some(Mbc::Mbc5),
        None,
    ];
    let cart_ram: [u8; 32] = [
        0,
        0,
        1,
        1,
        0,
        1,
        1,
        0,
        1,
        1,
        0,
        0,
        0,
        0,
        0,
        0,
        1,
        0,
        1,
        1,
        0,
        0,
        0,
        0,
        0,
        0,
        1,
        1,
        0,
        0,
        0,
        0,
    ];
    let num_rom_banks_mask: [u16; 9] = [
        2,
        4,
        8,
        16,
        32,
        64,
        128,
        256,
        512,
    ];
    let num_ram_banks: [u8; 6] = [
        0,
        1,
        1,
        4,
        16,
        8,
    ];
    gb.gb_rom_read = gb_rom_read;
    gb.gb_rom_read_16bit = gb_rom_read16;
    gb.gb_rom_read_32bit = gb_rom_read32;
    gb.gb_cart_ram_read = gb_cart_ram_read;
    gb.gb_cart_ram_write = gb_cart_ram_write;
    gb.gb_error = gb_error;
    gb.gb_serial_tx = None;
    gb.gb_serial_rx = None;
    gb.gb_bootrom_read = None;
    let mut x: u8 = 0;
    let mut i: u16 = 0;
    i = 0x134;
    while i as i32 <= 0x14c {
        x = (x as i32
            - gb.gb_rom_read.expect("non-null function pointer")(gb, i as u32)
                as i32
            - 1) as u8;
        i = i.wrapping_add(1);
    }
    if x as i32
        != gb.gb_rom_read.expect("non-null function pointer")(
            gb,
            ROM_HEADER_CHECKSUM_LOC as u32,
        ) as i32
    {
        return GB_INIT_INVALID_CHECKSUM;
    }
    gb.cgb.cgbMode =
        ((gb_rom_read.expect("non-null function pointer")(gb, cgb_flag as u32)
            as i32
            & 0x80)
            >> 7) as u8;
    let mbc_value: u8 =
        gb.gb_rom_read.expect("non-null function pointer")(gb, mbc_location as u32)
            as u8;
    let Some(mbc) = cart_mbc.get(mbc_value as usize).copied().flatten() else {
        return GB_INIT_CARTRIDGE_UNSUPPORTED;
    };
    gb.mbc = mbc;
    gb.num_rom_banks_mask = (num_rom_banks_mask[gb_rom_read.expect("non-null function pointer")(
        gb,
        bank_count_location as u32,
    ) as usize] as i32
        - 1) as u16;
    gb.cart_ram =
        cart_ram[gb_rom_read.expect("non-null function pointer")(gb, mbc_location as u32)
            as usize];
    gb.num_ram_banks = num_ram_banks[gb_rom_read.expect("non-null function pointer")(
        gb,
        ram_size_location as u32,
    ) as usize];
    if gb.cart_ram == 0
        || gb.num_ram_banks == 0
    {
        gb.cart_ram = 0;
        gb.num_ram_banks = 0;
    }
    if gb.mbc == Mbc::Mbc3 {
        gb.flags.cart_is_mbc3 = (gb.num_rom_banks_mask as i32 > 128
                || gb.num_ram_banks as i32 > 4)
                as bool;
    }
    gb.flags.lcd_blank = (false_0 != 0) as bool;
    gb.display.lcd_draw_line = None;
    gb_reset(gb);
    return GB_INIT_NO_ERROR;
}
