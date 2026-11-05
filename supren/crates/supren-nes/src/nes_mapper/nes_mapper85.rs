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
pub struct Mapper85 {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_VRC7: i32 = 5_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper85 {
    fn set_chr_bank(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_1k(slot, bank as u16);
        } else {
            v.chr_offsets[slot as usize] = u32::from(bank & 7) * 1024;
            v.ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
        };
    }
    fn irq_tick(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        m.irq_counter = m.irq_counter.wrapping_add(1);
        if self.irq_counter & 0x100 != 0 {
            let m = &mut *self;
            m.irq_counter = m.irq_latch as u16;
            v.irq();
        }
    }
}
impl MapperHooks for Mapper85 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper85 {
            prg: [0; 3],
            chr: [0; 8],
            mirror: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_enable: 0,
            irq_enable_ack: 0,
            irq_cycle_mode: 0,
            irq_cycle_accum: 0,
        };
        let prg_banks = v.rom.prg_rom_size.wrapping_mul(2);
        for slot in 0..3 {
            v.load_prgrom_8k(slot, 0);
        }
        v.load_prgrom_8k(3, prg_banks.wrapping_sub(1));
        for slot in 0..8 {
            self.set_chr_bank(v, slot, 0);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(NES_MIRROR_VERTICAL);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, mut address: u16, data: u8) {
        if address & 0x10 != 0 && address & 0xf010 != 0x9010 {
            address = (address | 0x8) & !0x10;
        }
        if (0xa000..=0xdfff).contains(&address) {
            let idx: u8 = ((address >> 14) & 1)
                .wrapping_mul(2)
                .wrapping_add((address >> 12) & 1)
                .wrapping_mul(2)
                .wrapping_add((address >> 3) & 1) as u8;
            self.chr[idx as usize] = data;
            self.set_chr_bank(v, idx, self.chr[idx as usize]);
            return;
        }
        match address & 0xf038 {
            32768 => {
                self.prg[0_usize] = data;
                v.load_prgrom_8k(0_u8, self.prg[0_usize] as u16);
            }
            32776 => {
                self.prg[1_usize] = data;
                v.load_prgrom_8k(1_u8, self.prg[1_usize] as u16);
            }
            36864 => {
                self.prg[2_usize] = data;
                v.load_prgrom_8k(2_u8, self.prg[2_usize] as u16);
            }
            36880 | 36912 => {
                v.expansion_write(address, data);
            }
            57344 => {
                v.expansion_write(address, data);
                self.mirror = data & 0x3;
                if v.rom.four_screen == 0 {
                    v.screen_mirrors(VRC7_MIRROR_TABLE[self.mirror as usize]);
                }
            }
            57352 => {
                self.irq_latch = data;
            }
            61440 => {
                let m = &mut *self;
                m.irq_cycle_accum = 0_u16;
                m.irq_cycle_mode = data & 0x4;
                m.irq_enable = data & 0x2;
                m.irq_enable_ack = data & 0x1;
                if data & 0x2 != 0 {
                    let m = &mut *self;
                    m.irq_counter = m.irq_latch as u16;
                }
                v.cpu.irq_pending = 0_u8;
            }
            61448 => {
                v.cpu.irq_pending = 0_u8;
                let m = &mut *self;
                m.irq_enable = m.irq_enable_ack;
            }
            _ => {}
        };
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, mut cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        if self.irq_cycle_mode != 0 {
            loop {
                let fresh0 = cycles;
                cycles = cycles.wrapping_sub(1);
                if !(fresh0 != 0) {
                    break;
                }
                self.irq_tick(v);
            }
            return;
        }
        let m = &mut *self;
        m.irq_cycle_accum = m.irq_cycle_accum.wrapping_add(cycles.wrapping_mul(3));
        while self.irq_cycle_accum >= 341 {
            let m = &mut *self;
            m.irq_cycle_accum = m.irq_cycle_accum.wrapping_sub(341);
            self.irq_tick(v);
        }
    }
}
static VRC7_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub fn nes_mapper85_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_audio = NES_APU_EXP_VRC7 as u8;
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    NES_OK
}
