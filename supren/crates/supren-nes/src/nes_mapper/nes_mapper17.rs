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
pub struct nes_mapper17_t {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub mirr: u8,
    pub irq_count: u32,
    pub irq_enable: u8,
    pub shadow: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper17_update_prg(nes: &mut nes) {
    unsafe {
        let n = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        nes_load_prgrom_8k(
            0_u8,
            u16::from(nes.nes_mapper.state.mapper17_ref().prg[0]) % n,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            u16::from(nes.nes_mapper.state.mapper17_ref().prg[1]) % n,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            u16::from(nes.nes_mapper.state.mapper17_ref().prg[2]) % n,
            nes,
        );
        nes_load_prgrom_8k(
            3_u8,
            u16::from(nes.nes_mapper.state.mapper17_ref().prg[3]) % n,
            nes,
        );
    }
}
unsafe fn mapper17_update_chr(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let nc = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        for i in 0..8_u8 {
            nes_load_chrrom_1k(
                i,
                u16::from(nes.nes_mapper.state.mapper17_ref().chr[usize::from(i)]) % nc,
                nes,
            );
        }
    }
}
unsafe fn mapper17_update_mirr(nes: &mut nes) {
    unsafe {
        match nes.nes_mapper.state.mapper17_ref().mirr {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            3 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let n = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        *nes.nes_mapper.state.mapper17() = nes_mapper17_t {
            prg: [0, 1, n.saturating_sub(2) as u8, n.wrapping_sub(1) as u8],
            chr: [0; 8],
            mirr: if nes.nes_rom.mirroring_type != 0 {
                2
            } else {
                3
            },
            irq_count: 0,
            irq_enable: 0,
            shadow: [0; 2],
        };
        mapper17_update_prg(nes);
        mapper17_update_chr(nes);
        mapper17_update_mirr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address {
            17150 => {
                nes.nes_mapper.state.mapper17().mirr = (data >> 4) & 1;
                mapper17_update_mirr(nes);
            }
            17151 => {
                nes.nes_mapper.state.mapper17().mirr = 2 | ((data >> 4) & 1);
                mapper17_update_mirr(nes);
            }
            17665 => {
                nes.nes_mapper.state.mapper17().irq_enable = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            17666 => {
                nes.nes_mapper.state.mapper17().irq_count =
                    nes.nes_mapper.state.mapper17().irq_count & 0xff00 | u32::from(data);
                nes.nes_cpu.irq_pending = 0_u8;
            }
            17667 => {
                nes.nes_mapper.state.mapper17().irq_count =
                    nes.nes_mapper.state.mapper17().irq_count & 0xff | (u32::from(data) << 8);
                nes.nes_mapper.state.mapper17().irq_enable = 1_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            17668 => {
                nes.nes_mapper.state.mapper17().prg[0_usize] = data;
                mapper17_update_prg(nes);
            }
            17669 => {
                nes.nes_mapper.state.mapper17().prg[1_usize] = data;
                mapper17_update_prg(nes);
            }
            17670 => {
                nes.nes_mapper.state.mapper17().prg[2_usize] = data;
                mapper17_update_prg(nes);
            }
            17671 => {
                nes.nes_mapper.state.mapper17().prg[3_usize] = data;
                mapper17_update_prg(nes);
            }
            17680..=17687 => {
                nes.nes_mapper.state.mapper17().chr[usize::from(address & 0x7)] = data;
                mapper17_update_chr(nes);
            }
            23808 => {
                nes.nes_mapper.state.mapper17().shadow[0_usize] = data;
            }
            23809 => {
                nes.nes_mapper.state.mapper17().shadow[1_usize] = data;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address == 0x5d00 {
            return nes.nes_mapper.state.mapper17_ref().shadow[0_usize];
        }
        if address == 0x5d01 {
            return nes.nes_mapper.state.mapper17_ref().shadow[1_usize];
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper17_ref().irq_enable == 0 {
            return;
        }
        nes.nes_mapper.state.mapper17().irq_count = nes
            .nes_mapper
            .state
            .mapper17()
            .irq_count
            .wrapping_add(u32::from(cycles));
        if nes.nes_mapper.state.mapper17_ref().irq_count >= 0x10000_u32 {
            nes.nes_mapper.state.mapper17().irq_enable = 0_u8;
            nes.nes_mapper.state.mapper17().irq_count = 0_u32;
            nes_cpu_irq(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub unsafe fn nes_mapper17_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M17Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M17Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M17Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M17ReadApu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M17CpuClock);
    NES_OK
}
