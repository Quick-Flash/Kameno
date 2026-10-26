/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_load_prgrom_16k;

use crate::nes_mapper::nes_mapper_register_alloc;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper168_register {
    pub irq_counter: u16,
    pub chr_ram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER168_CHR_RAM_SIZE: i32 = 0x10000_i32;
pub const MAPPER168_IRQ_RELOAD: u32 = 1024_u32;
unsafe fn mapper168_update_chr(mut nes: *mut nes, mut page: u8) {
    let mut r: *mut mapper168_register =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register;
    let mut p: u8 = 0;
    if r.is_null() || (*r).chr_ram.is_null() {
        return;
    }
    p = (page as u32 & 0xf_u32) as u8;
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i as usize] = (*r)
            .chr_ram
            .offset(1024_u32.wrapping_mul(i as u32) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[(4_i32 + i as i32) as usize] =
            (*r).chr_ram
                .offset(4096_u32.wrapping_mul(p as u32) as isize)
                .offset(1024_u32.wrapping_mul(i as u32) as isize);
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let mut r: *mut mapper168_register =
        nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper168_register>() as u16)
            as *mut mapper168_register;
    if r.is_null() {
        return;
    }
    (*nes).nes_mapper.mapper_register = r as *mut ();
    (*r).chr_ram = nes_malloc(MAPPER168_CHR_RAM_SIZE) as *mut u8;
    if (*r).chr_ram.is_null() {
        return;
    }
    nes_memset(
        (*r).chr_ram as *mut (),
        0_i32,
        MAPPER168_CHR_RAM_SIZE as usize,
    );
    (*nes).nes_mapper.mapper_battery = (*r).chr_ram;
    (*nes).nes_mapper.mapper_battery_size = MAPPER168_CHR_RAM_SIZE as u32;
    (*r).irq_counter = MAPPER168_IRQ_RELOAD as u16;
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        ((*nes).nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16,
    );
    mapper168_update_chr(nes, 0_u8);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    let mut r: *mut mapper168_register =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register;
    if !r.is_null() && !(*r).chr_ram.is_null() {
        nes_free((*r).chr_ram as *mut ());
        (*r).chr_ram = ::core::ptr::null_mut::<u8>();
    }
    if !(*nes).nes_mapper.mapper_register.is_null() {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper168_register =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register;
    if r.is_null() {
        return;
    }
    match address as u32 & 0xc000_u32 {
        32768 => {
            nes_load_prgrom_16k(nes, 0_u8, ((data as i32 >> 6_i32) as u32 & 0x3_u32) as u16);
            mapper168_update_chr(nes, (data as u32 & 0xf_u32) as u8);
        }
        49152 => {
            (*r).irq_counter = MAPPER168_IRQ_RELOAD as u16;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut mapper168_register =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register;
    if r.is_null() {
        return;
    }
    if (*r).irq_counter as i32 <= cycles as i32 {
        (*r).irq_counter = MAPPER168_IRQ_RELOAD
            .wrapping_sub((cycles as i32 - (*r).irq_counter as i32) as u32)
            as u16;
        nes_cpu_irq(nes);
    } else {
        (*r).irq_counter = ((*r).irq_counter as i32 - cycles as i32) as u16;
    };
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    let mut r: *mut mapper168_register =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register;
    mapper168_update_chr(nes, 0_u8);
}

pub unsafe fn nes_mapper168_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
