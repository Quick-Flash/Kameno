/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memset;

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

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
pub struct mapper150_t {
    pub regs: [u8; 8],
    pub current: u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper150_update(mut nes: *mut nes) {
    let mut m: *mut mapper150_t = (*nes).nes_mapper.mapper_register as *mut mapper150_t;
    let chr_page: u8 = (((*m).regs[4_usize] as u32 & 0x1_u32) << 2_i32
        | (*m).regs[6_usize] as u32 & 0x3_u32) as u8;
    nes_load_prgrom_32k(nes, 0_u8, ((*m).regs[5_usize] as u32 & 0x3_u32) as u16);
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, chr_page as u16);
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        match ((*m).regs[7_usize] as i32 >> 1_i32) as u32 & 0x3_u32 {
            0 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(0_isize)
                        as *mut u8;
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(0_isize)
                        as *mut u8;
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(0_isize)
                        as *mut u8;
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [u8; 1024]).offset(1_isize)
                        as *mut u8;
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .name_table_mirrors[0_usize] =
                    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0_usize];
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .name_table_mirrors[1_usize] =
                    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1_usize];
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .name_table_mirrors[2_usize] =
                    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2_usize];
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .name_table_mirrors[3_usize] =
                    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3_usize];
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            _ => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
        }
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper150_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper150_t = (*nes).nes_mapper.mapper_register as *mut mapper150_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper150_t>() as usize,
    );
    if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper150_update(nes);
}
unsafe fn mapper150_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper150_t = (*nes).nes_mapper.mapper_register as *mut mapper150_t;
    match address as u32 & 0xc101_u32 {
        16640 => {
            (*m).current = (data as u32 & 0x7_u32) as u8;
        }
        16641 => {
            (*m).regs[(*m).current as usize] = (data as u32 & 0x7_u32) as u8;
            mapper150_update(nes);
        }
        _ => {}
    };
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper150_write(nes, address, data);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper150_write(nes, address, data);
}
unsafe fn ns_mapper150_read(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper150_t = (*nes).nes_mapper.mapper_register as *mut mapper150_t;
    if address as u32 & 0xc101_u32 == 0x4101_u32 {
        return (0xf8_u32 | (*m).regs[(*m).current as usize] as u32 & 0x7_u32) as u8;
    }
    0_u8
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    ns_mapper150_read(nes, address)
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    ns_mapper150_read(nes, address)
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper150_update(nes);
}
pub unsafe fn nes_mapper150_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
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
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
