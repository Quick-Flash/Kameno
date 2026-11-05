/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper132 {
    pub accumulator: u8,
    pub inverter: u8,
    pub staging: u8,
    pub output: u8,
    pub increase: u8,
    pub invert: u8,
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER132_MASK: u32 = 0x7_u32;
impl Mapper132 {
    fn update_state(&self, v: &mut MapperView<'_>) {
        let output = self.output;
        v.load_prgrom_32k(0_u8, u16::from((output >> 2) & 1));
        v.load_chrrom_8k(0_u8, u16::from(output & 0x3));
    }
}
impl MapperHooks for Mapper132 {
    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        mapper132_txc_write(&mut *self, address, data & 0xf);
        self.update_state(v);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        mapper132_txc_write(&mut *self, address, data & 0xf);
        self.update_state(v);
    }

    fn read_apu(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &*self;
        let mut value: u8 = 0_u8;
        if address & 0x103 == 0x100 {
            value = (m.accumulator as u32 & MAPPER132_MASK
                | (m.inverter as u32 ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 })) & 0xf8_u32)
                as u8;
            value &= 0xf;
        }
        self.update_state(v);
        value
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper132 {
            accumulator: 0,
            inverter: 0,
            staging: 0,
            output: 0,
            increase: 0,
            invert: 0,
        };
        self.update_state(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_state(v);
    }
}
fn mapper132_txc_write(m: &mut Mapper132, address: u16, value: u8) {
    if address < 0x8000 {
        match address & 0xe103 {
            16640 => {
                if m.increase != 0 {
                    m.accumulator = m.accumulator.wrapping_add(1);
                } else {
                    m.accumulator = ((m.accumulator as u32 & 0xf8_u32
                        | m.staging as u32 & MAPPER132_MASK)
                        ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 }))
                        as u8;
                }
            }
            16641 => {
                m.invert = (value & 0x1 != 0) as u8;
            }
            16642 => {
                m.staging = (u32::from(value) & MAPPER132_MASK) as u8;
                m.inverter = value & 0xf8;
            }
            16643 => {
                m.increase = (value & 0x1 != 0) as u8;
            }
            _ => {}
        }
    } else {
        m.output = m.accumulator & 0xf | (m.inverter & 0x8) << 1;
    };
}
pub fn nes_mapper132_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
