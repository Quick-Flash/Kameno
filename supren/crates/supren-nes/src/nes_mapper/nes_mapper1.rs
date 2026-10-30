/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{
    nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
};

use crate::nes_ppu::nes_ppu_screen_mirrors;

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
pub struct mapper1_register_t {
    pub shift: u8,
    pub shift_count: u8,
    pub prg_bank: u8,
    pub chr_bank0: u8,
    pub chr_bank1: u8,
    pub control: u8,
    pub chr_ram: [u8; crate::nes::INLINE_CARTRIDGE_RAM_BYTES],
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
static mut nes_mapper1_mirror_table: [u32; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_init")
)]
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper1() = mapper1_register_t {
            shift: 0,
            shift_count: 0,
            prg_bank: 0,
            chr_bank0: 0,
            chr_bank1: 0,
            control: 0,
            chr_ram: [0; crate::nes::INLINE_CARTRIDGE_RAM_BYTES],
        };
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, nes.nes_rom.prg_rom_size.wrapping_sub(1), nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        nes.nes_mapper.state.mapper1().shift = if nes.nes_rom.mmc1_strict != 0 {
            0
        } else {
            0x10
        };
        // Keep existing global-last-bank reset/vector mapping by selecting upper 256 KB half.
        if nes.nes_rom.chr_rom_size == 0 && nes.nes_rom.prg_rom_size > 16 {
            nes.nes_mapper.state.mapper1().chr_bank0 = 0x10;
        }
        nes.nes_mapper.state.mapper1().control = 0xc_u8;
        nes_mapper_apply_prgbank(nes);
        nes_mapper_apply_chr(nes);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_prgbank")
)]
unsafe fn nes_mapper_apply_prgbank(nes: &mut nes) {
    unsafe {
        let surom: bool = nes.nes_rom.chr_rom_size == 0 && nes.nes_rom.prg_rom_size > 16;
        let half_base: u16 = if surom && nes.nes_mapper.state.mapper1_ref().chr_bank0 & 0x10 != 0 {
            16
        } else {
            0
        };
        let half_last: u16 = if surom {
            half_base + 15
        } else {
            nes.nes_rom.prg_rom_size - 1
        };
        let bankid: u16 = half_base + (nes.nes_mapper.state.mapper1_ref().prg_bank & 0x0f) as u16;
        match control_p(nes.nes_mapper.state.mapper1_ref().control) {
            0 | 1 => {
                nes_load_prgrom_32k(
                    0_u8,
                    (half_base + (nes.nes_mapper.state.mapper1_ref().prg_bank & 0x0e) as u16) >> 1,
                    nes,
                );
            }
            2 => {
                nes_load_prgrom_16k(0_u8, half_base, nes);
                nes_load_prgrom_16k(1_u8, bankid, nes);
            }
            3 => {
                nes_load_prgrom_16k(0_u8, bankid, nes);
                nes_load_prgrom_16k(1_u8, half_last, nes);
            }
            _ => {}
        };
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chrbank")
)]
unsafe fn nes_mapper_apply_chrbank(nes: &mut nes, window: u8, bank: u8) {
    if nes.nes_rom.chr_rom_size == 0 {
        let first: u16 = ((bank & 1) as u16) * 4;
        let mut i: u16 = 0;
        while i < 4 {
            let slot = window as usize * 4 + i as usize;
            let offset = 1024u32 * (first + i) as u32;
            nes.chr_offsets[slot] = offset;
            nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
            i += 1;
        }
    } else {
        nes_load_chrrom_4k(window, bank as u16, nes);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chr")
)]
unsafe fn nes_mapper_apply_chr(nes: &mut nes) {
    unsafe {
        if control_c(nes.nes_mapper.state.mapper1_ref().control) != 0 {
            nes_mapper_apply_chrbank(nes, 0, nes.nes_mapper.state.mapper1_ref().chr_bank0);
            nes_mapper_apply_chrbank(nes, 1, nes.nes_mapper.state.mapper1_ref().chr_bank1);
        } else {
            if nes.nes_rom.chr_rom_size == 0 {
                for slot in 0..8 {
                    nes.chr_offsets[slot] = slot as u32 * 1024;
                    nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
                }
            } else {
                nes_load_chrrom_8k(
                    0,
                    (nes.nes_mapper.state.mapper1_ref().chr_bank0 >> 1) as u16,
                    nes,
                );
            }
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_control")
)]
unsafe fn nes_mapper_write_control(nes: &mut nes, data: u8) {
    unsafe {
        let old_p: u8 = control_p(nes.nes_mapper.state.mapper1_ref().control);
        nes.nes_mapper.state.mapper1().control = data;
        let mirror_type = nes_mapper1_mirror_table
            [usize::from(control_m(nes.nes_mapper.state.mapper1_ref().control))];
        nes_ppu_screen_mirrors(nes, mirror_type);
        if control_p(nes.nes_mapper.state.mapper1_ref().control) != old_p {
            nes_mapper_apply_prgbank(nes);
        }
        nes_mapper_apply_chr(nes);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_chrbank0")
)]
unsafe fn nes_mapper_write_chrbank0(nes: &mut nes) {
    unsafe {
        nes.nes_mapper.state.mapper1().chr_bank0 = nes.nes_mapper.state.mapper1().shift & 0x1f;
        nes_mapper_apply_chr(nes);
        if nes.nes_rom.chr_rom_size == 0 && nes.nes_rom.prg_rom_size > 16 {
            nes_mapper_apply_prgbank(nes);
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_chrbank1")
)]
unsafe fn nes_mapper_write_chrbank1(nes: &mut nes) {
    unsafe {
        nes.nes_mapper.state.mapper1().chr_bank1 = nes.nes_mapper.state.mapper1().shift & 0x1f;
        nes_mapper_apply_chr(nes);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_prgbank")
)]
unsafe fn nes_mapper_write_prgbank(nes: &mut nes) {
    unsafe {
        nes.nes_mapper.state.mapper1().prg_bank = nes.nes_mapper.state.mapper1().shift & 0x1f;
        nes_mapper_apply_prgbank(nes);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_wram_enabled")
)]
pub(crate) unsafe fn nes_mapper1_wram_enabled(nes: &mut nes) -> u8 {
    unsafe {
        if nes.nes_mapper.state.mapper1_ref().prg_bank & 0x10 != 0 {
            return 0;
        }
        if nes.nes_rom.chr_rom_size == 0
            && nes.nes_rom.prg_rom_size <= 16
            && nes.nes_mapper.state.mapper1_ref().chr_bank0 & 0x10 != 0
        {
            return 0;
        }
        1
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_register")
)]
unsafe fn nes_mapper_write_register(nes: &mut nes, address: u16) {
    unsafe {
        match (address & 0x7fff) >> 13 {
            0 => {
                nes_mapper_write_control(nes, nes.nes_mapper.state.mapper1_ref().shift);
            }
            1 => {
                nes_mapper_write_chrbank0(nes);
            }
            2 => {
                nes_mapper_write_chrbank1(nes);
            }
            3 => {
                nes_mapper_write_prgbank(nes);
            }
            _ => {}
        };
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write")
)]
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, write_addr: u16, data: u8) {
    unsafe {
        let strict: u8 = nes.nes_rom.mmc1_strict;
        if !(data & 0x80 == 0 && nes.nes_cpu.write_burst > 1) {
            if data & 0x80 != 0 {
                nes.nes_mapper.state.mapper1().shift = if strict != 0 { 0 } else { 0x10 };
                nes.nes_mapper.state.mapper1().shift_count = 0_u8;
                nes.nes_mapper.state.mapper1().control |= 0x0c;
                let mirror_type = nes_mapper1_mirror_table
                    [usize::from(control_m(nes.nes_mapper.state.mapper1_ref().control))];
                nes_ppu_screen_mirrors(nes, mirror_type);
                nes_mapper_apply_prgbank(nes);
            } else {
                let finished = if strict != 0 {
                    nes.nes_mapper.state.mapper1().shift_count =
                        nes.nes_mapper.state.mapper1().shift_count.wrapping_add(1);
                    nes.nes_mapper.state.mapper1_ref().shift_count == 5
                } else {
                    nes.nes_mapper.state.mapper1_ref().shift & 1 != 0
                };
                nes.nes_mapper.state.mapper1().shift >>= 1;
                nes.nes_mapper.state.mapper1().shift |= (data & 1) << 4;
                if finished {
                    nes_mapper_write_register(nes, write_addr);
                    nes.nes_mapper.state.mapper1().shift = if strict != 0 { 0 } else { 0x10 };
                    nes.nes_mapper.state.mapper1().shift_count = 0_u8;
                }
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_init")
)]
pub unsafe fn nes_mapper1_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M1Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M1Write);
    NES_OK
}

#[cfg(test)]
mod host_chr_window_tests {
    use super::nes_mapper_apply_chrbank;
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
        unsafe {
            let mut context = nes::nes_init();
            context.bus.host = Some(&BUS);

            nes_mapper_apply_chrbank(&mut context, 0, 1);
            nes_mapper_apply_chrbank(&mut context, 1, 0);

            for index in 0..4 {
                assert_eq!(context.chr_offsets[index], 4096 + index as u32 * 1024);
                assert!(
                    context.nes_ppu.banks.pattern[index] == crate::nes::PpuPatternBank::Delegated
                );
            }
            for index in 0..4 {
                let slot = index + 4;
                assert_eq!(context.chr_offsets[slot], index as u32 * 1024);
                assert!(
                    context.nes_ppu.banks.pattern[slot] == crate::nes::PpuPatternBank::Delegated
                );
            }

            nes::nes_deinit(context);
        }
    }
}
