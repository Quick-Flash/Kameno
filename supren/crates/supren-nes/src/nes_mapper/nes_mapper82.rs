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
pub struct Mapper82 {
    pub chr: [u8; 6],
    pub ram_permission: [u8; 3],
    pub chr_mode: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper82 {
    fn update_chr(&self, v: &mut MapperView<'_>) {
        let r = *self;
        if v.rom.chr_rom_size == 0 {
            return;
        }
        if r.chr_mode == 0 {
            v.load_chrrom_1k(0_u8, (r.chr[0_usize] as u32 & 0xfe_u32) as u8 as u16);
            v.load_chrrom_1k(
                1_u8,
                (r.chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            );
            v.load_chrrom_1k(2_u8, (r.chr[1_usize] as u32 & 0xfe_u32) as u8 as u16);
            v.load_chrrom_1k(
                3_u8,
                (r.chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            );
            v.load_chrrom_1k(4_u8, r.chr[2_usize] as u16);
            v.load_chrrom_1k(5_u8, r.chr[3_usize] as u16);
            v.load_chrrom_1k(6_u8, r.chr[4_usize] as u16);
            v.load_chrrom_1k(7_u8, r.chr[5_usize] as u16);
        } else {
            v.load_chrrom_1k(0_u8, r.chr[2_usize] as u16);
            v.load_chrrom_1k(1_u8, r.chr[3_usize] as u16);
            v.load_chrrom_1k(2_u8, r.chr[4_usize] as u16);
            v.load_chrrom_1k(3_u8, r.chr[5_usize] as u16);
            v.load_chrrom_1k(4_u8, (r.chr[0_usize] as u32 & 0xfe_u32) as u8 as u16);
            v.load_chrrom_1k(
                5_u8,
                (r.chr[0_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            );
            v.load_chrrom_1k(6_u8, (r.chr[1_usize] as u32 & 0xfe_u32) as u8 as u16);
            v.load_chrrom_1k(
                7_u8,
                (r.chr[1_usize] as u32 & 0xfe_u32).wrapping_add(1_u32) as u8 as u16,
            );
        };
    }
}
impl MapperHooks for Mapper82 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper82 {
            chr: [0; 6],
            ram_permission: [0; 3],
            chr_mode: 0,
        };
        let prg_banks: u8 = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 0_u16);
        v.load_prgrom_8k(2_u8, 0_u16);
        v.load_prgrom_8k(3_u8, u16::from(prg_banks.wrapping_sub(1)));
        self.update_chr(v);
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address {
            32496..=32501 => {
                self.chr[usize::from(address & 0x7)] = data;
                self.update_chr(v);
            }
            32502 => {
                self.chr_mode = (data >> 1) & 0x1;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(
                        (if data & 0x1 != 0 {
                            NES_MIRROR_VERTICAL as i32
                        } else {
                            NES_MIRROR_HORIZONTAL as i32
                        }) as u32,
                    );
                }
                self.update_chr(v);
            }
            32503..=32505 => {
                self.ram_permission
                    [((address as u32).wrapping_sub(0x7ef7_u32) & 0x3_u32) as usize] = data;
            }
            32506 => {
                v.load_prgrom_8k(0_u8, u16::from(data >> 2));
            }
            32507 => {
                v.load_prgrom_8k(1_u8, u16::from(data >> 2));
            }
            32508 => {
                v.load_prgrom_8k(2_u8, u16::from(data >> 2));
            }
            _ => {}
        };
    }
}
pub fn nes_mapper82_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
