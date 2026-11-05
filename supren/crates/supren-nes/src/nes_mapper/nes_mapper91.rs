/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper91 {
    pub chr: [u8; 4],
    pub prg: [u8; 2],
    pub irq_enable: u8,
    pub irq_counter: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper91 {
    fn load_chr2(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        let base = if v.rom.chr_rom_size > 0 {
            let chr2_count = v.rom.chr_rom_size.wrapping_mul(4);
            (u16::from(bank) % chr2_count).wrapping_mul(2)
        } else {
            u16::from(slot).wrapping_mul(2)
        };
        v.load_chrrom_1k(slot.wrapping_mul(2), base);
        v.load_chrrom_1k(slot.wrapping_mul(2).wrapping_add(1), base.wrapping_add(1));
    }
}
impl MapperHooks for Mapper91 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper91 {
            chr: [0; 4],
            prg: [0; 2],
            irq_enable: 0,
            irq_counter: 0,
        };
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0, 0);
        v.load_prgrom_8k(1, 0);
        v.load_prgrom_8k(2, prg_banks.wrapping_sub(2));
        v.load_prgrom_8k(3, prg_banks.wrapping_sub(1));
        for slot in 0..4 {
            self.load_chr2(v, slot, 0);
        }
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0x7003 {
            24576 => {
                self.chr[0_usize] = data;
                self.load_chr2(v, 0_u8, data);
            }
            24577 => {
                self.chr[1_usize] = data;
                self.load_chr2(v, 1_u8, data);
            }
            24578 => {
                self.chr[2_usize] = data;
                self.load_chr2(v, 2_u8, data);
            }
            24579 => {
                self.chr[3_usize] = data;
                self.load_chr2(v, 3_u8, data);
            }
            28672 => {
                self.prg[0_usize] = data;
                v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
            }
            28673 => {
                self.prg[1_usize] = data;
                v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
            }
            28674 => {
                let m = &mut *self;
                m.irq_enable = 0_u8;
                m.irq_counter = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            28675 => {
                self.irq_enable = 1_u8;
                v.cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if self.irq_enable == 0 {
            return;
        }
        if self.irq_counter < 8 {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_add(1);
            if self.irq_counter >= 8 {
                v.irq();
            }
        }
    }
}
pub fn nes_mapper91_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
