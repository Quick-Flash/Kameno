/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper121_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub exp: [u8; 8],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
static mut mapper121_prot_array: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper121_reverse5(mut v: u8) -> u8 {
    ((v as u32 & 0x1_u32) << 5_i32
        | (v as u32 & 0x2_u32) << 3_i32
        | (v as u32 & 0x4_u32) << 1_i32
        | (v as u32 & 0x8_u32) >> 1_i32
        | (v as u32 & 0x10_u32) >> 3_i32
        | (v as u32 & 0x20_u32) >> 5_i32) as u8
}
unsafe fn mapper121_sync(mut m: *mut mapper121_t) {
    match (*m).exp[5_usize] as u32 & 0x3f_u32 {
        32 | 41 | 43 | 60 | 63 => {
            (*m).exp[7_usize] = 1_u8;
            (*m).exp[0_usize] = (*m).exp[6_usize];
        }
        38 => {
            (*m).exp[7_usize] = 0_u8;
            (*m).exp[0_usize] = (*m).exp[6_usize];
        }
        44 => {
            (*m).exp[7_usize] = 1_u8;
            if (*m).exp[6_usize] as u32 != 0_u32 {
                (*m).exp[0_usize] = (*m).exp[6_usize];
            }
        }
        40 => {
            (*m).exp[7_usize] = 0_u8;
            (*m).exp[1_usize] = (*m).exp[6_usize];
        }
        42 => {
            (*m).exp[7_usize] = 0_u8;
            (*m).exp[2_usize] = (*m).exp[6_usize];
        }
        47 => {}
        _ => {
            (*m).exp[5_usize] = 0_u8;
        }
    };
}
unsafe fn mapper121_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
    let outer: u16 = (((*m).exp[3_usize] as u32 & 0x80_u32) >> 2_i32) as u16;
    let prg_mode = ((*m).bank_select >> 6) & 1;
    let chr_mode = ((*m).bank_select >> 7) & 1;
    let mut last: u16 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u16;
    let mut slast: u16 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u16;
    let mut slot: [u16; 4] = [0; 4];
    if prg_mode as u32 == 0_u32 {
        slot[0_usize] = ((*m).bank_values[6_usize] as u32 & 0x1f_u32) as u16;
        slot[1_usize] = ((*m).bank_values[7_usize] as u32 & 0x1f_u32) as u16;
        slot[2_usize] = slast;
        slot[3_usize] = last;
    } else {
        slot[0_usize] = slast;
        slot[1_usize] = ((*m).bank_values[7_usize] as u32 & 0x1f_u32) as u16;
        slot[2_usize] = ((*m).bank_values[6_usize] as u32 & 0x1f_u32) as u16;
        slot[3_usize] = last;
    }
    if (*m).exp[5_usize] as u32 & 0x3f_u32 != 0_u32 {
        slot[1_usize] = (*m).exp[2_usize] as u16;
        slot[2_usize] = (*m).exp[1_usize] as u16;
        slot[3_usize] = (*m).exp[0_usize] as u16;
    }
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        nes_load_prgrom_8k(nes, i, slot[usize::from(i)] | outer);
        i = i.wrapping_add(1);
    }
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    let chr_hi = u16::from((*m).bank_select & 0x80) << 5;
    let mut v: [u8; 8] = [0; 8];
    if chr_mode as u32 == 0_u32 {
        v[0_usize] = ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u8;
        v[1_usize] = ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u8;
        v[2_usize] = ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u8;
        v[3_usize] = ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u8;
        v[4_usize] = (*m).bank_values[2_usize];
        v[5_usize] = (*m).bank_values[3_usize];
        v[6_usize] = (*m).bank_values[4_usize];
        v[7_usize] = (*m).bank_values[5_usize];
    } else {
        v[0_usize] = (*m).bank_values[2_usize];
        v[1_usize] = (*m).bank_values[3_usize];
        v[2_usize] = (*m).bank_values[4_usize];
        v[3_usize] = (*m).bank_values[5_usize];
        v[4_usize] = ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u8;
        v[5_usize] = ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u8;
        v[6_usize] = ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u8;
        v[7_usize] = ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u8;
    }
    let mut i_0: u8 = 0_u8;
    while (i_0 as u32) < 8_u32 {
        let mut bank: u16 = v[i_0 as usize] as u16;
        if (i_0 as u16 as u32).wrapping_mul(0x400_u32) as u16 as u32 & 0x1000_u32 == chr_hi as u32 {
            bank = (bank as u32 | 0x100_u32) as u16;
        }
        nes_load_chrrom_1k(nes, i_0, bank);
        i_0 = i_0.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper121_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper121_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    (*m).exp[3_usize] = 0x80_u8;
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper121_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
    if address as u32 & 0xe000_u32 == 0x8000_u32 {
        match address as u32 & 0xe003_u32 {
            32768 => {
                (*m).bank_select = data;
                mapper121_update_banks(nes);
                return;
            }
            32771 => {
                (*m).exp[5_usize] = data;
                mapper121_sync(m);
                (*m).bank_select = data;
                mapper121_update_banks(nes);
                return;
            }
            32769 => {
                (*m).exp[6_usize] = mapper121_reverse5(data);
                if (*m).exp[7_usize] as u32 == 0_u32 {
                    mapper121_sync(m);
                }
                (*m).bank_values[((*m).bank_select as u32 & 0x7_u32) as usize] = data;
                mapper121_update_banks(nes);
                return;
            }
            _ => return,
        }
    }
    match address as u32 & 0xe001_u32 {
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
        _ => {}
    };
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
    if (address as u32) < 0x5000_u32 || address as u32 > 0x5fff_u32 {
        return;
    }
    (*m).exp[4_usize] = mapper121_prot_array[(data as u32 & 0x3_u32) as usize];
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
    if (address as u32) < 0x5000_u32 || address as u32 > 0x5fff_u32 {
        return 0_u8;
    }
    (*m).exp[4_usize]
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper121_t = (*nes).nes_mapper.mapper_register as *mut mapper121_t;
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
pub unsafe fn nes_mapper121_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
