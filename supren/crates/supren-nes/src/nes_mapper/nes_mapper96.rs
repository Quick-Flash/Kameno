/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_cpu::nes_prg_bank_byte;
use crate::nes_mapper::nes_load_prgrom_32k;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut Mapper96Registers {
    // SAFETY: see above.
    unsafe { s.mapper96() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &Mapper96Registers {
    // SAFETY: see above.
    unsafe { s.mapper96_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper96Registers {
    pub prg_bank: u8,
    pub outer_chr: u8,
    pub inner_chr: u8,
    pub last_addr: u16,
}
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER96_CHR_RAM_SIZE: i32 = 0x8000_i32;
fn mapper96_update_chr(nes: &mut Machine) {
    let register = state_ref(&nes.mapper.state);
    let page0 = usize::from((register.outer_chr | register.inner_chr) & 0x7);
    let page1 = usize::from((register.outer_chr | 0x3) & 0x7);
    nes.ppu
        .banks
        .pattern
        .fill(crate::nes::PpuPatternBank::Delegated);
    for index in 0..4 {
        let page_offset = index * 1024;
        nes.chr_offsets[index] = (page0 * 4096 + page_offset) as u32;
        nes.chr_offsets[index + 4] = (page1 * 4096 + page_offset) as u32;
    }
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    *state(&mut nes.mapper.state) = Mapper96Registers {
        prg_bank: 0,
        outer_chr: 0,
        inner_chr: 0,
        last_addr: 0,
    };
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    mapper96_update_chr(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, mut data: u8) {
    data = (data as i32
        & nes_prg_bank_byte(
            nes,
            usize::from((address >> 13) & 0x3),
            usize::from(address & 0x1fff),
        )
        .unwrap_or(0xff) as i32) as u8;
    nes_load_prgrom_32k(0_u8, u16::from(data & 0x3), nes);
    let m = state(&mut nes.mapper.state);
    m.prg_bank = data & 0x3;
    m.outer_chr = data & 0x4;
    mapper96_update_chr(nes);
}
pub(crate) fn nes_mapper_render_screen(nes: &mut Machine, mode: u8) {
    if mode != 1 {
        return;
    }
    let addr: u16 = nes.ppu.v.bits();
    let changed = {
        let register = state(&mut nes.mapper.state);
        let changed = if addr & 0x3000 == 0x2000 {
            let inner = ((addr >> 8) & 0x3) as u8;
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
pub(crate) fn nes_mapper_state_reapply(nes: &mut Machine) {
    mapper96_update_chr(nes);
}

pub fn nes_mapper96_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M96Init);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M96Write);
    nes.mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::M96RenderScreen);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M96StateReapply);
    NES_OK
}
