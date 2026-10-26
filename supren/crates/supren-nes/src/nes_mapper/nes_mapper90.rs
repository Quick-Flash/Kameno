/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_memset};

use crate::nes_mapper::nes_mapper_register_alloc;

use crate::nes_mapper::{
    nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
    nes_load_prgrom_8k,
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
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper90_invert_prg_bits(mut value: u8) -> u8 {
    ((value as u32 & 0x1_u32) << 6_i32 | (value as u32 & 0x7e_u32) >> 1_i32) as u8
}
unsafe fn mapper90_update_prg(mut nes: *mut nes) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    let ex_prg = (*r).ex_prg_mode << 6;
    let mut prg: [u8; 4] = [0; 4];
    let mut last: u8 = (if (*r).prg_mode as u32 & 0x4_u32 != 0 {
        (*r).prg[3_usize] as u32
    } else {
        0x3f_u32
    }) as u8;
    if (*r).prg_mode as u32 & 0x3_u32 == 0x3_u32 {
        prg[0_usize] = (mapper90_invert_prg_bits((*r).prg[0_usize]) as u32 & 0x3f_u32) as u8;
        prg[1_usize] = (mapper90_invert_prg_bits((*r).prg[1_usize]) as u32 & 0x3f_u32) as u8;
        prg[2_usize] = (mapper90_invert_prg_bits((*r).prg[2_usize]) as u32 & 0x3f_u32) as u8;
        prg[3_usize] = (mapper90_invert_prg_bits(last) as u32 & 0x3f_u32) as u8;
    } else {
        prg[0_usize] = (*r).prg[0_usize];
        prg[1_usize] = (*r).prg[1_usize];
        prg[2_usize] = (*r).prg[2_usize];
        prg[3_usize] = last;
    }
    match (*r).prg_mode as u32 & 0x3_u32 {
        0 => {
            nes_load_prgrom_32k(
                nes,
                0_u8,
                u16::from(prg[3] & 0x0f) | (u16::from((*r).ex_prg_mode) << 4),
            );
        }
        1 => {
            nes_load_prgrom_16k(
                nes,
                0_u8,
                u16::from(prg[1] & 0x1f) | (u16::from((*r).ex_prg_mode) << 5),
            );
            nes_load_prgrom_16k(
                nes,
                1_u8,
                u16::from(prg[3] & 0x1f) | (u16::from((*r).ex_prg_mode) << 5),
            );
        }
        2 | 3 => {
            nes_load_prgrom_8k(nes, 0, u16::from(prg[0]) | u16::from(ex_prg));
            nes_load_prgrom_8k(nes, 1, u16::from(prg[1]) | u16::from(ex_prg));
            nes_load_prgrom_8k(nes, 2, u16::from(prg[2]) | u16::from(ex_prg));
            nes_load_prgrom_8k(nes, 3, u16::from(prg[3]) | u16::from(ex_prg));
        }
        _ => {}
    };
}
unsafe fn mapper90_get_chr_reg(mut r: *mut mapper90_register_t, mut index: u8) -> u16 {
    if (*r).chr_mode >= 2 && (*r).mirror_chr != 0 {
        if index as u32 == 2_u32 {
            index = 0_u8;
        } else if index as u32 == 3_u32 {
            index = 1_u8;
        }
    }
    if (*r).chr_block_mode != 0 {
        match (*r).chr_mode as u32 & 0x3_u32 {
            0 => {
                return u16::from((*r).chr_low[index as usize] & 0x1f)
                    | (u16::from((*r).chr_block) << 5);
            }
            1 => {
                return u16::from((*r).chr_low[index as usize] & 0x3f)
                    | (u16::from((*r).chr_block) << 6);
            }
            2 => {
                return u16::from((*r).chr_low[index as usize] & 0x7f)
                    | (u16::from((*r).chr_block) << 7);
            }
            _ => {
                return u16::from((*r).chr_low[index as usize]) | (u16::from((*r).chr_block) << 8);
            }
        }
    }
    u16::from((*r).chr_low[index as usize]) | (u16::from((*r).chr_high[index as usize]) << 8)
}
unsafe fn mapper90_update_chr(mut nes: *mut nes) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
        return;
    }
    match (*r).chr_mode as u32 & 0x3_u32 {
        0 => {
            let bank = mapper90_get_chr_reg(r, 0) << 3;
            let mut i: u8 = 0_u8;
            while (i as u32) < 8_u32 {
                nes_load_chrrom_1k(nes, i, bank.wrapping_add(u16::from(i)));
                i = i.wrapping_add(1);
            }
        }
        1 => {
            let mut bank_0 = mapper90_get_chr_reg(r, 0) << 2;
            let mut i_0: u8 = 0_u8;
            while (i_0 as u32) < 4_u32 {
                nes_load_chrrom_1k(nes, i_0, bank_0.wrapping_add(u16::from(i_0)));
                i_0 = i_0.wrapping_add(1);
            }
            bank_0 = mapper90_get_chr_reg(r, 4) << 2;
            let mut i_1: u8 = 0_u8;
            while (i_1 as u32) < 4_u32 {
                nes_load_chrrom_1k(
                    nes,
                    (i_1 as u32).wrapping_add(4_u32) as u8,
                    bank_0.wrapping_add(u16::from(i_1)),
                );
                i_1 = i_1.wrapping_add(1);
            }
        }
        2 => {
            let mut i_2: u8 = 0_u8;
            while (i_2 as u32) < 4_u32 {
                let bank_1 = mapper90_get_chr_reg(r, i_2 * 2) << 1;
                nes_load_chrrom_1k(
                    nes,
                    (i_2 as u32).wrapping_mul(2_u32) as u8,
                    (bank_1 as u32).wrapping_add(0_u32) as u16,
                );
                nes_load_chrrom_1k(
                    nes,
                    (i_2 as u32).wrapping_mul(2_u32).wrapping_add(1_u32) as u8,
                    (bank_1 as u32).wrapping_add(1_u32) as u16,
                );
                i_2 = i_2.wrapping_add(1);
            }
        }
        _ => {
            let mut i_3: u8 = 0_u8;
            while (i_3 as u32) < 8_u32 {
                nes_load_chrrom_1k(nes, i_3, mapper90_get_chr_reg(r, i_3));
                i_3 = i_3.wrapping_add(1);
            }
        }
    };
}
static mut jy_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    match address as u32 & 0xf007_u32 {
        32768..=32775 => {
            (*r).prg[(address as u32 & 0x3_u32) as usize] = (data as u32 & 0x7f_u32) as u8;
            mapper90_update_prg(nes);
        }
        36864..=36871 => {
            (*r).chr_low[(address as u32 & 0x7_u32) as usize] = data;
            mapper90_update_chr(nes);
        }
        40960..=40967 => {
            (*r).chr_high[(address as u32 & 0x7_u32) as usize] = data;
            mapper90_update_chr(nes);
        }
        49152 => {
            if data as u32 & 0x1_u32 != 0 {
                (*r).irq_enable = 1_u8;
            } else {
                (*r).irq_enable = 0_u8;
                (*nes).nes_cpu.irq_pending = 0_u8;
            }
        }
        49153 => {
            (*r).irq_direction = (data >> 6) & 0x3;
            (*r).irq_small_prescaler = (if data as u32 & 0x4_u32 != 0 {
                1_u32
            } else {
                0_u32
            }) as u8;
            (*r).irq_source = (data as u32 & 0x3_u32) as u8;
        }
        49154 => {
            (*r).irq_enable = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        49155 => {
            (*r).irq_enable = 1_u8;
        }
        49156 => {
            (*r).irq_prescaler = data ^ (*r).irq_xor;
        }
        49157 => {
            (*r).irq_counter = data ^ (*r).irq_xor;
        }
        49158 => {
            (*r).irq_xor = data;
        }
        53248 | 53252 => {
            (*r).prg_mode = (data as u32 & 0x7_u32) as u8;
            (*r).chr_mode = (data >> 3) & 0x3;
            mapper90_update_prg(nes);
            mapper90_update_chr(nes);
        }
        53249 | 53253 => {
            (*r).mirror = (data as u32 & 0x3_u32) as u8;
            if (*nes).nes_rom.four_screen == 0 {
                nes_ppu_screen_mirrors(nes, jy_mirror_table[(*r).mirror as usize]);
            }
        }
        53251 | 53255 => {
            (*r).mirror_chr = (if data as u32 & 0x80_u32 != 0 {
                1_u32
            } else {
                0_u32
            }) as u8;
            (*r).chr_block_mode = (if data as u32 & 0x20_u32 != 0 {
                0_u32
            } else {
                1_u32
            }) as u8;
            (*r).chr_block = (data as u32 & 0x1_u32 | (data as u32 & 0x18_u32) >> 2_u32) as u8;
            (*r).ex_prg_mode = (data >> 1) & 0x3;
            mapper90_update_prg(nes);
            mapper90_update_chr(nes);
        }
        _ => {}
    }
    if (*r).irq_source == MAPPER90_IRQ_CPU_WRITE as u8 {
        mapper90_clock_irq(nes);
    }
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    match address as u32 & 0xf803_u32 {
        20480 => return 0_u8,
        22528 => {
            return (*r).multiply_value1.wrapping_mul((*r).multiply_value2);
        }
        22529 => {
            return (u16::from((*r).multiply_value1) * u16::from((*r).multiply_value2) >> 8) as u8;
        }
        22531 => return (*r).reg_ram_value,
        _ => 0_u8,
    }
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    match address as u32 & 0xf803_u32 {
        22528 => {
            (*r).multiply_value1 = data;
        }
        22529 => {
            (*r).multiply_value2 = data;
        }
        22531 => {
            (*r).reg_ram_value = data;
        }
        _ => {}
    };
}
unsafe fn mapper90_clock_irq(mut nes: *mut nes) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    let mask: u8 = if (*r).irq_small_prescaler != 0 {
        0x7_u8
    } else {
        0xff_u8
    };
    let mut prescaler = (*r).irq_prescaler & mask;
    let mut clock_irq: u8 = 0_u8;
    if (*r).irq_direction as u32 == 0x1_u32 {
        prescaler = prescaler.wrapping_add(1);
        if prescaler & mask == 0 {
            clock_irq = 1_u8;
        }
    } else if (*r).irq_direction as u32 == 0x2_u32 {
        prescaler = prescaler.wrapping_sub(1);
        if prescaler as u32 == 0_u32 {
            clock_irq = 1_u8;
        }
    }
    (*r).irq_prescaler = ((*r).irq_prescaler & !mask) | (prescaler & mask);
    if clock_irq == 0 {
        return;
    }
    if (*r).irq_direction as u32 == 0x1_u32 {
        (*r).irq_counter = (*r).irq_counter.wrapping_add(1);
        if (*r).irq_counter == 0 && (*r).irq_enable != 0 {
            nes_cpu_irq(nes);
        }
    } else if (*r).irq_direction as u32 == 0x2_u32 {
        (*r).irq_counter = (*r).irq_counter.wrapping_sub(1);
        if (*r).irq_counter == 0xff && (*r).irq_enable != 0 {
            nes_cpu_irq(nes);
        }
    }
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    if (*r).irq_source != MAPPER90_IRQ_CPU_CLOCK as u8 {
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
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*r).irq_source == MAPPER90_IRQ_PPU_A12 as u8 {
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            mapper90_clock_irq(nes);
            i = i.wrapping_add(1);
        }
    } else if (*r).irq_source == MAPPER90_IRQ_PPU_READ as u8 {
        let mut i_0: u8 = 0_u8;
        while (i_0 as u32) < 170_u32 {
            mapper90_clock_irq(nes);
            i_0 = i_0.wrapping_add(1);
        }
    }
}
unsafe fn mapper90_init_mirroring(mut nes: *mut nes) {
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    }
}
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper90_register_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper90_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper90_register_t;
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper90_register_t>() as usize,
    );
    (*r).chr_block_mode = 0_u8;
    mapper90_update_prg(nes);
    mapper90_update_chr(nes);
    mapper90_init_mirroring(nes);
}
pub unsafe fn nes_mapper90_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
