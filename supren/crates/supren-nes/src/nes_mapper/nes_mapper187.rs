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
pub struct Mapper187 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_regs: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper187 {
    fn load_prg8k(&self, v: &mut MapperView<'_>, prg_bank_count: u16, slot: u8, page: u16) {
        if prg_bank_count == 0 {
            return;
        }
        v.load_prgrom_8k(slot, page % prg_bank_count);
    }
    fn load_chr1k(
        &self,
        v: &mut MapperView<'_>,
        bank_select: u8,
        chr_bank_count: u16,
        slot: u8,
        bank: u16,
    ) {
        let chr_mode = bank_select >> 7;
        let mut page: u16 = bank;
        if (chr_mode != 0 && slot >= 4) || (chr_mode == 0 && slot < 4) {
            page |= 0x100;
        }
        if chr_bank_count > 0 {
            v.load_chrrom_1k(slot, page % chr_bank_count);
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        let prg_mode = m.bank_select >> 6 & 1;
        let chr_mode = m.bank_select >> 7;
        if m.ex_regs[0_usize] & 0x80 != 0 {
            let mut ex_page: u16 = u16::from(m.ex_regs[0_usize] & 0x1f);
            if m.ex_regs[0_usize] & 0x20 != 0 {
                if m.ex_regs[0_usize] & 0x40 != 0 {
                    ex_page &= 0xfc;
                    let mut slot: u8 = 0_u8;
                    while slot < 4 {
                        self.load_prg8k(v, m.prg_bank_count, slot, ex_page + u16::from(slot));
                        slot = slot.wrapping_add(1);
                    }
                } else {
                    ex_page &= 0xfe;
                    let mut slot_0: u8 = 0_u8;
                    while slot_0 < 4 {
                        self.load_prg8k(
                            v,
                            m.prg_bank_count,
                            slot_0,
                            (ex_page << 1) + u16::from(slot_0),
                        );
                        slot_0 = slot_0.wrapping_add(1);
                    }
                }
            } else {
                let half = ex_page << 1;
                self.load_prg8k(v, m.prg_bank_count, 0_u8, half);
                self.load_prg8k(v, m.prg_bank_count, 1_u8, half.wrapping_add(1));
                self.load_prg8k(v, m.prg_bank_count, 2_u8, half);
                self.load_prg8k(v, m.prg_bank_count, 3_u8, half.wrapping_add(1));
            }
        } else {
            let count: u16 = (if m.prg_bank_count != 0 {
                m.prg_bank_count as u32
            } else {
                1_u32
            }) as u16;
            let last: u16 = count.wrapping_sub(1);
            let slast: u16 = (if count >= 2 {
                (count as u32).wrapping_sub(2_u32)
            } else {
                0_u32
            }) as u16;
            if prg_mode == 0 {
                self.load_prg8k(
                    v,
                    m.prg_bank_count,
                    0_u8,
                    u16::from(m.bank_values[6_usize] & 0x3f),
                );
                self.load_prg8k(
                    v,
                    m.prg_bank_count,
                    1_u8,
                    u16::from(m.bank_values[7_usize] & 0x3f),
                );
                self.load_prg8k(v, m.prg_bank_count, 2_u8, slast);
                self.load_prg8k(v, m.prg_bank_count, 3_u8, last);
            } else {
                self.load_prg8k(v, m.prg_bank_count, 0_u8, slast);
                self.load_prg8k(
                    v,
                    m.prg_bank_count,
                    1_u8,
                    u16::from(m.bank_values[7_usize] & 0x3f),
                );
                self.load_prg8k(
                    v,
                    m.prg_bank_count,
                    2_u8,
                    u16::from(m.bank_values[6_usize] & 0x3f),
                );
                self.load_prg8k(v, m.prg_bank_count, 3_u8, last);
            }
        }
        if chr_mode == 0 {
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                0_u8,
                u16::from(m.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                1_u8,
                u16::from(m.bank_values[0_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                2_u8,
                u16::from(m.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                3_u8,
                u16::from(m.bank_values[1_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                4_u8,
                m.bank_values[2_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                5_u8,
                m.bank_values[3_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                6_u8,
                m.bank_values[4_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                7_u8,
                m.bank_values[5_usize] as u16,
            );
        } else {
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                0_u8,
                m.bank_values[2_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                1_u8,
                m.bank_values[3_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                2_u8,
                m.bank_values[4_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                3_u8,
                m.bank_values[5_usize] as u16,
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                4_u8,
                u16::from(m.bank_values[0_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                5_u8,
                u16::from(m.bank_values[0_usize] | 0x1),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                6_u8,
                u16::from(m.bank_values[1_usize] & 0xfe),
            );
            self.load_chr1k(
                v,
                m.bank_select,
                m.chr_bank_count,
                7_u8,
                u16::from(m.bank_values[1_usize] | 0x1),
            );
        };
    }
    fn write_outer(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address != 0x5000 && address != 0x6000 {
            return;
        }
        self.ex_regs[0_usize] = data;
        self.update_banks(v);
    }
}
impl MapperHooks for Mapper187 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper187 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            ex_regs: [0; 2],
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if address == 0x8000 {
            m.ex_regs[1_usize] = 1_u8;
        } else if address == 0x8001 && m.ex_regs[1_usize] != 1 {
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
                self.mirroring = data & 0x1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            40961 => {
                self.prg_ram_protect = data;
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
            _ => {}
        };
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.write_outer(v, address, data);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.write_outer(v, address, data);
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        static SECURITY: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
        if (0x5000..=0x5fff).contains(&address) {
            return SECURITY[usize::from(self.ex_regs[1_usize] & 0x3)];
        }
        0_u8
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        self.read_apu(v, address)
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
pub fn nes_mapper187_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
