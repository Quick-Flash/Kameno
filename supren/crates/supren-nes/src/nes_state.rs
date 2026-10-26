/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use ::c2rust_bitfields;
extern "C" {
    pub type _IO_wide_data;
    pub type _IO_codecvt;
    pub type _IO_marker;
    fn nes_memcpy(
        str1: *mut ::core::ffi::c_void,
        str2: *const ::core::ffi::c_void,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_memcmp(
        str1: *const ::core::ffi::c_void,
        str2: *const ::core::ffi::c_void,
        n: size_t,
    ) -> ::core::ffi::c_int;
    fn nes_fopen(
        filename: *const ::core::ffi::c_char,
        mode: *const ::core::ffi::c_char,
    ) -> *mut FILE;
    fn nes_fread(
        ptr: *mut ::core::ffi::c_void,
        size: size_t,
        nmemb: size_t,
        stream: *mut FILE,
    ) -> size_t;
    fn nes_fwrite(
        ptr: *const ::core::ffi::c_void,
        size: size_t,
        nmemb: size_t,
        stream: *mut FILE,
    ) -> size_t;
    fn nes_fseek(
        stream: *mut FILE,
        offset: ::core::ffi::c_long,
        whence: ::core::ffi::c_int,
    ) -> ::core::ffi::c_int;
    fn nes_fclose(stream: *mut FILE) -> ::core::ffi::c_int;
    fn nes_ftell(stream: *mut FILE) -> ::core::ffi::c_long;
    fn nes_remove(filename: *const ::core::ffi::c_char) -> ::core::ffi::c_int;
    fn nes_palette_generate(nes: *mut nes_t);
    fn nes_load_prgrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_1k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type __off_t = ::core::ffi::c_long;
pub type __off64_t = ::core::ffi::c_long;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type size_t = usize;
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct _IO_FILE {
    pub _flags: ::core::ffi::c_int,
    pub _IO_read_ptr: *mut ::core::ffi::c_char,
    pub _IO_read_end: *mut ::core::ffi::c_char,
    pub _IO_read_base: *mut ::core::ffi::c_char,
    pub _IO_write_base: *mut ::core::ffi::c_char,
    pub _IO_write_ptr: *mut ::core::ffi::c_char,
    pub _IO_write_end: *mut ::core::ffi::c_char,
    pub _IO_buf_base: *mut ::core::ffi::c_char,
    pub _IO_buf_end: *mut ::core::ffi::c_char,
    pub _IO_save_base: *mut ::core::ffi::c_char,
    pub _IO_backup_base: *mut ::core::ffi::c_char,
    pub _IO_save_end: *mut ::core::ffi::c_char,
    pub _markers: *mut _IO_marker,
    pub _chain: *mut _IO_FILE,
    pub _fileno: ::core::ffi::c_int,
    #[bitfield(name = "_flags2", ty = "::core::ffi::c_int", bits = "0..=23")]
    pub _flags2: [u8; 3],
    pub _short_backupbuf: [::core::ffi::c_char; 1],
    pub _old_offset: __off_t,
    pub _cur_column: ::core::ffi::c_ushort,
    pub _vtable_offset: ::core::ffi::c_schar,
    pub _shortbuf: [::core::ffi::c_char; 1],
    pub _lock: *mut ::core::ffi::c_void,
    pub _offset: __off64_t,
    pub _codecvt: *mut _IO_codecvt,
    pub _wide_data: *mut _IO_wide_data,
    pub _freeres_list: *mut _IO_FILE,
    pub _freeres_buf: *mut ::core::ffi::c_void,
    pub _prevchain: *mut *mut _IO_FILE,
    pub _mode: ::core::ffi::c_int,
    pub _unused3: ::core::ffi::c_int,
    pub _total_written: __uint64_t,
    pub _unused2: [::core::ffi::c_char; 8],
}
pub type _IO_lock_t = ();
pub type FILE = _IO_FILE;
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
pub type C2RustUnnamed_51 = ::core::ffi::c_uint;
pub const NES_STATE_SRC_PRIVATE: C2RustUnnamed_51 = 3;
pub const NES_STATE_SRC_VRAM: C2RustUnnamed_51 = 2;
pub const NES_STATE_SRC_RAM: C2RustUnnamed_51 = 1;
pub const NES_STATE_SRC_ROM: C2RustUnnamed_51 = 0;
pub type nes_state_header_t = nes_state_header;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_state_header {
    pub format_version: uint16_t,
    pub header_size: uint16_t,
    pub rom_crc: uint32_t,
    pub mapper: uint16_t,
    pub flags: uint8_t,
    pub payload_size: uint32_t,
    pub payload_crc: uint32_t,
}
pub const SEEK_SET: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const CHR_ROM_UNIT_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_CPU_RAM_SIZE: ::core::ffi::c_int = 0x800 as ::core::ffi::c_int;
pub const NES_PPU_VRAM_SIZE: ::core::ffi::c_int = 0x1000 as ::core::ffi::c_int;
pub const NES_PPU_OAM_SIZE: ::core::ffi::c_int = 0x100 as ::core::ffi::c_int;
pub const NES_STATE_TAG_INFO: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"INFO\0") };
pub const NES_STATE_TAG_BUS: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"BUS \0") };
pub const NES_STATE_TAG_CPU: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"CPU \0") };
pub const NES_STATE_TAG_PPU: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"PPU \0") };
pub const NES_STATE_TAG_APU: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"APU \0") };
pub const NES_STATE_TAG_MAP: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"MAP \0") };
pub const NES_STATE_TAG_SRAM: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"SRAM\0") };
pub const NES_STATE_TAG_CRAM: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"CRAM\0") };
pub const NES_STATE_TAG_END: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b"END \0") };
pub const NES_STATE_FORMAT_VERSION: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_EXT: [::core::ffi::c_char; 9] =
    unsafe { ::core::mem::transmute::<[u8; 9], [::core::ffi::c_char; 9]>(*b".nessave\0") };
pub const NES_STATE_SRAM_EXT: [::core::ffi::c_char; 5] =
    unsafe { ::core::mem::transmute::<[u8; 5], [::core::ffi::c_char; 5]>(*b".sav\0") };
pub const NES_STATE_ERR_ARG: ::core::ffi::c_int = -(2 as ::core::ffi::c_int);
pub const NES_STATE_ERR_IO: ::core::ffi::c_int = -(3 as ::core::ffi::c_int);
pub const NES_STATE_ERR_ROM: ::core::ffi::c_int = -(4 as ::core::ffi::c_int);
pub const NES_STATE_ERR_FORMAT: ::core::ffi::c_int = -(5 as ::core::ffi::c_int);
pub const NES_STATE_ERR_CRC: ::core::ffi::c_int = -(6 as ::core::ffi::c_int);
pub const NES_STATE_ERR_TRUNC: ::core::ffi::c_int = -(7 as ::core::ffi::c_int);
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const NES_STATE_HEADER_SIZE: ::core::ffi::c_int = 32 as ::core::ffi::c_int;
pub const NES_STATE_SECTION_HEADER: ::core::ffi::c_int = 12 as ::core::ffi::c_int;
pub const NES_STATE_FLAG_SRAM: ::core::ffi::c_int = 0x1 as ::core::ffi::c_int;
pub const NES_STATE_FLAG_CHRRAM: ::core::ffi::c_int = 0x2 as ::core::ffi::c_int;
pub const NES_STATE_FLAG_APU: ::core::ffi::c_int = 0x4 as ::core::ffi::c_int;
pub const NES_STATE_FLAG_PARTIAL: ::core::ffi::c_int = 0x8 as ::core::ffi::c_int;
pub const NES_STATE_VER_INFO: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_BUS: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_CPU: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_PPU: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_APU: ::core::ffi::c_int = 2 as ::core::ffi::c_int;
pub const NES_STATE_VER_MAP: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_SRAM: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NES_STATE_VER_CRAM: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
static mut NES_STATE_MAGIC: *const ::core::ffi::c_char =
    b"NESSTATE\0" as *const u8 as *const ::core::ffi::c_char;
unsafe extern "C" fn nes_state_strlen(mut s: *const ::core::ffi::c_char) -> size_t {
    let mut len: size_t = 0 as size_t;
    if s.is_null() {
        return 0 as size_t;
    }
    while *s.offset(len as isize) as ::core::ffi::c_int != '\0' as i32 {
        len = len.wrapping_add(1);
    }
    return len;
}
unsafe extern "C" fn nes_state_strcpy(
    mut dst: *mut ::core::ffi::c_char,
    mut src: *const ::core::ffi::c_char,
    mut max: size_t,
) {
    let mut i: size_t = 0 as size_t;
    if dst.is_null() || max == 0 as size_t {
        return;
    }
    if !src.is_null() {
        while *src.offset(i as isize) as ::core::ffi::c_int != '\0' as i32
            && i.wrapping_add(1 as size_t) < max
        {
            *dst.offset(i as isize) = *src.offset(i as isize);
            i = i.wrapping_add(1);
        }
    }
    *dst.offset(i as isize) = '\0' as i32 as ::core::ffi::c_char;
}
static mut NES_STATE_PRODUCER: *const ::core::ffi::c_char =
    b"PeakRacing-nes\0" as *const u8 as *const ::core::ffi::c_char;
