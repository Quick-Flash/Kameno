/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
pub struct nes_mapper69_t {
    pub reg_select: u8,
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg6_bank: u8,
    pub prg6_ram_en: u8,
    pub irq_timer_en: u8,
    pub irq_counter_en: u8,
    pub irq_counter: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_S5B: i32 = 2_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper69_update_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    let prg_banks: u16 = u16::from((*nes).nes_rom.prg_rom_size).wrapping_mul(2);
    nes_load_prgrom_8k(nes, 0_u8, u16::from((*m).prg[0]) % prg_banks);
    nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).prg[1]) % prg_banks);
    nes_load_prgrom_8k(nes, 2_u8, u16::from((*m).prg[2]) % prg_banks);
    nes_load_prgrom_8k(nes, 3_u8, prg_banks.wrapping_sub(1));
}
unsafe fn mapper69_update_chr(mut nes: *mut nes) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_banks: u16 = u16::from((*nes).nes_rom.chr_rom_size).wrapping_mul(8);
    let mut i: u8 = 0;
    while i < 8 {
        nes_load_chrrom_1k(nes, i, u16::from((*m).chr[i as usize]) % chr_banks);
        i += 1;
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper69_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    (*m).reg_select = 0_u8;
    (*m).prg[0_usize] = 0_u8;
    (*m).prg[1_usize] = 1_u8;
    (*m).prg[2_usize] = 2_u8;
    (*m).prg6_bank = 0_u8;
    (*m).prg6_ram_en = 0_u8;
    (*m).irq_timer_en = 0_u8;
    (*m).irq_counter_en = 0_u8;
    (*m).irq_counter = 0_u16;
    let mut i: u8 = 0;
    while i < 8 {
        (*m).chr[i as usize] = i as u8;
        i += 1;
    }
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    if (*nes).nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper69_update_prg(nes);
    mapper69_update_chr(nes);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    nes_apu_expansion_write(nes, address, data);
    if address < 0xa000 {
        (*m).reg_select = data & 0xf;
        return;
    }
    if address >= 0xc000 {
        return;
    }
    match (*m).reg_select {
        0..=7 => {
            (*m).chr[(*m).reg_select as usize] = data;
            mapper69_update_chr(nes);
        }
        8 => {
            (*m).prg6_bank = (data as u32 & 0x3f_u32) as u8;
            (*m).prg6_ram_en = (data >> 6) & 1;
        }
        9 => {
            (*m).prg[0] = data & 0x3f;
            mapper69_update_prg(nes);
        }
        10 => {
            (*m).prg[1] = data & 0x3f;
            mapper69_update_prg(nes);
        }
        11 => {
            (*m).prg[2] = data & 0x3f;
            mapper69_update_prg(nes);
        }
        12 => match data & 0x3 {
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
        13 => {
            (*m).irq_timer_en = (data >> 7) & 1;
            (*m).irq_counter_en = data & 1;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        14 => {
            (*m).irq_counter = ((*m).irq_counter & 0xff00) | u16::from(data);
        }
        15 => {
            (*m).irq_counter = ((*m).irq_counter & 0x00ff) | (u16::from(data) << 8);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*m).prg6_ram_en != 0 {
        if !(*nes).nes_rom.sram.is_null() {
            return *(*nes)
                .nes_rom
                .sram
                .offset((address as u32 & 0x1fff_u32) as isize);
        }
        return 0xff_u8;
    }
    if !(*nes).nes_rom.prg_rom.is_null() {
        let mut prg_8k_count: u32 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32);
        let mut bank: u32 = ((*m).prg6_bank as u32).wrapping_rem(prg_8k_count);
        return *(*nes).nes_rom.prg_rom.offset(
            bank.wrapping_mul(8192_u32)
                .wrapping_add(address as u32 & 0x1fff_u32) as isize,
        );
    }
    0xff_u8
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*m).irq_timer_en == 0 {
        return;
    }
    let mut prev: u16 = (*m).irq_counter;
    (*m).irq_counter = (*m).irq_counter.wrapping_sub(cycles);
    if (*m).irq_counter_en != 0 && (*m).irq_counter > prev {
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper69_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_S5B as u8;
    NES_OK
}
