/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern "C" {
    fn nes_free(address: *mut ::core::ffi::c_void);
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
    fn nes_load_prgrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_chrrom_1k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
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
#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper95_t {
    pub reg_select: uint8_t,
    pub prg: [uint8_t; 2],
    pub chr: [uint8_t; 6],
    pub mirror_cache: [uint8_t; 8],
    pub last_ppu_slot: uint8_t,
    pub current_mirror: uint8_t,
    pub in_background: uint8_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe extern "C" fn mapper95_apply_mirror(mut nes: *mut nes_t, mut slot: uint8_t) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    let mirror: uint8_t = ((*r).mirror_cache
        [(slot as ::core::ffi::c_uint & 0x7 as ::core::ffi::c_uint) as usize]
        as ::core::ffi::c_uint
        & 0x1 as ::core::ffi::c_uint) as uint8_t;
    if (*r).current_mirror as ::core::ffi::c_int == mirror as ::core::ffi::c_int {
        return;
    }
    (*r).current_mirror = mirror;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                .offset(mirror as isize) as *mut uint8_t;
        (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .name_table_mirrors[i as usize] =
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize];
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn mapper95_sync(mut nes: *mut nes_t) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    let prg_count: uint16_t = ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(2 as ::core::ffi::c_uint) as uint16_t;
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        0 as uint8_t,
        (*r).prg[0 as ::core::ffi::c_int as usize] as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        1 as uint8_t,
        (*r).prg[1 as ::core::ffi::c_int as usize] as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        2 as uint8_t,
        (if prg_count as ::core::ffi::c_uint > 1 as ::core::ffi::c_uint {
            (prg_count as ::core::ffi::c_uint).wrapping_sub(2 as ::core::ffi::c_uint) as uint16_t
                as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        3 as uint8_t,
        (if prg_count as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
            (prg_count as ::core::ffi::c_uint).wrapping_sub(1 as ::core::ffi::c_uint) as uint16_t
                as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) as uint16_t,
    );
    mapper95_apply_mirror(nes, (*r).last_ppu_slot);
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return;
    }
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        0 as uint8_t,
        ((*r).chr[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint
            & 0x1e as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*r).chr[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint
            & 0x1e as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        2 as uint8_t,
        ((*r).chr[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint
            & 0x1e as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        3 as uint8_t,
        ((*r).chr[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint
            & 0x1e as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        4 as uint8_t,
        (*r).chr[2 as ::core::ffi::c_int as usize] as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        5 as uint8_t,
        (*r).chr[3 as ::core::ffi::c_int as usize] as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        6 as uint8_t,
        (*r).chr[4 as ::core::ffi::c_int as usize] as uint16_t,
    );
    nes_load_chrrom_1k(
        nes as *mut nes_t,
        7 as uint8_t,
        (*r).chr[5 as ::core::ffi::c_int as usize] as uint16_t,
    );
}
unsafe extern "C" fn mapper95_state_reapply(mut nes: *mut nes_t) {
    mapper95_sync(nes);
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<mapper95_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    nes_memset(
        r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<mapper95_t>() as size_t,
    );
    (*r).current_mirror = 0xff as uint8_t;
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    }
    mapper95_sync(nes);
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    match address as ::core::ffi::c_uint & 0xf001 as ::core::ffi::c_uint {
        32768 => {
            (*r).reg_select = data;
        }
        32769 => match (*r).reg_select as ::core::ffi::c_uint & 0x7 as ::core::ffi::c_uint {
            0 => {
                (*r).chr[0 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[1 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[0 as ::core::ffi::c_int as usize] =
                    (*r).mirror_cache[1 as ::core::ffi::c_int as usize];
                mapper95_sync(nes);
            }
            1 => {
                (*r).chr[1 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[3 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[2 as ::core::ffi::c_int as usize] =
                    (*r).mirror_cache[3 as ::core::ffi::c_int as usize];
                mapper95_sync(nes);
            }
            2 => {
                (*r).chr[2 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[4 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                mapper95_sync(nes);
            }
            3 => {
                (*r).chr[3 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[5 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                mapper95_sync(nes);
            }
            4 => {
                (*r).chr[4 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[6 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                mapper95_sync(nes);
            }
            5 => {
                (*r).chr[5 as ::core::ffi::c_int as usize] =
                    (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
                (*r).mirror_cache[7 as ::core::ffi::c_int as usize] =
                    ((data as ::core::ffi::c_int >> 5 as ::core::ffi::c_uint)
                        as ::core::ffi::c_uint
                        & 0x1 as ::core::ffi::c_uint) as uint8_t;
                mapper95_sync(nes);
            }
            6 => {
                (*r).prg[0 as ::core::ffi::c_int as usize] = data;
                mapper95_sync(nes);
            }
            7 => {
                (*r).prg[1 as ::core::ffi::c_int as usize] = data;
                mapper95_sync(nes);
            }
            _ => {}
        },
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_ppu(mut nes: *mut nes_t, mut address: uint16_t) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    if r.is_null()
        || (*r).in_background == 0
        || address as ::core::ffi::c_uint >= 0x2000 as ::core::ffi::c_uint
    {
        return;
    }
    (*r).last_ppu_slot = (address as ::core::ffi::c_int >> 10 as ::core::ffi::c_uint) as uint8_t;
    mapper95_apply_mirror(nes, (*r).last_ppu_slot);
}
unsafe extern "C" fn nes_mapper_render_screen(mut nes: *mut nes_t, mut mode: uint8_t) {
    let mut r: *mut mapper95_t = (*nes).nes_mapper.mapper_register as *mut mapper95_t;
    if r.is_null() {
        return;
    }
    (*r).in_background = (if mode as ::core::ffi::c_int != 0 {
        1 as ::core::ffi::c_uint
    } else {
        0 as ::core::ffi::c_uint
    }) as uint8_t;
    if (*r).in_background != 0 {
        mapper95_apply_mirror(nes, (*r).last_ppu_slot);
    }
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper95_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper95_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_ppu =
        Some(nes_mapper_ppu as unsafe extern "C" fn(*mut nes_t, uint16_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>;
    (*nes).nes_mapper.mapper_ppu_tile_min = 0 as uint8_t;
    (*nes).nes_mapper.mapper_ppu_tile_max = 0xff as uint8_t;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe extern "C" fn(*mut nes_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint8_t) -> ()>;
    return NES_OK;
}
