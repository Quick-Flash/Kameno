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
fn state(s: &mut MapperState) -> &mut mapper147_t {
    // SAFETY: see above.
    unsafe { s.mapper147() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper147_t {
    // SAFETY: see above.
    unsafe { s.mapper147_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper147_t {
    pub accumulator: u8,
    pub inverter: u8,
    pub staging: u8,
    pub output: u8,
    pub increase: u8,
    pub invert: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper147_update_state(nes: &mut nes) {
    let out = state_ref(&nes.nes_mapper.state).output;
    nes_load_prgrom_32k(0_u8, u16::from((out & 0x20) >> 4 | out & 0x1), nes);
    nes_load_chrrom_8k(0_u8, u16::from((out & 0x1e) >> 1), nes);
}
fn mapper147_txc_write(m: &mut mapper147_t, address: u16, value: u8) {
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
fn mapper147_register_write(nes: &mut nes, address: u16, data: u8) {
    mapper147_txc_write(
        state(&mut nes.nes_mapper.state),
        address,
        (data & 0xfc) >> 2 | (data & 0x3) << 6,
    );
    if address >= 0x8000 {
        mapper147_update_state(nes);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    mapper147_register_write(nes, address, data);
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    mapper147_register_write(nes, address, data);
}
pub(crate) fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    let m = *state_ref(&nes.nes_mapper.state);
    let mut value: u8 = 0_u8;
    if address & 0x103 == 0x100 {
        let v: u8 = (m.accumulator as u32 & 0xf_u32
            | (m.inverter as u32 ^ (if m.invert != 0 { 0xff_u32 } else { 0_u32 })) & 0xf0_u32)
            as u8;
        value = (v & 0x3f) << 2 | (v & 0xc0) >> 6;
    }
    mapper147_update_state(nes);
    value
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper147_t {
        accumulator: 0,
        inverter: 0,
        staging: 0,
        output: 0,
        increase: 0,
        invert: 1,
    };
    mapper147_update_state(nes);
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut nes) {
    mapper147_update_state(nes);
}
pub fn nes_mapper147_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M147Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M147Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M147Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M147ReadApu);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M147StateReapply);
    NES_OK
}