static mut nes_crc32_nibble: [uint32_t; 16] = [
    0 as ::core::ffi::c_uint,
    0x1db71064 as ::core::ffi::c_uint,
    0x3b6e20c8 as ::core::ffi::c_uint,
    0x26d930ac as ::core::ffi::c_uint,
    0x76dc4190 as ::core::ffi::c_uint,
    0x6b6b51f4 as ::core::ffi::c_uint,
    0x4db26158 as ::core::ffi::c_uint,
    0x5005713c as ::core::ffi::c_uint,
    0xedb88320 as ::core::ffi::c_uint,
    0xf00f9344 as ::core::ffi::c_uint,
    0xd6d6a3e8 as ::core::ffi::c_uint,
    0xcb61b38c as ::core::ffi::c_uint,
    0x9b64c2b0 as ::core::ffi::c_uint,
    0x86d3d2d4 as ::core::ffi::c_uint,
    0xa00ae278 as ::core::ffi::c_uint,
    0xbdbdf21c as ::core::ffi::c_uint,
];
unsafe extern "C" fn nes_state_crc(
    mut crc: uint32_t,
    mut data: *const uint8_t,
    mut len: uint32_t,
) -> uint32_t {
    loop {
        let fresh0 = len;
        len = len.wrapping_sub(1);
        if !(fresh0 != 0 as uint32_t) {
            break;
        }
        let fresh1 = data;
        data = data.offset(1);
        crc ^= *fresh1 as uint32_t;
        crc = crc >> 4 as ::core::ffi::c_int ^ nes_crc32_nibble[(crc & 0xf as uint32_t) as usize];
        crc = crc >> 4 as ::core::ffi::c_int ^ nes_crc32_nibble[(crc & 0xf as uint32_t) as usize];
    }
    return crc;
}
pub const NES_STATE_CRC_INIT: ::core::ffi::c_uint = 0xffffffff as ::core::ffi::c_uint;
#[no_mangle]
pub unsafe extern "C" fn nes_state_write(
    mut w: *mut nes_state_writer_t,
    mut data: *const ::core::ffi::c_void,
    mut len: uint32_t,
) -> ::core::ffi::c_int {
    let mut p: *const uint8_t = data as *const uint8_t;
    if w.is_null() || len != 0 as uint32_t && data.is_null() {
        return NES_STATE_ERR_ARG;
    }
    if (*w).error != 0 {
        return NES_STATE_ERR_IO;
    }
    if len != 0 as uint32_t
        && nes_fwrite(
            p as *const ::core::ffi::c_void,
            1 as size_t,
            len as size_t,
            (*w).file as *mut FILE,
        ) != len as size_t
    {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    (*w).crc = nes_state_crc((*w).crc, p, len);
    (*w).bytes = (*w).bytes.wrapping_add(len);
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_read(
    mut r: *mut nes_state_reader_t,
    mut data: *mut ::core::ffi::c_void,
    mut len: uint32_t,
) -> ::core::ffi::c_int {
    let mut p: *mut uint8_t = data as *mut uint8_t;
    if r.is_null() || len != 0 as uint32_t && data.is_null() {
        return NES_STATE_ERR_ARG;
    }
    if (*r).error != 0 {
        return NES_STATE_ERR_IO;
    }
    if len != 0 as uint32_t
        && nes_fread(
            p as *mut ::core::ffi::c_void,
            1 as size_t,
            len as size_t,
            (*r).file as *mut FILE,
        ) != len as size_t
    {
        (*r).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_TRUNC;
    }
    (*r).crc = nes_state_crc((*r).crc, p, len);
    (*r).bytes = (*r).bytes.wrapping_add(len);
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_write_u8(
    mut w: *mut nes_state_writer_t,
    mut value: uint8_t,
) -> ::core::ffi::c_int {
    return nes_state_write(
        w,
        &raw mut value as *const ::core::ffi::c_void,
        1 as uint32_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_write_u16(
    mut w: *mut nes_state_writer_t,
    mut value: uint16_t,
) -> ::core::ffi::c_int {
    let mut b: [uint8_t; 2] = [0; 2];
    b[0 as ::core::ffi::c_int as usize] =
        (value as ::core::ffi::c_uint & 0xff as ::core::ffi::c_uint) as uint8_t;
    b[1 as ::core::ffi::c_int as usize] = ((value as ::core::ffi::c_int >> 8 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 0xff as ::core::ffi::c_uint) as uint8_t;
    return nes_state_write(
        w,
        &raw mut b as *mut uint8_t as *const ::core::ffi::c_void,
        2 as uint32_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_write_u32(
    mut w: *mut nes_state_writer_t,
    mut value: uint32_t,
) -> ::core::ffi::c_int {
    let mut b: [uint8_t; 4] = [0; 4];
    b[0 as ::core::ffi::c_int as usize] = (value & 0xff as uint32_t) as uint8_t;
    b[1 as ::core::ffi::c_int as usize] =
        (value >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    b[2 as ::core::ffi::c_int as usize] =
        (value >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    b[3 as ::core::ffi::c_int as usize] =
        (value >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    return nes_state_write(
        w,
        &raw mut b as *mut uint8_t as *const ::core::ffi::c_void,
        4 as uint32_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_read_u8(
    mut r: *mut nes_state_reader_t,
    mut value: *mut uint8_t,
) -> ::core::ffi::c_int {
    return nes_state_read(r, value as *mut ::core::ffi::c_void, 1 as uint32_t);
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_read_u16(
    mut r: *mut nes_state_reader_t,
    mut value: *mut uint16_t,
) -> ::core::ffi::c_int {
    let mut b: [uint8_t; 2] = [0; 2];
    let mut ret: ::core::ffi::c_int = nes_state_read(
        r,
        &raw mut b as *mut uint8_t as *mut ::core::ffi::c_void,
        2 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    *value = (b[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
        | (b[1 as ::core::ffi::c_int as usize] as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_read_u32(
    mut r: *mut nes_state_reader_t,
    mut value: *mut uint32_t,
) -> ::core::ffi::c_int {
    let mut b: [uint8_t; 4] = [0; 4];
    let mut ret: ::core::ffi::c_int = nes_state_read(
        r,
        &raw mut b as *mut uint8_t as *mut ::core::ffi::c_void,
        4 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    *value = b[0 as ::core::ffi::c_int as usize] as uint32_t
        | (b[1 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (b[2 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (b[3 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_section_begin(
    mut w: *mut nes_state_writer_t,
    mut tag: *const ::core::ffi::c_char,
    mut version: uint8_t,
    mut len_pos: *mut ::core::ffi::c_long,
) -> ::core::ffi::c_int {
    let mut head: [uint8_t; 12] = [0; 12];
    if w.is_null() || tag.is_null() || len_pos.is_null() {
        return NES_STATE_ERR_ARG;
    }
    head[0 as ::core::ffi::c_int as usize] =
        *tag.offset(0 as ::core::ffi::c_int as isize) as uint8_t;
    head[1 as ::core::ffi::c_int as usize] =
        *tag.offset(1 as ::core::ffi::c_int as isize) as uint8_t;
    head[2 as ::core::ffi::c_int as usize] =
        *tag.offset(2 as ::core::ffi::c_int as isize) as uint8_t;
    head[3 as ::core::ffi::c_int as usize] =
        *tag.offset(3 as ::core::ffi::c_int as isize) as uint8_t;
    head[4 as ::core::ffi::c_int as usize] = version;
    head[5 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[6 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[7 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[8 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[9 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[10 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    head[11 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    *len_pos = nes_ftell((*w).file as *mut FILE);
    if *len_pos < 0 as ::core::ffi::c_long {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    return nes_state_write(
        w,
        &raw mut head as *mut uint8_t as *const ::core::ffi::c_void,
        NES_STATE_SECTION_HEADER as uint32_t,
    );
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_section_end(
    mut w: *mut nes_state_writer_t,
    mut len_pos: ::core::ffi::c_long,
) -> ::core::ffi::c_int {
    let mut lenbuf: [uint8_t; 4] = [0; 4];
    let mut end: ::core::ffi::c_long = 0;
    let mut body_len: uint32_t = 0;
    if w.is_null() || (*w).error != 0 {
        return NES_STATE_ERR_IO;
    }
    end = nes_ftell((*w).file as *mut FILE);
    if end < 0 as ::core::ffi::c_long || end < len_pos {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    body_len = ((end - len_pos) as uint32_t).wrapping_sub(NES_STATE_SECTION_HEADER as uint32_t);
    lenbuf[0 as ::core::ffi::c_int as usize] = (body_len & 0xff as uint32_t) as uint8_t;
    lenbuf[1 as ::core::ffi::c_int as usize] =
        (body_len >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    lenbuf[2 as ::core::ffi::c_int as usize] =
        (body_len >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    lenbuf[3 as ::core::ffi::c_int as usize] =
        (body_len >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    if nes_fseek(
        (*w).file as *mut FILE,
        len_pos + 8 as ::core::ffi::c_long,
        SEEK_SET,
    ) != 0 as ::core::ffi::c_int
    {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    if nes_fwrite(
        &raw mut lenbuf as *mut uint8_t as *const ::core::ffi::c_void,
        1 as size_t,
        4 as size_t,
        (*w).file as *mut FILE,
    ) != 4 as size_t
    {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    if nes_fseek((*w).file as *mut FILE, end, SEEK_SET) != 0 as ::core::ffi::c_int {
        (*w).error = 1 as ::core::ffi::c_int;
        return NES_STATE_ERR_IO;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_build_path(
    mut rom_path: *const ::core::ffi::c_char,
    mut ext: *const ::core::ffi::c_char,
    mut out: *mut ::core::ffi::c_char,
    mut out_size: size_t,
) -> ::core::ffi::c_int {
    let mut base: *const ::core::ffi::c_char = ::core::ptr::null::<::core::ffi::c_char>();
    let mut dot: *const ::core::ffi::c_char = ::core::ptr::null::<::core::ffi::c_char>();
    let mut prefix: size_t = 0;
    let mut base_len: size_t = 0;
    let mut ext_len: size_t = 0;
    if rom_path.is_null() || ext.is_null() || out.is_null() || out_size == 0 as size_t {
        return NES_STATE_ERR_ARG;
    }
    base = rom_path;
    let mut p: *const ::core::ffi::c_char = rom_path;
    while *p as ::core::ffi::c_int != '\0' as i32 {
        if *p as ::core::ffi::c_int == '/' as i32 || *p as ::core::ffi::c_int == '\\' as i32 {
            base = p.offset(1 as ::core::ffi::c_int as isize);
        }
        p = p.offset(1);
    }
    dot = ::core::ptr::null::<::core::ffi::c_char>();
    let mut p_0: *const ::core::ffi::c_char = base;
    while *p_0 as ::core::ffi::c_int != '\0' as i32 {
        if *p_0 as ::core::ffi::c_int == '.' as i32 {
            dot = p_0;
        }
        p_0 = p_0.offset(1);
    }
    prefix = base.offset_from(rom_path) as ::core::ffi::c_long as size_t;
    base_len = if !dot.is_null() {
        dot.offset_from(base) as ::core::ffi::c_long as size_t
    } else {
        nes_state_strlen(base)
    };
    ext_len = nes_state_strlen(ext);
    if prefix
        .wrapping_add(base_len)
        .wrapping_add(ext_len)
        .wrapping_add(1 as size_t)
        > out_size
    {
        return NES_STATE_ERR_ARG;
    }
    nes_memcpy(
        out as *mut ::core::ffi::c_void,
        rom_path as *const ::core::ffi::c_void,
        prefix,
    );
    nes_memcpy(
        out.offset(prefix as isize) as *mut ::core::ffi::c_void,
        base as *const ::core::ffi::c_void,
        base_len,
    );
    nes_memcpy(
        out.offset(prefix as isize).offset(base_len as isize) as *mut ::core::ffi::c_void,
        ext as *const ::core::ffi::c_void,
        ext_len,
    );
    *out.offset(prefix.wrapping_add(base_len).wrapping_add(ext_len) as isize) =
        '\0' as i32 as ::core::ffi::c_char;
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_default_path(
    mut nes: *mut nes_t,
    mut out: *mut ::core::ffi::c_char,
    mut out_size: size_t,
) -> ::core::ffi::c_int {
    if nes.is_null() {
        return NES_STATE_ERR_ARG;
    }
    return nes_state_build_path(
        &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char,
        NES_STATE_EXT.as_ptr(),
        out,
        out_size,
    );
}
unsafe extern "C" fn nes_state_prg_source(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut bank: *mut uint16_t,
) -> uint8_t {
    let mut base: *const uint8_t = (*nes).nes_rom.prg_rom;
    let mut p: *const uint8_t = (*nes).nes_cpu.prg_banks[slot as usize];
    if base.is_null() || p.is_null() {
        return NES_STATE_SRC_PRIVATE as ::core::ffi::c_int as uint8_t;
    }
    *bank = (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_div(8192 as size_t)
        as uint16_t;
    return NES_STATE_SRC_ROM as ::core::ffi::c_int as uint8_t;
}
unsafe extern "C" fn nes_state_chr_source(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut bank: *mut uint16_t,
) -> uint8_t {
    let mut base: *const uint8_t = (*nes).nes_rom.chr_rom;
    let mut p: *const uint8_t =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize];
    if base.is_null() || p.is_null() {
        return NES_STATE_SRC_PRIVATE as ::core::ffi::c_int as uint8_t;
    }
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        let mut index: size_t =
            (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_div(1024 as size_t);
        if (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_rem(1024 as size_t)
            == 0 as size_t
            && index < 8 as size_t
        {
            *bank = index as uint16_t;
            return NES_STATE_SRC_RAM as ::core::ffi::c_int as uint8_t;
        }
        return NES_STATE_SRC_PRIVATE as ::core::ffi::c_int as uint8_t;
    }
    *bank = (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_div(1024 as size_t)
        as uint16_t;
    return NES_STATE_SRC_ROM as ::core::ffi::c_int as uint8_t;
}
unsafe extern "C" fn nes_state_nt_source(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut page: *mut uint16_t,
) -> uint8_t {
    let mut base: *const uint8_t =
        (&raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
            .offset(0 as ::core::ffi::c_int as isize) as *mut uint8_t)
            .offset(0 as ::core::ffi::c_int as isize) as *mut uint8_t;
    let mut p: *const uint8_t =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize];
    if p.is_null() {
        return NES_STATE_SRC_PRIVATE as ::core::ffi::c_int as uint8_t;
    }
    if p >= base && p < base.offset(4096 as ::core::ffi::c_int as isize) {
        let mut index: size_t =
            (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_div(1024 as size_t);
        if (p.offset_from(base) as ::core::ffi::c_long as size_t).wrapping_rem(1024 as size_t)
            == 0 as size_t
        {
            *page = index as uint16_t;
            return NES_STATE_SRC_VRAM as ::core::ffi::c_int as uint8_t;
        }
    }
    return NES_STATE_SRC_PRIVATE as ::core::ffi::c_int as uint8_t;
}
unsafe extern "C" fn nes_state_write_info(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
    mut partial: *mut uint8_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut producer: [::core::ffi::c_char; 16] = [
        0 as ::core::ffi::c_int as ::core::ffi::c_char,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let mut version: [::core::ffi::c_char; 16] = [
        0 as ::core::ffi::c_int as ::core::ffi::c_char,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let mut name: *const ::core::ffi::c_char =
        &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char;
    let mut base: *const ::core::ffi::c_char = name;
    let mut name_len: size_t = 0 as size_t;
    let mut ret: ::core::ffi::c_int = 0;
    let mut p: *const ::core::ffi::c_char = name;
    while *p as ::core::ffi::c_int != '\0' as i32 {
        if *p as ::core::ffi::c_int == '/' as i32 || *p as ::core::ffi::c_int == '\\' as i32 {
            base = p.offset(1 as ::core::ffi::c_int as isize);
        }
        p = p.offset(1);
    }
    name_len = nes_state_strlen(base);
    if name_len > 96 as size_t {
        name_len = 96 as size_t;
    }
    nes_state_strcpy(
        &raw mut producer as *mut ::core::ffi::c_char,
        NES_STATE_PRODUCER,
        ::core::mem::size_of::<[::core::ffi::c_char; 16]>() as size_t,
    );
    nes_state_strcpy(
        &raw mut version as *mut ::core::ffi::c_char,
        b"NES_VERSION_MAJOR.NES_VERSION_MINOR.NES_VERSION_PATCH\0" as *const u8
            as *const ::core::ffi::c_char,
        ::core::mem::size_of::<[::core::ffi::c_char; 16]>() as size_t,
    );
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_INFO.as_ptr(),
        NES_STATE_VER_INFO as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut producer as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 16]>() as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut version as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
        ::core::mem::size_of::<[::core::ffi::c_char; 16]>() as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_rom.mapper_number);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_rom.prg_rom_size);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_rom.chr_rom_size);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u32(w, (*nes).nes_rom.rom_crc);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u32(w, 0 as uint32_t);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, name_len as uint16_t);
    if ret != NES_OK {
        return ret;
    }
    if name_len != 0 as size_t && {
        ret = nes_state_write(w, base as *const ::core::ffi::c_void, name_len as uint32_t);
        ret != NES_OK
    } {
        return ret;
    }
    return nes_state_section_end(w, len_pos);
}
unsafe extern "C" fn nes_state_write_bus(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
    mut partial: *mut uint8_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut prg_src: [uint8_t; 4] = [0; 4];
    let mut prg_bank: [uint16_t; 4] = [0; 4];
    let mut chr_src: [uint8_t; 8] = [0; 8];
    let mut chr_bank: [uint16_t; 8] = [0; 8];
    let mut nt_src: [uint8_t; 4] = [0; 4];
    let mut nt_page: [uint16_t; 4] = [0; 4];
    let mut ret: ::core::ffi::c_int = 0;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        prg_bank[i as usize] = 0 as uint16_t;
        prg_src[i as usize] = nes_state_prg_source(
            nes,
            i,
            (&raw mut prg_bank as *mut uint16_t).offset(i as isize) as *mut uint16_t,
        );
        i = i.wrapping_add(1);
    }
    let mut i_0: uint8_t = 0 as uint8_t;
    while (i_0 as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
        chr_bank[i_0 as usize] = 0 as uint16_t;
        chr_src[i_0 as usize] = nes_state_chr_source(
            nes,
            i_0,
            (&raw mut chr_bank as *mut uint16_t).offset(i_0 as isize) as *mut uint16_t,
        );
        i_0 = i_0.wrapping_add(1);
    }
    let mut i_1: uint8_t = 0 as uint8_t;
    while (i_1 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        nt_page[i_1 as usize] = 0 as uint16_t;
        nt_src[i_1 as usize] = nes_state_nt_source(
            nes,
            i_1,
            (&raw mut nt_page as *mut uint16_t).offset(i_1 as isize) as *mut uint16_t,
        );
        i_1 = i_1.wrapping_add(1);
    }
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_BUS.as_ptr(),
        NES_STATE_VER_BUS as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).scanline);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, 0 as uint8_t);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_rom.four_screen);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut prg_src as *mut uint8_t as *const ::core::ffi::c_void,
        4 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i_2: uint8_t = 0 as uint8_t;
    while (i_2 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        ret = nes_state_write_u16(w, prg_bank[i_2 as usize]);
        if ret != NES_OK {
            return ret;
        }
        if prg_src[i_2 as usize] as ::core::ffi::c_int
            == NES_STATE_SRC_PRIVATE as ::core::ffi::c_int
        {
            *partial = 1 as uint8_t;
        }
        i_2 = i_2.wrapping_add(1);
    }
    ret = nes_state_write(
        w,
        &raw mut chr_src as *mut uint8_t as *const ::core::ffi::c_void,
        8 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i_3: uint8_t = 0 as uint8_t;
    while (i_3 as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
        ret = nes_state_write_u16(w, chr_bank[i_3 as usize]);
        if ret != NES_OK {
            return ret;
        }
        if chr_src[i_3 as usize] as ::core::ffi::c_int
            == NES_STATE_SRC_PRIVATE as ::core::ffi::c_int
        {
            *partial = 1 as uint8_t;
        }
        i_3 = i_3.wrapping_add(1);
    }
    ret = nes_state_write(
        w,
        &raw mut nt_src as *mut uint8_t as *const ::core::ffi::c_void,
        4 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i_4: uint8_t = 0 as uint8_t;
    while (i_4 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        ret = nes_state_write_u16(w, nt_page[i_4 as usize]);
        if ret != NES_OK {
            return ret;
        }
        if nt_src[i_4 as usize] as ::core::ffi::c_int == NES_STATE_SRC_PRIVATE as ::core::ffi::c_int
        {
            *partial = 1 as uint8_t;
        }
        i_4 = i_4.wrapping_add(1);
    }
    if (*nes).nes_mapper.mapper_state_save.is_none() {
        let mut i_5: uint8_t = 0 as uint8_t;
        while (i_5 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
            if prg_src[i_5 as usize] as ::core::ffi::c_int
                == NES_STATE_SRC_PRIVATE as ::core::ffi::c_int
            {
                *partial = 1 as uint8_t;
            }
            i_5 = i_5.wrapping_add(1);
        }
    }
    return nes_state_section_end(w, len_pos);
}
unsafe extern "C" fn nes_state_write_cpu(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_CPU.as_ptr(),
        NES_STATE_VER_CPU as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.A);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.X);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.Y);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.SP);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_cpu.PC);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.c2rust_unnamed.P);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.irq_counter);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.irq_nmi);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.irq_nmi_delay);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.irq_pending);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_cpu.opcode);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, 0 as uint8_t);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_cpu.cycles);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_cpu.joypad.c2rust_unnamed.joypad);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t as *const ::core::ffi::c_void,
        NES_CPU_RAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    return nes_state_section_end(w, len_pos);
}
unsafe extern "C" fn nes_state_write_ppu(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_PPU.as_ptr(),
        NES_STATE_VER_PPU as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_ppu.c2rust_unnamed.ppu_ctrl);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_ppu.c2rust_unnamed_0.ppu_mask);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_ppu.c2rust_unnamed_1.ppu_status);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(
        w,
        ((*nes).nes_ppu.c2rust_unnamed_2.x() as ::core::ffi::c_int
            | ((*nes).nes_ppu.c2rust_unnamed_2.w() as ::core::ffi::c_int)
                << 3 as ::core::ffi::c_int) as uint8_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_ppu.oam_addr);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u8(w, (*nes).nes_ppu.buffer);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_ppu.c2rust_unnamed_3.v_reg);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, (*nes).nes_ppu.c2rust_unnamed_4.t_reg);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024] as *const ::core::ffi::c_void,
        NES_PPU_VRAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut (*nes).nes_ppu.c2rust_unnamed_5.oam_data as *mut uint8_t
            as *const ::core::ffi::c_void,
        NES_PPU_OAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut (*nes).nes_ppu.palette_indexes as *mut uint8_t as *const ::core::ffi::c_void,
        0x20 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    return nes_state_section_end(w, len_pos);
}
unsafe extern "C" fn nes_state_write_apu(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
    mut flags: *mut uint8_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut size: uint32_t = ::core::mem::size_of::<nes_apu_t>() as uint32_t;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_APU.as_ptr(),
        NES_STATE_VER_APU as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u32(w, size);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write(
        w,
        &raw mut (*nes).nes_apu as *const ::core::ffi::c_void,
        size,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_section_end(w, len_pos);
    if ret == NES_OK {
        *flags = (*flags as ::core::ffi::c_int | NES_STATE_FLAG_APU) as uint8_t;
    }
    return ret;
}
unsafe extern "C" fn nes_state_write_mapper(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
    mut flags: *mut uint8_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut reg_size: uint16_t = (*nes).nes_mapper.mapper_state_size;
    let mut ret: ::core::ffi::c_int = 0;
    if reg_size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        && (*nes).nes_mapper.mapper_state_save.is_none()
    {
        return NES_OK;
    }
    ret = nes_state_section_begin(
        w,
        NES_STATE_TAG_MAP.as_ptr(),
        NES_STATE_VER_MAP as uint8_t,
        &raw mut len_pos,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_write_u16(w, reg_size);
    if ret != NES_OK {
        return ret;
    }
    if reg_size as ::core::ffi::c_uint != 0 as ::core::ffi::c_uint
        && !(*nes).nes_mapper.mapper_register.is_null()
    {
        ret = nes_state_write(w, (*nes).nes_mapper.mapper_register, reg_size as uint32_t);
        if ret != NES_OK {
            return ret;
        }
    } else {
        *flags = (*flags as ::core::ffi::c_int | NES_STATE_FLAG_PARTIAL) as uint8_t;
    }
    if (*nes).nes_mapper.mapper_state_save.is_some() {
        ret = (*nes)
            .nes_mapper
            .mapper_state_save
            .expect("non-null function pointer")(nes as *mut nes_t, w);
        if ret != NES_OK {
            return ret;
        }
    }
    return nes_state_section_end(w, len_pos);
}
unsafe extern "C" fn nes_state_write_ram(
    mut nes: *mut nes_t,
    mut w: *mut nes_state_writer_t,
    mut flags: *mut uint8_t,
) -> ::core::ffi::c_int {
    let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
    let mut ret: ::core::ffi::c_int = 0;
    if !(*nes).nes_rom.sram.is_null() {
        ret = nes_state_section_begin(
            w,
            NES_STATE_TAG_SRAM.as_ptr(),
            NES_STATE_VER_SRAM as uint8_t,
            &raw mut len_pos,
        );
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_write_u32(w, SRAM_SIZE as uint32_t);
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_write(
            w,
            (*nes).nes_rom.sram as *const ::core::ffi::c_void,
            SRAM_SIZE as uint32_t,
        );
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_section_end(w, len_pos);
        if ret != NES_OK {
            return ret;
        }
        *flags = (*flags as ::core::ffi::c_int | NES_STATE_FLAG_SRAM) as uint8_t;
    }
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        && !(*nes).nes_rom.chr_rom.is_null()
    {
        ret = nes_state_section_begin(
            w,
            NES_STATE_TAG_CRAM.as_ptr(),
            NES_STATE_VER_CRAM as uint8_t,
            &raw mut len_pos,
        );
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_write_u32(w, CHR_ROM_UNIT_SIZE as uint32_t);
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_write(
            w,
            (*nes).nes_rom.chr_rom as *const ::core::ffi::c_void,
            CHR_ROM_UNIT_SIZE as uint32_t,
        );
        if ret != NES_OK {
            return ret;
        }
        ret = nes_state_section_end(w, len_pos);
        if ret != NES_OK {
            return ret;
        }
        *flags = (*flags as ::core::ffi::c_int | NES_STATE_FLAG_CHRRAM) as uint8_t;
    }
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_save(
    mut nes: *mut nes_t,
    mut file_path: *const ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    let mut file: *mut FILE = ::core::ptr::null_mut::<FILE>();
    let mut w: nes_state_writer_t = nes_state_writer {
        file: ::core::ptr::null_mut::<::core::ffi::c_void>(),
        crc: 0,
        bytes: 0,
        error: 0,
    };
    let mut header: [uint8_t; 32] = [0; 32];
    let mut flags: uint8_t = 0 as uint8_t;
    let mut header_crc: uint32_t = 0;
    let mut end_pos: ::core::ffi::c_long = 0;
    let mut ret: ::core::ffi::c_int = NES_OK;
    if nes.is_null() || file_path.is_null() || (*nes).nes_rom.prg_rom.is_null() {
        return NES_STATE_ERR_ARG;
    }
    if (*nes).nes_cpu.PC as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        && (*nes).nes_rom.rom_crc == 0 as uint32_t
    {
        return NES_STATE_ERR_ROM;
    }
    file = nes_fopen(
        file_path,
        b"w+b\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if file.is_null() {
        return NES_STATE_ERR_IO;
    }
    nes_memset(
        &raw mut w as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_state_writer_t>() as size_t,
    );
    w.file = file as *mut ::core::ffi::c_void;
    w.crc = NES_STATE_CRC_INIT as uint32_t;
    nes_memset(
        &raw mut header as *mut uint8_t as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<[uint8_t; 32]>() as size_t,
    );
    if nes_fwrite(
        &raw mut header as *mut uint8_t as *const ::core::ffi::c_void,
        1 as size_t,
        NES_STATE_HEADER_SIZE as size_t,
        file,
    ) != NES_STATE_HEADER_SIZE as size_t
    {
        nes_fclose(file);
        return NES_STATE_ERR_IO;
    }
    ret = nes_state_write_info(nes, &raw mut w, &raw mut flags);
    if ret == NES_OK {
        ret = nes_state_write_bus(nes, &raw mut w, &raw mut flags);
    }
    if ret == NES_OK {
        ret = nes_state_write_cpu(nes, &raw mut w);
    }
    if ret == NES_OK {
        ret = nes_state_write_ppu(nes, &raw mut w);
    }
    if ret == NES_OK {
        ret = nes_state_write_apu(nes, &raw mut w, &raw mut flags);
    }
    if ret == NES_OK {
        ret = nes_state_write_mapper(nes, &raw mut w, &raw mut flags);
    }
    if ret == NES_OK {
        ret = nes_state_write_ram(nes, &raw mut w, &raw mut flags);
    }
    if ret == NES_OK {
        let mut len_pos: ::core::ffi::c_long = 0 as ::core::ffi::c_long;
        static mut end_marker: [::core::ffi::c_char; 4] = [
            'S' as i32 as ::core::ffi::c_char,
            'A' as i32 as ::core::ffi::c_char,
            'V' as i32 as ::core::ffi::c_char,
            'E' as i32 as ::core::ffi::c_char,
        ];
        ret = nes_state_section_begin(
            &raw mut w,
            NES_STATE_TAG_END.as_ptr(),
            1 as uint8_t,
            &raw mut len_pos,
        );
        if ret == NES_OK {
            ret = nes_state_write(
                &raw mut w,
                &raw const end_marker as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
                4 as uint32_t,
            );
        }
        if ret == NES_OK {
            ret = nes_state_section_end(&raw mut w, len_pos);
        }
    }
    end_pos = nes_ftell(file);
    if ret != NES_OK || end_pos < 0 as ::core::ffi::c_long {
        nes_fclose(file);
        nes_remove(file_path);
        return if ret != NES_OK { ret } else { NES_STATE_ERR_IO };
    }
    let mut chunk: [uint8_t; 256] = [0; 256];
    let mut left: uint32_t = (end_pos - NES_STATE_HEADER_SIZE as ::core::ffi::c_long) as uint32_t;
    let mut crc: uint32_t = NES_STATE_CRC_INIT as uint32_t;
    w.bytes = left;
    if left == 0 as uint32_t
        || nes_fseek(file, NES_STATE_HEADER_SIZE as ::core::ffi::c_long, SEEK_SET)
            != 0 as ::core::ffi::c_int
    {
        nes_fclose(file);
        nes_remove(file_path);
        return NES_STATE_ERR_IO;
    }
    while left != 0 as uint32_t {
        let mut take: uint32_t =
            if left as usize > ::core::mem::size_of::<[uint8_t; 256]>() as usize {
                ::core::mem::size_of::<[uint8_t; 256]>() as uint32_t
            } else {
                left
            };
        if nes_fread(
            &raw mut chunk as *mut uint8_t as *mut ::core::ffi::c_void,
            1 as size_t,
            take as size_t,
            file,
        ) != take as size_t
        {
            nes_fclose(file);
            nes_remove(file_path);
            return NES_STATE_ERR_IO;
        }
        crc = nes_state_crc(crc, &raw mut chunk as *mut uint8_t, take);
        left = left.wrapping_sub(take);
    }
    w.crc = crc;
    if nes_fseek(file, end_pos, SEEK_SET) != 0 as ::core::ffi::c_int {
        nes_fclose(file);
        nes_remove(file_path);
        return NES_STATE_ERR_IO;
    }
    nes_memcpy(
        &raw mut header as *mut uint8_t as *mut ::core::ffi::c_void,
        NES_STATE_MAGIC as *const ::core::ffi::c_void,
        8 as size_t,
    );
    header[8 as ::core::ffi::c_int as usize] =
        (NES_STATE_FORMAT_VERSION as ::core::ffi::c_uint & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[9 as ::core::ffi::c_int as usize] =
        ((NES_STATE_FORMAT_VERSION >> 8 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[10 as ::core::ffi::c_int as usize] =
        (NES_STATE_HEADER_SIZE as ::core::ffi::c_uint & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[11 as ::core::ffi::c_int as usize] = ((NES_STATE_HEADER_SIZE >> 8 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[12 as ::core::ffi::c_int as usize] =
        ((*nes).nes_rom.rom_crc & 0xff as uint32_t) as uint8_t;
    header[13 as ::core::ffi::c_int as usize] =
        ((*nes).nes_rom.rom_crc >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[14 as ::core::ffi::c_int as usize] =
        ((*nes).nes_rom.rom_crc >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[15 as ::core::ffi::c_int as usize] =
        ((*nes).nes_rom.rom_crc >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[16 as ::core::ffi::c_int as usize] = ((*nes).nes_rom.mapper_number
        as ::core::ffi::c_uint
        & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[17 as ::core::ffi::c_int as usize] =
        (((*nes).nes_rom.mapper_number as ::core::ffi::c_int >> 8 as ::core::ffi::c_int)
            as ::core::ffi::c_uint
            & 0xff as ::core::ffi::c_uint) as uint8_t;
    header[18 as ::core::ffi::c_int as usize] = flags;
    header[19 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    header[20 as ::core::ffi::c_int as usize] = (w.bytes & 0xff as uint32_t) as uint8_t;
    header[21 as ::core::ffi::c_int as usize] =
        (w.bytes >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[22 as ::core::ffi::c_int as usize] =
        (w.bytes >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[23 as ::core::ffi::c_int as usize] =
        (w.bytes >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    let mut payload_crc: uint32_t = w.crc ^ 0xffffffff as uint32_t;
    header[24 as ::core::ffi::c_int as usize] = (payload_crc & 0xff as uint32_t) as uint8_t;
    header[25 as ::core::ffi::c_int as usize] =
        (payload_crc >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[26 as ::core::ffi::c_int as usize] =
        (payload_crc >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[27 as ::core::ffi::c_int as usize] =
        (payload_crc >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header_crc = nes_state_crc(
        0xffffffff as uint32_t,
        &raw mut header as *mut uint8_t,
        28 as uint32_t,
    ) ^ 0xffffffff as uint32_t;
    header[28 as ::core::ffi::c_int as usize] = (header_crc & 0xff as uint32_t) as uint8_t;
    header[29 as ::core::ffi::c_int as usize] =
        (header_crc >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[30 as ::core::ffi::c_int as usize] =
        (header_crc >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    header[31 as ::core::ffi::c_int as usize] =
        (header_crc >> 24 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    if nes_fseek(file, 0 as ::core::ffi::c_long, SEEK_SET) != 0 as ::core::ffi::c_int
        || nes_fwrite(
            &raw mut header as *mut uint8_t as *const ::core::ffi::c_void,
            1 as size_t,
            NES_STATE_HEADER_SIZE as size_t,
            file,
        ) != NES_STATE_HEADER_SIZE as size_t
    {
        nes_fclose(file);
        nes_remove(file_path);
        return NES_STATE_ERR_IO;
    }
    if nes_fclose(file) != 0 as ::core::ffi::c_int {
        return NES_STATE_ERR_IO;
    }
    nes_sram_save(nes);
    return NES_OK;
}
unsafe extern "C" fn nes_state_read_header(
    mut file: *mut FILE,
    mut h: *mut nes_state_header_t,
) -> ::core::ffi::c_int {
    let mut header: [uint8_t; 32] = [0; 32];
    let mut header_crc: uint32_t = 0;
    if nes_fread(
        &raw mut header as *mut uint8_t as *mut ::core::ffi::c_void,
        1 as size_t,
        NES_STATE_HEADER_SIZE as size_t,
        file,
    ) != NES_STATE_HEADER_SIZE as size_t
    {
        return NES_STATE_ERR_TRUNC;
    }
    if nes_memcmp(
        &raw mut header as *mut uint8_t as *const ::core::ffi::c_void,
        NES_STATE_MAGIC as *const ::core::ffi::c_void,
        8 as size_t,
    ) != 0 as ::core::ffi::c_int
    {
        return NES_STATE_ERR_FORMAT;
    }
    (*h).format_version = (header[8 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
        | (header[9 as ::core::ffi::c_int as usize] as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    (*h).header_size = (header[10 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
        | (header[11 as ::core::ffi::c_int as usize] as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    (*h).rom_crc = header[12 as ::core::ffi::c_int as usize] as uint32_t
        | (header[13 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (header[14 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (header[15 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    (*h).mapper = (header[16 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
        | (header[17 as ::core::ffi::c_int as usize] as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    (*h).flags = header[18 as ::core::ffi::c_int as usize];
    (*h).payload_size = header[20 as ::core::ffi::c_int as usize] as uint32_t
        | (header[21 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (header[22 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (header[23 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    (*h).payload_crc = header[24 as ::core::ffi::c_int as usize] as uint32_t
        | (header[25 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (header[26 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (header[27 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    header_crc = header[28 as ::core::ffi::c_int as usize] as uint32_t
        | (header[29 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (header[30 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (header[31 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    if header_crc
        != nes_state_crc(
            0xffffffff as uint32_t,
            &raw mut header as *mut uint8_t,
            28 as uint32_t,
        ) ^ 0xffffffff as uint32_t
    {
        return NES_STATE_ERR_CRC;
    }
    if (*h).format_version as ::core::ffi::c_int > NES_STATE_FORMAT_VERSION {
        return NES_STATE_ERR_FORMAT;
    }
    if (*h).header_size as ::core::ffi::c_int != NES_STATE_HEADER_SIZE {
        return NES_STATE_ERR_FORMAT;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_verify_sections(
    mut file: *mut FILE,
    mut h: *const nes_state_header_t,
) -> ::core::ffi::c_int {
    let mut r: nes_state_reader_t = nes_state_reader {
        file: ::core::ptr::null_mut::<::core::ffi::c_void>(),
        crc: 0,
        bytes: 0,
        limit: 0,
        error: 0,
    };
    let mut remaining: uint32_t = (*h).payload_size;
    let mut saw_end: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    nes_memset(
        &raw mut r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_state_reader_t>() as size_t,
    );
    r.file = file as *mut ::core::ffi::c_void;
    r.crc = NES_STATE_CRC_INIT as uint32_t;
    r.limit = (*h).payload_size;
    while remaining >= NES_STATE_SECTION_HEADER as uint32_t {
        let mut head: [uint8_t; 12] = [0; 12];
        let mut body_len: uint32_t = 0;
        if nes_fread(
            &raw mut head as *mut uint8_t as *mut ::core::ffi::c_void,
            1 as size_t,
            NES_STATE_SECTION_HEADER as size_t,
            file,
        ) != NES_STATE_SECTION_HEADER as size_t
        {
            return NES_STATE_ERR_TRUNC;
        }
        r.crc = nes_state_crc(
            r.crc,
            &raw mut head as *mut uint8_t,
            NES_STATE_SECTION_HEADER as uint32_t,
        );
        body_len = head[8 as ::core::ffi::c_int as usize] as uint32_t
            | (head[9 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
            | (head[10 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
            | (head[11 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
        remaining = remaining.wrapping_sub(NES_STATE_SECTION_HEADER as uint32_t);
        if body_len > remaining {
            return NES_STATE_ERR_TRUNC;
        }
        if nes_memcmp(
            &raw mut head as *mut uint8_t as *const ::core::ffi::c_void,
            NES_STATE_TAG_END.as_ptr() as *const ::core::ffi::c_void,
            4 as size_t,
        ) == 0 as ::core::ffi::c_int
        {
            saw_end = 1 as ::core::ffi::c_int;
        }
        let mut chunk: [uint8_t; 256] = [0; 256];
        let mut left: uint32_t = body_len;
        while left != 0 as uint32_t {
            let mut take: uint32_t =
                if left as usize > ::core::mem::size_of::<[uint8_t; 256]>() as usize {
                    ::core::mem::size_of::<[uint8_t; 256]>() as uint32_t
                } else {
                    left
                };
            if nes_fread(
                &raw mut chunk as *mut uint8_t as *mut ::core::ffi::c_void,
                1 as size_t,
                take as size_t,
                file,
            ) != take as size_t
            {
                return NES_STATE_ERR_TRUNC;
            }
            r.crc = nes_state_crc(r.crc, &raw mut chunk as *mut uint8_t, take);
            left = left.wrapping_sub(take);
        }
        remaining = remaining.wrapping_sub(body_len);
    }
    if remaining != 0 as uint32_t {
        return NES_STATE_ERR_TRUNC;
    }
    if saw_end == 0 {
        return NES_STATE_ERR_TRUNC;
    }
    if r.crc ^ 0xffffffff as uint32_t != (*h).payload_crc {
        return NES_STATE_ERR_CRC;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_begin_payload(
    mut file: *mut FILE,
    mut r: *mut nes_state_reader_t,
    mut h: *const nes_state_header_t,
) -> ::core::ffi::c_int {
    if nes_fseek(file, NES_STATE_HEADER_SIZE as ::core::ffi::c_long, SEEK_SET)
        != 0 as ::core::ffi::c_int
    {
        return NES_STATE_ERR_IO;
    }
    nes_memset(
        r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_state_reader_t>() as size_t,
    );
    (*r).file = file as *mut ::core::ffi::c_void;
    (*r).crc = NES_STATE_CRC_INIT as uint32_t;
    (*r).limit = (*h).payload_size;
    return NES_OK;
}
unsafe extern "C" fn nes_state_next_section(
    mut r: *mut nes_state_reader_t,
    mut tag: *mut ::core::ffi::c_char,
    mut version: *mut uint8_t,
    mut len: *mut uint32_t,
) -> ::core::ffi::c_int {
    let mut head: [uint8_t; 12] = [0; 12];
    let mut ret: ::core::ffi::c_int = nes_state_read(
        r,
        &raw mut head as *mut uint8_t as *mut ::core::ffi::c_void,
        NES_STATE_SECTION_HEADER as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    *tag.offset(0 as ::core::ffi::c_int as isize) =
        head[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_char;
    *tag.offset(1 as ::core::ffi::c_int as isize) =
        head[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_char;
    *tag.offset(2 as ::core::ffi::c_int as isize) =
        head[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_char;
    *tag.offset(3 as ::core::ffi::c_int as isize) =
        head[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_char;
    *version = head[4 as ::core::ffi::c_int as usize];
    *len = head[8 as ::core::ffi::c_int as usize] as uint32_t
        | (head[9 as ::core::ffi::c_int as usize] as uint32_t) << 8 as ::core::ffi::c_int
        | (head[10 as ::core::ffi::c_int as usize] as uint32_t) << 16 as ::core::ffi::c_int
        | (head[11 as ::core::ffi::c_int as usize] as uint32_t) << 24 as ::core::ffi::c_int;
    return NES_OK;
}
unsafe extern "C" fn nes_state_skip(
    mut r: *mut nes_state_reader_t,
    mut len: uint32_t,
) -> ::core::ffi::c_int {
    let mut chunk: [uint8_t; 256] = [0; 256];
    while len != 0 as uint32_t {
        let mut take: uint32_t = if len as usize > ::core::mem::size_of::<[uint8_t; 256]>() as usize
        {
            ::core::mem::size_of::<[uint8_t; 256]>() as uint32_t
        } else {
            len
        };
        let mut ret: ::core::ffi::c_int = nes_state_read(
            r,
            &raw mut chunk as *mut uint8_t as *mut ::core::ffi::c_void,
            take,
        );
        if ret != NES_OK {
            return ret;
        }
        len = len.wrapping_sub(take);
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_apply_bus(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut prg_src: [uint8_t; 4] = [0; 4];
    let mut prg_bank: [uint16_t; 4] = [0; 4];
    let mut chr_src: [uint8_t; 8] = [0; 8];
    let mut chr_bank: [uint16_t; 8] = [0; 8];
    let mut nt_src: [uint8_t; 4] = [0; 4];
    let mut nt_page: [uint16_t; 4] = [0; 4];
    let mut frame_skip: uint8_t = 0 as uint8_t;
    let mut four_screen: uint8_t = 0 as uint8_t;
    let mut scanline: uint16_t = 0 as uint16_t;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_read_u16(r, &raw mut scanline);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut frame_skip);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut four_screen);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read(
        r,
        &raw mut prg_src as *mut uint8_t as *mut ::core::ffi::c_void,
        4 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        ret = nes_state_read_u16(
            r,
            (&raw mut prg_bank as *mut uint16_t).offset(i as isize) as *mut uint16_t,
        );
        if ret != NES_OK {
            return ret;
        }
        i = i.wrapping_add(1);
    }
    ret = nes_state_read(
        r,
        &raw mut chr_src as *mut uint8_t as *mut ::core::ffi::c_void,
        8 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i_0: uint8_t = 0 as uint8_t;
    while (i_0 as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
        ret = nes_state_read_u16(
            r,
            (&raw mut chr_bank as *mut uint16_t).offset(i_0 as isize) as *mut uint16_t,
        );
        if ret != NES_OK {
            return ret;
        }
        i_0 = i_0.wrapping_add(1);
    }
    ret = nes_state_read(
        r,
        &raw mut nt_src as *mut uint8_t as *mut ::core::ffi::c_void,
        4 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    let mut i_1: uint8_t = 0 as uint8_t;
    while (i_1 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        ret = nes_state_read_u16(
            r,
            (&raw mut nt_page as *mut uint16_t).offset(i_1 as isize) as *mut uint16_t,
        );
        if ret != NES_OK {
            return ret;
        }
        i_1 = i_1.wrapping_add(1);
    }
    (*nes).scanline = scanline;
    (*nes).nes_rom.four_screen = four_screen;
    let mut i_2: uint8_t = 0 as uint8_t;
    while (i_2 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        if prg_src[i_2 as usize] as ::core::ffi::c_int == NES_STATE_SRC_ROM as ::core::ffi::c_int {
            nes_load_prgrom_8k(nes as *mut nes_t, i_2, prg_bank[i_2 as usize]);
        }
        i_2 = i_2.wrapping_add(1);
    }
    let mut i_3: uint8_t = 0 as uint8_t;
    while (i_3 as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
        if chr_src[i_3 as usize] as ::core::ffi::c_int == NES_STATE_SRC_ROM as ::core::ffi::c_int {
            nes_load_chrrom_1k(nes as *mut nes_t, i_3, chr_bank[i_3 as usize]);
        } else if chr_src[i_3 as usize] as ::core::ffi::c_int
            == NES_STATE_SRC_RAM as ::core::ffi::c_int
            && !(*nes).nes_rom.chr_rom.is_null()
        {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i_3 as usize] =
                (*nes).nes_rom.chr_rom.offset(
                    (1024 as ::core::ffi::c_uint as uint32_t)
                        .wrapping_mul(chr_bank[i_3 as usize] as uint32_t)
                        as isize,
                );
        }
        i_3 = i_3.wrapping_add(1);
    }
    let mut i_4: uint8_t = 0 as uint8_t;
    while (i_4 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        if nt_src[i_4 as usize] as ::core::ffi::c_int == NES_STATE_SRC_VRAM as ::core::ffi::c_int {
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i_4 as usize] =
                &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024]).offset(
                    (*(&raw mut nt_page as *mut uint16_t).offset(i_4 as isize)
                        as ::core::ffi::c_uint
                        & 0x3 as ::core::ffi::c_uint) as isize,
                ) as *mut uint8_t;
            (*nes)
                .nes_ppu
                .c2rust_unnamed_7
                .c2rust_unnamed
                .name_table_mirrors[i_4 as usize] =
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i_4 as usize];
        }
        i_4 = i_4.wrapping_add(1);
    }
    if (*nes).nes_mapper.mapper_state_reapply.is_some() {
        (*nes)
            .nes_mapper
            .mapper_state_reapply
            .expect("non-null function pointer")(nes as *mut nes_t);
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_apply_cpu(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut pad: uint8_t = 0 as uint8_t;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.A);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.X);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.Y);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.SP);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u16(r, &raw mut (*nes).nes_cpu.PC);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.c2rust_unnamed.P);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.irq_counter);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.irq_nmi);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.irq_nmi_delay);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.irq_pending);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_cpu.opcode);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut pad);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u16(r, &raw mut (*nes).nes_cpu.cycles);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u16(r, &raw mut (*nes).nes_cpu.joypad.c2rust_unnamed.joypad);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read(
        r,
        &raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t as *mut ::core::ffi::c_void,
        NES_CPU_RAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_apply_ppu(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut xw: uint8_t = 0 as uint8_t;
    let mut ret: ::core::ffi::c_int = 0;
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_ppu.c2rust_unnamed.ppu_ctrl);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_ppu.c2rust_unnamed_0.ppu_mask);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_ppu.c2rust_unnamed_1.ppu_status);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut xw);
    if ret != NES_OK {
        return ret;
    }
    (*nes)
        .nes_ppu
        .c2rust_unnamed_2
        .set_x((xw as ::core::ffi::c_uint & 0x7 as ::core::ffi::c_uint) as uint8_t as uint8_t);
    (*nes).nes_ppu.c2rust_unnamed_2.set_w(
        ((xw as ::core::ffi::c_int >> 3 as ::core::ffi::c_int) as ::core::ffi::c_uint
            & 0x1 as ::core::ffi::c_uint) as uint8_t as uint8_t,
    );
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_ppu.oam_addr);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u8(r, &raw mut (*nes).nes_ppu.buffer);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u16(r, &raw mut (*nes).nes_ppu.c2rust_unnamed_3.v_reg);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read_u16(r, &raw mut (*nes).nes_ppu.c2rust_unnamed_4.t_reg);
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read(
        r,
        &raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024] as *mut ::core::ffi::c_void,
        NES_PPU_VRAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read(
        r,
        &raw mut (*nes).nes_ppu.c2rust_unnamed_5.oam_data as *mut uint8_t
            as *mut ::core::ffi::c_void,
        NES_PPU_OAM_SIZE as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    ret = nes_state_read(
        r,
        &raw mut (*nes).nes_ppu.palette_indexes as *mut uint8_t as *mut ::core::ffi::c_void,
        0x20 as uint32_t,
    );
    if ret != NES_OK {
        return ret;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_apply_apu(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut size: uint32_t = 0 as uint32_t;
    let mut ret: ::core::ffi::c_int = nes_state_read_u32(r, &raw mut size);
    if ret != NES_OK {
        return ret;
    }
    if size != ::core::mem::size_of::<nes_apu_t>() as uint32_t {
        return nes_state_skip(r, size);
    }
    return nes_state_read(r, &raw mut (*nes).nes_apu as *mut ::core::ffi::c_void, size);
}
unsafe extern "C" fn nes_state_apply_mapper(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut reg_size: uint16_t = 0 as uint16_t;
    let mut ret: ::core::ffi::c_int = nes_state_read_u16(r, &raw mut reg_size);
    if ret != NES_OK {
        return ret;
    }
    if reg_size as ::core::ffi::c_uint != 0 as ::core::ffi::c_uint {
        if (*nes).nes_mapper.mapper_register.is_null()
            || reg_size as ::core::ffi::c_int
                != (*nes).nes_mapper.mapper_state_size as ::core::ffi::c_int
        {
            ret = nes_state_skip(r, reg_size as uint32_t);
            if ret != NES_OK {
                return ret;
            }
        } else {
            ret = nes_state_read(r, (*nes).nes_mapper.mapper_register, reg_size as uint32_t);
            if ret != NES_OK {
                return ret;
            }
        }
    }
    if (*nes).nes_mapper.mapper_state_load.is_some() {
        ret = (*nes)
            .nes_mapper
            .mapper_state_load
            .expect("non-null function pointer")(nes as *mut nes_t, r);
        if ret != NES_OK {
            return ret;
        }
    }
    return NES_OK;
}
unsafe extern "C" fn nes_state_apply_ram(
    mut nes: *mut nes_t,
    mut r: *mut nes_state_reader_t,
    mut is_chr: ::core::ffi::c_int,
) -> ::core::ffi::c_int {
    let mut len: uint32_t = 0 as uint32_t;
    let mut copy: uint32_t = 0;
    let mut dst: *mut uint8_t = ::core::ptr::null_mut::<uint8_t>();
    let mut ret: ::core::ffi::c_int = nes_state_read_u32(r, &raw mut len);
    if ret != NES_OK {
        return ret;
    }
    if is_chr != 0 {
        dst = (*nes).nes_rom.chr_rom;
        copy = CHR_ROM_UNIT_SIZE as uint32_t;
    } else {
        dst = (*nes).nes_rom.sram;
        copy = SRAM_SIZE as uint32_t;
    }
    if dst.is_null() {
        return nes_state_skip(r, len);
    }
    if copy > len {
        copy = len;
    }
    ret = nes_state_read(r, dst as *mut ::core::ffi::c_void, copy);
    if ret != NES_OK {
        return ret;
    }
    if len > copy {
        ret = nes_state_skip(r, len.wrapping_sub(copy));
        if ret != NES_OK {
            return ret;
        }
    }
    let mut full: uint32_t = if is_chr != 0 {
        CHR_ROM_UNIT_SIZE as uint32_t
    } else {
        SRAM_SIZE as uint32_t
    };
    if len < full {
        nes_memset(
            dst.offset(len as isize) as *mut ::core::ffi::c_void,
            0 as ::core::ffi::c_int,
            full.wrapping_sub(len) as size_t,
        );
    }
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_state_load(
    mut nes: *mut nes_t,
    mut file_path: *const ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    let mut file: *mut FILE = ::core::ptr::null_mut::<FILE>();
    let mut h: nes_state_header_t = nes_state_header {
        format_version: 0,
        header_size: 0,
        rom_crc: 0,
        mapper: 0,
        flags: 0,
        payload_size: 0,
        payload_crc: 0,
    };
    let mut r: nes_state_reader_t = nes_state_reader {
        file: ::core::ptr::null_mut::<::core::ffi::c_void>(),
        crc: 0,
        bytes: 0,
        limit: 0,
        error: 0,
    };
    let mut remaining: uint32_t = 0;
    let mut ret: ::core::ffi::c_int = 0;
    if nes.is_null() || file_path.is_null() {
        return NES_STATE_ERR_ARG;
    }
    if (*nes).nes_rom.prg_rom.is_null() {
        return NES_STATE_ERR_ROM;
    }
    file = nes_fopen(
        file_path,
        b"rb\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if file.is_null() {
        return NES_STATE_ERR_IO;
    }
    ret = nes_state_read_header(file, &raw mut h);
    if ret == NES_OK {
        ret = nes_state_verify_sections(file, &raw mut h);
    }
    if ret == NES_OK {
        if h.rom_crc != (*nes).nes_rom.rom_crc
            || h.mapper as ::core::ffi::c_int != (*nes).nes_rom.mapper_number as ::core::ffi::c_int
        {
            ret = NES_STATE_ERR_ROM;
        }
    }
    if ret != NES_OK {
        nes_fclose(file);
        return ret;
    }
    ret = nes_state_begin_payload(file, &raw mut r, &raw mut h);
    remaining = h.payload_size;
    while ret == NES_OK && remaining >= NES_STATE_SECTION_HEADER as uint32_t {
        let mut tag: [::core::ffi::c_char; 4] = [0; 4];
        let mut version: uint8_t = 0 as uint8_t;
        let mut len: uint32_t = 0 as uint32_t;
        let mut before: ::core::ffi::c_long = 0;
        ret = nes_state_next_section(
            &raw mut r,
            &raw mut tag as *mut ::core::ffi::c_char,
            &raw mut version,
            &raw mut len,
        );
        if ret != NES_OK {
            break;
        }
        before = nes_ftell(file);
        remaining = remaining.wrapping_sub(NES_STATE_SECTION_HEADER as uint32_t);
        if len > remaining {
            ret = NES_STATE_ERR_TRUNC;
            break;
        } else {
            if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_BUS.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_bus(nes, &raw mut r);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_CPU.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_cpu(nes, &raw mut r);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_PPU.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_ppu(nes, &raw mut r);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_APU.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_apu(nes, &raw mut r);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_MAP.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_mapper(nes, &raw mut r);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_SRAM.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_ram(nes, &raw mut r, 0 as ::core::ffi::c_int);
            } else if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_CRAM.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                ret = nes_state_apply_ram(nes, &raw mut r, 1 as ::core::ffi::c_int);
            } else {
                ret = nes_state_skip(&raw mut r, len);
            }
            if ret == NES_OK {
                if nes_fseek(file, before + len as ::core::ffi::c_long, SEEK_SET)
                    != 0 as ::core::ffi::c_int
                {
                    ret = NES_STATE_ERR_IO;
                    break;
                }
            }
            remaining = remaining.wrapping_sub(len);
            if nes_memcmp(
                &raw mut tag as *mut ::core::ffi::c_char as *const ::core::ffi::c_void,
                NES_STATE_TAG_END.as_ptr() as *const ::core::ffi::c_void,
                4 as size_t,
            ) == 0 as ::core::ffi::c_int
            {
                break;
            }
        }
    }
    nes_fclose(file);
    if ret != NES_OK {
        return ret;
    }
    nes_palette_generate(nes as *mut nes_t);
    nes_sram_save(nes);
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_sram_save(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    let mut file: *mut FILE = ::core::ptr::null_mut::<FILE>();
    if nes.is_null()
        || (*nes).nes_rom.sram_persist as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
    {
        return NES_OK;
    }
    let mut path: [::core::ffi::c_char; 256] = [0; 256];
    if !(*nes).nes_mapper.mapper_battery.is_null()
        && (*nes).nes_mapper.mapper_battery_size != 0 as uint32_t
    {
        if nes_state_build_path(
            &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char,
            NES_STATE_SRAM_EXT.as_ptr(),
            &raw mut path as *mut ::core::ffi::c_char,
            ::core::mem::size_of::<[::core::ffi::c_char; 256]>() as size_t,
        ) != NES_OK
        {
            return NES_STATE_ERR_ARG;
        }
        file = nes_fopen(
            &raw mut path as *mut ::core::ffi::c_char,
            b"wb\0" as *const u8 as *const ::core::ffi::c_char,
        );
        if file.is_null() {
            return NES_STATE_ERR_IO;
        }
        if nes_fwrite(
            (*nes).nes_mapper.mapper_battery as *const ::core::ffi::c_void,
            1 as size_t,
            (*nes).nes_mapper.mapper_battery_size as size_t,
            file,
        ) != (*nes).nes_mapper.mapper_battery_size as size_t
        {
            nes_fclose(file);
            return NES_STATE_ERR_IO;
        }
        nes_fclose(file);
        (*nes).nes_rom.sram_dirty = 0 as uint8_t;
        return NES_OK;
    }
    let mut path_0: [::core::ffi::c_char; 256] = [0; 256];
    let mut ret: ::core::ffi::c_int = 0;
    if nes.is_null() || (*nes).nes_rom.sram.is_null() {
        return NES_STATE_ERR_ARG;
    }
    ret = nes_state_build_path(
        &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char,
        NES_STATE_SRAM_EXT.as_ptr(),
        &raw mut path_0 as *mut ::core::ffi::c_char,
        ::core::mem::size_of::<[::core::ffi::c_char; 256]>() as size_t,
    );
    if ret != NES_OK {
        return ret;
    }
    file = nes_fopen(
        &raw mut path_0 as *mut ::core::ffi::c_char,
        b"wb\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if file.is_null() {
        return NES_STATE_ERR_IO;
    }
    if nes_fwrite(
        (*nes).nes_rom.sram as *const ::core::ffi::c_void,
        1 as size_t,
        SRAM_SIZE as size_t,
        file,
    ) != SRAM_SIZE as size_t
    {
        nes_fclose(file);
        return NES_STATE_ERR_IO;
    }
    if nes_fclose(file) != 0 as ::core::ffi::c_int {
        return NES_STATE_ERR_IO;
    }
    (*nes).nes_rom.sram_dirty = 0 as uint8_t;
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_sram_load(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    let mut file: *mut FILE = ::core::ptr::null_mut::<FILE>();
    if nes.is_null()
        || (*nes).nes_rom.sram_persist as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
    {
        return NES_OK;
    }
    let mut path: [::core::ffi::c_char; 256] = [0; 256];
    if !(*nes).nes_mapper.mapper_battery.is_null()
        && (*nes).nes_mapper.mapper_battery_size != 0 as uint32_t
    {
        let mut _got_battery: size_t = 0;
        if nes_state_build_path(
            &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char,
            NES_STATE_SRAM_EXT.as_ptr(),
            &raw mut path as *mut ::core::ffi::c_char,
            ::core::mem::size_of::<[::core::ffi::c_char; 256]>() as size_t,
        ) != NES_OK
        {
            return NES_STATE_ERR_ARG;
        }
        file = nes_fopen(
            &raw mut path as *mut ::core::ffi::c_char,
            b"rb\0" as *const u8 as *const ::core::ffi::c_char,
        );
        if file.is_null() {
            return NES_OK;
        }
        nes_memset(
            (*nes).nes_mapper.mapper_battery as *mut ::core::ffi::c_void,
            0 as ::core::ffi::c_int,
            (*nes).nes_mapper.mapper_battery_size as size_t,
        );
        _got_battery = nes_fread(
            (*nes).nes_mapper.mapper_battery as *mut ::core::ffi::c_void,
            1 as size_t,
            (*nes).nes_mapper.mapper_battery_size as size_t,
            file,
        );
        nes_fclose(file);
        (*nes).nes_rom.sram_dirty = 0 as uint8_t;
        return NES_OK;
    }
    let mut path_0: [::core::ffi::c_char; 256] = [0; 256];
    let mut got: size_t = 0;
    let mut ret: ::core::ffi::c_int = 0;
    if nes.is_null() || (*nes).nes_rom.sram.is_null() {
        return NES_STATE_ERR_ARG;
    }
    ret = nes_state_build_path(
        &raw mut (*nes).nes_rom.rom_path as *mut ::core::ffi::c_char,
        NES_STATE_SRAM_EXT.as_ptr(),
        &raw mut path_0 as *mut ::core::ffi::c_char,
        ::core::mem::size_of::<[::core::ffi::c_char; 256]>() as size_t,
    );
    if ret != NES_OK {
        return ret;
    }
    file = nes_fopen(
        &raw mut path_0 as *mut ::core::ffi::c_char,
        b"rb\0" as *const u8 as *const ::core::ffi::c_char,
    );
    if file.is_null() {
        return NES_OK;
    }
    nes_memset(
        (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        SRAM_SIZE as size_t,
    );
    got = nes_fread(
        (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
        1 as size_t,
        SRAM_SIZE as size_t,
        file,
    );
    nes_fclose(file);
    if got == 0 as size_t {
        return NES_STATE_ERR_IO;
    }
    (*nes).nes_rom.sram_dirty = 0 as uint8_t;
    return NES_OK;
}
