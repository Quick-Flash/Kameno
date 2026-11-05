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
pub struct Mapper245 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper245 {
    fn load_prg8k(&self, v: &mut MapperView<'_>, count: u16, slot: u8, page: u16) {
        if count == 0 {
            return;
        }
        v.load_prgrom_8k(slot, page % count);
    }
    fn load_chr1k(&self, v: &mut MapperView<'_>, m: &Mapper245, slot: u8, bank: u16) {
        if m.chr_bank_count > 0 {
            v.load_chrrom_1k(slot, bank % m.chr_bank_count);
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        let or_value: u8 = (if m.bank_values[0_usize] & 0x2 != 0 {
            0x40_u32
        } else {
            0_u32
        }) as u8;
        let r6: u16 = u16::from(m.bank_values[6_usize] & 0x3f | or_value);
        let r7: u16 = u16::from(m.bank_values[7_usize] & 0x3f | or_value);
        let count: u16 = (if m.prg_bank_count != 0 {
            m.prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let last_block_page: u16 = (if count >= 0x40 {
            u16::from(0x3f | or_value) as i32
        } else {
            count.wrapping_sub(1) as i32
        }) as u16;
        if prg_mode == 0 {
            self.load_prg8k(v, count, 0_u8, r6);
            self.load_prg8k(v, count, 1_u8, r7);
            self.load_prg8k(v, count, 2_u8, last_block_page.wrapping_sub(1));
            self.load_prg8k(v, count, 3_u8, last_block_page);
        } else {
            self.load_prg8k(v, count, 0_u8, last_block_page.wrapping_sub(1));
            self.load_prg8k(v, count, 1_u8, r7);
            self.load_prg8k(v, count, 2_u8, r6);
            self.load_prg8k(v, count, 3_u8, last_block_page);
        }
        if v.rom.chr_rom_size == 0 {
            let mut i: u8 = 0;
            while i < 4 {
                let page_offset = u32::from(i) * 1024;
                let (lower, upper) = if chr_mode != 0 {
                    (4096 + page_offset, page_offset)
                } else {
                    (page_offset, 4096 + page_offset)
                };
                v.chr_offsets[i as usize] = lower;
                v.chr_offsets[i as usize + 4] = upper;
                v.ppu.banks.pattern[i as usize] = crate::nes::PpuPatternBank::Delegated;
                v.ppu.banks.pattern[i as usize + 4] = crate::nes::PpuPatternBank::Delegated;
                i = i.wrapping_add(1);
            }
            return;
        }
        if chr_mode == 0 {
            self.load_chr1k(v, &m, 0_u8, u16::from(m.bank_values[0_usize] & 0xfe));
            self.load_chr1k(v, &m, 1_u8, u16::from(m.bank_values[0_usize] | 0x1));
            self.load_chr1k(v, &m, 2_u8, u16::from(m.bank_values[1_usize] & 0xfe));
            self.load_chr1k(v, &m, 3_u8, u16::from(m.bank_values[1_usize] | 0x1));
            self.load_chr1k(v, &m, 4_u8, m.bank_values[2_usize] as u16);
            self.load_chr1k(v, &m, 5_u8, m.bank_values[3_usize] as u16);
            self.load_chr1k(v, &m, 6_u8, m.bank_values[4_usize] as u16);
            self.load_chr1k(v, &m, 7_u8, m.bank_values[5_usize] as u16);
        } else {
            self.load_chr1k(v, &m, 0_u8, m.bank_values[2_usize] as u16);
            self.load_chr1k(v, &m, 1_u8, m.bank_values[3_usize] as u16);
            self.load_chr1k(v, &m, 2_u8, m.bank_values[4_usize] as u16);
            self.load_chr1k(v, &m, 3_u8, m.bank_values[5_usize] as u16);
            self.load_chr1k(v, &m, 4_u8, u16::from(m.bank_values[0_usize] & 0xfe));
            self.load_chr1k(v, &m, 5_u8, u16::from(m.bank_values[0_usize] | 0x1));
            self.load_chr1k(v, &m, 6_u8, u16::from(m.bank_values[1_usize] & 0xfe));
            self.load_chr1k(v, &m, 7_u8, u16::from(m.bank_values[1_usize] | 0x1));
        };
    }
}
impl MapperHooks for Mapper245 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper245 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
        };
        m.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        m.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        m.bank_values[6_usize] = 0_u8;
        m.bank_values[7_usize] = 1_u8;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        match address & 0xe001 {
            32768 => {
                m.bank_select = data;
                self.update_banks(v);
            }
            32769 => {
                let reg: u8 = m.bank_select & 0x7;
                m.bank_values[reg as usize] = data;
                self.update_banks(v);
            }
            40960 => {
                m.mirroring = data & 0x1;
                if v.rom.four_screen == 0 {
                    let mirroring = if m.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mirroring);
                }
            }
            40961 => {
                m.prg_ram_protect = data;
            }
            49152 => {
                m.irq_latch = data;
            }
            49153 => {
                m.irq_reload = 1_u8;
            }
            57344 => {
                m.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                m.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if v.ppu.mask.show_background() as i32 == 0_i32 && v.ppu.mask.show_sprites() as i32 == 0_i32
        {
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
pub fn nes_mapper245_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
