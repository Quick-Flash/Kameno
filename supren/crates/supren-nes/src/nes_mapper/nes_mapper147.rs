/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper147 {
    pub accumulator: u8,
    pub inverter: u8,
    pub staging: u8,
    pub output: u8,
    pub increase: u8,
    pub invert: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper147 {
    fn update_state(&self, v: &mut MapperView<'_>) {
        let out = self.output;
        v.load_prgrom_32k(0_u8, u16::from((out & 0x20) >> 4 | out & 0x1));
        v.load_chrrom_8k(0_u8, u16::from((out & 0x1e) >> 1));
    }
    fn register_write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        mapper147_txc_write(&mut *self, address, (data & 0xfc) >> 2 | (data & 0x3) << 6);
        if address >= 0x8000 {
            self.update_state(v);
        }
    }
}
impl MapperHooks for Mapper147 {
    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.register_write(v, address, data);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        self.register_write(v, address, data);
    }

    fn read_apu(&mut self, view: &mut MapperView<'_>, address: u16) -> u8 {
        let m = *self;
        let mut value: u8 = 0_u8;
        if address & 0x103 == 0x100 {
            let v: u8 = (m.accumulator as u32 & 0xf_u32
                | (m.inverter as u32 ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 })) & 0xf0_u32)
                as u8;
            value = (v & 0x3f) << 2 | (v & 0xc0) >> 6;
        }
        self.update_state(view);
        value
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper147 {
            accumulator: 0,
            inverter: 0,
            staging: 0,
            output: 0,
            increase: 0,
            invert: 1,
        };
        self.update_state(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_state(v);
    }
}
fn mapper147_txc_write(m: &mut Mapper147, address: u16, value: u8) {
    if address < 0x8000 {
        match address & 0xe103 {
            16640 => {
                if m.increase != 0 {
                    m.accumulator = m.accumulator.wrapping_add(1);
                } else {
                    m.accumulator = ((m.accumulator as u32 & 0xf0_u32 | m.staging as u32 & 0xf_u32)
                        ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 }))
                        as u8;
                }
            }
            16641 => {
                m.invert = (value & 0x1 != 0) as u8;
            }
            16642 => {
                m.staging = value & 0xf;
                m.inverter = value & 0xf0;
            }
            16643 => {
                m.increase = (value & 0x1 != 0) as u8;
            }
            _ => {}
        }
    } else {
        m.output = m.accumulator & 0xf | m.inverter & 0xf0;
    };
}
pub fn nes_mapper147_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
