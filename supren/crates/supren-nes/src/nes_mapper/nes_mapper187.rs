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
pub struct mapper187_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_regs: [u8; 2],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper187_load_prg8k(
    mut nes: *mut nes,
    mut m: *mut mapper187_t,
    mut slot: u8,
    mut page: u16,
) {
    if (*m).prg_bank_count as u32 == 0_u32 {
        return;
    }
    nes_load_prgrom_8k(nes, slot, page % (*m).prg_bank_count);
}
unsafe fn mapper187_load_chr1k(
    mut nes: *mut nes,
    mut m: *mut mapper187_t,
    mut slot: u8,
    mut bank: u16,
) {
    let chr_mode = (*m).bank_select >> 7;
    let mut page: u16 = bank;
    if (chr_mode != 0 && slot >= 4) || (chr_mode == 0 && slot < 4) {
        page |= 0x100;
    }
    if (*m).chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_1k(nes, slot, page % (*m).chr_bank_count);
    }
}
unsafe fn mapper187_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
    let prg_mode = (*m).bank_select >> 6 & 1;
    let chr_mode = (*m).bank_select >> 7;
    if (*m).ex_regs[0_usize] as u32 & 0x80_u32 != 0 {
        let mut ex_page: u16 = ((*m).ex_regs[0_usize] as u32 & 0x1f_u32) as u16;
        if (*m).ex_regs[0_usize] as u32 & 0x20_u32 != 0 {
            if (*m).ex_regs[0_usize] as u32 & 0x40_u32 != 0 {
                ex_page = (ex_page as u32 & 0xfc_u32) as u16;
                let mut slot: u8 = 0_u8;
                while (slot as u32) < 4_u32 {
                    mapper187_load_prg8k(nes, m, slot, ex_page + u16::from(slot));
                    slot = slot.wrapping_add(1);
                }
            } else {
                ex_page = (ex_page as u32 & 0xfe_u32) as u16;
                let mut slot_0: u8 = 0_u8;
                while (slot_0 as u32) < 4_u32 {
                    mapper187_load_prg8k(nes, m, slot_0, (ex_page << 1) + u16::from(slot_0));
                    slot_0 = slot_0.wrapping_add(1);
                }
            }
        } else {
            let half = ex_page << 1;
            mapper187_load_prg8k(nes, m, 0_u8, half);
            mapper187_load_prg8k(nes, m, 1_u8, (half as u32).wrapping_add(1_u32) as u16);
            mapper187_load_prg8k(nes, m, 2_u8, half);
            mapper187_load_prg8k(nes, m, 3_u8, (half as u32).wrapping_add(1_u32) as u16);
        }
    } else {
        let count: u16 = (if (*m).prg_bank_count as u32 != 0_u32 {
            (*m).prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let last: u16 = (count as u32).wrapping_sub(1_u32) as u16;
        let slast: u16 = (if count as u32 >= 2_u32 {
            (count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u16;
        if prg_mode as u32 == 0_u32 {
            mapper187_load_prg8k(
                nes,
                m,
                0_u8,
                ((*m).bank_values[6_usize] as u32 & 0x3f_u32) as u16,
            );
            mapper187_load_prg8k(
                nes,
                m,
                1_u8,
                ((*m).bank_values[7_usize] as u32 & 0x3f_u32) as u16,
            );
            mapper187_load_prg8k(nes, m, 2_u8, slast);
            mapper187_load_prg8k(nes, m, 3_u8, last);
        } else {
            mapper187_load_prg8k(nes, m, 0_u8, slast);
            mapper187_load_prg8k(
                nes,
                m,
                1_u8,
                ((*m).bank_values[7_usize] as u32 & 0x3f_u32) as u16,
            );
            mapper187_load_prg8k(
                nes,
                m,
                2_u8,
                ((*m).bank_values[6_usize] as u32 & 0x3f_u32) as u16,
            );
            mapper187_load_prg8k(nes, m, 3_u8, last);
        }
    }
    if chr_mode as u32 == 0_u32 {
        mapper187_load_chr1k(
            nes,
            m,
            0_u8,
            ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            1_u8,
            ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            2_u8,
            ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            3_u8,
            ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u16,
        );
        mapper187_load_chr1k(nes, m, 4_u8, (*m).bank_values[2_usize] as u16);
        mapper187_load_chr1k(nes, m, 5_u8, (*m).bank_values[3_usize] as u16);
        mapper187_load_chr1k(nes, m, 6_u8, (*m).bank_values[4_usize] as u16);
        mapper187_load_chr1k(nes, m, 7_u8, (*m).bank_values[5_usize] as u16);
    } else {
        mapper187_load_chr1k(nes, m, 0_u8, (*m).bank_values[2_usize] as u16);
        mapper187_load_chr1k(nes, m, 1_u8, (*m).bank_values[3_usize] as u16);
        mapper187_load_chr1k(nes, m, 2_u8, (*m).bank_values[4_usize] as u16);
        mapper187_load_chr1k(nes, m, 3_u8, (*m).bank_values[5_usize] as u16);
        mapper187_load_chr1k(
            nes,
            m,
            4_u8,
            ((*m).bank_values[0_usize] as u32 & 0xfe_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            5_u8,
            ((*m).bank_values[0_usize] as u32 | 0x1_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            6_u8,
            ((*m).bank_values[1_usize] as u32 & 0xfe_u32) as u16,
        );
        mapper187_load_chr1k(
            nes,
            m,
            7_u8,
            ((*m).bank_values[1_usize] as u32 | 0x1_u32) as u16,
        );
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper187_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper187_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    (*m).bank_values[6_usize] = 0_u8;
    (*m).bank_values[7_usize] = 1_u8;
    mapper187_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
    if address as u32 == 0x8000_u32 {
        (*m).ex_regs[1_usize] = 1_u8;
    } else if address as u32 == 0x8001_u32 && (*m).ex_regs[1_usize] as u32 != 1_u32 {
        return;
    }
    match address as u32 & 0xe001_u32 {
        32768 => {
            (*m).bank_select = data;
            mapper187_update_banks(nes);
        }
        32769 => {
            let reg: u8 = ((*m).bank_select as u32 & 0x7_u32) as u8;
            (*m).bank_values[reg as usize] = data;
            mapper187_update_banks(nes);
        }
        40960 => {
            (*m).mirroring = (data as u32 & 0x1_u32) as u8;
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
        40961 => {
            (*m).prg_ram_protect = data;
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
unsafe fn mapper187_write_outer(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
    if address as u32 != 0x5000_u32 && address as u32 != 0x6000_u32 {
        return;
    }
    (*m).ex_regs[0_usize] = data;
    mapper187_update_banks(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper187_write_outer(nes, address, data);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper187_write_outer(nes, address, data);
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    static mut security: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
    if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
        return security[((*m).ex_regs[1_usize] as u32 & 0x3_u32) as usize];
    }
    0_u8
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    nes_mapper_read_apu(nes, address)
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper187_t = (*nes).nes_mapper.mapper_register as *mut mapper187_t;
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
unsafe fn mapper187_state_reapply(mut nes: *mut nes) {
    mapper187_update_banks(nes);
}
pub unsafe fn nes_mapper187_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper187_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
