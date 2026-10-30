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
    pub wram: [u8; MAPPER176_WRAM_SIZE as usize],
}

impl mapper176_t {
    pub fn reset(&mut self) {
        // SAFETY: every field is an integer or integer array; byte zero is a
        // valid register value and this type owns no resources.
        unsafe { core::ptr::write_bytes(self, 0, 1) };
    }
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER176_WRAM_SIZE: u32 = 0x8000_u32;
unsafe fn mapper176_load_chr1k(nes: &mut nes, slot: u8, page: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().wram_config_enabled != 0
            && nes.nes_mapper.state.mapper176_ref().ram_in_first_chr_bank != 0
            && page <= 7
        {
            nes.chr_offsets[slot as usize] = u32::from(page) << 10;
            nes.nes_ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
            return;
        }
        if nes.nes_mapper.state.mapper176_ref().chr_bank_count != 0 {
            nes_load_chrrom_1k(
                slot,
                page % nes.nes_mapper.state.mapper176_ref().chr_bank_count,
                nes,
            );
        }
    }
}
unsafe fn mapper176_update_prg(nes: &mut nes) {
    unsafe {
        let swap: u8 = (if nes.nes_mapper.state.mapper176_ref().invert_prg_a14 != 0 {
            2_u32
        } else {
            0_u32
        }) as u8;
        let outer = nes.nes_mapper.state.mapper176_ref().prg_base_bits << 1;
        match nes.nes_mapper.state.mapper176_ref().prg_banking_mode {
            0..=2 => {
                if nes.nes_mapper.state.mapper176_ref().extended_mmc3_mode != 0 {
                    nes_load_prgrom_8k(
                        (swap as u32) as u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[6]) | outer,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        1_u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[7]) | outer,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        (2_u32 ^ swap as u32) as u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[8]) | outer,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        3_u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[9]) | outer,
                        nes,
                    );
                } else {
                    let inner_mask =
                        0x3f_u16 >> nes.nes_mapper.state.mapper176_ref().prg_banking_mode;
                    let masked_outer = outer & !inner_mask;
                    nes_load_prgrom_8k(
                        (swap as u32) as u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[6]) & inner_mask
                            | masked_outer,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        1_u8,
                        u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[7]) & inner_mask
                            | masked_outer,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        (2_u32 ^ swap as u32) as u8,
                        (0xfe_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                        nes,
                    );
                    nes_load_prgrom_8k(
                        3_u8,
                        (0xff_u32 & inner_mask as u32 | masked_outer as u32) as u16,
                        nes,
                    );
                }
            }
            3 => {
                nes_load_prgrom_16k(
                    0_u8,
                    nes.nes_mapper.state.mapper176_ref().prg_base_bits,
                    nes,
                );
                nes_load_prgrom_16k(
                    1_u8,
                    nes.nes_mapper.state.mapper176_ref().prg_base_bits,
                    nes,
                );
            }
            4 => {
                let page32 = (nes.nes_mapper.state.mapper176_ref().prg_base_bits & 0x0ffe) >> 1;
                nes_load_prgrom_32k(0_u8, page32, nes);
            }
            _ => {}
        };
    }
}
unsafe fn mapper176_update_chr(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().mmc3_chr_mode as u32 == 0_u32 {
            let inner_mask: u16 = if nes.nes_mapper.state.mapper176_ref().cnrom_chr_mode != 0 {
                if nes.nes_mapper.state.mapper176_ref().outer_chr_bank_size != 0 {
                    1_u16
                } else {
                    3_u16
                }
            } else {
                0_u16
            };
            let base = (u16::from(nes.nes_mapper.state.mapper176_ref().cnrom_chr_reg) & inner_mask
                | u16::from(nes.nes_mapper.state.mapper176_ref().chr_base_bits))
                << 3;
            let mut i: u8 = 0_u8;
            while (i as u32) < 8_u32 {
                mapper176_load_chr1k(nes, i, base.wrapping_add(u16::from(i)));
                i = i.wrapping_add(1);
            }
            return;
        }
        let swap: u8 = (if nes.nes_mapper.state.mapper176_ref().invert_chr_a12 != 0 {
            4_u32
        } else {
            0_u32
        }) as u8;
        if nes.nes_mapper.state.mapper176_ref().extended_mmc3_mode != 0 {
            let outer = u16::from(nes.nes_mapper.state.mapper176_ref().chr_base_bits) << 3;
            mapper176_load_chr1k(
                nes,
                (swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[0]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (1_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[10]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (2_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[1]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (3_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[11]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (4_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[2]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (5_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[3]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (6_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[4]) | outer,
            );
            mapper176_load_chr1k(
                nes,
                (7_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[5]) | outer,
            );
        } else {
            let inner_mask_0: u16 = if nes.nes_mapper.state.mapper176_ref().outer_chr_bank_size != 0
            {
                0x7f_u16
            } else {
                0xff_u16
            };
            let outer_0 = (u16::from(nes.nes_mapper.state.mapper176_ref().chr_base_bits) << 3)
                & !inner_mask_0;
            mapper176_load_chr1k(
                nes,
                (swap as u32) as u8,
                (nes.nes_mapper.state.mapper176_ref().mmc3_regs[0_usize] as u32
                    & 0xfe_u32
                    & inner_mask_0 as u32
                    | outer_0 as u32) as u16,
            );
            mapper176_load_chr1k(
                nes,
                (1_u32 ^ swap as u32) as u8,
                ((nes.nes_mapper.state.mapper176_ref().mmc3_regs[0_usize] as u32 | 0x1_u32)
                    & inner_mask_0 as u32
                    | outer_0 as u32) as u16,
            );
            mapper176_load_chr1k(
                nes,
                (2_u32 ^ swap as u32) as u8,
                (nes.nes_mapper.state.mapper176_ref().mmc3_regs[1_usize] as u32
                    & 0xfe_u32
                    & inner_mask_0 as u32
                    | outer_0 as u32) as u16,
            );
            mapper176_load_chr1k(
                nes,
                (3_u32 ^ swap as u32) as u8,
                ((nes.nes_mapper.state.mapper176_ref().mmc3_regs[1_usize] as u32 | 0x1_u32)
                    & inner_mask_0 as u32
                    | outer_0 as u32) as u16,
            );
            mapper176_load_chr1k(
                nes,
                (4_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[2]) & inner_mask_0
                    | outer_0,
            );
            mapper176_load_chr1k(
                nes,
                (5_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[3]) & inner_mask_0
                    | outer_0,
            );
            mapper176_load_chr1k(
                nes,
                (6_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[4]) & inner_mask_0
                    | outer_0,
            );
            mapper176_load_chr1k(
                nes,
                (7_u32 ^ swap as u32) as u8,
                u16::from(nes.nes_mapper.state.mapper176_ref().mmc3_regs[5]) & inner_mask_0
                    | outer_0,
            );
        };
    }
}
unsafe fn mapper176_update_mirroring(nes: &mut nes) {
    unsafe {
        if nes.nes_rom.four_screen != 0 {
            return;
        }
        match nes.nes_mapper.state.mapper176_ref().mirroring_reg
            & (if nes
                .nes_mapper
                .state
                .mapper176_ref()
                .allow_single_screen_mirroring
                != 0
            {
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
}
unsafe fn mapper176_update_state(nes: &mut nes) {
    unsafe {
        mapper176_update_mirroring(nes);
        mapper176_update_prg(nes);
        mapper176_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        static mut init_values: [u8; 12] = [
            0_u8, 2_u8, 4_u8, 5_u8, 6_u8, 7_u8, 0_u8, 1_u8, 0xfe_u8, 0xff_u8, 0xff_u8, 0xff_u8,
        ];
        let mapper176 = nes.nes_mapper.state.mapper176();
        mapper176.reset();
        let mut i: u8 = 0_u8;
        while (i as u32) < 12_u32 {
            nes.nes_mapper.state.mapper176().mmc3_regs[i as usize] = init_values[i as usize];
            i = i.wrapping_add(1);
        }
        nes.nes_mapper.state.mapper176().mmc3_chr_mode = 1_u8;
        if nes.nes_rom.prg_rom_size as u32 == 64_u32 && nes.nes_rom.chr_rom_size as u32 == 128_u32 {
            nes.nes_mapper.state.mapper176().prg_base_bits = 0x20_u16;
        }
        nes.nes_mapper.state.mapper176().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes.nes_mapper.state.mapper176().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        nes.nes_mapper.state.mapper176().wram = [0; MAPPER176_WRAM_SIZE as usize];
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper176_update_state(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().wram_config_enabled != 0
            && nes.nes_mapper.state.mapper176_ref().fk23_registers_enabled == 0
        {
            {
                let bank: u8 = ((nes.nes_mapper.state.mapper176_ref().wram_bank_select as u32)
                    .wrapping_add(1_u32)
                    & 0x3_u32) as u8;
                nes.nes_mapper.state.mapper176().wram
                    [(usize::from(bank) << 13) | usize::from(address & 0x1fff)] = data;
            }
            return;
        }
        if address as u32 & 0x5010_u32 != 0x5010_u32 {
            return;
        }
        match address as u32 & 0x3_u32 {
            0 => {
                nes.nes_mapper.state.mapper176().prg_banking_mode = (data as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper176().outer_chr_bank_size =
                    ((data as u32 & 0x10_u32) >> 4_i32) as u8;
                nes.nes_mapper.state.mapper176().select_chr_ram =
                    (data as u32 & 0x20_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().mmc3_chr_mode =
                    (data as u32 & 0x40_u32 == 0_u32) as u8;
                nes.nes_mapper.state.mapper176().prg_base_bits =
                    (nes.nes_mapper.state.mapper176().prg_base_bits & 0xfe7f)
                        | (u16::from(data & 0x80) << 1)
                        | (u16::from(data & 0x08) << 4);
            }
            1 => {
                nes.nes_mapper.state.mapper176().prg_base_bits =
                    (nes.nes_mapper.state.mapper176().prg_base_bits as u32 & 0xff80_u32
                        | data as u32 & 0x7f_u32) as u16;
            }
            2 => {
                nes.nes_mapper.state.mapper176().prg_base_bits =
                    (nes.nes_mapper.state.mapper176().prg_base_bits & 0xfdff)
                        | (u16::from(data & 0x40) << 3);
                nes.nes_mapper.state.mapper176().chr_base_bits = data;
                nes.nes_mapper.state.mapper176().cnrom_chr_reg = 0_u8;
            }
            _ => {
                nes.nes_mapper.state.mapper176().extended_mmc3_mode =
                    (data as u32 & 0x2_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().cnrom_chr_mode =
                    (data as u32 & 0x44_u32 != 0_u32) as u8;
            }
        }
        mapper176_update_state(nes);
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().wram_config_enabled != 0 {
            let bank: u8 = ((nes.nes_mapper.state.mapper176_ref().wram_bank_select as u32)
                .wrapping_add(1_u32)
                & 0x3_u32) as u8;
            return nes.nes_mapper.state.mapper176_ref().wram
                [(usize::from(bank) << 13) | usize::from(address & 0x1fff)];
        }
        0_u8
    }
}
fn mapper176_wram_bank(wram_config_enabled: u8, wram_bank_select: u8) -> u8 {
    if wram_config_enabled != 0 {
        wram_bank_select & 0x3
    } else {
        0
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().wram_enabled == 0 {
            return 0_u8;
        }
        nes.nes_mapper.state.mapper176_ref().wram[(usize::from(mapper176_wram_bank(
            nes.nes_mapper.state.mapper176_ref().wram_config_enabled,
            nes.nes_mapper.state.mapper176_ref().wram_bank_select,
        )) << 13)
            | usize::from(address & 0x1fff)]
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().wram_enabled == 0
            || nes.nes_mapper.state.mapper176_ref().wram_write_protected != 0
        {
            return;
        }
        {
            let m = nes.nes_mapper.state.mapper176();
            m.wram[(usize::from(mapper176_wram_bank(
                m.wram_config_enabled,
                m.wram_bank_select,
            )) << 13)
                | usize::from(address & 0x1fff)] = data;
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, mut data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().cnrom_chr_mode != 0
            && (address as u32 <= 0x9fff_u32 || address as u32 >= 0xc000_u32)
        {
            nes.nes_mapper.state.mapper176().cnrom_chr_reg = (data as u32 & 0x3_u32) as u8;
            mapper176_update_chr(nes);
        }
        match address as u32 & 0xe001_u32 {
            32768 => {
                if nes.nes_rom.prg_rom_size as u32 == 1024_u32
                    && (data as u32 == 0x46_u32 || data as u32 == 0x47_u32)
                {
                    data = (data as u32 ^ 0x1_u32) as u8;
                }
                nes.nes_mapper.state.mapper176().invert_prg_a14 =
                    (data as u32 & 0x40_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().invert_chr_a12 =
                    (data as u32 & 0x80_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().current_register = (data as u32 & 0xf_u32) as u8;
                mapper176_update_state(nes);
            }
            32769 => {
                let reg: u8 = (nes.nes_mapper.state.mapper176_ref().current_register as u32
                    & (if nes.nes_mapper.state.mapper176_ref().extended_mmc3_mode != 0 {
                        0xf_u32
                    } else {
                        0x7_u32
                    })) as u8;
                if (reg as u32) < 12_u32 {
                    nes.nes_mapper.state.mapper176().mmc3_regs[reg as usize] = data;
                    mapper176_update_state(nes);
                }
            }
            40960 => {
                nes.nes_mapper.state.mapper176().mirroring_reg = (data as u32 & 0x3_u32) as u8;
                mapper176_update_state(nes);
            }
            40961 => {
                let mut value: u8 = data;
                if value as u32 & 0x20_u32 == 0_u32 {
                    value = (value as u32 & 0xc0_u32) as u8;
                }
                nes.nes_mapper.state.mapper176().wram_bank_select = (value as u32 & 0x3_u32) as u8;
                nes.nes_mapper.state.mapper176().ram_in_first_chr_bank =
                    (value as u32 & 0x4_u32 != 0_u32) as u8;
                nes.nes_mapper
                    .state
                    .mapper176()
                    .allow_single_screen_mirroring = (value as u32 & 0x8_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().wram_config_enabled =
                    (value as u32 & 0x20_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().fk23_registers_enabled =
                    (value as u32 & 0x40_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().wram_write_protected =
                    (value as u32 & 0x40_u32 != 0_u32) as u8;
                nes.nes_mapper.state.mapper176().wram_enabled =
                    (value as u32 & 0x80_u32 != 0_u32) as u8;
                mapper176_update_state(nes);
            }
            49152 => {
                nes.nes_mapper.state.mapper176().irq_reload_value = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper176().irq_counter = 0_u8;
                nes.nes_mapper.state.mapper176().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper176().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper176().irq_enabled = 1_u8;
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
        if nes.nes_mapper.state.mapper176_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper176_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper176().irq_counter =
                nes.nes_mapper.state.mapper176().irq_reload_value;
        } else {
            nes.nes_mapper.state.mapper176().irq_counter =
                nes.nes_mapper.state.mapper176().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper176_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper176_ref().irq_enabled != 0
        {
            nes.nes_mapper.state.mapper176().irq_delay_cycles = 2_u16;
        }
        nes.nes_mapper.state.mapper176().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper176_ref().irq_delay_cycles as u32 == 0_u32 {
            return;
        }
        if nes.nes_mapper.state.mapper176_ref().irq_delay_cycles > cycles {
            nes.nes_mapper.state.mapper176().irq_delay_cycles -= cycles;
            return;
        }
        nes.nes_mapper.state.mapper176().irq_delay_cycles = 0_u16;
        nes_cpu_irq(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper176_update_state(nes);
    }
}
pub unsafe fn nes_mapper176_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M176Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M176Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M176Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M176ReadApu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M176Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M176ReadSram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M176Hsync);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M176CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M176StateReapply);
    NES_OK
}
