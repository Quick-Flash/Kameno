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
pub struct Mapper178 {
    pub regs: [u8; 4],
    pub prg_bank_count: u16,
    pub wram: [u8; 0x8000],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER178_WRAM_SIZE: u32 = 0x8000_u32;
impl Mapper178 {
    fn update(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let sbank: u16 = u16::from(state.regs[1_usize] & 0x7);
        let bbank: u16 = state.regs[2_usize] as u16;
        if state.regs[0_usize] & 0x2 != 0 {
            v.load_prgrom_16k(0_u8, bbank << 3 | sbank);
            if self.regs[0_usize] & 0x4 != 0 {
                v.load_prgrom_16k(
                    1_u8,
                    (bbank << 3) | 0x6 | u16::from(self.regs[1_usize]) & 0x1,
                );
            } else {
                v.load_prgrom_16k(1_u8, (bbank << 3) | 0x7);
            }
        } else {
            let bank: u16 = bbank << 3 | sbank;
            if self.regs[0_usize] & 0x4 != 0 {
                v.load_prgrom_16k(0_u8, bank);
                v.load_prgrom_16k(1_u8, bank);
            } else {
                v.load_prgrom_16k(0_u8, bank);
                v.load_prgrom_16k(1_u8, bank.wrapping_add(1));
            }
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if self.regs[0_usize] & 0x1 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
impl MapperHooks for Mapper178 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper178 {
            regs: [0; 4],
            prg_bank_count: v.rom.prg_rom_size,
            wram: [0; 0x8000],
        };
        v.load_chrrom_8k(0_u8, 0_u16);
        self.update(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if !(0x4800..=0x4fff).contains(&address) {
            return;
        }
        self.regs[usize::from(address & 0x3)] = data;
        self.update(v);
    }

    fn read_sram(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        m.wram[usize::from(m.regs[3] & 0x3) * 8192 + usize::from(address & 0x1fff)]
    }

    fn sram(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        m.wram[usize::from(m.regs[3] & 0x3) * 8192 + usize::from(address & 0x1fff)] = data;
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper178_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
