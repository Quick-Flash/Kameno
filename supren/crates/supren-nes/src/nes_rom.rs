/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use ::c2rust_bitfields;
extern "C" {
    pub type _IO_wide_data;
    pub type _IO_codecvt;
    pub type _IO_marker;
    fn nes_malloc(num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void;
    fn nes_free(address: *mut ::core::ffi::c_void);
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
    fn nes_fseek(
        stream: *mut FILE,
        offset: ::core::ffi::c_long,
        whence: ::core::ffi::c_int,
    ) -> ::core::ffi::c_int;
    fn nes_fclose(stream: *mut FILE) -> ::core::ffi::c_int;
    fn nes_cpu_init(nes: *mut nes_t);
    fn nes_ppu_init(nes: *mut nes_t);
    fn nes_ppu_screen_mirrors(nes: *mut nes_t, mirror_type: nes_mirror_type_t);
    fn nes_apu_init(nes: *mut nes_t);
    fn nes_sram_save(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_sram_load(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_load_mapper(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_timing_set_pal(nes: *mut nes_t);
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
pub type C2RustUnnamed_51 = ::core::ffi::c_int;
pub const NES_STREAM_ERR_READ: C2RustUnnamed_51 = -3;
pub const NES_STREAM_ERR_SEEK: C2RustUnnamed_51 = -2;
pub const NES_STREAM_ERR_NO_FILE: C2RustUnnamed_51 = -1;
pub const NES_STREAM_OK: C2RustUnnamed_51 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_header_ines_t {
    pub identification: [uint8_t; 4],
    pub prg_rom_size: uint8_t,
    pub chr_rom_size: uint8_t,
    pub c2rust_unnamed: C2RustUnnamed_55,
    pub c2rust_unnamed_0: C2RustUnnamed_54,
    pub prg_ram_size: uint8_t,
    pub c2rust_unnamed_1: C2RustUnnamed_53,
    pub c2rust_unnamed_2: C2RustUnnamed_52,
    pub Reserved: [uint8_t; 5],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_52 {
    #[bitfield(name = "tv_system_ex", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "2..=3")]
    #[bitfield(name = "prg_rom", ty = "uint8_t", bits = "4..=4")]
    #[bitfield(name = "board_conflicts", ty = "uint8_t", bits = "5..=5")]
    #[bitfield(name = "c2rust_unnamed_0", ty = "uint8_t", bits = "6..=7")]
    pub tv_system_ex_c2rust_unnamed_prg_rom_board_conflicts_c2rust_unnamed_0: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_53 {
    #[bitfield(name = "tv_system", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "1..=7")]
    pub tv_system_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_54 {
    #[bitfield(name = "unisystem", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "playchoice_10", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "identifier", ty = "uint8_t", bits = "2..=3")]
    #[bitfield(name = "mapper_number_h", ty = "uint8_t", bits = "4..=7")]
    pub unisystem_playchoice_10_identifier_mapper_number_h: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_55 {
    #[bitfield(name = "mirroring", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "save", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "trainer", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "four_screen", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "mapper_number_l", ty = "uint8_t", bits = "4..=7")]
    pub mirroring_save_trainer_four_screen_mapper_number_l: [u8; 1],
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_header_nes2_t {
    pub identification: [uint8_t; 4],
    pub prg_rom_size_l: uint8_t,
    pub chr_rom_size_l: uint8_t,
    pub c2rust_unnamed: C2RustUnnamed_65,
    pub c2rust_unnamed_0: C2RustUnnamed_64,
    pub c2rust_unnamed_1: C2RustUnnamed_63,
    pub c2rust_unnamed_2: C2RustUnnamed_62,
    pub c2rust_unnamed_3: C2RustUnnamed_61,
    pub c2rust_unnamed_4: C2RustUnnamed_60,
    pub c2rust_unnamed_5: C2RustUnnamed_59,
    pub c2rust_unnamed_6: C2RustUnnamed_58,
    pub c2rust_unnamed_7: C2RustUnnamed_57,
    pub c2rust_unnamed_8: C2RustUnnamed_56,
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_56 {
    #[bitfield(name = "expansion_device", ty = "uint8_t", bits = "0..=5")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "6..=7")]
    pub expansion_device_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_57 {
    #[bitfield(name = "miscellaneous_number", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "2..=7")]
    pub miscellaneous_number_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_58 {
    #[bitfield(name = "ppu_type", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "hardware_type", ty = "uint8_t", bits = "4..=7")]
    pub ppu_type_hardware_type: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_59 {
    #[bitfield(name = "timing_mode", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "c2rust_unnamed", ty = "uint8_t", bits = "2..=7")]
    pub timing_mode_c2rust_unnamed: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_60 {
    #[bitfield(name = "chr_ram_size_m", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "chr_nvram_size_m", ty = "uint8_t", bits = "4..=7")]
    pub chr_ram_size_m_chr_nvram_size_m: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_61 {
    #[bitfield(name = "prg_ram_size_m", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "eeprom_size_m", ty = "uint8_t", bits = "4..=7")]
    pub prg_ram_size_m_eeprom_size_m: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_62 {
    #[bitfield(name = "prg_rom_size_m", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "chr_rom_size_m", ty = "uint8_t", bits = "4..=7")]
    pub prg_rom_size_m_chr_rom_size_m: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_63 {
    #[bitfield(name = "mapper_number_h", ty = "uint8_t", bits = "0..=3")]
    #[bitfield(name = "submapper", ty = "uint8_t", bits = "4..=7")]
    pub mapper_number_h_submapper: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_64 {
    #[bitfield(name = "console_type", ty = "uint8_t", bits = "0..=1")]
    #[bitfield(name = "identifier", ty = "uint8_t", bits = "2..=3")]
    #[bitfield(name = "mapper_number_m", ty = "uint8_t", bits = "4..=7")]
    pub console_type_identifier_mapper_number_m: [u8; 1],
}
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct C2RustUnnamed_65 {
    #[bitfield(name = "mirroring", ty = "uint8_t", bits = "0..=0")]
    #[bitfield(name = "save", ty = "uint8_t", bits = "1..=1")]
    #[bitfield(name = "trainer", ty = "uint8_t", bits = "2..=2")]
    #[bitfield(name = "four_screen", ty = "uint8_t", bits = "3..=3")]
    #[bitfield(name = "mapper_number_l", ty = "uint8_t", bits = "4..=7")]
    pub mirroring_save_trainer_four_screen_mapper_number_l: [u8; 1],
}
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
pub struct nes_romdb_entry_t {
    pub crc32: uint32_t,
    pub mapper: uint16_t,
    pub vrc4d: uint8_t,
    pub pal: uint8_t,
    pub mirror: uint8_t,
    pub mmc1_strict: uint8_t,
    pub prg_ram: uint8_t,
}
pub const SEEK_SET: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const SEEK_CUR: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_PATH_MAX: ::core::ffi::c_int = 256 as ::core::ffi::c_int;
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const TRAINER_SIZE: ::core::ffi::c_int = 0x200 as ::core::ffi::c_int;
pub const PRG_ROM_UNIT_SIZE: ::core::ffi::c_int = 0x4000 as ::core::ffi::c_int;
pub const CHR_ROM_UNIT_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const NES_ERROR: ::core::ffi::c_int = -(1 as ::core::ffi::c_int);
#[no_mangle]
pub unsafe extern "C" fn nes_rom_stream_error(mut nes: *const nes_t) -> ::core::ffi::c_int {
    return NES_STREAM_OK as ::core::ffi::c_int;
}
pub(crate) unsafe extern "C" fn nes_crc32_update(
    mut crc: uint32_t,
    mut data: *const uint8_t,
    mut len: size_t,
) -> uint32_t {
    let mut i: size_t = 0 as size_t;
    while i < len {
        crc ^= *data.offset(i as isize) as uint32_t;
        let mut j: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
        while j < 8 as ::core::ffi::c_int {
            crc = crc >> 1 as ::core::ffi::c_uint
                ^ 0xedb88320 as uint32_t & -((crc & 1 as uint32_t) as int32_t) as uint32_t;
            j += 1;
        }
        i = i.wrapping_add(1);
    }
    return crc;
}
pub(crate) unsafe extern "C" fn nes_rom_apply_mirror_override(mut nes: *mut nes_t) {
    match (*nes).nes_rom.mirror_override as ::core::ffi::c_int {
        1 => {
            nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_VERTICAL);
        }
        2 => {
            nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_HORIZONTAL);
        }
        3 => {
            nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN0);
        }
        4 => {
            nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN1);
        }
        _ => {}
    };
}
static mut romdb: [nes_romdb_entry_t; 37] = [
    nes_romdb_entry_t {
        crc32: 0x3f15d20d as uint32_t,
        mapper: 153 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xf141525 as uint32_t,
        mapper: 33 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xba481dd8 as uint32_t,
        mapper: 0 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x4a9b9dc0 as uint32_t,
        mapper: 0 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x73298c87 as uint32_t,
        mapper: 37 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x5caa3e61 as uint32_t,
        mapper: 144 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xc247cc80 as uint32_t,
        mapper: 210 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x62dde924 as uint32_t,
        mapper: 199 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x9247c38d as uint32_t,
        mapper: 119 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 1 as uint8_t,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x91b4b1d7 as uint32_t,
        mapper: 66 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 1 as uint8_t,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xa713dd30 as uint32_t,
        mapper: 69 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 1 as uint8_t,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x2c33161d as uint32_t,
        mapper: 1 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 1 as uint8_t,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x69759626 as uint32_t,
        mapper: 0 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 1 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xdbdd55d as uint32_t,
        mapper: 25 as uint16_t,
        vrc4d: 1 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xddcfb058 as uint32_t,
        mapper: 121 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0xb1d03104 as uint32_t,
        mapper: 11 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0,
        mirror: 0,
        mmc1_strict: 0,
        prg_ram: 0,
    },
    nes_romdb_entry_t {
        crc32: 0x1357944 as uint32_t,
        mapper: 99 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x2019fe65 as uint32_t,
        mapper: 67 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x9ae2baa0 as uint32_t,
        mapper: 99 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x52c501d0 as uint32_t,
        mapper: 206 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x12012cd9 as uint32_t,
        mapper: 206 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xc9ee15a7 as uint32_t,
        mapper: 3 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x283ad224 as uint32_t,
        mapper: 32 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x6175b9a0 as uint32_t,
        mapper: 235 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x4962c024 as uint32_t,
        mapper: 242 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xc5e5c5b2 as uint32_t,
        mapper: 115 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x6e149729 as uint32_t,
        mapper: 189 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x54d98b79 as uint32_t,
        mapper: 241 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x6bc65d7e as uint32_t,
        mapper: 140 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x44c20420 as uint32_t,
        mapper: 176 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x2c41438 as uint32_t,
        mapper: 176 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xd98db53 as uint32_t,
        mapper: 114 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xfb2b6b10 as uint32_t,
        mapper: 241 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0xb5e83c9a as uint32_t,
        mapper: 177 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x7eb2c12 as uint32_t,
        mapper: 208 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x48239b42 as uint32_t,
        mapper: 4 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
    nes_romdb_entry_t {
        crc32: 0x8599d7a1 as uint32_t,
        mapper: 198 as uint16_t,
        vrc4d: 0 as uint8_t,
        pal: 0 as uint8_t,
        mirror: 0 as uint8_t,
        mmc1_strict: 0 as uint8_t,
        prg_ram: 0 as uint8_t,
    },
];
unsafe extern "C" fn nes_rom_apply_trainer(
    mut nes: *mut nes_t,
    mut nes_file: *mut ::core::ffi::c_void,
    mut trainer_offset: ::core::ffi::c_long,
) -> ::core::ffi::c_int {
    if (*nes).nes_rom.sram.is_null() {
        return NES_OK;
    }
    if nes_fseek(nes_file as *mut FILE, trainer_offset, SEEK_SET) != 0 as ::core::ffi::c_int {
        return NES_ERROR;
    }
    if nes_fread(
        (*nes)
            .nes_rom
            .sram
            .offset(0x1000 as ::core::ffi::c_int as isize) as *mut ::core::ffi::c_void,
        TRAINER_SIZE as size_t,
        1 as size_t,
        nes_file as *mut FILE,
    ) == 0 as size_t
    {
        return NES_ERROR;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_romdb_lookup(mut nes: *mut nes_t) {
    if (*nes).nes_rom.prg_rom.is_null() {
        return;
    }
    let mut prg_len: size_t =
        (PRG_ROM_UNIT_SIZE as size_t).wrapping_mul((*nes).nes_rom.prg_rom_size as size_t);
    let mut chr_len: size_t =
        (CHR_ROM_UNIT_SIZE as size_t).wrapping_mul((*nes).nes_rom.chr_rom_size as size_t);
    let mut c: uint32_t = 0xffffffff as uint32_t;
    c = nes_crc32_update(c, (*nes).nes_rom.prg_rom, prg_len);
    if chr_len > 0 as size_t && !(*nes).nes_rom.chr_rom.is_null() {
        c = nes_crc32_update(c, (*nes).nes_rom.chr_rom, chr_len);
    }
    let mut crc: uint32_t = c ^ 0xffffffff as uint32_t;
    nes_romdb_apply(nes, crc);
}
pub(crate) unsafe fn nes_romdb_apply(nes: *mut nes_t, crc: u32) {
    (*nes).nes_rom.rom_crc = crc;
    let mut i: size_t = 0 as size_t;
    while i
        < (::core::mem::size_of::<[nes_romdb_entry_t; 37]>() as usize)
            .wrapping_div(::core::mem::size_of::<nes_romdb_entry_t>() as usize)
    {
        if romdb[i as usize].crc32 == crc {
            if romdb[i as usize].pal != 0 {
                nes_timing_set_pal(nes);
            }
            (*nes).nes_rom.mapper_number = romdb[i as usize].mapper;
            (*nes).nes_rom.vrc4d = romdb[i as usize].vrc4d;
            (*nes).nes_rom.mirror_override = romdb[i as usize].mirror;
            (*nes).nes_rom.mmc1_strict = romdb[i as usize].mmc1_strict;
            (*nes).nes_rom.prg_ram = romdb[i as usize].prg_ram;
            return;
        }
        i = i.wrapping_add(1);
    }
}
unsafe fn nes_rom_header_timing(nes: *mut nes_t, header: *const u8) -> i32 {
    // Legacy unsafe loaders already require a complete 16-byte header.
    let region = if *header.add(7) & 12 == 8 {
        *header.add(12) & 3
    } else {
        *header.add(9) & 1
    };
    if region == 3 {
        return NES_ERROR;
    }
    crate::nes::nes_timing_set_ntsc(nes);
    if region == 1 {
        crate::nes::nes_timing_set_pal(nes);
    }
    NES_OK
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_file(
    mut nes: *mut nes_t,
    mut file_path: *const ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    let mut trainer_file: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
    let mut current_block: u64;
    let mut nes_header_info: nes_header_ines_t = nes_header_ines_t {
        identification: [0 as ::core::ffi::c_int as uint8_t, 0, 0, 0],
        prg_rom_size: 0,
        chr_rom_size: 0,
        c2rust_unnamed: C2RustUnnamed_55 {
            mirroring_save_trainer_four_screen_mapper_number_l: [0; 1],
        },
        c2rust_unnamed_0: C2RustUnnamed_54 {
            unisystem_playchoice_10_identifier_mapper_number_h: [0; 1],
        },
        prg_ram_size: 0,
        c2rust_unnamed_1: C2RustUnnamed_53 {
            tv_system_c2rust_unnamed: [0; 1],
        },
        c2rust_unnamed_2: C2RustUnnamed_52 {
            tv_system_ex_c2rust_unnamed_prg_rom_board_conflicts_c2rust_unnamed_0: [0; 1],
        },
        Reserved: [0; 5],
    };
    let mut nes_file: *mut ::core::ffi::c_void = nes_fopen(
        file_path,
        b"rb\0" as *const u8 as *const ::core::ffi::c_char,
    ) as *mut ::core::ffi::c_void;
    if !nes_file.is_null() {
        let mut path_len: size_t = 0 as size_t;
        while *file_path.offset(path_len as isize) as ::core::ffi::c_int != '\0' as i32
            && path_len.wrapping_add(1 as size_t) < NES_PATH_MAX as size_t
        {
            (*nes).nes_rom.rom_path[path_len as usize] = *file_path.offset(path_len as isize);
            path_len = path_len.wrapping_add(1);
        }
        (*nes).nes_rom.rom_path[path_len as usize] = '\0' as i32 as ::core::ffi::c_char;
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut uint8_t;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset(
                (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
                0 as ::core::ffi::c_int,
                SRAM_SIZE as size_t,
            );
            if nes_fread(
                &raw mut nes_header_info as *mut ::core::ffi::c_void,
                ::core::mem::size_of::<nes_header_ines_t>() as size_t,
                1 as size_t,
                nes_file as *mut FILE,
            ) != 0
            {
                if !(nes_memcmp(
                    &raw mut nes_header_info.identification as *mut uint8_t
                        as *const ::core::ffi::c_void,
                    b"NES\x1A\0" as *const u8 as *const ::core::ffi::c_char
                        as *const ::core::ffi::c_void,
                    4 as size_t,
                ) != 0)
                    && nes_rom_header_timing(nes, (&raw const nes_header_info).cast()) == NES_OK
                {
                    if nes_header_info.c2rust_unnamed.trainer() != 0 {
                        nes_fseek(
                            nes_file as *mut FILE,
                            TRAINER_SIZE as ::core::ffi::c_long,
                            SEEK_CUR,
                        );
                    }
                    if nes_header_info.c2rust_unnamed_0.identifier() as ::core::ffi::c_int
                        == 2 as ::core::ffi::c_int
                    {
                        let mut nes2_header_info: *mut nes_header_nes2_t =
                            &raw mut nes_header_info as *mut nes_header_nes2_t;
                        (*nes).nes_rom.prg_rom_size =
                            (((*nes2_header_info).c2rust_unnamed_2.prg_rom_size_m()
                                as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int
                                & 0xf00 as ::core::ffi::c_int
                                | (*nes2_header_info).prg_rom_size_l as ::core::ffi::c_int)
                                as uint16_t;
                        (*nes).nes_rom.chr_rom_size =
                            (((*nes2_header_info).c2rust_unnamed_2.chr_rom_size_m()
                                as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int
                                & 0xf00 as ::core::ffi::c_int
                                | (*nes2_header_info).chr_rom_size_l as ::core::ffi::c_int)
                                as uint16_t;
                        (*nes).nes_rom.mapper_number =
                            (((*nes2_header_info).c2rust_unnamed_1.mapper_number_h()
                                as ::core::ffi::c_int)
                                << 8 as ::core::ffi::c_int
                                & 0xf00 as ::core::ffi::c_int
                                | ((*nes2_header_info).c2rust_unnamed_0.mapper_number_m()
                                    as ::core::ffi::c_int)
                                    << 4 as ::core::ffi::c_int
                                    & 0xf0 as ::core::ffi::c_int
                                | (*nes2_header_info).c2rust_unnamed.mapper_number_l()
                                    as ::core::ffi::c_int
                                    & 0xf as ::core::ffi::c_int)
                                as uint16_t;
                    } else {
                        let mut ines_header_info: *mut nes_header_ines_t = &raw mut nes_header_info;
                        (*nes).nes_rom.prg_rom_size = (*ines_header_info).prg_rom_size as uint16_t;
                        (*nes).nes_rom.chr_rom_size = (*ines_header_info).chr_rom_size as uint16_t;
                        if (*ines_header_info).Reserved[1 as ::core::ffi::c_int as usize]
                            as ::core::ffi::c_int
                            | (*ines_header_info).Reserved[2 as ::core::ffi::c_int as usize]
                                as ::core::ffi::c_int
                            | (*ines_header_info).Reserved[3 as ::core::ffi::c_int as usize]
                                as ::core::ffi::c_int
                            | (*ines_header_info).Reserved[4 as ::core::ffi::c_int as usize]
                                as ::core::ffi::c_int
                            != 0
                        {
                            (*nes).nes_rom.mapper_number =
                                (*ines_header_info).c2rust_unnamed.mapper_number_l() as uint16_t;
                        } else {
                            (*nes).nes_rom.mapper_number =
                                ((*ines_header_info).c2rust_unnamed.mapper_number_l()
                                    as ::core::ffi::c_int
                                    | ((*ines_header_info).c2rust_unnamed_0.mapper_number_h()
                                        as ::core::ffi::c_int)
                                        << 4 as ::core::ffi::c_int)
                                    as uint16_t;
                        }
                    }
                    (*nes).nes_rom.mirroring_type = nes_header_info.c2rust_unnamed.mirroring();
                    (*nes).nes_rom.four_screen = nes_header_info.c2rust_unnamed.four_screen();
                    (*nes).nes_rom.save_ram = nes_header_info.c2rust_unnamed.save();
                    (*nes).nes_rom.prg_rom = nes_malloc(
                        PRG_ROM_UNIT_SIZE * (*nes).nes_rom.prg_rom_size as ::core::ffi::c_int,
                    ) as *mut uint8_t;
                    if !(*nes).nes_rom.prg_rom.is_null() {
                        if !(nes_fread(
                            (*nes).nes_rom.prg_rom as *mut ::core::ffi::c_void,
                            PRG_ROM_UNIT_SIZE as size_t,
                            (*nes).nes_rom.prg_rom_size as size_t,
                            nes_file as *mut FILE,
                        ) == 0 as size_t)
                        {
                            (*nes).nes_rom.chr_rom = nes_malloc(
                                CHR_ROM_UNIT_SIZE
                                    * (if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int != 0 {
                                        (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int
                                    } else {
                                        1 as ::core::ffi::c_int
                                    }),
                            ) as *mut uint8_t;
                            if !(*nes).nes_rom.chr_rom.is_null() {
                                if (*nes).nes_rom.chr_rom_size != 0 {
                                    if nes_fread(
                                        (*nes).nes_rom.chr_rom as *mut ::core::ffi::c_void,
                                        CHR_ROM_UNIT_SIZE as size_t,
                                        (*nes).nes_rom.chr_rom_size as size_t,
                                        nes_file as *mut FILE,
                                    ) == 0 as size_t
                                    {
                                        current_block = 445791754503656910;
                                    } else {
                                        current_block = 5529461102203738653;
                                    }
                                } else {
                                    current_block = 5529461102203738653;
                                }
                                match current_block {
                                    445791754503656910 => {}
                                    _ => {
                                        nes_cpu_init(nes as *mut nes_t);
                                        nes_romdb_lookup(nes);
                                        nes_apu_init(nes as *mut nes_t);
                                        nes_ppu_init(nes as *mut nes_t);
                                        if !(nes_load_mapper(nes as *mut nes_t) != 0) {
                                            (*nes)
                                                .nes_mapper
                                                .mapper_init
                                                .expect("non-null function pointer")(
                                                nes as *mut nes_t,
                                            );
                                            nes_rom_apply_mirror_override(nes);
                                            nes_sram_load(nes as *mut nes_t);
                                            trainer_file = nes_file;
                                            if !(nes_header_info.c2rust_unnamed.trainer()
                                                as ::core::ffi::c_int
                                                != 0
                                                && nes_rom_apply_trainer(
                                                    nes,
                                                    trainer_file,
                                                    ::core::mem::size_of::<nes_header_ines_t>()
                                                        as ::core::ffi::c_long,
                                                ) != NES_OK)
                                            {
                                                nes_fclose(nes_file as *mut FILE);
                                                return NES_OK;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if !nes_file.is_null() {
        nes_fclose(nes_file as *mut FILE);
    }
    if !nes.is_null() {
        nes_unload_file(nes);
    }
    return NES_ERROR;
}
#[no_mangle]
pub unsafe extern "C" fn nes_unload_file(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    if (*nes).nes_rom.sram_persist as ::core::ffi::c_int != 0
        && (*nes).nes_rom.rom_path[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            != '\0' as i32
        && ((*nes).nes_rom.sram_dirty as ::core::ffi::c_int != 0
            || !(*nes).nes_mapper.mapper_battery.is_null())
    {
        nes_sram_save(nes as *mut nes_t);
    }
    if (*nes).nes_mapper.mapper_deinit.is_some() {
        (*nes)
            .nes_mapper
            .mapper_deinit
            .expect("non-null function pointer")(nes as *mut nes_t);
    }
    if !(*nes).nes_rom.prg_rom.is_null() {
        nes_free((*nes).nes_rom.prg_rom as *mut ::core::ffi::c_void);
        (*nes).nes_rom.prg_rom = ::core::ptr::null_mut::<uint8_t>();
    }
    if !(*nes).nes_rom.chr_rom.is_null() {
        nes_free((*nes).nes_rom.chr_rom as *mut ::core::ffi::c_void);
        (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<uint8_t>();
    }
    if !(*nes).nes_rom.sram.is_null() {
        nes_free((*nes).nes_rom.sram as *mut ::core::ffi::c_void);
        (*nes).nes_rom.sram = ::core::ptr::null_mut::<uint8_t>();
    }
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_load_rom(
    mut nes: *mut nes_t,
    mut nes_rom: *const uint8_t,
) -> ::core::ffi::c_int {
    let mut nes_bin: *mut uint8_t = ::core::ptr::null_mut::<uint8_t>();
    let mut current_block: u64;
    let mut nes_header_info: *mut nes_header_ines_t = nes_rom as *mut nes_header_ines_t;
    (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut uint8_t;
    if !(*nes).nes_rom.sram.is_null() {
        nes_memset(
            (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
            0 as ::core::ffi::c_int,
            SRAM_SIZE as size_t,
        );
        if !(nes_memcmp(
            &raw mut (*nes_header_info).identification as *mut uint8_t
                as *const ::core::ffi::c_void,
            b"NES\x1A\0" as *const u8 as *const ::core::ffi::c_char as *const ::core::ffi::c_void,
            4 as size_t,
        ) != 0)
            && nes_rom_header_timing(nes, nes_rom) == NES_OK
        {
            nes_bin = (nes_rom as *mut uint8_t)
                .offset(::core::mem::size_of::<nes_header_ines_t>() as usize as isize);
            if (*nes_header_info).c2rust_unnamed.trainer() != 0 {
                nes_bin = nes_bin.offset(TRAINER_SIZE as isize);
            }
            if (*nes_header_info).c2rust_unnamed_0.identifier() as ::core::ffi::c_int
                == 2 as ::core::ffi::c_int
            {
                let mut nes2_header_info: *mut nes_header_nes2_t =
                    nes_header_info as *mut nes_header_nes2_t;
                (*nes).nes_rom.prg_rom_size =
                    (((*nes2_header_info).c2rust_unnamed_2.prg_rom_size_m() as ::core::ffi::c_int)
                        << 8 as ::core::ffi::c_int
                        & 0xf00 as ::core::ffi::c_int
                        | (*nes2_header_info).prg_rom_size_l as ::core::ffi::c_int)
                        as uint16_t;
                (*nes).nes_rom.chr_rom_size =
                    (((*nes2_header_info).c2rust_unnamed_2.chr_rom_size_m() as ::core::ffi::c_int)
                        << 8 as ::core::ffi::c_int
                        & 0xf00 as ::core::ffi::c_int
                        | (*nes2_header_info).chr_rom_size_l as ::core::ffi::c_int)
                        as uint16_t;
                (*nes).nes_rom.mapper_number =
                    (((*nes2_header_info).c2rust_unnamed_1.mapper_number_h() as ::core::ffi::c_int)
                        << 8 as ::core::ffi::c_int
                        & 0xf00 as ::core::ffi::c_int
                        | ((*nes2_header_info).c2rust_unnamed_0.mapper_number_m()
                            as ::core::ffi::c_int)
                            << 4 as ::core::ffi::c_int
                            & 0xf0 as ::core::ffi::c_int
                        | (*nes2_header_info).c2rust_unnamed.mapper_number_l()
                            as ::core::ffi::c_int
                            & 0xf as ::core::ffi::c_int) as uint16_t;
            } else {
                let mut ines_header_info: *mut nes_header_ines_t = nes_header_info;
                (*nes).nes_rom.prg_rom_size = (*ines_header_info).prg_rom_size as uint16_t;
                (*nes).nes_rom.chr_rom_size = (*ines_header_info).chr_rom_size as uint16_t;
                if (*ines_header_info).Reserved[1 as ::core::ffi::c_int as usize]
                    as ::core::ffi::c_int
                    | (*ines_header_info).Reserved[2 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                    | (*ines_header_info).Reserved[3 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                    | (*ines_header_info).Reserved[4 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                    != 0
                {
                    (*nes).nes_rom.mapper_number =
                        (*ines_header_info).c2rust_unnamed.mapper_number_l() as uint16_t;
                } else {
                    (*nes).nes_rom.mapper_number =
                        ((*ines_header_info).c2rust_unnamed.mapper_number_l() as ::core::ffi::c_int
                            | ((*ines_header_info).c2rust_unnamed_0.mapper_number_h()
                                as ::core::ffi::c_int)
                                << 4 as ::core::ffi::c_int) as uint16_t;
                }
            }
            (*nes).nes_rom.mirroring_type = (*nes_header_info).c2rust_unnamed.mirroring();
            (*nes).nes_rom.four_screen = (*nes_header_info).c2rust_unnamed.four_screen();
            (*nes).nes_rom.save_ram = (*nes_header_info).c2rust_unnamed.save();
            (*nes).nes_rom.prg_rom = nes_bin;
            nes_bin = nes_bin.offset(
                (PRG_ROM_UNIT_SIZE * (*nes).nes_rom.prg_rom_size as ::core::ffi::c_int) as isize,
            );
            if (*nes).nes_rom.chr_rom_size != 0 {
                (*nes).nes_rom.chr_rom = nes_bin;
                current_block = 2232869372362427478;
            } else {
                (*nes).nes_rom.chr_rom = nes_malloc(CHR_ROM_UNIT_SIZE) as *mut uint8_t;
                if (*nes).nes_rom.chr_rom.is_null() {
                    current_block = 15854362023722020321;
                } else {
                    nes_memset(
                        (*nes).nes_rom.chr_rom as *mut ::core::ffi::c_void,
                        0 as ::core::ffi::c_int,
                        CHR_ROM_UNIT_SIZE as size_t,
                    );
                    current_block = 2232869372362427478;
                }
            }
            match current_block {
                15854362023722020321 => {}
                _ => {
                    nes_cpu_init(nes as *mut nes_t);
                    nes_romdb_lookup(nes);
                    nes_apu_init(nes as *mut nes_t);
                    nes_ppu_init(nes as *mut nes_t);
                    if nes_load_mapper(nes as *mut nes_t) != 0 {
                        return NES_ERROR;
                    }
                    (*nes)
                        .nes_mapper
                        .mapper_init
                        .expect("non-null function pointer")(nes as *mut nes_t);
                    nes_rom_apply_mirror_override(nes);
                    if (*nes_header_info).c2rust_unnamed.trainer() as ::core::ffi::c_int != 0
                        && !(*nes).nes_rom.sram.is_null()
                    {
                        nes_memcpy(
                            (*nes)
                                .nes_rom
                                .sram
                                .offset(0x1000 as ::core::ffi::c_int as isize)
                                as *mut ::core::ffi::c_void,
                            nes_rom.offset(
                                ::core::mem::size_of::<nes_header_ines_t>() as usize as isize
                            ) as *const ::core::ffi::c_void,
                            TRAINER_SIZE as size_t,
                        );
                    }
                    return NES_OK;
                }
            }
        }
    }
    if !nes.is_null() {
        nes_unload_rom(nes);
    }
    return NES_ERROR;
}
#[no_mangle]
pub unsafe extern "C" fn nes_unload_rom(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    if (*nes).nes_mapper.mapper_deinit.is_some() {
        (*nes)
            .nes_mapper
            .mapper_deinit
            .expect("non-null function pointer")(nes as *mut nes_t);
    }
    if !(*nes).nes_rom.sram.is_null() {
        nes_free((*nes).nes_rom.sram as *mut ::core::ffi::c_void);
        (*nes).nes_rom.sram = ::core::ptr::null_mut::<uint8_t>();
    }
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        && !(*nes).nes_rom.chr_rom.is_null()
    {
        nes_free((*nes).nes_rom.chr_rom as *mut ::core::ffi::c_void);
        (*nes).nes_rom.chr_rom = ::core::ptr::null_mut::<uint8_t>();
    }
    return NES_OK;
}

#[cfg(test)]
mod region_tests {
    use super::*;
    use crate::nes;

    #[test]
    fn header_region_resets_context_and_rejects_dendy() {
        unsafe {
            let core = nes::nes_init();
            assert!(!core.is_null());
            let mut header = [0u8; 16];
            header[..4].copy_from_slice(b"NES\x1a");
            for (nes2, mode, expected_rate) in [
                (false, 1, 50),
                (true, 1, 50),
                (false, 0, 60),
                (true, 2, 60),
                (true, 0, 60),
            ] {
                header[7] = if nes2 { 8 } else { 0 };
                header[9] = if nes2 { 0 } else { mode };
                header[12] = if nes2 { mode } else { 0 };
                assert_eq!(nes_rom_header_timing(core, header.as_ptr()), NES_OK);
                assert_eq!((*core).timing.frame_rate, expected_rate);
                assert_eq!(
                    (*core).timing.samples_per_frame,
                    if expected_rate == 50 { 882 } else { 735 }
                );
            }
            header[7] = 8;
            header[12] = 3;
            assert_eq!(nes_rom_header_timing(core, header.as_ptr()), NES_ERROR);
            nes::nes_deinit(core);
        }
    }
}
