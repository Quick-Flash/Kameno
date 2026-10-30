/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{
    nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k, nes_load_prgrom_16k,
    nes_load_prgrom_32k,
};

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
pub struct mapper211_t {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub prg_mode: u8,
    pub chr_mode: u8,
    pub mirror: u8,
    pub misc: u8,
    pub irq_enable: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper211_update_prg(nes: &mut nes) {
    unsafe {
        let last: u8 =
            (nes.nes_mapper.state.mapper211_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 =
            (nes.nes_mapper.state.mapper211_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        match nes.nes_mapper.state.mapper211_ref().prg_mode as u32 & 0x3_u32 {
            0 => {
                nes_load_prgrom_8k(
                    0_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[0_usize] as i32
                        % nes.nes_mapper.state.mapper211_ref().prg_bank_count as i32)
                        as u16,
                    nes,
                );
                nes_load_prgrom_8k(
                    1_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[1_usize] as i32
                        % nes.nes_mapper.state.mapper211_ref().prg_bank_count as i32)
                        as u16,
                    nes,
                );
                nes_load_prgrom_8k(
                    2_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[2_usize] as i32
                        % nes.nes_mapper.state.mapper211_ref().prg_bank_count as i32)
                        as u16,
                    nes,
                );
                nes_load_prgrom_8k(
                    3_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[3_usize] as i32
                        % nes.nes_mapper.state.mapper211_ref().prg_bank_count as i32)
                        as u16,
                    nes,
                );
            }
            1 => {
                let mut b16: u8 = (nes.nes_mapper.state.mapper211_ref().prg_bank_count as u32)
                    .wrapping_div(2_u32) as u8;
                if b16 as u32 == 0_u32 {
                    b16 = 1_u8;
                }
                nes_load_prgrom_16k(
                    0_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[0_usize] as i32 % b16 as i32) as u16,
                    nes,
                );
                nes_load_prgrom_16k(
                    1_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[2_usize] as i32 % b16 as i32) as u16,
                    nes,
                );
            }
            2 => {
                let mut b32: u8 = (nes.nes_mapper.state.mapper211_ref().prg_bank_count as u32)
                    .wrapping_div(4_u32) as u8;
                if b32 as u32 == 0_u32 {
                    b32 = 1_u8;
                }
                nes_load_prgrom_32k(
                    0_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[0_usize] as i32 % b32 as i32) as u16,
                    nes,
                );
            }
            _ => {
                let mut b16_0: u8 = (nes.nes_mapper.state.mapper211_ref().prg_bank_count as u32)
                    .wrapping_div(2_u32) as u8;
                if b16_0 as u32 == 0_u32 {
                    b16_0 = 1_u8;
                }
                nes_load_prgrom_16k(
                    0_u8,
                    (nes.nes_mapper.state.mapper211_ref().prg[1_usize] as i32 % b16_0 as i32)
                        as u16,
                    nes,
                );
                nes_load_prgrom_8k(2_u8, slast as u16, nes);
                nes_load_prgrom_8k(3_u8, last as u16, nes);
            }
        };
    }
}
unsafe fn mapper211_update_chr(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        match nes.nes_mapper.state.mapper211_ref().chr_mode as u32 & 0x3_u32 {
            0 => {
                let mut i: u8 = 0_u8;
                while (i as u32) < 8_u32 {
                    nes_load_chrrom_1k(
                        i,
                        (nes.nes_mapper.state.mapper211_ref().chr[i as usize] as i32
                            % nes.nes_mapper.state.mapper211_ref().chr_bank_count as i32)
                            as u8 as u16,
                        nes,
                    );
                    i = i.wrapping_add(1);
                }
            }
            1 => {
                let mut i_0: u8 = 0_u8;
                while (i_0 as u32) < 4_u32 {
                    let b: u8 = (nes.nes_mapper.state.mapper211_ref().chr
                        [(i_0 as u32).wrapping_mul(2_u32) as usize]
                        as u32
                        & 0xfe_u32)
                        .wrapping_rem(nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32)
                        as u8;
                    nes_load_chrrom_1k((i_0 as u32).wrapping_mul(2_u32) as u8, b as u16, nes);
                    nes_load_chrrom_1k(
                        (i_0 as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                        (b as u32).wrapping_add(1_u32).wrapping_rem(
                            nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32,
                        ) as u8 as u16,
                        nes,
                    );
                    i_0 = i_0.wrapping_add(1);
                }
            }
            2 => {
                let mut i_1: u8 = 0_u8;
                while (i_1 as u32) < 4_u32 {
                    nes_load_chrrom_1k(
                        i_1,
                        (nes.nes_mapper.state.mapper211_ref().chr[0_usize] as u32)
                            .wrapping_mul(4_u32)
                            .wrapping_add(i_1 as u32)
                            .wrapping_rem(
                                nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32,
                            ) as u8 as u16,
                        nes,
                    );
                    nes_load_chrrom_1k(
                        (i_1 as u32).wrapping_add(4_u32) as u8,
                        (nes.nes_mapper.state.mapper211_ref().chr[4_usize] as u32)
                            .wrapping_mul(4_u32)
                            .wrapping_add(i_1 as u32)
                            .wrapping_rem(
                                nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32,
                            ) as u8 as u16,
                        nes,
                    );
                    i_1 = i_1.wrapping_add(1);
                }
            }
            _ => {
                let mut i_2: u8 = 0_u8;
                while (i_2 as u32) < 8_u32 {
                    nes_load_chrrom_1k(
                        i_2,
                        (nes.nes_mapper.state.mapper211_ref().chr[0_usize] as u32)
                            .wrapping_mul(8_u32)
                            .wrapping_add(i_2 as u32)
                            .wrapping_rem(
                                nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32,
                            ) as u8 as u16,
                        nes,
                    );
                    i_2 = i_2.wrapping_add(1);
                }
            }
        };
    }
}
static mut jy_mirror211: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf000_u32 {
            32768 => {
                nes.nes_mapper.state.mapper211().prg[(address as u32 & 0x3_u32) as usize] =
                    (data as u32 & 0x1f_u32) as u8;
                mapper211_update_prg(nes);
            }
            36864 => {
                nes.nes_mapper.state.mapper211().chr[(address as u32 & 0x7_u32) as usize] = data;
                mapper211_update_chr(nes);
            }
            40960 => match address as u32 & 0x3_u32 {
                0 => {
                    nes.nes_mapper.state.mapper211().irq_enable = (data as u32 & 0x1_u32) as u8;
                    if nes.nes_mapper.state.mapper211_ref().irq_enable != 0 {
                        nes.nes_mapper.state.mapper211().irq_counter =
                            nes.nes_mapper.state.mapper211().irq_latch;
                    } else {
                        nes.nes_cpu.irq_pending = 0_u8;
                    }
                }
                1 => {
                    nes.nes_mapper.state.mapper211().irq_latch = data;
                }
                3 => {
                    nes.nes_mapper.state.mapper211().irq_enable = 0_u8;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                2 | _ => {}
            },
            61440 => match address as u32 & 0x3_u32 {
                0 => {
                    nes.nes_mapper.state.mapper211().prg_mode = (data as u32 & 0x3_u32) as u8;
                    mapper211_update_prg(nes);
                }
                1 => {
                    nes.nes_mapper.state.mapper211().chr_mode = (data as u32 & 0x3_u32) as u8;
                    mapper211_update_chr(nes);
                }
                2 => {
                    nes.nes_mapper.state.mapper211().mirror = (data as u32 & 0x3_u32) as u8;
                    if nes.nes_rom.four_screen as i32 == 0_i32 {
                        let mirror_type =
                            jy_mirror211[nes.nes_mapper.state.mapper211_ref().mirror as usize];
                        nes_ppu_screen_mirrors(nes, mirror_type);
                    }
                }
                3 => {
                    nes.nes_mapper.state.mapper211().misc = data;
                }
                _ => {}
            },
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper211_ref().irq_enable == 0 {
            return;
        }
        if nes.nes_ppu.mask.show_background() as i32 == 0_i32
            && nes.nes_ppu.mask.show_sprites() as i32 == 0_i32
        {
            return;
        }
        if nes.nes_mapper.state.mapper211_ref().irq_counter as u32 == 0_u32 {
            nes.nes_mapper.state.mapper211().irq_counter =
                nes.nes_mapper.state.mapper211().irq_latch;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper211().irq_counter =
                nes.nes_mapper.state.mapper211().irq_counter.wrapping_sub(1);
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper211() = mapper211_t {
            prg: [0; 4],
            chr: [0; 8],
            prg_mode: 0,
            chr_mode: 0,
            mirror: 0,
            misc: 0,
            irq_enable: 0,
            irq_latch: 0,
            irq_counter: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
        };
        nes.nes_mapper.state.mapper211().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
        nes.nes_mapper.state.mapper211().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
        nes.nes_mapper.state.mapper211().prg[0_usize] = 0_u8;
        nes.nes_mapper.state.mapper211().prg[1_usize] = 1_u8;
        nes.nes_mapper.state.mapper211().prg[2_usize] =
            (if nes.nes_mapper.state.mapper211().prg_bank_count as u32 >= 2_u32 {
                (nes.nes_mapper.state.mapper211().prg_bank_count as u32).wrapping_sub(2_u32) as u8
                    as u32
            } else {
                0_u32
            }) as u8;
        nes.nes_mapper.state.mapper211().prg[3_usize] =
            (if nes.nes_mapper.state.mapper211().prg_bank_count as u32 >= 1_u32 {
                (nes.nes_mapper.state.mapper211().prg_bank_count as u32).wrapping_sub(1_u32) as u8
                    as u32
            } else {
                0_u32
            }) as u8;
        mapper211_update_prg(nes);
        if nes.nes_mapper.state.mapper211_ref().chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        } else {
            mapper211_update_chr(nes);
        };
    }
}
pub unsafe fn nes_mapper211_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M211Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M211Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M211Hsync);
    NES_OK
}
