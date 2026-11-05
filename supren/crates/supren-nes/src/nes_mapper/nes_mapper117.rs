/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper117_t {
    // SAFETY: see above.
    unsafe { s.mapper117() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper117_t {
    // SAFETY: see above.
    unsafe { s.mapper117_ref() }
}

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
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper117_update_prg(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let mut slot: u8 = 0;
    slot = 0_u8;
    while (slot as u32) < 4_u32 {
        nes_load_prgrom_8k(slot, state.prg[slot as usize] as u16, nes);
        slot = slot.wrapping_add(1);
    }
}
unsafe fn mapper117_update_chr(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let mut slot: u8 = 0;
    if state.chr_bank_count as u32 == 0_u32 {
        return;
    }
    slot = 0_u8;
    while (slot as u32) < 8_u32 {
        nes_load_chrrom_1k(
            slot,
            u16::from(state.chr[slot as usize]) % state.chr_bank_count,
            nes,
        );
        slot = slot.wrapping_add(1);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let prg_bank_count = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u16;
        let chr_bank_count = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u16;
        let state = state(&mut nes.nes_mapper.state);
        *state = mapper117_t {
            prg: [0; 4],
            chr: [0; 8],
            irq_reload_value: 0,
            irq_counter: 0,
            irq_enabled: 0,
            irq_enabled_alt: 0,
            prg_bank_count,
            chr_bank_count,
        };
        if state.prg_bank_count as u32 >= 4_u32 {
            let first: u16 = (state.prg_bank_count as u32).wrapping_sub(4_u32) as u16;
            let mut slot: u8 = 0_u8;
            while (slot as u32) < 4_u32 {
                state.prg[slot as usize] = first.wrapping_add(u16::from(slot)) as u8;
                slot = slot.wrapping_add(1);
            }
        }
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper117_update_prg(nes);
        mapper117_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0x8000_u32 && address as u32 <= 0x8003_u32 {
            state(&mut nes.nes_mapper.state).prg[(address as u32 & 0x3_u32) as usize] = data;
            mapper117_update_prg(nes);
            return;
        }
        if address as u32 >= 0xa000_u32 && address as u32 <= 0xa007_u32 {
            state(&mut nes.nes_mapper.state).chr[(address as u32 & 0x7_u32) as usize] = data;
            mapper117_update_chr(nes);
            return;
        }
        if address as u32 >= 0xc000_u32 && address as u32 <= 0xe000_u32 {
            match address as u32 & 0xe003_u32 {
                49153 => {
                    state(&mut nes.nes_mapper.state).irq_reload_value = data;
                }
                49154 => {
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                49155 => {
                    let m = state(&mut nes.nes_mapper.state);
                    m.irq_counter = m.irq_reload_value;
                    m.irq_enabled_alt = 1_u8;
                }
                57344 => {
                    state(&mut nes.nes_mapper.state).irq_enabled = (data as u32 & 0x1_u32) as u8;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                _ => {}
            }
            return;
        }
        if address == 0xd000 && nes.nes_rom.four_screen == 0 {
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
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
        return;
    }
    let m = state(&mut nes.nes_mapper.state);
    if m.irq_enabled as u32 == 0_u32
        || m.irq_enabled_alt as u32 == 0_u32
        || m.irq_counter as u32 == 0_u32
    {
        return;
    }
    m.irq_counter = m.irq_counter.wrapping_sub(1);
    if state_ref(&nes.nes_mapper.state).irq_counter as u32 == 0_u32 {
        state(&mut nes.nes_mapper.state).irq_enabled_alt = 0_u8;
        nes_cpu_irq(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper117_update_prg(nes);
        mapper117_update_chr(nes);
    }
}
pub unsafe fn nes_mapper117_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M117Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M117Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M117Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M117StateReapply);
    NES_OK
}
