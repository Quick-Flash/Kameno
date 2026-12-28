/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core lifecycle API: initialization, reset, frame execution and host hooks.

use crate::core::*;

impl<H: Host> Gb<H> {
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub fn run_frame(&mut self) {
        self.flags.gb_frame = false;
        'frame: while !self.flags.gb_frame {
            match self.step_stopped() {
                Some(crate::system::Step::Stopped) => break,
                Some(_) => continue,
                None => {}
            }
            // Plain instructions until the frame ends or a STOP: nothing else
            // changes the states `step_stopped` checks.
            loop {
                self.step_cpu::<true>();
                if self.counter.stop_requested {
                    self.finish_stop();
                    continue 'frame;
                }
                if self.flags.gb_frame {
                    break 'frame;
                }
            }
        }
        self.flush_quiet();
    }
    /// Runs about `lines` lines of the frame, or to its end: true. Clear
    /// `flags.gb_frame` before the first call of a frame.
    pub fn run_lines(&mut self, lines: u32) -> bool {
        let place = |gb: &Self| (gb.io.lcd.ly, gb.counter.lcd_off_count / LCD_LINE_CYCLES);
        let (mut last, mut left) = (place(self), lines);
        while !self.flags.gb_frame && left > 0 {
            match self.step_stopped() {
                Some(crate::system::Step::Stopped) => {
                    self.flags.gb_frame = true;
                    break;
                }
                Some(_) => {}
                None => {
                    self.step_cpu::<true>();
                    if self.counter.stop_requested {
                        self.finish_stop();
                    }
                }
            }
            let now = place(self);
            left -= u32::from(now != last);
            last = now;
        }
        self.flush_quiet();
        self.flags.gb_frame
    }
    pub fn colour_hash(&mut self) -> u8 {
        let mut x: u8 = 0;
        let mut i: u16;
        i = ROM_TITLE_START_ADDR as u16;
        while i32::from(i) <= ROM_TITLE_END_ADDR {
            x = x.wrapping_add(self.host.rom_read(u32::from(i)));
            i = i.wrapping_add(1);
        }
        x
    }
    pub fn tick_rtc(&mut self) {}
    pub fn set_rtc(&mut self, time: &Tm) {
        self.counter.quiet_cycles = 0;
        self.cart.rtc_real[0] = time.tm_sec as u8;
        self.cart.rtc_real[1] = time.tm_min as u8;
        self.cart.rtc_real[2] = time.tm_hour as u8;
        self.cart.rtc_real[3] = (time.tm_yday & 0xff) as u8;
        self.cart.rtc_real[4] = (time.tm_yday >> 8) as u8;
    }
    pub fn reset(&mut self) {
        self.counter.stop_requested = false;
        self.counter.stop_state = 0;
        self.counter.speed_switch_remaining = 0;
        self.flags.gb_halt = false;
        self.flags.cpu_locked = false;
        // The boot ROM hands over with interrupts disabled. Source: Gambatte
        // hwtests/undef_ops: writing IE with VBlank already pending must not
        // dispatch before EI (DMG-08 and CGB-C).
        self.flags.gb_ime = false;
        self.cart.reset();
        if !self.host.has_bootrom() {

            let hdr_chk: u8 = u8::from(self.host.rom_read(ROM_HEADER_CHECKSUM_LOC as u32) != 0);
            self.cpu_reg.a = 0x1;
            self.cpu_reg.set_flag(FLAG_Z, 1);
            self.cpu_reg.set_flag(FLAG_N, 0);
            self.cpu_reg.set_flag(FLAG_H, hdr_chk);
            self.cpu_reg.set_flag(FLAG_C, hdr_chk);
            self.cpu_reg.bc = 0x13;
            self.cpu_reg.de = 0xd8;
            self.cpu_reg.hl = 0x14d;
            self.cpu_reg.sp = 0xfffe;
            self.cpu_reg.pc = 0x100;
            self.io.timer.div = 0xab;
            self.io.lcd.lcdc = 0x91;
            self.io.lcd.stat = 0x85;
            self.io.boot = 0x1;
            self.write(0xff26, 0xf1);
            if self.cgb.cgb_mode {
                self.cpu_reg.a = 0x11;
                self.cpu_reg.set_flag(FLAG_Z, 1);
                self.cpu_reg.set_flag(FLAG_N, 0);
                self.cpu_reg.set_flag(FLAG_H, hdr_chk);
                self.cpu_reg.set_flag(FLAG_C, hdr_chk);
                self.cpu_reg.bc = 0;
                self.cpu_reg.de = 0x8;
                self.cpu_reg.hl = 0x7c;
                self.io.timer.div = 0xff;
            }
            self.vram.fill(0);
        } else {
            self.cpu_reg.pc = 0;
            self.io.timer.div = 0;
            self.io.lcd.lcdc = 0;
            self.io.lcd.stat = 0x84;
            self.io.boot = 0;
        }
        self.counter.lcd_count = 0;
        self.counter.div_count = 0;
        self.counter.tima_count = 0;
        self.counter.tima_reload_delay = 0;
        self.counter.tima_reload_cycle = 0;
        self.counter.ime_enable_delay = 0;
        self.counter.serial_count = 0;
        self.counter.rtc_count = 0;
        self.counter.lcd_off_count = 0;
        self.counter.quiet_cycles = 0;
        self.counter.quiet_pending = 0;
        self.direct.joypad = 0xff;
        self.io.joyp = 0xcf;
        self.io.serial.sb = 0;
        self.io.serial.sc = 0x7e;
        if self.cgb.cgb_mode {
            self.io.serial.sc = 0x7f;
        }
        self.io.timer.tima = 0;
        self.io.timer.tma = 0;
        self.io.timer.tac = 0xf8;
        self.io.interrupt.flag = 0xe1;
        self.io.lcd.scy = 0;
        self.io.lcd.scx = 0;
        self.io.lcd.ly = 0;
        self.io.lcd.lyc = 0;
        self.write(0xff47, 0xfc);
        self.write(0xff48, 0xff);
        self.write(0xff49, 0xff);
        self.io.lcd.wy = 0;
        self.io.lcd.wx = 0;
        self.io.interrupt.enable = 0;
        self.io.interrupt.flag = 0xe1;
        self.cgb.double_speed = 0;
        self.cgb.double_speed_prep = false;
        self.cgb.wram_bank = 1;
        self.cgb.wram_bank_offset = WRAM_0_ADDR as u16;
        self.cgb.vram_bank = 0;
        self.cgb.vram_bank_offset = VRAM_ADDR as u16;
        let mut i: i32 = 0;
        while i < 0x20 {
            self.cgb.bg_palette[(i << 1) as usize] = 0x7f;
            self.cgb.oam_palette[(i << 1) as usize] = self.cgb.bg_palette[(i << 1) as usize];
            self.cgb.bg_palette[((i << 1) + 1) as usize] = 0xff;
            self.cgb.oam_palette[((i << 1) + 1) as usize] =
                self.cgb.bg_palette[((i << 1) + 1) as usize];
            i += 1;
        }
        self.cgb.oam_palette_id = 0;
        self.cgb.bg_palette_id = 0;
        self.cgb.oam_palette_inc = false;
        self.cgb.bg_palette_inc = false;
        self.cgb.dma_active = true;
        self.cgb.dma_mode = false;
        self.cgb.dma_size = 0;
        self.cgb.dma_source = 0;
        self.cgb.dma_dest = 0;
    }
    /// Validates the cartridge header read through the host and resets the
    /// machine. The image size comes from [`Host::rom_len`].
    pub fn init(&mut self) -> GbInitError {
        let rom_size = self.host.rom_len();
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
            0, 0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0,
            0, 0, 0,
        ];
        let num_rom_banks_mask: [u16; 9] = [2, 4, 8, 16, 32, 64, 128, 256, 512];
        let num_ram_banks: [u8; 6] = [0, 1, 1, 4, 16, 8];
        let mut x: u8 = 0;
        let mut i: u16;
        i = 0x134;
        while i <= 0x14c {
            x = x
                .wrapping_sub(self.host.rom_read(u32::from(i)))
                .wrapping_sub(1);
            i = i.wrapping_add(1);
        }
        if x != self.host.rom_read(ROM_HEADER_CHECKSUM_LOC as u32) {
            return GbInitError::InvalidChecksum;
        }
        self.cgb.cgb_mode = self.host.rom_read(u32::from(cgb_flag)) & 0x80 != 0;
        let mbc_value: u8 = self.host.rom_read(u32::from(mbc_location));
        let Some(mbc) = cart_mbc.get(usize::from(mbc_value)).copied().flatten() else {
            return GbInitError::CartridgeUnsupported;
        };
        let bank_code: u8 = self.host.rom_read(u32::from(bank_count_location));
        let Some(&bank_count) = num_rom_banks_mask.get(usize::from(bank_code)) else {
            return GbInitError::CartridgeUnsupported;
        };
        if u32::from(bank_count) * 0x4000 > rom_size {
            return GbInitError::CartridgeUnsupported;
        }
        let ram_code: u8 = self.host.rom_read(u32::from(ram_size_location));
        let Some(&ram_banks) = num_ram_banks.get(usize::from(ram_code)) else {
            return GbInitError::CartridgeUnsupported;
        };
        self.cart.mbc = mbc;
        self.cart.rom_bank_mask = bank_count.wrapping_sub(1);
        self.cart.has_ram = cart_ram[usize::from(mbc_value)] != 0;
        self.cart.ram_banks = ram_banks;
        if !self.cart.has_ram || self.cart.ram_banks == 0 {
            self.cart.has_ram = false;
            self.cart.ram_banks = 0;
        }
        if self.cart.mbc == Mbc::Mbc3 {
            self.cart.is_mbc3 = self.cart.rom_bank_mask > 128 || self.cart.ram_banks > 4;
        }
        self.flags.lcd_blank = false;
        self.reset();
        GbInitError::NoError
    }
}
