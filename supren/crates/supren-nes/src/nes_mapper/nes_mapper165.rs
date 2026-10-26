/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper165_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub chr_latch: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub chr_ram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    if !m.is_null() && !(*m).chr_ram.is_null() {
        nes_free((*m).chr_ram as *mut ());
        (*m).chr_ram = ::core::ptr::null_mut::<u8>();
    }
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper165_set_chr_slot(
    mut nes: *mut nes,
    mut m: *mut mapper165_t,
    mut slot: u8,
    mut page: u8,
) {
    let mut base: *mut u8 = (*m).chr_ram;
    if page as u32 == 0_u32 && !base.is_null() {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(slot as u32).wrapping_mul(4_u32).wrapping_add(0_u32) as usize] =
            base.offset((0_u32).wrapping_mul(1024_u32) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(slot as u32).wrapping_mul(4_u32).wrapping_add(1_u32) as usize] =
            base.offset((1_u32).wrapping_mul(1024_u32) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(slot as u32).wrapping_mul(4_u32).wrapping_add(2_u32) as usize] =
            base.offset((2_u32).wrapping_mul(1024_u32) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(slot as u32).wrapping_mul(4_u32).wrapping_add(3_u32) as usize] =
            base.offset((3_u32).wrapping_mul(1024_u32) as isize);
        return;
    }
    let mut p4 = u16::from(page >> 2);
    if (*m).chr_bank_count as u32 != 0_u32 {
        p4 = (p4 as u32).wrapping_rem(if ((*m).chr_bank_count as u32).wrapping_div(4_u32) != 0 {
            ((*m).chr_bank_count as u32).wrapping_div(4_u32)
        } else {
            1_u32
        }) as u16;
    }
    nes_load_chrrom_4k(nes, slot, p4);
}
unsafe fn mapper165_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    let prg_mode = (*m).bank_select >> 6 & 1;
    let last: u16 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u16;
    let slast: u16 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u16;
    let mut prg: [u16; 4] = [0; 4];
    if prg_mode as u32 == 0_u32 {
        prg[0_usize] = u16::from((*m).bank_values[6_usize]) % (*m).prg_bank_count;
        prg[1_usize] = u16::from((*m).bank_values[7_usize]) % (*m).prg_bank_count;
        prg[2_usize] = slast;
        prg[3_usize] = last;
    } else {
        prg[0_usize] = slast;
        prg[1_usize] = u16::from((*m).bank_values[7_usize]) % (*m).prg_bank_count;
        prg[2_usize] = u16::from((*m).bank_values[6_usize]) % (*m).prg_bank_count;
        prg[3_usize] = last;
    }
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        nes_load_prgrom_8k(nes, i, prg[i as usize]);
        i = i.wrapping_add(1);
    }
    mapper165_set_chr_slot(
        nes,
        m,
        0_u8,
        (*m).bank_values[(if (*m).chr_latch[0_usize] != 0 {
            1_u32
        } else {
            0_u32
        }) as usize],
    );
    mapper165_set_chr_slot(
        nes,
        m,
        1_u8,
        (*m).bank_values[(if (*m).chr_latch[1_usize] != 0 {
            4_u32
        } else {
            2_u32
        }) as usize],
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper165_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper165_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if (*nes).nes_rom.chr_rom_size as u32 != 0_u32 && (*m).chr_ram.is_null() {
        (*m).chr_ram = nes_malloc(4096_i32) as *mut u8;
        if !(*m).chr_ram.is_null() {
            nes_memset((*m).chr_ram as *mut (), 0_i32, 4096_usize);
        }
    }
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    mapper165_update_banks(nes);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    if m.is_null() {
        return;
    }
    match address as u32 & 0xe001_u32 {
        32768 => {
            (*m).bank_select = data;
            mapper165_update_banks(nes);
        }
        32769 => {
            (*m).bank_values[((*m).bank_select as u32 & 0x7_u32) as usize] = data;
            mapper165_update_banks(nes);
        }
        40960 => {
            (*m).mirroring = (data as u32 & 1_u32) as u8;
            if (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if (*m).mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
        }
        49152 => {
            (*m).irq_latch = data;
        }
        49153 => {
            (*m).irq_reload = 1_u8;
        }
        57344 => {
            (*m).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57345 => {
            (*m).irq_enabled = 1_u8;
        }
        40961 | _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    if m.is_null() {
        return;
    }
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*m).irq_counter == 0 || (*m).irq_reload != 0 {
        (*m).irq_counter = (*m).irq_latch;
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    }
    if (*m).irq_counter == 0 && (*m).irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
    (*m).irq_reload = 0_u8;
}
unsafe fn nes_mapper_ppu(mut nes: *mut nes, mut address: u16) {
    let mut m: *mut mapper165_t = (*nes).nes_mapper.mapper_register as *mut mapper165_t;
    if m.is_null() {
        return;
    }
    match address as u32 & 0x1ff8_u32 {
        4048 | 4072 => {
            (*m).chr_latch[((address >> 12) & 1) as usize] = (if address as u32 & 0x8_u32 == 0x8_u32
            {
                1_u32
            } else {
                0_u32
            }) as u8;
            mapper165_update_banks(nes);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper165_update_banks(nes);
}
pub unsafe fn nes_mapper165_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_ppu = Some(nes_mapper_ppu as unsafe fn(*mut nes, u16) -> ())
        as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    (*nes).nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
