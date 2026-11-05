/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;
use crate::nes_apu::{nes_apu_expansion_read_state, nes_apu_expansion_write_state};

/// MMC5: its registers, EXRAM and fill nametable.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper5 {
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

pub const NES_APU_EXP_MMC5: i32 = 4_i32;
pub const NES_OK: i32 = 0_i32;

impl Mapper5 {
    fn update_fill_nt(&mut self) {
        let fill_tile = self.fill_tile;
        let attr = self.fill_attr & 3;
        let attr = attr | (attr << 2) | (attr << 4) | (attr << 6);
        self.fill_nt[..960].fill(fill_tile);
        self.fill_nt[960..].fill(attr);
    }
    fn update_nametables(&self, v: &mut MapperView<'_>) {
        let nametable_mapping = self.nametable_mapping;
        let mut i = 0_usize;
        while i < 4 {
            let sel = (nametable_mapping >> (i * 2)) & 3;
            match sel {
                0 => {
                    v.ppu.banks.nametable[i] = crate::nes::PpuNameBank::Vram(0);
                }
                1 => {
                    v.ppu.banks.nametable[i] = crate::nes::PpuNameBank::Vram(1);
                }
                2 => {
                    v.ppu.banks.nametable[i] = crate::nes::PpuNameBank::Mapper5Exram;
                }
                3 => {
                    v.ppu.banks.nametable[i] = crate::nes::PpuNameBank::Mapper5Fill;
                }
                _ => {}
            }
            i += 1;
        }
    }
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let (prg_mode, prg_bank, prg_bank_count) =
            (self.prg_mode, self.prg_bank, self.prg_bank_count);
        let count = if prg_bank_count == 0 {
            1_u16
        } else {
            u16::from(prg_bank_count)
        };
        match prg_mode {
            0 => {
                let bank = u16::from(prg_bank[4] & 0x7c);
                v.load_prgrom_8k(0, bank % count);
                v.load_prgrom_8k(1, (bank + 1) % count);
                v.load_prgrom_8k(2, (bank + 2) % count);
                v.load_prgrom_8k(3, (bank + 3) % count);
            }
            1 => {
                if prg_bank[2] & 0x80 != 0 {
                    let bank = u16::from(prg_bank[2] & 0x7e);
                    v.load_prgrom_8k(0, bank % count);
                    v.load_prgrom_8k(1, (bank + 1) % count);
                }
                let bank = u16::from(prg_bank[4] & 0x7e);
                v.load_prgrom_8k(2, bank % count);
                v.load_prgrom_8k(3, (bank + 1) % count);
            }
            2 => {
                if prg_bank[2] & 0x80 != 0 {
                    let bank = u16::from(prg_bank[2] & 0x7e);
                    v.load_prgrom_8k(0, bank % count);
                    v.load_prgrom_8k(1, (bank + 1) % count);
                }
                if prg_bank[3] & 0x80 != 0 {
                    v.load_prgrom_8k(2, u16::from(prg_bank[3] & 0x7f) % count);
                }
                v.load_prgrom_8k(3, u16::from(prg_bank[4] & 0x7f) % count);
            }
            3 => {
                for i in 0_u8..4 {
                    let reg = prg_bank[usize::from(i) + 1];
                    if i == 3 || reg & 0x80 != 0 {
                        v.load_prgrom_8k(i, u16::from(reg & 0x7f) % count);
                    }
                }
            }
            _ => {}
        };
    }
    fn apply_chr_sprite(&self, v: &mut MapperView<'_>) {
        let (chr_mode, chr_bank_spr, chr_bank_count) =
            (self.chr_mode, self.chr_bank_spr, self.chr_bank_count);
        let count = u16::from(chr_bank_count);
        if count == 0 {
            return;
        }
        match chr_mode {
            0 => {
                let base = chr_bank_spr[7].wrapping_mul(8);
                for i in 0_u8..8 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    v.load_chrrom_1k(i, bank);
                }
            }
            1 => {
                let base0 = chr_bank_spr[3].wrapping_mul(4);
                let base1 = chr_bank_spr[7].wrapping_mul(4);
                for i in 0_u8..4 {
                    let offset = u16::from(i);
                    v.load_chrrom_1k(i, (u16::from(base0) + offset) % count);
                    v.load_chrrom_1k(i + 4, (u16::from(base1) + offset) % count);
                }
            }
            2 => {
                for pair in 0_u8..4 {
                    let base = chr_bank_spr[usize::from(pair) * 2 + 1].wrapping_mul(2);
                    let first_slot = pair * 2;
                    v.load_chrrom_1k(first_slot, u16::from(base) % count);
                    v.load_chrrom_1k(first_slot + 1, (u16::from(base) + 1) % count);
                }
            }
            3 => {
                for i in 0_u8..8 {
                    let bank = u16::from(chr_bank_spr[usize::from(i)]) % count;
                    v.load_chrrom_1k(i, bank);
                }
            }
            _ => {}
        };
    }
    fn apply_chr_bg(&self, v: &mut MapperView<'_>) {
        let (chr_mode, chr_bank_bg, chr_bank_count) =
            (self.chr_mode, self.chr_bank_bg, self.chr_bank_count);
        let count = u16::from(chr_bank_count);
        if count == 0 {
            return;
        }
        match chr_mode {
            0 => {
                let base = chr_bank_bg[3].wrapping_mul(8);
                for i in 0_u8..8 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    v.load_chrrom_1k(i, bank);
                }
            }
            1 => {
                let base = chr_bank_bg[3].wrapping_mul(4);
                for i in 0_u8..4 {
                    let bank = (u16::from(base) + u16::from(i)) % count;
                    v.load_chrrom_1k(i, bank);
                    v.load_chrrom_1k(i + 4, bank);
                }
            }
            2 => {
                let base0 = chr_bank_bg[1].wrapping_mul(2);
                let base1 = chr_bank_bg[3].wrapping_mul(2);
                v.load_chrrom_1k(0, u16::from(base0) % count);
                v.load_chrrom_1k(1, (u16::from(base0) + 1) % count);
                v.load_chrrom_1k(2, u16::from(base1) % count);
                v.load_chrrom_1k(3, (u16::from(base1) + 1) % count);
                v.load_chrrom_1k(4, u16::from(base0) % count);
                v.load_chrrom_1k(5, (u16::from(base0) + 1) % count);
                v.load_chrrom_1k(6, u16::from(base1) % count);
                v.load_chrrom_1k(7, (u16::from(base1) + 1) % count);
            }
            3 => {
                for i in 0_u8..4 {
                    let bank = u16::from(chr_bank_bg[usize::from(i)]) % count;
                    v.load_chrrom_1k(i, bank);
                    v.load_chrrom_1k(i + 4, bank);
                }
            }
            _ => {}
        };
    }
}

