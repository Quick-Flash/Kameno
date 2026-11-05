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
pub struct Mapper191 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper191 {
    fn map_chr_ram(&self, v: &mut MapperView<'_>, slot: usize, offset: u32) {
        v.chr_offsets[slot] = offset;
        v.ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg_mode = (m.bank_select >> 6) & 1;
        let chr_mode = (m.bank_select >> 7) & 1;
        let last: u8 = m.prg_bank_count.wrapping_sub(1);
        let slast: u8 = m.prg_bank_count.wrapping_sub(2);
        if prg_mode == 0 {
            let m = &*self;
            v.load_prgrom_8k(0_u8, u16::from(m.bank_values[6] % m.prg_bank_count));
            let m = &*self;
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % m.prg_bank_count));
            v.load_prgrom_8k(2_u8, slast as u16);
            v.load_prgrom_8k(3_u8, last as u16);
        } else {
            v.load_prgrom_8k(0_u8, slast as u16);
            let m = &*self;
            v.load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % m.prg_bank_count));
            let m = &*self;
            v.load_prgrom_8k(2_u8, u16::from(m.bank_values[6] % m.prg_bank_count));
            v.load_prgrom_8k(3_u8, last as u16);
        }
        let m = &*self;
        if m.chr_bank_count == 0 {
            return;
        }
        let mut bv: [u8; 8] = [0; 8];
        let mut i: u8 = 0_u8;
        while i < 8 {
            bv[i as usize] = m.bank_values[i as usize];
            i = i.wrapping_add(1);
        }
        if chr_mode == 0 {
            let b0: u8 = bv[0_usize] & 0xfe;
            let b1: u8 = bv[1_usize] & 0xfe;
            if b0 >= 8 {
                self.map_chr_ram(v, 0, 0);
                self.map_chr_ram(v, 1, 1024);
            } else {
                v.load_chrrom_1k(0_u8, u16::from(b0 % self.chr_bank_count));
                v.load_chrrom_1k(
                    1_u8,
                    (b0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(self.chr_bank_count as u32) as u8 as u16,
                );
            }
            if b1 >= 8 {
                self.map_chr_ram(v, 2, 0);
                self.map_chr_ram(v, 3, 1024);
            } else {
                v.load_chrrom_1k(2_u8, u16::from(b1 % self.chr_bank_count));
                v.load_chrrom_1k(
                    3_u8,
                    (b1 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(self.chr_bank_count as u32) as u8 as u16,
                );
            }
            let mut i_0: u8 = 0_u8;
            while i_0 < 4 {
                let b: u8 = bv[(2_u32).wrapping_add(i_0 as u32) as usize];
                if b >= 8 {
                    self.map_chr_ram(
                        v,
                        (4_u32).wrapping_add(i_0 as u32) as usize,
                        (b as u32 & 1_u32).wrapping_mul(1024_u32),
                    );
                } else {
                    v.load_chrrom_1k(4_u8.wrapping_add(i_0), u16::from(b % self.chr_bank_count));
                }
                i_0 = i_0.wrapping_add(1);
            }
        } else {
            let mut i_1: u8 = 0_u8;
            while i_1 < 4 {
                let b_0: u8 = bv[(2_u32).wrapping_add(i_1 as u32) as usize];
                if b_0 >= 8 {
                    self.map_chr_ram(v, i_1 as usize, (b_0 as u32 & 1_u32).wrapping_mul(1024_u32));
                } else {
                    v.load_chrrom_1k(i_1, u16::from(b_0 % self.chr_bank_count));
                }
                i_1 = i_1.wrapping_add(1);
            }
            let b0_0: u8 = bv[0_usize] & 0xfe;
            let b1_0: u8 = bv[1_usize] & 0xfe;
            if b0_0 >= 8 {
                self.map_chr_ram(v, 4, 0);
                self.map_chr_ram(v, 5, 1024);
            } else {
                v.load_chrrom_1k(4_u8, u16::from(b0_0 % self.chr_bank_count));
                v.load_chrrom_1k(
                    5_u8,
                    (b0_0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(self.chr_bank_count as u32) as u8 as u16,
                );
            }
            if b1_0 >= 8 {
                self.map_chr_ram(v, 6, 0);
                self.map_chr_ram(v, 7, 1024);
            } else {
                v.load_chrrom_1k(6_u8, u16::from(b1_0 % self.chr_bank_count));
                v.load_chrrom_1k(
                    7_u8,
                    (b1_0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(self.chr_bank_count as u32) as u8 as u16,
                );
            }
        };
    }
}
impl MapperHooks for Mapper191 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper191 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8) as u8,
        };
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xe001 {
            32768 => {
                self.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                let m = &mut *self;
                let reg: u8 = m.bank_select & 0x7;
                m.bank_values[reg as usize] = data;
                self.update_banks(v);
            }
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                self.irq_reload = 1_u8;
            }
            57344 => {
                self.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &*self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch;
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        let m = &*self;
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0_u8;
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
    }
}
pub fn nes_mapper191_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
