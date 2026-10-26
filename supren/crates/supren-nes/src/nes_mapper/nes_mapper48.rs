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
pub struct mapper48_t {
    pub prg: [u8; 2],
    pub chr2: [u8; 2],
    pub chr1: [u8; 4],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper48_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper48_t = (*nes).nes_mapper.mapper_register as *mut mapper48_t;
    let mut last: u8 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let mut slast: u8 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u8;
    nes_load_prgrom_8k(nes, 0_u8, ((*m).prg[0] % (*m).prg_bank_count) as u16);
    nes_load_prgrom_8k(nes, 1_u8, ((*m).prg[1] % (*m).prg_bank_count) as u16);
    nes_load_prgrom_8k(nes, 2_u8, slast as u16);
    nes_load_prgrom_8k(nes, 3_u8, last as u16);
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    nes_load_chrrom_1k(
        nes,
        0_u8,
        ((*m).chr2[0_usize] as u32)
            .wrapping_mul(2_u32)
            .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
    );
    nes_load_chrrom_1k(
        nes,
        1_u8,
        ((*m).chr2[0_usize] as u32)
            .wrapping_mul(2_u32)
            .wrapping_add(1_u32)
            .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
    );
    nes_load_chrrom_1k(
        nes,
        2_u8,
        ((*m).chr2[1_usize] as u32)
            .wrapping_mul(2_u32)
            .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
    );
    nes_load_chrrom_1k(
        nes,
        3_u8,
        ((*m).chr2[1_usize] as u32)
            .wrapping_mul(2_u32)
            .wrapping_add(1_u32)
            .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
    );
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        nes_load_chrrom_1k(
            nes,
            (4_u32).wrapping_add(i as u32) as u8,
            ((*m).chr1[i as usize] % (*m).chr_bank_count) as u16,
        );
        i = i.wrapping_add(1);
    }
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            (if (*m).mirror as u32 & 0x40_u32 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            }) as u32,
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper48_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper48_t = (*nes).nes_mapper.mapper_register as *mut mapper48_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper48_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    mapper48_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper48_t = (*nes).nes_mapper.mapper_register as *mut mapper48_t;
    match address as u32 & 0xe003_u32 {
        32768 => {
            (*m).prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
            mapper48_update_banks(nes);
        }
        32769 => {
            (*m).prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
            mapper48_update_banks(nes);
        }
        32770 => {
            (*m).chr2[0_usize] = data;
            mapper48_update_banks(nes);
        }
        32771 => {
            (*m).chr2[1_usize] = data;
            mapper48_update_banks(nes);
        }
        40960 => {
            (*m).chr1[0_usize] = data;
            mapper48_update_banks(nes);
        }
        40961 => {
            (*m).chr1[1_usize] = data;
            mapper48_update_banks(nes);
        }
        40962 => {
            (*m).chr1[2_usize] = data;
            mapper48_update_banks(nes);
        }
        40963 => {
            (*m).chr1[3_usize] = data;
            mapper48_update_banks(nes);
        }
        49152 => {
            (*m).mirror = data;
            mapper48_update_banks(nes);
        }
        49153 => {
            (*m).irq_latch = data;
        }
        49154 => {
            (*m).irq_counter = (*m).irq_latch;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        49155 => {
            (*m).irq_enabled = 1_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper48_t = (*nes).nes_mapper.mapper_register as *mut mapper48_t;
    if (*m).irq_enabled == 0 {
        return;
    }
    if (*m).irq_counter as u32 == 0xff_u32 {
        (*m).irq_counter = (*m).irq_latch;
        (*m).irq_enabled = 0_u8;
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_add(1);
    };
}
pub unsafe fn nes_mapper48_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
