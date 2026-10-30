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
pub struct nes_mapper18_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: u16,
    pub irq_latch: u16,
    pub irq_mask: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper18_update_prg(nes: &mut nes) {
    unsafe {
        let m = *nes.nes_mapper.state.mapper18_ref();
        let prg_count = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        nes_load_prgrom_8k(0_u8, u16::from(m.prg[0]) % prg_count, nes);
        nes_load_prgrom_8k(1_u8, u16::from(m.prg[1]) % prg_count, nes);
        nes_load_prgrom_8k(2_u8, u16::from(m.prg[2]) % prg_count, nes);
        nes_load_prgrom_8k(3_u8, prg_count.wrapping_sub(1), nes);
    }
}
unsafe fn mapper18_update_chr(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let chr_count = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        for i in 0..8_u8 {
            nes_load_chrrom_1k(
                i,
                u16::from(nes.nes_mapper.state.mapper18_ref().chr[usize::from(i)]) % chr_count,
                nes,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper18() = nes_mapper18_t {
            prg: [0, 1, 2],
            chr: [0, 1, 2, 3, 4, 5, 6, 7],
            irq_enable: 0,
            irq_counter: 0,
            irq_latch: 0,
            irq_mask: 0xffff,
        };
        mapper18_update_prg(nes);
        mapper18_update_chr(nes);
        nes_ppu_screen_mirrors(
            nes,
            if nes.nes_rom.mirroring_type != 0 {
                NES_MIRROR_VERTICAL
            } else {
                NES_MIRROR_HORIZONTAL
            },
        );
    }
}
unsafe fn mapper18_reload_irq(nes: &mut nes) {
    unsafe {
        nes.nes_cpu.irq_pending = 0_u8;
        nes.nes_mapper.state.mapper18().irq_counter = nes.nes_mapper.state.mapper18().irq_latch;
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let nibble_sel = address & 1;
        match address & 0xf000 {
            32768 => {
                let idx = usize::from((address >> 1) & 1);
                if nibble_sel == 0 {
                    nes.nes_mapper.state.mapper18().prg[idx] =
                        (nes.nes_mapper.state.mapper18().prg[idx] & 0xf0) | (data & 0x0f);
                } else {
                    nes.nes_mapper.state.mapper18().prg[idx] =
                        (nes.nes_mapper.state.mapper18().prg[idx] & 0x0f) | ((data & 0x0f) << 4);
                }
                mapper18_update_prg(nes);
            }
            36864 => {
                if address & 0x3 <= 1 {
                    if nibble_sel == 0 {
                        nes.nes_mapper.state.mapper18().prg[2] =
                            (nes.nes_mapper.state.mapper18().prg[2] & 0xf0) | (data & 0x0f);
                    } else {
                        nes.nes_mapper.state.mapper18().prg[2] =
                            (nes.nes_mapper.state.mapper18().prg[2] & 0x0f) | ((data & 0x0f) << 4);
                    }
                    mapper18_update_prg(nes);
                }
            }
            40960 | 45056 | 49152 | 53248 => {
                let chr_idx =
                    usize::from(((address.wrapping_sub(0xa000) >> 11) | (address >> 1)) & 7);
                if nibble_sel == 0 {
                    nes.nes_mapper.state.mapper18().chr[chr_idx] =
                        (nes.nes_mapper.state.mapper18().chr[chr_idx] & 0xf0) | (data & 0x0f);
                } else {
                    nes.nes_mapper.state.mapper18().chr[chr_idx] =
                        (nes.nes_mapper.state.mapper18().chr[chr_idx] & 0x0f)
                            | ((data & 0x0f) << 4);
                }
                mapper18_update_chr(nes);
            }
            57344 => {
                let shift = (address & 0x3) * 4;
                let mask = !(0x000f_u16 << shift);
                nes.nes_mapper.state.mapper18().irq_latch =
                    (nes.nes_mapper.state.mapper18().irq_latch & mask)
                        | (u16::from(data & 0x0f) << shift);
            }
            61440 => match address & 0x3 {
                0 => {
                    mapper18_reload_irq(nes);
                }
                1 => {
                    nes.nes_cpu.irq_pending = 0_u8;
                    if data & 0x8 != 0 {
                        nes.nes_mapper.state.mapper18().irq_mask = 0xf_u16;
                    } else if data & 0x4 != 0 {
                        nes.nes_mapper.state.mapper18().irq_mask = 0xff_u16;
                    } else if data & 0x2 != 0 {
                        nes.nes_mapper.state.mapper18().irq_mask = 0xfff_u16;
                    } else {
                        nes.nes_mapper.state.mapper18().irq_mask = 0xffff_u16;
                    }
                    nes.nes_mapper.state.mapper18().irq_enable = data & 1;
                }
                2 => match data & 0x3 {
                    0 => {
                        nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                    }
                    1 => {
                        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                    }
                    2 => {
                        nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                    }
                    3 => {
                        nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                    }
                    _ => {}
                },
                3 | _ => {}
            },
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper18_ref().irq_enable == 0 || cycles == 0 {
            return;
        }
        let masked = nes.nes_mapper.state.mapper18_ref().irq_counter
            & nes.nes_mapper.state.mapper18_ref().irq_mask;
        if masked == 0 {
            return;
        }
        if cycles >= masked {
            nes.nes_mapper.state.mapper18().irq_counter = nes
                .nes_mapper
                .state
                .mapper18()
                .irq_counter
                .wrapping_sub(masked);
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper18().irq_counter -= cycles;
        };
    }
}
pub unsafe fn nes_mapper18_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M18Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M18Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M18CpuClock);
    NES_OK
}
