/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::{nes_apu_expansion_read, nes_apu_expansion_write};

use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper5_register_t {
    pub prg_mode: u8,
    pub chr_mode: u8,
    pub prg_ram_protect1: u8,
    pub prg_ram_protect2: u8,
    pub exram_mode: u8,
    pub nametable_mapping: u8,
    pub fill_tile: u8,
    pub fill_attr: u8,
    pub prg_bank: [u8; 5],
    pub chr_bank_spr: [u8; 8],
    pub chr_bank_bg: [u8; 4],
    pub chr_hi: u8,
    pub irq_target: u8,
    pub irq_enabled: u8,
    pub irq_pending: u8,
    pub in_frame: u8,
    pub scanline_counter: u8,
    pub mul_a: u8,
    pub mul_b: u8,
    pub last_chr_write: u8,
    pub last_chr_render: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub exram: [u8; 1024],
    pub fill_nt: [u8; 1024],
}

impl mapper5_register_t {
    pub fn reset(&mut self) {
        // SAFETY: every field is a byte or byte array; byte zero is valid
        // register state and this type owns no resources.
        unsafe { core::ptr::write_bytes(self, 0, 1) };
    }
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_MMC5: i32 = 4_i32;
pub const NES_OK: i32 = 0_i32;
fn mapper5_update_fill_nt(mapper_reg: &mut mapper5_register_t) {
    let fill_tile = mapper_reg.fill_tile;
    let attr = mapper_reg.fill_attr & 3;
    let attr = attr | (attr << 2) | (attr << 4) | (attr << 6);
    mapper_reg.fill_nt[..960].fill(fill_tile);
    mapper_reg.fill_nt[960..].fill(attr);
}
unsafe fn mapper5_update_nametables(nes: &mut nes) {
    unsafe {
        let nametable_mapping = nes.nes_mapper.state.mapper5_ref().nametable_mapping;
        let mut i = 0_usize;
        while i < 4 {
            let sel = (nametable_mapping >> (i * 2)) & 3;
            match sel {
                0 => {
                    nes.nes_ppu.banks.nametable[i] = crate::nes::PpuNameBank::Vram(0);
                }
                1 => {
                    nes.nes_ppu.banks.nametable[i] = crate::nes::PpuNameBank::Vram(1);
                }
                2 => {
                    nes.nes_ppu.banks.nametable[i] = crate::nes::PpuNameBank::Mapper5Exram;
                }
                3 => {
                    nes.nes_ppu.banks.nametable[i] = crate::nes::PpuNameBank::Mapper5Fill;
                }
                _ => {}
            }
            i += 1;
        }
    }
}
unsafe fn mapper5_update_prg(nes: &mut nes) {
    unsafe {
        let (prg_mode, prg_bank, prg_bank_count) = {
            let mapper_reg = nes.nes_mapper.state.mapper5_ref();
            (
                mapper_reg.prg_mode,
                mapper_reg.prg_bank,
                mapper_reg.prg_bank_count,
            )
        };
        let count = if prg_bank_count == 0 {
            1_u16
        } else {
            u16::from(prg_bank_count)
        };
        match prg_mode {
            0 => {
                let bank = u16::from(prg_bank[4] & 0x7c);
                nes_load_prgrom_8k(0, bank % count, nes);
                nes_load_prgrom_8k(1, (bank + 1) % count, nes);
                nes_load_prgrom_8k(2, (bank + 2) % count, nes);
                nes_load_prgrom_8k(3, (bank + 3) % count, nes);
            }
            1 => {
                if prg_bank[2] & 0x80 != 0 {
                    let bank = u16::from(prg_bank[2] & 0x7e);
                    nes_load_prgrom_8k(0, bank % count, nes);
                    nes_load_prgrom_8k(1, (bank + 1) % count, nes);
                }
                let bank = u16::from(prg_bank[4] & 0x7e);
                nes_load_prgrom_8k(2, bank % count, nes);
                nes_load_prgrom_8k(3, (bank + 1) % count, nes);
            }
            2 => {
                if prg_bank[2] & 0x80 != 0 {
                    let bank = u16::from(prg_bank[2] & 0x7e);
                    nes_load_prgrom_8k(0, bank % count, nes);
                    nes_load_prgrom_8k(1, (bank + 1) % count, nes);
                }
                if prg_bank[3] & 0x80 != 0 {
                    nes_load_prgrom_8k(2, u16::from(prg_bank[3] & 0x7f) % count, nes);
                }
                nes_load_prgrom_8k(3, u16::from(prg_bank[4] & 0x7f) % count, nes);
            }
            3 => {
                for i in 0_u8..4 {
                    let reg = prg_bank[usize::from(i) + 1];
                    if i == 3 || reg & 0x80 != 0 {
                        nes_load_prgrom_8k(i, u16::from(reg & 0x7f) % count, nes);
                    }
                }
            }
            _ => {}
        };
    }
}
unsafe fn mapper5_apply_chr_sprite(nes: &mut nes) {
    unsafe {
        let (chr_mode, chr_bank_spr, chr_bank_count) = {
            let mapper_reg = nes.nes_mapper.state.mapper5_ref();
            (
                mapper_reg.chr_mode,
                mapper_reg.chr_bank_spr,
                mapper_reg.chr_bank_count,
            )
        };
        let count = u16::from(chr_bank_count);
        if count == 0 {
            return;
        }
        match chr_mode {
            0 => {
                let base = chr_bank_spr[7].wrapping_mul(8);
                for i in 0_u8..8 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    nes_load_chrrom_1k(i, bank, nes);
                }
            }
            1 => {
                let base0 = chr_bank_spr[3].wrapping_mul(4);
                let base1 = chr_bank_spr[7].wrapping_mul(4);
                for i in 0_u8..4 {
                    let offset = u16::from(i);
                    nes_load_chrrom_1k(i, (u16::from(base0) + offset) % count, nes);
                    nes_load_chrrom_1k(i + 4, (u16::from(base1) + offset) % count, nes);
                }
            }
            2 => {
                for pair in 0_u8..4 {
                    let base = chr_bank_spr[usize::from(pair) * 2 + 1].wrapping_mul(2);
                    let first_slot = pair * 2;
                    nes_load_chrrom_1k(first_slot, u16::from(base) % count, nes);
                    nes_load_chrrom_1k(first_slot + 1, (u16::from(base) + 1) % count, nes);
                }
            }
            3 => {
                for i in 0_u8..8 {
                    let bank = u16::from(chr_bank_spr[usize::from(i)]) % count;
                    nes_load_chrrom_1k(i, bank, nes);
                }
            }
            _ => {}
        };
    }
}
unsafe fn mapper5_apply_chr_bg(nes: &mut nes) {
    unsafe {
        let (chr_mode, chr_bank_bg, chr_bank_count) = {
            let mapper_reg = nes.nes_mapper.state.mapper5_ref();
            (
                mapper_reg.chr_mode,
                mapper_reg.chr_bank_bg,
                mapper_reg.chr_bank_count,
            )
        };
        let count = u16::from(chr_bank_count);
        if count == 0 {
            return;
        }
        match chr_mode {
            0 => {
                let base = chr_bank_bg[3].wrapping_mul(8);
                for i in 0_u8..8 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    nes_load_chrrom_1k(i, bank, nes);
                }
            }
            1 => {
                let base = chr_bank_bg[3].wrapping_mul(4);
                for i in 0_u8..4 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    nes_load_chrrom_1k(i, bank, nes);
                    nes_load_chrrom_1k(i + 4, bank, nes);
                }
            }
            2 => {
                let base0 = chr_bank_bg[1].wrapping_mul(2);
                let base1 = chr_bank_bg[3].wrapping_mul(2);
                nes_load_chrrom_1k(0, u16::from(base0) % count, nes);
                nes_load_chrrom_1k(1, (u16::from(base0) + 1) % count, nes);
                nes_load_chrrom_1k(2, u16::from(base1) % count, nes);
                nes_load_chrrom_1k(3, (u16::from(base1) + 1) % count, nes);
                nes_load_chrrom_1k(4, u16::from(base0) % count, nes);
                nes_load_chrrom_1k(5, (u16::from(base0) + 1) % count, nes);
                nes_load_chrrom_1k(6, u16::from(base1) % count, nes);
                nes_load_chrrom_1k(7, (u16::from(base1) + 1) % count, nes);
            }
            3 => {
                for i in 0_u8..4 {
                    let bank = u16::from(chr_bank_bg[usize::from(i)]) % count;
                    nes_load_chrrom_1k(i, bank, nes);
                    nes_load_chrrom_1k(i + 4, bank, nes);
                }
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        nes.nes_mapper.state.mapper5().reset();
        nes.nes_mapper.state.mapper5().prg_bank_count =
            nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8;
        let chr_count = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        nes.nes_mapper.state.mapper5().chr_bank_count = chr_count.min(u16::from(u8::MAX)) as u8;
        nes.nes_mapper.state.mapper5().prg_mode = 3_u8;
        nes.nes_mapper.state.mapper5().prg_bank[4_usize] = 0xff_u8;
        nes.nes_mapper.state.mapper5().prg_bank[3_usize] = 0xff_u8;
        nes.nes_mapper.state.mapper5().prg_bank[2_usize] = 0xff_u8;
        nes.nes_mapper.state.mapper5().prg_bank[1_usize] = 0x80_u8;
        nes.nes_mapper.state.mapper5().chr_mode = 0_u8;
        nes.nes_mapper.state.mapper5().last_chr_render = 0xff_u8;
        if nes.nes_rom.mirroring_type != 0 {
            nes.nes_mapper.state.mapper5().nametable_mapping = 0x44_u8;
        } else {
            nes.nes_mapper.state.mapper5().nametable_mapping = 0x50_u8;
        }
        mapper5_update_fill_nt(nes.nes_mapper.state.mapper5());
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper5_update_prg(nes);
        mapper5_apply_chr_sprite(nes);
        mapper5_update_nametables(nes);

        nes.nes_mapper.mapper_chr_hi = nes.nes_mapper.state.mapper5_ref().chr_hi;
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address <= 0x5015 {
            nes_apu_expansion_write(nes, address, data);
        }
        if (0x5c00..=0x5fff).contains(&address) {
            if nes.nes_mapper.state.mapper5_ref().exram_mode <= 2 {
                nes.nes_mapper.state.mapper5().exram[usize::from(address & 0x03ff)] = data;
            }
            return;
        }
        match address {
            20736 => {
                nes.nes_mapper.state.mapper5().prg_mode = data & 3;
                mapper5_update_prg(nes);
            }
            20737 => {
                nes.nes_mapper.state.mapper5().chr_mode = data & 3;
                nes.nes_mapper.state.mapper5().last_chr_render = 0xff_u8;
                if nes.nes_mapper.state.mapper5_ref().last_chr_write == 0 {
                    mapper5_apply_chr_sprite(nes);
                } else {
                    mapper5_apply_chr_bg(nes);
                }
            }
            20738 => {
                nes.nes_mapper.state.mapper5().prg_ram_protect1 = data & 3;
            }
            20739 => {
                nes.nes_mapper.state.mapper5().prg_ram_protect2 = data & 3;
            }
            20740 => {
                nes.nes_mapper.state.mapper5().exram_mode = data & 3;
            }
            20741 => {
                nes.nes_mapper.state.mapper5().nametable_mapping = data;
                mapper5_update_nametables(nes);
            }
            20742 => {
                nes.nes_mapper.state.mapper5().fill_tile = data;
                mapper5_update_fill_nt(nes.nes_mapper.state.mapper5());
            }
            20743 => {
                nes.nes_mapper.state.mapper5().fill_attr = data & 3;
                mapper5_update_fill_nt(nes.nes_mapper.state.mapper5());
            }
            20755 => {
                nes.nes_mapper.state.mapper5().prg_bank[0_usize] = data;
            }
            20756..=20759 => {
                nes.nes_mapper.state.mapper5().prg_bank[usize::from(address - 0x5113)] = data;
                mapper5_update_prg(nes);
            }
            20768..=20775 => {
                nes.nes_mapper.state.mapper5().chr_bank_spr[usize::from(address - 0x5120)] = data;
                nes.nes_mapper.state.mapper5().last_chr_write = 0_u8;
                nes.nes_mapper.state.mapper5().last_chr_render = 0xff_u8;
                mapper5_apply_chr_sprite(nes);
            }
            20776..=20779 => {
                nes.nes_mapper.state.mapper5().chr_bank_bg[usize::from(address - 0x5128)] = data;
                nes.nes_mapper.state.mapper5().last_chr_write = 1_u8;
                nes.nes_mapper.state.mapper5().last_chr_render = 0xff_u8;
                mapper5_apply_chr_bg(nes);
            }
            20784 => {
                nes.nes_mapper.state.mapper5().chr_hi = data & 3;
                nes.nes_mapper.mapper_chr_hi = data & 3;
            }
            20995 => {
                nes.nes_mapper.state.mapper5().irq_target = data;
            }
            20996 => {
                nes.nes_mapper.state.mapper5().irq_enabled = data & 0x80;
            }
            20997 => {
                nes.nes_mapper.state.mapper5().mul_a = data;
            }
            20998 => {
                nes.nes_mapper.state.mapper5().mul_b = data;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        let mapper_reg = nes.nes_mapper.state.mapper5();
        if address as u32 == 0x5010_u32 || address as u32 == 0x5015_u32 {
            return nes_apu_expansion_read(nes, address);
        }
        if (0x5c00..=0x5fff).contains(&address) {
            return mapper_reg.exram[usize::from(address & 0x03ff)];
        }
        match address {
            20996 => {
                let mut result: u8 = 0_u8;
                if mapper_reg.irq_pending != 0 {
                    result |= 0x80;
                }
                if mapper_reg.in_frame != 0 {
                    result |= 0x40;
                }
                mapper_reg.irq_pending = 0;
                nes.nes_cpu.irq_pending = 0;
                return result;
            }
            20997 => {
                let product = u16::from(mapper_reg.mul_a) * u16::from(mapper_reg.mul_b);
                return product.to_le_bytes()[0];
            }
            20998 => {
                let product = u16::from(mapper_reg.mul_a) * u16::from(mapper_reg.mul_b);
                return product.to_be_bytes()[0];
            }
            _ => {}
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            nes.nes_mapper.state.mapper5().in_frame = 0;
            nes.nes_mapper.state.mapper5().scanline_counter = 0;
            return;
        }
        nes.nes_mapper.state.mapper5().in_frame = 1;
        if nes.nes_mapper.state.mapper5_ref().scanline_counter
            == nes.nes_mapper.state.mapper5_ref().irq_target
        {
            nes.nes_mapper.state.mapper5().irq_pending = 1;
            if nes.nes_mapper.state.mapper5_ref().irq_enabled != 0 {
                nes_cpu_irq(nes);
            }
        }
        nes.nes_mapper.state.mapper5().scanline_counter = nes
            .nes_mapper
            .state
            .mapper5()
            .scanline_counter
            .wrapping_add(1);
    }
}
pub(crate) unsafe fn nes_mapper_vsync(nes: &mut nes) {
    unsafe {
        nes.nes_mapper.state.mapper5().in_frame = 0;
        nes.nes_mapper.state.mapper5().scanline_counter = 0;
    }
}
pub(crate) unsafe fn nes_mapper_render_screen(nes: &mut nes, mode: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper5_ref().chr_bank_count == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper5_ref().last_chr_render == mode {
            return;
        }
        nes.nes_mapper.state.mapper5().last_chr_render = mode;
        if mode != 0 {
            mapper5_apply_chr_bg(nes);
        } else {
            mapper5_apply_chr_sprite(nes);
        };
    }
}
pub(crate) unsafe fn mapper5_state_reapply(nes: &mut nes) {
    unsafe {
        mapper5_update_nametables(nes);
        mapper5_update_prg(nes);
    }
}
pub unsafe fn nes_mapper5_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M5Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M5Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M5Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M5ReadApu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M5Hsync);
    nes.nes_mapper.mapper_vsync = Some(crate::hooks::VsyncHook::M5Vsync);
    nes.nes_mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::M5RenderScreen);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M5StateReapply);
    nes.nes_mapper.mapper_audio = NES_APU_EXP_MMC5 as u8;
    NES_OK
}
