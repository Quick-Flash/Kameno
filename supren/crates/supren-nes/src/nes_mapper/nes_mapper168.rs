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
    fn nes_state_write(
        w: *mut nes_state_writer_t,
        data: *const ::core::ffi::c_void,
        len: uint32_t,
    ) -> ::core::ffi::c_int;
    fn nes_state_read(
        r: *mut nes_state_reader_t,
        data: *mut ::core::ffi::c_void,
        len: uint32_t,
    ) -> ::core::ffi::c_int;
    fn nes_mapper_register_alloc(nes: *mut nes_t, size: uint16_t) -> *mut ::core::ffi::c_void;
    fn nes_load_prgrom_16k(nes: *mut nes_t, des: uint8_t, src: uint16_t) -> ::core::ffi::c_int;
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
pub struct mapper168_register {
    pub irq_counter: uint16_t,
    pub chr_ram: *mut uint8_t,
}
pub type mapper168_register_t = mapper168_register;
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
pub const NES_STATE_ERR_IO: ::core::ffi::c_int = -(3 as ::core::ffi::c_int);
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const MAPPER168_CHR_RAM_SIZE: ::core::ffi::c_int = 0x10000 as ::core::ffi::c_int;
pub const MAPPER168_IRQ_RELOAD: ::core::ffi::c_uint = 1024 as ::core::ffi::c_uint;
unsafe extern "C" fn mapper168_update_chr(mut nes: *mut nes_t, mut page: uint8_t) {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    let mut p: uint8_t = 0;
    if r.is_null() || (*r).chr_ram.is_null() {
        return;
    }
    p = (page as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t;
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_uint) < 4 as ::core::ffi::c_uint {
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table[i as usize] = (*r)
            .chr_ram
            .offset((1024 as ::core::ffi::c_uint as uint32_t).wrapping_mul(i as uint32_t) as isize);
        (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table
            [(4 as ::core::ffi::c_int + i as ::core::ffi::c_int) as usize] = (*r)
            .chr_ram
            .offset((4096 as ::core::ffi::c_uint as uint32_t).wrapping_mul(p as uint32_t) as isize)
            .offset((1024 as ::core::ffi::c_uint as uint32_t).wrapping_mul(i as uint32_t) as isize);
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn nes_mapper_init(mut nes: *mut nes_t) {
    let mut r: *mut mapper168_register_t = nes_mapper_register_alloc(
        nes as *mut nes_t,
        ::core::mem::size_of::<mapper168_register_t>() as uint16_t,
    ) as *mut mapper168_register_t;
    if r.is_null() {
        return;
    }
    (*nes).nes_mapper.mapper_register = r as *mut ::core::ffi::c_void;
    (*r).chr_ram = nes_malloc(MAPPER168_CHR_RAM_SIZE) as *mut uint8_t;
    if (*r).chr_ram.is_null() {
        return;
    }
    nes_memset(
        (*r).chr_ram as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        MAPPER168_CHR_RAM_SIZE as size_t,
    );
    (*nes).nes_mapper.mapper_battery = (*r).chr_ram;
    (*nes).nes_mapper.mapper_battery_size = MAPPER168_CHR_RAM_SIZE as uint32_t;
    (*r).irq_counter = MAPPER168_IRQ_RELOAD as uint16_t;
    nes_load_prgrom_16k(nes as *mut nes_t, 0 as uint8_t, 0 as uint16_t);
    nes_load_prgrom_16k(
        nes as *mut nes_t,
        1 as uint8_t,
        ((*nes).nes_rom.prg_rom_size as ::core::ffi::c_uint).wrapping_sub(1 as ::core::ffi::c_uint)
            as uint16_t,
    );
    mapper168_update_chr(nes, 0 as uint8_t);
}
unsafe extern "C" fn nes_mapper_deinit(mut nes: *mut nes_t) {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    if !r.is_null() && !(*r).chr_ram.is_null() {
        nes_free((*r).chr_ram as *mut ::core::ffi::c_void);
        (*r).chr_ram = ::core::ptr::null_mut::<uint8_t>();
    }
    if !(*nes).nes_mapper.mapper_register.is_null() {
        nes_free((*nes).nes_mapper.mapper_register);
        (*nes).nes_mapper.mapper_register = NULL;
    }
}
unsafe extern "C" fn nes_mapper_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    if r.is_null() {
        return;
    }
    match address as ::core::ffi::c_uint & 0xc000 as ::core::ffi::c_uint {
        32768 => {
            nes_load_prgrom_16k(
                nes as *mut nes_t,
                0 as uint8_t,
                ((data as ::core::ffi::c_int >> 6 as ::core::ffi::c_int) as ::core::ffi::c_uint
                    & 0x3 as ::core::ffi::c_uint) as uint16_t,
            );
            mapper168_update_chr(
                nes,
                (data as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t,
            );
        }
        49152 => {
            (*r).irq_counter = MAPPER168_IRQ_RELOAD as uint16_t;
            (*nes).nes_cpu.irq_pending = 0 as uint8_t;
        }
        _ => {}
    };
}
unsafe extern "C" fn nes_mapper_cpu_clock(mut nes: *mut nes_t, mut cycles: uint16_t) {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    if r.is_null() {
        return;
    }
    if (*r).irq_counter as ::core::ffi::c_int <= cycles as ::core::ffi::c_int {
        (*r).irq_counter = MAPPER168_IRQ_RELOAD.wrapping_sub(
            (cycles as ::core::ffi::c_int - (*r).irq_counter as ::core::ffi::c_int)
                as ::core::ffi::c_uint,
        ) as uint16_t;
        nes_cpu_irq(nes as *mut nes_t);
    } else {
        (*r).irq_counter =
            ((*r).irq_counter as ::core::ffi::c_int - cycles as ::core::ffi::c_int) as uint16_t;
    };
}
unsafe extern "C" fn nes_mapper_state_reapply(mut nes: *mut nes_t) {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    mapper168_update_chr(nes, 0 as uint8_t);
}
unsafe extern "C" fn nes_mapper_state_save(
    mut nes: *mut nes_t,
    mut writer: *mut nes_state_writer_t,
) -> ::core::ffi::c_int {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    if r.is_null() || (*r).chr_ram.is_null() {
        return NES_OK;
    }
    if nes_state_write(
        writer,
        (*r).chr_ram as *const ::core::ffi::c_void,
        MAPPER168_CHR_RAM_SIZE as uint32_t,
    ) != NES_OK
    {
        return NES_STATE_ERR_IO;
    }
    return NES_OK;
}
unsafe extern "C" fn nes_mapper_state_load(
    mut nes: *mut nes_t,
    mut reader: *mut nes_state_reader_t,
) -> ::core::ffi::c_int {
    let mut r: *mut mapper168_register_t =
        (*nes).nes_mapper.mapper_register as *mut mapper168_register_t;
    if r.is_null() || (*r).chr_ram.is_null() {
        return NES_OK;
    }
    if nes_state_read(
        reader,
        (*r).chr_ram as *mut ::core::ffi::c_void,
        MAPPER168_CHR_RAM_SIZE as uint32_t,
    ) != NES_OK
    {
        return NES_STATE_ERR_IO;
    }
    return NES_OK;
}
#[no_mangle]
pub unsafe extern "C" fn nes_mapper168_init(mut nes: *mut nes_t) -> ::core::ffi::c_int {
    (*nes).nes_mapper.mapper_init = Some(nes_mapper_init as unsafe extern "C" fn(*mut nes_t) -> ())
        as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_deinit =
        Some(nes_mapper_deinit as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    (*nes).nes_mapper.mapper_write =
        Some(nes_mapper_write as unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t, uint8_t) -> ()>;
    (*nes).nes_mapper.mapper_cpu_clock =
        Some(nes_mapper_cpu_clock as unsafe extern "C" fn(*mut nes_t, uint16_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t, uint16_t) -> ()>;
    (*nes).nes_mapper.mapper_state_save = Some(
        nes_mapper_state_save
            as unsafe extern "C" fn(*mut nes_t, *mut nes_state_writer_t) -> ::core::ffi::c_int,
    )
        as Option<unsafe extern "C" fn(*mut nes_t, *mut nes_state_writer_t) -> ::core::ffi::c_int>;
    (*nes).nes_mapper.mapper_state_load = Some(
        nes_mapper_state_load
            as unsafe extern "C" fn(*mut nes_t, *mut nes_state_reader_t) -> ::core::ffi::c_int,
    )
        as Option<unsafe extern "C" fn(*mut nes_t, *mut nes_state_reader_t) -> ::core::ffi::c_int>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(nes_mapper_state_reapply as unsafe extern "C" fn(*mut nes_t) -> ())
            as Option<unsafe extern "C" fn(*mut nes_t) -> ()>;
    return NES_OK;
}
