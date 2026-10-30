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
pub const MAPPER90_IRQ_CPU_WRITE: u32 = 3;
pub const MAPPER90_IRQ_PPU_READ: u32 = 2;
pub const MAPPER90_IRQ_PPU_A12: u32 = 1;
pub const MAPPER90_IRQ_CPU_CLOCK: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper90_register_t {
    pub prg: [u8; 4],
    pub chr_low: [u8; 8],
    pub chr_high: [u8; 8],
    pub prg_mode: u8,
    pub ex_prg_mode: u8,
    pub chr_mode: u8,
    pub chr_block_mode: u8,
    pub chr_block: u8,
    pub mirror_chr: u8,
    pub mirror: u8,
    pub irq_enable: u8,
    pub irq_source: u8,
    pub irq_direction: u8,
    pub irq_small_prescaler: u8,
    pub irq_prescaler: u8,
    pub irq_counter: u8,
    pub irq_xor: u8,
    pub multiply_value1: u8,
    pub multiply_value2: u8,
    pub reg_ram_value: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper90_invert_prg_bits(value: u8) -> u8 {
    ((value as u32 & 0x1_u32) << 6_i32 | (value as u32 & 0x7e_u32) >> 1_i32) as u8
}
unsafe fn mapper90_update_prg(nes: &mut nes) {
    unsafe {
        let ex_prg = nes.nes_mapper.state.mapper90_ref().ex_prg_mode << 6;
        let mut prg: [u8; 4] = [0; 4];
        let last: u8 = (if nes.nes_mapper.state.mapper90_ref().prg_mode as u32 & 0x4_u32 != 0 {
            nes.nes_mapper.state.mapper90_ref().prg[3_usize] as u32
        } else {
            0x3f_u32
        }) as u8;
        if nes.nes_mapper.state.mapper90_ref().prg_mode as u32 & 0x3_u32 == 0x3_u32 {
            prg[0_usize] =
                (mapper90_invert_prg_bits(nes.nes_mapper.state.mapper90_ref().prg[0_usize]) as u32
                    & 0x3f_u32) as u8;
            prg[1_usize] =
                (mapper90_invert_prg_bits(nes.nes_mapper.state.mapper90_ref().prg[1_usize]) as u32
                    & 0x3f_u32) as u8;
            prg[2_usize] =
                (mapper90_invert_prg_bits(nes.nes_mapper.state.mapper90_ref().prg[2_usize]) as u32
                    & 0x3f_u32) as u8;
            prg[3_usize] = (mapper90_invert_prg_bits(last) as u32 & 0x3f_u32) as u8;
        } else {
            prg[0_usize] = nes.nes_mapper.state.mapper90_ref().prg[0_usize];
            prg[1_usize] = nes.nes_mapper.state.mapper90_ref().prg[1_usize];
            prg[2_usize] = nes.nes_mapper.state.mapper90_ref().prg[2_usize];
            prg[3_usize] = last;
        }
        match nes.nes_mapper.state.mapper90_ref().prg_mode as u32 & 0x3_u32 {
            0 => {
                nes_load_prgrom_32k(
                    0_u8,
                    u16::from(prg[3] & 0x0f)
                        | (u16::from(nes.nes_mapper.state.mapper90_ref().ex_prg_mode) << 4),
                    nes,
                );
            }
            1 => {
                nes_load_prgrom_16k(
                    0_u8,
                    u16::from(prg[1] & 0x1f)
                        | (u16::from(nes.nes_mapper.state.mapper90_ref().ex_prg_mode) << 5),
                    nes,
                );
                nes_load_prgrom_16k(
                    1_u8,
                    u16::from(prg[3] & 0x1f)
                        | (u16::from(nes.nes_mapper.state.mapper90_ref().ex_prg_mode) << 5),
                    nes,
                );
            }
            2 | 3 => {
                nes_load_prgrom_8k(0, u16::from(prg[0]) | u16::from(ex_prg), nes);
                nes_load_prgrom_8k(1, u16::from(prg[1]) | u16::from(ex_prg), nes);
                nes_load_prgrom_8k(2, u16::from(prg[2]) | u16::from(ex_prg), nes);
                nes_load_prgrom_8k(3, u16::from(prg[3]) | u16::from(ex_prg), nes);
            }
            _ => {}
        };
    }
}
fn mapper90_get_chr_reg(r: &mapper90_register_t, mut index: u8) -> u16 {
    if r.chr_mode >= 2 && r.mirror_chr != 0 {
        if index as u32 == 2_u32 {
            index = 0_u8;
        } else if index as u32 == 3_u32 {
            index = 1_u8;
        }
    }
    if r.chr_block_mode != 0 {
        match r.chr_mode as u32 & 0x3_u32 {
            0 => {
                return u16::from(r.chr_low[index as usize] & 0x1f) | (u16::from(r.chr_block) << 5);
            }
            1 => {
                return u16::from(r.chr_low[index as usize] & 0x3f) | (u16::from(r.chr_block) << 6);
            }
            2 => {
                return u16::from(r.chr_low[index as usize] & 0x7f) | (u16::from(r.chr_block) << 7);
            }
            _ => {
                return u16::from(r.chr_low[index as usize]) | (u16::from(r.chr_block) << 8);
            }
        }
    }
    u16::from(r.chr_low[index as usize]) | (u16::from(r.chr_high[index as usize]) << 8)
}
unsafe fn mapper90_update_chr(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
            return;
        }
        match nes.nes_mapper.state.mapper90_ref().chr_mode as u32 & 0x3_u32 {
            0 => {
                let bank = mapper90_get_chr_reg(nes.nes_mapper.state.mapper90_ref(), 0) << 3;
                let mut i: u8 = 0_u8;
                while (i as u32) < 8_u32 {
                    nes_load_chrrom_1k(i, bank.wrapping_add(u16::from(i)), nes);
                    i = i.wrapping_add(1);
                }
            }
            1 => {
                let mut bank_0 = mapper90_get_chr_reg(nes.nes_mapper.state.mapper90_ref(), 0) << 2;
                let mut i_0: u8 = 0_u8;
                while (i_0 as u32) < 4_u32 {
                    nes_load_chrrom_1k(i_0, bank_0.wrapping_add(u16::from(i_0)), nes);
                    i_0 = i_0.wrapping_add(1);
                }
                bank_0 = mapper90_get_chr_reg(nes.nes_mapper.state.mapper90_ref(), 4) << 2;
                let mut i_1: u8 = 0_u8;
                while (i_1 as u32) < 4_u32 {
                    nes_load_chrrom_1k(
                        (i_1 as u32).wrapping_add(4_u32) as u8,
                        bank_0.wrapping_add(u16::from(i_1)),
                        nes,
                    );
                    i_1 = i_1.wrapping_add(1);
                }
            }
            2 => {
                let mut i_2: u8 = 0_u8;
                while (i_2 as u32) < 4_u32 {
                    let bank_1 =
                        mapper90_get_chr_reg(nes.nes_mapper.state.mapper90_ref(), i_2 * 2) << 1;
                    nes_load_chrrom_1k(
                        (i_2 as u32).wrapping_mul(2_u32) as u8,
                        (bank_1 as u32).wrapping_add(0_u32) as u16,
                        nes,
                    );
                    nes_load_chrrom_1k(
                        (i_2 as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                        (bank_1 as u32).wrapping_add(1_u32) as u16,
                        nes,
                    );
                    i_2 = i_2.wrapping_add(1);
                }
            }
            _ => {
                let mut i_3: u8 = 0_u8;
                while (i_3 as u32) < 8_u32 {
                    nes_load_chrrom_1k(
                        i_3,
                        mapper90_get_chr_reg(nes.nes_mapper.state.mapper90_ref(), i_3),
                        nes,
                    );
                    i_3 = i_3.wrapping_add(1);
                }
            }
        };
    }
}
static mut jy_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf007_u32 {
            32768..=32775 => {
                nes.nes_mapper.state.mapper90().prg[(address as u32 & 0x3_u32) as usize] =
                    (data as u32 & 0x7f_u32) as u8;
                mapper90_update_prg(nes);
            }
            36864..=36871 => {
                nes.nes_mapper.state.mapper90().chr_low[(address as u32 & 0x7_u32) as usize] = data;
                mapper90_update_chr(nes);
            }
            40960..=40967 => {
                nes.nes_mapper.state.mapper90().chr_high[(address as u32 & 0x7_u32) as usize] =
                    data;
                mapper90_update_chr(nes);
            }
            49152 => {
                if data as u32 & 0x1_u32 != 0 {
                    nes.nes_mapper.state.mapper90().irq_enable = 1_u8;
                } else {
                    nes.nes_mapper.state.mapper90().irq_enable = 0_u8;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
            }
            49153 => {
                nes.nes_mapper.state.mapper90().irq_direction = (data >> 6) & 0x3;
                nes.nes_mapper.state.mapper90().irq_small_prescaler = (if data as u32 & 0x4_u32 != 0
                {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                nes.nes_mapper.state.mapper90().irq_source = (data as u32 & 0x3_u32) as u8;
            }
            49154 => {
                nes.nes_mapper.state.mapper90().irq_enable = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            49155 => {
                nes.nes_mapper.state.mapper90().irq_enable = 1_u8;
            }
            49156 => {
                nes.nes_mapper.state.mapper90().irq_prescaler =
                    data ^ nes.nes_mapper.state.mapper90().irq_xor;
            }
            49157 => {
                nes.nes_mapper.state.mapper90().irq_counter =
                    data ^ nes.nes_mapper.state.mapper90().irq_xor;
            }
            49158 => {
                nes.nes_mapper.state.mapper90().irq_xor = data;
            }
            53248 | 53252 => {
                nes.nes_mapper.state.mapper90().prg_mode = (data as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper90().chr_mode = (data >> 3) & 0x3;
                mapper90_update_prg(nes);
                mapper90_update_chr(nes);
            }
            53249 | 53253 => {
                nes.nes_mapper.state.mapper90().mirror = (data as u32 & 0x3_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        jy_mirror_table[nes.nes_mapper.state.mapper90_ref().mirror as usize],
                    );
                }
            }
            53251 | 53255 => {
                nes.nes_mapper.state.mapper90().mirror_chr = (if data as u32 & 0x80_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                nes.nes_mapper.state.mapper90().chr_block_mode = (if data as u32 & 0x20_u32 != 0 {
                    0_u32
                } else {
                    1_u32
                }) as u8;
                nes.nes_mapper.state.mapper90().chr_block =
                    (data as u32 & 0x1_u32 | (data as u32 & 0x18_u32) >> 2_u32) as u8;
                nes.nes_mapper.state.mapper90().ex_prg_mode = (data >> 1) & 0x3;
                mapper90_update_prg(nes);
                mapper90_update_chr(nes);
            }
            _ => {}
        }
        if nes.nes_mapper.state.mapper90_ref().irq_source == MAPPER90_IRQ_CPU_WRITE as u8 {
            mapper90_clock_irq(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        match address as u32 & 0xf803_u32 {
            20480 => 0_u8,
            22528 => nes
                .nes_mapper
                .state
                .mapper90_ref()
                .multiply_value1
                .wrapping_mul(nes.nes_mapper.state.mapper90_ref().multiply_value2),
            22529 => {
                (u16::from(nes.nes_mapper.state.mapper90_ref().multiply_value1)
                    * u16::from(nes.nes_mapper.state.mapper90_ref().multiply_value2)
                    >> 8) as u8
            }
            22531 => nes.nes_mapper.state.mapper90_ref().reg_ram_value,
            _ => 0_u8,
        }
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xf803_u32 {
            22528 => {
                nes.nes_mapper.state.mapper90().multiply_value1 = data;
            }
            22529 => {
                nes.nes_mapper.state.mapper90().multiply_value2 = data;
            }
            22531 => {
                nes.nes_mapper.state.mapper90().reg_ram_value = data;
            }
            _ => {}
        };
    }
}
unsafe fn mapper90_clock_irq(nes: &mut nes) {
    unsafe {
        let mask: u8 = if nes.nes_mapper.state.mapper90_ref().irq_small_prescaler != 0 {
            0x7_u8
        } else {
            0xff_u8
        };
        let mut prescaler = nes.nes_mapper.state.mapper90_ref().irq_prescaler & mask;
        let mut clock_irq: u8 = 0_u8;
        if nes.nes_mapper.state.mapper90_ref().irq_direction as u32 == 0x1_u32 {
            prescaler = prescaler.wrapping_add(1);
            if prescaler & mask == 0 {
                clock_irq = 1_u8;
            }
        } else if nes.nes_mapper.state.mapper90_ref().irq_direction as u32 == 0x2_u32 {
            prescaler = prescaler.wrapping_sub(1);
            if prescaler as u32 == 0_u32 {
                clock_irq = 1_u8;
            }
        }
        nes.nes_mapper.state.mapper90().irq_prescaler =
            (nes.nes_mapper.state.mapper90().irq_prescaler & !mask) | (prescaler & mask);
        if clock_irq == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper90_ref().irq_direction as u32 == 0x1_u32 {
            nes.nes_mapper.state.mapper90().irq_counter =
                nes.nes_mapper.state.mapper90().irq_counter.wrapping_add(1);
            if nes.nes_mapper.state.mapper90_ref().irq_counter == 0
                && nes.nes_mapper.state.mapper90_ref().irq_enable != 0
            {
                nes_cpu_irq(nes);
            }
        } else if nes.nes_mapper.state.mapper90_ref().irq_direction as u32 == 0x2_u32 {
            nes.nes_mapper.state.mapper90().irq_counter =
                nes.nes_mapper.state.mapper90().irq_counter.wrapping_sub(1);
            if nes.nes_mapper.state.mapper90_ref().irq_counter == 0xff
                && nes.nes_mapper.state.mapper90_ref().irq_enable != 0
            {
                nes_cpu_irq(nes);
            }
        }
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, mut cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper90_ref().irq_source != MAPPER90_IRQ_CPU_CLOCK as u8 {
            return;
        }
        loop {
            let fresh0 = cycles;
            cycles = cycles.wrapping_sub(1);
            if !(fresh0 != 0) {
                break;
            }
            mapper90_clock_irq(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper90_ref().irq_source == MAPPER90_IRQ_PPU_A12 as u8 {
            let mut i: u8 = 0_u8;
            while (i as u32) < 8_u32 {
                mapper90_clock_irq(nes);
                i = i.wrapping_add(1);
            }
        } else if nes.nes_mapper.state.mapper90_ref().irq_source == MAPPER90_IRQ_PPU_READ as u8 {
            let mut i_0: u8 = 0_u8;
            while (i_0 as u32) < 170_u32 {
                mapper90_clock_irq(nes);
                i_0 = i_0.wrapping_add(1);
            }
        }
    }
}
unsafe fn mapper90_init_mirroring(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper90() = mapper90_register_t {
            prg: [0; 4],
            chr_low: [0; 8],
            chr_high: [0; 8],
            prg_mode: 0,
            ex_prg_mode: 0,
            chr_mode: 0,
            chr_block_mode: 0,
            chr_block: 0,
            mirror_chr: 0,
            mirror: 0,
            irq_enable: 0,
            irq_source: 0,
            irq_direction: 0,
            irq_small_prescaler: 0,
            irq_prescaler: 0,
            irq_counter: 0,
            irq_xor: 0,
            multiply_value1: 0,
            multiply_value2: 0,
            reg_ram_value: 0,
        };
        mapper90_update_prg(nes);
        mapper90_update_chr(nes);
        mapper90_init_mirroring(nes);
    }
}
pub unsafe fn nes_mapper90_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M90Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M90Write);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M90ReadApu);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M90Apu);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M90CpuClock);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M90Hsync);
    NES_OK
}
