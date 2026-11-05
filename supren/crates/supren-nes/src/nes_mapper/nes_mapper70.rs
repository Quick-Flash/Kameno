/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut nes_mapper70_t {
    // SAFETY: see above.
    unsafe { s.mapper70() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper70_t {
    // SAFETY: see above.
    unsafe { s.mapper70_ref() }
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
pub struct nes_mapper70_t {
    pub mirroring_control: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper70_uses_mirroring_control(nes: &nes) -> u8 {
    u8::from(nes.nes_rom.prg_rom_size <= 8)
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper70_t {
            mirroring_control: 0,
        };
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, nes.nes_rom.prg_rom_size.wrapping_sub(1), nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        let mirror_type = if mapper70_uses_mirroring_control(nes) != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_AUTO
        };
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        let mirror_control: u8 = mapper70_uses_mirroring_control(nes);
        if mirror_control != 0 {
            if data as u32 & 0x80_u32 != 0 {
                state(&mut nes.nes_mapper.state).mirroring_control = 1_u8;
            }
            if state_ref(&nes.nes_mapper.state).mirroring_control != 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if data & 0x80 != 0 {
                        NES_MIRROR_ONE_SCREEN1
                    } else {
                        NES_MIRROR_ONE_SCREEN0
                    },
                );
            }
        }
        nes_load_prgrom_16k(
            0_u8,
            u16::from(data >> 4) & if mirror_control != 0 { 0x7 } else { 0xf },
            nes,
        );
        nes_load_chrrom_8k(0_u8, u16::from(data & 0x0f), nes);
    }
}
pub unsafe fn nes_mapper70_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M70Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M70Write);
    NES_OK
}
