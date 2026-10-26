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
pub struct nes_mapper17_t {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub mirr: u8,
    pub irq_count: u32,
    pub irq_enable: u8,
    pub shadow: [u8; 2],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper17_update_prg(mut nes: *mut nes) {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    let n = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    nes_load_prgrom_8k(nes, 0_u8, u16::from((*m).prg[0]) % n);
    nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).prg[1]) % n);
    nes_load_prgrom_8k(nes, 2_u8, u16::from((*m).prg[2]) % n);
    nes_load_prgrom_8k(nes, 3_u8, u16::from((*m).prg[3]) % n);
}
unsafe fn mapper17_update_chr(mut nes: *mut nes) {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    if (*nes).nes_rom.chr_rom_size == 0 {
        return;
    }
    let nc = (*nes).nes_rom.chr_rom_size.wrapping_mul(8);
    for i in 0..8_u8 {
        nes_load_chrrom_1k(nes, i, u16::from((*m).chr[usize::from(i)]) % nc);
    }
}
unsafe fn mapper17_update_mirr(mut nes: *mut nes) {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    match (*m).mirr {
        0 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
        }
        1 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
        }
        2 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
        3 => {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<nes_mapper17_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<nes_mapper17_t>() as usize,
    );
    let n = (*nes).nes_rom.prg_rom_size.wrapping_mul(2);
    (*m).prg[0_usize] = 0_u8;
    (*m).prg[1_usize] = 1_u8;
    (*m).prg[2] = n.saturating_sub(2) as u8;
    (*m).prg[3] = n.wrapping_sub(1) as u8;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    (*m).mirr = if (*nes).nes_rom.mirroring_type != 0 {
        2
    } else {
        3
    };
    mapper17_update_prg(nes);
    mapper17_update_chr(nes);
    mapper17_update_mirr(nes);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    if m.is_null() {
        return;
    }
    match address {
        17150 => {
            (*m).mirr = (data >> 4) & 1;
            mapper17_update_mirr(nes);
        }
        17151 => {
            (*m).mirr = 2 | ((data >> 4) & 1);
            mapper17_update_mirr(nes);
        }
        17665 => {
            (*m).irq_enable = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        17666 => {
            (*m).irq_count = (*m).irq_count & 0xff00 | u32::from(data);
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        17667 => {
            (*m).irq_count = (*m).irq_count & 0xff | (u32::from(data) << 8);
            (*m).irq_enable = 1_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        17668 => {
            (*m).prg[0_usize] = data;
            mapper17_update_prg(nes);
        }
        17669 => {
            (*m).prg[1_usize] = data;
            mapper17_update_prg(nes);
        }
        17670 => {
            (*m).prg[2_usize] = data;
            mapper17_update_prg(nes);
        }
        17671 => {
            (*m).prg[3_usize] = data;
            mapper17_update_prg(nes);
        }
        17680..=17687 => {
            (*m).chr[usize::from(address & 0x7)] = data;
            mapper17_update_chr(nes);
        }
        23808 => {
            (*m).shadow[0_usize] = data;
        }
        23809 => {
            (*m).shadow[1_usize] = data;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    if m.is_null() {
        return 0_u8;
    }
    if address == 0x5d00 {
        return (*m).shadow[0_usize];
    }
    if address == 0x5d01 {
        return (*m).shadow[1_usize];
    }
    0_u8
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut nes_mapper17_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper17_t;
    if m.is_null() || (*m).irq_enable == 0 {
        return;
    }
    (*m).irq_count = (*m).irq_count.wrapping_add(u32::from(cycles));
    if (*m).irq_count >= 0x10000_u32 {
        (*m).irq_enable = 0_u8;
        (*m).irq_count = 0_u32;
        nes_cpu_irq(nes);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {}
pub unsafe fn nes_mapper17_init(mut nes: *mut nes) -> i32 {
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
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    NES_OK
}
