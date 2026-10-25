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
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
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
pub struct nes_mapper19_t {
    pub prg: [uint8_t; 3],
    pub chr: [uint8_t; 8],
    pub nta: [uint8_t; 4],
    pub chr_ram_enable: uint8_t,
    pub sound_addr: uint8_t,
    pub iram: [uint8_t; 128],
    pub irq_enable: uint8_t,
    pub irq_counter: uint16_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_APU_EXP_N163: ::core::ffi::c_int = 3 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe extern "C" fn mapper19_update_prg(mut nes: *mut nes_t) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut prg_count: uint8_t =
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint8_t;
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        0 as uint8_t,
        ((*m).prg[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_count as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*m).prg[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_count as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        2 as uint8_t,
        ((*m).prg[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_count as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        3 as uint8_t,
        (prg_count as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
    );
}
unsafe extern "C" fn mapper19_load_chr_bank(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut bank: uint8_t,
) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut chr_count: uint16_t = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint)
        .wrapping_mul(8 as ::core::ffi::c_uint) as uint16_t;
    if bank as ::core::ffi::c_uint >= 0xe0 as ::core::ffi::c_uint
        && ((*m).chr_ram_enable as ::core::ffi::c_int
            >> (slot as ::core::ffi::c_int >> 2 as ::core::ffi::c_int))
            as ::core::ffi::c_uint
            & 0x1 as ::core::ffi::c_uint
            == 0 as ::core::ffi::c_uint
        && (chr_count as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
            || bank as uint16_t as ::core::ffi::c_int >= chr_count as ::core::ffi::c_int)
    {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[slot as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                .offset((bank as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint) as isize)
                as *mut uint8_t;
    } else if chr_count as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            slot,
            (bank as ::core::ffi::c_int % chr_count as ::core::ffi::c_int) as uint16_t,
        );
    }
}
unsafe extern "C" fn mapper19_update_chr(mut nes: *mut nes_t) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 8 as ::core::ffi::c_int {
        mapper19_load_chr_bank(nes, i, (*m).chr[i as usize]);
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn mapper19_load_nt_bank(
    mut nes: *mut nes_t,
    mut slot: uint8_t,
    mut bank: uint8_t,
) {
    if bank as ::core::ffi::c_uint >= 0xe0 as ::core::ffi::c_uint
        || (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int
    {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize] =
            &raw mut *(&raw mut (*nes).nes_ppu.ppu_vram as *mut [uint8_t; 1024])
                .offset((bank as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint) as isize)
                as *mut uint8_t;
    } else {
        let mut chr_count: uint16_t = ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_uint)
            .wrapping_mul(8 as ::core::ffi::c_uint)
            as uint16_t;
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize] = (*nes)
            .nes_rom
            .chr_rom
            .offset((1024 as ::core::ffi::c_uint as uint32_t).wrapping_mul(
                (bank as ::core::ffi::c_int % chr_count as ::core::ffi::c_int) as uint32_t,
            ) as isize);
    }
    (*nes)
        .nes_ppu
        .c2rust_unnamed_7
        .c2rust_unnamed
        .name_table_mirrors[slot as usize] =
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.name_table[slot as usize];
}
unsafe extern "C" fn mapper19_update_nt(mut nes: *mut nes_t) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_int) < 4 as ::core::ffi::c_int {
        mapper19_load_nt_bank(nes, i, (*m).nta[i as usize]);
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<nes_mapper19_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    nes_memset(
        m as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_mapper19_t>() as size_t,
    );
    (*m).prg[0 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    (*m).prg[1 as ::core::ffi::c_int as usize] = 1 as uint8_t;
    (*m).prg[2 as ::core::ffi::c_int as usize] = 2 as uint8_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 8 as ::core::ffi::c_int {
        (*m).chr[i as usize] = i as uint8_t;
        i += 1;
    }
    if (*nes).nes_rom.mirroring_type != 0 {
        (*m).nta[0 as ::core::ffi::c_int as usize] = 0xe0 as uint8_t;
        (*m).nta[1 as ::core::ffi::c_int as usize] = 0xe1 as uint8_t;
        (*m).nta[2 as ::core::ffi::c_int as usize] = 0xe0 as uint8_t;
        (*m).nta[3 as ::core::ffi::c_int as usize] = 0xe1 as uint8_t;
    } else {
        (*m).nta[0 as ::core::ffi::c_int as usize] = 0xe0 as uint8_t;
        (*m).nta[1 as ::core::ffi::c_int as usize] = 0xe0 as uint8_t;
        (*m).nta[2 as ::core::ffi::c_int as usize] = 0xe1 as uint8_t;
        (*m).nta[3 as ::core::ffi::c_int as usize] = 0xe1 as uint8_t;
    }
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
    mapper19_update_prg(nes);
    mapper19_update_chr(nes);
    mapper19_update_nt(nes);
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    let mut reg: uint16_t =
        (address as ::core::ffi::c_uint & 0xf800 as ::core::ffi::c_uint) as uint16_t;
    nes_apu_expansion_write(nes as *mut nes_t, address, data);
    if reg as ::core::ffi::c_uint >= 0x8000 as ::core::ffi::c_uint
        && reg as ::core::ffi::c_uint <= 0xb800 as ::core::ffi::c_uint
    {
        let mut slot: uint8_t = ((reg as ::core::ffi::c_uint)
            .wrapping_sub(0x8000 as ::core::ffi::c_uint)
            >> 11 as ::core::ffi::c_int) as uint8_t;
        (*m).chr[slot as usize] = data;
        mapper19_load_chr_bank(nes, slot, data);
        return;
    }
    match reg as ::core::ffi::c_int {
        49152 | 51200 | 53248 | 55296 => {
            let mut slot_0: uint8_t = ((reg as ::core::ffi::c_uint)
                .wrapping_sub(0xc000 as ::core::ffi::c_uint)
                >> 11 as ::core::ffi::c_int) as uint8_t;
            (*m).nta[slot_0 as usize] = data;
            mapper19_load_nt_bank(nes, slot_0, data);
        }
        57344 => {
            (*m).prg[0 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
            mapper19_update_prg(nes);
        }
        59392 => {
            (*m).prg[1 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
            (*m).chr_ram_enable =
                (data as ::core::ffi::c_int >> 6 as ::core::ffi::c_int) as uint8_t;
            mapper19_update_prg(nes);
            mapper19_update_chr(nes);
        }
        61440 => {
            (*m).prg[2 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
            mapper19_update_prg(nes);
        }
        63488 => {
            (*m).sound_addr = data;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_apu(mut nes: *mut nes_t, mut address: uint16_t, mut data: uint8_t) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    nes_apu_expansion_write(nes as *mut nes_t, address, data);
    match address as ::core::ffi::c_uint & 0xf800 as ::core::ffi::c_uint {
        18432 => {
            (*m).iram
                [((*m).sound_addr as ::core::ffi::c_uint & 0x7f as ::core::ffi::c_uint) as usize] =
                data;
            if (*m).sound_addr as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint != 0 {
                (*m).sound_addr = ((*m).sound_addr as ::core::ffi::c_uint
                    & 0x80 as ::core::ffi::c_uint
                    | ((*m).sound_addr as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint)
                        & 0x7f as ::core::ffi::c_uint) as uint8_t;
            }
        }
        20480 => {
            (*m).irq_counter = ((*m).irq_counter as ::core::ffi::c_uint
                & 0x7f00 as ::core::ffi::c_uint
                | data as ::core::ffi::c_uint) as uint16_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
        }
        22528 => {
            (*m).irq_counter = ((*m).irq_counter as ::core::ffi::c_uint
                & 0xff as ::core::ffi::c_uint
                | (((data as ::core::ffi::c_uint & 0x7f as ::core::ffi::c_uint) as uint16_t
                    as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as ::core::ffi::c_uint)
                as uint16_t;
            (*m).irq_enable =
                (data as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint) as uint8_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_read_apu(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    match address as ::core::ffi::c_uint & 0xf800 as ::core::ffi::c_uint {
        18432 => {
            let mut data: uint8_t = (*m).iram
                [((*m).sound_addr as ::core::ffi::c_uint & 0x7f as ::core::ffi::c_uint) as usize];
            if (*m).sound_addr as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint != 0 {
                (*m).sound_addr = ((*m).sound_addr as ::core::ffi::c_uint
                    & 0x80 as ::core::ffi::c_uint
                    | ((*m).sound_addr as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint)
                        & 0x7f as ::core::ffi::c_uint) as uint8_t;
            }
            return data;
        }
        20480 => return (*m).irq_counter as uint8_t,
        22528 => {
            return ((*m).irq_counter as ::core::ffi::c_int >> 8 as ::core::ffi::c_int
                | (*m).irq_enable as ::core::ffi::c_int) as uint8_t;
        }
        _ => return 0 as uint8_t,
    };
}
unsafe extern "C" fn nes_mapper_cpu_clock(mut nes: *mut nes_t, mut cycles: uint16_t) {
    let mut m: *mut nes_mapper19_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper19_t;
    if (*m).irq_enable == 0 {
        return;
    }
    if (0x7fff as ::core::ffi::c_uint)
        .wrapping_sub((*m).irq_counter as ::core::ffi::c_uint & 0x7fff as ::core::ffi::c_uint)
        as uint16_t as ::core::ffi::c_int
        <= cycles as ::core::ffi::c_int
    {
        (*m).irq_counter = 0x7fff as uint16_t;
        (*m).irq_enable = 0 as uint8_t;
        nes_cpu_irq(nes as *mut nes_t);
    } else {
        (*m).irq_counter = (((*m).irq_counter as ::core::ffi::c_int + cycles as ::core::ffi::c_int)
            as ::core::ffi::c_uint
            & 0x7fff as ::core::ffi::c_uint) as uint16_t;
    };
}
unsafe extern "C" fn mapper19_state_reapply(mut nes: *mut nes_t) {
    mapper19_update_prg(nes);
    mapper19_update_chr(nes);
    mapper19_update_nt(nes);
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper19_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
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
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe extern "C" fn(*mut nes_t, uint16_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper19_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_N163 as uint8_t;
    return NES_OK;
}
