/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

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
pub struct mapper255_t {
    pub prg: u8,
    pub chr: u8,
    pub mode: u8,
    pub mirr: u8,
    pub extra_ram: [u8; 4],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper255_sync(mut nes: *mut nes) {
    let mut m: *mut mapper255_t = (*nes).nes_mapper.mapper_register as *mut mapper255_t;
    if m.is_null() {
        return;
    }
    if (*m).mode != 0 {
        nes_load_prgrom_16k(nes, 0_u8, (*m).prg as u16);
        nes_load_prgrom_16k(nes, 1_u8, (*m).prg as u16);
    } else {
        nes_load_prgrom_32k(nes, 0_u8, ((*m).prg as i32 >> 1_i32) as u16);
    }
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(nes, 0_u8, (*m).chr as u16);
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            (if (*m).mirr as i32 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper255_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper255_t = (*nes).nes_mapper.mapper_register as *mut mapper255_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper255_t>() as usize,
    );
    mapper255_sync(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper255_t = (*nes).nes_mapper.mapper_register as *mut mapper255_t;
    if m.is_null() {
        return;
    }
    let bank: u8 = ((address as i32 >> 14_i32) as u32 & 0x1_u32) as u8;
    (*m).mirr = ((address as i32 >> 13_i32) as u32 & 0x1_u32) as u8;
    (*m).mode = ((address as i32 >> 12_i32) as u32 & 0x1_u32) as u8;
    (*m).chr = (address as u32 & 0x3f_u32 | ((bank as i32) << 6_i32) as u8 as u32) as u8;
    (*m).prg =
        ((address as i32 >> 6_i32) as u32 & 0x3f_u32 | ((bank as i32) << 6_i32) as u8 as u32) as u8;
    mapper255_sync(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper255_t = (*nes).nes_mapper.mapper_register as *mut mapper255_t;
    if m.is_null() {
        return;
    }
    if address as u32 & 0x800_u32 != 0 {
        (*m).extra_ram[(address as u32 & 0x3_u32) as usize] = (data as u32 & 0xf_u32) as u8;
    }
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper255_t = (*nes).nes_mapper.mapper_register as *mut mapper255_t;
    if m.is_null() {
        return 0_u8;
    }
    if address as u32 & 0x800_u32 != 0 {
        return (*m).extra_ram[(address as u32 & 0x3_u32) as usize];
    }
    0_u8
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper255_sync(nes);
}
pub unsafe fn nes_mapper255_init(mut nes: *mut nes) -> i32 {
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
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
