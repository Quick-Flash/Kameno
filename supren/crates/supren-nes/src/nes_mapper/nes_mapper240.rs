/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_apu_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if address as i32 >= 0x4020_i32 && address as i32 <= 0x5fff_i32 {
        nes_load_prgrom_32k(nes, 0_u8, (data as i32 >> 4_i32 & 0xf_i32) as u16);
        nes_load_chrrom_8k(nes, 0_u8, (data as i32 & 0xf_i32) as u16);
    }
}
pub unsafe fn nes_mapper240_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
