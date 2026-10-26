/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
#[cfg(not(target_os = "none"))]
use crate::nes_default::{nes_malloc, nes_memset};

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper_init")
)]
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    #[cfg(not(target_os = "none"))]
    if !(*nes).owned_storage && (*nes).nes_rom.prg_ram != 0 && (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE).cast::<u8>();
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram.cast(), 0_i32, SRAM_SIZE as usize);
        }
    }
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, (*nes).nes_rom.prg_rom_size.wrapping_sub(1));
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper_write")
)]
unsafe fn nes_mapper_write(mut nes: *mut nes, mut write_addr: u16, mut data: u8) {}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper0.nes_mapper0_init")
)]
pub unsafe fn nes_mapper0_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
