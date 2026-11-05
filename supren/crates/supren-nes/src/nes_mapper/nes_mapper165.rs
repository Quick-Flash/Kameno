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
pub struct Mapper165 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub chr_latch: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper165 {
    fn set_chr_slot(&self, v: &mut MapperView<'_>, slot: u8, page: u8) {
        let chr_bank_count = self.chr_bank_count;
        if page == 0 && v.rom.chr_rom_size != 0 {
            for page_offset in 0..4 {
                let index = usize::from(slot) * 4 + page_offset;
                v.chr_offsets[index] = (page_offset * 1024) as u32;
                v.ppu.banks.pattern[index] = crate::nes::PpuPatternBank::Delegated;
            }
            return;
        }
        let mut p4 = u16::from(page >> 2);
        if chr_bank_count != 0 {
            p4 = (p4 as u32).wrapping_rem(if chr_bank_count / 4 != 0 {
                (chr_bank_count as u32).wrapping_div(4_u32)
            } else {
                1_u32
            }) as u16;
        }
        v.load_chrrom_4k(slot, p4);
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let prg_mode = m.bank_select >> 6 & 1;
        let last: u16 = m.prg_bank_count.wrapping_sub(1);
        let slast: u16 = m.prg_bank_count.wrapping_sub(2);
        let mut prg: [u16; 4] = [0; 4];
        if prg_mode == 0 {
            prg[0_usize] = u16::from(m.bank_values[6_usize]) % m.prg_bank_count;
            prg[1_usize] = u16::from(m.bank_values[7_usize]) % m.prg_bank_count;
            prg[2_usize] = slast;
            prg[3_usize] = last;
        } else {
            prg[0_usize] = slast;
            prg[1_usize] = u16::from(m.bank_values[7_usize]) % m.prg_bank_count;
            prg[2_usize] = u16::from(m.bank_values[6_usize]) % m.prg_bank_count;
            prg[3_usize] = last;
        }
        let mut i: u8 = 0_u8;
        while i < 4 {
            v.load_prgrom_8k(i, prg[i as usize]);
            i = i.wrapping_add(1);
        }
        self.set_chr_slot(
            v,
            0_u8, // SAFETY: this mapper is selected, so its state variant is active (see `state`).
            self.bank_values[(if self.chr_latch[0_usize] != 0 {
                1_u32
            } else {
                0_u32
            }) as usize],
        );
        self.set_chr_slot(
            v,
            1_u8, // SAFETY: this mapper is selected, so its state variant is active (see `state`).
            self.bank_values[(if self.chr_latch[1_usize] != 0 {
                4_u32
            } else {
                2_u32
            }) as usize],
        );
    }
}
impl MapperHooks for Mapper165 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper165 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            chr_latch: [0; 2],
            prg_bank_count: 0,
            chr_bank_count: 0,
        };
        self.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        self.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        let m = &mut *self;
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
                let selected = usize::from(m.bank_select & 7);
                m.bank_values[selected] = data;
                self.update_banks(v);
            }
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    let mirror = if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mirror);
                }
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                self.irq_reload = 1;
            }
            57344 => {
                self.irq_enabled = 0;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enabled = 1;
            }
            40961 | _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &mut *self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            m.irq_counter = m.irq_latch;
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        if self.irq_counter == 0 && self.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0;
    }

    #[inline(never)]
    fn ppu(&mut self, v: &mut MapperView<'_>, address: u16) {
        match address & 0x1ff8 {
            4048 | 4072 => {
                self.chr_latch[((address >> 12) & 1) as usize] =
                    (if address & 0x8 == 0x8 { 1_u32 } else { 0_u32 }) as u8;
                self.update_banks(v);
            }
            _ => {}
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
    }
}
pub fn nes_mapper165_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_ppu = Some(crate::hooks::PpuHook::Typed);
    nes.mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.mapper.mapper_ppu_tile_max = 0xfe_u8;
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
