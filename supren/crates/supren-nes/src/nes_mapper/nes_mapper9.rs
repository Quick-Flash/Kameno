/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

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
pub struct mapper9_reg_t {
    pub prg: u8,
    pub creg: [u8; 4],
    pub latch0: u8,
    pub latch1: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_deinit")
)]
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).owned_storage {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.mapper9_update_prg")
)]
unsafe fn mapper9_update_prg(mut nes: *mut nes) {
    let mut mapper_reg: *mut mapper9_reg_t =
        (*nes).nes_mapper.mapper_register as *mut mapper9_reg_t;
    let num_8k = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    if num_8k < 4 {
        return;
    }
    nes_load_prgrom_8k(nes, 0_u8, u16::from((*mapper_reg).prg) % num_8k);
    nes_load_prgrom_8k(nes, 1_u8, num_8k.wrapping_sub(3) % num_8k);
    nes_load_prgrom_8k(nes, 2_u8, num_8k.wrapping_sub(2) % num_8k);
    nes_load_prgrom_8k(nes, 3_u8, num_8k.wrapping_sub(1));
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_init")
)]
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        #[cfg(not(target_os = "none"))]
        {
            (*nes).nes_mapper.mapper_register =
                nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper9_reg_t>() as u16);
        }
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper9_reg_t =
        (*nes).nes_mapper.mapper_register as *mut mapper9_reg_t;
    nes_memset(
        mapper_reg as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper9_reg_t>() as usize,
    );
    (*mapper_reg).latch0 = 1_u8;
    (*mapper_reg).latch1 = 1_u8;
    if (*nes).nes_rom.prg_rom_size.wrapping_mul(2) < 4 {
        return;
    }
    mapper9_update_prg(nes);
    nes_load_chrrom_4k(
        nes,
        0_u8,
        u16::from((*mapper_reg).creg[usize::from((*mapper_reg).latch0 & 1)]),
    );
    nes_load_chrrom_4k(
        nes,
        1_u8,
        (*mapper_reg).creg[2 + usize::from((*mapper_reg).latch1 & 1)] as u16,
    );
    nes_ppu_screen_mirrors(
        nes,
        if (*nes).nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        },
    );
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_write")
)]
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut mapper_reg: *mut mapper9_reg_t =
        (*nes).nes_mapper.mapper_register as *mut mapper9_reg_t;
    match address & 0xf000 {
        40960 => {
            (*mapper_reg).prg = data & 0x0f;
            mapper9_update_prg(nes);
        }
        45056 => {
            (*mapper_reg).creg[0] = data & 0x1f;
            nes_load_chrrom_4k(
                nes,
                0_u8,
                u16::from((*mapper_reg).creg[usize::from((*mapper_reg).latch0 & 1)]),
            );
        }
        49152 => {
            (*mapper_reg).creg[1] = data & 0x1f;
            nes_load_chrrom_4k(
                nes,
                0_u8,
                (*mapper_reg).creg[usize::from((*mapper_reg).latch0)] as u16,
            );
        }
        53248 => {
            (*mapper_reg).creg[2] = data & 0x1f;
            nes_load_chrrom_4k(
                nes,
                1_u8,
                (*mapper_reg).creg[2 + usize::from((*mapper_reg).latch1 & 1)] as u16,
            );
        }
        57344 => {
            (*mapper_reg).creg[3] = data & 0x1f;
            nes_load_chrrom_4k(
                nes,
                1_u8,
                (*mapper_reg).creg[2 + usize::from((*mapper_reg).latch1 & 1)] as u16,
            );
        }
        61440 => {
            nes_ppu_screen_mirrors(
                nes,
                if data & 1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_ppu")
)]
unsafe fn nes_mapper_ppu(mut nes: *mut nes, mut address: u16) {
    let mut mapper_reg: *mut mapper9_reg_t =
        (*nes).nes_mapper.mapper_register as *mut mapper9_reg_t;
    if address == 0x0fd8 {
        (*mapper_reg).latch0 = 0_u8;
        nes_load_chrrom_4k(nes, 0_u8, (*mapper_reg).creg[0_usize] as u16);
    } else if address == 0x0fe8 {
        (*mapper_reg).latch0 = 1_u8;
        nes_load_chrrom_4k(nes, 0_u8, (*mapper_reg).creg[1_usize] as u16);
    } else if (0x1fd8..=0x1fdf).contains(&address) {
        (*mapper_reg).latch1 = 0_u8;
        nes_load_chrrom_4k(nes, 1_u8, (*mapper_reg).creg[2_usize] as u16);
    } else if (0x1fe8..=0x1fef).contains(&address) {
        (*mapper_reg).latch1 = 1_u8;
        nes_load_chrrom_4k(nes, 1_u8, (*mapper_reg).creg[3_usize] as u16);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper9_init")
)]
pub unsafe fn nes_mapper9_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    #[cfg(not(target_os = "none"))]
    {
        (*nes).nes_mapper.mapper_deinit = Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    }
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_ppu = Some(nes_mapper_ppu as unsafe fn(*mut nes, u16) -> ())
        as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    (*nes).nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
