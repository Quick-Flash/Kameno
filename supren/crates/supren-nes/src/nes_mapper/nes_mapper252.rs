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
fn state(s: &mut MapperState) -> &mut mapper252_t {
    // SAFETY: see above.
    unsafe { s.mapper252() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper252_t {
    // SAFETY: see above.
    unsafe { s.mapper252_ref() }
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
pub struct mapper252_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub irq_enable: u8,
    pub irq_mode: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper252_update_banks(nes: &mut nes) {
    unsafe {
        let m = state_ref(&nes.nes_mapper.state);
        let last: u8 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 = (m.prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        let m = state_ref(&nes.nes_mapper.state);
        nes_load_prgrom_8k(
            0_u8,
            (m.prg[0_usize] as i32 % m.prg_bank_count as i32) as u16,
            nes,
        );
        let m = state_ref(&nes.nes_mapper.state);
        nes_load_prgrom_8k(
            1_u8,
            (m.prg[1_usize] as i32 % m.prg_bank_count as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(2_u8, slast as u16, nes);
        nes_load_prgrom_8k(3_u8, last as u16, nes);
        if state_ref(&nes.nes_mapper.state).chr_bank_count as u32 > 0_u32 {
            let mut i: u8 = 0_u8;
            while (i as u32) < 8_u32 {
                let m = state_ref(&nes.nes_mapper.state);
                nes_load_chrrom_1k(
                    i,
                    (m.chr[i as usize] as i32 % m.chr_bank_count as i32) as u8 as u16,
                    nes,
                );
                i = i.wrapping_add(1);
            }
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            match state_ref(&nes.nes_mapper.state).mirror as u32 & 0x3_u32 {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                _ => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
            }
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper252_t {
            prg: [0; 2],
            chr: [0; 8],
            mirror: 0,
            irq_enable: 0,
            irq_mode: 0,
            irq_latch: 0,
            irq_counter: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        if m.chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper252_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        match address as u32 & 0xf000_u32 {
            32768 => {
                m.prg[0_usize] = (data as u32 & 0x1f_u32) as u8;
                mapper252_update_banks(nes);
            }
            36864 => {
                if !(address as u32 & 0x2_u32 != 0) {
                    m.mirror = (data as u32 & 0x3_u32) as u8;
                }
                mapper252_update_banks(nes);
            }
            40960 => {
                m.prg[1_usize] = (data as u32 & 0x1f_u32) as u8;
                mapper252_update_banks(nes);
            }
            45056 => {
                let slot: u8 = ((address as i32 >> 1_u32) as u32 & 0x3_u32) as u8;
                if address as u32 & 1_u32 != 0 {
                    m.chr[slot as usize] = (m.chr[slot as usize] as u32 & 0xf_u32
                        | ((data as i32) << 4_u32) as u32)
                        as u8;
                } else {
                    m.chr[slot as usize] =
                        (m.chr[slot as usize] as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
                }
                mapper252_update_banks(nes);
            }
            49152 => {
                let slot_0: u8 =
                    ((address as i32 >> 1_u32) as u32 & 0x3_u32).wrapping_add(4_u32) as u8;
                if address as u32 & 1_u32 != 0 {
                    m.chr[slot_0 as usize] = (m.chr[slot_0 as usize] as u32 & 0xf_u32
                        | ((data as i32) << 4_u32) as u32)
                        as u8;
                } else {
                    m.chr[slot_0 as usize] =
                        (m.chr[slot_0 as usize] as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
                }
                mapper252_update_banks(nes);
            }
            53248 => {
                m.irq_latch = (m.irq_latch as u32 & 0xf0_u32 | data as u32 & 0xf_u32) as u8;
            }
            57344 => {
                if address as u32 & 2_u32 == 0 {
                    m.irq_latch =
                        (m.irq_latch as u32 & 0xf_u32 | ((data as i32) << 4_u32) as u32) as u8;
                } else {
                    m.irq_mode = (data as u32 & 0x4_u32) as u8;
                    m.irq_enable = (data as u32 & 0x2_u32) as u8;
                    if m.irq_enable != 0 {
                        m.irq_counter = m.irq_latch;
                    } else {
                        nes.nes_cpu.irq_pending = 0_u8;
                    }
                }
            }
            61440 => {
                m.irq_enable = (data as u32 & 0x1_u32) as u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    let m = state(&mut nes.nes_mapper.state);
    if m.irq_enable == 0 {
        return;
    }
    m.irq_counter = (m.irq_counter as i32 + cycles as i32) as u8;
    let m = state(&mut nes.nes_mapper.state);
    if m.irq_counter as u32 >= 0xff_u32 {
        m.irq_counter = m.irq_latch;
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper252_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M252Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M252Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M252CpuClock);
    NES_OK
}
