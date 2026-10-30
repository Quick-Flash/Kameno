/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
unsafe fn mapper79_write(nes: &mut nes, address: u16, data: u8) {
    if address as u32 & 0xe100_u32 != 0x4100_u32 {
        return;
    }
    nes_load_prgrom_32k(0_u8, u16::from((data >> 3) & 1), nes);
    nes_load_chrrom_8k(0_u8, (data as u32 & 0x7_u32) as u16, nes);
}
pub(crate) unsafe fn nes_mapper_apu_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0x4100_u32 && address as u32 <= 0x5fff_u32 {
            mapper79_write(nes, address, data);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper79_write(nes, address, data);
    }
}
pub unsafe fn nes_mapper79_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M79Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M79ApuWrite);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M79Write);
    NES_OK
}
