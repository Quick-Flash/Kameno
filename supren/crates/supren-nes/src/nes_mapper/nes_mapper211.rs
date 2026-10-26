/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{
    nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
    nes_load_prgrom_8k,
};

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
pub struct mapper211_t {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub prg_mode: u8,
    pub chr_mode: u8,
    pub mirror: u8,
    pub misc: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper211_update_prg(mut nes: *mut nes) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    let mut last: u8 = ((*r).prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let mut slast: u8 = ((*r).prg_bank_count as u32).wrapping_sub(2_u32) as u8;
    match (*r).prg_mode as u32 & 0x3_u32 {
        0 => {
            nes_load_prgrom_8k(
                nes,
                0_u8,
                ((*r).prg[0_usize] as i32 % (*r).prg_bank_count as i32) as u16,
            );
            nes_load_prgrom_8k(
                nes,
                1_u8,
                ((*r).prg[1_usize] as i32 % (*r).prg_bank_count as i32) as u16,
            );
            nes_load_prgrom_8k(
                nes,
                2_u8,
                ((*r).prg[2_usize] as i32 % (*r).prg_bank_count as i32) as u16,
            );
            nes_load_prgrom_8k(
                nes,
                3_u8,
                ((*r).prg[3_usize] as i32 % (*r).prg_bank_count as i32) as u16,
            );
        }
        1 => {
            let mut b16: u8 = ((*r).prg_bank_count as u32).wrapping_div(2_u32) as u8;
            if b16 as u32 == 0_u32 {
                b16 = 1_u8;
            }
            nes_load_prgrom_16k(nes, 0_u8, ((*r).prg[0_usize] as i32 % b16 as i32) as u16);
            nes_load_prgrom_16k(nes, 1_u8, ((*r).prg[2_usize] as i32 % b16 as i32) as u16);
        }
        2 => {
            let mut b32: u8 = ((*r).prg_bank_count as u32).wrapping_div(4_u32) as u8;
            if b32 as u32 == 0_u32 {
                b32 = 1_u8;
            }
            nes_load_prgrom_32k(nes, 0_u8, ((*r).prg[0_usize] as i32 % b32 as i32) as u16);
        }
        _ => {
            let mut b16_0: u8 = ((*r).prg_bank_count as u32).wrapping_div(2_u32) as u8;
            if b16_0 as u32 == 0_u32 {
                b16_0 = 1_u8;
            }
            nes_load_prgrom_16k(nes, 0_u8, ((*r).prg[1_usize] as i32 % b16_0 as i32) as u16);
            nes_load_prgrom_8k(nes, 2_u8, slast as u16);
            nes_load_prgrom_8k(nes, 3_u8, last as u16);
        }
    };
}
unsafe fn mapper211_update_chr(mut nes: *mut nes) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    if (*r).chr_bank_count as u32 == 0_u32 {
        return;
    }
    match (*r).chr_mode as u32 & 0x3_u32 {
        0 => {
            let mut i: u8 = 0_u8;
            while (i as u32) < 8_u32 {
                nes_load_chrrom_1k(
                    nes,
                    i,
                    ((*r).chr[i as usize] as i32 % (*r).chr_bank_count as i32) as u8 as u16,
                );
                i = i.wrapping_add(1);
            }
        }
        1 => {
            let mut i_0: u8 = 0_u8;
            while (i_0 as u32) < 4_u32 {
                let mut b: u8 = ((*r).chr[(i_0 as u32).wrapping_mul(2_u32) as usize] as u32
                    & 0xfe_u32)
                    .wrapping_rem((*r).chr_bank_count as u32) as u8;
                nes_load_chrrom_1k(nes, (i_0 as u32).wrapping_mul(2_u32) as u8, b as u16);
                nes_load_chrrom_1k(
                    nes,
                    (i_0 as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                    (b as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem((*r).chr_bank_count as u32) as u8 as u16,
                );
                i_0 = i_0.wrapping_add(1);
            }
        }
        2 => {
            let mut i_1: u8 = 0_u8;
            while (i_1 as u32) < 4_u32 {
                nes_load_chrrom_1k(
                    nes,
                    i_1,
                    ((*r).chr[0_usize] as u32)
                        .wrapping_mul(4_u32)
                        .wrapping_add(i_1 as u32)
                        .wrapping_rem((*r).chr_bank_count as u32) as u8 as u16,
                );
                nes_load_chrrom_1k(
                    nes,
                    (i_1 as u32).wrapping_add(4_u32) as u8,
                    ((*r).chr[4_usize] as u32)
                        .wrapping_mul(4_u32)
                        .wrapping_add(i_1 as u32)
                        .wrapping_rem((*r).chr_bank_count as u32) as u8 as u16,
                );
                i_1 = i_1.wrapping_add(1);
            }
        }
        _ => {
            let mut i_2: u8 = 0_u8;
            while (i_2 as u32) < 8_u32 {
                nes_load_chrrom_1k(
                    nes,
                    i_2,
                    ((*r).chr[0_usize] as u32)
                        .wrapping_mul(8_u32)
                        .wrapping_add(i_2 as u32)
                        .wrapping_rem((*r).chr_bank_count as u32) as u8 as u16,
                );
                i_2 = i_2.wrapping_add(1);
            }
        }
    };
}
static mut jy_mirror211: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    match address as u32 & 0xf000_u32 {
        32768 => {
            (*r).prg[(address as u32 & 0x3_u32) as usize] = (data as u32 & 0x1f_u32) as u8;
            mapper211_update_prg(nes);
        }
        36864 => {
            (*r).chr[(address as u32 & 0x7_u32) as usize] = data;
            mapper211_update_chr(nes);
        }
        40960 => match address as u32 & 0x3_u32 {
            0 => {
                (*r).irq_enable = (data as u32 & 0x1_u32) as u8;
                if (*r).irq_enable != 0 {
                    (*r).irq_counter = (*r).irq_latch;
                } else {
                    (*nes).nes_cpu.irq_pending = 0_u8;
                }
            }
            1 => {
                (*r).irq_latch = data;
            }
            3 => {
                (*r).irq_enable = 0_u8;
                (*nes).nes_cpu.irq_pending = 0_u8;
            }
            2 | _ => {}
        },
        61440 => match address as u32 & 0x3_u32 {
            0 => {
                (*r).prg_mode = (data as u32 & 0x3_u32) as u8;
                mapper211_update_prg(nes);
            }
            1 => {
                (*r).chr_mode = (data as u32 & 0x3_u32) as u8;
                mapper211_update_chr(nes);
            }
            2 => {
                (*r).mirror = (data as u32 & 0x3_u32) as u8;
                if (*nes).nes_rom.four_screen as i32 == 0_i32 {
                    nes_ppu_screen_mirrors(nes, jy_mirror211[(*r).mirror as usize]);
                }
            }
            3 => {
                (*r).misc = data;
            }
            _ => {}
        },
        _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    if (*r).irq_enable == 0 {
        return;
    }
    if (*nes).nes_ppu.mask.show_background() as i32 == 0_i32
        && (*nes).nes_ppu.mask.show_sprites() as i32 == 0_i32
    {
        return;
    }
    if (*r).irq_counter as u32 == 0_u32 {
        (*r).irq_counter = (*r).irq_latch;
        nes_cpu_irq(nes);
    } else {
        (*r).irq_counter = (*r).irq_counter.wrapping_sub(1);
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper211_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper211_t>() as usize,
    );
    (*r).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
    (*r).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
    (*r).prg[0_usize] = 0_u8;
    (*r).prg[1_usize] = 1_u8;
    (*r).prg[2_usize] = (if (*r).prg_bank_count as u32 >= 2_u32 {
        ((*r).prg_bank_count as u32).wrapping_sub(2_u32) as u8 as u32
    } else {
        0_u32
    }) as u8;
    (*r).prg[3_usize] = (if (*r).prg_bank_count as u32 >= 1_u32 {
        ((*r).prg_bank_count as u32).wrapping_sub(1_u32) as u8 as u32
    } else {
        0_u32
    }) as u8;
    mapper211_update_prg(nes);
    if (*r).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    } else {
        mapper211_update_chr(nes);
    };
}
pub unsafe fn nes_mapper211_init(mut nes: *mut nes) -> i32 {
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
