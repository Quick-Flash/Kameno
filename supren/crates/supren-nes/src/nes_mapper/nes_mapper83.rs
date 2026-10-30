/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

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
pub struct mapper83_t {
    pub ctrl: u8,
    pub prg: [u8; 5],
    pub pr8: u8,
    pub irq_counter: u16,
    pub irq_enabled: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper83_update_prg(nes: &mut nes) {
    unsafe {
        let prg_count: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        if nes.nes_mapper.state.mapper83_ref().ctrl as u32 & 0x10_u32 != 0 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper83_ref().prg[0_usize]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper83_ref().prg[1_usize]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper83_ref().prg[2_usize]) % prg_count,
                nes,
            );
        } else {
            let inner16: u16 =
                (nes.nes_mapper.state.mapper83_ref().prg[4_usize] as u32 & 0x3f_u32) as u16;
            let fixed16: u16 = (nes.nes_mapper.state.mapper83_ref().prg[4_usize] as u32 & 0x30_u32
                | 0xf_u32) as u16;
            nes_load_prgrom_8k(0_u8, inner16.wrapping_mul(2) % prg_count, nes);
            nes_load_prgrom_8k(
                1_u8,
                inner16.wrapping_mul(2).wrapping_add(1) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(2_u8, fixed16.wrapping_mul(2) % prg_count, nes);
            nes_load_prgrom_8k(
                3_u8,
                fixed16.wrapping_mul(2).wrapping_add(1) % prg_count,
                nes,
            );
        };
    }
}
unsafe fn mapper83_write_chr(nes: &mut nes, slot: u8, data: u8) {
    unsafe {
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            return;
        }

        let chr_count: u16 = (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        let bank = ((u16::from(nes.nes_mapper.state.mapper83_ref().prg[4_usize]) << 4) & 0x300
            | u16::from(data))
            % chr_count;
        nes_load_chrrom_1k(slot, bank, nes);
    }
}
unsafe fn mapper83_set_mirroring(nes: &mut nes, ctrl_lo2: u8) {
    unsafe {
        match ctrl_lo2 as u32 & 3_u32 {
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
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper83() = mapper83_t {
            ctrl: 0,
            prg: [0; 5],
            pr8: 0,
            irq_counter: 0,
            irq_enabled: 0,
        };
        mapper83_update_prg(nes);
        for slot in 0..8 {
            mapper83_write_chr(nes, slot, 0);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 == 0xb000_u32
            || address as u32 == 0xb0ff_u32
            || address as u32 == 0xb100_u32
        {
            nes.nes_mapper.state.mapper83().prg[4_usize] = data;
            mapper83_update_prg(nes);
            return;
        }
        if (address as u32) < 0x9000_u32 {
            let offset: u16 = (address as u32 & 0x3ff_u32) as u16;
            if (offset as u32) < 0x100_u32 {
                nes.nes_mapper.state.mapper83().prg[4_usize] = data;
                mapper83_update_prg(nes);
            } else if (offset as u32) < 0x200_u32 {
                let diff = nes.nes_mapper.state.mapper83_ref().ctrl ^ data;
                nes.nes_mapper.state.mapper83().ctrl = data;
                if diff as u32 & 0x10_u32 != 0 {
                    mapper83_update_prg(nes);
                }
                if diff as u32 & 0x3_u32 != 0 {
                    mapper83_set_mirroring(nes, data);
                }
            } else if (offset as u32) < 0x300_u32 {
                if address as u32 & 1_u32 == 0 {
                    nes.nes_mapper.state.mapper83().irq_counter =
                        (nes.nes_mapper.state.mapper83().irq_counter as u32 & 0xff00_u32
                            | data as u16 as u32) as u16;
                    nes.nes_cpu.irq_pending = 0_u8;
                } else {
                    nes.nes_mapper.state.mapper83().irq_counter =
                        (nes.nes_mapper.state.mapper83().irq_counter & 0xff)
                            | (u16::from(data) << 8);
                    nes.nes_mapper.state.mapper83().irq_enabled =
                        (if nes.nes_mapper.state.mapper83().ctrl as u32 & 0x80_u32 != 0 {
                            1_u32
                        } else {
                            0_u32
                        }) as u8;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
            } else {
                let sub: u16 = (offset as u32).wrapping_sub(0x300_u32) as u16;
                if sub as u32 & 0x10_u32 == 0 {
                    let slot: u8 = (address as u32 & 0x3_u32) as u8;
                    nes.nes_mapper.state.mapper83().prg[slot as usize] =
                        (data as u32 & 0x1f_u32) as u8;
                    if nes.nes_mapper.state.mapper83_ref().ctrl as u32 & 0x10_u32 != 0 {
                        mapper83_update_prg(nes);
                    }
                } else if sub as u32 & 0x8_u32 == 0 {
                    mapper83_write_chr(nes, (address as u32 & 0x7_u32) as u8, data);
                }
            }
        }
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0x5100_u32 {
            nes.nes_mapper.state.mapper83().pr8 = data;
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address as u32 >= 0x5100_u32 {
            return nes.nes_mapper.state.mapper83_ref().pr8;
        }
        0xff_u8
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper83_ref().irq_enabled == 0
            || nes.nes_mapper.state.mapper83_ref().irq_counter == 0
        {
            return;
        }
        if nes.nes_mapper.state.mapper83_ref().ctrl as u32 & 0x40_u32 != 0 {
            if cycles >= nes.nes_mapper.state.mapper83_ref().irq_counter {
                nes.nes_mapper.state.mapper83().irq_counter = 0_u16;
                nes.nes_mapper.state.mapper83().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 1_u8;
            } else {
                nes.nes_mapper.state.mapper83().irq_counter -= cycles;
            }
        } else {
            let next: u32 = (nes.nes_mapper.state.mapper83_ref().irq_counter as u32)
                .wrapping_add(cycles as u32);
            if next >= 0x10000_u32 {
                nes.nes_mapper.state.mapper83().irq_counter = 0_u16;
                nes.nes_mapper.state.mapper83().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 1_u8;
            } else {
                nes.nes_mapper.state.mapper83().irq_counter = next as u16;
            }
        };
    }
}
pub unsafe fn nes_mapper83_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M83Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M83Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M83Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M83ReadApu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M83CpuClock);
    NES_OK
}
