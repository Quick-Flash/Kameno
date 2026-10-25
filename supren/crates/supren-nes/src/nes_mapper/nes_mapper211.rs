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
    fn nes_cpu_irq(nes: *mut nes_t);
    fn nes_ppu_screen_mirrors(nes: *mut nes_t, mirror_type: nes_mirror_type_t);
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
    fn nes_load_prgrom_8k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_prgrom_16k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
    fn nes_load_prgrom_32k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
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
pub struct mapper211_t {
    pub prg: [uint8_t; 4],
    pub chr: [uint8_t; 8],
    pub prg_mode: uint8_t,
    pub chr_mode: uint8_t,
    pub mirror: uint8_t,
    pub misc: uint8_t,
    pub irq_enable: uint8_t,
    pub irq_latch: uint8_t,
    pub irq_counter: uint8_t,
    pub prg_bank_count: uint8_t,
    pub chr_bank_count: uint8_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe extern "C" fn mapper211_update_prg(mut nes: *mut nes_t) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    let mut last: uint8_t = ((*r).prg_bank_count as ::core::ffi::c_uint)
        .wrapping_sub(1 as ::core::ffi::c_uint) as uint8_t;
    let mut slast: uint8_t = ((*r).prg_bank_count as ::core::ffi::c_uint)
        .wrapping_sub(2 as ::core::ffi::c_uint) as uint8_t;
    match (*r).prg_mode as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
        0 => {
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((*r).prg[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % (*r).prg_bank_count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((*r).prg[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % (*r).prg_bank_count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                2 as uint8_t,
                ((*r).prg[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % (*r).prg_bank_count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((*r).prg[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % (*r).prg_bank_count as ::core::ffi::c_int) as uint16_t,
            );
        }
        1 => {
            let mut b16: uint8_t = ((*r).prg_bank_count as ::core::ffi::c_uint)
                .wrapping_div(2 as ::core::ffi::c_uint)
                as uint8_t;
            if b16 as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
                b16 = 1 as uint8_t;
            }
            nes_load_prgrom_16k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((*r).prg[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % b16 as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_16k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((*r).prg[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % b16 as ::core::ffi::c_int) as uint16_t,
            );
        }
        2 => {
            let mut b32: uint8_t = ((*r).prg_bank_count as ::core::ffi::c_uint)
                .wrapping_div(4 as ::core::ffi::c_uint)
                as uint8_t;
            if b32 as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
                b32 = 1 as uint8_t;
            }
            nes_load_prgrom_32k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((*r).prg[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % b32 as ::core::ffi::c_int) as uint16_t,
            );
        }
        _ => {
            let mut b16_0: uint8_t = ((*r).prg_bank_count as ::core::ffi::c_uint)
                .wrapping_div(2 as ::core::ffi::c_uint)
                as uint8_t;
            if b16_0 as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
                b16_0 = 1 as uint8_t;
            }
            nes_load_prgrom_16k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((*r).prg[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    % b16_0 as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(nes as *mut nes_t, 2 as uint8_t, slast as uint16_t);
            nes_load_prgrom_8k(nes as *mut nes_t, 3 as uint8_t, last as uint16_t);
        }
    };
}
unsafe extern "C" fn mapper211_update_chr(mut nes: *mut nes_t) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    if (*r).chr_bank_count as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return;
    }
    match (*r).chr_mode as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
        0 => {
            let mut i: uint8_t = 0 as uint8_t;
            while (i as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i,
                    ((*r).chr[i as usize] as ::core::ffi::c_int
                        % (*r).chr_bank_count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i = i.wrapping_add(1);
            }
        }
        1 => {
            let mut i_0: uint8_t = 0 as uint8_t;
            while (i_0 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
                let mut b: uint8_t = ((*r).chr
                    [(i_0 as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as usize]
                    as ::core::ffi::c_uint
                    & 0xfe as ::core::ffi::c_uint)
                    .wrapping_rem((*r).chr_bank_count as ::core::ffi::c_uint)
                    as uint8_t;
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (i_0 as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as uint8_t,
                    b as uint16_t,
                );
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (i_0 as ::core::ffi::c_uint)
                        .wrapping_mul(2 as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint) as uint8_t,
                    (b as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint)
                        .wrapping_rem((*r).chr_bank_count as ::core::ffi::c_uint)
                        as uint8_t as uint16_t,
                );
                i_0 = i_0.wrapping_add(1);
            }
        }
        2 => {
            let mut i_1: uint8_t = 0 as uint8_t;
            while (i_1 as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_1,
                    ((*r).chr[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint)
                        .wrapping_mul(4 as ::core::ffi::c_uint)
                        .wrapping_add(i_1 as ::core::ffi::c_uint)
                        .wrapping_rem((*r).chr_bank_count as ::core::ffi::c_uint)
                        as uint8_t as uint16_t,
                );
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (i_1 as ::core::ffi::c_uint).wrapping_add(4 as ::core::ffi::c_uint) as uint8_t,
                    ((*r).chr[4 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint)
                        .wrapping_mul(4 as ::core::ffi::c_uint)
                        .wrapping_add(i_1 as ::core::ffi::c_uint)
                        .wrapping_rem((*r).chr_bank_count as ::core::ffi::c_uint)
                        as uint8_t as uint16_t,
                );
                i_1 = i_1.wrapping_add(1);
            }
        }
        _ => {
            let mut i_2: uint8_t = 0 as uint8_t;
            while (i_2 as ::core::ffi::c_uint) < 8 as ::core::ffi::c_uint {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_2,
                    ((*r).chr[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint)
                        .wrapping_mul(8 as ::core::ffi::c_uint)
                        .wrapping_add(i_2 as ::core::ffi::c_uint)
                        .wrapping_rem((*r).chr_bank_count as ::core::ffi::c_uint)
                        as uint8_t as uint16_t,
                );
                i_2 = i_2.wrapping_add(1);
            }
        }
    };
}
static mut jy_mirror211: [nes_mirror_type_t; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    match address as ::core::ffi::c_uint & 0xf000 as ::core::ffi::c_uint {
        32768 => {
            (*r).prg[(address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint) as usize] =
                (data as ::core::ffi::c_uint & 0x1f as ::core::ffi::c_uint) as uint8_t;
            mapper211_update_prg(nes);
        }
        36864 => {
            (*r).chr[(address as ::core::ffi::c_uint & 0x7 as ::core::ffi::c_uint) as usize] = data;
            mapper211_update_chr(nes);
        }
        40960 => match address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
            0 => {
                (*r).irq_enable =
                    (data as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint) as uint8_t;
                if (*r).irq_enable != 0 {
                    (*r).irq_counter = (*r).irq_latch;
                } else {
                    (*nes).nes_cpu.irq_pending = 0 as uint8_t;
                }
            }
            1 => {
                (*r).irq_latch = data;
            }
            3 => {
                (*r).irq_enable = 0 as uint8_t;
                (*nes).nes_cpu.irq_pending = 0 as uint8_t;
            }
            2 | _ => {}
        },
        61440 => match address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
            0 => {
                (*r).prg_mode =
                    (data as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint) as uint8_t;
                mapper211_update_prg(nes);
            }
            1 => {
                (*r).chr_mode =
                    (data as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint) as uint8_t;
                mapper211_update_chr(nes);
            }
            2 => {
                (*r).mirror = (data as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint) as uint8_t;
                if (*nes).nes_rom.four_screen as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
                    nes_ppu_screen_mirrors(nes as *mut nes_t, jy_mirror211[(*r).mirror as usize]);
                }
            }
            3 => {
                (*r).misc = data;
            }
            _ => {}
        },
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_hsync(mut nes: *mut nes_t) {
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    if (*r).irq_enable == 0 {
        return;
    }
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int
            == 0 as ::core::ffi::c_int
    {
        return;
    }
    if (*r).irq_counter as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        (*r).irq_counter = (*r).irq_latch;
        nes_cpu_irq(nes as *mut nes_t);
    } else {
        (*r).irq_counter = (*r).irq_counter.wrapping_sub(1);
    };
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<mapper211_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut r: *mut mapper211_t = (*nes).nes_mapper.mapper_register as *mut mapper211_t;
    nes_memset(
        r as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<mapper211_t>() as size_t,
    );
    (*r).prg_bank_count = ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(2 as ::core::ffi::c_uint) as uint8_t;
    (*r).chr_bank_count = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(8 as ::core::ffi::c_uint) as uint8_t;
    (*r).prg[0 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    (*r).prg[1 as ::core::ffi::c_int as usize] = 1 as uint8_t;
    (*r).prg[2 as ::core::ffi::c_int as usize] =
        (if (*r).prg_bank_count as ::core::ffi::c_uint >= 2 as ::core::ffi::c_uint {
            ((*r).prg_bank_count as ::core::ffi::c_uint).wrapping_sub(2 as ::core::ffi::c_uint)
                as uint8_t as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) as uint8_t;
    (*r).prg[3 as ::core::ffi::c_int as usize] =
        (if (*r).prg_bank_count as ::core::ffi::c_uint >= 1 as ::core::ffi::c_uint {
            ((*r).prg_bank_count as ::core::ffi::c_uint).wrapping_sub(1 as ::core::ffi::c_uint)
                as uint8_t as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) as uint8_t;
    mapper211_update_prg(nes);
    if (*r).chr_bank_count as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    } else {
        mapper211_update_chr(nes);
    };
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper211_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    return NES_OK;
}
