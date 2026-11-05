/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper91_register_t {
    // SAFETY: see above.
    unsafe { s.mapper91() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper91_register_t {
    // SAFETY: see above.
    unsafe { s.mapper91_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper91_register_t {
    pub chr: [u8; 4],
    pub prg: [u8; 2],
    pub irq_enable: u8,
    pub irq_counter: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper91_load_chr2(nes: &mut nes, slot: u8, bank: u8) {
    let base = if nes.nes_rom.chr_rom_size > 0 {
        let chr2_count = nes.nes_rom.chr_rom_size.wrapping_mul(4);
        (u16::from(bank) % chr2_count).wrapping_mul(2)
    } else {
        u16::from(slot).wrapping_mul(2)
    };
    nes_load_chrrom_1k(slot.wrapping_mul(2), base, nes);
    nes_load_chrrom_1k(
        slot.wrapping_mul(2).wrapping_add(1),
        base.wrapping_add(1),
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper91_register_t {
            chr: [0; 4],
            prg: [0; 2],
            irq_enable: 0,
            irq_counter: 0,
        };
        let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        nes_load_prgrom_8k(0, 0, nes);
        nes_load_prgrom_8k(1, 0, nes);
        nes_load_prgrom_8k(2, prg_banks.wrapping_sub(2), nes);
        nes_load_prgrom_8k(3, prg_banks.wrapping_sub(1), nes);
        for slot in 0..4 {
            mapper91_load_chr2(nes, slot, 0);
        }
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0x7003_u32 {
            24576 => {
                state(&mut nes.nes_mapper.state).chr[0_usize] = data;
                mapper91_load_chr2(nes, 0_u8, data);
            }
            24577 => {
                state(&mut nes.nes_mapper.state).chr[1_usize] = data;
                mapper91_load_chr2(nes, 1_u8, data);
            }
            24578 => {
                state(&mut nes.nes_mapper.state).chr[2_usize] = data;
                mapper91_load_chr2(nes, 2_u8, data);
            }
            24579 => {
                state(&mut nes.nes_mapper.state).chr[3_usize] = data;
                mapper91_load_chr2(nes, 3_u8, data);
            }
            28672 => {
                state(&mut nes.nes_mapper.state).prg[0_usize] = data;
                nes_load_prgrom_8k(
                    0_u8,
                    state_ref(&nes.nes_mapper.state).prg[0_usize] as u16,
                    nes,
                );
            }
            28673 => {
                state(&mut nes.nes_mapper.state).prg[1_usize] = data;
                nes_load_prgrom_8k(
                    1_u8,
                    state_ref(&nes.nes_mapper.state).prg[1_usize] as u16,
                    nes,
                );
            }
            28674 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_enable = 0_u8;
                m.irq_counter = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            28675 => {
                state(&mut nes.nes_mapper.state).irq_enable = 1_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
        return;
    }
    if (state_ref(&nes.nes_mapper.state).irq_counter as u32) < 8_u32 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_add(1);
        if state_ref(&nes.nes_mapper.state).irq_counter as u32 >= 8_u32 {
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper91_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M91Init);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M91Sram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M91Hsync);
    NES_OK
}
