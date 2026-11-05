/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper48 {
    pub prg: [u8; 2],
    pub chr2: [u8; 2],
    pub chr1: [u8; 4],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper48 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let last: u8 = m.prg_bank_count.wrapping_sub(1);
        let slast: u8 = m.prg_bank_count.wrapping_sub(2);
        let m = &*self;
        v.load_prgrom_8k(0_u8, (m.prg[0] % m.prg_bank_count) as u16);
        let m = &*self;
        v.load_prgrom_8k(1_u8, (m.prg[1] % m.prg_bank_count) as u16);
        v.load_prgrom_8k(2_u8, slast as u16);
        v.load_prgrom_8k(3_u8, last as u16);
        if self.chr_bank_count == 0 {
            return;
        }
        let m = &*self;
        v.load_chrrom_1k(
            0_u8,
            (m.chr2[0_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(m.chr_bank_count as u32) as u8 as u16,
        );
        let m = &*self;
        v.load_chrrom_1k(
            1_u8,
            (m.chr2[0_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(m.chr_bank_count as u32) as u8 as u16,
        );
        let m = &*self;
        v.load_chrrom_1k(
            2_u8,
            (m.chr2[1_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(m.chr_bank_count as u32) as u8 as u16,
        );
        let m = &*self;
        v.load_chrrom_1k(
            3_u8,
            (m.chr2[1_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(m.chr_bank_count as u32) as u8 as u16,
        );
        let mut i: u8 = 0_u8;
        while i < 4 {
            let m = &*self;
            v.load_chrrom_1k(
                4_u8.wrapping_add(i),
                (m.chr1[i as usize] % m.chr_bank_count) as u16,
            );
            i = i.wrapping_add(1);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if self.mirror & 0x40 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper48 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper48 {
            prg: [0; 2],
            chr2: [0; 2],
            chr1: [0; 4],
            mirror: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe003 {
            32768 => {
                self.prg[0_usize] = data & 0x3f;
                self.update_banks(v);
            }
            32769 => {
                self.prg[1_usize] = data & 0x3f;
                self.update_banks(v);
            }
            32770 => {
                self.chr2[0_usize] = data;
                self.update_banks(v);
            }
            32771 => {
                self.chr2[1_usize] = data;
                self.update_banks(v);
            }
            40960 => {
                self.chr1[0_usize] = data;
                self.update_banks(v);
            }
            40961 => {
                self.chr1[1_usize] = data;
                self.update_banks(v);
            }
            40962 => {
                self.chr1[2_usize] = data;
                self.update_banks(v);
            }
            40963 => {
                self.chr1[3_usize] = data;
                self.update_banks(v);
            }
            49152 => {
                self.mirror = data;
                self.update_banks(v);
            }
            49153 => {
                self.irq_latch = data;
            }
            49154 => {
                let m = &mut *self;
                m.irq_counter = m.irq_latch;
                v.cpu.irq_pending = 0_u8;
            }
            49155 => {
                self.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if self.irq_enabled == 0 {
            return;
        }
        if self.irq_counter == 0xff {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
            m.irq_enabled = 0_u8;
            v.irq();
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_add(1);
        };
    }
}
pub fn nes_mapper48_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
