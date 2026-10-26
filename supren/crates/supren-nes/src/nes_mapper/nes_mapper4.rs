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
    fn nes_ppu_screen_mirrors(nes: *mut nes_t, mirror_type: nes_mirror_type_t);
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
pub struct mapper4_register_t {
    pub bank_select: uint8_t,
    pub bank_values: [uint8_t; 8],
    pub mirroring: uint8_t,
    pub prg_ram_protect: uint8_t,
    pub irq_latch: uint8_t,
    pub irq_counter: uint8_t,
    pub irq_reload: uint8_t,
    pub irq_enabled: uint8_t,
    pub a12_high: uint8_t,
    pub a12_low_cycles: uint8_t,
    pub prg_bank_count: uint16_t,
    pub chr_bank_count: uint16_t,
    pub prot_ram: *mut uint8_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const MAPPER4_PROTECT_RAM_SIZE: ::core::ffi::c_uint = 2048 as ::core::ffi::c_uint;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_deinit")
)]
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if !mapper_reg.is_null() && !(*mapper_reg).prot_ram.is_null() {
        nes_free((*mapper_reg).prot_ram as *mut ::core::ffi::c_void);
        (*mapper_reg).prot_ram = ::core::ptr::null_mut::<uint8_t>();
    }
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_update_banks")
)]
unsafe extern "C" fn mapper4_update_banks(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    let mut prg_mode: uint8_t = ((*mapper_reg).bank_select as ::core::ffi::c_int
        >> 6 as ::core::ffi::c_int
        & 1 as ::core::ffi::c_int) as uint8_t;
    let mut chr_mode: uint8_t = ((*mapper_reg).bank_select as ::core::ffi::c_int
        >> 7 as ::core::ffi::c_int
        & 1 as ::core::ffi::c_int) as uint8_t;
    let mut last_bank: uint16_t = ((*mapper_reg).prg_bank_count as ::core::ffi::c_uint)
        .wrapping_sub(1 as ::core::ffi::c_uint) as uint16_t;
    let mut second_last: uint16_t = ((*mapper_reg).prg_bank_count as ::core::ffi::c_uint)
        .wrapping_sub(2 as ::core::ffi::c_uint) as uint16_t;
    if prg_mode as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_prgrom_8k(
            nes as *mut nes_t,
            0 as uint8_t,
            ((*mapper_reg).bank_values[6 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).prg_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_prgrom_8k(
            nes as *mut nes_t,
            1 as uint8_t,
            ((*mapper_reg).bank_values[7 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).prg_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_prgrom_8k(nes as *mut nes_t, 2 as uint8_t, second_last);
        nes_load_prgrom_8k(nes as *mut nes_t, 3 as uint8_t, last_bank);
    } else {
        nes_load_prgrom_8k(nes as *mut nes_t, 0 as uint8_t, second_last);
        nes_load_prgrom_8k(
            nes as *mut nes_t,
            1 as uint8_t,
            ((*mapper_reg).bank_values[7 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).prg_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_prgrom_8k(
            nes as *mut nes_t,
            2 as uint8_t,
            ((*mapper_reg).bank_values[6 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).prg_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_prgrom_8k(nes as *mut nes_t, 3 as uint8_t, last_bank);
    }
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    if chr_mode as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            0 as uint8_t,
            (((*mapper_reg).bank_values[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0xfe as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            1 as uint8_t,
            (((*mapper_reg).bank_values[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                | 0x1 as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            2 as uint8_t,
            (((*mapper_reg).bank_values[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0xfe as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            3 as uint8_t,
            (((*mapper_reg).bank_values[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                | 0x1 as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            4 as uint8_t,
            ((*mapper_reg).bank_values[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            5 as uint8_t,
            ((*mapper_reg).bank_values[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            6 as uint8_t,
            ((*mapper_reg).bank_values[4 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            7 as uint8_t,
            ((*mapper_reg).bank_values[5 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
    } else {
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            0 as uint8_t,
            ((*mapper_reg).bank_values[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            1 as uint8_t,
            ((*mapper_reg).bank_values[3 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            2 as uint8_t,
            ((*mapper_reg).bank_values[4 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            3 as uint8_t,
            ((*mapper_reg).bank_values[5 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            4 as uint8_t,
            (((*mapper_reg).bank_values[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0xfe as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            5 as uint8_t,
            (((*mapper_reg).bank_values[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                | 0x1 as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            6 as uint8_t,
            (((*mapper_reg).bank_values[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                & 0xfe as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            7 as uint8_t,
            (((*mapper_reg).bank_values[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
                | 0x1 as ::core::ffi::c_int)
                % (*mapper_reg).chr_bank_count as ::core::ffi::c_int) as uint16_t,
        );
    }
    if !(*mapper_reg).prot_ram.is_null()
        && (*mapper_reg).bank_values[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_uint
            == 0 as ::core::ffi::c_uint
        && chr_mode as ::core::ffi::c_int == 0 as ::core::ffi::c_int
    {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [2 as ::core::ffi::c_int as usize] = (*mapper_reg).prot_ram;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [3 as ::core::ffi::c_int as usize] = (*mapper_reg)
            .prot_ram
            .offset(1024 as ::core::ffi::c_int as isize);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_init")
)]
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        #[cfg(not(target_os = "none"))]
        {
            (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
                nes as *mut nes_t,
                ::core::mem::size_of::<mapper4_register_t>() as uint16_t,
            );
        }
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    (*mapper_reg).prg_bank_count = ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(2 as ::core::ffi::c_uint) as uint16_t;
    (*mapper_reg).chr_bank_count = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(8 as ::core::ffi::c_uint) as uint16_t;
    (*mapper_reg).bank_select = 0 as uint8_t;
    (*mapper_reg).mirroring = 0 as uint8_t;
    (*mapper_reg).prg_ram_protect = 0 as uint8_t;
    (*mapper_reg).irq_latch = 0 as uint8_t;
    (*mapper_reg).irq_counter = 0 as uint8_t;
    (*mapper_reg).irq_reload = 0 as uint8_t;
    (*mapper_reg).irq_enabled = 0 as uint8_t;
    (*mapper_reg).a12_high = 0 as uint8_t;
    (*mapper_reg).a12_low_cycles = 3 as uint8_t;
    (*mapper_reg).prot_ram = ::core::ptr::null_mut::<uint8_t>();
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 8 as ::core::ffi::c_int {
        (*mapper_reg).bank_values[i as usize] = 0 as uint8_t;
        i += 1;
    }
    (*mapper_reg).bank_values[6 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    (*mapper_reg).bank_values[7 as ::core::ffi::c_int as usize] = 1 as uint8_t;
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    }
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
    mapper4_update_banks(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_apu_write")
)]
unsafe extern "C" fn nes_mapper_apu_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if address as ::core::ffi::c_uint != 0x5010 as ::core::ffi::c_uint {
        return;
    }
    if data as ::core::ffi::c_uint == 0x8c as ::core::ffi::c_uint {
        if (*mapper_reg).prot_ram.is_null() {
            (*mapper_reg).prot_ram = if (*nes).owned_storage {
                (*nes).owned_protection_ram
            } else {
                #[cfg(not(target_os = "none"))]
                {
                    nes_malloc(MAPPER4_PROTECT_RAM_SIZE as ::core::ffi::c_int) as *mut uint8_t
                }
                #[cfg(target_os = "none")]
                {
                    return;
                }
            };
            if !(*mapper_reg).prot_ram.is_null() {
                nes_memset(
                    (*mapper_reg).prot_ram as *mut ::core::ffi::c_void,
                    0 as ::core::ffi::c_int,
                    MAPPER4_PROTECT_RAM_SIZE as size_t,
                );
                mapper4_update_banks(nes);
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_write")
)]
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    match address as ::core::ffi::c_int & 0xe001 as ::core::ffi::c_int {
        32768 => {
            (*mapper_reg).bank_select = data;
            mapper4_update_banks(nes);
        }
        32769 => {
            let mut reg: uint8_t = ((*mapper_reg).bank_select as ::core::ffi::c_int
                & 0x7 as ::core::ffi::c_int) as uint8_t;
            (*mapper_reg).bank_values[reg as usize] = data;
            mapper4_update_banks(nes);
        }
        40960 => {
            (*mapper_reg).mirroring =
                (data as ::core::ffi::c_int & 1 as ::core::ffi::c_int) as uint8_t;
            if (*nes).nes_rom.four_screen as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
                nes_ppu_screen_mirrors(
                    nes as *mut nes_t,
                    (if (*mapper_reg).mirroring as ::core::ffi::c_int != 0 {
                        NES_MIRROR_HORIZONTAL as ::core::ffi::c_int
                    } else {
                        NES_MIRROR_VERTICAL as ::core::ffi::c_int
                    }) as nes_mirror_type_t,
                );
            }
        }
        40961 => {
            (*mapper_reg).prg_ram_protect = data;
        }
        49152 => {
            (*mapper_reg).irq_latch = data;
        }
        49153 => {
            (*mapper_reg).irq_reload = 1 as uint8_t;
        }
        57344 => {
            (*mapper_reg).irq_enabled = 0 as uint8_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
        }
        57345 => {
            (*mapper_reg).irq_enabled = 1 as uint8_t;
        }
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_clock_irq")
)]
unsafe extern "C" fn mapper4_clock_irq(mut nes: *mut nes_t) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if (*mapper_reg).irq_counter as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        || (*mapper_reg).irq_reload as ::core::ffi::c_int != 0
    {
        (*mapper_reg).irq_counter = (*mapper_reg).irq_latch;
        (*mapper_reg).irq_reload = 0 as uint8_t;
    } else {
        (*mapper_reg).irq_counter = (*mapper_reg).irq_counter.wrapping_sub(1);
    }
    if (*mapper_reg).irq_counter as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        && (*mapper_reg).irq_enabled as ::core::ffi::c_int != 0
    {
        nes_cpu_irq(nes as *mut nes_t);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper_hsync")
)]
unsafe extern "C" fn nes_mapper_hsync(mut nes: *mut nes_t) {
    if (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_b() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
        && (*nes).nes_ppu.c2rust_unnamed_0.c2rust_unnamed.MASK_s() as ::core::ffi::c_int
            == 0 as ::core::ffi::c_int
    {
        return;
    }
    mapper4_clock_irq(nes);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_cpu_clock")
)]
unsafe extern "C" fn nes_mapper4_cpu_clock(mut nes: *mut nes_t, cycles: uint16_t) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    if (*mapper_reg).a12_high == 0 {
        // Instruction-level cycle callback approximates the MMC3 eight-dot low filter.
        let low = (*mapper_reg).a12_low_cycles as uint32_t + cycles as uint32_t;
        (*mapper_reg).a12_low_cycles = if low > 3 { 3 } else { low as uint8_t };
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_ppu_address")
)]
pub unsafe extern "C" fn nes_mapper4_ppu_address(mut nes: *mut nes_t, address: uint16_t) {
    let mut mapper_reg: *mut mapper4_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper4_register_t;
    let high = ((address & 0x1000) != 0) as uint8_t;
    if high != 0 && (*mapper_reg).a12_high == 0 && (*mapper_reg).a12_low_cycles >= 3 {
        mapper4_clock_irq(nes);
    }
    if high == 0 && (*mapper_reg).a12_high != 0 {
        (*mapper_reg).a12_low_cycles = 0;
    }
    (*mapper_reg).a12_high = high;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.mapper4_state_reapply")
)]
unsafe extern "C" fn mapper4_state_reapply(mut nes: *mut nes_t) {
    mapper4_update_banks(nes);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper4.nes_mapper4_init")
)]
pub unsafe extern "C" fn nes_mapper4_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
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
    (*nes).nes_mapper.mapper_apu =
        Some(nes_mapper_apu_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_hsync =
        Some(nes_mapper_hsync as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper4_cpu_clock as unsafe extern "C" fn(*mut nes_t, uint16_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper4_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    return NES_OK;
}
