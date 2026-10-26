/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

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
pub struct mapper117_t {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub irq_reload_value: u8,
    pub irq_counter: u8,
    pub irq_enabled: u8,
    pub irq_enabled_alt: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper117_update_prg(mut nes: *mut nes) {
    let mut m: *mut mapper117_t = (*nes).nes_mapper.mapper_register as *mut mapper117_t;
    let mut slot: u8 = 0;
    slot = 0_u8;
    while (slot as u32) < 4_u32 {
        nes_load_prgrom_8k(nes, slot, (*m).prg[slot as usize] as u16);
        slot = slot.wrapping_add(1);
    }
}
unsafe fn mapper117_update_chr(mut nes: *mut nes) {
    let mut m: *mut mapper117_t = (*nes).nes_mapper.mapper_register as *mut mapper117_t;
    let mut slot: u8 = 0;
    if (*m).chr_bank_count as u32 == 0_u32 {
        return;
    }
    slot = 0_u8;
    while (slot as u32) < 8_u32 {
        nes_load_chrrom_1k(
            nes,
            slot,
            u16::from((*m).chr[slot as usize]) % (*m).chr_bank_count,
        );
        slot = slot.wrapping_add(1);
    }
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper117_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper117_t = (*nes).nes_mapper.mapper_register as *mut mapper117_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper117_t>() as usize,
    );
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    if (*m).prg_bank_count as u32 >= 4_u32 {
        let first: u16 = ((*m).prg_bank_count as u32).wrapping_sub(4_u32) as u16;
        let mut slot: u8 = 0_u8;
        while (slot as u32) < 4_u32 {
            (*m).prg[slot as usize] = first.wrapping_add(u16::from(slot)) as u8;
            slot = slot.wrapping_add(1);
        }
    }
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper117_update_prg(nes);
    mapper117_update_chr(nes);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper117_t = (*nes).nes_mapper.mapper_register as *mut mapper117_t;
    if address as u32 >= 0x8000_u32 && address as u32 <= 0x8003_u32 {
        (*m).prg[(address as u32 & 0x3_u32) as usize] = data;
        mapper117_update_prg(nes);
        return;
    }
    if address as u32 >= 0xa000_u32 && address as u32 <= 0xa007_u32 {
        (*m).chr[(address as u32 & 0x7_u32) as usize] = data;
        mapper117_update_chr(nes);
        return;
    }
    if address as u32 >= 0xc000_u32 && address as u32 <= 0xe000_u32 {
        match address as u32 & 0xe003_u32 {
            49153 => {
                (*m).irq_reload_value = data;
            }
            49154 => {
                (*nes).nes_cpu.irq_pending = 0_u8;
            }
            49155 => {
                (*m).irq_counter = (*m).irq_reload_value;
                (*m).irq_enabled_alt = 1_u8;
            }
            57344 => {
                (*m).irq_enabled = (data as u32 & 0x1_u32) as u8;
                (*nes).nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        }
        return;
    }
    if address == 0xd000 && (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            (if data as u32 & 0x1_u32 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            }) as u32,
        );
    }
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper117_t = (*nes).nes_mapper.mapper_register as *mut mapper117_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*m).irq_enabled as u32 == 0_u32
        || (*m).irq_enabled_alt as u32 == 0_u32
        || (*m).irq_counter as u32 == 0_u32
    {
        return;
    }
    (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    if (*m).irq_counter as u32 == 0_u32 {
        (*m).irq_enabled_alt = 0_u8;
        nes_cpu_irq(nes);
    }
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper117_update_prg(nes);
    mapper117_update_chr(nes);
}
pub unsafe fn nes_mapper117_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
