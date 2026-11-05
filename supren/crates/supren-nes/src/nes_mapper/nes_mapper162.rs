/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper162_t {
    // SAFETY: see above.
    unsafe { s.mapper162() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper162_t {
    // SAFETY: see above.
    unsafe { s.mapper162_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper162_t {
    pub regs: [u8; 4],
    pub prg_page_count: u16,
    pub chr_page_count: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper162_update_banks(nes: &mut nes) {
    let mut page: u16 = 0;
    let m = state_ref(&nes.nes_mapper.state);
    match m.regs[3_usize] as u32 & 0x5_u32 {
        0 => {
            page = (m.regs[0_usize] as u32 & 0xc_u32
                | m.regs[1_usize] as u32 & 0x2_u32
                | (m.regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
        1 => {
            page = (m.regs[0_usize] as u32 & 0xc_u32 | (m.regs[2_usize] as u32 & 0xf_u32) << 4_i32)
                as u16;
        }
        4 => {
            page = (m.regs[0_usize] as u32 & 0xe_u32
                | (m.regs[1_usize] as i32 >> 1_i32) as u32 & 0x1_u32
                | (m.regs[2_usize] as u32 & 0xf_u32) << 4_i32) as u16;
        }
        _ => {
            page = (m.regs[0_usize] as u32 & 0xf_u32 | (m.regs[2_usize] as u32 & 0xf_u32) << 4_i32)
                as u16;
        }
    }
    if m.prg_page_count as u32 != 0_u32 {
        page = (page as i32 % m.prg_page_count as i32) as u16;
    }
    nes_load_prgrom_16k(0_u8, (page as u32).wrapping_mul(2_u32) as u16, nes);
    nes_load_prgrom_16k(
        1_u8,
        (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
        nes,
    );
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper162_t {
            regs: [0; 4],
            prg_page_count: 0,
            chr_page_count: 0,
        };
        state(&mut nes.nes_mapper.state).prg_page_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
        state(&mut nes.nes_mapper.state).chr_page_count = nes.nes_rom.chr_rom_size;
        let m = state(&mut nes.nes_mapper.state);
        m.regs[0_usize] = 3_u8;
        m.regs[1_usize] = 0_u8;
        m.regs[2_usize] = 0_u8;
        m.regs[3_usize] = 7_u8;
        mapper162_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).regs
            [((address as i32 >> 8_i32) as u32 & 0x3_u32) as usize] = data;
        mapper162_update_banks(nes);
    }
}
pub unsafe fn nes_mapper162_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M162Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M162Apu);
    NES_OK
}
