/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper244_state_t {
    pub prg: u8,
    pub chr: u8,
}
const MAPPER244_PRG_PERM: [[u8; 4]; 4] = [
    [0_u8, 1_u8, 2_u8, 3_u8],
    [3_u8, 2_u8, 1_u8, 0_u8],
    [0_u8, 2_u8, 1_u8, 3_u8],
    [3_u8, 1_u8, 2_u8, 0_u8],
];
const MAPPER244_CHR_PERM: [[u8; 8]; 8] = [
    [0_u8, 1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8],
    [0_u8, 2_u8, 1_u8, 3_u8, 4_u8, 6_u8, 5_u8, 7_u8],
    [0_u8, 1_u8, 4_u8, 5_u8, 2_u8, 3_u8, 6_u8, 7_u8],
    [0_u8, 4_u8, 1_u8, 5_u8, 2_u8, 6_u8, 3_u8, 7_u8],
    [0_u8, 4_u8, 2_u8, 6_u8, 1_u8, 5_u8, 3_u8, 7_u8],
    [0_u8, 2_u8, 4_u8, 6_u8, 1_u8, 3_u8, 5_u8, 7_u8],
    [7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8, 1_u8, 0_u8],
    [7_u8, 6_u8, 5_u8, 4_u8, 3_u8, 2_u8, 1_u8, 0_u8],
];
unsafe fn nes_mapper_apply(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper244_ref();
        nes_load_prgrom_32k(0_u8, state.prg as u16, nes);
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            nes_load_chrrom_8k(0_u8, state.chr as u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper244() = mapper244_state_t { prg: 0, chr: 0 };
        nes_mapper_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if data as u32 & 0x8_u32 != 0 {
            nes.nes_mapper.state.mapper244().chr = MAPPER244_CHR_PERM
                [((data as i32 >> 4_i32) as u32 & 0x7_u32) as usize]
                [(data as u32 & 0x7_u32) as usize];
        } else {
            nes.nes_mapper.state.mapper244().prg = MAPPER244_PRG_PERM
                [((data as i32 >> 4_i32) as u32 & 0x3_u32) as usize]
                [(data as u32 & 0x3_u32) as usize];
        }
        nes_mapper_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        nes_mapper_apply(nes);
    }
}
pub unsafe fn nes_mapper244_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M244Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M244Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M244StateReapply);
    NES_OK
}
