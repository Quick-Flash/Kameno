/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper215_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub outer_prg: u8,
    pub outer_chr: u8,
    pub mode: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper215_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode = (nes.nes_mapper.state.mapper215_ref().bank_select >> 6) & 1;
        let chr_mode = (nes.nes_mapper.state.mapper215_ref().bank_select >> 7) & 1;
        let op: u8 = nes.nes_mapper.state.mapper215_ref().outer_prg;
        let oc: u8 = nes.nes_mapper.state.mapper215_ref().outer_chr;
        let last: u8 =
            (nes.nes_mapper.state.mapper215_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 =
            (nes.nes_mapper.state.mapper215_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(
                    op.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[6])
                        % nes.nes_mapper.state.mapper215_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    op.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[7])
                        % nes.nes_mapper.state.mapper215_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast as u16, nes);
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast as u16, nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    op.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[7])
                        % nes.nes_mapper.state.mapper215_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(
                    op.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[6])
                        % nes.nes_mapper.state.mapper215_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        if nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        if chr_mode as u32 == 0_u32 {
            nes_load_chrrom_1k(
                0_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[0_usize] as u32 & 0xfe_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[0_usize] as u32 | 0x1_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[1_usize] as u32 & 0xfe_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[1_usize] as u32 | 0x1_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[2])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[3])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[4])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[5])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[2])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[3])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[4])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from(
                    oc.wrapping_add(nes.nes_mapper.state.mapper215_ref().bank_values[5])
                        % nes.nes_mapper.state.mapper215_ref().chr_bank_count,
                ),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[0_usize] as u32 & 0xfe_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[0_usize] as u32 | 0x1_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[1_usize] as u32 & 0xfe_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (oc as u32)
                    .wrapping_add(
                        nes.nes_mapper.state.mapper215_ref().bank_values[1_usize] as u32 | 0x1_u32,
                    )
                    .wrapping_rem(nes.nes_mapper.state.mapper215_ref().chr_bank_count as u32)
                    as u8 as u16,
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper215() = mapper215_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u8,
            outer_prg: 0,
            outer_chr: 0,
            mode: 0,
        };
        nes.nes_mapper.state.mapper215().bank_values[6] = 0;
        nes.nes_mapper.state.mapper215().bank_values[7] = 1;
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper215_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper215().bank_select = data;
                mapper215_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper215_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper215().bank_values[reg as usize] = data;
                mapper215_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper215().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper215_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper215().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper215().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper215().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper215().irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0x7_u32 {
            0 => {
                nes.nes_mapper.state.mapper215().outer_prg = (data as u32 & 0x3f_u32) as u8;
                mapper215_update_banks(nes);
            }
            1 => {
                nes.nes_mapper.state.mapper215().outer_chr = (data as u32 & 0xff_u32) as u8;
                mapper215_update_banks(nes);
            }
            7 => {
                nes.nes_mapper.state.mapper215().mode = data;
                mapper215_update_banks(nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper215_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper215_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper215().irq_counter =
                nes.nes_mapper.state.mapper215().irq_latch;
        } else {
            nes.nes_mapper.state.mapper215().irq_counter =
                nes.nes_mapper.state.mapper215().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper215_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper215_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper215().irq_reload = 0_u8;
    }
}
pub unsafe fn nes_mapper215_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M215Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M215Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M215Apu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M215Hsync);
    NES_OK
}
