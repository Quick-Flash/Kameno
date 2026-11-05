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
pub struct Mapper65 {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: i32,
    pub irq_reload: u16,
}
pub const NES_OK: i32 = 0_i32;
impl MapperHooks for Mapper65 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper65 {
            prg: [0; 3],
            chr: [0; 8],
            irq_enable: 0,
            irq_counter: 0,
            irq_reload: 0,
        };
        let num_8k = v.rom.prg_rom_size.wrapping_mul(2);
        self.prg[2_usize] = num_8k.wrapping_sub(2) as u8;
        v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
        v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
        v.load_prgrom_8k(2_u8, self.prg[2_usize] as u16);
        v.load_prgrom_8k(3_u8, num_8k.wrapping_sub(1));
        let mut i: u8 = 0_u8;
        while i < 8 {
            self.chr[i as usize] = 0_u8;
            v.load_chrrom_1k(i, self.chr[i as usize] as u16);
            i = i.wrapping_add(1);
        }
        let mirror_type = if v.rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let num_8k = v.rom.prg_rom_size.wrapping_mul(2);
        if address & 0xfff8 == 0xb000 {
            let slot = (address & 7) as u8;
            self.chr[slot as usize] = data;
            v.load_chrrom_1k(slot, data as u16);
            return;
        }
        match address {
            32768 => {
                self.prg[0_usize] = data;
                v.load_prgrom_8k(0_u8, u16::from(data) % num_8k);
            }
            36865 => {
                v.screen_mirrors(if data & 0x80 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                });
            }
            36867 => {
                self.irq_enable = (if data & 0x80 != 0 { 1_u32 } else { 0_u32 }) as u8;
                v.cpu.irq_pending = 0_u8;
            }
            36868 => {
                let m = &mut *self;
                m.irq_counter = i32::from(m.irq_reload);
            }
            36869 => {
                let m = &mut *self;
                m.irq_reload = (m.irq_reload & 0x00ff) | (u16::from(data) << 8);
            }
            36870 => {
                let m = &mut *self;
                m.irq_reload = (m.irq_reload & 0xff00) | u16::from(data);
            }
            40960 => {
                self.prg[1_usize] = data;
                v.load_prgrom_8k(1_u8, u16::from(data) % num_8k);
            }
            49152 => {
                self.prg[2_usize] = data;
                v.load_prgrom_8k(2_u8, u16::from(data) % num_8k);
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        self.irq_counter -= cycles as i32;
        if self.irq_counter < -(4_i32) {
            let m = &mut *self;
            m.irq_enable = 0_u8;
            m.irq_counter = -(1_i32);
            v.irq();
        }
    }
}
pub fn nes_mapper65_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
