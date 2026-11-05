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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper211 {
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
impl Mapper211 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let last: u8 = m.prg_bank_count.wrapping_sub(1);
        let slast: u8 = m.prg_bank_count.wrapping_sub(2);
        match self.prg_mode & 0x3 {
            0 => {
                let m = &*self;
                v.load_prgrom_8k(0_u8, u16::from(m.prg[0_usize] % m.prg_bank_count));
                let m = &*self;
                v.load_prgrom_8k(1_u8, u16::from(m.prg[1_usize] % m.prg_bank_count));
                let m = &*self;
                v.load_prgrom_8k(2_u8, u16::from(m.prg[2_usize] % m.prg_bank_count));
                let m = &*self;
                v.load_prgrom_8k(3_u8, u16::from(m.prg[3_usize] % m.prg_bank_count));
            }
            1 => {
                let mut b16: u8 = self.prg_bank_count / 2;
                if b16 == 0 {
                    b16 = 1_u8;
                }
                v.load_prgrom_16k(0_u8, u16::from(self.prg[0_usize] % b16));
                v.load_prgrom_16k(1_u8, u16::from(self.prg[2_usize] % b16));
            }
            2 => {
                let mut b32: u8 = self.prg_bank_count / 4;
                if b32 == 0 {
                    b32 = 1_u8;
                }
                v.load_prgrom_32k(0_u8, u16::from(self.prg[0_usize] % b32));
            }
            _ => {
                let mut b16_0: u8 = self.prg_bank_count / 2;
                if b16_0 == 0 {
                    b16_0 = 1_u8;
                }
                v.load_prgrom_16k(0_u8, u16::from(self.prg[1_usize] % b16_0));
                v.load_prgrom_8k(2_u8, slast as u16);
                v.load_prgrom_8k(3_u8, last as u16);
            }
        };
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        if self.chr_bank_count == 0 {
            return;
        }
        match self.chr_mode & 0x3 {
            0 => {
                let mut i: u8 = 0_u8;
                while i < 8 {
                    let m = &*self;
                    v.load_chrrom_1k(i, u16::from(m.chr[i as usize] % m.chr_bank_count));
                    i = i.wrapping_add(1);
                }
            }
            1 => {
                let mut i_0: u8 = 0_u8;
                while i_0 < 4 {
                    let m = &*self;
                    let b: u8 = (m.chr[(i_0 as u32).wrapping_mul(2_u32) as usize] & 0xfe)
                        % m.chr_bank_count;
                    v.load_chrrom_1k(i_0.wrapping_mul(2), b as u16);
                    v.load_chrrom_1k(
                        i_0.wrapping_mul(2).wrapping_add(1),
                        (b as u32)
                            .wrapping_add(1_u32)
                            .wrapping_rem(self.chr_bank_count as u32) as u8
                            as u16,
                    );
                    i_0 = i_0.wrapping_add(1);
                }
            }
            2 => {
                let mut i_1: u8 = 0_u8;
                while i_1 < 4 {
                    let m = &*self;
                    v.load_chrrom_1k(
                        i_1,
                        (m.chr[0_usize] as u32)
                            .wrapping_mul(4_u32)
                            .wrapping_add(i_1 as u32)
                            .wrapping_rem(m.chr_bank_count as u32) as u8
                            as u16,
                    );
                    let m = &*self;
                    v.load_chrrom_1k(
                        i_1.wrapping_add(4),
                        (m.chr[4_usize] as u32)
                            .wrapping_mul(4_u32)
                            .wrapping_add(i_1 as u32)
                            .wrapping_rem(m.chr_bank_count as u32) as u8
                            as u16,
                    );
                    i_1 = i_1.wrapping_add(1);
                }
            }
            _ => {
                let mut i_2: u8 = 0_u8;
                while i_2 < 8 {
                    let m = &*self;
                    v.load_chrrom_1k(
                        i_2,
                        (m.chr[0_usize] as u32)
                            .wrapping_mul(8_u32)
                            .wrapping_add(i_2 as u32)
                            .wrapping_rem(m.chr_bank_count as u32) as u8
                            as u16,
                    );
                    i_2 = i_2.wrapping_add(1);
                }
            }
        };
    }
}
impl MapperHooks for Mapper211 {
    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        match address & 0xf000 {
            32768 => {
                m.prg[usize::from(address & 0x3)] = data & 0x1f;
                self.update_prg(v);
            }
            36864 => {
                m.chr[usize::from(address & 0x7)] = data;
                self.update_chr(v);
            }
            40960 => match address & 0x3 {
                0 => {
                    m.irq_enable = data & 0x1;
                    if m.irq_enable != 0 {
                        m.irq_counter = m.irq_latch;
                    } else {
                        v.cpu.irq_pending = 0_u8;
                    }
                }
                1 => {
                    m.irq_latch = data;
                }
                3 => {
                    m.irq_enable = 0_u8;
                    v.cpu.irq_pending = 0_u8;
                }
                2 | _ => {}
            },
            61440 => match address & 0x3 {
                0 => {
                    m.prg_mode = data & 0x3;
                    self.update_prg(v);
                }
                1 => {
                    m.chr_mode = data & 0x3;
                    self.update_chr(v);
                }
                2 => {
                    m.mirror = data & 0x3;
                    if v.rom.four_screen == 0 {
                        let mirror_type = JY_MIRROR211[m.mirror as usize];
                        v.screen_mirrors(mirror_type);
                    }
                }
                3 => {
                    m.misc = data;
                }
                _ => {}
            },
            _ => {}
        };
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if self.irq_enable == 0 {
            return;
        }
        if v.ppu.mask.show_background() as i32 == 0_i32 && v.ppu.mask.show_sprites() as i32 == 0_i32
        {
            return;
        }
        let m = &mut *self;
        if m.irq_counter == 0 {
            m.irq_counter = m.irq_latch;
            v.irq();
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        };
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper211 {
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
        m.prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        m.chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8) as u8;
        m.prg[0_usize] = 0_u8;
        m.prg[1_usize] = 1_u8;
        m.prg[2_usize] = (if m.prg_bank_count >= 2 {
            m.prg_bank_count.wrapping_sub(2) as u32
        } else {
            0_u32
        }) as u8;
        m.prg[3_usize] = (if m.prg_bank_count >= 1 {
            m.prg_bank_count.wrapping_sub(1) as u32
        } else {
            0_u32
        }) as u8;
        self.update_prg(v);
        if self.chr_bank_count == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        } else {
            self.update_chr(v);
        };
    }
}
static JY_MIRROR211: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub fn nes_mapper211_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
