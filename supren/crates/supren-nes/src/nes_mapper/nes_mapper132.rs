/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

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
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
pub const MAPPER132_MASK: u32 = 0x7_u32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper132_update_state(mut nes: *mut nes) {
    let mut m: *mut mapper132_t = (*nes).nes_mapper.mapper_register as *mut mapper132_t;
    nes_load_prgrom_32k(nes, 0_u8, u16::from(((*m).output >> 2) & 1));
    nes_load_chrrom_8k(nes, 0_u8, ((*m).output as u32 & 0x3_u32) as u8 as u16);
}
unsafe fn mapper132_txc_write(mut m: *mut mapper132_t, mut address: u16, mut value: u8) {
    if (address as u32) < 0x8000_u32 {
        match address as u32 & 0xe103_u32 {
            16640 => {
                if (*m).increase != 0 {
                    (*m).accumulator = (*m).accumulator.wrapping_add(1);
                } else {
                    (*m).accumulator = (((*m).accumulator as u32 & 0xf8_u32
                        | (*m).staging as u32 & MAPPER132_MASK)
                        ^ (if (*m).invert != 0 { 0xff_u32 } else { 0_u32 }))
                        as u8;
                }
            }
            16641 => {
                (*m).invert = (value as u32 & 0x1_u32 != 0_u32) as u8;
            }
            16642 => {
                (*m).staging = (value as u32 & MAPPER132_MASK) as u8;
                (*m).inverter = (value as u32 & 0xf8_u32) as u8;
            }
            16643 => {
                (*m).increase = (value as u32 & 0x1_u32 != 0_u32) as u8;
            }
            _ => {}
        }
    } else {
        (*m).output =
            ((*m).accumulator as u32 & 0xf_u32 | ((*m).inverter as u32 & 0x8_u32) << 1_i32) as u8;
    };
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper132_t = (*nes).nes_mapper.mapper_register as *mut mapper132_t;
    mapper132_txc_write(m, address, (data as u32 & 0xf_u32) as u8);
    mapper132_update_state(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper132_t = (*nes).nes_mapper.mapper_register as *mut mapper132_t;
    mapper132_txc_write(m, address, (data as u32 & 0xf_u32) as u8);
    mapper132_update_state(nes);
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper132_t = (*nes).nes_mapper.mapper_register as *mut mapper132_t;
    let mut value: u8 = 0_u8;
    if address as u32 & 0x103_u32 == 0x100_u32 {
        value = ((*m).accumulator as u32 & MAPPER132_MASK
            | ((*m).inverter as u32 ^ (if (*m).invert != 0 { 0xff_u32 } else { 0_u32 })) & 0xf8_u32)
            as u8;
        value = (value as u32 & 0xf_u32) as u8;
    }
    mapper132_update_state(nes);
    value
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper132_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper132_t = (*nes).nes_mapper.mapper_register as *mut mapper132_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper132_t>() as usize,
    );
    mapper132_update_state(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper132_update_state(nes);
}
pub unsafe fn nes_mapper132_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
