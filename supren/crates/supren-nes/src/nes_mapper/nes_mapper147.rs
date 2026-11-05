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
unsafe fn mapper147_update_state(nes: &mut nes) {
    let out = state_ref(&nes.nes_mapper.state).output;
    nes_load_prgrom_32k(
        0_u8,
        ((out as u32 & 0x20_u32) >> 4_i32 | out as u32 & 0x1_u32) as u16,
        nes,
    );
    nes_load_chrrom_8k(0_u8, ((out as u32 & 0x1e_u32) >> 1_i32) as u8 as u16, nes);
}
unsafe fn mapper147_txc_write(m: &mut mapper147_t, address: u16, value: u8) {
    if (address as u32) < 0x8000_u32 {
        match address as u32 & 0xe103_u32 {
            16640 => {
                if m.increase != 0 {
                    m.accumulator = m.accumulator.wrapping_add(1);
                } else {
                    m.accumulator = ((m.accumulator as u32 & 0xf0_u32 | m.staging as u32 & 0xf_u32)
                        ^ (if m.invert as i32 != 0 {
                            0xff_u32
                        } else {
                            0_u32
                        })) as u8;
                }
            }
            16641 => {
                m.invert = (value as u32 & 0x1_u32 != 0_u32) as u8;
            }
            16642 => {
                m.staging = (value as u32 & 0xf_u32) as u8;
                m.inverter = (value as u32 & 0xf0_u32) as u8;
            }
            16643 => {
                m.increase = (value as u32 & 0x1_u32 != 0_u32) as u8;
            }
            _ => {}
        }
    } else {
        m.output = (m.accumulator as u32 & 0xf_u32 | m.inverter as u32 & 0xf0_u32) as u8;
    };
}
unsafe fn mapper147_register_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper147_txc_write(
            state(&mut nes.nes_mapper.state),
            address,
            ((data as u32 & 0xfc_u32) >> 2_i32 | (data as u32 & 0x3_u32) << 6_i32) as u8,
        );
        if address as u32 >= 0x8000_u32 {
            mapper147_update_state(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper147_register_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper147_register_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let mut value: u8 = 0_u8;
        if address as u32 & 0x103_u32 == 0x100_u32 {
            let v: u8 = (m.accumulator as u32 & 0xf_u32
                | (m.inverter as u32
                    ^ (if m.invert as i32 != 0 {
                        0xff_u32
                    } else {
                        0_u32
                    }))
                    & 0xf0_u32) as u8;
            value = ((v as u32 & 0x3f_u32) << 2_i32 | (v as u32 & 0xc0_u32) >> 6_i32) as u8;
        }
        mapper147_update_state(nes);
        value
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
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
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper147_update_state(nes);
    }
}
pub unsafe fn nes_mapper147_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M147Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M147Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M147Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M147ReadApu);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M147StateReapply);
    NES_OK
}
