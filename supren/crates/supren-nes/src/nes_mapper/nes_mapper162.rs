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
fn mapper162_update_banks(nes: &mut nes) {
    let mut page: u16;
    let m = state_ref(&nes.nes_mapper.state);
    match m.regs[3_usize] & 0x5 {
        0 => {
            page = u16::from(m.regs[0_usize]) & 0xc
                | u16::from(m.regs[1_usize]) & 0x2
                | (u16::from(m.regs[2_usize]) & 0xf) << 4;
        }
        1 => {
            page = u16::from(m.regs[0_usize]) & 0xc | (u16::from(m.regs[2_usize]) & 0xf) << 4;
        }
        4 => {
            page = u16::from(m.regs[0_usize]) & 0xe
                | (u16::from(m.regs[1_usize]) >> 1) & 0x1
                | (u16::from(m.regs[2_usize]) & 0xf) << 4;
        }
        _ => {
            page = u16::from(m.regs[0_usize]) & 0xf | (u16::from(m.regs[2_usize]) & 0xf) << 4;
        }
    }
    if m.prg_page_count != 0 {
        page %= m.prg_page_count;
    }
    nes_load_prgrom_16k(0_u8, page.wrapping_mul(2), nes);
    nes_load_prgrom_16k(
        1_u8,
        (page as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u16,
        nes,
    );
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper162_t {
        regs: [0; 4],
        prg_page_count: 0,
        chr_page_count: 0,
    };
    state(&mut nes.nes_mapper.state).prg_page_count = nes.nes_rom.prg_rom_size / 2;
    state(&mut nes.nes_mapper.state).chr_page_count = nes.nes_rom.chr_rom_size;
    let m = state(&mut nes.nes_mapper.state);
    m.regs[0_usize] = 3_u8;
    m.regs[1_usize] = 0_u8;
    m.regs[2_usize] = 0_u8;
    m.regs[3_usize] = 7_u8;
    mapper162_update_banks(nes);
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    state(&mut nes.nes_mapper.state).regs[usize::from((address >> 8) & 0x3)] = data;
    mapper162_update_banks(nes);
}
pub fn nes_mapper162_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M162Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M162Apu);
    NES_OK
}
