/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;
use crate::nes_rom::nes_prg_rom_byte;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper51_t {
    // SAFETY: see above.
    unsafe { s.mapper51() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper51_t {
    // SAFETY: see above.
    unsafe { s.mapper51_ref() }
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
pub struct mapper51_t {
    pub bank: u8,
    pub mode: u8,
    pub window_page: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper51_apply(nes: &mut nes) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).mode as u32 & 0x1_u32 != 0 {
            nes_load_prgrom_32k(0_u8, state_ref(&nes.nes_mapper.state).bank as u16, nes);
            let m = state(&mut nes.nes_mapper.state);
            m.window_page = (0x23_u32 | (((m.bank as u16 as i32) << 2_i32) as u32)) as u16;
        } else {
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_16k(
                0_u8,
                ((m.bank as u16 as i32) << 1_i32 | m.mode as i32 >> 1_i32) as u16,
                nes,
            );
            nes_load_prgrom_16k(
                1_u8,
                (((state_ref(&nes.nes_mapper.state).bank as u16 as i32) << 1_i32) as u32 | 0x7_u32)
                    as u16,
                nes,
            );
            let m = state(&mut nes.nes_mapper.state);
            m.window_page = (0x2f_u32 | ((m.bank as u16 as i32) << 2_i32) as u32) as u16;
        }
        nes_ppu_screen_mirrors(
            nes,
            (if state_ref(&nes.nes_mapper.state).mode as u32 == 0x3_u32 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper51_t {
            bank: 0,
            mode: 1,
            window_page: 0,
        };
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper51_apply(nes);
    }
}
unsafe fn mapper51_write_register(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0x8000_u32 {
            state(&mut nes.nes_mapper.state).mode = ((data as i32 >> 3_i32) as u32 & 0x2_u32
                | (data as i32 >> 1_i32) as u32 & 0x1_u32)
                as u8;
        } else if address as u32 >= 0xc000_u32 && address as u32 <= 0xdfff_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.bank = (data as u32 & 0xf_u32) as u8;
            m.mode = ((data as i32 >> 3_i32) as u32 & 0x2_u32 | m.mode as u32 & 0x1_u32) as u8;
        } else {
            state(&mut nes.nes_mapper.state).bank = (data as u32 & 0xf_u32) as u8;
        }
        mapper51_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper51_write_register(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper51_write_register(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    let offset: u16 = (address as u32 & 0x1fff_u32) as u16;
    let total_8k: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    let mut page: u16 = state_ref(&nes.nes_mapper.state).window_page;
    if total_8k as u32 != 0_u32 && page as i32 >= total_8k as i32 {
        page = (page as i32 % total_8k as i32) as u16;
    }
    nes_prg_rom_byte(
        nes,
        (usize::from(page) * 8192).wrapping_add(usize::from(offset)),
    )
    .unwrap_or(0)
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper51_apply(nes);
    }
}
pub unsafe fn nes_mapper51_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M51Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M51Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M51Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M51ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M51StateReapply);
    NES_OK
}
