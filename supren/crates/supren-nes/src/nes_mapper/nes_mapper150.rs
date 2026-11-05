/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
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
unsafe fn mapper150_update(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let chr_page: u8 =
            ((m.regs[4_usize] as u32 & 0x1_u32) << 2_i32 | m.regs[6_usize] as u32 & 0x3_u32) as u8;
        nes_load_prgrom_32k(0_u8, (m.regs[5_usize] as u32 & 0x3_u32) as u16, nes);
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            nes_load_chrrom_8k(0_u8, chr_page as u16, nes);
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            match (m.regs[7_usize] as i32 >> 1_i32) as u32 & 0x3_u32 {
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
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper150_t {
            regs: [0; 8],
            current: 0,
        };
        if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper150_update(nes);
    }
}
unsafe fn mapper150_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xc101_u32 {
            16640 => {
                state(&mut nes.nes_mapper.state).current = (data as u32 & 0x7_u32) as u8;
            }
            16641 => {
                let m = state(&mut nes.nes_mapper.state);
                m.regs[m.current as usize] = (data as u32 & 0x7_u32) as u8;
                mapper150_update(nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper150_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper150_write(nes, address, data);
    }
}
unsafe fn ns_mapper150_read(nes: &mut nes, address: u16) -> u8 {
    if address as u32 & 0xc101_u32 == 0x4101_u32 {
        let m = state_ref(&nes.nes_mapper.state);
        return (0xf8_u32 | m.regs[m.current as usize] as u32 & 0x7_u32) as u8;
    }
    0_u8
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe { ns_mapper150_read(nes, address) }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe { ns_mapper150_read(nes, address) }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper150_update(nes);
    }
}
pub unsafe fn nes_mapper150_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M150Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M150Apu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M150Sram);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M150ReadApu);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M150ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M150StateReapply);
    NES_OK
}
