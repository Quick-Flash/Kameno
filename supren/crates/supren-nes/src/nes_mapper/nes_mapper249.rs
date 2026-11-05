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
pub struct Mapper249 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper249_permute_chr(page: u16) -> u16 {
    (page & 0x3)
        | ((page >> 1) & 0x4)
        | ((page >> 4) & 0x8)
        | ((page >> 2) & 0x10)
        | ((page << 3) & 0x20)
        | ((page << 2) & 0xc0)
}
fn mapper249_permute_prg(page: u16) -> u16 {
    if page < 0x20 {
        return (page & 0x1) | ((page >> 3) & 0x2) | ((page >> 1) & 0x4) | ((page << 2) & 0x18);
    }
    mapper249_permute_chr(page.wrapping_sub(0x20))
}
impl Mapper249 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg_mode = (m.bank_select >> 6) & 1;
        let chr_mode = (m.bank_select >> 7) & 1;
        let last: u16 = m.prg_bank_count.wrapping_sub(1);
        let slast: u16 = m.prg_bank_count.wrapping_sub(2);
        let permute = m.ex_reg & 0x2 != 0;
        let mut prg: [u16; 4] = [0; 4];
        if prg_mode == 0 {
            prg[0_usize] = u16::from(m.bank_values[6]) % m.prg_bank_count;
            prg[1_usize] = u16::from(m.bank_values[7]) % m.prg_bank_count;
            prg[2_usize] = slast;
            prg[3_usize] = last;
        } else {
            prg[0_usize] = slast;
            prg[1_usize] = u16::from(m.bank_values[7]) % m.prg_bank_count;
            prg[2_usize] = u16::from(m.bank_values[6]) % m.prg_bank_count;
            prg[3_usize] = last;
        }
        let mut i: u8 = 0_u8;
        while i < 4 {
            let page: u16 = if permute {
                mapper249_permute_prg(prg[i as usize])
            } else {
                prg[i as usize]
            };
            v.load_prgrom_8k(i, page % self.prg_bank_count);
            i = i.wrapping_add(1);
        }
        let m = &*self;
        if m.chr_bank_count == 0 {
            return;
        }
        let mut chr: [u16; 8] = [0; 8];
        if chr_mode == 0 {
            chr[0_usize] = u16::from(m.bank_values[0_usize] & 0xfe);
            chr[1_usize] = u16::from(m.bank_values[0_usize] | 0x1);
            chr[2_usize] = u16::from(m.bank_values[1_usize] & 0xfe);
            chr[3_usize] = u16::from(m.bank_values[1_usize] | 0x1);
            chr[4_usize] = m.bank_values[2_usize] as u16;
            chr[5_usize] = m.bank_values[3_usize] as u16;
            chr[6_usize] = m.bank_values[4_usize] as u16;
            chr[7_usize] = m.bank_values[5_usize] as u16;
        } else {
            chr[0_usize] = m.bank_values[2_usize] as u16;
            chr[1_usize] = m.bank_values[3_usize] as u16;
            chr[2_usize] = m.bank_values[4_usize] as u16;
            chr[3_usize] = m.bank_values[5_usize] as u16;
            chr[4_usize] = u16::from(m.bank_values[0_usize] & 0xfe);
            chr[5_usize] = u16::from(m.bank_values[0_usize] | 0x1);
            chr[6_usize] = u16::from(m.bank_values[1_usize] & 0xfe);
            chr[7_usize] = u16::from(m.bank_values[1_usize] | 0x1);
        }
        let mut i_0: u8 = 0_u8;
        while i_0 < 8 {
            let page_0: u16 = if permute {
                mapper249_permute_chr(chr[i_0 as usize])
            } else {
                chr[i_0 as usize]
            };
            v.load_chrrom_1k(i_0, page_0 % self.chr_bank_count);
            i_0 = i_0.wrapping_add(1);
        }
    }
}
impl MapperHooks for Mapper249 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper249 {
            bank_select: 0,
            bank_values: [0, 0, 0, 0, 0, 0, 0, 1],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            ex_reg: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        m.ex_reg = 0x2_u8;
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address == 0x5000 {
            self.ex_reg = data;
            self.update_banks(v);
            return;
        }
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
pub fn nes_mapper249_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
