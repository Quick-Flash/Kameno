/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper132_t {
    // SAFETY: see above.
    unsafe { s.mapper132() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper132_t {
    // SAFETY: see above.
    unsafe { s.mapper132_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper132_t {
    pub accumulator: u8,
    pub inverter: u8,
    pub staging: u8,
    pub output: u8,
    pub increase: u8,
    pub invert: u8,
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER132_MASK: u32 = 0x7_u32;
fn mapper132_update_state(nes: &mut nes) {
    let output = state_ref(&nes.nes_mapper.state).output;
    nes_load_prgrom_32k(0_u8, u16::from((output >> 2) & 1), nes);
    nes_load_chrrom_8k(0_u8, u16::from(output & 0x3), nes);
}
fn mapper132_txc_write(m: &mut mapper132_t, address: u16, value: u8) {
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
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    mapper132_txc_write(state(&mut nes.nes_mapper.state), address, data & 0xf);
    mapper132_update_state(nes);
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    mapper132_txc_write(state(&mut nes.nes_mapper.state), address, data & 0xf);
    mapper132_update_state(nes);
}
pub(crate) fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    let m = state_ref(&nes.nes_mapper.state);
    let mut value: u8 = 0_u8;
    if address & 0x103 == 0x100 {
        value = (m.accumulator as u32 & MAPPER132_MASK
            | (m.inverter as u32 ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 })) & 0xf8_u32)
            as u8;
        value &= 0xf;
    }
    mapper132_update_state(nes);
    value
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper132_t {
        accumulator: 0,
        inverter: 0,
        staging: 0,
        output: 0,
        increase: 0,
        invert: 0,
    };
    mapper132_update_state(nes);
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut nes) {
    mapper132_update_state(nes);
}
pub fn nes_mapper132_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M132Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M132Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M132Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M132ReadApu);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M132StateReapply);
    NES_OK
}
