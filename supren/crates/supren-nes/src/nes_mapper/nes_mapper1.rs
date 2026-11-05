/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::{Machine, RomInfo};

pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;

/// MMC1: its registers.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper1 {
    pub shift: u8,
    pub shift_count: u8,
    pub prg_bank: u8,
    pub chr_bank0: u8,
    pub chr_bank1: u8,
    pub control: u8,
}

#[inline(always)]
const fn control_m(control: u8) -> u8 {
    control & 0x03
}

#[inline(always)]
const fn control_p(control: u8) -> u8 {
    (control >> 2) & 0x03
}

#[inline(always)]
const fn control_c(control: u8) -> u8 {
    (control >> 4) & 0x01
}
pub const NES_OK: i32 = 0_i32;
static NES_MAPPER1_MIRROR_TABLE: [u32; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
];

impl Mapper1 {
    #[inline]
    fn apply_prgbank(&self, v: &mut MapperView<'_>) {
        let surom: bool = v.rom.chr_rom_size == 0 && v.rom.prg_rom_size > 16;
        let half_base: u16 = if surom && self.chr_bank0 & 0x10 != 0 {
            16
        } else {
            0
        };
        let half_last: u16 = if surom {
            half_base + 15
        } else {
            v.rom.prg_rom_size - 1
        };
        let bankid: u16 = half_base + (self.prg_bank & 0x0f) as u16;
        match control_p(self.control) {
            0 | 1 => {
                v.load_prgrom_32k(0_u8, (half_base + (self.prg_bank & 0x0e) as u16) >> 1);
            }
            2 => {
                v.load_prgrom_16k(0_u8, half_base);
                v.load_prgrom_16k(1_u8, bankid);
            }
            3 => {
                v.load_prgrom_16k(0_u8, bankid);
                v.load_prgrom_16k(1_u8, half_last);
            }
            _ => {}
        };
    }
    #[inline]
    fn apply_chrbank(v: &mut MapperView<'_>, window: u8, bank: u8) {
        if v.rom.chr_rom_size == 0 {
            let first: u16 = ((bank & 1) as u16) * 4;
            let mut i: u16 = 0;
            while i < 4 {
                let slot = window as usize * 4 + i as usize;
                let offset = 1024u32 * (first + i) as u32;
                v.chr_offsets[slot] = offset;
                v.ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
                i += 1;
            }
        } else {
            v.load_chrrom_4k(window, bank as u16);
        }
    }
    #[inline]
    fn apply_chr(&self, v: &mut MapperView<'_>) {
        if control_c(self.control) != 0 {
            Self::apply_chrbank(v, 0, self.chr_bank0);
            Self::apply_chrbank(v, 1, self.chr_bank1);
        } else {
            if v.rom.chr_rom_size == 0 {
                for slot in 0..8 {
                    v.chr_offsets[slot] = slot as u32 * 1024;
                    v.ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
                }
            } else {
                v.load_chrrom_8k(0, (self.chr_bank0 >> 1) as u16);
            }
        }
    }
    #[inline]
    fn write_control(&mut self, v: &mut MapperView<'_>, data: u8) {
        let old_p: u8 = control_p(self.control);
        self.control = data;
        let mirror_type = NES_MAPPER1_MIRROR_TABLE[usize::from(control_m(self.control))];
        v.screen_mirrors(mirror_type);
        if control_p(self.control) != old_p {
            self.apply_prgbank(v);
        }
        self.apply_chr(v);
    }
    #[inline]
    fn write_chrbank0(&mut self, v: &mut MapperView<'_>) {
        self.chr_bank0 = self.shift & 0x1f;
        self.apply_chr(v);
        if v.rom.chr_rom_size == 0 && v.rom.prg_rom_size > 16 {
            self.apply_prgbank(v);
        }
    }
    #[inline]
    fn write_chrbank1(&mut self, v: &mut MapperView<'_>) {
        self.chr_bank1 = self.shift & 0x1f;
        self.apply_chr(v);
    }
    #[inline]
    fn write_prgbank(&mut self, v: &mut MapperView<'_>) {
        self.prg_bank = self.shift & 0x1f;
        self.apply_prgbank(v);
    }
    /// Whether PRG RAM at $6000 is enabled.
    pub(crate) fn wram_enabled(&self, rom: &RomInfo) -> bool {
        if self.prg_bank & 0x10 != 0 {
            return false;
        }
        if rom.chr_rom_size == 0 && rom.prg_rom_size <= 16 && self.chr_bank0 & 0x10 != 0 {
            return false;
        }
        true
    }
    #[inline]
    fn write_register(&mut self, v: &mut MapperView<'_>, address: u16) {
        match (address & 0x7fff) >> 13 {
            0 => {
                self.write_control(v, self.shift);
            }
            1 => {
                self.write_chrbank0(v);
            }
            2 => {
                self.write_chrbank1(v);
            }
            3 => {
                self.write_prgbank(v);
            }
            _ => {}
        };
    }
}

