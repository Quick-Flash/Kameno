/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_free, nes_malloc, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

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
pub struct mapper178_t {
    pub regs: [u8; 4],
    pub prg_bank_count: u16,
    pub wram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
pub const MAPPER178_WRAM_SIZE: u32 = 0x8000_u32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    if !m.is_null() && !(*m).wram.is_null() {
        nes_free((*m).wram as *mut ());
        (*m).wram = ::core::ptr::null_mut::<u8>();
    }
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper178_update(mut nes: *mut nes) {
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    let sbank: u16 = ((*m).regs[1_usize] as u32 & 0x7_u32) as u16;
    let bbank: u16 = (*m).regs[2_usize] as u16;
    if (*m).regs[0_usize] as u32 & 0x2_u32 != 0 {
        nes_load_prgrom_16k(nes, 0_u8, ((bbank as i32) << 3_i32 | sbank as i32) as u16);
        if (*m).regs[0_usize] as u32 & 0x4_u32 != 0 {
            nes_load_prgrom_16k(
                nes,
                1_u8,
                (((bbank as i32) << 3_i32) as u32 | 0x6_u32 | (*m).regs[1_usize] as u32 & 0x1_u32)
                    as u16,
            );
        } else {
            nes_load_prgrom_16k(
                nes,
                1_u8,
                (((bbank as i32) << 3_i32) as u32 | 0x7_u32) as u16,
            );
        }
    } else {
        let bank: u16 = ((bbank as i32) << 3_i32 | sbank as i32) as u16;
        if (*m).regs[0_usize] as u32 & 0x4_u32 != 0 {
            nes_load_prgrom_16k(nes, 0_u8, bank);
            nes_load_prgrom_16k(nes, 1_u8, bank);
        } else {
            nes_load_prgrom_16k(nes, 0_u8, bank);
            nes_load_prgrom_16k(nes, 1_u8, (bank as u32).wrapping_add(1_u32) as u16);
        }
    }
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            (if (*m).regs[0_usize] as u32 & 0x1_u32 != 0 {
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
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper178_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper178_t>() as usize,
    );
    (*m).prg_bank_count = (*nes).nes_rom.prg_rom_size;
    (*m).wram = nes_malloc(MAPPER178_WRAM_SIZE as i32) as *mut u8;
    if !(*m).wram.is_null() {
        nes_memset((*m).wram as *mut (), 0_i32, MAPPER178_WRAM_SIZE as usize);
    }
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    mapper178_update(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    if (address as u32) < 0x4800_u32 || address as u32 > 0x4fff_u32 {
        return;
    }
    (*m).regs[(address as u32 & 0x3_u32) as usize] = data;
    mapper178_update(nes);
}
unsafe fn mapper178_wram_bank(mut m: *mut mapper178_t) -> u8 {
    ((*m).regs[3_usize] as u32 & 0x3_u32) as u8
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    if (*m).wram.is_null() {
        return 0_u8;
    }
    *(*m).wram.offset(
        (mapper178_wram_bank(m) as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add(address as u32 & 0x1fff_u32) as isize,
    )
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper178_t = (*nes).nes_mapper.mapper_register as *mut mapper178_t;
    if (*m).wram.is_null() {
        return;
    }
    *(*m).wram.offset(
        (mapper178_wram_bank(m) as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add(address as u32 & 0x1fff_u32) as isize,
    ) = data;
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper178_update(nes);
}
pub unsafe fn nes_mapper178_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
