/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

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
pub struct Mapper90 {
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
fn mapper90_invert_prg_bits(value: u8) -> u8 {
    (value & 0x1) << 6 | (value & 0x7e) >> 1
}
impl Mapper90 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let ex_prg = self.ex_prg_mode << 6;
        let mut prg: [u8; 4] = [0; 4];
        let last: u8 = (if self.prg_mode & 0x4 != 0 {
            self.prg[3_usize] as u32
        } else {
            0x3f_u32
        }) as u8;
        if self.prg_mode & 0x3 == 0x3 {
            let m = &*self;
            prg[0_usize] = mapper90_invert_prg_bits(m.prg[0_usize]) & 0x3f;
            prg[1_usize] = mapper90_invert_prg_bits(m.prg[1_usize]) & 0x3f;
            prg[2_usize] = mapper90_invert_prg_bits(m.prg[2_usize]) & 0x3f;
            prg[3_usize] = mapper90_invert_prg_bits(last) & 0x3f;
        } else {
            let m = &*self;
            prg[0_usize] = m.prg[0_usize];
            prg[1_usize] = m.prg[1_usize];
            prg[2_usize] = m.prg[2_usize];
            prg[3_usize] = last;
        }
        match self.prg_mode & 0x3 {
            0 => {
                v.load_prgrom_32k(
                    0_u8,
                    u16::from(prg[3] & 0x0f) | (u16::from(self.ex_prg_mode) << 4),
                );
            }
            1 => {
                v.load_prgrom_16k(
                    0_u8,
                    u16::from(prg[1] & 0x1f) | (u16::from(self.ex_prg_mode) << 5),
                );
                v.load_prgrom_16k(
                    1_u8,
                    u16::from(prg[3] & 0x1f) | (u16::from(self.ex_prg_mode) << 5),
                );
            }
            2 | 3 => {
                v.load_prgrom_8k(0, u16::from(prg[0]) | u16::from(ex_prg));
                v.load_prgrom_8k(1, u16::from(prg[1]) | u16::from(ex_prg));
                v.load_prgrom_8k(2, u16::from(prg[2]) | u16::from(ex_prg));
                v.load_prgrom_8k(3, u16::from(prg[3]) | u16::from(ex_prg));
            }
            _ => {}
        };
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
            return;
        }
        match self.chr_mode & 0x3 {
            0 => {
                let bank = mapper90_get_chr_reg(&*self, 0) << 3;
                let mut i: u8 = 0_u8;
                while i < 8 {
                    v.load_chrrom_1k(i, bank.wrapping_add(u16::from(i)));
                    i = i.wrapping_add(1);
                }
            }
            1 => {
                let mut bank_0 = mapper90_get_chr_reg(&*self, 0) << 2;
                let mut i_0: u8 = 0_u8;
                while i_0 < 4 {
                    v.load_chrrom_1k(i_0, bank_0.wrapping_add(u16::from(i_0)));
                    i_0 = i_0.wrapping_add(1);
                }
                bank_0 = mapper90_get_chr_reg(&*self, 4) << 2;
                let mut i_1: u8 = 0_u8;
                while i_1 < 4 {
                    v.load_chrrom_1k(i_1.wrapping_add(4), bank_0.wrapping_add(u16::from(i_1)));
                    i_1 = i_1.wrapping_add(1);
                }
            }
            2 => {
                let mut i_2: u8 = 0_u8;
                while i_2 < 4 {
                    let bank_1 = mapper90_get_chr_reg(&*self, i_2 * 2) << 1;
                    v.load_chrrom_1k(i_2.wrapping_mul(2), bank_1.wrapping_add(0));
                    v.load_chrrom_1k(i_2.wrapping_mul(2).wrapping_add(1), bank_1.wrapping_add(1));
                    i_2 = i_2.wrapping_add(1);
                }
            }
            _ => {
                let mut i_3: u8 = 0_u8;
                while i_3 < 8 {
                    v.load_chrrom_1k(i_3, mapper90_get_chr_reg(&*self, i_3));
                    i_3 = i_3.wrapping_add(1);
                }
            }
        };
    }
    fn clock_irq(&mut self, v: &mut MapperView<'_>) {
        let mask: u8 = if self.irq_small_prescaler != 0 {
            0x7_u8
        } else {
            0xff_u8
        };
        let mut prescaler = self.irq_prescaler & mask;
        let mut clock_irq: u8 = 0_u8;
        if self.irq_direction == 0x1 {
            prescaler = prescaler.wrapping_add(1);
            if prescaler & mask == 0 {
                clock_irq = 1_u8;
            }
        } else if self.irq_direction == 0x2 {
            prescaler = prescaler.wrapping_sub(1);
            if prescaler == 0 {
                clock_irq = 1_u8;
            }
        }
        let m = &mut *self;
        m.irq_prescaler = (m.irq_prescaler & !mask) | (prescaler & mask);
        if clock_irq == 0 {
            return;
        }
        if self.irq_direction == 0x1 {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_add(1);
            let m = &*self;
            if m.irq_counter == 0 && m.irq_enable != 0 {
                v.irq();
            }
        } else if self.irq_direction == 0x2 {
            let m = &mut *self;
            m.irq_counter = m.irq_counter.wrapping_sub(1);
            let m = &*self;
            if m.irq_counter == 0xff && m.irq_enable != 0 {
                v.irq();
            }
        }
    }
    fn init_mirroring(&self, v: &mut MapperView<'_>) {
        if v.rom.four_screen == 0 {
            v.screen_mirrors(NES_MIRROR_VERTICAL);
        }
    }
}
impl MapperHooks for Mapper90 {
    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf007 {
            32768..=32775 => {
                self.prg[usize::from(address & 0x3)] = data & 0x7f;
                self.update_prg(v);
            }
            36864..=36871 => {
                self.chr_low[usize::from(address & 0x7)] = data;
                self.update_chr(v);
            }
            40960..=40967 => {
                self.chr_high[usize::from(address & 0x7)] = data;
                self.update_chr(v);
            }
            49152 => {
                if data & 0x1 != 0 {
                    self.irq_enable = 1_u8;
                } else {
                    self.irq_enable = 0_u8;
                    v.cpu.irq_pending = 0_u8;
                }
            }
            49153 => {
                self.irq_direction = (data >> 6) & 0x3;
                self.irq_small_prescaler = u8::from(data & 0x4 != 0);
                self.irq_source = data & 0x3;
            }
            49154 => {
                self.irq_enable = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            49155 => {
                self.irq_enable = 1_u8;
            }
            49156 => {
                let m = &mut *self;
                m.irq_prescaler = data ^ m.irq_xor;
            }
            49157 => {
                let m = &mut *self;
                m.irq_counter = data ^ m.irq_xor;
            }
            49158 => {
                self.irq_xor = data;
            }
            53248 | 53252 => {
                let m = &mut *self;
                m.prg_mode = data & 0x7;
                m.chr_mode = (data >> 3) & 0x3;
                self.update_prg(v);
                self.update_chr(v);
            }
            53249 | 53253 => {
                self.mirror = data & 0x3;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(JY_MIRROR_TABLE[self.mirror as usize]);
                }
            }
            53251 | 53255 => {
                self.mirror_chr = u8::from(data & 0x80 != 0);
                self.chr_block_mode = u8::from(data & 0x20 == 0);
                let m = &mut *self;
                m.chr_block = data & 0x1 | (data & 0x18) >> 2;
                m.ex_prg_mode = (data >> 1) & 0x3;
                self.update_prg(v);
                self.update_chr(v);
            }
            _ => {}
        }
        if self.irq_source == MAPPER90_IRQ_CPU_WRITE as u8 {
            self.clock_irq(v);
        }
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        match address & 0xf803 {
            20480 => 0_u8,
            22528 => self.multiply_value1.wrapping_mul(self.multiply_value2),
            22529 => (u16::from(self.multiply_value1) * u16::from(self.multiply_value2) >> 8) as u8,
            22531 => self.reg_ram_value,
            _ => 0_u8,
        }
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf803 {
            22528 => {
                self.multiply_value1 = data;
            }
            22529 => {
                self.multiply_value2 = data;
            }
            22531 => {
                self.reg_ram_value = data;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, mut cycles: u16) {
        if self.irq_source != MAPPER90_IRQ_CPU_CLOCK as u8 {
            return;
        }
        loop {
            let fresh0 = cycles;
            cycles = cycles.wrapping_sub(1);
            if !(fresh0 != 0) {
                break;
            }
            self.clock_irq(v);
        }
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        if self.irq_source == MAPPER90_IRQ_PPU_A12 as u8 {
            let mut i: u8 = 0_u8;
            while i < 8 {
                self.clock_irq(v);
                i = i.wrapping_add(1);
            }
        } else if self.irq_source == MAPPER90_IRQ_PPU_READ as u8 {
            let mut i_0: u8 = 0_u8;
            while i_0 < 170 {
                self.clock_irq(v);
                i_0 = i_0.wrapping_add(1);
            }
        }
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper90 {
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
        self.update_prg(v);
        self.update_chr(v);
        self.init_mirroring(v);
    }
}
fn mapper90_get_chr_reg(r: &Mapper90, mut index: u8) -> u16 {
    if r.chr_mode >= 2 && r.mirror_chr != 0 {
        if index == 2 {
            index = 0_u8;
        } else if index == 3 {
            index = 1_u8;
        }
    }
    if r.chr_block_mode != 0 {
        match r.chr_mode & 0x3 {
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
static JY_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub fn nes_mapper90_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
