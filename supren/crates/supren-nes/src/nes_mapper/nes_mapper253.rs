/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct mapper253_t {
    pub prg: [u8; 2],
    pub chrlo: [u8; 8],
    pub chrhi: [u8; 8],
    pub mirror: u8,
    pub vlock: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_clock: u32,
    pub chr_ram: [u8; 2048],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
static mut mapper253_mirror_tbl: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn mapper253_sync(mut nes: *mut nes) {
    let mut m: *mut mapper253_t = (*nes).nes_mapper.mapper_register as *mut mapper253_t;
    let mut prg_banks: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    if prg_banks as u32 == 0_u32 {
        return;
    }
    nes_load_prgrom_8k(
        nes,
        0_u8,
        ((*m).prg[0_usize] as i32 % prg_banks as i32) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        1_u8,
        ((*m).prg[1_usize] as i32 % prg_banks as i32) as u16,
    );
    nes_load_prgrom_8k(nes, 2_u8, (prg_banks as u32).wrapping_sub(2_u32) as u16);
    nes_load_prgrom_8k(nes, 3_u8, (prg_banks as u32).wrapping_sub(1_u32) as u16);
    let mut chr_banks: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    let mut i: u8 = 0_u8;
    while (i as u32) < 8_u32 {
        let mut chr: u16 = ((*m).chrlo[i as usize] as i32
            | ((*m).chrhi[i as usize] as u16 as i32) << 8_i32) as u16;
        if ((*m).chrlo[i as usize] as u32 == 4_u32 || (*m).chrlo[i as usize] as u32 == 5_u32)
            && (*m).vlock == 0
        {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i as usize] =
                (&raw mut (*m).chr_ram as *mut u8)
                    .offset((chr as u32 & 1_u32).wrapping_mul(1024_u32) as isize);
        } else if chr_banks as u32 > 0_u32 {
            nes_load_chrrom_1k(nes, i, (chr as i32 % chr_banks as i32) as u16);
        }
        i = i.wrapping_add(1);
    }
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            mapper253_mirror_tbl[((*m).mirror as u32 & 3_u32) as usize],
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper253_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper253_t = (*nes).nes_mapper.mapper_register as *mut mapper253_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper253_t>() as usize,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper253_sync(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper253_t = (*nes).nes_mapper.mapper_register as *mut mapper253_t;
    if address as u32 >= 0xb000_u32 && address as u32 <= 0xe00c_u32 {
        let mut ind: u8 = (((address as u32 & 8_u32 | (address as i32 >> 8_i32) as u32) >> 3_u32)
            .wrapping_add(2_u32)
            & 7_u32) as u8;
        let mut sar: u8 = (address as u32 & 4_u32) as u8;
        let mut clo: u8 = 0;
        if sar != 0 {
            clo = ((*m).chrlo[ind as usize] as u32 & 0xf_u32 | (data as u32 & 0xf_u32) << 4_u32)
                as u8;
            (*m).chrhi[ind as usize] = (data as i32 >> 4_u32) as u8;
        } else {
            clo = ((*m).chrlo[ind as usize] as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
        }
        (*m).chrlo[ind as usize] = clo;
        if ind as u32 == 0_u32 {
            if clo as u32 == 0xc8_u32 {
                (*m).vlock = 0_u8;
            } else if clo as u32 == 0x88_u32 {
                (*m).vlock = 1_u8;
            }
        }
        mapper253_sync(nes);
        return;
    }
    match address as i32 {
        32784 => {
            (*m).prg[0_usize] = data;
            mapper253_sync(nes);
        }
        40976 => {
            (*m).prg[1_usize] = data;
            mapper253_sync(nes);
        }
        37888 => {
            (*m).mirror = (data as u32 & 3_u32) as u8;
            mapper253_sync(nes);
        }
        61440 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*m).irq_latch = ((*m).irq_latch as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
        }
        61444 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*m).irq_latch =
                ((*m).irq_latch as u32 & 0xf_u32 | (data as u32 & 0xf_u32) << 4_u32) as u8;
        }
        61448 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
            (*m).irq_clock = 0_u32;
            (*m).irq_counter = (*m).irq_latch as u16;
            (*m).irq_enable = (if data as u32 & 2_u32 != 0 {
                1_u32
            } else {
                0_u32
            }) as u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper253_t = (*nes).nes_mapper.mapper_register as *mut mapper253_t;
    if (*m).irq_enable == 0 {
        return;
    }
    (*m).irq_clock = (*m)
        .irq_clock
        .wrapping_add((cycles as u32).wrapping_mul(3_u32));
    while (*m).irq_clock >= 341_u32 {
        (*m).irq_clock = (*m).irq_clock.wrapping_sub(341_u32);
        (*m).irq_counter = (*m).irq_counter.wrapping_add(1);
        if (*m).irq_counter as u32 & 0x100_u32 != 0 {
            nes_cpu_irq(nes);
            (*m).irq_counter = (*m).irq_latch as u16;
        }
    }
}
pub unsafe fn nes_mapper253_init(mut nes: *mut nes) -> i32 {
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
