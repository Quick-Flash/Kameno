/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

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
pub struct nes_mapper65_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: i32,
    pub irq_reload: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper65_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut nes_mapper65_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper65_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper65_t>() as usize,
    );
    let num_8k = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    (*r).prg[0_usize] = 0_u8;
    (*r).prg[1_usize] = 0_u8;
    (*r).prg[2_usize] = (num_8k as u32).wrapping_sub(2_u32) as u8;
    nes_load_prgrom_8k(nes, 0_u8, (*r).prg[0_usize] as u16);
    nes_load_prgrom_8k(nes, 1_u8, (*r).prg[1_usize] as u16);
    nes_load_prgrom_8k(nes, 2_u8, (*r).prg[2_usize] as u16);
    nes_load_prgrom_8k(nes, 3_u8, num_8k.wrapping_sub(1));
    let mut i: u8 = 0_u8;
    while i < 8 {
        (*r).chr[i as usize] = 0_u8;
        nes_load_chrrom_1k(nes, i, (*r).chr[i as usize] as u16);
        i = i.wrapping_add(1);
    }
    nes_ppu_screen_mirrors(
        nes,
        if (*nes).nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        },
    );
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut nes_mapper65_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper65_t;
    let num_8k = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    if address & 0xfff8 == 0xb000 {
        let slot = (address & 7) as u8;
        (*r).chr[slot as usize] = data;
        nes_load_chrrom_1k(nes, slot, data as u16);
        return;
    }
    match address {
        32768 => {
            (*r).prg[0_usize] = data;
            nes_load_prgrom_8k(nes, 0_u8, u16::from(data) % num_8k);
        }
        36865 => {
            nes_ppu_screen_mirrors(
                nes,
                if data & 0x80 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
        36867 => {
            (*r).irq_enable = (if data as u32 & 0x80_u32 != 0 {
                1_u32
            } else {
                0_u32
            }) as u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        36868 => {
            (*r).irq_counter = i32::from((*r).irq_reload);
        }
        36869 => {
            (*r).irq_reload = ((*r).irq_reload & 0x00ff) | (u16::from(data) << 8);
        }
        36870 => {
            (*r).irq_reload = ((*r).irq_reload & 0xff00) | u16::from(data);
        }
        40960 => {
            (*r).prg[1_usize] = data;
            nes_load_prgrom_8k(nes, 1_u8, u16::from(data) % num_8k);
        }
        49152 => {
            (*r).prg[2_usize] = data;
            nes_load_prgrom_8k(nes, 2_u8, u16::from(data) % num_8k);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut nes_mapper65_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper65_t;
    if (*r).irq_enable == 0 {
        return;
    }
    (*r).irq_counter -= cycles as i32;
    if (*r).irq_counter < -(4_i32) {
        (*r).irq_enable = 0_u8;
        (*r).irq_counter = -(1_i32);
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper65_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
