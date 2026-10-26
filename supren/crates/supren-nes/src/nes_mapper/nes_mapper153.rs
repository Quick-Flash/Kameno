/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k};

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
pub struct mapper153_t {
    pub chr: [u8; 8],
    pub prg_page: u8,
    pub prg_bank_select: u8,
    pub irq_enabled: u8,
    pub irq_reload_low: u8,
    pub irq_reload_high: u8,
    pub irq_reload_pending: u8,
    pub irq_counter: u16,
    pub irq_reload: u16,
    pub prg_page_count: u16,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper153_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper153_t = (*nes).nes_mapper.mapper_register as *mut mapper153_t;
    if (*m).prg_page_count as u32 == 0_u32 {
        return;
    }
    let mut first: u16 =
        (((*m).prg_page as i32 | (*m).prg_bank_select as i32) % (*m).prg_page_count as i32) as u16;
    let mut fixed: u16 =
        (0xf_u32 | (*m).prg_bank_select as u32).wrapping_rem((*m).prg_page_count as u32) as u16;
    nes_load_prgrom_16k(nes, 0_u8, first);
    nes_load_prgrom_16k(nes, 1_u8, fixed);
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            nes_load_chrrom_1k(
                nes,
                i,
                ((*m).chr[i as usize] as i32 % (*m).chr_bank_count as i32) as u16,
            );
            i = i.wrapping_add(1);
        }
    }
}
unsafe fn mapper153_rebuild_prg_bank_select(mut m: *mut mapper153_t) {
    let mut sel: u8 = 0_u8;
    let mut i: u8 = 0_u8;
    while (i as u32) < 8_u32 {
        sel = (sel as u32 | ((*m).chr[i as usize] as u32 & 0x1_u32) << 4_i32) as u8;
        i = i.wrapping_add(1);
    }
    (*m).prg_bank_select = (sel as u32 & 0x10_u32) as u8;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper153_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper153_t = (*nes).nes_mapper.mapper_register as *mut mapper153_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper153_t>() as usize,
    );
    (*m).prg_page_count = (*nes).nes_rom.prg_rom_size;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper153_rebuild_prg_bank_select(m);
    mapper153_update_banks(nes);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper153_t = (*nes).nes_mapper.mapper_register as *mut mapper153_t;
    if m.is_null() {
        return;
    }
    if (address as u32) < 0x8000_u32 {
        return;
    }
    match address as u32 & 0xf_u32 {
        0..=7 => {
            (*m).chr[(address as u32 & 0x7_u32) as usize] = data;
            mapper153_rebuild_prg_bank_select(m);
            mapper153_update_banks(nes);
        }
        8 => {
            (*m).prg_page = (data as u32 & 0xf_u32) as u8;
            mapper153_update_banks(nes);
        }
        9 => match data as u32 & 0x3_u32 {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            _ => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
        },
        10 => {
            (*m).irq_enabled = (data as u32 & 0x1_u32) as u8;
            (*m).irq_counter = (*m).irq_reload;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        11 => {
            (*m).irq_reload_low = data;
            (*m).irq_reload = ((*m).irq_reload as u32 & 0xff00_u32 | data as u32) as u16;
        }
        12 => {
            (*m).irq_reload_high = data;
            (*m).irq_reload =
                ((*m).irq_reload as u32 & 0xff_u32 | ((data as u16 as i32) << 8_i32) as u32) as u16;
        }
        13 => {
            (*m).irq_reload_pending = (if data as u32 & 0x20_u32 != 0 {
                1_u32
            } else {
                0_u32
            }) as u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper153_t = (*nes).nes_mapper.mapper_register as *mut mapper153_t;
    if m.is_null() || (*m).irq_enabled == 0 {
        return;
    }
    if (*m).irq_counter as i32 <= cycles as i32 {
        (*m).irq_counter = 0_u16;
        (*m).irq_enabled = 0_u8;
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter = ((*m).irq_counter as i32 - cycles as i32) as u16;
    };
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper153_rebuild_prg_bank_select((*nes).nes_mapper.mapper_register as *mut mapper153_t);
    mapper153_update_banks(nes);
}
pub unsafe fn nes_mapper153_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
