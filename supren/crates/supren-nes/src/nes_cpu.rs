/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern "C" {
    fn nes_memcpy(
        str1: *mut ::core::ffi::c_void,
        str2: *const ::core::ffi::c_void,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_read_ppu_register(nes: *mut nes_t, address: uint16_t) -> uint8_t;
    fn nes_write_ppu_register(nes: *mut nes_t, address: uint16_t, data: uint8_t);
    fn nes_read_apu_register(nes: *mut nes_t, address: uint16_t) -> uint8_t;
    fn nes_write_apu_register(nes: *mut nes_t, address: uint16_t, data: uint8_t);
    fn nes_apu_irq_pending(nes: *const nes_t) -> uint8_t;
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    fn nes_mapper1_wram_enabled(nes: *mut nes_t) -> uint8_t;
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
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_VERCTOR_NMI: ::core::ffi::c_int = 0xfffa as ::core::ffi::c_int;
pub const NES_VERCTOR_RESET: ::core::ffi::c_int = 0xfffc as ::core::ffi::c_int;
pub const NES_VERCTOR_IRQBRK: ::core::ffi::c_int = 0xfffe as ::core::ffi::c_int;
pub const NES_PPU_OAM_SIZE: ::core::ffi::c_int = 0x100 as ::core::ffi::c_int;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_joypad")
)]
unsafe extern "C" fn nes_read_joypad(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    let mut state: uint8_t = 0 as uint8_t;
    if address as ::core::ffi::c_int == 0x4016 as ::core::ffi::c_int {
        state = (if (*nes).nes_cpu.joypad.c2rust_unnamed.joypad as ::core::ffi::c_int
            & 0x8000 as ::core::ffi::c_int
                >> ((*nes).nes_cpu.joypad.offset1 as ::core::ffi::c_int
                    & (*nes).nes_cpu.joypad.mask as ::core::ffi::c_int)
            != 0
        {
            1 as ::core::ffi::c_int
        } else {
            0 as ::core::ffi::c_int
        }) as uint8_t;
        (*nes).nes_cpu.joypad.offset1 = (*nes).nes_cpu.joypad.offset1.wrapping_add(1);
    } else if address as ::core::ffi::c_int == 0x4017 as ::core::ffi::c_int {
        if (*nes).nes_cpu.joypad.exp_keyboard != 0 {
            return 0x1e as uint8_t;
        }
        state = (if (*nes).nes_cpu.joypad.c2rust_unnamed.joypad as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int
                >> ((*nes).nes_cpu.joypad.offset2 as ::core::ffi::c_int
                    & (*nes).nes_cpu.joypad.mask as ::core::ffi::c_int)
            != 0
        {
            1 as ::core::ffi::c_int
        } else {
            0 as ::core::ffi::c_int
        }) as uint8_t;
        (*nes).nes_cpu.joypad.offset2 = (*nes).nes_cpu.joypad.offset2.wrapping_add(1);
    }
    return state;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_joypad")
)]
unsafe extern "C" fn nes_write_joypad(mut nes: *mut nes_t, mut data: uint8_t) {
    (*nes).nes_cpu.joypad.mask = (if data as ::core::ffi::c_int & 1 as ::core::ffi::c_int != 0 {
        0 as ::core::ffi::c_int
    } else {
        0x7 as ::core::ffi::c_int
    }) as uint8_t;
    if data as ::core::ffi::c_int & 1 as ::core::ffi::c_int != 0 {
        (*nes).nes_cpu.joypad.offset2 = 0 as uint8_t;
        (*nes).nes_cpu.joypad.offset1 = (*nes).nes_cpu.joypad.offset2;
    }
    (*nes).nes_cpu.joypad.exp_keyboard =
        (if data as ::core::ffi::c_int & 0x4 as ::core::ffi::c_int != 0 {
            1 as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_mapper_cpu_tick")
)]
unsafe extern "C" fn nes_mapper_cpu_tick(mut nes: *mut nes_t, mut cycles: uint16_t) {
    if cycles as ::core::ffi::c_int != 0 && (*nes).nes_mapper.mapper_cpu_clock.is_some() {
        (*nes)
            .nes_mapper
            .mapper_cpu_clock
            .expect("non-null function pointer")(nes as *mut nes_t, cycles);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu")
)]
unsafe extern "C" fn nes_read_cpu(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    return nes_read_cpu_inner(nes, address);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_read_cpu_inner")
)]
unsafe extern "C" fn nes_read_cpu_inner(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read(address) {
        return value;
    }
    if address as ::core::ffi::c_uint >= 0x8000 as ::core::ffi::c_uint {
        if (*nes).nes_mapper.mapper_read_prg.is_some() {
            return (*nes)
                .nes_mapper
                .mapper_read_prg
                .expect("non-null function pointer")(nes as *mut nes_t, address);
        }
        let bank = ((address as ::core::ffi::c_uint >> 13 as ::core::ffi::c_uint) & 3) as usize;
        if let Some(table) = (*nes).bus.table {
            let offset = (*nes).prg_offsets[bank]
                + (address as ::core::ffi::c_uint & 0x1fff as ::core::ffi::c_uint);
            return (table.prg_read)((*nes).bus.data, offset);
        }
        return *(*nes).nes_cpu.prg_banks[bank]
            .offset((address as ::core::ffi::c_uint & 0x1fff as ::core::ffi::c_uint) as isize);
    }
    match address as ::core::ffi::c_int & 0xe000 as ::core::ffi::c_int {
        0 => {
            return (*nes).nes_cpu.cpu_ram[(address as ::core::ffi::c_int
                & 0x7ff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                as usize];
        }
        8192 => return nes_read_ppu_register(nes as *mut nes_t, address),
        16384 => {
            if address as ::core::ffi::c_int == 0x4016 as ::core::ffi::c_int
                || address as ::core::ffi::c_int == 0x4017 as ::core::ffi::c_int
            {
                return nes_read_joypad(nes, address);
            } else if (address as ::core::ffi::c_int) < 0x4016 as ::core::ffi::c_int {
                return nes_read_apu_register(nes as *mut nes_t, address);
            } else if address as ::core::ffi::c_int >= 0x4020 as ::core::ffi::c_int {
                if (*nes).nes_mapper.mapper_read_apu.is_some() {
                    return (*nes)
                        .nes_mapper
                        .mapper_read_apu
                        .expect("non-null function pointer")(
                        nes as *mut nes_t, address
                    );
                }
            }
            return 0 as uint8_t;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if (*nes).nes_rom.mapper_number == 1 && nes_mapper1_wram_enabled(nes) == 0 {
                return 0;
            }
            if (*nes).nes_mapper.mapper_read_sram.is_some() {
                return (*nes)
                    .nes_mapper
                    .mapper_read_sram
                    .expect("non-null function pointer")(
                    nes as *mut nes_t, address
                );
            }
            if let Some(table) = (*nes).bus.table {
                return (table.ram_read)((*nes).bus.data, address & 0x1fff);
            }
            if !(*nes).nes_rom.sram.is_null() {
                return *(*nes).nes_rom.sram.offset(
                    (address as ::core::ffi::c_int
                        & 0x1fff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                        as isize,
                );
            }
            return 0 as uint8_t;
        }
        _ => return (address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
    };
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_dma_read")
)]
pub unsafe extern "C" fn nes_cpu_dma_read(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    return nes_read_cpu_inner(nes, address);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_readw_cpu")
)]
unsafe extern "C" fn nes_readw_cpu(mut nes: *mut nes_t, mut address: uint16_t) -> uint16_t {
    return (nes_read_cpu(nes, address) as ::core::ffi::c_int
        | (nes_read_cpu(
            nes,
            (address as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint16_t,
        ) as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_get_dma_address")
)]
unsafe extern "C" fn nes_get_dma_address(mut nes: *mut nes_t, mut data: uint8_t) -> *mut uint8_t {
    // Caller sends bus-backed pages through per-byte reads before this memcpy path.
    match data as ::core::ffi::c_int >> 5 as ::core::ffi::c_int {
        0 => {
            return (&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t).offset(
                (((data as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint16_t
                    as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as isize,
            );
        }
        4 | 5 | 6 | 7 => {
            return (*nes).nes_cpu.prg_banks[(data as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                & 0x3 as ::core::ffi::c_int) as usize]
                .offset(
                    (((data as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint16_t
                        as ::core::ffi::c_int)
                        << 8 as ::core::ffi::c_int) as isize,
                );
        }
        _ => return ::core::ptr::null_mut::<uint8_t>(),
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dma_needs_bus_read")
)]
unsafe extern "C" fn nes_dma_needs_bus_read(
    mut nes: *const nes_t,
    mut data: uint8_t,
) -> ::core::ffi::c_int {
    let page = data as ::core::ffi::c_int >> 5 as ::core::ffi::c_int;
    return ((page >= 4 && (*nes).nes_mapper.mapper_read_prg.is_some())
        || (page >= 3 && (*nes).bus.table.is_some())) as ::core::ffi::c_int;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_write_cpu")
)]
unsafe extern "C" fn nes_write_cpu(mut nes: *mut nes_t, mut address: uint16_t, mut data: uint8_t) {
    (*nes).nes_cpu.write_burst = (*nes).nes_cpu.write_burst.wrapping_add(1);
    #[cfg(test)]
    if crate::cpu_test_bus::write(address, data) {
        return;
    }
    match address as ::core::ffi::c_int & 0xe000 as ::core::ffi::c_int {
        0 => {
            (*nes).nes_cpu.cpu_ram[(address as ::core::ffi::c_int
                & 0x7ff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                as usize] = data;
            return;
        }
        8192 => {
            nes_write_ppu_register(nes as *mut nes_t, address, data);
            return;
        }
        16384 => {
            if (address as ::core::ffi::c_uint) < 0x4018 as ::core::ffi::c_uint
                && (*nes).nes_mapper.mapper_io_write.is_some()
            {
                (*nes)
                    .nes_mapper
                    .mapper_io_write
                    .expect("non-null function pointer")(
                    nes as *mut nes_t, address, data
                );
            }
            if address as ::core::ffi::c_int == 0x4016 as ::core::ffi::c_int {
                nes_write_joypad(nes, data);
            } else if address as ::core::ffi::c_int == 0x4014 as ::core::ffi::c_int {
                let dma_odd_cycle: uint8_t = ((*nes).nes_cpu.cycles as ::core::ffi::c_uint
                    & 1 as ::core::ffi::c_uint)
                    as uint8_t;
                let mut src: *const uint8_t = if nes_dma_needs_bus_read(nes, data) != 0 {
                    ::core::ptr::null_mut::<uint8_t>()
                } else {
                    nes_get_dma_address(nes, data)
                };
                if !src.is_null() {
                    if (*nes).nes_ppu.oam_addr != 0 {
                        let mut dst: *mut uint8_t =
                            &raw mut (*nes).nes_ppu.c2rust_unnamed_5.oam_data as *mut uint8_t;
                        let offset: uint16_t = (*nes).nes_ppu.oam_addr as uint16_t;
                        nes_memcpy(
                            dst.offset(offset as ::core::ffi::c_int as isize)
                                as *mut ::core::ffi::c_void,
                            src as *const ::core::ffi::c_void,
                            (NES_PPU_OAM_SIZE - offset as ::core::ffi::c_int) as size_t,
                        );
                        nes_memcpy(
                            dst as *mut ::core::ffi::c_void,
                            src.offset((NES_PPU_OAM_SIZE - offset as ::core::ffi::c_int) as isize)
                                as *const ::core::ffi::c_void,
                            offset as size_t,
                        );
                    } else {
                        nes_memcpy(
                            &raw mut (*nes).nes_ppu.c2rust_unnamed_5.oam_data as *mut uint8_t
                                as *mut ::core::ffi::c_void,
                            src as *const ::core::ffi::c_void,
                            NES_PPU_OAM_SIZE as size_t,
                        );
                    }
                } else {
                    let base: uint16_t = ((data as uint16_t as ::core::ffi::c_int)
                        << 8 as ::core::ffi::c_int)
                        as uint16_t;
                    let mut i: uint16_t = 0 as uint16_t;
                    while (i as ::core::ffi::c_int)
                        < NES_PPU_OAM_SIZE as uint16_t as ::core::ffi::c_int
                    {
                        (*nes).nes_ppu.c2rust_unnamed_5.oam_data[((*nes).nes_ppu.oam_addr
                            as ::core::ffi::c_int
                            + i as ::core::ffi::c_int)
                            as uint8_t
                            as usize] = nes_read_cpu(
                            nes,
                            (base as ::core::ffi::c_int + i as ::core::ffi::c_int) as uint16_t,
                        );
                        i = i.wrapping_add(1);
                    }
                }
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 513 as ::core::ffi::c_int)
                    as uint16_t;
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + dma_odd_cycle as ::core::ffi::c_int)
                    as uint16_t;
            } else if (address as ::core::ffi::c_int) < 0x4016 as ::core::ffi::c_int
                || address as ::core::ffi::c_int == 0x4017 as ::core::ffi::c_int
            {
                nes_write_apu_register(nes as *mut nes_t, address, data);
            } else if address as ::core::ffi::c_int >= 0x4020 as ::core::ffi::c_int {
                if (*nes).nes_mapper.mapper_apu.is_some() {
                    (*nes)
                        .nes_mapper
                        .mapper_apu
                        .expect("non-null function pointer")(
                        nes as *mut nes_t, address, data
                    );
                }
            }
            return;
        }
        24576 => {
            #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
            if (*nes).nes_rom.mapper_number == 1 && nes_mapper1_wram_enabled(nes) == 0 {
                return;
            }
            if (*nes).nes_mapper.mapper_sram.is_some() {
                (*nes)
                    .nes_mapper
                    .mapper_sram
                    .expect("non-null function pointer")(
                    nes as *mut nes_t, address, data
                );
            }
            if let Some(table) = (*nes).bus.table {
                (table.ram_write)((*nes).bus.data, address & 0x1fff, data);
                (*nes).nes_rom.sram_dirty = 1 as uint8_t;
                return;
            }
            if !(*nes).nes_rom.sram.is_null() {
                *(*nes).nes_rom.sram.offset(
                    (address as ::core::ffi::c_int
                        & 0x1fff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                        as isize,
                ) = data;
                (*nes).nes_rom.sram_dirty = 1 as uint8_t;
            }
            return;
        }
        32768 | 40960 | 49152 | 57344 => {
            (*nes)
                .nes_mapper
                .mapper_write
                .expect("non-null function pointer")(nes as *mut nes_t, address, data);
            return;
        }
        _ => return,
    };
}
pub const NES_FLAG_C: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 0 as ::core::ffi::c_int;
pub const NES_FLAG_Z: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int;
pub const NES_FLAG_I: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 2 as ::core::ffi::c_int;
pub const NES_FLAG_D: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 3 as ::core::ffi::c_int;
pub const NES_FLAG_B: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 4 as ::core::ffi::c_int;
pub const NES_FLAG_U: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 5 as ::core::ffi::c_int;
pub const NES_FLAG_V: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 6 as ::core::ffi::c_int;
pub const NES_FLAG_N: ::core::ffi::c_int = (1 as ::core::ffi::c_int) << 7 as ::core::ffi::c_int;
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dummy_read")
)]
unsafe extern "C" fn nes_dummy_read(mut nes: *mut nes_t) {
    nes_read_cpu(nes, (*nes).nes_cpu.PC);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_imm")
)]
unsafe extern "C" fn nes_imm(mut nes: *mut nes_t) -> uint16_t {
    let fresh11 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    return fresh11;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rel")
)]
unsafe extern "C" fn nes_rel(mut nes: *mut nes_t) -> uint16_t {
    let fresh10 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let data: int8_t = nes_read_cpu(nes, fresh10) as int8_t;
    return ((*nes).nes_cpu.PC as ::core::ffi::c_int + data as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abs")
)]
unsafe extern "C" fn nes_abs(mut nes: *mut nes_t) -> uint16_t {
    let fresh7 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let low_byte: uint8_t = nes_read_cpu(nes, fresh7) as uint8_t;
    let fresh8 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let high_byte: uint16_t =
        ((nes_read_cpu(nes, fresh8) as ::core::ffi::c_int) << 8 as ::core::ffi::c_int) as uint16_t;
    return (high_byte as ::core::ffi::c_int | low_byte as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx")
)]
unsafe extern "C" fn nes_abx(mut nes: *mut nes_t) -> uint16_t {
    let base_address: uint16_t = nes_abs(nes) as uint16_t;
    let address: uint16_t =
        (base_address as ::core::ffi::c_int + (*nes).nes_cpu.X as ::core::ffi::c_int) as uint16_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    return address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_abx2")
)]
unsafe extern "C" fn nes_abx2(mut nes: *mut nes_t) -> uint16_t {
    let base_address: uint16_t = nes_abs(nes) as uint16_t;
    return (base_address as ::core::ffi::c_int + (*nes).nes_cpu.X as ::core::ffi::c_int)
        as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby")
)]
unsafe extern "C" fn nes_aby(mut nes: *mut nes_t) -> uint16_t {
    let base_address: uint16_t = nes_abs(nes) as uint16_t;
    let address: uint16_t =
        (base_address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    return address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_aby2")
)]
unsafe extern "C" fn nes_aby2(mut nes: *mut nes_t) -> uint16_t {
    let base_address: uint16_t = nes_abs(nes) as uint16_t;
    return (base_address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int)
        as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zp")
)]
unsafe extern "C" fn nes_zp(mut nes: *mut nes_t) -> uint16_t {
    let fresh9 = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    return nes_read_cpu(nes, fresh9) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zpx")
)]
unsafe extern "C" fn nes_zpx(mut nes: *mut nes_t) -> uint16_t {
    return (nes_zp(nes) as ::core::ffi::c_int + (*nes).nes_cpu.X as ::core::ffi::c_int
        & 0xff as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_zpy")
)]
unsafe extern "C" fn nes_zpy(mut nes: *mut nes_t) -> uint16_t {
    return (nes_zp(nes) as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int
        & 0xff as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izx")
)]
unsafe extern "C" fn nes_izx(mut nes: *mut nes_t) -> uint16_t {
    let address: uint8_t = (nes_zp(nes) as uint8_t as ::core::ffi::c_int
        + (*nes).nes_cpu.X as ::core::ffi::c_int) as uint8_t;
    #[cfg(test)]
    if let Some(pointer) = crate::cpu_test_bus::read_zp_pointer(address) {
        return pointer;
    }
    return ((*nes).nes_cpu.cpu_ram[address as usize] as ::core::ffi::c_int
        | ((*nes).nes_cpu.cpu_ram
            [(address as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t as usize]
            as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy")
)]
unsafe extern "C" fn nes_izy(mut nes: *mut nes_t) -> uint16_t {
    let value: uint8_t = nes_zp(nes) as uint8_t;
    let address: uint16_t = ((*nes).nes_cpu.cpu_ram[value as usize] as ::core::ffi::c_int
        | ((*nes).nes_cpu.cpu_ram
            [(value as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t as usize]
            as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    #[cfg(test)]
    let address = crate::cpu_test_bus::read_zp_pointer(value).unwrap_or(address);
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int
            >> 8 as ::core::ffi::c_int
    {
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
    return (address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_izy2")
)]
unsafe extern "C" fn nes_izy2(mut nes: *mut nes_t) -> uint16_t {
    let value: uint8_t = nes_zp(nes) as uint8_t;
    let address: uint16_t = ((*nes).nes_cpu.cpu_ram[value as usize] as ::core::ffi::c_int
        | ((*nes).nes_cpu.cpu_ram
            [(value as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t as usize]
            as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    #[cfg(test)]
    let address = crate::cpu_test_bus::read_zp_pointer(value).unwrap_or(address);
    return (address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ind")
)]
unsafe extern "C" fn nes_ind(mut nes: *mut nes_t) -> uint16_t {
    let address: uint16_t = nes_abs(nes) as uint16_t;
    return (nes_read_cpu(nes, address) as ::core::ffi::c_int
        | (nes_read_cpu(
            nes,
            (address as ::core::ffi::c_int
                & 0xff00 as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int
                | address as ::core::ffi::c_int + 1 as ::core::ffi::c_int
                    & 0xff as ::core::ffi::c_int as uint16_t as ::core::ffi::c_int)
                as uint16_t,
        ) as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ora")
)]
unsafe extern "C" fn nes_ora(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        | nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_and")
)]
unsafe extern "C" fn nes_and(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_eor")
)]
unsafe extern "C" fn nes_eor(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        ^ nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_adc")
)]
unsafe extern "C" fn nes_adc(mut nes: *mut nes_t, address: uint16_t) {
    let src: uint8_t = nes_read_cpu(nes, address) as uint8_t;
    let a: uint8_t = (*nes).nes_cpu.A;
    let result16: uint16_t = (a as ::core::ffi::c_int
        + src as ::core::ffi::c_int
        + ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int & NES_FLAG_C))
        as uint16_t;
    let result8: uint8_t = result16 as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_V | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (result16 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
            as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (!(a as ::core::ffi::c_int ^ src as ::core::ffi::c_int)
            & (a as ::core::ffi::c_int ^ result8 as ::core::ffi::c_int))
            >> 1 as ::core::ffi::c_int
            & NES_FLAG_V) as uint8_t;
    flags = (flags as ::core::ffi::c_int | result8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((result8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
    (*nes).nes_cpu.A = result8;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sbc")
)]
unsafe extern "C" fn nes_sbc(mut nes: *mut nes_t, address: uint16_t) {
    let src: uint8_t = nes_read_cpu(nes, address) as uint8_t;
    let a: uint8_t = (*nes).nes_cpu.A;
    let result16: uint16_t = (a as ::core::ffi::c_int
        - src as ::core::ffi::c_int
        - ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int & NES_FLAG_C == 0)
            as ::core::ffi::c_int) as uint16_t;
    let result8: uint8_t = result16 as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_V | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (result16 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | ((a as ::core::ffi::c_int ^ src as ::core::ffi::c_int)
            & (a as ::core::ffi::c_int ^ result8 as ::core::ffi::c_int))
            >> 1 as ::core::ffi::c_int
            & NES_FLAG_V) as uint8_t;
    flags = (flags as ::core::ffi::c_int | result8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((result8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
    (*nes).nes_cpu.A = result8;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cmp")
)]
unsafe extern "C" fn nes_cmp(mut nes: *mut nes_t, address: uint16_t) {
    let value: uint16_t = ((*nes).nes_cpu.A as uint16_t as ::core::ffi::c_int
        - nes_read_cpu(nes, address) as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    let val8: uint8_t = value as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (value as ::core::ffi::c_int >> 15 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int | val8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((val8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpx")
)]
unsafe extern "C" fn nes_cpx(mut nes: *mut nes_t, address: uint16_t) {
    let value: uint16_t = ((*nes).nes_cpu.X as uint16_t as ::core::ffi::c_int
        - nes_read_cpu(nes, address) as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    let val8: uint8_t = value as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (value as ::core::ffi::c_int >> 15 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int | val8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((val8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpy")
)]
unsafe extern "C" fn nes_cpy(mut nes: *mut nes_t, address: uint16_t) {
    let value: uint16_t = ((*nes).nes_cpu.Y as uint16_t as ::core::ffi::c_int
        - nes_read_cpu(nes, address) as uint16_t as ::core::ffi::c_int)
        as uint16_t;
    let val8: uint8_t = value as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (value as ::core::ffi::c_int >> 15 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int | val8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((val8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rmw_read")
)]
unsafe extern "C" fn nes_rmw_read(mut nes: *mut nes_t, address: uint16_t) -> uint8_t {
    let value: uint8_t = nes_read_cpu(nes, address) as uint8_t;
    nes_write_cpu(nes, address, value);
    return value;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dec")
)]
unsafe extern "C" fn nes_dec(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t =
        (nes_rmw_read(nes, address) as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, address, data);
    let _nz_val: uint8_t = data;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dex")
)]
unsafe extern "C" fn nes_dex(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = (*nes).nes_cpu.X.wrapping_sub(1);
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dey")
)]
unsafe extern "C" fn nes_dey(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.Y = (*nes).nes_cpu.Y.wrapping_sub(1);
    let _nz_val: uint8_t = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_inc")
)]
unsafe extern "C" fn nes_inc(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t =
        (nes_rmw_read(nes, address) as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, address, data);
    let _nz_val: uint8_t = data;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_inx")
)]
unsafe extern "C" fn nes_inx(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = (*nes).nes_cpu.X.wrapping_add(1);
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_iny")
)]
unsafe extern "C" fn nes_iny(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.Y = (*nes).nes_cpu.Y.wrapping_add(1);
    let _nz_val: uint8_t = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_asl")
)]
unsafe extern "C" fn nes_asl(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t = nes_rmw_read(nes, address);
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t as uint8_t);
    data = ((data as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, address, data);
    let _nz_val: uint8_t = data;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_asla")
)]
unsafe extern "C" fn nes_asla(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        ((*nes).nes_cpu.A as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t as uint8_t,
    );
    (*nes).nes_cpu.A =
        (((*nes).nes_cpu.A as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rol")
)]
unsafe extern "C" fn nes_rol(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = nes_rmw_read(nes, address) as uint16_t;
    data = ((data as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint16_t;
    data = (data as ::core::ffi::c_int
        | (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as ::core::ffi::c_int)
        as uint16_t;
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t as uint8_t);
    nes_write_cpu(nes, address, data as uint8_t);
    let _nz_val: uint8_t = data as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rola")
)]
unsafe extern "C" fn nes_rola(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = (*nes).nes_cpu.A as uint16_t;
    data = ((data as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint16_t;
    data = (data as ::core::ffi::c_int
        | (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as ::core::ffi::c_int)
        as uint16_t;
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t as uint8_t);
    (*nes).nes_cpu.A = data as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_lsr")
)]
unsafe extern "C" fn nes_lsr(mut nes: *mut nes_t, address: uint16_t) {
    let mut value: uint8_t = nes_rmw_read(nes, address);
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((value as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t);
    value = (value as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = value;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    nes_write_cpu(nes, address, value);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_lsra")
)]
unsafe extern "C" fn nes_lsra(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        ((*nes).nes_cpu.A as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
    );
    (*nes).nes_cpu.A =
        ((*nes).nes_cpu.A as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ror")
)]
unsafe extern "C" fn nes_ror(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = nes_rmw_read(nes, address) as uint16_t;
    data = (data as ::core::ffi::c_int
        | ((*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t);
    data = (data as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint16_t;
    nes_write_cpu(nes, address, data as uint8_t);
    let _nz_val: uint8_t = data as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rora")
)]
unsafe extern "C" fn nes_rora(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = (*nes).nes_cpu.A as uint16_t;
    data = (data as ::core::ffi::c_int
        | ((*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as uint16_t as ::core::ffi::c_int)
            << 8 as ::core::ffi::c_int) as uint16_t;
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t);
    data = (data as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint16_t;
    (*nes).nes_cpu.A = data as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_lda")
)]
unsafe extern "C" fn nes_lda(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = nes_read_cpu(nes, address);
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sta")
)]
unsafe extern "C" fn nes_sta(mut nes: *mut nes_t, address: uint16_t) {
    nes_write_cpu(nes, address, (*nes).nes_cpu.A);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ldx")
)]
unsafe extern "C" fn nes_ldx(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = nes_read_cpu(nes, address);
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_stx")
)]
unsafe extern "C" fn nes_stx(mut nes: *mut nes_t, address: uint16_t) {
    nes_write_cpu(nes, address, (*nes).nes_cpu.X);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ldy")
)]
unsafe extern "C" fn nes_ldy(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.Y = nes_read_cpu(nes, address);
    let _nz_val: uint8_t = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sty")
)]
unsafe extern "C" fn nes_sty(mut nes: *mut nes_t, address: uint16_t) {
    nes_write_cpu(nes, address, (*nes).nes_cpu.Y);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_tax")
)]
unsafe extern "C" fn nes_tax(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = (*nes).nes_cpu.A;
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_txa")
)]
unsafe extern "C" fn nes_txa(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_tay")
)]
unsafe extern "C" fn nes_tay(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.Y = (*nes).nes_cpu.A;
    let _nz_val: uint8_t = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_tya")
)]
unsafe extern "C" fn nes_tya(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = (*nes).nes_cpu.Y;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_tsx")
)]
unsafe extern "C" fn nes_tsx(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = (*nes).nes_cpu.SP;
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_txs")
)]
unsafe extern "C" fn nes_txs(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.SP = (*nes).nes_cpu.X;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_pla")
)]
unsafe extern "C" fn nes_pla(mut nes: *mut nes_t, address: uint16_t) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.A = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.A = value;
    }
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_pha")
)]
unsafe extern "C" fn nes_pha(mut nes: *mut nes_t, address: uint16_t) {
    let fresh12 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh12, (*nes).nes_cpu.A);
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh12 as isize) = (*nes).nes_cpu.A;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_plp")
)]
unsafe extern "C" fn nes_plp(mut nes: *mut nes_t, address: uint16_t) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.c2rust_unnamed.P = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.c2rust_unnamed.P = value;
    }
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_U as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_B as uint8_t as ::core::ffi::c_int))
        as uint8_t;
    let _ = (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.I() == 0;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_php")
)]
unsafe extern "C" fn nes_php(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_U as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_B as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    let fresh15 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh15, (*nes).nes_cpu.c2rust_unnamed.P);
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh15 as isize) = (*nes).nes_cpu.c2rust_unnamed.P;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_branch")
)]
unsafe extern "C" fn nes_branch(mut nes: *mut nes_t, address: uint16_t) {
    nes_dummy_read(nes);
    let pc_old: uint16_t = (*nes).nes_cpu.PC;
    (*nes).nes_cpu.PC = address;
    (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    if ((*nes).nes_cpu.PC as ::core::ffi::c_int ^ pc_old as ::core::ffi::c_int)
        >> 8 as ::core::ffi::c_int
        != 0
    {
        nes_dummy_read(nes);
        (*nes).nes_cpu.cycles = (*nes).nes_cpu.cycles.wrapping_add(1);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bpl")
)]
unsafe extern "C" fn nes_bpl(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & NES_FLAG_N as uint8_t as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bmi")
)]
unsafe extern "C" fn nes_bmi(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & NES_FLAG_N as uint8_t as ::core::ffi::c_int
        != 0
    {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bvc")
)]
unsafe extern "C" fn nes_bvc(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.V() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bvs")
)]
unsafe extern "C" fn nes_bvs(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.V() != 0 {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bcc")
)]
unsafe extern "C" fn nes_bcc(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bcs")
)]
unsafe extern "C" fn nes_bcs(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() != 0 {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bne")
)]
unsafe extern "C" fn nes_bne(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.Z() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_beq")
)]
unsafe extern "C" fn nes_beq(mut nes: *mut nes_t, address: uint16_t) {
    if (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.Z() != 0 {
        nes_branch(nes, address);
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_brk")
)]
unsafe extern "C" fn nes_brk(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
    let fresh16 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh16,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh16 as isize) =
        ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
    let fresh17 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh17,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh17 as isize) =
        ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_B as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    let fresh18 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh18, (*nes).nes_cpu.c2rust_unnamed.P);
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh18 as isize) = (*nes).nes_cpu.c2rust_unnamed.P;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_I as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as uint16_t);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rti")
)]
unsafe extern "C" fn nes_rti(mut nes: *mut nes_t, address: uint16_t) {
    nes_dummy_read(nes);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    (*nes).nes_cpu.c2rust_unnamed.P = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    if let Some(value) = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP) {
        (*nes).nes_cpu.c2rust_unnamed.P = value;
    }
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_U as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let low_byte: uint8_t = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    let low_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(low_byte);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let high_byte: uint8_t = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    let high_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(high_byte);
    (*nes).nes_cpu.PC = ((high_byte as uint16_t as ::core::ffi::c_int) << 8 as ::core::ffi::c_int
        | low_byte as ::core::ffi::c_int) as uint16_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jsr")
)]
unsafe extern "C" fn nes_jsr(mut nes: *mut nes_t, address: uint16_t) {
    nes_dummy_read(nes);
    let fresh13 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh13,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int - 1 as ::core::ffi::c_int
            >> 8 as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh13 as isize) = ((*nes).nes_cpu.PC as ::core::ffi::c_int
        - 1 as ::core::ffi::c_int
        >> 8 as ::core::ffi::c_int) as uint8_t;
    let fresh14 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh14,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int - 1 as ::core::ffi::c_int
            & 0xff as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh14 as isize) = ((*nes).nes_cpu.PC as ::core::ffi::c_int
        - 1 as ::core::ffi::c_int
        & 0xff as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.PC = address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rts")
)]
unsafe extern "C" fn nes_rts(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let low_byte: uint8_t = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    let low_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(low_byte);
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_add(1);
    let high_byte: uint8_t = *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset((*nes).nes_cpu.SP as isize);
    #[cfg(test)]
    let high_byte = crate::cpu_test_bus::read_stack((*nes).nes_cpu.SP).unwrap_or(high_byte);
    (*nes).nes_cpu.PC = ((high_byte as uint16_t as ::core::ffi::c_int) << 8 as ::core::ffi::c_int
        | low_byte as ::core::ffi::c_int) as uint16_t;
    nes_dummy_read(nes);
    nes_dummy_read(nes);
    (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_jmp")
)]
unsafe extern "C" fn nes_jmp(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.PC = address;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_bit")
)]
unsafe extern "C" fn nes_bit(mut nes: *mut nes_t, address: uint16_t) {
    let value: uint8_t = nes_read_cpu(nes, address) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x3d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | value as ::core::ffi::c_int & 0xc0 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | ((((*nes).nes_cpu.A as ::core::ffi::c_int & value as ::core::ffi::c_int
            == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_clc")
)]
unsafe extern "C" fn nes_clc(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C as uint8_t as ::core::ffi::c_int))
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sec")
)]
unsafe extern "C" fn nes_sec(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_C as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cld")
)]
unsafe extern "C" fn nes_cld(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_D as uint8_t as ::core::ffi::c_int))
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sed")
)]
unsafe extern "C" fn nes_sed(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_D as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cli")
)]
unsafe extern "C" fn nes_cli(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_I as uint8_t as ::core::ffi::c_int))
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sei")
)]
unsafe extern "C" fn nes_sei(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_I as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_clv")
)]
unsafe extern "C" fn nes_clv(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_V as uint8_t as ::core::ffi::c_int))
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nop")
)]
unsafe extern "C" fn nes_nop(mut nes: *mut nes_t, address: uint16_t) {}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_slo")
)]
unsafe extern "C" fn nes_slo(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t = nes_rmw_read(nes, address);
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t as uint8_t);
    data = ((data as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, address, data);
    (*nes).nes_cpu.A =
        ((*nes).nes_cpu.A as ::core::ffi::c_int | data as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rla")
)]
unsafe extern "C" fn nes_rla(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = nes_rmw_read(nes, address) as uint16_t;
    data = ((data as ::core::ffi::c_int) << 1 as ::core::ffi::c_int) as uint16_t;
    data = (data as ::core::ffi::c_int
        | (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as ::core::ffi::c_int)
        as uint16_t;
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t as uint8_t);
    nes_write_cpu(nes, address, data as uint8_t);
    (*nes).nes_cpu.A =
        ((*nes).nes_cpu.A as ::core::ffi::c_int & data as uint8_t as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sre")
)]
unsafe extern "C" fn nes_sre(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t = nes_rmw_read(nes, address);
    (*nes)
        .nes_cpu
        .c2rust_unnamed
        .c2rust_unnamed
        .set_C((data as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t);
    data = (data as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, address, data);
    (*nes).nes_cpu.A =
        ((*nes).nes_cpu.A as ::core::ffi::c_int ^ data as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_rra")
)]
unsafe extern "C" fn nes_rra(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint16_t = nes_rmw_read(nes, address) as uint16_t;
    let old_c: uint8_t =
        ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int & NES_FLAG_C) as uint8_t;
    data = (data as ::core::ffi::c_int
        | (old_c as uint16_t as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
        as uint16_t;
    let cflag: uint8_t = (data as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t;
    data = (data as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint16_t;
    nes_write_cpu(nes, address, data as uint8_t);
    let a: uint8_t = (*nes).nes_cpu.A;
    let src: uint8_t = data as uint8_t;
    let result16: uint16_t = (a as ::core::ffi::c_int
        + src as ::core::ffi::c_int
        + cflag as ::core::ffi::c_int) as uint16_t;
    let result8: uint8_t = result16 as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_V | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (result16 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t
            as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (!(a as ::core::ffi::c_int ^ src as ::core::ffi::c_int)
            & (a as ::core::ffi::c_int ^ result8 as ::core::ffi::c_int))
            >> 1 as ::core::ffi::c_int
            & NES_FLAG_V) as uint8_t;
    flags = (flags as ::core::ffi::c_int | result8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((result8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
    (*nes).nes_cpu.A = result8;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_sax")
)]
unsafe extern "C" fn nes_sax(mut nes: *mut nes_t, address: uint16_t) {
    nes_write_cpu(
        nes,
        address,
        ((*nes).nes_cpu.A as ::core::ffi::c_int & (*nes).nes_cpu.X as ::core::ffi::c_int)
            as uint8_t,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_lax")
)]
unsafe extern "C" fn nes_lax(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.X = nes_read_cpu(nes, address);
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_dcp")
)]
unsafe extern "C" fn nes_dcp(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t = nes_rmw_read(nes, address);
    data = data.wrapping_sub(1);
    nes_write_cpu(nes, address, data);
    let value: uint16_t = ((*nes).nes_cpu.A as uint16_t as ::core::ffi::c_int
        - data as uint16_t as ::core::ffi::c_int) as uint16_t;
    let val8: uint8_t = value as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (value as ::core::ffi::c_int >> 15 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int | val8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((val8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_isc")
)]
unsafe extern "C" fn nes_isc(mut nes: *mut nes_t, address: uint16_t) {
    let mut data: uint8_t = nes_rmw_read(nes, address);
    data = data.wrapping_add(1);
    nes_write_cpu(nes, address, data);
    let a: uint8_t = (*nes).nes_cpu.A;
    let result16: uint16_t = (a as ::core::ffi::c_int
        - data as ::core::ffi::c_int
        - ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int & NES_FLAG_C == 0)
            as ::core::ffi::c_int) as uint16_t;
    let result8: uint8_t = result16 as uint8_t;
    let mut flags: uint8_t = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_C | NES_FLAG_V | NES_FLAG_N | NES_FLAG_Z) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (result16 as ::core::ffi::c_int >> 8 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as ::core::ffi::c_int
            & NES_FLAG_C) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | ((a as ::core::ffi::c_int ^ data as ::core::ffi::c_int)
            & (a as ::core::ffi::c_int ^ result8 as ::core::ffi::c_int))
            >> 1 as ::core::ffi::c_int
            & NES_FLAG_V) as uint8_t;
    flags = (flags as ::core::ffi::c_int | result8 as ::core::ffi::c_int & NES_FLAG_N) as uint8_t;
    flags = (flags as ::core::ffi::c_int
        | (((result8 as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = flags;
    (*nes).nes_cpu.A = result8;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_anc")
)]
unsafe extern "C" fn nes_anc(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        ((*nes).nes_cpu.A as ::core::ffi::c_int >> 7 as ::core::ffi::c_int) as uint8_t as uint8_t,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_alr")
)]
unsafe extern "C" fn nes_alr(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        ((*nes).nes_cpu.A as ::core::ffi::c_int & 0x1 as ::core::ffi::c_int) as uint8_t as uint8_t,
    );
    (*nes).nes_cpu.A =
        ((*nes).nes_cpu.A as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_arr")
)]
unsafe extern "C" fn nes_arr(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.A = ((*nes).nes_cpu.A as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
        | ((*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.C() as ::core::ffi::c_int)
            << 7 as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        ((*nes).nes_cpu.A as ::core::ffi::c_int >> 6 as ::core::ffi::c_int
            & 1 as ::core::ffi::c_int) as uint8_t as uint8_t,
    );
    if ((*nes).nes_cpu.A as ::core::ffi::c_int >> 5 as ::core::ffi::c_int
        ^ (*nes).nes_cpu.A as ::core::ffi::c_int >> 6 as ::core::ffi::c_int)
        & 1 as ::core::ffi::c_int
        != 0
    {
        (*nes)
            .nes_cpu
            .c2rust_unnamed
            .c2rust_unnamed
            .set_V(1 as uint8_t as uint8_t);
    } else {
        (*nes)
            .nes_cpu
            .c2rust_unnamed
            .c2rust_unnamed
            .set_V(0 as uint8_t as uint8_t);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_xaa")
)]
unsafe extern "C" fn nes_xaa(mut nes: *mut nes_t, address: uint16_t) {
    (*nes).nes_cpu.A = (((*nes).nes_cpu.A as ::core::ffi::c_int | 0xff as ::core::ffi::c_int)
        & (*nes).nes_cpu.X as ::core::ffi::c_int
        & nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_axs")
)]
unsafe extern "C" fn nes_axs(mut nes: *mut nes_t, address: uint16_t) {
    let data: uint16_t = (((*nes).nes_cpu.A as ::core::ffi::c_int
        & (*nes).nes_cpu.X as ::core::ffi::c_int)
        - nes_read_cpu(nes, address) as ::core::ffi::c_int) as uint16_t;
    (*nes).nes_cpu.X = data as uint8_t;
    let _nz_val: uint8_t = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.set_C(
        (data as ::core::ffi::c_int >> 15 as ::core::ffi::c_int == 0) as ::core::ffi::c_int
            as uint8_t as uint8_t,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_ahx")
)]
unsafe extern "C" fn nes_ahx(mut nes: *mut nes_t, address: uint16_t) {
    let base_address: uint16_t =
        (address as ::core::ffi::c_int - (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
    let value: uint8_t = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & (*nes).nes_cpu.X as ::core::ffi::c_int
        & (base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int)
        as uint8_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        nes_write_cpu(
            nes,
            (((value as ::core::ffi::c_int) << 8 as ::core::ffi::c_int) as uint16_t
                as ::core::ffi::c_int
                | address as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                as uint16_t,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_shy")
)]
unsafe extern "C" fn nes_shy(mut nes: *mut nes_t, base_address: uint16_t) {
    let address: uint16_t =
        (base_address as ::core::ffi::c_int + (*nes).nes_cpu.X as ::core::ffi::c_int) as uint16_t;
    let value: uint8_t = ((*nes).nes_cpu.Y as ::core::ffi::c_int
        & (base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int)
        as uint8_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        nes_write_cpu(
            nes,
            (((value as ::core::ffi::c_int) << 8 as ::core::ffi::c_int) as uint16_t
                as ::core::ffi::c_int
                | address as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                as uint16_t,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_shx")
)]
unsafe extern "C" fn nes_shx(mut nes: *mut nes_t, base_address: uint16_t) {
    let address: uint16_t =
        (base_address as ::core::ffi::c_int + (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
    let value: uint8_t = ((*nes).nes_cpu.X as ::core::ffi::c_int
        & (base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int)
        as uint8_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        nes_write_cpu(
            nes,
            (((value as ::core::ffi::c_int) << 8 as ::core::ffi::c_int) as uint16_t
                as ::core::ffi::c_int
                | address as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                as uint16_t,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_tas")
)]
unsafe extern "C" fn nes_tas(mut nes: *mut nes_t, address: uint16_t) {
    let base_address: uint16_t =
        (address as ::core::ffi::c_int - (*nes).nes_cpu.Y as ::core::ffi::c_int) as uint16_t;
    (*nes).nes_cpu.SP = ((*nes).nes_cpu.A as ::core::ffi::c_int
        & (*nes).nes_cpu.X as ::core::ffi::c_int) as uint8_t;
    let value: uint8_t = ((*nes).nes_cpu.SP as ::core::ffi::c_int
        & (base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) + 1 as ::core::ffi::c_int)
        as uint8_t;
    if address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
        != base_address as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
    {
        nes_write_cpu(
            nes,
            (((value as ::core::ffi::c_int) << 8 as ::core::ffi::c_int) as uint16_t
                as ::core::ffi::c_int
                | address as ::core::ffi::c_int & 0xff as ::core::ffi::c_int)
                as uint16_t,
            value,
        );
    } else {
        nes_write_cpu(nes, address, value);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_las")
)]
unsafe extern "C" fn nes_las(mut nes: *mut nes_t, address: uint16_t) {
    let mut value: uint8_t = (nes_read_cpu(nes, address) as ::core::ffi::c_int
        & (*nes).nes_cpu.SP as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.SP = value;
    (*nes).nes_cpu.X = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    let _nz_val: uint8_t = (*nes).nes_cpu.A;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & 0x7d as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | _nz_val as ::core::ffi::c_int
            & 0x80 as ::core::ffi::c_int as uint8_t as ::core::ffi::c_int
        | (((_nz_val as ::core::ffi::c_int == 0 as ::core::ffi::c_int) as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int) as uint8_t as ::core::ffi::c_int)
        as uint8_t;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_nmi")
)]
unsafe extern "C" fn nes_nmi(mut nes: *mut nes_t) {
    let fresh4 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh4,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh4 as isize) =
        ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
    let fresh5 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(
        fresh5,
        ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
    );
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh5 as isize) =
        ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_U as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        & !(NES_FLAG_B as uint8_t as ::core::ffi::c_int))
        as uint8_t;
    let fresh6 = (*nes).nes_cpu.SP;
    (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
    #[cfg(test)]
    crate::cpu_test_bus::write_stack(fresh6, (*nes).nes_cpu.c2rust_unnamed.P);
    *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
        .offset(0x100 as ::core::ffi::c_int as isize)
        .offset(fresh6 as isize) = (*nes).nes_cpu.c2rust_unnamed.P;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_I as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_NMI as uint16_t);
    (*nes).nes_cpu.cycles =
        ((*nes).nes_cpu.cycles as ::core::ffi::c_int + 7 as ::core::ffi::c_int) as uint16_t;
    nes_mapper_cpu_tick(nes, 7 as uint16_t);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_irq")
)]
pub unsafe extern "C" fn nes_cpu_irq(mut nes: *mut nes_t) {
    (*nes).nes_cpu.irq_pending = 1 as uint8_t;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_reset")
)]
pub unsafe extern "C" fn nes_cpu_reset(mut nes: *mut nes_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_I as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.SP =
        ((*nes).nes_cpu.SP as ::core::ffi::c_int - 3 as ::core::ffi::c_int) as uint8_t;
    nes_write_cpu(nes, 0x4015 as uint16_t, 0 as uint8_t);
    (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_RESET as uint16_t);
    (*nes).nes_cpu.cycles = 7 as uint16_t;
}

#[cfg(test)]
mod bus_callback_tests {
    use super::{nes_cpu_dma_read, nes_read_cpu_inner, nes_write_cpu};
    use crate::{bus::BusVtable, nes, nes_mapper};
    use core::ffi::c_void;
    use std::vec::Vec;

    struct MockBus {
        prg: Vec<u8>,
        ram: [u8; 8192],
        prg_reads: Vec<u32>,
        ram_reads: Vec<u16>,
        ram_writes: Vec<(u16, u8)>,
    }

    unsafe fn prg_read(data: *mut c_void, offset: u32) -> u8 {
        let bus = &mut *(data as *mut MockBus);
        bus.prg_reads.push(offset);
        bus.prg[offset as usize]
    }

    unsafe fn ram_read(data: *mut c_void, offset: u16) -> u8 {
        let bus = &mut *(data as *mut MockBus);
        bus.ram_reads.push(offset);
        bus.ram[offset as usize]
    }

    unsafe fn ram_write(data: *mut c_void, offset: u16, value: u8) {
        let bus = &mut *(data as *mut MockBus);
        bus.ram_writes.push((offset, value));
        bus.ram[offset as usize] = value;
    }

    unsafe fn chr_read(_data: *mut c_void, _offset: u32) -> u8 {
        panic!("CPU bus test unexpectedly read CHR")
    }

    unsafe fn chr_write(_data: *mut c_void, _offset: u32, _value: u8) {
        panic!("CPU bus test unexpectedly wrote CHR")
    }

    static BUS: BusVtable = BusVtable {
        prg_read,
        ram_read,
        ram_write,
        chr_read,
        chr_write,
    };

    unsafe fn install_bus(nes: *mut nes::nes_t, bus: &mut MockBus) {
        (*nes).bus = crate::bus::BusCallbacks {
            data: bus as *mut MockBus as *mut c_void,
            table: Some(&BUS),
        };
    }

    unsafe fn new_context() -> *mut nes::nes_t {
        let nes = nes::nes_init();
        assert!(!nes.is_null());
        nes
    }

    #[test]
    fn host_prg_banking_and_dma_use_normalized_offsets() {
        let mut bus = MockBus {
            prg: (0..8 * 8192)
                .map(|offset| (offset / 8192 + 0x10) as u8)
                .collect(),
            ram: [0; 8192],
            prg_reads: Vec::new(),
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        };
        let nes = unsafe { new_context() };
        unsafe {
            (*nes).nes_rom.prg_rom_size = 4;
            (*nes).nes_rom.prg_rom = bus.prg.as_mut_ptr();
            install_bus(nes, &mut bus);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 1);
            assert!((*nes).nes_cpu.prg_banks[0].is_null());
            assert_eq!((*nes).prg_offsets[0], 8192);
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x11);

            nes_mapper::nes_load_prgrom_8k(nes, 0, 2);
            assert_eq!((*nes).prg_offsets[0], 16384);
            assert_eq!(nes_read_cpu_inner(nes, 0x8000), 0x12);
            assert_eq!(bus.prg_reads, [8192, 16384]);

            assert_eq!(nes_cpu_dma_read(nes, 0x8005), 0x12);
            assert_eq!(nes_cpu_dma_read(nes, 0x6005), 0);
            assert_eq!(*bus.prg_reads.last().unwrap(), 16389);
            assert_eq!(*bus.ram_reads.last().unwrap(), 5);

            (*nes).nes_cpu.cycles = 0;
            nes_write_cpu(nes, 0x4014, 0x80);
            assert_eq!((*nes).nes_cpu.cycles, 513);
            for index in 0..256 {
                assert_eq!((*nes).nes_ppu.c2rust_unnamed_5.oam_data[index], 0x12);
            }

            for (index, byte) in bus.ram.iter_mut().enumerate() {
                *byte = index as u8;
            }
            nes_write_cpu(nes, 0x4014, 0x60);
            assert_eq!((*nes).nes_cpu.cycles, 1027);
            for index in 0..256 {
                assert_eq!((*nes).nes_ppu.c2rust_unnamed_5.oam_data[index], index as u8);
            }
            assert_eq!(bus.prg_reads.len(), 2 + 1 + 256);
            assert_eq!(bus.ram_reads.len(), 1 + 256);
            nes::nes_deinit(nes);
        }
    }

    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    #[test]
    fn host_sram_callbacks_follow_mmc1_write_protection() {
        use crate::nes_mapper::nes_mapper1::mapper1_register_t;

        let mut bus = MockBus {
            prg: vec![0; 8 * 8192],
            ram: [0x5a; 8192],
            prg_reads: Vec::new(),
            ram_reads: Vec::new(),
            ram_writes: Vec::new(),
        };
        let nes = unsafe { new_context() };
        let mut registers = Box::new(unsafe { core::mem::zeroed::<mapper1_register_t>() });
        registers.prg_bank = 0x10;
        unsafe {
            (*nes).nes_rom.mapper_number = 1;
            (*nes).nes_mapper.mapper_register = &mut *registers as *mut _ as *mut c_void;
            install_bus(nes, &mut bus);

            assert_eq!(nes_read_cpu_inner(nes, 0x6000), 0);
            nes_write_cpu(nes, 0x6000, 0x33);
            assert!(bus.ram_reads.is_empty());
            assert!(bus.ram_writes.is_empty());

            registers.prg_bank = 0;
            assert_eq!(nes_read_cpu_inner(nes, 0x6000), 0x5a);
            nes_write_cpu(nes, 0x6001, 0x33);
            assert_eq!(bus.ram_writes, [(1, 0x33)]);
            assert_eq!(bus.ram[1], 0x33);
            assert_eq!((*nes).nes_rom.sram_dirty, 1);
            (*nes).nes_mapper.mapper_register = core::ptr::null_mut();
            nes::nes_deinit(nes);
        }
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_cpu_init")
)]
pub unsafe extern "C" fn nes_cpu_init(mut nes: *mut nes_t) {
    (*nes).nes_cpu.c2rust_unnamed.P = 0 as uint8_t;
    (*nes).nes_cpu.Y = (*nes).nes_cpu.c2rust_unnamed.P;
    (*nes).nes_cpu.X = (*nes).nes_cpu.Y;
    (*nes).nes_cpu.A = (*nes).nes_cpu.X;
    (*nes).nes_cpu.c2rust_unnamed.P = 0 as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_U as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.c2rust_unnamed.P = ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
        | NES_FLAG_I as uint8_t as ::core::ffi::c_int)
        as uint8_t;
    (*nes).nes_cpu.SP = 0 as uint8_t;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_cpu.nes_opcode")
)]
pub unsafe extern "C" fn nes_opcode(mut nes: *mut nes_t, mut ticks: uint16_t) {
    while ticks as ::core::ffi::c_int > (*nes).nes_cpu.cycles as ::core::ffi::c_int {
        let mut cpu_cycles_before: uint16_t = (*nes).nes_cpu.cycles;
        let mut prev_I: uint8_t = (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.I();
        let fresh0 = (*nes).nes_cpu.PC;
        (*nes).nes_cpu.PC = (*nes).nes_cpu.PC.wrapping_add(1);
        (*nes).nes_cpu.opcode = nes_read_cpu(nes, fresh0);
        (*nes).nes_cpu.write_burst = 0 as uint8_t;
        match (*nes).nes_cpu.opcode as ::core::ffi::c_int {
            0 => {
                nes_brk(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            1 => {
                nes_ora(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            3 => {
                nes_slo(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            4 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            5 => {
                nes_ora(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            6 => {
                nes_asl(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            7 => {
                nes_slo(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            8 => {
                nes_php(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            9 => {
                nes_ora(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            10 => {
                nes_asla(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            11 => {
                nes_anc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            12 => {
                nes_nop(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            13 => {
                nes_ora(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            14 => {
                nes_asl(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            15 => {
                nes_slo(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            16 => {
                nes_bpl(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            17 => {
                nes_ora(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            19 => {
                nes_slo(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            20 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            21 => {
                nes_ora(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            22 => {
                nes_asl(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            23 => {
                nes_slo(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            24 => {
                nes_clc(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            25 => {
                nes_ora(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            26 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            27 => {
                nes_slo(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            28 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            29 => {
                nes_ora(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            30 => {
                nes_asl(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            31 => {
                nes_slo(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            32 => {
                nes_jsr(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            33 => {
                nes_and(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            35 => {
                nes_rla(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            36 => {
                nes_bit(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            37 => {
                nes_and(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            38 => {
                nes_rol(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            39 => {
                nes_rla(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            40 => {
                nes_plp(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            41 => {
                nes_and(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            42 => {
                nes_rola(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            43 => {
                nes_anc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            44 => {
                nes_bit(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            45 => {
                nes_and(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            46 => {
                nes_rol(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            47 => {
                nes_rla(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            48 => {
                nes_bmi(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            49 => {
                nes_and(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            51 => {
                nes_rla(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            52 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            53 => {
                nes_and(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            54 => {
                nes_rol(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            55 => {
                nes_rla(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            56 => {
                nes_sec(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            57 => {
                nes_and(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            58 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            59 => {
                nes_rla(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            60 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            61 => {
                nes_and(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            62 => {
                nes_rol(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            63 => {
                nes_rla(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            64 => {
                nes_rti(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            65 => {
                nes_eor(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            67 => {
                nes_sre(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            68 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            69 => {
                nes_eor(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            70 => {
                nes_lsr(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            71 => {
                nes_sre(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            72 => {
                nes_pha(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            73 => {
                nes_eor(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            74 => {
                nes_lsra(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            75 => {
                nes_alr(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            76 => {
                nes_jmp(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            77 => {
                nes_eor(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            78 => {
                nes_lsr(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            79 => {
                nes_sre(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            80 => {
                nes_bvc(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            81 => {
                nes_eor(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            83 => {
                nes_sre(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            84 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            85 => {
                nes_eor(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            86 => {
                nes_lsr(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            87 => {
                nes_sre(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            88 => {
                nes_cli(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            89 => {
                nes_eor(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            90 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            91 => {
                nes_sre(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            92 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            93 => {
                nes_eor(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            94 => {
                nes_lsr(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            95 => {
                nes_sre(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            96 => {
                nes_rts(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            97 => {
                nes_adc(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            99 => {
                nes_rra(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            100 => {
                nes_nop(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            101 => {
                nes_adc(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            102 => {
                nes_ror(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            103 => {
                nes_rra(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            104 => {
                nes_pla(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            105 => {
                nes_adc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            106 => {
                nes_rora(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            107 => {
                nes_arr(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            108 => {
                nes_jmp(nes, nes_ind(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            109 => {
                nes_adc(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            110 => {
                nes_ror(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            111 => {
                nes_rra(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            112 => {
                nes_bvs(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            113 => {
                nes_adc(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            115 => {
                nes_rra(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            116 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            117 => {
                nes_adc(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            118 => {
                nes_ror(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            119 => {
                nes_rra(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            120 => {
                nes_sei(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            121 => {
                nes_adc(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            122 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            123 => {
                nes_rra(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            124 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            125 => {
                nes_adc(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            126 => {
                nes_ror(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            127 => {
                nes_rra(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            128 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            129 => {
                nes_sta(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            130 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            131 => {
                nes_sax(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            132 => {
                nes_sty(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            133 => {
                nes_sta(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            134 => {
                nes_stx(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            135 => {
                nes_sax(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            136 => {
                nes_dey(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            137 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            138 => {
                nes_txa(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            139 => {
                nes_xaa(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            140 => {
                nes_sty(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            141 => {
                nes_sta(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            142 => {
                nes_stx(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            143 => {
                nes_sax(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            144 => {
                nes_bcc(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            145 => {
                nes_sta(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            147 => {
                nes_ahx(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            148 => {
                nes_sty(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            149 => {
                nes_sta(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            150 => {
                nes_stx(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            151 => {
                nes_sax(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            152 => {
                nes_tya(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            153 => {
                nes_sta(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            154 => {
                nes_txs(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            155 => {
                nes_tas(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            156 => {
                nes_shy(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            157 => {
                nes_sta(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            158 => {
                nes_shx(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            159 => {
                nes_ahx(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            160 => {
                nes_ldy(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            161 => {
                nes_lda(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            162 => {
                nes_ldx(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            163 => {
                nes_lax(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            164 => {
                nes_ldy(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            165 => {
                nes_lda(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            166 => {
                nes_ldx(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            167 => {
                nes_lax(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            168 => {
                nes_tay(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            169 => {
                nes_lda(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            170 => {
                nes_tax(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            171 => {
                nes_lax(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            172 => {
                nes_ldy(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            173 => {
                nes_lda(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            174 => {
                nes_ldx(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            175 => {
                nes_lax(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            176 => {
                nes_bcs(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            177 => {
                nes_lda(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            179 => {
                nes_lax(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            180 => {
                nes_ldy(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            181 => {
                nes_lda(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            182 => {
                nes_ldx(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            183 => {
                nes_lax(nes, nes_zpy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            184 => {
                nes_clv(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            185 => {
                nes_lda(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            186 => {
                nes_tsx(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            187 => {
                nes_las(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            188 => {
                nes_ldy(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            189 => {
                nes_lda(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            190 => {
                nes_ldx(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            191 => {
                nes_lax(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            192 => {
                nes_cpy(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            193 => {
                nes_cmp(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            194 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            195 => {
                nes_dcp(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            196 => {
                nes_cpy(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            197 => {
                nes_cmp(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            198 => {
                nes_dec(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            199 => {
                nes_dcp(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            200 => {
                nes_iny(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            201 => {
                nes_cmp(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            202 => {
                nes_dex(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            203 => {
                nes_axs(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            204 => {
                nes_cpy(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            205 => {
                nes_cmp(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            206 => {
                nes_dec(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            207 => {
                nes_dcp(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            208 => {
                nes_bne(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            209 => {
                nes_cmp(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            211 => {
                nes_dcp(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            212 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            213 => {
                nes_cmp(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            214 => {
                nes_dec(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            215 => {
                nes_dcp(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            216 => {
                nes_cld(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            217 => {
                nes_cmp(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            218 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            219 => {
                nes_dcp(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            220 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            221 => {
                nes_cmp(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            222 => {
                nes_dec(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            223 => {
                nes_dcp(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            224 => {
                nes_cpx(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            225 => {
                nes_sbc(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            226 => {
                nes_nop(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            227 => {
                nes_isc(nes, nes_izx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            228 => {
                nes_cpx(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            229 => {
                nes_sbc(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 3 as ::core::ffi::c_int) as uint16_t;
            }
            230 => {
                nes_inc(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            231 => {
                nes_isc(nes, nes_zp(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            232 => {
                nes_inx(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            233 => {
                nes_sbc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            234 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            235 => {
                nes_sbc(nes, nes_imm(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            236 => {
                nes_cpx(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            237 => {
                nes_sbc(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            238 => {
                nes_inc(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            239 => {
                nes_isc(nes, nes_abs(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            240 => {
                nes_beq(nes, nes_rel(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            241 => {
                nes_sbc(nes, nes_izy(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 5 as ::core::ffi::c_int) as uint16_t;
            }
            243 => {
                nes_isc(nes, nes_izy2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 8 as ::core::ffi::c_int) as uint16_t;
            }
            244 => {
                nes_nop(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            245 => {
                nes_sbc(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            246 => {
                nes_inc(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            247 => {
                nes_isc(nes, nes_zpx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 6 as ::core::ffi::c_int) as uint16_t;
            }
            248 => {
                nes_sed(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            249 => {
                nes_sbc(nes, nes_aby(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            250 => {
                nes_nop(nes, 0 as uint16_t);
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 2 as ::core::ffi::c_int) as uint16_t;
            }
            251 => {
                nes_isc(nes, nes_aby2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            252 => {
                nes_nop(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            253 => {
                nes_sbc(nes, nes_abx(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 4 as ::core::ffi::c_int) as uint16_t;
            }
            254 => {
                nes_inc(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            255 => {
                nes_isc(nes, nes_abx2(nes));
                (*nes).nes_cpu.cycles = ((*nes).nes_cpu.cycles as ::core::ffi::c_int
                    + 7 as ::core::ffi::c_int) as uint16_t;
            }
            2 | 18 | 34 | 50 | 66 | 82 | 98 | 114 | 146 | 178 | 210 | 242 | _ => {}
        }
        if (*nes).nes_cpu.opcode as ::core::ffi::c_int == 0x40 as ::core::ffi::c_int {
            prev_I = (*nes).nes_cpu.c2rust_unnamed.c2rust_unnamed.I();
        }
        nes_mapper_cpu_tick(
            nes,
            ((*nes).nes_cpu.cycles as ::core::ffi::c_int - cpu_cycles_before as ::core::ffi::c_int)
                as uint16_t,
        );
        if (*nes).nes_cpu.irq_nmi != 0 {
            nes_nmi(nes);
            (*nes).nes_cpu.irq_nmi = 0 as uint8_t;
        }
        if (*nes).nes_cpu.irq_nmi_delay as ::core::ffi::c_int != 0 && {
            (*nes).nes_cpu.irq_nmi_delay = (*nes).nes_cpu.irq_nmi_delay.wrapping_sub(1);
            (*nes).nes_cpu.irq_nmi_delay as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        } {
            (*nes).nes_cpu.irq_nmi = 1 as uint8_t;
        }
        if prev_I as ::core::ffi::c_int == 0 as ::core::ffi::c_int
            && ((*nes).nes_cpu.irq_pending as ::core::ffi::c_int != 0
                || nes_apu_irq_pending(nes) as ::core::ffi::c_int != 0)
        {
            let fresh1 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(
                fresh1,
                ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t,
            );
            *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
                .offset(0x100 as ::core::ffi::c_int as isize)
                .offset(fresh1 as isize) =
                ((*nes).nes_cpu.PC as ::core::ffi::c_int >> 8 as ::core::ffi::c_int) as uint8_t;
            let fresh2 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(
                fresh2,
                ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t,
            );
            *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
                .offset(0x100 as ::core::ffi::c_int as isize)
                .offset(fresh2 as isize) =
                ((*nes).nes_cpu.PC as ::core::ffi::c_int & 0xff as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_cpu.c2rust_unnamed.P =
                ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
                    | NES_FLAG_U as uint8_t as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_cpu.c2rust_unnamed.P =
                ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
                    & !(NES_FLAG_B as uint8_t as ::core::ffi::c_int)) as uint8_t;
            let fresh3 = (*nes).nes_cpu.SP;
            (*nes).nes_cpu.SP = (*nes).nes_cpu.SP.wrapping_sub(1);
            #[cfg(test)]
            crate::cpu_test_bus::write_stack(fresh3, (*nes).nes_cpu.c2rust_unnamed.P);
            *(&raw mut (*nes).nes_cpu.cpu_ram as *mut uint8_t)
                .offset(0x100 as ::core::ffi::c_int as isize)
                .offset(fresh3 as isize) = (*nes).nes_cpu.c2rust_unnamed.P;
            (*nes).nes_cpu.c2rust_unnamed.P =
                ((*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int
                    | NES_FLAG_I as uint8_t as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_cpu.PC = nes_readw_cpu(nes, NES_VERCTOR_IRQBRK as uint16_t);
            (*nes).nes_cpu.cycles =
                ((*nes).nes_cpu.cycles as ::core::ffi::c_int + 7 as ::core::ffi::c_int) as uint16_t;
            nes_mapper_cpu_tick(nes, 7 as uint16_t);
        }
    }
    (*nes).nes_cpu.cycles =
        ((*nes).nes_cpu.cycles as ::core::ffi::c_int - ticks as ::core::ffi::c_int) as uint16_t;
}
