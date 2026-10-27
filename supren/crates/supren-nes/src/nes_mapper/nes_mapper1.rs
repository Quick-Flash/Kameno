/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::nes_memset;
#[cfg(not(target_os = "none"))]
use crate::nes_default::{nes_free, nes_malloc};

#[cfg(not(target_os = "none"))]
use crate::nes_mapper::nes_mapper_register_alloc;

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
    pub c2rust_unnamed: C2RustUnnamed_51,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_51 {
    pub control: C2RustUnnamed_52,
    pub control_byte: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(transparent)]
pub struct C2RustUnnamed_52(pub u8);

impl C2RustUnnamed_52 {
    #[inline(always)]
    pub const fn M(self) -> u8 {
        self.0 & 0x03
    }

    #[inline(always)]
    pub const fn P(self) -> u8 {
        (self.0 >> 2) & 0x03
    }

    #[inline(always)]
    pub const fn C(self) -> u8 {
        (self.0 >> 4) & 0x01
    }
}
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
static mut nes_mapper1_mirror_table: [u32; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_deinit")
)]
#[cfg(not(target_os = "none"))]
unsafe fn nes_mapper_deinit(mut nes: *mut nes) {
    if !(*nes).owned_storage {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
        if !(*nes).nes_rom.sram.is_null() {
            nes_free((*nes).nes_rom.sram as *mut ());
            (*nes).nes_rom.sram = ::core::ptr::null_mut::<u8>();
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_init")
)]
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        #[cfg(not(target_os = "none"))]
        {
            (*nes).nes_mapper.mapper_register =
                nes_mapper_register_alloc(nes, ::core::mem::size_of::<mapper1_register_t>() as u16);
        }
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    #[cfg(not(target_os = "none"))]
    if !(*nes).owned_storage && (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, (*nes).nes_rom.prg_rom_size.wrapping_sub(1));
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    nes_memset(
        r as *mut (),
        0_i32,
        ::core::mem::size_of::<mapper1_register_t>() as usize,
    );
    (*r).shift = if (*nes).nes_rom.mmc1_strict != 0 {
        0
    } else {
        0x10
    };
    // Keep existing global-last-bank reset/vector mapping by selecting upper 256 KB half.
    if (*nes).nes_rom.chr_rom_size == 0 && (*nes).nes_rom.prg_rom_size > 16 {
        (*r).chr_bank0 = 0x10;
    }
    (*r).c2rust_unnamed.control_byte = 0xc_u8;
    nes_mapper_apply_prgbank(nes);
    nes_mapper_apply_chr(nes);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_prgbank")
)]
unsafe fn nes_mapper_apply_prgbank(mut nes: *mut nes) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let surom: bool = (*nes).nes_rom.chr_rom_size == 0 && (*nes).nes_rom.prg_rom_size > 16;
    let half_base: u16 = if surom && (*r).chr_bank0 & 0x10 != 0 {
        16
    } else {
        0
    };
    let half_last: u16 = if surom {
        half_base + 15
    } else {
        (*nes).nes_rom.prg_rom_size - 1
    };
    let bankid: u16 = half_base + ((*r).prg_bank & 0x0f) as u16;
    match (*r).c2rust_unnamed.control.P() {
        0 | 1 => {
            nes_load_prgrom_32k(nes, 0_u8, (half_base + ((*r).prg_bank & 0x0e) as u16) >> 1);
        }
        2 => {
            nes_load_prgrom_16k(nes, 0_u8, half_base);
            nes_load_prgrom_16k(nes, 1_u8, bankid);
        }
        3 => {
            nes_load_prgrom_16k(nes, 0_u8, bankid);
            nes_load_prgrom_16k(nes, 1_u8, half_last);
        }
        _ => {}
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chrbank")
)]
unsafe fn nes_mapper_apply_chrbank(mut nes: *mut nes, window: u8, bank: u8) {
    if (*nes).nes_rom.chr_rom_size == 0 {
        let first: u16 = ((bank & 1) as u16) * 4;
        let mut i: u16 = 0;
        while i < 4 {
            let slot = window as usize * 4 + i as usize;
            let offset = 1024u32 * (first + i) as u32;
            (*nes).chr_offsets[slot] = offset;
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot] =
                if (*nes).bus.table.is_some() {
                    ::core::ptr::null_mut()
                } else {
                    (*nes).nes_rom.chr_rom.add(offset as usize)
                };
            i += 1;
        }
    } else {
        nes_load_chrrom_4k(nes, window, bank as u16);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chr")
)]
unsafe fn nes_mapper_apply_chr(mut nes: *mut nes) {
    let r: *mut mapper1_register_t = (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    if (*r).c2rust_unnamed.control.C() != 0 {
        nes_mapper_apply_chrbank(nes, 0, (*r).chr_bank0);
        nes_mapper_apply_chrbank(nes, 1, (*r).chr_bank1);
    } else {
        nes_load_chrrom_8k(nes, 0, ((*r).chr_bank0 >> 1) as u16);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_control")
)]
unsafe fn nes_mapper_write_control(mut nes: *mut nes, mut data: u8) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let old_p: u8 = (*r).c2rust_unnamed.control.P();
    (*r).c2rust_unnamed.control_byte = data;
    nes_ppu_screen_mirrors(
        nes,
        nes_mapper1_mirror_table[usize::from((*r).c2rust_unnamed.control.M())],
    );
    if (*r).c2rust_unnamed.control.P() != old_p {
        nes_mapper_apply_prgbank(nes);
    }
    nes_mapper_apply_chr(nes);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_chrbank0")
)]
unsafe fn nes_mapper_write_chrbank0(mut nes: *mut nes) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    (*r).chr_bank0 = (*r).shift & 0x1f;
    nes_mapper_apply_chr(nes);
    if (*nes).nes_rom.chr_rom_size == 0 && (*nes).nes_rom.prg_rom_size > 16 {
        nes_mapper_apply_prgbank(nes);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_chrbank1")
)]
unsafe fn nes_mapper_write_chrbank1(mut nes: *mut nes) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    (*r).chr_bank1 = (*r).shift & 0x1f;
    nes_mapper_apply_chr(nes);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_prgbank")
)]
unsafe fn nes_mapper_write_prgbank(mut nes: *mut nes) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    (*r).prg_bank = (*r).shift & 0x1f;
    nes_mapper_apply_prgbank(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_wram_enabled")
)]
pub(crate) unsafe fn nes_mapper1_wram_enabled(mut nes: *mut nes) -> u8 {
    let r: *mut mapper1_register_t = (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    if (*r).prg_bank & 0x10 != 0 {
        return 0;
    }
    if (*nes).nes_rom.chr_rom_size == 0
        && (*nes).nes_rom.prg_rom_size <= 16
        && (*r).chr_bank0 & 0x10 != 0
    {
        return 0;
    }
    1
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_register")
)]
unsafe fn nes_mapper_write_register(mut nes: *mut nes, mut address: u16) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    match (address & 0x7fff) >> 13 {
        0 => {
            nes_mapper_write_control(nes, (*r).shift);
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write")
)]
unsafe fn nes_mapper_write(mut nes: *mut nes, mut write_addr: u16, mut data: u8) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let strict: u8 = (*nes).nes_rom.mmc1_strict;
    if !(data & 0x80 == 0 && (*nes).nes_cpu.write_burst > 1) {
        if data & 0x80 != 0 {
            (*r).shift = if strict != 0 { 0 } else { 0x10 };
            (*r).shift_count = 0_u8;
            (*r).c2rust_unnamed.control_byte |= 0x0c;
            nes_ppu_screen_mirrors(
                nes,
                nes_mapper1_mirror_table[usize::from((*r).c2rust_unnamed.control.M())],
            );
            nes_mapper_apply_prgbank(nes);
        } else {
            let finished = if strict != 0 {
                (*r).shift_count = (*r).shift_count.wrapping_add(1);
                (*r).shift_count == 5
            } else {
                (*r).shift & 1 != 0
            };
            (*r).shift >>= 1;
            (*r).shift |= (data & 1) << 4;
            if finished {
                nes_mapper_write_register(nes, write_addr);
                (*r).shift = if strict != 0 { 0 } else { 0x10 };
                (*r).shift_count = 0_u8;
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_init")
)]
pub unsafe fn nes_mapper1_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    #[cfg(not(target_os = "none"))]
    {
        (*nes).nes_mapper.mapper_deinit = Some(nes_mapper_deinit as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    }
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}

#[cfg(test)]
mod host_chr_window_tests {
    use super::nes_mapper_apply_chrbank;
    use crate::{bus::BusVtable, nes};

    unsafe fn unused_prg_read(_data: *mut (), _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    unsafe fn unused_ram_read(_data: *mut (), _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    unsafe fn unused_ram_write(_data: *mut (), _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }
    unsafe fn unused_chr_read(_data: *mut (), _offset: u32) -> u8 {
        panic!("unexpected CHR read")
    }
    unsafe fn unused_chr_write(_data: *mut (), _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }

    unsafe fn read_chr_row(data: *mut (), offset: u32) -> u16 {
        u16::from(unused_chr_read(data, offset))
            | (u16::from(unused_chr_read(data, offset + 8)) << 8)
    }
    static BUS: BusVtable = BusVtable {
        prg_read: unused_prg_read,
        ram_read: unused_ram_read,
        ram_write: unused_ram_write,
        chr_read: unused_chr_read,
        chr_read_row: read_chr_row,
        chr_write: unused_chr_write,
    };

    #[test]
    fn host_chr_ram_keeps_both_mmc1_windows_as_offsets() {
        unsafe {
            let context = nes::nes_init();
            assert!(!context.is_null());
            (*context).bus.table = Some(&BUS);

            nes_mapper_apply_chrbank(context, 0, 1);
            nes_mapper_apply_chrbank(context, 1, 0);

            for index in 0..4 {
                assert_eq!((*context).chr_offsets[index], 4096 + index as u32 * 1024);
                assert!((*context)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .pattern_table[index]
                    .is_null());
            }
            for index in 0..4 {
                let slot = index + 4;
                assert_eq!((*context).chr_offsets[slot], index as u32 * 1024);
                assert!((*context)
                    .nes_ppu
                    .c2rust_unnamed_7
                    .c2rust_unnamed
                    .pattern_table[slot]
                    .is_null());
            }

            nes::nes_deinit(context);
        }
    }
}
