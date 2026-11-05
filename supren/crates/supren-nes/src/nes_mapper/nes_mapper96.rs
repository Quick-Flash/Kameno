/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_prg_bank_byte;
use crate::nes_mapper::nes_load_prgrom_32k;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper96_register {
    // SAFETY: see above.
    unsafe { s.mapper96() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper96_register {
    // SAFETY: see above.
    unsafe { s.mapper96_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper96_register {
    pub prg_bank: u8,
    pub outer_chr: u8,
    pub inner_chr: u8,
    pub last_addr: u16,
    pub chr_ram: [u8; MAPPER96_CHR_RAM_SIZE as usize],
}
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER96_CHR_RAM_SIZE: i32 = 0x8000_i32;
unsafe fn mapper96_update_chr(nes: &mut nes) {
    let register = state_ref(&nes.nes_mapper.state);
    let page0 = usize::from((register.outer_chr | register.inner_chr) & 0x7);
    let page1 = usize::from((register.outer_chr | 0x3) & 0x7);
    nes.nes_ppu
        .banks
        .pattern
        .fill(crate::nes::PpuPatternBank::Delegated);
    for index in 0..4 {
        let page_offset = index * 1024;
        nes.chr_offsets[index] = (page0 * 4096 + page_offset) as u32;
        nes.chr_offsets[index + 4] = (page1 * 4096 + page_offset) as u32;
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper96_register {
            prg_bank: 0,
            outer_chr: 0,
            inner_chr: 0,
            last_addr: 0,
            chr_ram: [0; MAPPER96_CHR_RAM_SIZE as usize],
        };
        nes_load_prgrom_32k(0_u8, 0_u16, nes);
        mapper96_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, mut data: u8) {
    unsafe {
        data = (data as i32
            & nes_prg_bank_byte(
                nes,
                ((address as i32 >> 13_i32) as u32 & 0x3_u32) as usize,
                (address as u32 & 0x1fff_u32) as usize,
            )
            .unwrap_or(0xff) as i32) as u8;
        nes_load_prgrom_32k(0_u8, (data as u32 & 0x3_u32) as u16, nes);
        let m = state(&mut nes.nes_mapper.state);
        m.prg_bank = (data as u32 & 0x3_u32) as u8;
        m.outer_chr = (data as u32 & 0x4_u32) as u8;
        mapper96_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_render_screen(nes: &mut nes, mode: u8) {
    unsafe {
        let mut addr: u16 = 0;
        if mode as u32 != 1_u32 {
            return;
        }
        addr = nes.nes_ppu.v.bits();
        let changed = {
            let register = state(&mut nes.nes_mapper.state);
            let changed = if addr as u32 & 0x3000_u32 == 0x2000_u32 {
                let inner = ((addr as u32 >> 8) & 0x3) as u8;
                if inner != register.inner_chr {
                    register.inner_chr = inner;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            register.last_addr = addr;
            changed
        };
        if changed {
            mapper96_update_chr(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper96_update_chr(nes);
    }
}

pub unsafe fn nes_mapper96_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M96Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M96Write);
    nes.nes_mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::M96RenderScreen);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M96StateReapply);
    NES_OK
}
