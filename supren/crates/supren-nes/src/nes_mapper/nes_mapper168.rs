/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::{MapperBatteryStorage, nes};
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::nes_load_prgrom_16k;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper168_register {
    pub irq_counter: u16,
    pub chr_ram: [u8; MAPPER168_CHR_RAM_SIZE as usize],
}
pub const NES_STATE_ERR_IO: i32 = -(3_i32);
pub const NES_OK: i32 = 0_i32;
pub const MAPPER168_CHR_RAM_SIZE: i32 = 0x10000_i32;
pub const MAPPER168_IRQ_RELOAD: u32 = 1024_u32;
unsafe fn mapper168_update_chr(nes: &mut nes, page: u8) {
    let bank = usize::from(page & 0xf);
    for i in 0..4 {
        nes.chr_offsets[i] = (1024 * i) as u32;
        nes.chr_offsets[4 + i] = (4096 * bank + 1024 * i) as u32;
        nes.nes_ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
        nes.nes_ppu.banks.pattern[4 + i] = crate::nes::PpuPatternBank::Delegated;
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper168() = mapper168_register {
            irq_counter: MAPPER168_IRQ_RELOAD as u16,
            chr_ram: [0; MAPPER168_CHR_RAM_SIZE as usize],
        };
        nes.nes_mapper.mapper_battery_storage = MapperBatteryStorage::Mapper168;
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(
            1_u8,
            (nes.nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16,
            nes,
        );
        mapper168_update_chr(nes, 0);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xc000_u32 {
            32768 => {
                nes_load_prgrom_16k(0_u8, ((data as i32 >> 6_i32) as u32 & 0x3_u32) as u16, nes);
                mapper168_update_chr(nes, data & 0xf);
            }
            49152 => {
                nes.nes_mapper.state.mapper168().irq_counter = MAPPER168_IRQ_RELOAD as u16;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper168_ref().irq_counter as i32 <= cycles as i32 {
            nes.nes_mapper.state.mapper168().irq_counter = MAPPER168_IRQ_RELOAD.wrapping_sub(
                (cycles as i32 - nes.nes_mapper.state.mapper168().irq_counter as i32) as u32,
            ) as u16;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper168().irq_counter =
                (nes.nes_mapper.state.mapper168().irq_counter as i32 - cycles as i32) as u16;
        };
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper168_update_chr(nes, 0_u8);
    }
}

pub unsafe fn nes_mapper168_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M168Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M168Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M168CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M168StateReapply);
    NES_OK
}
