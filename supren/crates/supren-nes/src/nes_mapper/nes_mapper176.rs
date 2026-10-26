/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_default::{nes_free, nes_malloc, nes_memset};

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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper176_t {
    pub mmc3_regs: [u8; 12],
    pub prg_banking_mode: u8,
    pub outer_chr_bank_size: u8,
    pub select_chr_ram: u8,
    pub mmc3_chr_mode: u8,
    pub cnrom_chr_mode: u8,
    pub prg_base_bits: u16,
    pub chr_base_bits: u8,
    pub extended_mmc3_mode: u8,
    pub wram_bank_select: u8,
    pub ram_in_first_chr_bank: u8,
    pub allow_single_screen_mirroring: u8,
    pub fk23_registers_enabled: u8,
    pub wram_config_enabled: u8,
    pub wram_enabled: u8,
    pub wram_write_protected: u8,
    pub invert_prg_a14: u8,
    pub invert_chr_a12: u8,
    pub current_register: u8,
    pub irq_reload_value: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub irq_delay_cycles: u16,
    pub mirroring_reg: u8,
    pub cnrom_chr_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub wram: *mut u8,
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const NES_OK: i32 = 0_i32;
pub const MAPPER176_WRAM_SIZE: u32 = 0x8000_u32;
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if !m.is_null() && !(*m).wram.is_null() {
        nes_free((*m).wram as *mut ());
        (*m).wram = ::core::ptr::null_mut::<u8>();
    }
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe fn mapper176_load_chr1k(
    mut nes: *mut nes,
    mut m: *mut mapper176_t,
    mut slot: u8,
    mut page: u16,
) {
    if (*m).wram_config_enabled != 0
        && (*m).ram_in_first_chr_bank != 0
        && page <= 7
        && !(*m).wram.is_null()
    {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize] =
            (*m).wram.add(usize::from(page) << 10);
        return;
    }
    if (*m).chr_bank_count != 0 {
        nes_load_chrrom_1k(nes, slot, page % (*m).chr_bank_count);
    }
}
unsafe fn mapper176_update_prg(mut nes: *mut nes) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    let swap: u8 = (if (*m).invert_prg_a14 != 0 {
        2_u32
    } else {
        0_u32
    }) as u8;
    let outer = (*m).prg_base_bits << 1;
    match (*m).prg_banking_mode {
        0..=2 => {
            if (*m).extended_mmc3_mode != 0 {
                nes_load_prgrom_8k(
                    nes,
                    (swap as u32) as u8,
                    u16::from((*m).mmc3_regs[6]) | outer,
                );
                nes_load_prgrom_8k(nes, 1_u8, u16::from((*m).mmc3_regs[7]) | outer);
                nes_load_prgrom_8k(
                    nes,
                    (2_u32 ^ swap as u32) as u8,
                    u16::from((*m).mmc3_regs[8]) | outer,
                );
                nes_load_prgrom_8k(nes, 3_u8, u16::from((*m).mmc3_regs[9]) | outer);
            } else {
                let inner_mask = 0x3f_u16 >> (*m).prg_banking_mode;
                let masked_outer = outer & !inner_mask;
                nes_load_prgrom_8k(
                    nes,
                    (swap as u32) as u8,
                    u16::from((*m).mmc3_regs[6]) & inner_mask | masked_outer,
                );
                nes_load_prgrom_8k(
                    nes,
                    1_u8,
                    u16::from((*m).mmc3_regs[7]) & inner_mask | masked_outer,
                );
                nes_load_prgrom_8k(
                    nes,
                    (2_u32 ^ swap as u32) as u8,
                    (0xfe_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                );
                nes_load_prgrom_8k(
                    nes,
                    3_u8,
                    (0xff_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                );
            }
        }
        3 => {
            nes_load_prgrom_16k(nes, 0_u8, (*m).prg_base_bits);
            nes_load_prgrom_16k(nes, 1_u8, (*m).prg_base_bits);
        }
        4 => {
            let page32 = ((*m).prg_base_bits & 0x0ffe) >> 1;
            nes_load_prgrom_32k(nes, 0_u8, page32);
        }
        _ => {}
    };
}
unsafe fn mapper176_update_chr(mut nes: *mut nes) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).mmc3_chr_mode as u32 == 0_u32 {
        let inner_mask: u16 = if (*m).cnrom_chr_mode != 0 {
            if (*m).outer_chr_bank_size != 0 {
                1_u16
            } else {
                3_u16
            }
        } else {
            0_u16
        };
        let base =
            (u16::from((*m).cnrom_chr_reg) & inner_mask | u16::from((*m).chr_base_bits)) << 3;
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            mapper176_load_chr1k(nes, m, i, base.wrapping_add(u16::from(i)));
            i = i.wrapping_add(1);
        }
        return;
    }
    let swap: u8 = (if (*m).invert_chr_a12 != 0 {
        4_u32
    } else {
        0_u32
    }) as u8;
    if (*m).extended_mmc3_mode != 0 {
        let outer = u16::from((*m).chr_base_bits) << 3;
        mapper176_load_chr1k(
            nes,
            m,
            (swap as u32) as u8,
            u16::from((*m).mmc3_regs[0]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (1_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[10]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (2_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[1]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (3_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[11]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (4_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[2]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (5_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[3]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (6_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[4]) | outer,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (7_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[5]) | outer,
        );
    } else {
        let inner_mask_0: u16 = if (*m).outer_chr_bank_size != 0 {
            0x7f_u16
        } else {
            0xff_u16
        };
        let outer_0 = (u16::from((*m).chr_base_bits) << 3) & !inner_mask_0;
        mapper176_load_chr1k(
            nes,
            m,
            (swap as u32) as u8,
            ((*m).mmc3_regs[0_usize] as u32 & 0xfe_u32 & inner_mask_0 as u32 | outer_0 as u32)
                as u16,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (1_u32 ^ swap as u32) as u8,
            (((*m).mmc3_regs[0_usize] as u32 | 0x1_u32) & inner_mask_0 as u32 | outer_0 as u32)
                as u16,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (2_u32 ^ swap as u32) as u8,
            ((*m).mmc3_regs[1_usize] as u32 & 0xfe_u32 & inner_mask_0 as u32 | outer_0 as u32)
                as u16,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (3_u32 ^ swap as u32) as u8,
            (((*m).mmc3_regs[1_usize] as u32 | 0x1_u32) & inner_mask_0 as u32 | outer_0 as u32)
                as u16,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (4_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[2]) & inner_mask_0 | outer_0,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (5_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[3]) & inner_mask_0 | outer_0,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (6_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[4]) & inner_mask_0 | outer_0,
        );
        mapper176_load_chr1k(
            nes,
            m,
            (7_u32 ^ swap as u32) as u8,
            u16::from((*m).mmc3_regs[5]) & inner_mask_0 | outer_0,
        );
    };
}
unsafe fn mapper176_update_mirroring(mut nes: *mut nes) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*nes).nes_rom.four_screen != 0 {
        return;
    }
    match (*m).mirroring_reg
        & (if (*m).allow_single_screen_mirroring != 0 {
            0x3
        } else {
            0x1_u8
        }) {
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
unsafe fn mapper176_update_state(mut nes: *mut nes) {
    mapper176_update_mirroring(nes);
    mapper176_update_prg(nes);
    mapper176_update_chr(nes);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    static mut init_values: [u8; 12] = [
        0_u8, 2_u8, 4_u8, 5_u8, 6_u8, 7_u8, 0_u8, 1_u8, 0xfe_u8, 0xff_u8, 0xff_u8, 0xff_u8,
    ];
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register =
            nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper176_t>() as u16);
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    nes_memset(
        m as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper176_t>() as usize,
    );
    let mut i: u8 = 0_u8;
    while (i as u32) < 12_u32 {
        (*m).mmc3_regs[i as usize] = init_values[i as usize];
        i = i.wrapping_add(1);
    }
    (*m).mmc3_chr_mode = 1_u8;
    if (*nes).nes_rom.prg_rom_size as u32 == 64_u32 && (*nes).nes_rom.chr_rom_size as u32 == 128_u32
    {
        (*m).prg_base_bits = 0x20_u16;
    }
    (*m).prg_bank_count = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    (*m).chr_bank_count = ((*nes).nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
    (*m).wram = nes_malloc(MAPPER176_WRAM_SIZE as i32) as *mut u8;
    if !(*m).wram.is_null() {
        nes_memset((*m).wram as *mut (), 0_i32, MAPPER176_WRAM_SIZE as usize);
    }
    if (*nes).nes_rom.chr_rom_size as u32 == 0_u32 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    mapper176_update_state(nes);
}
unsafe fn nes_mapper_apu(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).wram_config_enabled != 0 && (*m).fk23_registers_enabled == 0 {
        if !(*m).wram.is_null() {
            let bank: u8 = (((*m).wram_bank_select as u32).wrapping_add(1_u32) & 0x3_u32) as u8;
            *(*m).wram.offset(
                (bank as u32)
                    .wrapping_mul(8192_u32)
                    .wrapping_add(address as u32 & 0x1fff_u32) as isize,
            ) = data;
        }
        return;
    }
    if address as u32 & 0x5010_u32 != 0x5010_u32 {
        return;
    }
    match address as u32 & 0x3_u32 {
        0 => {
            (*m).prg_banking_mode = (data as u32 & 0x7_u32) as u8;
            (*m).outer_chr_bank_size = ((data as u32 & 0x10_u32) >> 4_i32) as u8;
            (*m).select_chr_ram = (data as u32 & 0x20_u32 != 0_u32) as u8;
            (*m).mmc3_chr_mode = (data as u32 & 0x40_u32 == 0_u32) as u8;
            (*m).prg_base_bits = ((*m).prg_base_bits & 0xfe7f)
                | (u16::from(data & 0x80) << 1)
                | (u16::from(data & 0x08) << 4);
        }
        1 => {
            (*m).prg_base_bits =
                ((*m).prg_base_bits as u32 & 0xff80_u32 | data as u32 & 0x7f_u32) as u16;
        }
        2 => {
            (*m).prg_base_bits = ((*m).prg_base_bits & 0xfdff) | (u16::from(data & 0x40) << 3);
            (*m).chr_base_bits = data;
            (*m).cnrom_chr_reg = 0_u8;
        }
        _ => {
            (*m).extended_mmc3_mode = (data as u32 & 0x2_u32 != 0_u32) as u8;
            (*m).cnrom_chr_mode = (data as u32 & 0x44_u32 != 0_u32) as u8;
        }
    }
    mapper176_update_state(nes);
}
unsafe fn nes_mapper_read_apu(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).wram_config_enabled != 0 && !(*m).wram.is_null() {
        let bank: u8 = (((*m).wram_bank_select as u32).wrapping_add(1_u32) & 0x3_u32) as u8;
        return *(*m).wram.offset(
            (bank as u32)
                .wrapping_mul(8192_u32)
                .wrapping_add(address as u32 & 0x1fff_u32) as isize,
        );
    }
    0_u8
}
unsafe fn mapper176_wram_bank(mut m: *mut mapper176_t) -> u8 {
    (if (*m).wram_config_enabled != 0 {
        (*m).wram_bank_select as u32 & 0x3_u32
    } else {
        0_u32
    }) as u8
}
unsafe fn nes_mapper_read_sram(mut nes: *mut nes, mut address: u16) -> u8 {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).wram_enabled == 0 || (*m).wram.is_null() {
        return 0_u8;
    }
    *(*m).wram.offset(
        (mapper176_wram_bank(m) as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add(address as u32 & 0x1fff_u32) as isize,
    )
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).wram_enabled == 0 || (*m).wram_write_protected != 0 || (*m).wram.is_null() {
        return;
    }
    *(*m).wram.offset(
        (mapper176_wram_bank(m) as u32)
            .wrapping_mul(8192_u32)
            .wrapping_add(address as u32 & 0x1fff_u32) as isize,
    ) = data;
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).cnrom_chr_mode != 0 && (address as u32 <= 0x9fff_u32 || address as u32 >= 0xc000_u32) {
        (*m).cnrom_chr_reg = (data as u32 & 0x3_u32) as u8;
        mapper176_update_chr(nes);
    }
    match address as u32 & 0xe001_u32 {
        32768 => {
            if (*nes).nes_rom.prg_rom_size as u32 == 1024_u32
                && (data as u32 == 0x46_u32 || data as u32 == 0x47_u32)
            {
                data = (data as u32 ^ 0x1_u32) as u8;
            }
            (*m).invert_prg_a14 = (data as u32 & 0x40_u32 != 0_u32) as u8;
            (*m).invert_chr_a12 = (data as u32 & 0x80_u32 != 0_u32) as u8;
            (*m).current_register = (data as u32 & 0xf_u32) as u8;
            mapper176_update_state(nes);
        }
        32769 => {
            let reg: u8 = ((*m).current_register as u32
                & (if (*m).extended_mmc3_mode != 0 {
                    0xf_u32
                } else {
                    0x7_u32
                })) as u8;
            if (reg as u32) < 12_u32 {
                (*m).mmc3_regs[reg as usize] = data;
                mapper176_update_state(nes);
            }
        }
        40960 => {
            (*m).mirroring_reg = (data as u32 & 0x3_u32) as u8;
            mapper176_update_state(nes);
        }
        40961 => {
            let mut value: u8 = data;
            if value as u32 & 0x20_u32 == 0_u32 {
                value = (value as u32 & 0xc0_u32) as u8;
            }
            (*m).wram_bank_select = (value as u32 & 0x3_u32) as u8;
            (*m).ram_in_first_chr_bank = (value as u32 & 0x4_u32 != 0_u32) as u8;
            (*m).allow_single_screen_mirroring = (value as u32 & 0x8_u32 != 0_u32) as u8;
            (*m).wram_config_enabled = (value as u32 & 0x20_u32 != 0_u32) as u8;
            (*m).fk23_registers_enabled = (value as u32 & 0x40_u32 != 0_u32) as u8;
            (*m).wram_write_protected = (value as u32 & 0x40_u32 != 0_u32) as u8;
            (*m).wram_enabled = (value as u32 & 0x80_u32 != 0_u32) as u8;
            mapper176_update_state(nes);
        }
        49152 => {
            (*m).irq_reload_value = data;
        }
        49153 => {
            (*m).irq_counter = 0_u8;
            (*m).irq_reload = 1_u8;
        }
        57344 => {
            (*m).irq_enabled = 0_u8;
            (*nes).nes_cpu.irq_pending = 0_u8;
        }
        57345 => {
            (*m).irq_enabled = 1_u8;
        }
        _ => {}
    };
}
unsafe fn nes_mapper_hsync(mut nes: *mut nes) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if !(*nes).nes_ppu.mask.show_background() && !(*nes).nes_ppu.mask.show_sprites() {
        return;
    }
    if (*m).irq_counter == 0 || (*m).irq_reload != 0 {
        (*m).irq_counter = (*m).irq_reload_value;
    } else {
        (*m).irq_counter = (*m).irq_counter.wrapping_sub(1);
    }
    if (*m).irq_counter == 0 && (*m).irq_enabled != 0 {
        (*m).irq_delay_cycles = 2_u16;
    }
    (*m).irq_reload = 0_u8;
}
unsafe fn nes_mapper_cpu_clock(mut nes: *mut nes, mut cycles: u16) {
    let mut m: *mut mapper176_t = (*nes).nes_mapper.mapper_register as *mut mapper176_t;
    if (*m).irq_delay_cycles as u32 == 0_u32 {
        return;
    }
    if (*m).irq_delay_cycles > cycles {
        (*m).irq_delay_cycles -= cycles;
        return;
    }
    (*m).irq_delay_cycles = 0_u16;
    nes_cpu_irq(nes);
}
unsafe fn nes_mapper_state_reapply(mut nes: *mut nes) {
    mapper176_update_state(nes);
}
pub unsafe fn nes_mapper176_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_apu = Some(nes_mapper_apu as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_apu = Some(nes_mapper_read_apu as unsafe fn(*mut nes, u16) -> u8)
        as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe fn(*mut nes, u16) -> u8)
            as Option<unsafe fn(*mut nes, u16) -> u8>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe fn(*mut nes, u16) -> ())
            as Option<unsafe fn(*mut nes, u16) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    NES_OK
}
