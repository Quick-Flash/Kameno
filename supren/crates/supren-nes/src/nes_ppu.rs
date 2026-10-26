/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern "C" {
    fn nes_palette_generate(nes: *mut nes_t);
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    fn nes_mapper4_ppu_address(nes: *mut nes_t, address: uint16_t);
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
pub type uintptr_t = usize;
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
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const CHR_ROM_UNIT_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_chr_bank_is_rom")
)]
unsafe extern "C" fn nes_ppu_chr_bank_is_rom(mut nes: *mut nes_t, mut index: uint8_t) -> uint8_t {
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        || (*nes).nes_rom.chr_rom.is_null()
    {
        return 0 as uint8_t;
    }
    let bank: uintptr_t = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index as usize] as uintptr_t;
    let chr_rom: uintptr_t = (*nes).nes_rom.chr_rom as uintptr_t;
    let chr_rom_end: uintptr_t = chr_rom.wrapping_add(
        ((*nes).nes_rom.chr_rom_size as uintptr_t).wrapping_mul(CHR_ROM_UNIT_SIZE as uintptr_t),
    );
    return (bank >= chr_rom && bank < chr_rom_end) as ::core::ffi::c_int as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_memory")
)]
unsafe extern "C" fn nes_read_ppu_memory(mut nes: *mut nes_t) -> uint8_t {
    let address: uint16_t = ((*nes).nes_ppu.c2rust_unnamed_3.v_reg as ::core::ffi::c_int
        & 0x3fff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    let index: uint8_t = (address as ::core::ffi::c_int >> 10 as ::core::ffi::c_int) as uint8_t;
    let offset: uint16_t = (address as ::core::ffi::c_int
        & 0x3ff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    if (address as ::core::ffi::c_int)
        < 0x3f00 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
    {
        let mut data: uint8_t = (*nes).nes_ppu.buffer;
        let bank = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index as usize];
        (*nes).nes_ppu.buffer = if index < 8 && bank.is_null() {
            if let Some(table) = (*nes).bus.table {
                (table.chr_read)(
                    (*nes).bus.data,
                    (*nes).chr_offsets[index as usize] + offset as u32,
                )
            } else {
                0
            }
        } else {
            *bank.add(offset as usize)
        };
        return data;
    } else {
        let mirror: uint16_t = (address as ::core::ffi::c_uint)
            .wrapping_sub(0x1000 as ::core::ffi::c_uint) as uint16_t;
        (*nes).nes_ppu.buffer = *(*nes).nes_ppu.c2rust_unnamed_7.chr_banks
            [(mirror as ::core::ffi::c_int >> 10 as ::core::ffi::c_int) as usize]
            .offset(
                (mirror as ::core::ffi::c_int
                    & 0x3ff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                    as isize,
            );
        let mut raw: uint8_t =
            (address as uint8_t as ::core::ffi::c_int & 0x1f as ::core::ffi::c_int) as uint8_t;
        if raw as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
            raw = (raw as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t;
        }
        return (*nes).nes_ppu.palette_indexes[raw as usize];
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_memory")
)]
unsafe extern "C" fn nes_write_ppu_memory(mut nes: *mut nes_t, mut data: uint8_t) {
    let address: uint16_t = ((*nes).nes_ppu.c2rust_unnamed_3.v_reg as ::core::ffi::c_int
        & 0x3fff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    if (address as ::core::ffi::c_int)
        < 0x3f00 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
    {
        let index: uint8_t = (address as ::core::ffi::c_int >> 10 as ::core::ffi::c_int) as uint8_t;
        let offset = address & 0x3ff;
        let bank = (*nes).nes_ppu.c2rust_unnamed_7.chr_banks[index as usize];
        if bank.is_null() {
            if index < 8 && (*nes).nes_rom.chr_rom_size == 0 {
                if let Some(table) = (*nes).bus.table {
                    (table.chr_write)(
                        (*nes).bus.data,
                        (*nes).chr_offsets[index as usize] + offset as u32,
                        data,
                    );
                }
            }
        } else if nes_ppu_chr_bank_is_rom(nes, index) == 0 {
            *bank.add(offset as usize) = data;
        }
    } else {
        let raw: uint8_t =
            (address as uint8_t as ::core::ffi::c_int & 0x1f as ::core::ffi::c_int) as uint8_t;
        if raw as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
            let offset: uint8_t =
                (raw as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_ppu.palette_indexes
                [(offset as ::core::ffi::c_int | 0x10 as ::core::ffi::c_int) as usize] =
                (data as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_ppu.palette_indexes[offset as usize] = (*nes).nes_ppu.palette_indexes
                [(offset as ::core::ffi::c_int | 0x10 as ::core::ffi::c_int) as usize];
        } else {
            (*nes).nes_ppu.palette_indexes[raw as usize] =
                (data as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
        }
        nes_palette_generate(nes as *mut nes_t);
    };
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_read_ppu_register")
)]
pub unsafe extern "C" fn nes_read_ppu_register(
    mut nes: *mut nes_t,
    mut address: uint16_t,
) -> uint8_t {
    let mut data: uint8_t = 0 as uint8_t;
    match address as ::core::ffi::c_int
        & 0x7 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
    {
        2 => {
            data = (*nes).nes_ppu.c2rust_unnamed_1.ppu_status;
            (*nes)
                .nes_ppu
                .c2rust_unnamed_1
                .c2rust_unnamed
                .set_STATUS_V(0 as uint8_t as uint8_t);
            (*nes)
                .nes_ppu
                .c2rust_unnamed_2
                .set_w(0 as uint8_t as uint8_t);
        }
        4 => {
            data = (*nes).nes_ppu.c2rust_unnamed_5.oam_data[(*nes).nes_ppu.oam_addr as usize];
        }
        7 => {
            data = nes_read_ppu_memory(nes);
            (*nes).nes_ppu.c2rust_unnamed_3.v_reg = ((*nes).nes_ppu.c2rust_unnamed_3.v_reg
                as ::core::ffi::c_int
                + (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_I() as ::core::ffi::c_int
                    != 0
                {
                    32 as ::core::ffi::c_int
                } else {
                    1 as ::core::ffi::c_int
                }) as uint16_t as ::core::ffi::c_int)
                as uint16_t;
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            if (*nes).nes_rom.mapper_number == 4 {
                nes_mapper4_ppu_address(nes, (*nes).nes_ppu.c2rust_unnamed_3.v_reg);
            }
        }
        _ => return (*nes).nes_ppu.oam_addr,
    }
    return data;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_write_ppu_register")
)]
pub unsafe extern "C" fn nes_write_ppu_register(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    match address as ::core::ffi::c_int
        & 0x7 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
    {
        0 => {
            let mut old_nmi: uint8_t = (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_V();
            (*nes).nes_ppu.c2rust_unnamed.ppu_ctrl = data;
            (*nes).nes_ppu.c2rust_unnamed_4.t.set_nametable(
                (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_N() as uint16_t as uint16_t,
            );
            if old_nmi == 0
                && (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_V() as ::core::ffi::c_int != 0
                && (*nes).nes_ppu.c2rust_unnamed_1.c2rust_unnamed.STATUS_V() as ::core::ffi::c_int
                    != 0
            {
                (*nes).nes_cpu.irq_nmi_delay = 1 as uint8_t;
            }
        }
        1 => {
            (*nes).nes_ppu.c2rust_unnamed_0.ppu_mask = data;
        }
        3 => {
            (*nes).nes_ppu.oam_addr = data;
        }
        4 => {
            let fresh0 = (*nes).nes_ppu.oam_addr;
            (*nes).nes_ppu.oam_addr = (*nes).nes_ppu.oam_addr.wrapping_add(1);
            (*nes).nes_ppu.c2rust_unnamed_5.oam_data[fresh0 as usize] = data;
        }
        5 => {
            if (*nes).nes_ppu.c2rust_unnamed_2.w() != 0 {
                (*nes).nes_ppu.c2rust_unnamed_4.t.set_fine_y(
                    (data as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint16_t
                        as uint16_t,
                );
                (*nes).nes_ppu.c2rust_unnamed_4.t.set_coarse_y(
                    ((data as ::core::ffi::c_int & 0xf8 as ::core::ffi::c_int)
                        >> 3 as ::core::ffi::c_int) as uint16_t as uint16_t,
                );
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_2
                    .set_w(0 as uint8_t as uint8_t);
            } else {
                (*nes).nes_ppu.c2rust_unnamed_4.t.set_coarse_x(
                    ((data as ::core::ffi::c_int & 0xf8 as ::core::ffi::c_int)
                        >> 3 as ::core::ffi::c_int) as uint16_t as uint16_t,
                );
                (*nes).nes_ppu.c2rust_unnamed_2.set_x(
                    (data as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t as uint8_t,
                );
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_2
                    .set_w(1 as uint8_t as uint8_t);
            }
        }
        6 => {
            if (*nes).nes_ppu.c2rust_unnamed_2.w() != 0 {
                (*nes).nes_ppu.c2rust_unnamed_4.t_reg =
                    ((*nes).nes_ppu.c2rust_unnamed_4.t_reg as ::core::ffi::c_int
                        & 0xff00 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
                        | data as uint16_t as ::core::ffi::c_int) as uint16_t;
                (*nes).nes_ppu.c2rust_unnamed_3.v_reg = (*nes).nes_ppu.c2rust_unnamed_4.t_reg;
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                if (*nes).nes_rom.mapper_number == 4 {
                    nes_mapper4_ppu_address(nes, (*nes).nes_ppu.c2rust_unnamed_3.v_reg);
                }
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_2
                    .set_w(0 as uint8_t as uint8_t);
            } else {
                (*nes).nes_ppu.c2rust_unnamed_4.t_reg =
                    ((*nes).nes_ppu.c2rust_unnamed_4.t_reg as ::core::ffi::c_int
                        & 0xff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
                        | (data as uint16_t as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int)
                            << 8 as ::core::ffi::c_int) as uint16_t;
                (*nes)
                    .nes_ppu
                    .c2rust_unnamed_2
                    .set_w(1 as uint8_t as uint8_t);
            }
        }
        7 => {
            nes_write_ppu_memory(nes, data);
            (*nes).nes_ppu.c2rust_unnamed_3.v_reg = ((*nes).nes_ppu.c2rust_unnamed_3.v_reg
                as ::core::ffi::c_int
                + (if (*nes).nes_ppu.c2rust_unnamed.c2rust_unnamed.CTRL_I() as ::core::ffi::c_int
                    != 0
                {
                    32 as ::core::ffi::c_int
                } else {
                    1 as ::core::ffi::c_int
                }) as uint16_t as ::core::ffi::c_int)
                as uint16_t;
            #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
            if (*nes).nes_rom.mapper_number == 4 {
                nes_mapper4_ppu_address(nes, (*nes).nes_ppu.c2rust_unnamed_3.v_reg);
            }
        }
        _ => {}
    };
}
static mut nes_mirror_table: [[uint8_t; 4]; 6] = [
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        2 as ::core::ffi::c_int as uint8_t,
        3 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
];
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_screen_mirrors")
)]
pub unsafe extern "C" fn nes_ppu_screen_mirrors(
    mut nes: *mut nes_t,
    mut mirror_type: nes_mirror_type_t,
) {
    if mirror_type as ::core::ffi::c_uint
        == NES_MIRROR_AUTO as ::core::ffi::c_int as ::core::ffi::c_uint
    {
        if (*nes).nes_rom.four_screen != 0 {
            mirror_type = NES_MIRROR_FOUR_SCREEN;
        } else if (*nes).nes_rom.mirroring_type != 0 {
            mirror_type = NES_MIRROR_VERTICAL;
        } else {
            mirror_type = NES_MIRROR_HORIZONTAL;
        }
    }
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0 as ::core::ffi::c_int as usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [uint8_t; 4])
                .offset(mirror_type as isize) as *const uint8_t)
                .offset(0 as ::core::ffi::c_int as isize) as isize,
        ) as *mut uint8_t;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1 as ::core::ffi::c_int as usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [uint8_t; 4])
                .offset(mirror_type as isize) as *const uint8_t)
                .offset(1 as ::core::ffi::c_int as isize) as isize,
        ) as *mut uint8_t;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2 as ::core::ffi::c_int as usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [uint8_t; 4])
                .offset(mirror_type as isize) as *const uint8_t)
                .offset(2 as ::core::ffi::c_int as isize) as isize,
        ) as *mut uint8_t;
    (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3 as ::core::ffi::c_int as usize] =
        &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024]).offset(
            *(&raw const *(&raw const nes_mirror_table as *const [uint8_t; 4])
                .offset(mirror_type as isize) as *const uint8_t)
                .offset(3 as ::core::ffi::c_int as isize) as isize,
        ) as *mut uint8_t;
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[0 as ::core::ffi::c_int as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[0 as ::core::ffi::c_int as usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[1 as ::core::ffi::c_int as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[1 as ::core::ffi::c_int as usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[2 as ::core::ffi::c_int as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[2 as ::core::ffi::c_int as usize];
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[3 as ::core::ffi::c_int as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[3 as ::core::ffi::c_int as usize];
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_ppu.nes_ppu_init")
)]
pub unsafe extern "C" fn nes_ppu_init(mut nes: *mut nes_t) {
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}

#[cfg(test)]
mod host_chr_tests {
    use super::{nes_ppu_init, nes_read_ppu_memory, nes_write_ppu_memory};
    use crate::{bus::BusVtable, nes};
    use core::ffi::c_void;

    struct MockChr {
        bytes: [u8; 8192],
        writes: usize,
    }

    unsafe fn chr_read(data: *mut c_void, offset: u32) -> u8 {
        (*(data as *mut MockChr)).bytes[offset as usize]
    }

    unsafe fn chr_write(data: *mut c_void, offset: u32, value: u8) {
        let chr = &mut *(data as *mut MockChr);
        chr.writes += 1;
        chr.bytes[offset as usize] = value;
    }

    unsafe fn unused_prg_read(_data: *mut c_void, _offset: u32) -> u8 {
        panic!("unexpected PRG read")
    }

    unsafe fn unused_ram_read(_data: *mut c_void, _offset: u16) -> u8 {
        panic!("unexpected RAM read")
    }

    unsafe fn unused_ram_write(_data: *mut c_void, _offset: u16, _value: u8) {
        panic!("unexpected RAM write")
    }

    static BUS: BusVtable = BusVtable {
        prg_read: unused_prg_read,
        ram_read: unused_ram_read,
        ram_write: unused_ram_write,
        chr_read,
        chr_write,
    };

    #[test]
    fn ppudata_buffers_chr_reads_blocks_rom_writes_and_keeps_nametable_io() {
        unsafe {
            let context = nes::nes_init();
            assert!(!context.is_null());
            let mut chr = Box::new(MockChr {
                bytes: [0; 8192],
                writes: 0,
            });
            chr.bytes[0x123] = 0x9a;
            (*context).bus.data = &mut *chr as *mut MockChr as *mut c_void;
            (*context).bus.table = Some(&BUS);
            (*context).chr_offsets[0] = 0;
            (*context).nes_ppu.buffer = 0x45;
            (*context).nes_ppu.c2rust_unnamed_3.v_reg = 0x0123;
            (*context).nes_rom.chr_rom_size = 1;

            assert_eq!(nes_read_ppu_memory(context), 0x45);
            assert_eq!((*context).nes_ppu.buffer, 0x9a);
            nes_write_ppu_memory(context, 0x31);
            assert_eq!(chr.writes, 0);

            (*context).nes_rom.chr_rom_size = 0;
            nes_write_ppu_memory(context, 0x31);
            assert_eq!(chr.writes, 1);
            assert_eq!(chr.bytes[0x123], 0x31);

            nes_ppu_init(context);
            (*context).nes_ppu.c2rust_unnamed_3.v_reg = 0x2000;
            nes_write_ppu_memory(context, 0xa7);
            assert_eq!((*context).nes_ppu.ppu_vram[0][0], 0xa7);
            (*context).nes_ppu.buffer = 0x22;
            assert_eq!(nes_read_ppu_memory(context), 0x22);
            assert_eq!((*context).nes_ppu.buffer, 0xa7);

            nes::nes_deinit(context);
        }
    }
}
