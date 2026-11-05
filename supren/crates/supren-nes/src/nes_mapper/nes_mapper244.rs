/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper244 {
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
impl Mapper244 {
    fn nes_mapper_apply(&self, v: &mut MapperView<'_>) {
        let state = *self;
        v.load_prgrom_32k(0_u8, state.prg as u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, state.chr as u16);
        }
    }
}
impl MapperHooks for Mapper244 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper244 { prg: 0, chr: 0 };
        self.nes_mapper_apply(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let m = &mut *self;
        if data & 0x8 != 0 {
            m.chr = MAPPER244_CHR_PERM[usize::from((data >> 4) & 0x7)][usize::from(data & 0x7)];
        } else {
            m.prg = MAPPER244_PRG_PERM[usize::from((data >> 4) & 0x3)][usize::from(data & 0x3)];
        }
        self.nes_mapper_apply(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.nes_mapper_apply(v);
    }
}
pub fn nes_mapper244_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
