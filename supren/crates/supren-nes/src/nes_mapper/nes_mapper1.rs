/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use ::c2rust_bitfields;
extern "C" {
    fn nes_malloc(num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void;
    fn nes_free(address: *mut ::core::ffi::c_void);
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_ppu_screen_mirrors(nes: *mut nes_t, mirror_type: nes_mirror_type_t);
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
    fn nes_load_prgrom_16k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_prgrom_32k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_4k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type size_t = usize;
pub type nes = crate::nes::nes;
pub type nes_mapper_t = crate::nes::nes_mapper_t;
pub type nes_t = nes;
pub type nes_state_reader_t = nes_state_reader;
pub type nes_state_reader = crate::nes::nes_state_reader;
pub type nes_state_writer_t = nes_state_writer;
pub type nes_state_writer = crate::nes::nes_state_writer;
pub type nes_apu_t = nes_apu;
pub type nes_apu = crate::nes::nes_apu;
pub type nes_apu_exp_t = crate::nes::nes_apu_exp_t;
pub type vrc7_t = crate::nes::vrc7_t;
pub type vrc7_slot_t = crate::nes::vrc7_slot_t;
pub type nes_apu_mmc5_square_t = crate::nes::nes_apu_mmc5_square_t;
pub type C2RustUnnamed = crate::nes::C2RustUnnamed;
pub type C2RustUnnamed_0 = crate::nes::C2RustUnnamed_0;
pub type C2RustUnnamed_1 = crate::nes::C2RustUnnamed_1;
pub type C2RustUnnamed_2 = crate::nes::C2RustUnnamed_2;
pub type C2RustUnnamed_3 = crate::nes::C2RustUnnamed_3;
pub type C2RustUnnamed_4 = crate::nes::C2RustUnnamed_4;
pub type dmc_t = crate::nes::dmc_t;
pub type C2RustUnnamed_5 = crate::nes::C2RustUnnamed_5;
pub type C2RustUnnamed_6 = crate::nes::C2RustUnnamed_6;
pub type C2RustUnnamed_7 = crate::nes::C2RustUnnamed_7;
pub type C2RustUnnamed_8 = crate::nes::C2RustUnnamed_8;
pub type noise_t = crate::nes::noise_t;
pub type C2RustUnnamed_9 = crate::nes::C2RustUnnamed_9;
pub type C2RustUnnamed_10 = crate::nes::C2RustUnnamed_10;
pub type C2RustUnnamed_11 = crate::nes::C2RustUnnamed_11;
pub type C2RustUnnamed_12 = crate::nes::C2RustUnnamed_12;
pub type C2RustUnnamed_13 = crate::nes::C2RustUnnamed_13;
pub type C2RustUnnamed_14 = crate::nes::C2RustUnnamed_14;
pub type C2RustUnnamed_15 = crate::nes::C2RustUnnamed_15;
pub type C2RustUnnamed_16 = crate::nes::C2RustUnnamed_16;
pub type triangle_t = crate::nes::triangle_t;
pub type C2RustUnnamed_17 = crate::nes::C2RustUnnamed_17;
pub type C2RustUnnamed_18 = crate::nes::C2RustUnnamed_18;
pub type C2RustUnnamed_19 = crate::nes::C2RustUnnamed_19;
pub type C2RustUnnamed_20 = crate::nes::C2RustUnnamed_20;
pub type pulse_t = crate::nes::pulse_t;
pub type C2RustUnnamed_21 = crate::nes::C2RustUnnamed_21;
pub type C2RustUnnamed_22 = crate::nes::C2RustUnnamed_22;
pub type C2RustUnnamed_23 = crate::nes::C2RustUnnamed_23;
pub type C2RustUnnamed_24 = crate::nes::C2RustUnnamed_24;
pub type C2RustUnnamed_25 = crate::nes::C2RustUnnamed_25;
pub type C2RustUnnamed_26 = crate::nes::C2RustUnnamed_26;
pub type nes_timing_t = crate::nes::nes_timing_t;
pub type nes_ppu_t = nes_ppu;
pub type nes_ppu = crate::nes::nes_ppu;
pub type C2RustUnnamed_27 = crate::nes::C2RustUnnamed_27;
pub type C2RustUnnamed_28 = crate::nes::C2RustUnnamed_28;
pub type C2RustUnnamed_29 = crate::nes::C2RustUnnamed_29;
pub type C2RustUnnamed_30 = crate::nes::C2RustUnnamed_30;
pub type C2RustUnnamed_31 = crate::nes::C2RustUnnamed_31;
pub type sprite_info_t = crate::nes::sprite_info_t;
pub type C2RustUnnamed_32 = crate::nes::C2RustUnnamed_32;
pub type C2RustUnnamed_33 = crate::nes::C2RustUnnamed_33;
pub type C2RustUnnamed_34 = crate::nes::C2RustUnnamed_34;
pub type C2RustUnnamed_35 = crate::nes::C2RustUnnamed_35;
pub type C2RustUnnamed_36 = crate::nes::C2RustUnnamed_36;
pub type C2RustUnnamed_37 = crate::nes::C2RustUnnamed_37;
pub type C2RustUnnamed_38 = crate::nes::C2RustUnnamed_38;
pub type C2RustUnnamed_39 = crate::nes::C2RustUnnamed_39;
pub type C2RustUnnamed_40 = crate::nes::C2RustUnnamed_40;
pub type C2RustUnnamed_41 = crate::nes::C2RustUnnamed_41;
pub type C2RustUnnamed_42 = crate::nes::C2RustUnnamed_42;
pub type C2RustUnnamed_43 = crate::nes::C2RustUnnamed_43;
pub type C2RustUnnamed_44 = crate::nes::C2RustUnnamed_44;
pub type C2RustUnnamed_45 = crate::nes::C2RustUnnamed_45;
pub type C2RustUnnamed_46 = crate::nes::C2RustUnnamed_46;
pub type nes_cpu_t = nes_cpu;
pub type nes_cpu = crate::nes::nes_cpu;
pub type nes_joypad_t = nes_joypad;
pub type nes_joypad = crate::nes::nes_joypad;
pub type C2RustUnnamed_47 = crate::nes::C2RustUnnamed_47;
pub type C2RustUnnamed_48 = crate::nes::C2RustUnnamed_48;
pub type C2RustUnnamed_49 = crate::nes::C2RustUnnamed_49;
pub type C2RustUnnamed_50 = crate::nes::C2RustUnnamed_50;
pub type nes_rom_info_t = nes_rom_info;
pub type nes_rom_info = crate::nes::nes_rom_info;
pub type nes_mirror_type_t = ::core::ffi::c_uint;
pub const NES_MIRROR_AUTO: nes_mirror_type_t = 7;
pub const NES_MIRROR_COUNT: nes_mirror_type_t = 6;
pub const NES_MIRROR_MAPPER: nes_mirror_type_t = 5;
pub const NES_MIRROR_ONE_SCREEN1: nes_mirror_type_t = 4;
pub const NES_MIRROR_ONE_SCREEN0: nes_mirror_type_t = 3;
pub const NES_MIRROR_VERTICAL: nes_mirror_type_t = 2;
pub const NES_MIRROR_HORIZONTAL: nes_mirror_type_t = 1;
pub const NES_MIRROR_FOUR_SCREEN: nes_mirror_type_t = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper1_register_t {
    pub shift: uint8_t,
    pub shift_count: uint8_t,
    pub prg_bank: uint8_t,
    pub chr_bank0: uint8_t,
    pub chr_bank1: uint8_t,
    pub c2rust_unnamed: C2RustUnnamed_51,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed_51 {
    pub control: C2RustUnnamed_52,
    pub control_byte: uint8_t,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_52 {
    #[bitfield(name = "M", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "P", ty = "uint8_t", bits = "2..=3")]
    #[bitfield(name = "C", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "5..=7")]
    pub M_P_C_c2rust_unnamed: [u8; 1],
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
static mut nes_mapper1_mirror_table: [nes_mirror_type_t; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_deinit")
)]
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
    if !(*nes).nes_rom.sram.is_null() {
        nes_free((*nes).nes_rom.sram as *mut ::core::ffi::c_void);
        (*nes).nes_rom.sram = ::core::ptr::null_mut::<uint8_t>();
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_init")
)]
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        #[cfg(not(target_os = "none"))]
        {
            (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
                nes as *mut nes_t,
                ::core::mem::size_of::<mapper1_register_t>() as uint16_t,
            );
        }
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    #[cfg(not(target_os = "none"))]
    if !(*nes).owned_storage && (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut uint8_t;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset(
                (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
                0 as ::core::ffi::c_int,
                SRAM_SIZE as size_t,
            );
        }
    }
    nes_load_prgrom_16k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    nes_load_prgrom_16k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    nes_memset(
        r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<mapper1_register_t>() as size_t,
    );
    (*r).shift = (if (*nes).nes_rom.mmc1_strict as ::core::ffi::c_int != 0 {
        0 as ::core::ffi::c_uint
    } else {
        0x10 as ::core::ffi::c_uint
    }) as uint8_t;
    // Keep existing global-last-bank reset/vector mapping by selecting upper 256 KB half.
    if (*nes).nes_rom.chr_rom_size == 0 && (*nes).nes_rom.prg_rom_size > 16 {
        (*r).chr_bank0 = 0x10;
    }
    (*r).c2rust_unnamed.control_byte = 0xc as uint8_t;
    nes_mapper_apply_prgbank(nes);
    nes_mapper_apply_chr(nes);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_prgbank")
)]
unsafe extern "C" fn nes_mapper_apply_prgbank(mut nes: *mut nes_t) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let surom: bool = (*nes).nes_rom.chr_rom_size == 0 && (*nes).nes_rom.prg_rom_size > 16;
    let half_base: uint16_t = if surom && (*r).chr_bank0 & 0x10 != 0 {
        16
    } else {
        0
    };
    let half_last: uint16_t = if surom {
        half_base + 15
    } else {
        (*nes).nes_rom.prg_rom_size - 1
    };
    let bankid: uint16_t = half_base + ((*r).prg_bank & 0x0f) as uint16_t;
    match (*r).c2rust_unnamed.control.P() as ::core::ffi::c_int {
        0 | 1 => {
            nes_load_prgrom_32k(
                nes as *mut nes_t,
                0 as uint8_t,
                (half_base + ((*r).prg_bank & 0x0e) as uint16_t) >> 1,
            );
        }
        2 => {
            nes_load_prgrom_16k(nes as *mut nes_t, 0 as uint8_t, half_base);
            nes_load_prgrom_16k(nes as *mut nes_t, 1 as uint8_t, bankid);
        }
        3 => {
            nes_load_prgrom_16k(nes as *mut nes_t, 0 as uint8_t, bankid);
            nes_load_prgrom_16k(nes as *mut nes_t, 1 as uint8_t, half_last);
        }
        _ => {}
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chrbank")
)]
unsafe extern "C" fn nes_mapper_apply_chrbank(mut nes: *mut nes_t, window: uint8_t, bank: uint8_t) {
    if (*nes).nes_rom.chr_rom_size == 0 {
        let first: uint16_t = ((bank & 1) as uint16_t) * 4;
        let mut i: uint16_t = 0;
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
        nes_load_chrrom_4k(nes as *mut nes_t, window, bank as uint16_t);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_apply_chr")
)]
unsafe extern "C" fn nes_mapper_apply_chr(mut nes: *mut nes_t) {
    let r: *mut mapper1_register_t = (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    if (*r).c2rust_unnamed.control.C() != 0 {
        nes_mapper_apply_chrbank(nes, 0, (*r).chr_bank0);
        nes_mapper_apply_chrbank(nes, 1, (*r).chr_bank1);
    } else {
        nes_load_chrrom_8k(nes as *mut nes_t, 0, ((*r).chr_bank0 >> 1) as uint16_t);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_control")
)]
unsafe extern "C" fn nes_mapper_write_control(mut nes: *mut nes_t, mut data: uint8_t) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let old_p: uint8_t = (*r).c2rust_unnamed.control.P();
    (*r).c2rust_unnamed.control_byte = data;
    nes_ppu_screen_mirrors(
        nes as *mut nes_t,
        nes_mapper1_mirror_table[(*r).c2rust_unnamed.control.M() as usize],
    );
    if (*r).c2rust_unnamed.control.P() as ::core::ffi::c_int != old_p as ::core::ffi::c_int {
        nes_mapper_apply_prgbank(nes);
    }
    nes_mapper_apply_chr(nes);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper_write_chrbank0")
)]
unsafe extern "C" fn nes_mapper_write_chrbank0(mut nes: *mut nes_t) {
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
unsafe extern "C" fn nes_mapper_write_chrbank1(mut nes: *mut nes_t) {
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
unsafe extern "C" fn nes_mapper_write_prgbank(mut nes: *mut nes_t) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    (*r).prg_bank = (*r).shift & 0x1f;
    nes_mapper_apply_prgbank(nes);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_wram_enabled")
)]
pub unsafe extern "C" fn nes_mapper1_wram_enabled(mut nes: *mut nes_t) -> uint8_t {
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
unsafe extern "C" fn nes_mapper_write_register(mut nes: *mut nes_t, mut address: uint16_t) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    match (address as ::core::ffi::c_int & 0x7fff as ::core::ffi::c_int) >> 13 as ::core::ffi::c_int
    {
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
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut write_addr: uint16_t,
    mut data: uint8_t,
) {
    let mut r: *mut mapper1_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper1_register_t;
    let strict: uint8_t = (*nes).nes_rom.mmc1_strict;
    if !((data as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        == 0 as ::core::ffi::c_uint
        && (*nes).nes_cpu.write_burst as ::core::ffi::c_uint > 1 as ::core::ffi::c_uint)
    {
        if data as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
            != 0
        {
            (*r).shift = (if strict as ::core::ffi::c_int != 0 {
                0 as ::core::ffi::c_uint
            } else {
                0x10 as ::core::ffi::c_uint
            }) as uint8_t;
            (*r).shift_count = 0 as uint8_t;
            (*r).c2rust_unnamed.control_byte = ((*r).c2rust_unnamed.control_byte
                as ::core::ffi::c_int
                | 0xc as ::core::ffi::c_int)
                as uint8_t;
            nes_ppu_screen_mirrors(
                nes as *mut nes_t,
                nes_mapper1_mirror_table[(*r).c2rust_unnamed.control.M() as usize],
            );
            nes_mapper_apply_prgbank(nes);
        } else {
            let finished: uint8_t = (if strict as ::core::ffi::c_int != 0 {
                (*r).shift_count = (*r).shift_count.wrapping_add(1);
                ((*r).shift_count as ::core::ffi::c_uint == 5 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
            } else {
                ((*r).shift as ::core::ffi::c_uint & 1 as ::core::ffi::c_uint) as uint8_t
                    as ::core::ffi::c_int
            }) as uint8_t;
            (*r).shift = ((*r).shift as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
            (*r).shift = ((*r).shift as ::core::ffi::c_int
                | (data as ::core::ffi::c_int & 1 as ::core::ffi::c_int) << 4 as ::core::ffi::c_int)
                as uint8_t;
            if finished != 0 {
                nes_mapper_write_register(nes, write_addr);
                (*r).shift = (if strict as ::core::ffi::c_int != 0 {
                    0 as ::core::ffi::c_uint
                } else {
                    0x10 as ::core::ffi::c_uint
                }) as uint8_t;
                (*r).shift_count = 0 as uint8_t;
            }
        }
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper1.nes_mapper1_init")
)]
pub unsafe extern "C" fn nes_mapper1_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    #[cfg(not(target_os = "none"))]
    {
        (*nes).nes_mapper.mapper_deinit =
            Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
                as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    }
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    return NES_OK;
}

#[cfg(test)]
mod host_chr_window_tests {
    use super::nes_mapper_apply_chrbank;
    use crate::{bus::BusVtable, nes};
    use core::ffi::c_void;

    unsafe fn unused_prg_read(_data: *mut c_void, _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }
    unsafe fn unused_ram_read(_data: *mut c_void, _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }
    unsafe fn unused_ram_write(_data: *mut c_void, _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }
    unsafe fn unused_chr_read(_data: *mut c_void, _offset: u32) -> u8 {
        panic!("unexpected CHR read")
    }
    unsafe fn unused_chr_write(_data: *mut c_void, _offset: u32, _value: u8) {
        panic!("unexpected CHR write")
    }

    static BUS: BusVtable = BusVtable {
        prg_read: unused_prg_read,
        ram_read: unused_ram_read,
        ram_write: unused_ram_write,
        chr_read: unused_chr_read,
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
