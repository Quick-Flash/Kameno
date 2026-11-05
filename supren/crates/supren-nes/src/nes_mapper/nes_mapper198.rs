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
pub struct Mapper198 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub ex_regs: [u8; 4],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub wram: [u8; MAPPER198_WRAM_SIZE as usize],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER198_WRAM_SIZE: u32 = 0x1000_u32;
impl Mapper198 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let chr_mode: u8 = (self.bank_select >> 7) & 1;
        v.load_prgrom_8k(0_u8, self.ex_regs[0_usize] as u16);
        v.load_prgrom_8k(1_u8, self.ex_regs[1_usize] as u16);
        v.load_prgrom_8k(2_u8, self.ex_regs[2_usize] as u16);
        v.load_prgrom_8k(3_u8, self.ex_regs[3_usize] as u16);
        let m = &*self;
        if m.chr_bank_count == 0 {
            return;
        }
        if m.bank_values[0_usize] == 0
            && m.bank_values[1_usize] == 0
            && m.bank_values[2_usize] == 0
            && m.bank_values[3_usize] == 0
            && m.bank_values[4_usize] == 0
            && m.bank_values[5_usize] == 0
        {
            v.load_chrrom_8k(0_u8, 0_u16);
            return;
        }
        if chr_mode == 0 {
            let m = &*self;
            v.load_chrrom_1k(
                0_u8,
                (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                1_u8,
                (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                2_u8,
                (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                3_u8,
                (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(4, m.bank_values[2_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(5, m.bank_values[3_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(6, m.bank_values[4_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(7, m.bank_values[5_usize] as u16 % m.chr_bank_count);
        } else {
            let m = &*self;
            v.load_chrrom_1k(0_u8, m.bank_values[2_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(1_u8, m.bank_values[3_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(2_u8, m.bank_values[4_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(3_u8, m.bank_values[5_usize] as u16 % m.chr_bank_count);
            let m = &*self;
            v.load_chrrom_1k(
                4_u8,
                (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                5_u8,
                (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                6_u8,
                (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            );
            let m = &*self;
            v.load_chrrom_1k(
                7_u8,
                (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            );
        };
    }
    fn wram_read(&self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        self.wram[(address as usize) & 0xfff]
    }
    fn wram_write(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        self.wram[(address as usize) & 0xfff] = data;
    }
}
impl MapperHooks for Mapper198 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper198 {
            bank_select: 0,
            bank_values: [0; 8],
            ex_regs: [0; 4],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            wram: [0; MAPPER198_WRAM_SIZE as usize],
        };
        m.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        m.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        m.bank_values[6_usize] = 0_u8;
        m.bank_values[7_usize] = 1_u8;
        m.ex_regs[0_usize] = 0_u8;
        m.ex_regs[1_usize] = 1_u8;
        m.ex_regs[2_usize] = (if m.prg_bank_count >= 2 {
            (m.prg_bank_count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u8;
        m.ex_regs[3_usize] = (if m.prg_bank_count >= 1 {
            (m.prg_bank_count as u32).wrapping_sub(1_u32)
        } else {
            0_u32
        }) as u8;
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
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
                if reg >= 6 {
                    m.ex_regs[(reg as u32).wrapping_sub(6_u32) as usize] =
                        (data as u32 & (if data >= 0x40 { 0x4f_u32 } else { 0x3f_u32 })) as u8;
                } else {
                    m.bank_values[reg as usize] = data;
                }
                self.update_banks(v);
            }
            40960 => {
                m.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    let mirroring = if m.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    v.screen_mirrors(mirroring);
                }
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

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if (0x5000..=0x5fff).contains(&address) {
            self.wram_write(v, address, data);
        }
    }

    fn read_apu(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        if (0x5000..=0x5fff).contains(&address) {
            return self.wram_read(v, address);
        }
        0_u8
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.wram_write(v, address, data);
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        self.wram_read(v, address)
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
pub fn nes_mapper198_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
