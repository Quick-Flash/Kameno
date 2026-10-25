/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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
    fn nes_load_chrrom_1k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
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
pub struct nes_mapper68_t {
    pub chr: [uint8_t; 4],
    pub nt_bank: [uint8_t; 2],
    pub prg: uint8_t,
    pub nt_from_rom: uint8_t,
    pub mirror_mode: uint8_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
#[inline]
unsafe extern "C" fn mapper68_load_chr2k(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut bank: uint8_t,
) {
    let num_1k: uint16_t = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(8 as ::core::ffi::c_uint) as uint16_t;
    if num_1k as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return;
    }
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        (slot as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint8_t,
        (bank as ::core::ffi::c_uint)
            .wrapping_mul(2 as ::core::ffi::c_uint)
            .wrapping_rem(num_1k as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        (slot as ::core::ffi::c_int * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t,
        (bank as ::core::ffi::c_uint)
            .wrapping_mul(2 as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint)
            .wrapping_rem(num_1k as ::core::ffi::c_uint) as uint16_t,
    );
}
unsafe extern "C" fn mapper68_update_nt(mut nes: *mut nes_t) {
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    if (*r).nt_from_rom == 0 {
        match (*r).mirror_mode as ::core::ffi::c_int {
            0 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_HORIZONTAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_VERTICAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN0);
            }
            3 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN1);
            }
            _ => {}
        }
        return;
    }
    let mut num_1k: uint16_t =
        ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int * 8 as ::core::ffi::c_int) as uint16_t;
    if num_1k as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return;
    }
    let mut p0: *mut uint8_t = (*nes).nes_rom.chr_rom.offset(
        (((*r).nt_bank[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            & 0x7f as ::core::ffi::c_int)
            % num_1k as ::core::ffi::c_int
            * 0x400 as ::core::ffi::c_int) as isize,
    );
    let mut p1: *mut uint8_t = (*nes).nes_rom.chr_rom.offset(
        (((*r).nt_bank[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            & 0x7f as ::core::ffi::c_int)
            % num_1k as ::core::ffi::c_int
            * 0x400 as ::core::ffi::c_int) as isize,
    );
    let mut nt: *mut *mut uint8_t =
        &raw mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table as *mut *mut uint8_t;
    let mut ntm: *mut *mut uint8_t = &raw mut (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors as *mut *mut uint8_t;
    match (*r).mirror_mode as ::core::ffi::c_int {
        0 => {
            let ref mut fresh0 = *nt.offset(1 as ::core::ffi::c_int as isize);
            *fresh0 = p0;
            let ref mut fresh1 = *nt.offset(0 as ::core::ffi::c_int as isize);
            *fresh1 = *fresh0;
            let ref mut fresh2 = *nt.offset(3 as ::core::ffi::c_int as isize);
            *fresh2 = p1;
            let ref mut fresh3 = *nt.offset(2 as ::core::ffi::c_int as isize);
            *fresh3 = *fresh2;
        }
        1 => {
            let ref mut fresh4 = *nt.offset(2 as ::core::ffi::c_int as isize);
            *fresh4 = p0;
            let ref mut fresh5 = *nt.offset(0 as ::core::ffi::c_int as isize);
            *fresh5 = *fresh4;
            let ref mut fresh6 = *nt.offset(3 as ::core::ffi::c_int as isize);
            *fresh6 = p1;
            let ref mut fresh7 = *nt.offset(1 as ::core::ffi::c_int as isize);
            *fresh7 = *fresh6;
        }
        2 => {
            let ref mut fresh8 = *nt.offset(3 as ::core::ffi::c_int as isize);
            *fresh8 = p0;
            let ref mut fresh9 = *nt.offset(2 as ::core::ffi::c_int as isize);
            *fresh9 = *fresh8;
            let ref mut fresh10 = *nt.offset(1 as ::core::ffi::c_int as isize);
            *fresh10 = *fresh9;
            let ref mut fresh11 = *nt.offset(0 as ::core::ffi::c_int as isize);
            *fresh11 = *fresh10;
        }
        3 => {
            let ref mut fresh12 = *nt.offset(3 as ::core::ffi::c_int as isize);
            *fresh12 = p1;
            let ref mut fresh13 = *nt.offset(2 as ::core::ffi::c_int as isize);
            *fresh13 = *fresh12;
            let ref mut fresh14 = *nt.offset(1 as ::core::ffi::c_int as isize);
            *fresh14 = *fresh13;
            let ref mut fresh15 = *nt.offset(0 as ::core::ffi::c_int as isize);
            *fresh15 = *fresh14;
        }
        _ => {}
    }
    let ref mut fresh16 = *ntm.offset(0 as ::core::ffi::c_int as isize);
    *fresh16 = *nt.offset(0 as ::core::ffi::c_int as isize);
    let ref mut fresh17 = *ntm.offset(1 as ::core::ffi::c_int as isize);
    *fresh17 = *nt.offset(1 as ::core::ffi::c_int as isize);
    let ref mut fresh18 = *ntm.offset(2 as ::core::ffi::c_int as isize);
    *fresh18 = *nt.offset(2 as ::core::ffi::c_int as isize);
    let ref mut fresh19 = *ntm.offset(3 as ::core::ffi::c_int as isize);
    *fresh19 = *nt.offset(3 as ::core::ffi::c_int as isize);
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<nes_mapper68_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    nes_memset(
        r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_mapper68_t>() as size_t,
    );
    nes_load_prgrom_16k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    nes_load_prgrom_16k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
    );
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 4 as ::core::ffi::c_int {
        (*r).chr[i as usize] = i;
        mapper68_load_chr2k(nes, i, i);
        i = i.wrapping_add(1);
    }
    nes_ppu_screen_mirrors(
        nes as *mut nes_t,
        (if (*nes).nes_rom.mirroring_type as ::core::ffi::c_int != 0 {
            NES_MIRROR_VERTICAL as ::core::ffi::c_int
        } else {
            NES_MIRROR_HORIZONTAL as ::core::ffi::c_int
        }) as nes_mirror_type_t,
    );
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut uint8_t;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset(
                (*nes).nes_rom.sram as *mut ::core::ffi::c_void,
                0 as ::core::ffi::c_int,
                SRAM_SIZE as size_t,
            );
        }
    }
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut r: *mut nes_mapper68_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper68_t;
    match address as ::core::ffi::c_int & 0xf000 as ::core::ffi::c_int {
        32768 => {
            (*r).chr[0 as ::core::ffi::c_int as usize] = data;
            mapper68_load_chr2k(nes, 0 as uint8_t, data);
        }
        36864 => {
            (*r).chr[1 as ::core::ffi::c_int as usize] = data;
            mapper68_load_chr2k(nes, 1 as uint8_t, data);
        }
        40960 => {
            (*r).chr[2 as ::core::ffi::c_int as usize] = data;
            mapper68_load_chr2k(nes, 2 as uint8_t, data);
        }
        45056 => {
            (*r).chr[3 as ::core::ffi::c_int as usize] = data;
            mapper68_load_chr2k(nes, 3 as uint8_t, data);
        }
        49152 => {
            (*r).nt_bank[0 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_int | 0x80 as ::core::ffi::c_int) as uint8_t;
            if (*r).nt_from_rom != 0 {
                mapper68_update_nt(nes);
            }
        }
        53248 => {
            (*r).nt_bank[1 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_int | 0x80 as ::core::ffi::c_int) as uint8_t;
            if (*r).nt_from_rom != 0 {
                mapper68_update_nt(nes);
            }
        }
        57344 => {
            (*r).mirror_mode = (data as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int) as uint8_t;
            (*r).nt_from_rom = (data as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                & 1 as ::core::ffi::c_int) as uint8_t;
            mapper68_update_nt(nes);
        }
        61440 => {
            (*r).prg = (data as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
            nes_load_prgrom_16k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((*r).prg as ::core::ffi::c_int % (*nes).nes_rom.prg_rom_size as ::core::ffi::c_int)
                    as uint16_t,
            );
        }
        _ => {}
    };
}
unsafe extern "C" fn mapper68_state_reapply(mut nes: *mut nes_t) {
    mapper68_update_nt(nes);
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper68_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper68_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    return NES_OK;
}
