/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper150_t {
    // SAFETY: see above.
    unsafe { s.mapper150() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper150_t {
    // SAFETY: see above.
    unsafe { s.mapper150_ref() }
}

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper150_t {
    pub regs: [u8; 8],
    pub current: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper150_update(nes: &mut Machine) {
    let m = *state_ref(&nes.mapper.state);
    let chr_page: u8 = (m.regs[4_usize] & 0x1) << 2 | m.regs[6_usize] & 0x3;
    nes_load_prgrom_32k(0_u8, u16::from(m.regs[5_usize] & 0x3), nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, chr_page as u16, nes);
    }
    if nes.rom.four_screen == 0 {
        match (m.regs[7_usize] >> 1) & 0x3 {
            0 => nes_ppu_screen_mirrors(nes, NES_MIRROR_MAPPER),
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            _ => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
        }
    }
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    *state(&mut nes.mapper.state) = mapper150_t {
        regs: [0; 8],
        current: 0,
    };
    if nes.rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper150_update(nes);
}
fn mapper150_write(nes: &mut Machine, address: u16, data: u8) {
    match address & 0xc101 {
        16640 => {
            state(&mut nes.mapper.state).current = data & 0x7;
        }
        16641 => {
            let m = state(&mut nes.mapper.state);
            m.regs[m.current as usize] = data & 0x7;
            mapper150_update(nes);
        }
        _ => {}
    };
}
pub(crate) fn nes_mapper_apu(nes: &mut Machine, address: u16, data: u8) {
    mapper150_write(nes, address, data);
}
pub(crate) fn nes_mapper_sram(nes: &mut Machine, address: u16, data: u8) {
    mapper150_write(nes, address, data);
}
fn ns_mapper150_read(nes: &mut Machine, address: u16) -> u8 {
    if address & 0xc101 == 0x4101 {
        let m = state_ref(&nes.mapper.state);
        return 0xf8 | m.regs[m.current as usize] & 0x7;
    }
    0_u8
}
pub(crate) fn nes_mapper_read_apu(nes: &mut Machine, address: u16) -> u8 {
    ns_mapper150_read(nes, address)
}
pub(crate) fn nes_mapper_read_sram(nes: &mut Machine, address: u16) -> u8 {
    ns_mapper150_read(nes, address)
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut Machine) {
    mapper150_update(nes);
}
pub fn nes_mapper150_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M150Init);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::M150Apu);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::M150Sram);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M150ReadApu);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M150ReadSram);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M150StateReapply);
    NES_OK
}