impl MapperHooks for Mapper5 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        // SAFETY: every field is a byte or byte array; byte zero is valid
        // register state and this type owns no resources.
        unsafe { core::ptr::write_bytes(self, 0, 1) };
        self.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        let chr_count = v.rom.chr_rom_size.wrapping_mul(8);
        self.chr_bank_count = chr_count.min(u16::from(u8::MAX)) as u8;
        self.prg_mode = 3_u8;
        self.prg_bank[4_usize] = 0xff_u8;
        self.prg_bank[3_usize] = 0xff_u8;
        self.prg_bank[2_usize] = 0xff_u8;
        self.prg_bank[1_usize] = 0x80_u8;
        self.chr_mode = 0_u8;
        self.last_chr_render = 0xff_u8;
        if v.rom.mirroring_type != 0 {
            self.nametable_mapping = 0x44_u8;
        } else {
            self.nametable_mapping = 0x50_u8;
        }
        self.update_fill_nt();
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_prg(v);
        self.apply_chr_sprite(v);
        self.update_nametables(v);

        *v.chr_hi = self.chr_hi;
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address <= 0x5015 {
            nes_apu_expansion_write_state(*v.audio, &mut v.apu.exp_audio, address, data);
        }
        if (0x5c00..=0x5fff).contains(&address) {
            if self.exram_mode <= 2 {
                self.exram[usize::from(address & 0x03ff)] = data;
            }
            return;
        }
        match address {
            20736 => {
                self.prg_mode = data & 3;
                self.update_prg(v);
            }
            20737 => {
                self.chr_mode = data & 3;
                self.last_chr_render = 0xff_u8;
                if self.last_chr_write == 0 {
                    self.apply_chr_sprite(v);
                } else {
                    self.apply_chr_bg(v);
                }
            }
            20738 => {
                self.prg_ram_protect1 = data & 3;
            }
            20739 => {
                self.prg_ram_protect2 = data & 3;
            }
            20740 => {
                self.exram_mode = data & 3;
            }
            20741 => {
                self.nametable_mapping = data;
                self.update_nametables(v);
            }
            20742 => {
                self.fill_tile = data;
                self.update_fill_nt();
            }
            20743 => {
                self.fill_attr = data & 3;
                self.update_fill_nt();
            }
            20755 => {
                self.prg_bank[0_usize] = data;
            }
            20756..=20759 => {
                self.prg_bank[usize::from(address - 0x5113)] = data;
                self.update_prg(v);
            }
            20768..=20775 => {
                self.chr_bank_spr[usize::from(address - 0x5120)] = data;
                self.last_chr_write = 0_u8;
                self.last_chr_render = 0xff_u8;
                self.apply_chr_sprite(v);
            }
            20776..=20779 => {
                self.chr_bank_bg[usize::from(address - 0x5128)] = data;
                self.last_chr_write = 1_u8;
                self.last_chr_render = 0xff_u8;
                self.apply_chr_bg(v);
            }
            20784 => {
                self.chr_hi = data & 3;
                *v.chr_hi = data & 3;
            }
            20995 => {
                self.irq_target = data;
            }
            20996 => {
                self.irq_enabled = data & 0x80;
            }
            20997 => {
                self.mul_a = data;
            }
            20998 => {
                self.mul_b = data;
            }
            _ => {}
        };
    }

    fn read_apu(&mut self, v: &mut MapperView<'_>, address: u16) -> u8 {
        if address == 0x5010 || address == 0x5015 {
            return nes_apu_expansion_read_state(*v.audio, &mut v.apu.exp_audio, address);
        }
        if (0x5c00..=0x5fff).contains(&address) {
            return self.exram[usize::from(address & 0x03ff)];
        }
        match address {
            20996 => {
                let mut result: u8 = 0_u8;
                if self.irq_pending != 0 {
                    result |= 0x80;
                }
                if self.in_frame != 0 {
                    result |= 0x40;
                }
                self.irq_pending = 0;
                v.cpu.irq_pending = 0;
                return result;
            }
            20997 => {
                let product = u16::from(self.mul_a) * u16::from(self.mul_b);
                return product.to_le_bytes()[0];
            }
            20998 => {
                let product = u16::from(self.mul_a) * u16::from(self.mul_b);
                return product.to_be_bytes()[0];
            }
            _ => {}
        }
        0_u8
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            self.in_frame = 0;
            self.scanline_counter = 0;
            return;
        }
        self.in_frame = 1;
        if self.scanline_counter == self.irq_target {
            self.irq_pending = 1;
            if self.irq_enabled != 0 {
                v.irq();
            }
        }
        self.scanline_counter = self.scanline_counter.wrapping_add(1);
    }

    fn vsync(&mut self, _v: &mut MapperView<'_>) {
        self.in_frame = 0;
        self.scanline_counter = 0;
    }

    fn render_screen(&mut self, v: &mut MapperView<'_>, mode: u8) {
        if self.chr_bank_count == 0 {
            return;
        }
        if self.last_chr_render == mode {
            return;
        }
        self.last_chr_render = mode;
        if mode != 0 {
            self.apply_chr_bg(v);
        } else {
            self.apply_chr_sprite(v);
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_nametables(v);
        self.update_prg(v);
    }
}

pub fn nes_mapper5_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_vsync = Some(crate::hooks::VsyncHook::Typed);
    nes.mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_audio = NES_APU_EXP_MMC5 as u8;
    NES_OK
}
