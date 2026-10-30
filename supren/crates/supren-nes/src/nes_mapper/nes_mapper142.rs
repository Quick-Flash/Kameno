/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;
use crate::nes_rom::nes_prg_rom_byte;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper142_t {
    pub irq_reload: u16,
    pub irq_counter: u16,
    pub irq_control: u8,
    pub selected: u8,
    pub prg: [u8; 4],
    pub use_rom: u8,
    pub sram: [u8; 0x2000],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper142_apply(nes: &mut nes) {
    unsafe {
        let total_8k: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        let last_8k: u16 = (if total_8k as u32 != 0_u32 {
            (total_8k as u32).wrapping_sub(1_u32) as u16 as u32
        } else {
            0_u32
        }) as u16;
        nes_load_prgrom_8k(
            0_u8,
            nes.nes_mapper.state.mapper142_ref().prg[0_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            nes.nes_mapper.state.mapper142_ref().prg[1_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            nes.nes_mapper.state.mapper142_ref().prg[2_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(3_u8, last_8k, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let state = nes.nes_mapper.state.mapper142();
        state.irq_reload = 0;
        state.irq_counter = 0;
        state.irq_control = 0;
        state.selected = 0xff;
        state.prg = [0; 4];
        state.use_rom = 0;
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper142_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf000_u32 {
            32768 => {
                nes.nes_mapper.state.mapper142().irq_reload =
                    (nes.nes_mapper.state.mapper142().irq_reload as u32 & 0xfff0_u32
                        | data as u32 & 0xf_u32) as u16;
            }
            36864 => {
                nes.nes_mapper.state.mapper142().irq_reload =
                    (nes.nes_mapper.state.mapper142().irq_reload as u32 & 0xff0f_u32
                        | (((data as u32 & 0xf_u32) as u16 as i32) << 4_i32) as u32)
                        as u16;
            }
            40960 => {
                nes.nes_mapper.state.mapper142().irq_reload =
                    (nes.nes_mapper.state.mapper142().irq_reload as u32 & 0xf0ff_u32
                        | (((data as u32 & 0xf_u32) as u16 as i32) << 8_i32) as u32)
                        as u16;
            }
            45056 => {
                nes.nes_mapper.state.mapper142().irq_reload =
                    (nes.nes_mapper.state.mapper142().irq_reload as u32 & 0xfff_u32
                        | (((data as u32 & 0xf_u32) as u16 as i32) << 12_i32) as u32)
                        as u16;
            }
            49152 => {
                nes.nes_mapper.state.mapper142().irq_control = data;
                if nes.nes_mapper.state.mapper142_ref().irq_control as u32 & 0x2_u32 != 0 {
                    nes.nes_mapper.state.mapper142().irq_counter =
                        nes.nes_mapper.state.mapper142().irq_reload;
                }
                nes.nes_cpu.irq_pending = 0_u8;
            }
            53248 => {
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper142().selected =
                    (data as u32 & 0x7_u32).wrapping_sub(1_u32) as u8;
            }
            61440 => {
                match nes.nes_mapper.state.mapper142_ref().selected as i32 {
                    0..=3 => {
                        let m = nes.nes_mapper.state.mapper142();
                        m.prg[m.selected as usize] = (m.prg[m.selected as usize] as u32 & 0x10_u32
                            | data as u32 & 0xf_u32)
                            as u8;
                    }
                    4 => {
                        nes.nes_mapper.state.mapper142().use_rom = (data as u32 & 0x4_u32) as u8;
                    }
                    _ => {}
                }
                mapper142_apply(nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if nes.nes_mapper.state.mapper142_ref().use_rom == 0 {
            return nes.nes_mapper.state.mapper142_ref().sram[usize::from(address & 0x1fff)];
        }
        let total_8k: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        let mut page: u16 =
            (nes.nes_mapper.state.mapper142_ref().prg[3_usize] as u32 & 0x1f_u32) as u16;
        if total_8k as u32 != 0_u32 && page as i32 >= total_8k as i32 {
            page = (page as i32 % total_8k as i32) as u16;
        }
        nes_prg_rom_byte(
            nes,
            usize::from(page) * 8192 + usize::from(address & 0x1fff),
        )
        .unwrap_or(0)
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        let mut next: u32 = 0;
        if nes.nes_mapper.state.mapper142_ref().irq_control as u32 & 0x2_u32 == 0_u32
            || cycles as u32 == 0_u32
        {
            return;
        }
        next =
            (nes.nes_mapper.state.mapper142_ref().irq_counter as u32).wrapping_add(cycles as u32);
        if next >= 0xffff_u32 {
            nes.nes_mapper.state.mapper142().irq_counter =
                nes.nes_mapper.state.mapper142().irq_reload;
            nes.nes_mapper.state.mapper142().irq_control =
                (nes.nes_mapper.state.mapper142().irq_control as u32 & 0xfd_u32) as u8;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper142().irq_counter = next as u16;
        };
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper142_apply(nes);
    }
}
pub unsafe fn nes_mapper142_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M142Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M142Write);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M142ReadSram);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M142CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M142StateReapply);
    NES_OK
}