impl MapperHooks for Mapper1 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Self {
            shift: 0,
            shift_count: 0,
            prg_bank: 0,
            chr_bank0: 0,
            chr_bank1: 0,
            control: 0,
        };
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        v.load_chrrom_8k(0_u8, 0_u16);
        self.shift = if v.rom.mmc1_strict != 0 { 0 } else { 0x10 };
        // Keep existing global-last-bank reset/vector mapping by selecting upper 256 KB half.
        if v.rom.chr_rom_size == 0 && v.rom.prg_rom_size > 16 {
            self.chr_bank0 = 0x10;
        }
        self.control = 0xc_u8;
        self.apply_prgbank(v);
        self.apply_chr(v);
    }
    fn write(&mut self, v: &mut MapperView<'_>, write_addr: u16, data: u8) {
        let strict: u8 = v.rom.mmc1_strict;
        if !(data & 0x80 == 0 && v.cpu.write_burst > 1) {
            if data & 0x80 != 0 {
                self.shift = if strict != 0 { 0 } else { 0x10 };
                self.shift_count = 0_u8;
                self.control |= 0x0c;
                let mirror_type = NES_MAPPER1_MIRROR_TABLE[usize::from(control_m(self.control))];
                v.screen_mirrors(mirror_type);
                self.apply_prgbank(v);
            } else {
                let finished = if strict != 0 {
                    self.shift_count = self.shift_count.wrapping_add(1);
                    self.shift_count == 5
                } else {
                    self.shift & 1 != 0
                };
                self.shift >>= 1;
                self.shift |= (data & 1) << 4;
                if finished {
                    self.write_register(v, write_addr);
                    self.shift = if strict != 0 { 0 } else { 0x10 };
                    self.shift_count = 0_u8;
                }
            }
        }
    }
}

pub fn nes_mapper1_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}

#[cfg(test)]
mod host_chr_window_tests {
    use super::Mapper1;
    use crate::{bus::BusHost, nes};

    fn unused_prg_read(_data: &mut (), _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    fn unused_ram_read(_data: &mut (), _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    fn unused_ram_write(_data: &mut (), _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }
    fn unused_chr_read(_data: &mut (), _offset: u32) -> u8 {
        panic!("unexpected CHR read")
    }
    fn unused_chr_write(_data: &mut (), _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }

    struct MapperBusHost;
    impl BusHost for MapperBusHost {
        fn prg_read(&self, offset: u32) -> u8 {
            unused_prg_read(&mut (), offset)
        }
        fn ram_read(&self, offset: u16) -> u8 {
            unused_ram_read(&mut (), offset)
        }
        fn ram_write(&self, offset: u16, value: u8) {
            unused_ram_write(&mut (), offset, value)
        }
        fn chr_read(&self, offset: u32) -> u8 {
            unused_chr_read(&mut (), offset)
        }
        fn chr_write(&self, offset: u32, value: u8) {
            unused_chr_write(&mut (), offset, value)
        }
    }
    static BUS: MapperBusHost = MapperBusHost;

    #[test]
    fn host_chr_ram_keeps_both_mmc1_windows_as_offsets() {
        let mut context = nes::nes_init();
        context.bus.host = &BUS;

        let (_, mut view) = context.mapper_parts();
        Mapper1::apply_chrbank(&mut view, 0, 1);
        Mapper1::apply_chrbank(&mut view, 1, 0);

        for index in 0..4 {
            assert_eq!(context.chr_offsets[index], 4096 + index as u32 * 1024);
            assert!(context.ppu.banks.pattern[index] == crate::nes::PpuPatternBank::Delegated);
        }
        for index in 0..4 {
            let slot = index + 4;
            assert_eq!(context.chr_offsets[slot], index as u32 * 1024);
            assert!(context.ppu.banks.pattern[slot] == crate::nes::PpuPatternBank::Delegated);
        }

        nes::nes_deinit(context);
    }
}
