/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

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
pub struct mapper253_t {
    pub prg: [u8; 2],
    pub chrlo: [u8; 8],
    pub chrhi: [u8; 8],
    pub mirror: u8,
    pub vlock: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_clock: u32,
    pub chr_ram: [u8; 2048],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
static mut mapper253_mirror_tbl: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn mapper253_sync(nes: &mut nes) {
    unsafe {
        let prg_banks: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        if prg_banks as u32 == 0_u32 {
            return;
        }
        nes_load_prgrom_8k(
            0_u8,
            (nes.nes_mapper.state.mapper253_ref().prg[0_usize] as i32 % prg_banks as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            (nes.nes_mapper.state.mapper253_ref().prg[1_usize] as i32 % prg_banks as i32) as u16,
            nes,
        );
        nes_load_prgrom_8k(2_u8, (prg_banks as u32).wrapping_sub(2_u32) as u16, nes);
        nes_load_prgrom_8k(3_u8, (prg_banks as u32).wrapping_sub(1_u32) as u16, nes);
        let chr_banks: u16 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            let chr: u16 = (nes.nes_mapper.state.mapper253_ref().chrlo[i as usize] as i32
                | (nes.nes_mapper.state.mapper253_ref().chrhi[i as usize] as u16 as i32) << 8_i32)
                as u16;
            if (nes.nes_mapper.state.mapper253_ref().chrlo[i as usize] as u32 == 4_u32
                || nes.nes_mapper.state.mapper253_ref().chrlo[i as usize] as u32 == 5_u32)
                && nes.nes_mapper.state.mapper253_ref().vlock == 0
            {
                let slot = usize::from(i);
                nes.chr_offsets[slot] = u32::from(chr & 1) * 1024;
                nes.nes_ppu.banks.pattern[i as usize] = crate::nes::PpuPatternBank::Delegated;
            } else if chr_banks as u32 > 0_u32 {
                nes_load_chrrom_1k(i, (chr as i32 % chr_banks as i32) as u16, nes);
            }
            i = i.wrapping_add(1);
        }
        if nes.nes_rom.four_screen == 0 {
            let mirror_type = mapper253_mirror_tbl
                [((nes.nes_mapper.state.mapper253_ref().mirror as u32) & 3) as usize];
            nes_ppu_screen_mirrors(nes, mirror_type);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper253() = mapper253_t {
            prg: [0; 2],
            chrlo: [0; 8],
            chrhi: [0; 8],
            mirror: 0,
            vlock: 0,
            irq_enable: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_clock: 0,
            chr_ram: [0; 2048],
        };
        mapper253_sync(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0xb000_u32 && address as u32 <= 0xe00c_u32 {
            let ind: u8 = (((address as u32 & 8_u32 | (address as i32 >> 8_i32) as u32) >> 3_u32)
                .wrapping_add(2_u32)
                & 7_u32) as u8;
            let sar: u8 = (address as u32 & 4_u32) as u8;
            let mut clo: u8 = 0;
            if sar != 0 {
                clo = (nes.nes_mapper.state.mapper253_ref().chrlo[ind as usize] as u32 & 0xf_u32
                    | (data as u32 & 0xf_u32) << 4_u32) as u8;
                nes.nes_mapper.state.mapper253().chrhi[ind as usize] = (data as i32 >> 4_u32) as u8;
            } else {
                clo = (nes.nes_mapper.state.mapper253_ref().chrlo[ind as usize] as u32 & 0xf0_u32
                    | data as u32 & 0xf_u32) as u8;
            }
            nes.nes_mapper.state.mapper253().chrlo[ind as usize] = clo;
            if ind as u32 == 0_u32 {
                if clo as u32 == 0xc8_u32 {
                    nes.nes_mapper.state.mapper253().vlock = 0_u8;
                } else if clo as u32 == 0x88_u32 {
                    nes.nes_mapper.state.mapper253().vlock = 1_u8;
                }
            }
            mapper253_sync(nes);
            return;
        }
        match address as i32 {
            32784 => {
                nes.nes_mapper.state.mapper253().prg[0_usize] = data;
                mapper253_sync(nes);
            }
            40976 => {
                nes.nes_mapper.state.mapper253().prg[1_usize] = data;
                mapper253_sync(nes);
            }
            37888 => {
                nes.nes_mapper.state.mapper253().mirror = (data as u32 & 3_u32) as u8;
                mapper253_sync(nes);
            }
            61440 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper253().irq_latch =
                    (nes.nes_mapper.state.mapper253().irq_latch as u32 & 0xf0_u32
                        | data as u32 & 0xf_u32) as u8;
            }
            61444 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper253().irq_latch =
                    (nes.nes_mapper.state.mapper253().irq_latch as u32 & 0xf_u32
                        | (data as u32 & 0xf_u32) << 4_u32) as u8;
            }
            61448 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper253().irq_clock = 0_u32;
                nes.nes_mapper.state.mapper253().irq_counter =
                    nes.nes_mapper.state.mapper253().irq_latch as u16;
                nes.nes_mapper.state.mapper253().irq_enable = (if data as u32 & 2_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper253_ref().irq_enable == 0 {
            return;
        }
        nes.nes_mapper.state.mapper253().irq_clock = nes
            .nes_mapper
            .state
            .mapper253()
            .irq_clock
            .wrapping_add((cycles as u32).wrapping_mul(3_u32));
        while nes.nes_mapper.state.mapper253_ref().irq_clock >= 341_u32 {
            nes.nes_mapper.state.mapper253().irq_clock = nes
                .nes_mapper
                .state
                .mapper253()
                .irq_clock
                .wrapping_sub(341_u32);
            nes.nes_mapper.state.mapper253().irq_counter =
                nes.nes_mapper.state.mapper253().irq_counter.wrapping_add(1);
            if nes.nes_mapper.state.mapper253_ref().irq_counter as u32 & 0x100_u32 != 0 {
                nes_cpu_irq(nes);
                nes.nes_mapper.state.mapper253().irq_counter =
                    nes.nes_mapper.state.mapper253().irq_latch as u16;
            }
        }
    }
}
pub unsafe fn nes_mapper253_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M253Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M253Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M253CpuClock);
    NES_OK
}
