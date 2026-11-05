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
pub struct Mapper121 {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub exp: [u8; 8],
}
pub const NES_OK: i32 = 0_i32;
static MAPPER121_PROT_ARRAY: [u8; 4] = [0x83_u8, 0x83_u8, 0x42_u8, 0_u8];
fn mapper121_reverse5(v: u8) -> u8 {
    (v & 0x1) << 5
        | (v & 0x2) << 3
        | (v & 0x4) << 1
        | (v & 0x8) >> 1
        | (v & 0x10) >> 3
        | (v & 0x20) >> 5
}
fn mapper121_sync(m: &mut Mapper121) {
    match m.exp[5_usize] & 0x3f {
        32 | 41 | 43 | 60 | 63 => {
            m.exp[7_usize] = 1_u8;
            m.exp[0_usize] = m.exp[6_usize];
        }
        38 => {
            m.exp[7_usize] = 0_u8;
            m.exp[0_usize] = m.exp[6_usize];
        }
        44 => {
            m.exp[7_usize] = 1_u8;
            if m.exp[6_usize] != 0 {
                m.exp[0_usize] = m.exp[6_usize];
            }
        }
        40 => {
            m.exp[7_usize] = 0_u8;
            m.exp[1_usize] = m.exp[6_usize];
        }
        42 => {
            m.exp[7_usize] = 0_u8;
            m.exp[2_usize] = m.exp[6_usize];
        }
        47 => {}
        _ => {
            m.exp[5_usize] = 0_u8;
        }
    };
}
impl Mapper121 {
    fn update_banks(&self, view: &mut MapperView<'_>) {
        let m = *self;
        let outer: u16 = u16::from((m.exp[3_usize] & 0x80) >> 2);
        let prg_mode = (m.bank_select >> 6) & 1;
        let chr_mode = (m.bank_select >> 7) & 1;
        let last: u16 = m.prg_bank_count.wrapping_sub(1);
        let slast: u16 = m.prg_bank_count.wrapping_sub(2);
        let mut slot: [u16; 4] = [0; 4];
        if prg_mode == 0 {
            slot[0_usize] = u16::from(m.bank_values[6_usize] & 0x1f);
            slot[1_usize] = u16::from(m.bank_values[7_usize] & 0x1f);
            slot[2_usize] = slast;
            slot[3_usize] = last;
        } else {
            slot[0_usize] = slast;
            slot[1_usize] = u16::from(m.bank_values[7_usize] & 0x1f);
            slot[2_usize] = u16::from(m.bank_values[6_usize] & 0x1f);
            slot[3_usize] = last;
        }
        if m.exp[5_usize] & 0x3f != 0 {
            slot[1_usize] = m.exp[2_usize] as u16;
            slot[2_usize] = m.exp[1_usize] as u16;
            slot[3_usize] = m.exp[0_usize] as u16;
        }
        let mut i: u8 = 0_u8;
        while i < 4 {
            view.load_prgrom_8k(i, slot[usize::from(i)] | outer);
            i = i.wrapping_add(1);
        }
        if m.chr_bank_count == 0 {
            return;
        }
        let chr_hi = u16::from(m.bank_select & 0x80) << 5;
        let mut v: [u8; 8] = [0; 8];
        if chr_mode == 0 {
            v[0_usize] = m.bank_values[0_usize] & 0xfe;
            v[1_usize] = m.bank_values[0_usize] | 0x1;
            v[2_usize] = m.bank_values[1_usize] & 0xfe;
            v[3_usize] = m.bank_values[1_usize] | 0x1;
            v[4_usize] = m.bank_values[2_usize];
            v[5_usize] = m.bank_values[3_usize];
            v[6_usize] = m.bank_values[4_usize];
            v[7_usize] = m.bank_values[5_usize];
        } else {
            v[0_usize] = m.bank_values[2_usize];
            v[1_usize] = m.bank_values[3_usize];
            v[2_usize] = m.bank_values[4_usize];
            v[3_usize] = m.bank_values[5_usize];
            v[4_usize] = m.bank_values[0_usize] & 0xfe;
            v[5_usize] = m.bank_values[0_usize] | 0x1;
            v[6_usize] = m.bank_values[1_usize] & 0xfe;
            v[7_usize] = m.bank_values[1_usize] | 0x1;
        }
        let mut i_0: u8 = 0_u8;
        while i_0 < 8 {
            let mut bank: u16 = v[i_0 as usize] as u16;
            if (i_0 as u16).wrapping_mul(0x400) & 0x1000 == chr_hi {
                bank |= 0x100;
            }
            view.load_chrrom_1k(i_0, bank);
            i_0 = i_0.wrapping_add(1);
        }
    }
}
impl MapperHooks for Mapper121 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper121 {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: v.rom.chr_rom_size.wrapping_mul(8),
            exp: [0; 8],
        };
        let m = &mut *self;
        m.bank_values[6] = 0;
        m.bank_values[7] = 1;
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0xe000 == 0x8000 {
            match address & 0xe003 {
                32768 => {
                    self.bank_select = data;
                    self.update_banks(v);
                    return;
                }
                32771 => {
                    let m = &mut *self;
                    m.exp[5_usize] = data;
                    mapper121_sync(m);
                    m.bank_select = data;
                    self.update_banks(v);
                    return;
                }
                32769 => {
                    let m = &mut *self;
                    m.exp[6_usize] = mapper121_reverse5(data);
                    if m.exp[7_usize] == 0 {
                        mapper121_sync(m);
                    }
                    m.bank_values[usize::from(m.bank_select & 0x7)] = data;
                    self.update_banks(v);
                    return;
                }
                _ => return,
            }
        }
        match address & 0xe001 {
            40960 => {
                self.mirroring = data & 1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(if self.mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    });
                }
            }
            49152 => {
                self.irq_latch = data;
            }
            49153 => {
                self.irq_reload = 1_u8;
            }
            57344 => {
                self.irq_enabled = 0_u8;
                v.cpu.irq_pending = 0_u8;
            }
            57345 => {
                self.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }

    fn apu(&mut self, _v: &mut MapperView<'_>, address: u16, data: u8) {
        if !(0x5000..=0x5fff).contains(&address) {
            return;
        }
        self.exp[4_usize] = MAPPER121_PROT_ARRAY[usize::from(data & 0x3)];
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        if !(0x5000..=0x5fff).contains(&address) {
            return 0_u8;
        }
        self.exp[4_usize]
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &mut *self;
        if m.irq_counter == 0 || m.irq_reload != 0 {
            m.irq_counter = m.irq_latch;
        } else {
            m.irq_counter = m.irq_counter.wrapping_sub(1);
        }
        if self.irq_counter == 0 && self.irq_enabled != 0 {
            v.irq();
        }
        self.irq_reload = 0_u8;
    }
}
pub fn nes_mapper121_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    NES_OK
}
