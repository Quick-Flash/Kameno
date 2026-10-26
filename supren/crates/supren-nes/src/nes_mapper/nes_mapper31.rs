/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memcpy;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_load_chrrom_8k;

use crate::nes_mapper::nes_mapper_register_alloc;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper31_state_t {
    pub regs: [u8; 8],
    pub prg_buf: [u8; 32768],
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
unsafe fn mapper31_get(mut nes: *mut nes) -> *mut mapper31_state_t {
    (*nes).nes_mapper.mapper_register as *mut mapper31_state_t
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper31_load_4k(mut nes: *mut nes, mut slot: u8, mut page: u8) {
    let mut state: *mut mapper31_state_t = mapper31_get(nes);
    let prg_4k_count = u32::from((*nes).nes_rom.prg_rom_size).wrapping_mul(4);
    let idx = u32::from(page) % prg_4k_count;
    (*state).regs[slot as usize] = page;
    nes_memcpy(
        (&raw mut (*state).prg_buf as *mut u8).add(usize::from(slot) * 4096) as *mut (),
        (*nes)
            .nes_rom
            .prg_rom
            .offset(idx.wrapping_mul(4096_u32) as isize) as *const (),
        4096_usize,
    );
}
unsafe fn mapper31_sync_banks(mut nes: *mut nes) {
    let mut state: *mut mapper31_state_t = mapper31_get(nes);
    (*nes).nes_cpu.prg_banks[0_usize] = &raw mut (*state).prg_buf as *mut u8;
    (*nes).nes_cpu.prg_banks[1_usize] = (&raw mut (*state).prg_buf as *mut u8).offset(8192_isize);
    (*nes).nes_cpu.prg_banks[2_usize] = (&raw mut (*state).prg_buf as *mut u8).offset(16384_isize);
    (*nes).nes_cpu.prg_banks[3_usize] = (&raw mut (*state).prg_buf as *mut u8).offset(24576_isize);
}
unsafe fn mapper31_state_reapply(mut nes: *mut nes) {
    let mut r: *mut mapper31_state_t = (*nes).nes_mapper.mapper_register as *mut mapper31_state_t;
    if r.is_null() {
        return;
    }
    for i in 0..8_u8 {
        mapper31_load_4k(nes, i, (*r).regs[usize::from(i)]);
    }
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper31_state_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    nes_memset(
        (*nes).nes_mapper.mapper_register,
        0_i32,
        ::core::mem::size_of::<mapper31_state_t>() as usize,
    );
    let prg_4k_count = u32::from((*nes).nes_rom.prg_rom_size).wrapping_mul(4);
    for i in 0..8_u32 {
        let page = prg_4k_count.wrapping_sub(8).wrapping_add(i) % prg_4k_count;
        mapper31_load_4k(nes, i as u8, page as u8);
    }
    mapper31_sync_banks(nes);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_apu_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if (0x5000..=0x5fff).contains(&address) {
        let slot = (address & 0x7) as u8;
        mapper31_load_4k(nes, slot, data);
        mapper31_sync_banks(nes);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {}
pub unsafe fn nes_mapper31_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper31_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    0_i32
}
