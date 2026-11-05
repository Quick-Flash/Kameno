/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper255_t {
    // SAFETY: see above.
    unsafe { s.mapper255() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper255_t {
    // SAFETY: see above.
    unsafe { s.mapper255_ref() }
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
pub struct mapper255_t {
    pub prg: u8,
    pub chr: u8,
    pub mode: u8,
    pub mirr: u8,
    pub extra_ram: [u8; 4],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper255_sync(nes: &mut nes) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).mode != 0 {
            nes_load_prgrom_16k(0_u8, state_ref(&nes.nes_mapper.state).prg as u16, nes);
            nes_load_prgrom_16k(1_u8, state_ref(&nes.nes_mapper.state).prg as u16, nes);
        } else {
            nes_load_prgrom_32k(
                0_u8,
                (state_ref(&nes.nes_mapper.state).prg as i32 >> 1_i32) as u16,
                nes,
            );
        }
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            nes_load_chrrom_8k(0_u8, state_ref(&nes.nes_mapper.state).chr as u16, nes);
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if state_ref(&nes.nes_mapper.state).mirr as i32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper255_t {
            prg: 0,
            chr: 0,
            mode: 0,
            mirr: 0,
            extra_ram: [0; 4],
        };
        mapper255_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        let bank: u8 = ((address as i32 >> 14_i32) as u32 & 0x1_u32) as u8;
        m.mirr = ((address as i32 >> 13_i32) as u32 & 0x1_u32) as u8;
        m.mode = ((address as i32 >> 12_i32) as u32 & 0x1_u32) as u8;
        m.chr = (address as u32 & 0x3f_u32 | ((bank as i32) << 6_i32) as u8 as u32) as u8;
        m.prg = ((address as i32 >> 6_i32) as u32 & 0x3f_u32
            | ((bank as i32) << 6_i32) as u8 as u32) as u8;
        mapper255_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if address as u32 & 0x800_u32 != 0 {
        state(&mut nes.nes_mapper.state).extra_ram[(address as u32 & 0x3_u32) as usize] =
            (data as u32 & 0xf_u32) as u8;
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    if address as u32 & 0x800_u32 != 0 {
        return state_ref(&nes.nes_mapper.state).extra_ram[(address as u32 & 0x3_u32) as usize];
    }
    0_u8
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper255_sync(nes);
    }
}
pub unsafe fn nes_mapper255_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M255Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M255Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M255Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M255ReadApu);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M255StateReapply);
    NES_OK
}
