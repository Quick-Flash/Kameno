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
    fn nes_apu_expansion_write(nes: *mut nes_t, address: uint16_t, data: uint8_t);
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
pub struct nes_mapper69_t {
    pub reg_select: uint8_t,
    pub prg: [uint8_t; 3],
    pub chr: [uint8_t; 8],
    pub prg6_bank: uint8_t,
    pub prg6_ram_en: uint8_t,
    pub irq_timer_en: uint8_t,
    pub irq_counter_en: uint8_t,
    pub irq_counter: uint16_t,
}
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const SRAM_SIZE: ::core::ffi::c_int = 0x2000 as ::core::ffi::c_int;
pub const NES_APU_EXP_S5B: ::core::ffi::c_int = 2 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
unsafe extern "C" fn mapper69_update_prg(mut nes: *mut nes_t) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    let mut prg_banks: uint16_t =
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_int * 2 as ::core::ffi::c_int) as uint16_t;
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        0 as uint8_t,
        ((*m).prg[0 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_banks as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*m).prg[1 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_banks as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        2 as uint8_t,
        ((*m).prg[2 as ::core::ffi::c_int as usize] as ::core::ffi::c_int
            % prg_banks as ::core::ffi::c_int) as uint16_t,
    );
    nes_load_prgrom_8k(
        nes as *mut nes_t,
        3 as uint8_t,
        (prg_banks as ::core::ffi::c_int - 1 as ::core::ffi::c_int) as uint16_t,
    );
}
unsafe extern "C" fn mapper69_update_chr(mut nes: *mut nes_t) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        return;
    }
    let mut chr_banks: uint16_t =
        ((*nes).nes_rom.chr_rom_size as ::core::ffi::c_int * 8 as ::core::ffi::c_int) as uint16_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 8 as ::core::ffi::c_int {
        nes_load_chrrom_1k(
            nes as *mut nes_t,
            i as uint8_t,
            ((*m).chr[i as usize] as ::core::ffi::c_int % chr_banks as ::core::ffi::c_int)
                as uint16_t,
        );
        i += 1;
    }
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    if (*nes).nes_mapper.mapper_register.is_null() {
        (*nes).nes_mapper.mapper_register = nes_mapper_register_alloc(
            nes as *mut nes_t,
            ::core::mem::size_of::<nes_mapper69_t>() as uint16_t,
        );
        if (*nes).nes_mapper.mapper_register.is_null() {
            return;
        }
    }
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    (*m).reg_select = 0 as uint8_t;
    (*m).prg[0 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    (*m).prg[1 as ::core::ffi::c_int as usize] = 1 as uint8_t;
    (*m).prg[2 as ::core::ffi::c_int as usize] = 2 as uint8_t;
    (*m).prg6_bank = 0 as uint8_t;
    (*m).prg6_ram_en = 0 as uint8_t;
    (*m).irq_timer_en = 0 as uint8_t;
    (*m).irq_counter_en = 0 as uint8_t;
    (*m).irq_counter = 0 as uint16_t;
    let mut i: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while i < 8 as ::core::ffi::c_int {
        (*m).chr[i as usize] = i as uint8_t;
        i += 1;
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
    if (*nes).nes_rom.chr_rom_size as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        nes_load_chrrom_8k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    }
    mapper69_update_prg(nes);
    mapper69_update_chr(nes);
}
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    nes_free((*nes).nes_mapper.mapper_register);
    (*nes).nes_mapper.mapper_register = NULL;
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    nes_apu_expansion_write(nes as *mut nes_t, address, data);
    if (address as ::core::ffi::c_int) < 0xa000 as ::core::ffi::c_int {
        (*m).reg_select = (data as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
        return;
    }
    if address as ::core::ffi::c_int >= 0xc000 as ::core::ffi::c_int {
        return;
    }
    match (*m).reg_select as ::core::ffi::c_int {
        0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 => {
            (*m).chr[(*m).reg_select as usize] = data;
            mapper69_update_chr(nes);
        }
        8 => {
            (*m).prg6_bank = (data as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
            (*m).prg6_ram_en = ((data as ::core::ffi::c_int >> 6 as ::core::ffi::c_uint)
                as ::core::ffi::c_uint
                & 1 as ::core::ffi::c_uint) as uint8_t;
        }
        9 => {
            (*m).prg[0 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
            mapper69_update_prg(nes);
        }
        10 => {
            (*m).prg[1 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
            mapper69_update_prg(nes);
        }
        11 => {
            (*m).prg[2 as ::core::ffi::c_int as usize] =
                (data as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
            mapper69_update_prg(nes);
        }
        12 => match data as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int {
            0 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_VERTICAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN0);
            }
            3 => {
                nes_ppu_screen_mirrors(nes as *mut nes_t, NES_MIRROR_ONE_SCREEN1);
            }
            _ => {}
        },
        13 => {
            (*m).irq_timer_en = (data as ::core::ffi::c_int >> 7 as ::core::ffi::c_int
                & 1 as ::core::ffi::c_int) as uint8_t;
            (*m).irq_counter_en = (data as ::core::ffi::c_int & 1 as ::core::ffi::c_int) as uint8_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
        }
        14 => {
            (*m).irq_counter = ((*m).irq_counter as ::core::ffi::c_int
                & 0xff00 as ::core::ffi::c_int
                | data as ::core::ffi::c_int) as uint16_t;
        }
        15 => {
            (*m).irq_counter = ((*m).irq_counter as ::core::ffi::c_int & 0xff as ::core::ffi::c_int
                | (data as uint16_t as ::core::ffi::c_int) << 8 as ::core::ffi::c_int)
                as uint16_t;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_read_sram(mut nes: *mut nes_t, mut address: uint16_t) -> uint8_t {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*m).prg6_ram_en != 0 {
        if !(*nes).nes_rom.sram.is_null() {
            return *(*nes)
                .nes_rom
                .sram
                .offset((address as ::core::ffi::c_uint & 0x1fff as ::core::ffi::c_uint) as isize);
        }
        return 0xff as uint8_t;
    }
    if !(*nes).nes_rom.prg_rom.is_null() {
        let mut prg_8k_count: uint32_t =
            ((*nes).nes_rom.prg_rom_size as uint32_t).wrapping_mul(2 as uint32_t);
        let mut bank: uint32_t = ((*m).prg6_bank as uint32_t).wrapping_rem(prg_8k_count);
        return *(*nes).nes_rom.prg_rom.offset(
            bank.wrapping_mul(8192 as uint32_t)
                .wrapping_add(address as uint32_t & 0x1fff as uint32_t) as isize,
        );
    }
    return 0xff as uint8_t;
}
unsafe extern "C" fn nes_mapper_cpu_clock(mut nes: *mut nes_t, mut cycles: uint16_t) {
    let mut m: *mut nes_mapper69_t = (*nes).nes_mapper.mapper_register as *mut nes_mapper69_t;
    if (*m).irq_timer_en == 0 {
        return;
    }
    let mut prev: uint16_t = (*m).irq_counter;
    (*m).irq_counter =
        ((*m).irq_counter as ::core::ffi::c_int - cycles as ::core::ffi::c_int) as uint16_t;
    if (*m).irq_counter_en as ::core::ffi::c_int != 0
        && (*m).irq_counter as ::core::ffi::c_int > prev as ::core::ffi::c_int
    {
        nes_cpu_irq(nes as *mut nes_t);
    }
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper69_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_read_sram =
        Some(nes_mapper_read_sram as unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t)
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> uint8_t>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe extern "C" fn(*mut nes_t, uint16_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>;
    (*nes).nes_mapper.mapper_audio = NES_APU_EXP_S5B as uint8_t;
    return NES_OK;
}
