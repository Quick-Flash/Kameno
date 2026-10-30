/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper_init")
)]
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, nes.nes_rom.prg_rom_size.wrapping_sub(1), nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper_write")
)]
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _write_addr: u16, _data: u8) {}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper0_init")
)]
pub unsafe fn nes_mapper0_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M0Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M0Write);
    NES_OK
}
