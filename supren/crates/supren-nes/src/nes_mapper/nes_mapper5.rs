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
    fn nes_cpu_irq(nes: *mut nes_t);
    fn nes_apu_expansion_write(nes: *mut nes_t, address: uint16_t, data: uint8_t);
    fn nes_apu_expansion_read(nes: *mut nes_t, address: uint16_t) -> uint8_t;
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
pub struct mapper5_register_t {
    pub prg_mode: uint8_t,
    pub chr_mode: uint8_t,
    pub prg_ram_protect1: uint8_t,
    pub prg_ram_protect2: uint8_t,
    pub exram_mode: uint8_t,
    pub nametable_mapping: uint8_t,
    pub fill_tile: uint8_t,
    pub fill_attr: uint8_t,
    pub prg_bank: [uint8_t; 5],
    pub chr_bank_spr: [uint8_t; 8],
    pub chr_bank_bg: [uint8_t; 4],
    pub chr_hi: uint8_t,
    pub irq_target: uint8_t,
    pub irq_enabled: uint8_t,
    pub irq_pending: uint8_t,
    pub in_frame: uint8_t,
    pub scanline_counter: uint8_t,
    pub mul_a: uint8_t,
    pub mul_b: uint8_t,
    pub last_chr_write: uint8_t,
    pub last_chr_render: uint8_t,
    pub prg_bank_count: uint8_t,
    pub chr_bank_count: uint8_t,
    pub exram: [uint8_t; 1024],
    pub fill_nt: [uint8_t; 1024],
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_APU_EXP_MMC5: ::core::ffi::c_int = 4 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
    (*nes).nes_mapper.mapper_exram = ::core::ptr::null_mut::<uint8_t>();
    (*nes).nes_mapper.mapper_chr_hi = 0 as uint8_t;
}
unsafe extern "C" fn mapper5_update_fill_nt(mut mapper_reg: *mut mapper5_register_t) {
    nes_memset(
        &raw mut (*mapper_reg).fill_nt as *mut uint8_t as *mut ::core::ffi::c_void,
        (*mapper_reg).fill_tile as ::core::ffi::c_int,
        960 as size_t,
    );
    let mut attr: uint8_t =
        ((*mapper_reg).fill_attr as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
    attr = (attr as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 2 as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 4 as ::core::ffi::c_int
        | (attr as ::core::ffi::c_int) << 6 as ::core::ffi::c_int) as uint8_t;
    nes_memset(
        (&raw mut (*mapper_reg).fill_nt as *mut uint8_t).offset(960 as ::core::ffi::c_int as isize)
            as *mut ::core::ffi::c_void,
        attr as ::core::ffi::c_int,
        64 as size_t,
    );
}
unsafe extern "C" fn mapper5_update_nametables(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 4 as ::core::ffi::c_int {
        let mut sel: uint8_t = ((*mapper_reg).nametable_mapping as ::core::ffi::c_int
            >> i * 2 as ::core::ffi::c_int
            & 3 as ::core::ffi::c_int) as uint8_t;
        match sel as ::core::ffi::c_int {
            0 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                        .offset(0 as ::core::ffi::c_int as isize)
                        as *mut uint8_t;
            }
            1 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                        .offset(1 as ::core::ffi::c_int as isize)
                        as *mut uint8_t;
            }
            2 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut (*mapper_reg).exram as *mut uint8_t;
            }
            3 => {
                (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize] =
                    &raw mut (*mapper_reg).fill_nt as *mut uint8_t;
            }
            _ => {}
        }
        (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .name_table_mirrors[i as usize] =
            (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[i as usize];
        i += 1;
    }
}
unsafe extern "C" fn mapper5_update_prg(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).prg_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        count = 1 as uint8_t;
    }
    match (*mapper_reg).prg_mode as ::core::ffi::c_int {
        0 => {
            let mut bank: uint8_t = ((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                & 0x7c as ::core::ffi::c_int) as uint8_t;
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                0 as uint8_t,
                (bank as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((bank as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                2 as uint8_t,
                ((bank as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((bank as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        1 => {
            if (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                let mut bank_0: uint8_t =
                    ((*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                        & 0x7e as ::core::ffi::c_int) as uint8_t;
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    0 as uint8_t,
                    (bank_0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
                );
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    1 as uint8_t,
                    ((bank_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                        as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            let mut bank_1: uint8_t = ((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                & 0x7e as ::core::ffi::c_int) as uint8_t;
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                2 as uint8_t,
                (bank_1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
            );
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((bank_1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        2 => {
            if (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                let mut bank_2: uint8_t =
                    ((*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                        & 0x7e as ::core::ffi::c_int) as uint8_t;
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    0 as uint8_t,
                    (bank_2 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint16_t,
                );
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    1 as uint8_t,
                    ((bank_2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t
                        as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            if (*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0x80 as ::core::ffi::c_int
                != 0
            {
                nes_load_prgrom_8k(
                    nes as *mut nes_t,
                    2 as uint8_t,
                    (((*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize]
                        as ::core::ffi::c_int
                        & 0x7f as ::core::ffi::c_int)
                        % count as ::core::ffi::c_int) as uint16_t,
                );
            }
            nes_load_prgrom_8k(
                nes as *mut nes_t,
                3 as uint8_t,
                (((*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                    & 0x7f as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint16_t,
            );
        }
        3 => {
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 4 as ::core::ffi::c_int {
                let mut reg: uint8_t =
                    (*mapper_reg).prg_bank[(i + 1 as ::core::ffi::c_int) as usize];
                if i == 3 as ::core::ffi::c_int
                    || reg as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int != 0
                {
                    nes_load_prgrom_8k(
                        nes as *mut nes_t,
                        i as uint8_t,
                        ((reg as ::core::ffi::c_int & 0x7f as ::core::ffi::c_int)
                            % count as ::core::ffi::c_int) as uint16_t,
                    );
                }
                i += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn mapper5_apply_chr_sprite(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).chr_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    match (*mapper_reg).chr_mode as ::core::ffi::c_int {
        0 => {
            let mut base: uint8_t = ((*mapper_reg).chr_bank_spr[7 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 8 as ::core::ffi::c_int) as uint8_t;
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i as uint8_t,
                    ((base as ::core::ffi::c_int + i) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i += 1;
            }
        }
        1 => {
            let mut base0: uint8_t = ((*mapper_reg).chr_bank_spr[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut base1: uint8_t = ((*mapper_reg).chr_bank_spr[7 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut i_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_0 < 4 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_0 as uint8_t,
                    ((base0 as ::core::ffi::c_int + i_0) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i_0 += 1;
            }
            let mut i_1: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_1 < 4 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_1) as uint8_t,
                    ((base1 as ::core::ffi::c_int + i_1) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i_1 += 1;
            }
        }
        2 => {
            let mut j: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while j < 4 as ::core::ffi::c_int {
                let mut base_0: uint8_t = ((*mapper_reg).chr_bank_spr
                    [(j * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                    as ::core::ffi::c_int
                    * 2 as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (j * 2 as ::core::ffi::c_int) as uint8_t,
                    (base_0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (j * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t,
                    ((base_0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                        % count as ::core::ffi::c_int) as uint8_t as uint16_t,
                );
                j += 1;
            }
        }
        3 => {
            let mut i_2: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_2 < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i_2 as uint8_t,
                    ((*mapper_reg).chr_bank_spr[i_2 as usize] as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint8_t as uint16_t,
                );
                i_2 += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn mapper5_apply_chr_bg(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    let mut count: uint8_t = (*mapper_reg).chr_bank_count;
    if count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    match (*mapper_reg).chr_mode as ::core::ffi::c_int {
        0 => {
            let mut base: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 8 as ::core::ffi::c_int) as uint8_t;
            let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i < 8 as ::core::ffi::c_int {
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    i as uint8_t,
                    ((base as ::core::ffi::c_int + i) % count as ::core::ffi::c_int) as uint8_t
                        as uint16_t,
                );
                i += 1;
            }
        }
        1 => {
            let mut base_0: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 4 as ::core::ffi::c_int) as uint8_t;
            let mut i_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_0 < 4 as ::core::ffi::c_int {
                let mut bank: uint8_t =
                    ((base_0 as ::core::ffi::c_int + i_0) % count as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(nes as *mut nes_t, i_0 as uint8_t, bank as uint16_t);
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_0) as uint8_t,
                    bank as uint16_t,
                );
                i_0 += 1;
            }
        }
        2 => {
            let mut base0: uint8_t = ((*mapper_reg).chr_bank_bg[1 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 2 as ::core::ffi::c_int) as uint8_t;
            let mut base1: uint8_t = ((*mapper_reg).chr_bank_bg[3 as ::core::ffi::c_int as usize]
                as ::core::ffi::c_int
                * 2 as ::core::ffi::c_int) as uint8_t;
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                0 as uint8_t,
                (base0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                1 as uint8_t,
                ((base0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                2 as uint8_t,
                (base1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                3 as uint8_t,
                ((base1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                4 as uint8_t,
                (base0 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                5 as uint8_t,
                ((base0 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                6 as uint8_t,
                (base1 as ::core::ffi::c_int % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
            nes_load_chrrom_1k(
                nes as *mut nes_t,
                7 as uint8_t,
                ((base1 as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                    % count as ::core::ffi::c_int) as uint8_t as uint16_t,
            );
        }
        3 => {
            let mut i_1: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
            while i_1 < 4 as ::core::ffi::c_int {
                let mut bank_0: uint8_t =
                    ((*mapper_reg).chr_bank_bg[i_1 as usize] as ::core::ffi::c_int
                        % count as ::core::ffi::c_int) as uint8_t;
                nes_load_chrrom_1k(nes as *mut nes_t, i_1 as uint8_t, bank_0 as uint16_t);
                nes_load_chrrom_1k(
                    nes as *mut nes_t,
                    (4 as ::core::ffi::c_int + i_1) as uint8_t,
                    bank_0 as uint16_t,
                );
                i_1 += 1;
            }
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<mapper5_register_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    nes_memset(
        mapper_reg as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<mapper5_register_t>() as size_t,
    );
    (*mapper_reg).prg_bank_count =
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint8_t;
    let mut chr_count: uint16_t =
        ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int * 8 as ::core::ffi::c_int) as uint16_t;
    (*mapper_reg).chr_bank_count = (if chr_count as ::core::ffi::c_int > 255 as ::core::ffi::c_int {
        255 as ::core::ffi::c_int
    } else {
        chr_count as uint8_t as ::core::ffi::c_int
    }) as uint8_t;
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
    (*mapper_reg).prg_mode = 3 as uint8_t;
    (*mapper_reg).prg_bank[4 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[3 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[2 as ::core::ffi::c_int as usize] = 0xff as uint8_t;
    (*mapper_reg).prg_bank[1 as ::core::ffi::c_int as usize] = 0x80 as uint8_t;
    (*mapper_reg).chr_mode = 0 as uint8_t;
    (*mapper_reg).last_chr_render = 0xff as uint8_t;
    if (*nes).nes_rom.mirroring_type != 0 {
        (*mapper_reg).nametable_mapping = 0x44 as uint8_t;
    } else {
        (*mapper_reg).nametable_mapping = 0x50 as uint8_t;
    }
    mapper5_update_fill_nt(mapper_reg);
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    }
    mapper5_update_prg(nes);
    mapper5_apply_chr_sprite(nes);
    mapper5_update_nametables(nes);
    (*nes).nes_mapper.mapper_exram =
        if (*mapper_reg).exram_mode as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
            &raw mut (*mapper_reg).exram as *mut uint8_t
        } else {
            ::core::ptr::null_mut::<uint8_t>()
        };
    (*nes).nes_mapper.mapper_chr_hi = (*mapper_reg).chr_hi;
}
unsafe extern "C" fn nes_mapper_apu(mut nes: *mut nes_t, mut address: uint16_t, mut data: uint8_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address as ::core::ffi::c_uint <= 0x5015 as ::core::ffi::c_uint {
        nes_apu_expansion_write(nes as *mut nes_t, address, data);
    }
    if address as ::core::ffi::c_int >= 0x5c00 as ::core::ffi::c_int
        && address as ::core::ffi::c_int <= 0x5fff as ::core::ffi::c_int
    {
        if (*mapper_reg).exram_mode as ::core::ffi::c_int <= 2 as ::core::ffi::c_int {
            (*mapper_reg).exram
                [(address as ::core::ffi::c_int & 0x3ff as ::core::ffi::c_int) as usize] = data;
        }
        return;
    }
    match address as ::core::ffi::c_int {
        20736 => {
            (*mapper_reg).prg_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            mapper5_update_prg(nes);
        }
        20737 => {
            (*mapper_reg).chr_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            if (*mapper_reg).last_chr_write as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
                mapper5_apply_chr_sprite(nes);
            } else {
                mapper5_apply_chr_bg(nes);
            }
        }
        20738 => {
            (*mapper_reg).prg_ram_protect1 =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20739 => {
            (*mapper_reg).prg_ram_protect2 =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20740 => {
            (*mapper_reg).exram_mode =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_mapper.mapper_exram =
                if (*mapper_reg).exram_mode as ::core::ffi::c_int == 1 as ::core::ffi::c_int {
                    &raw mut (*mapper_reg).exram as *mut uint8_t
                } else {
                    ::core::ptr::null_mut::<uint8_t>()
                };
        }
        20741 => {
            (*mapper_reg).nametable_mapping = data;
            mapper5_update_nametables(nes);
        }
        20742 => {
            (*mapper_reg).fill_tile = data;
            mapper5_update_fill_nt(mapper_reg);
        }
        20743 => {
            (*mapper_reg).fill_attr =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            mapper5_update_fill_nt(mapper_reg);
        }
        20755 => {
            (*mapper_reg).prg_bank[0 as ::core::ffi::c_int as usize] = data;
        }
        20756 | 20757 | 20758 | 20759 => {
            (*mapper_reg).prg_bank
                [(address as ::core::ffi::c_int - 0x5113 as ::core::ffi::c_int) as usize] = data;
            mapper5_update_prg(nes);
        }
        20768 | 20769 | 20770 | 20771 | 20772 | 20773 | 20774 | 20775 => {
            (*mapper_reg).chr_bank_spr
                [(address as ::core::ffi::c_int - 0x5120 as ::core::ffi::c_int) as usize] = data;
            (*mapper_reg).last_chr_write = 0 as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            mapper5_apply_chr_sprite(nes);
        }
        20776 | 20777 | 20778 | 20779 => {
            (*mapper_reg).chr_bank_bg
                [(address as ::core::ffi::c_int - 0x5128 as ::core::ffi::c_int) as usize] = data;
            (*mapper_reg).last_chr_write = 1 as uint8_t;
            (*mapper_reg).last_chr_render = 0xff as uint8_t;
            mapper5_apply_chr_bg(nes);
        }
        20784 => {
            (*mapper_reg).chr_hi =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_mapper.mapper_chr_hi =
                (data as ::core::ffi::c_int & 3 as ::core::ffi::c_int) as uint8_t;
        }
        20995 => {
            (*mapper_reg).irq_target = data;
        }
        20996 => {
            (*mapper_reg).irq_enabled =
                (data as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int) as uint8_t;
        }
        20997 => {
            (*mapper_reg).mul_a = data;
        }
        20998 => {
            (*mapper_reg).mul_b = data;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_read_apu(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if address as ::core::ffi::c_uint == 0x5010 as ::core::ffi::c_uint
        || address as ::core::ffi::c_uint == 0x5015 as ::core::ffi::c_uint
    {
        return nes_apu_expansion_read(nes as *mut nes_t, address);
    }
    if address as ::core::ffi::c_int >= 0x5c00 as ::core::ffi::c_int
        && address as ::core::ffi::c_int <= 0x5fff as ::core::ffi::c_int
    {
        return (*mapper_reg).exram
            [(address as ::core::ffi::c_int & 0x3ff as ::core::ffi::c_int) as usize];
    }
    match address as ::core::ffi::c_int {
        20996 => {
            let mut result: uint8_t = 0 as uint8_t;
            if (*mapper_reg).irq_pending != 0 {
                result = (result as ::core::ffi::c_int | 0x80 as ::core::ffi::c_int) as uint8_t;
            }
            if (*mapper_reg).in_frame != 0 {
                result = (result as ::core::ffi::c_int | 0x40 as ::core::ffi::c_int) as uint8_t;
            }
            (*mapper_reg).irq_pending = 0 as uint8_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
            return result;
        }
        20997 => {
            let mut product: uint16_t = ((*mapper_reg).mul_a as uint16_t as ::core::ffi::c_int
                * (*mapper_reg).mul_b as ::core::ffi::c_int)
                as uint16_t;
            return (product as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
        }
        20998 => {
            let mut product_0: uint16_t = ((*mapper_reg).mul_a as uint16_t as ::core::ffi::c_int
                * (*mapper_reg).mul_b as ::core::ffi::c_int)
                as uint16_t;
            return (product_0 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
        }
        _ => {}
    }
    return 0 as uint8_t;
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
}
unsafe extern "C" fn nes_mapper_hsync(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int
            == 0 as ::core::ffi::c_int
    {
        (*mapper_reg).in_frame = 0 as uint8_t;
        (*mapper_reg).scanline_counter = 0 as uint8_t;
        return;
    }
    (*mapper_reg).in_frame = 1 as uint8_t;
    if (*mapper_reg).scanline_counter as ::core::ffi::c_int
        == (*mapper_reg).irq_target as ::core::ffi::c_int
    {
        (*mapper_reg).irq_pending = 1 as uint8_t;
        if (*mapper_reg).irq_enabled != 0 {
            nes_cpu_irq(nes as *mut nes_t);
        }
    }
    (*mapper_reg).scanline_counter = (*mapper_reg).scanline_counter.wrapping_add(1);
}
unsafe extern "C" fn nes_mapper_vsync(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    (*mapper_reg).in_frame = 0 as uint8_t;
    (*mapper_reg).scanline_counter = 0 as uint8_t;
}
unsafe extern "C" fn nes_mapper_render_screen(mut nes: *mut nes_t, mut mode: uint8_t) {
    let mut mapper_reg: *mut mapper5_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper5_register_t;
    if (*mapper_reg).chr_bank_count as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    if (*mapper_reg).last_chr_render as ::core::ffi::c_int == mode as ::core::ffi::c_int {
        return;
    }
    (*mapper_reg).last_chr_render = mode;
    if mode != 0 {
        mapper5_apply_chr_bg(nes);
    } else {
        mapper5_apply_chr_sprite(nes);
    };
}
unsafe extern "C" fn mapper5_state_reapply(mut nes: *mut nes_t) {
    mapper5_update_nametables(nes);
    mapper5_update_prg(nes);
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper5_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_apu =
        Some(nes_mapper_apu as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_read_apu =
        Some(nes_mapper_read_apu as unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t)
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_vsync =
        Some(nes_mapper_vsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_render_screen =
        Some(nes_mapper_render_screen as unsafe extern "C" fn(*mut nes_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper5_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_MMC5 as uint8_t;
    return NES_OK;
}
