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
pub struct Mapper153 {
    pub chr: [u8; 8],
    pub prg_page: u8,
    pub prg_bank_select: u8,
    pub irq_enabled: u8,
    pub irq_reload_low: u8,
    pub irq_reload_high: u8,
    pub irq_reload_pending: u8,
    pub irq_counter: u16,
    pub irq_reload: u16,
    pub prg_page_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper153 {
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let m = *self;
        if m.prg_page_count == 0 {
            return;
        }
        let first: u16 = (u16::from(m.prg_page) | u16::from(m.prg_bank_select)) % m.prg_page_count;
        let fixed: u16 = (0xf | u16::from(m.prg_bank_select)) % m.prg_page_count;
        v.load_prgrom_16k(0_u8, first);
        v.load_prgrom_16k(1_u8, fixed);
        if m.chr_bank_count > 0 {
            let mut i: u8 = 0_u8;
            while i < 8 {
                v.load_chrrom_1k(i, u16::from(m.chr[i as usize]) % m.chr_bank_count);
                i = i.wrapping_add(1);
            }
        }
    }
}
impl MapperHooks for Mapper153 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper153 {
            chr: [0; 8],
            prg_page: 0,
            prg_bank_select: 0,
            irq_enabled: 0,
            irq_reload_low: 0,
            irq_reload_high: 0,
            irq_reload_pending: 0,
            irq_counter: 0,
            irq_reload: 0,
            prg_page_count: v.rom.prg_rom_size,
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
        };
        v.screen_mirrors(NES_MIRROR_VERTICAL);
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        mapper153_rebuild_prg_bank_select(&mut *self);
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0x8000 {
            return;
        }
        match address & 0xf {
            0..=7 => {
                let m = &mut *self;
                m.chr[usize::from(address & 0x7)] = data;
                mapper153_rebuild_prg_bank_select(m);
                self.update_banks(v);
            }
            8 => {
                self.prg_page = data & 0xf;
                self.update_banks(v);
            }
            9 => match data & 0x3 {
                0 => {
                    v.screen_mirrors(NES_MIRROR_VERTICAL);
                }
                1 => {
                    v.screen_mirrors(NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN0);
                }
                _ => {
                    v.screen_mirrors(NES_MIRROR_ONE_SCREEN1);
                }
            },
            10 => {
                let m = &mut *self;
                m.irq_enabled = data & 0x1;
                m.irq_counter = m.irq_reload;
                v.cpu.irq_pending = 0_u8;
            }
            11 => {
                let m = &mut *self;
                m.irq_reload_low = data;
                m.irq_reload = m.irq_reload & 0xff00 | u16::from(data);
            }
            12 => {
                let m = &mut *self;
                m.irq_reload_high = data;
                m.irq_reload = m.irq_reload & 0xff | ((data as u16) << 8);
            }
            13 => {
                self.irq_reload_pending = (if data & 0x20 != 0 { 1_u32 } else { 0_u32 }) as u8;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enabled == 0 {
            return;
        }
        if self.irq_counter <= cycles {
            let m = &mut *self;
            m.irq_counter = 0_u16;
            m.irq_enabled = 0_u8;
            v.irq();
        } else {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(cycles);
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        mapper153_rebuild_prg_bank_select(&mut *self);
        self.update_banks(v);
    }
}
fn mapper153_rebuild_prg_bank_select(m: &mut Mapper153) {
    let mut sel: u8 = 0_u8;
    let mut i: u8 = 0_u8;
    while i < 8 {
        sel |= (m.chr[i as usize] & 0x1) << 4;
        i = i.wrapping_add(1);
    }
    m.prg_bank_select = sel & 0x10;
}
pub fn nes_mapper153_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
