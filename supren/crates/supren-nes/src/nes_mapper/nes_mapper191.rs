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
pub struct mapper191_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub chr_ram: [u8; 2048],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper191_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper191_t = (*nes).nes_mapper.mapper_register as *mut mapper191_t;
    let prg_mode = ((*m).bank_select >> 6) & 1;
    let chr_mode = ((*m).bank_select >> 7) & 1;
    let mut last: u8 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let mut slast: u8 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u8;
    if prg_mode == 0 {
        nes_load_prgrom_8k(
            nes,
            0_u8,
            u16::from((*m).bank_values[6] % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*m).bank_values[7] % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 2_u8, slast as u16);
        nes_load_prgrom_8k(nes, 3_u8, last as u16);
    } else {
        nes_load_prgrom_8k(nes, 0_u8, slast as u16);
        nes_load_prgrom_8k(
            nes,
            1_u8,
            u16::from((*m).bank_values[7] % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(
            nes,
            2_u8,
            u16::from((*m).bank_values[6] % (*m).prg_bank_count),
        );
        nes_load_prgrom_8k(nes, 3_u8, last as u16);
    }
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    let mut bv: [u8; 8] = [0; 8];
    let mut i: u8 = 0_u8;
    while (i as u32) < 8_u32 {
        bv[i as usize] = (*m).bank_values[i as usize];
        i = i.wrapping_add(1);
    }
    if chr_mode == 0 {
        let mut b0: u8 = (bv[0_usize] as u32 & 0xfe_u32) as u8;
        let mut b1: u8 = (bv[1_usize] as u32 & 0xfe_u32) as u8;
        if b0 as u32 >= 8_u32 {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[0_usize] =
                &raw mut (*m).chr_ram as *mut u8;
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[1_usize] =
                (&raw mut (*m).chr_ram as *mut u8).offset(1024_isize);
        } else {
            nes_load_chrrom_1k(nes, 0_u8, u16::from(b0 % (*m).chr_bank_count));
            nes_load_chrrom_1k(
                nes,
                1_u8,
                (b0 as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
            );
        }
        if b1 as u32 >= 8_u32 {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[2_usize] =
                &raw mut (*m).chr_ram as *mut u8;
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[3_usize] =
                (&raw mut (*m).chr_ram as *mut u8).offset(1024_isize);
        } else {
            nes_load_chrrom_1k(nes, 2_u8, u16::from(b1 % (*m).chr_bank_count));
            nes_load_chrrom_1k(
                nes,
                3_u8,
                (b1 as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
            );
        }
        let mut i_0: u8 = 0_u8;
        while (i_0 as u32) < 4_u32 {
            let mut b: u8 = bv[(2_u32).wrapping_add(i_0 as u32) as usize];
            if b as u32 >= 8_u32 {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
                    [(4_u32).wrapping_add(i_0 as u32) as usize] = (&raw mut (*m).chr_ram
                    as *mut u8)
                    .offset((b as u32 & 1_u32).wrapping_mul(1024_u32) as isize);
            } else {
                nes_load_chrrom_1k(
                    nes,
                    (4_u32).wrapping_add(i_0 as u32) as u8,
                    u16::from(b % (*m).chr_bank_count),
                );
            }
            i_0 = i_0.wrapping_add(1);
        }
    } else {
        let mut i_1: u8 = 0_u8;
        while (i_1 as u32) < 4_u32 {
            let mut b_0: u8 = bv[(2_u32).wrapping_add(i_1 as u32) as usize];
            if b_0 as u32 >= 8_u32 {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i_1 as usize] =
                    (&raw mut (*m).chr_ram as *mut u8)
                        .offset((b_0 as u32 & 1_u32).wrapping_mul(1024_u32) as isize);
            } else {
                nes_load_chrrom_1k(nes, i_1, u16::from(b_0 % (*m).chr_bank_count));
            }
            i_1 = i_1.wrapping_add(1);
        }
        let mut b0_0: u8 = (bv[0_usize] as u32 & 0xfe_u32) as u8;
        let mut b1_0: u8 = (bv[1_usize] as u32 & 0xfe_u32) as u8;
        if b0_0 as u32 >= 8_u32 {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[4_usize] =
                &raw mut (*m).chr_ram as *mut u8;
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[5_usize] =
                (&raw mut (*m).chr_ram as *mut u8).offset(1024_isize);
        } else {
            nes_load_chrrom_1k(nes, 4_u8, u16::from(b0_0 % (*m).chr_bank_count));
            nes_load_chrrom_1k(
                nes,
                5_u8,
                (b0_0 as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
            );
        }
        if b1_0 as u32 >= 8_u32 {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[6_usize] =
                &raw mut (*m).chr_ram as *mut u8;
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[7_usize] =
                (&raw mut (*m).chr_ram as *mut u8).offset(1024_isize);
        } else {
            nes_load_chrrom_1k(nes, 6_u8, u16::from(b1_0 % (*m).chr_bank_count));
            nes_load_chrrom_1k(
                nes,
                7_u8,
                (b1_0 as u32)
                    .wrapping_add(1_u32)
                    .wrapping_rem((*m).chr_bank_count as u32) as u8 as u16,
            );
        }
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper191_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper191_t = (*nes).nes_mapper.mapper_register as *mut mapper191_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper191_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    mapper191_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper191_t = (*nes).nes_mapper.mapper_register as *mut mapper191_t;
    match address as u32 & 0xe001_u32 {
        32768 => {
            (*m).bank_select = data;
            mapper191_update_banks(nes);
        }
        32769 => {
            let mut reg: u8 = ((*m).bank_select as u32 & 0x7_u32) as u8;
            (*m).bank_values[reg as usize] = data;
            mapper191_update_banks(nes);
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
    let mut m: *mut mapper191_t = (*nes).nes_mapper.mapper_register as *mut mapper191_t;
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
unsafe fn mapper191_state_reapply(mut nes: *mut nes) {
    mapper191_update_banks(nes);
}
pub unsafe fn nes_mapper191_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper191_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
