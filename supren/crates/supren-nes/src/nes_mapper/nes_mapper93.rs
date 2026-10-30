/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_prg_bank_byte;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn mapper93_state_reapply(nes: &mut nes) {
    unsafe {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, (nes.nes_rom.prg_rom_size as i32 - 1_i32) as u16, nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
    }
}
fn mapper93_bus_conflict(nes: &nes, address: u16, mut data: u8) -> u8 {
    if let Some(byte) = nes_prg_bank_byte(
        nes,
        usize::from(address >> 13).wrapping_sub(4),
        usize::from(address & 0x1fff),
    ) {
        data &= byte;
    }
    data
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, mut data: u8) {
    data = mapper93_bus_conflict(nes, address, data);
    nes_load_prgrom_16k(0_u8, ((data as i32 >> 4_i32) as u32 & 0x7_u32) as u16, nes);
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    if address as u32 == 0x6000_u32 {
        nes_load_prgrom_16k(0_u8, data as u16, nes);
    }
}
pub unsafe fn nes_mapper93_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M93Init);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M93StateReapply);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M93Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M93Sram);
    NES_OK
}
