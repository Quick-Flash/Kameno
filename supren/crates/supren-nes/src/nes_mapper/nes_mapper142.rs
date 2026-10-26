/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper142_t {
    pub irq_reload: u16,
    pub irq_counter: u16,
    pub irq_control: u8,
    pub selected: u8,
    pub prg: [u8; 4],
    pub use_rom: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper142_apply(mut nes: *mut nes) {
    let mut m: *mut mapper142_t = (*nes).nes_mapper.mapper_register as *mut mapper142_t;
    let total_8k: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    let last_8k: u16 = (if total_8k as u32 != 0_u32 {
        (total_8k as u32).wrapping_sub(1_u32) as u16 as u32
    } else {
        0_u32
    }) as u16;
    nes_load_prgrom_8k(nes, 0_u8, (*m).prg[0_usize] as u16);
    nes_load_prgrom_8k(nes, 1_u8, (*m).prg[1_usize] as u16);
    nes_load_prgrom_8k(nes, 2_u8, (*m).prg[2_usize] as u16);
    nes_load_prgrom_8k(nes, 3_u8, last_8k);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper142_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper142_t = (*nes).nes_mapper.mapper_register as *mut mapper142_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper142_t>() as usize,
    );
    (*m).selected = 0xff_u8;
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper142_apply(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper142_t = (*nes).nes_mapper.mapper_register as *mut mapper142_t;
    match address as u32 & 0xf000_u32 {
        32768 => {
            (*m).irq_reload = ((*m).irq_reload as u32 & 0xfff0_u32 | data as u32 & 0xf_u32) as u16;
        }
        36864 => {
            (*m).irq_reload = ((*m).irq_reload as u32 & 0xff0f_u32
                | (((data as u32 & 0xf_u32) as u16 as i32) << 4_i32) as u32)
                as u16;
        }
        40960 => {
            (*m).irq_reload = ((*m).irq_reload as u32 & 0xf0ff_u32
                | (((data as u32 & 0xf_u32) as u16 as i32) << 8_i32) as u32)
                as u16;
        }
        45056 => {
            (*m).irq_reload = ((*m).irq_reload as u32 & 0xfff_u32
                | (((data as u32 & 0xf_u32) as u16 as i32) << 12_i32) as u32)
                as u16;
        }
        49152 => {
            (*m).irq_control = data;
            if (*m).irq_control as u32 & 0x2_u32 != 0 {
                (*m).irq_counter = (*m).irq_reload;
            }
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        53248 => {
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57344 => {
            (*m).selected = (data as u32 & 0x7_u32).wrapping_sub(1_u32) as u8;
        }
        61440 => {
            match (*m).selected as i32 {
                0..=3 => {
                    (*m).prg[(*m).selected as usize] = ((*m).prg[(*m).selected as usize] as u32
                        & 0x10_u32
                        | data as u32 & 0xf_u32)
                        as u8;
                }
                4 => {
                    (*m).use_rom = (data as u32 & 0x4_u32) as u8;
                }
                _ => {}
            }
            mapper142_apply(nes);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper142_t = (*nes).nes_mapper.mapper_register as *mut mapper142_t;
    if (*m).use_rom == 0 {
        if !(*nes).nes_rom.sram.is_null() {
            return *(*nes)
                .nes_rom
                .sram
                .offset((address as u32 & 0x1fff_u32) as isize);
        }
        return 0_u8;
    }
    if (*nes).nes_rom.prg_rom.is_null() {
        return 0_u8;
    }
    let total_8k: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    let mut page: u16 = ((*m).prg[3_usize] as u32 & 0x1f_u32) as u16;
    if total_8k as u32 != 0_u32 && page as i32 >= total_8k as i32 {
        page = (page as i32 % total_8k as i32) as u16;
    }
    *(*nes).nes_rom.prg_rom.offset(
        (page as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add((address as u32 & 0x1fff_u32) as u16 as u32) as isize,
    )
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper142_t = (*nes).nes_mapper.mapper_register as *mut mapper142_t;
    let mut next: u32 = 0;
    if (*m).irq_control as u32 & 0x2_u32 == 0_u32 || cycles as u32 == 0_u32 {
        return;
    }
    next = ((*m).irq_counter as u32).wrapping_add(cycles as u32);
    if next >= 0xffff_u32 {
        (*m).irq_counter = (*m).irq_reload;
        (*m).irq_control = ((*m).irq_control as u32 & 0xfd_u32) as u8;
        nes_cpu_irq(nes);
    } else {
        (*m).irq_counter = next as u16;
    };
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper142_apply(nes);
}
pub unsafe fn nes_mapper142_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
