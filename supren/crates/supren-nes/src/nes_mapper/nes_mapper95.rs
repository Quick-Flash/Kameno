/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper95_t {
    // SAFETY: see above.
    unsafe { s.mapper95() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper95_t {
    // SAFETY: see above.
    unsafe { s.mapper95_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper95_t {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
    pub mirror_cache: [u8; 8],
    pub last_ppu_slot: u8,
    pub current_mirror: u8,
    pub in_background: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper95_apply_mirror(nes: &mut nes, slot: u8) {
    let mirror: u8 = (state_ref(&nes.nes_mapper.state).mirror_cache
        [(slot as u32 & 0x7_u32) as usize] as u32
        & 0x1_u32) as u8;
    if state_ref(&nes.nes_mapper.state).current_mirror as i32 == mirror as i32 {
        return;
    }
    state(&mut nes.nes_mapper.state).current_mirror = mirror;
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        nes.nes_ppu.banks.nametable[i as usize] = crate::nes::PpuNameBank::Vram(mirror);
        i = i.wrapping_add(1);
    }
}
unsafe fn mapper95_sync(nes: &mut nes) {
    unsafe {
        let prg_count: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes_load_prgrom_8k(
            0_u8,
            state_ref(&nes.nes_mapper.state).prg[0_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            state_ref(&nes.nes_mapper.state).prg[1_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            (if prg_count as u32 > 1_u32 {
                (prg_count as u32).wrapping_sub(2_u32) as u16 as u32
            } else {
                0_u32
            }) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            3_u8,
            (if prg_count as u32 > 0_u32 {
                (prg_count as u32).wrapping_sub(1_u32) as u16 as u32
            } else {
                0_u32
            }) as u16,
            nes,
        );
        mapper95_apply_mirror(nes, state_ref(&nes.nes_mapper.state).last_ppu_slot);
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            return;
        }
        nes_load_chrrom_1k(
            0_u8,
            (state_ref(&nes.nes_mapper.state).chr[0_usize] as u32 & 0x1e_u32) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            1_u8,
            (state_ref(&nes.nes_mapper.state).chr[0_usize] as u32 & 0x1e_u32).wrapping_add(1_u32)
                as u16,
            nes,
        );
        nes_load_chrrom_1k(
            2_u8,
            (state_ref(&nes.nes_mapper.state).chr[1_usize] as u32 & 0x1e_u32) as u16,
            nes,
        );
        nes_load_chrrom_1k(
            3_u8,
            (state_ref(&nes.nes_mapper.state).chr[1_usize] as u32 & 0x1e_u32).wrapping_add(1_u32)
                as u16,
            nes,
        );
        nes_load_chrrom_1k(
            4_u8,
            state_ref(&nes.nes_mapper.state).chr[2_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            5_u8,
            state_ref(&nes.nes_mapper.state).chr[3_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            6_u8,
            state_ref(&nes.nes_mapper.state).chr[4_usize] as u16,
            nes,
        );
        nes_load_chrrom_1k(
            7_u8,
            state_ref(&nes.nes_mapper.state).chr[5_usize] as u16,
            nes,
        );
    }
}
pub(crate) unsafe fn mapper95_state_reapply(nes: &mut nes) {
    unsafe {
        mapper95_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper95_t {
            reg_select: 0,
            prg: [0; 2],
            chr: [0; 6],
            mirror_cache: [0; 8],
            last_ppu_slot: 0,
            current_mirror: 0xff,
            in_background: 0,
        };
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0, 0, nes);
        }
        mapper95_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).reg_select = data;
            }
            32769 => match state_ref(&nes.nes_mapper.state).reg_select as u32 & 0x7_u32 {
                0 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[0_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[1_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    m.mirror_cache[0_usize] = m.mirror_cache[1_usize];
                    mapper95_sync(nes);
                }
                1 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[1_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[3_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    m.mirror_cache[2_usize] = m.mirror_cache[3_usize];
                    mapper95_sync(nes);
                }
                2 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[2_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[4_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    mapper95_sync(nes);
                }
                3 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[3_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[5_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    mapper95_sync(nes);
                }
                4 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[4_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[6_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    mapper95_sync(nes);
                }
                5 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.chr[5_usize] = (data as u32 & 0x1f_u32) as u8;
                    m.mirror_cache[7_usize] = ((data as i32 >> 5_u32) as u32 & 0x1_u32) as u8;
                    mapper95_sync(nes);
                }
                6 => {
                    state(&mut nes.nes_mapper.state).prg[0_usize] = data;
                    mapper95_sync(nes);
                }
                7 => {
                    state(&mut nes.nes_mapper.state).prg[1_usize] = data;
                    mapper95_sync(nes);
                }
                _ => {}
            },
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_ppu(nes: &mut nes, address: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).in_background == 0 || address as u32 >= 0x2000_u32 {
            return;
        }
        state(&mut nes.nes_mapper.state).last_ppu_slot = (address as i32 >> 10_u32) as u8;
        mapper95_apply_mirror(nes, state_ref(&nes.nes_mapper.state).last_ppu_slot);
    }
}
pub(crate) unsafe fn nes_mapper_render_screen(nes: &mut nes, mode: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).in_background =
            (if mode as i32 != 0 { 1_u32 } else { 0_u32 }) as u8;
        if state_ref(&nes.nes_mapper.state).in_background != 0 {
            mapper95_apply_mirror(nes, state_ref(&nes.nes_mapper.state).last_ppu_slot);
        }
    }
}
pub unsafe fn nes_mapper95_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M95Init);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M95StateReapply);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M95Write);
    nes.nes_mapper.mapper_ppu = Some(crate::hooks::PpuHook::M95Ppu);
    nes.nes_mapper.mapper_ppu_tile_min = 0_u8;
    nes.nes_mapper.mapper_ppu_tile_max = 0xff_u8;
    nes.nes_mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::M95RenderScreen);
    NES_OK
}
