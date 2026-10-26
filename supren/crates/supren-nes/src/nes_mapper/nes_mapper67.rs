/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_16k};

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
pub struct nes_mapper67_t {
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
#[inline]
unsafe fn mapper67_load_chr2k(mut nes: *mut nes, mut slot: u8, mut bank: u8) {
    let mut num_1k: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if num_1k as u32 == 0_u32 {
        return;
    }
    nes_load_chrrom_1k(
        nes,
        (slot as u32).wrapping_mul(2_u32) as u8,
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_rem(num_1k as u32) as u16,
    );
    nes_load_chrrom_1k(
        nes,
        (slot as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
        (bank as u32)
            .wrapping_mul(2_u32)
            .wrapping_add(1_u32)
            .wrapping_rem(num_1k as u32) as u16,
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper67_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut nes_mapper67_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper67_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper67_t>() as usize,
    );
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        ((*nes).nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16,
    );
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        mapper67_load_chr2k(nes, i, i);
        i = i.wrapping_add(1);
    }
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut nes_mapper67_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper67_t;
    match address as u32 & 0xf800_u32 {
        34816 => {
            mapper67_load_chr2k(nes, 0_u8, data);
        }
        38912 => {
            mapper67_load_chr2k(nes, 1_u8, data);
        }
        43008 => {
            mapper67_load_chr2k(nes, 2_u8, data);
        }
        47104 => {
            mapper67_load_chr2k(nes, 3_u8, data);
        }
        51200 => {
            if (*r).irq_latch == 0 {
                (*r).irq_counter = ((*r).irq_counter & 0x00ff) | (u16::from(data) << 8);
            } else {
                (*r).irq_counter = ((*r).irq_counter & 0xff00) | u16::from(data);
            }
            (*r).irq_latch = ((*r).irq_latch == 0) as u8;
        }
        55296 => {
            (*r).irq_enable = (data >> 4) & 1;
            (*r).irq_latch = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        59392 => match data as u32 & 3_u32 {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            3 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
            _ => {}
        },
        63488 => {
            nes_load_prgrom_16k(
                nes,
                0_u8,
                (u16::from(data) % (*nes).nes_rom.prg_rom_size) as u16,
            );
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut nes_mapper67_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper67_t;
    if (*r).irq_enable == 0 {
        return;
    }
    let mut old: u16 = (*r).irq_counter;
    (*r).irq_counter = (*r).irq_counter.wrapping_sub(cycles);
    if (*r).irq_counter > old {
        (*r).irq_enable = 0_u8;
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper67_init(mut nes: *mut nes) -> i32 {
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
