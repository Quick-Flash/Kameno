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
pub struct mapper249_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper249_permute_chr(mut page: u16) -> u16 {
    (page & 0x3)
        | ((page >> 1) & 0x4)
        | ((page >> 4) & 0x8)
        | ((page >> 2) & 0x10)
        | ((page << 3) & 0x20)
        | ((page << 2) & 0xc0)
}
unsafe fn mapper249_permute_prg(mut page: u16) -> u16 {
    if (page as u32) < 0x20_u32 {
        return (page & 0x1) | ((page >> 3) & 0x2) | ((page >> 1) & 0x4) | ((page << 2) & 0x18);
    }
    mapper249_permute_chr((page as u32).wrapping_sub(0x20_u32) as u16)
}
unsafe fn mapper249_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper249_t = (*nes).nes_mapper.mapper_register as *mut mapper249_t;
    let prg_mode = ((*m).bank_select >> 6) & 1;
    let chr_mode = ((*m).bank_select >> 7) & 1;
    let last: u16 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u16;
    let slast: u16 = ((*m).prg_bank_count as u32).wrapping_sub(2_u32) as u16;
    let permute = (*m).ex_reg & 0x2 != 0;
    let mut prg: [u16; 4] = [0; 4];
    if prg_mode as u32 == 0_u32 {
        prg[0_usize] = u16::from((*m).bank_values[6]) % (*m).prg_bank_count;
        prg[1_usize] = u16::from((*m).bank_values[7]) % (*m).prg_bank_count;
        prg[2_usize] = slast;
        prg[3_usize] = last;
    } else {
        prg[0_usize] = slast;
        prg[1_usize] = u16::from((*m).bank_values[7]) % (*m).prg_bank_count;
        prg[2_usize] = u16::from((*m).bank_values[6]) % (*m).prg_bank_count;
        prg[3_usize] = last;
    }
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        let page: u16 = if permute {
            mapper249_permute_prg(prg[i as usize])
        } else {
            prg[i as usize]
        };
        nes_load_prgrom_8k(nes, i, page % (*m).prg_bank_count);
        i = i.wrapping_add(1);
    }
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    let mut chr: [u16; 8] = [0; 8];
    if chr_mode as u32 == 0_u32 {
        chr[0_usize] = ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u16;
        chr[1_usize] = ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u16;
        chr[2_usize] = ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u16;
        chr[3_usize] = ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u16;
        chr[4_usize] = (*m).bank_values[2_usize] as u16;
        chr[5_usize] = (*m).bank_values[3_usize] as u16;
        chr[6_usize] = (*m).bank_values[4_usize] as u16;
        chr[7_usize] = (*m).bank_values[5_usize] as u16;
    } else {
        chr[0_usize] = (*m).bank_values[2_usize] as u16;
        chr[1_usize] = (*m).bank_values[3_usize] as u16;
        chr[2_usize] = (*m).bank_values[4_usize] as u16;
        chr[3_usize] = (*m).bank_values[5_usize] as u16;
        chr[4_usize] = ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u16;
        chr[5_usize] = ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u16;
        chr[6_usize] = ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u16;
        chr[7_usize] = ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u16;
    }
    let mut i_0: u8 = 0_u8;
    while (i_0 as u32) < 8_u32 {
        let page_0: u16 = if permute {
            mapper249_permute_chr(chr[i_0 as usize])
        } else {
            chr[i_0 as usize]
        };
        nes_load_chrrom_1k(nes, i_0, page_0 % (*m).chr_bank_count);
        i_0 = i_0.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper249_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper249_t = (*nes).nes_mapper.mapper_register as *mut mapper249_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper249_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    (*m).ex_reg = 0x2_u8;
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper249_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper249_t = (*nes).nes_mapper.mapper_register as *mut mapper249_t;
    if m.is_null() {
        return;
    }
    if address as u32 == 0x5000_u32 {
        (*m).ex_reg = data;
        mapper249_update_banks(nes);
        return;
    }
    match address as u32 & 0xe001_u32 {
        32768 => {
            (*m).bank_select = data;
            mapper249_update_banks(nes);
        }
        32769 => {
            let mut reg: u8 = ((*m).bank_select as u32 & 0x7_u32) as u8;
            (*m).bank_values[reg as usize] = data;
            mapper249_update_banks(nes);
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
    let mut m: *mut mapper249_t = (*nes).nes_mapper.mapper_register as *mut mapper249_t;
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
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper249_update_banks(nes);
}
pub unsafe fn nes_mapper249_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
