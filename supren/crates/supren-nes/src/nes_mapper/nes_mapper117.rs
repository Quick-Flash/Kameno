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
pub struct Mapper117 {
    pub prg: [u8; 4],
    pub chr: [u8; 8],
    pub irq_reload_value: u8,
    pub irq_counter: u8,
    pub irq_enabled: u8,
    pub irq_enabled_alt: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper117 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let state = *self;
        let mut slot: u8 = 0_u8;
        while slot < 4 {
            v.load_prgrom_8k(slot, state.prg[slot as usize] as u16);
            slot = slot.wrapping_add(1);
        }
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        let state = *self;
        if state.chr_bank_count == 0 {
            return;
        }
        let mut slot: u8 = 0_u8;
        while slot < 8 {
            v.load_chrrom_1k(
                slot,
                u16::from(state.chr[slot as usize]) % state.chr_bank_count,
            );
            slot = slot.wrapping_add(1);
        }
    }
}
impl MapperHooks for Mapper117 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let prg_bank_count = v.rom.prg_rom_size.wrapping_mul(2);
        let chr_bank_count = v.rom.chr_rom_size.wrapping_mul(8);
        let state = &mut *self;
        *state = Mapper117 {
            prg: [0; 4],
            chr: [0; 8],
            irq_reload_value: 0,
            irq_counter: 0,
            irq_enabled: 0,
            irq_enabled_alt: 0,
            prg_bank_count,
            chr_bank_count,
        };
        if state.prg_bank_count >= 4 {
            let first: u16 = state.prg_bank_count.wrapping_sub(4);
            let mut slot: u8 = 0_u8;
            while slot < 4 {
                state.prg[slot as usize] = first.wrapping_add(u16::from(slot)) as u8;
                slot = slot.wrapping_add(1);
            }
        }
        if v.rom.chr_rom_size == 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        self.update_prg(v);
        self.update_chr(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if (0x8000..=0x8003).contains(&address) {
            self.prg[usize::from(address & 0x3)] = data;
            self.update_prg(v);
            return;
        }
        if (0xa000..=0xa007).contains(&address) {
            self.chr[usize::from(address & 0x7)] = data;
            self.update_chr(v);
            return;
        }
        if (0xc000..=0xe000).contains(&address) {
            match address & 0xe003 {
                49153 => {
                    self.irq_reload_value = data;
                }
                49154 => {
                    v.cpu.irq_pending = 0_u8;
                }
                49155 => {
                    let m = &mut *self;
                    m.irq_counter = m.irq_reload_value;
                    m.irq_enabled_alt = 1_u8;
                }
                57344 => {
                    self.irq_enabled = data & 0x1;
                    v.cpu.irq_pending = 0_u8;
                }
                _ => {}
            }
            return;
        }
        if address == 0xd000 && v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if data & 0x1 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                }) as u32,
            );
        }
    }

    fn hsync(&mut self, v: &mut MapperView<'_>) {
        if !v.ppu.mask.show_background() && !v.ppu.mask.show_sprites() {
            return;
        }
        let m = &mut *self;
        if m.irq_enabled == 0 || m.irq_enabled_alt == 0 || m.irq_counter == 0 {
            return;
        }
        m.irq_counter = m.irq_counter.wrapping_sub(1);
        if self.irq_counter == 0 {
            self.irq_enabled_alt = 0_u8;
            v.irq();
        }
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_prg(v);
        self.update_chr(v);
    }
}
pub fn nes_mapper117_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
