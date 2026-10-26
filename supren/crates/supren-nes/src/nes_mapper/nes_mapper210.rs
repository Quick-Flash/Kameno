/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::{nes_apu_expansion_read, nes_apu_expansion_write};

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper210_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper210_update_banks(mut nes: *mut nes) {
    let mut m: *mut mapper210_t = (*nes).nes_mapper.mapper_register as *mut mapper210_t;
    let mut last: u16 = ((*m).prg_bank_count as u32).wrapping_sub(1_u32) as u16;
    nes_load_prgrom_8k(
        nes,
        0_u8,
        ((*m).prg[0_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        1_u8,
        ((*m).prg[1_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(
        nes,
        2_u8,
        ((*m).prg[2_usize] as i32 % (*m).prg_bank_count as i32) as u16,
    );
    nes_load_prgrom_8k(nes, 3_u8, last);
    if (*m).chr_bank_count as u32 > 0_u32 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            nes_load_chrrom_1k(
                nes,
                i,
                ((*m).chr[i as usize] as i32 % (*m).chr_bank_count as i32) as u16,
            );
            i = i.wrapping_add(1);
        }
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper210_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper210_t = (*nes).nes_mapper.mapper_register as *mut mapper210_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper210_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if (*m).chr_bank_count as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper210_update_banks(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper210_t = (*nes).nes_mapper.mapper_register as *mut mapper210_t;
    nes_apu_expansion_write(nes, address, data);
    if (address as u32) < 0xc000_u32 {
        let mut slot: u8 = ((address as u32 & 0x3800_u32) >> 11_u32) as u8;
        (*m).chr[slot as usize] = data;
    } else {
        match address as u32 & 0xf800_u32 {
            57344 => {
                (*m).prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
            }
            59392 => {
                (*m).prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
            }
            61440 => {
                (*m).prg[2_usize] = (data as u32 & 0x3f_u32) as u8;
            }
            _ => return,
        }
    }
    mapper210_update_banks(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    nes_apu_expansion_write(nes, address, data);
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    nes_apu_expansion_read(nes, address)
}
pub unsafe fn nes_mapper210_init(mut nes: *mut nes) -> i32 {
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
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
