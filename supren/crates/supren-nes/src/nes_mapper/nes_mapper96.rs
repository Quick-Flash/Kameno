/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_load_prgrom_32k;

use crate::nes_mapper::nes_mapper_register_alloc;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper96_register {
    pub prg_bank: u8,
    pub outer_chr: u8,
    pub inner_chr: u8,
    pub last_addr: u16,
    pub chr_ram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER96_CHR_RAM_SIZE: i32 = 0x8000_i32;
unsafe fn mapper96_update_chr(mut nes: *mut nes) {
    let mut r: *mut mapper96_register = (*nes).nes_mapper.mapper_register as *mut mapper96_register;
    let mut page0: u8 = 0;
    let mut page1: u8 = 0;
    if r.is_null() || (*r).chr_ram.is_null() {
        return;
    }
    page0 = (((*r).outer_chr as i32 | (*r).inner_chr as i32) as u32 & 0x7_u32) as u8;
    page1 = (((*r).outer_chr as u32 | 0x3_u32) & 0x7_u32) as u8;
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i as usize] = (*r)
            .chr_ram
            .offset(4096_u32.wrapping_mul(page0 as u32) as isize)
            .offset(1024_u32.wrapping_mul(i as u32) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[(4_i32 + i as i32) as usize] =
            (*r).chr_ram
                .offset(4096_u32.wrapping_mul(page1 as u32) as isize)
                .offset(1024_u32.wrapping_mul(i as u32) as isize);
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let mut r: *mut mapper96_register =
        nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper96_register>() as u16)
            as *mut mapper96_register;
    if r.is_null() {
        return;
    }
    (*nes).nes_mapper.mapper_register = r as *mut ();
    (*r).chr_ram = nes_malloc(MAPPER96_CHR_RAM_SIZE) as *mut u8;
    if (*r).chr_ram.is_null() {
        return;
    }
    nes_memset(
        (*r).chr_ram as *mut (),
        0_i32,
        MAPPER96_CHR_RAM_SIZE as usize,
    );
    nes_load_prgrom_32k(nes, 0_u8, 0_u16);
    mapper96_update_chr(nes);
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    let mut r: *mut mapper96_register = (*nes).nes_mapper.mapper_register as *mut mapper96_register;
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
    let mut r: *mut mapper96_register = (*nes).nes_mapper.mapper_register as *mut mapper96_register;
    if r.is_null() {
        return;
    }
    data = (data as i32
        & *(*nes).nes_cpu.prg_banks[((address as i32 >> 13_i32) as u32 & 0x3_u32) as usize]
            .offset((address as u32 & 0x1fff_u32) as isize) as i32) as u8;
    nes_load_prgrom_32k(nes, 0_u8, (data as u32 & 0x3_u32) as u16);
    (*r).prg_bank = (data as u32 & 0x3_u32) as u8;
    (*r).outer_chr = (data as u32 & 0x4_u32) as u8;
    mapper96_update_chr(nes);
}
unsafe fn nes_mapper_render_screen(mut nes: *mut nes, mut mode: u8) {
    let mut r: *mut mapper96_register = (*nes).nes_mapper.mapper_register as *mut mapper96_register;
    let mut addr: u16 = 0;
    if r.is_null() || mode as u32 != 1_u32 {
        return;
    }
    addr = (*nes).nes_ppu.v.bits();
    if addr as u32 & 0x3000_u32 == 0x2000_u32 {
        let mut inner: u8 = ((addr as i32 >> 8_i32) as u32 & 0x3_u32) as u8;
        if inner as i32 != (*r).inner_chr as i32 {
            (*r).inner_chr = inner;
            mapper96_update_chr(nes);
        }
    }
    (*r).last_addr = addr;
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper96_update_chr(nes);
}

pub unsafe fn nes_mapper96_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe fn(*mut nes, u8) -> ())
            as Option<unsafe fn(*mut nes, u8) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
