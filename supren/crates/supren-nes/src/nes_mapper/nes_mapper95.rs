/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper95 {
    pub reg_select: u8,
    pub prg: [u8; 2],
    pub chr: [u8; 6],
    pub mirror_cache: [u8; 8],
    pub last_ppu_slot: u8,
    pub current_mirror: u8,
    pub in_background: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper95 {
    fn apply_mirror(&mut self, v: &mut MapperView<'_>, slot: u8) {
        let mirror: u8 = self.mirror_cache[usize::from(slot & 0x7)] & 0x1;
        if self.current_mirror == mirror {
            return;
        }
        self.current_mirror = mirror;
        let mut i: u8 = 0_u8;
        while i < 4 {
            v.ppu.banks.nametable[i as usize] = crate::nes::PpuNameBank::Vram(mirror);
            i = i.wrapping_add(1);
        }
    }
    fn sync(&mut self, v: &mut MapperView<'_>) {
        let prg_count: u16 = v.rom.prg_rom_size.wrapping_mul(2);
        v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
        v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
        v.load_prgrom_8k(
            2_u8,
            (if prg_count > 1 {
                prg_count.wrapping_sub(2) as u32
            } else {
                0_u32
            }) as u16,
        );
        v.load_prgrom_8k(
            3_u8,
            (if prg_count > 0 {
                prg_count.wrapping_sub(1) as u32
            } else {
                0_u32
            }) as u16,
        );
        self.apply_mirror(v, self.last_ppu_slot);
        if v.rom.chr_rom_size == 0 {
            return;
        }
        v.load_chrrom_1k(0_u8, u16::from(self.chr[0_usize] & 0x1e));
        v.load_chrrom_1k(1_u8, (u16::from(self.chr[0_usize]) & 0x1e).wrapping_add(1));
        v.load_chrrom_1k(2_u8, u16::from(self.chr[1_usize] & 0x1e));
        v.load_chrrom_1k(3_u8, (u16::from(self.chr[1_usize]) & 0x1e).wrapping_add(1));
        v.load_chrrom_1k(4_u8, self.chr[2_usize] as u16);
        v.load_chrrom_1k(5_u8, self.chr[3_usize] as u16);
        v.load_chrrom_1k(6_u8, self.chr[4_usize] as u16);
        v.load_chrrom_1k(7_u8, self.chr[5_usize] as u16);
    }
}
impl MapperHooks for Mapper95 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.sync(v);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper95 {
            reg_select: 0,
            prg: [0; 2],
            chr: [0; 6],
            mirror_cache: [0; 8],
            last_ppu_slot: 0,
            current_mirror: 0xff,
            in_background: 0,
        };
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0, 0);
        }
        self.sync(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address & 0xf001 {
            32768 => {
                self.reg_select = data;
            }
            32769 => match self.reg_select & 0x7 {
                0 => {
                    let m = &mut *self;
                    m.chr[0_usize] = data & 0x1f;
                    m.mirror_cache[1_usize] = (data >> 5) & 0x1;
                    m.mirror_cache[0_usize] = m.mirror_cache[1_usize];
                    self.sync(v);
                }
                1 => {
                    let m = &mut *self;
                    m.chr[1_usize] = data & 0x1f;
                    m.mirror_cache[3_usize] = (data >> 5) & 0x1;
                    m.mirror_cache[2_usize] = m.mirror_cache[3_usize];
                    self.sync(v);
                }
                2 => {
                    let m = &mut *self;
                    m.chr[2_usize] = data & 0x1f;
                    m.mirror_cache[4_usize] = (data >> 5) & 0x1;
                    self.sync(v);
                }
                3 => {
                    let m = &mut *self;
                    m.chr[3_usize] = data & 0x1f;
                    m.mirror_cache[5_usize] = (data >> 5) & 0x1;
                    self.sync(v);
                }
                4 => {
                    let m = &mut *self;
                    m.chr[4_usize] = data & 0x1f;
                    m.mirror_cache[6_usize] = (data >> 5) & 0x1;
                    self.sync(v);
                }
                5 => {
                    let m = &mut *self;
                    m.chr[5_usize] = data & 0x1f;
                    m.mirror_cache[7_usize] = (data >> 5) & 0x1;
                    self.sync(v);
                }
                6 => {
                    self.prg[0_usize] = data;
                    self.sync(v);
                }
                7 => {
                    self.prg[1_usize] = data;
                    self.sync(v);
                }
                _ => {}
            },
            _ => {}
        };
    }

    #[inline(never)]
    fn ppu(&mut self, v: &mut MapperView<'_>, address: u16) {
        if self.in_background == 0 || address >= 0x2000 {
            return;
        }
        self.last_ppu_slot = (address >> 10) as u8;
        self.apply_mirror(v, self.last_ppu_slot);
    }

    fn render_screen(&mut self, v: &mut MapperView<'_>, mode: u8) {
        self.in_background = (if mode != 0 { 1_u32 } else { 0_u32 }) as u8;
        if self.in_background != 0 {
            self.apply_mirror(v, self.last_ppu_slot);
        }
    }
}
pub fn nes_mapper95_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_ppu = Some(crate::hooks::PpuHook::Typed);
    nes.mapper.mapper_ppu_tile_min = 0_u8;
    nes.mapper.mapper_ppu_tile_max = 0xff_u8;
    nes.mapper.mapper_render_screen = Some(crate::hooks::RenderScreenHook::Typed);
    NES_OK
}
