/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper142 {
    pub irq_reload: u16,
    pub irq_counter: u16,
    pub irq_control: u8,
    pub selected: u8,
    pub prg: [u8; 4],
    pub use_rom: u8,
    pub sram: [u8; 0x2000],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper142 {
    fn apply(&self, v: &mut MapperView<'_>) {
        let total_8k: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        let last_8k: u16 = (if total_8k != 0 {
            total_8k.wrapping_sub(1) as u32
        } else {
            0_u32
        }) as u16;
        v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
        v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
        v.load_prgrom_8k(2_u8, self.prg[2_usize] as u16);
        v.load_prgrom_8k(3_u8, last_8k);
    }
}
impl MapperHooks for Mapper142 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let state = &mut *self;
        state.irq_reload = 0;
        state.irq_counter = 0;
        state.irq_control = 0;
        state.selected = 0xff;
        state.prg = [0; 4];
        state.use_rom = 0;
        v.load_chrrom_8k(0_u8, 0_u16);
        self.apply(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf000 {
            32768 => {
                let m = &mut *self;
                m.irq_reload = m.irq_reload & 0xfff0 | u16::from(data) & 0xf;
            }
            36864 => {
                let m = &mut *self;
                m.irq_reload = m.irq_reload & 0xff0f | (u16::from(data & 0xf) << 4);
            }
            40960 => {
                let m = &mut *self;
                m.irq_reload = m.irq_reload & 0xf0ff | (u16::from(data & 0xf) << 8);
            }
            45056 => {
                let m = &mut *self;
                m.irq_reload = m.irq_reload & 0xfff | (u16::from(data & 0xf) << 12);
            }
            49152 => {
                let m = &mut *self;
                m.irq_control = data;
                if m.irq_control & 0x2 != 0 {
                    m.irq_counter = m.irq_reload;
                }
                v.cpu.irq_pending = 0_u8;
            }
            53248 => {
                v.cpu.irq_pending = 0_u8;
            }
            57344 => {
                self.selected = (data & 0x7).wrapping_sub(1);
            }
            61440 => {
                let m = &mut *self;
                match m.selected {
                    0..=3 => {
                        m.prg[m.selected as usize] = m.prg[m.selected as usize] & 0x10 | data & 0xf;
                    }
                    4 => {
                        m.use_rom = data & 0x4;
                    }
                    _ => {}
                }
                self.apply(v);
            }
            _ => {}
        };
    }

    fn read_sram(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        if m.use_rom == 0 {
            return m.sram[usize::from(address & 0x1fff)];
        }
        let total_8k: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        let mut page: u16 = u16::from(self.prg[3_usize] & 0x1f);
        if total_8k != 0 && page >= total_8k {
            page %= total_8k;
        }
        v.prg_rom_byte(usize::from(page) * 8192 + usize::from(address & 0x1fff))
            .unwrap_or(0)
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        let m = &*self;
        if m.irq_control & 0x2 == 0 || cycles == 0 {
            return;
        }
        let next: u32 = (m.irq_counter as u32).wrapping_add(cycles as u32);
        if next >= 0xffff_u32 {
            let m = &mut *self;
            m.irq_counter = m.irq_reload;
            m.irq_control &= 0xfd;
            v.irq();
        } else {
            self.irq_counter = next as u16;
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.apply(v);
    }
}
pub fn nes_mapper142_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
