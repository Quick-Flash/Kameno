/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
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
pub struct mapper83_t {
    pub ctrl: u8,
    pub prg: [u8; 5],
    pub pr8: u8,
    pub irq_counter: u16,
    pub irq_enabled: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper83_update_prg(mut nes: *mut nes) {
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    let mut prg_count: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    if (*m).ctrl as u32 & 0x10_u32 != 0 {
        nes_load_prgrom_8k(nes, 0_u8, u16::from((*m).prg[0_usize]) % prg_count);
        nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).prg[1_usize]) % prg_count);
        nes_load_prgrom_8k(nes, 2_u8, u16::from((*m).prg[2_usize]) % prg_count);
    } else {
        let mut inner16: u16 = ((*m).prg[4_usize] as u32 & 0x3f_u32) as u16;
        let mut fixed16: u16 = ((*m).prg[4_usize] as u32 & 0x30_u32 | 0xf_u32) as u16;
        nes_load_prgrom_8k(nes, 0_u8, inner16.wrapping_mul(2) % prg_count);
        nes_load_prgrom_8k(
            nes,
            1_u8,
            inner16.wrapping_mul(2).wrapping_add(1) % prg_count,
        );
        nes_load_prgrom_8k(nes, 2_u8, fixed16.wrapping_mul(2) % prg_count);
        nes_load_prgrom_8k(
            nes,
            3_u8,
            fixed16.wrapping_mul(2).wrapping_add(1) % prg_count,
        );
    };
}
unsafe fn mapper83_write_chr(mut nes: *mut nes, mut slot: u8, mut data: u8) {
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        return;
    }
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    let mut chr_count: u16 = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    let bank = ((u16::from((*m).prg[4_usize]) << 4) & 0x300 | u16::from(data)) % chr_count;
    nes_load_chrrom_1k(nes, slot, bank);
}
unsafe fn mapper83_set_mirroring(mut nes: *mut nes, mut ctrl_lo2: u8) {
    match ctrl_lo2 as u32 & 3_u32 {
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
    };
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper83_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper83_t>() as usize,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    mapper83_update_prg(nes);
    let mut i: u8 = 0_u8;
    while (i as u32) < 8_u32 {
        mapper83_write_chr(nes, i, 0_u8);
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    if m.is_null() {
        return;
    }
    if address as u32 == 0xb000_u32 || address as u32 == 0xb0ff_u32 || address as u32 == 0xb100_u32
    {
        (*m).prg[4_usize] = data;
        mapper83_update_prg(nes);
        return;
    }
    if (address as u32) < 0x9000_u32 {
        let mut offset: u16 = (address as u32 & 0x3ff_u32) as u16;
        if (offset as u32) < 0x100_u32 {
            (*m).prg[4_usize] = data;
            mapper83_update_prg(nes);
        } else if (offset as u32) < 0x200_u32 {
            let diff = (*m).ctrl ^ data;
            (*m).ctrl = data;
            if diff as u32 & 0x10_u32 != 0 {
                mapper83_update_prg(nes);
            }
            if diff as u32 & 0x3_u32 != 0 {
                mapper83_set_mirroring(nes, data);
            }
        } else if (offset as u32) < 0x300_u32 {
            if address as u32 & 1_u32 == 0 {
                (*m).irq_counter =
                    ((*m).irq_counter as u32 & 0xff00_u32 | data as u16 as u32) as u16;
                (*nes).nes_cpu.irq_pending = 0_u8;
            } else {
                (*m).irq_counter = ((*m).irq_counter & 0xff) | (u16::from(data) << 8);
                (*m).irq_enabled = (if (*m).ctrl as u32 & 0x80_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                (*nes).nes_cpu.irq_pending = 0_u8;
            }
        } else {
            let mut sub: u16 = (offset as u32).wrapping_sub(0x300_u32) as u16;
            if sub as u32 & 0x10_u32 == 0 {
                let mut slot: u8 = (address as u32 & 0x3_u32) as u8;
                (*m).prg[slot as usize] = (data as u32 & 0x1f_u32) as u8;
                if (*m).ctrl as u32 & 0x10_u32 != 0 {
                    mapper83_update_prg(nes);
                }
            } else if sub as u32 & 0x8_u32 == 0 {
                mapper83_write_chr(nes, (address as u32 & 0x7_u32) as u8, data);
            }
        }
    }
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    if m.is_null() {
        return;
    }
    if address as u32 >= 0x5100_u32 {
        (*m).pr8 = data;
    }
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    if m.is_null() {
        return 0xff_u8;
    }
    if address as u32 >= 0x5100_u32 {
        return (*m).pr8;
    }
    0xff_u8
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper83_t = (*nes).nes_mapper.mapper_register as *mut mapper83_t;
    if m.is_null() || (*m).irq_enabled == 0 || (*m).irq_counter == 0 {
        return;
    }
    if (*m).ctrl as u32 & 0x40_u32 != 0 {
        if cycles >= (*m).irq_counter {
            (*m).irq_counter = 0_u16;
            (*m).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 1_u8;
        } else {
            (*m).irq_counter -= cycles;
        }
    } else {
        let mut next: u32 = ((*m).irq_counter as u32).wrapping_add(cycles as u32);
        if next >= 0x10000_u32 {
            (*m).irq_counter = 0_u16;
            (*m).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 1_u8;
        } else {
            (*m).irq_counter = next as u16;
        }
    };
}
pub unsafe fn nes_mapper83_init(mut nes: *mut nes) -> i32 {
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
