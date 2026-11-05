/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper82_register {
    // SAFETY: see above.
    unsafe { s.mapper82() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper82_register {
    // SAFETY: see above.
    unsafe { s.mapper82_ref() }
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
pub struct mapper82_register {
    pub chr: [u8; 6],
    pub ram_permission: [u8; 3],
    pub chr_mode: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper82_update_chr(nes: &mut nes) {
    let r = *state_ref(&nes.nes_mapper.state);
    if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
        return;
    }
    if r.chr_mode as i32 == 0_i32 {
        nes_load_chrrom_1k(0_u8, (r.chr[0_usize] as u32 & 0xfe_u32) as u8 as u16, nes);
        nes_load_chrrom_1k(
            1_u8,
            (r.chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(2_u8, (r.chr[1_usize] as u32 & 0xfe_u32) as u8 as u16, nes);
        nes_load_chrrom_1k(
            3_u8,
            (r.chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(4_u8, r.chr[2_usize] as u16, nes);
        nes_load_chrrom_1k(5_u8, r.chr[3_usize] as u16, nes);
        nes_load_chrrom_1k(6_u8, r.chr[4_usize] as u16, nes);
        nes_load_chrrom_1k(7_u8, r.chr[5_usize] as u16, nes);
    } else {
        nes_load_chrrom_1k(0_u8, r.chr[2_usize] as u16, nes);
        nes_load_chrrom_1k(1_u8, r.chr[3_usize] as u16, nes);
        nes_load_chrrom_1k(2_u8, r.chr[4_usize] as u16, nes);
        nes_load_chrrom_1k(3_u8, r.chr[5_usize] as u16, nes);
        nes_load_chrrom_1k(4_u8, (r.chr[0_usize] as u32 & 0xfe_u32) as u8 as u16, nes);
        nes_load_chrrom_1k(
            5_u8,
            (r.chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(6_u8, (r.chr[1_usize] as u32 & 0xfe_u32) as u8 as u16, nes);
        nes_load_chrrom_1k(
            7_u8,
            (r.chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            nes,
        );
    };
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper82_register {
            chr: [0; 6],
            ram_permission: [0; 3],
            chr_mode: 0,
        };
        let prg_banks: u8 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
        nes_load_prgrom_8k(0_u8, 0_u16, nes);
        nes_load_prgrom_8k(1_u8, 0_u16, nes);
        nes_load_prgrom_8k(2_u8, 0_u16, nes);
        nes_load_prgrom_8k(
            3_u8,
            (prg_banks as u32).wrapping_sub(1_u32) as u8 as u16,
            nes,
        );
        mapper82_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as i32 {
            32496..=32501 => {
                state(&mut nes.nes_mapper.state).chr[(address as u32 & 0x7_u32) as usize] = data;
                mapper82_update_chr(nes);
            }
            32502 => {
                state(&mut nes.nes_mapper.state).chr_mode =
                    ((data as i32 >> 1_i32) as u32 & 0x1_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    nes_ppu_screen_mirrors(
                        nes,
                        (if data as u32 & 0x1_u32 != 0 {
                            NES_MIRROR_VERTICAL as i32
                        } else {
                            NES_MIRROR_HORIZONTAL as i32
                        }) as u32,
                    );
                }
                mapper82_update_chr(nes);
            }
            32503..=32505 => {
                state(&mut nes.nes_mapper.state).ram_permission
                    [((address as u32).wrapping_sub(0x7ef7_u32) & 0x3_u32) as usize] = data;
            }
            32506 => {
                nes_load_prgrom_8k(0_u8, (data as i32 >> 2_i32) as u16, nes);
            }
            32507 => {
                nes_load_prgrom_8k(1_u8, (data as i32 >> 2_i32) as u16, nes);
            }
            32508 => {
                nes_load_prgrom_8k(2_u8, (data as i32 >> 2_i32) as u16, nes);
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper82_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M82Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M82Sram);
    NES_OK
}
