/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern "C" {
    fn nes_memset(
        str: *mut ::core::ffi::c_void,
        c: ::core::ffi::c_int,
        n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn nes_cpu_dma_read(nes: *mut nes_t, address: uint16_t) -> uint8_t;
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
pub const NES_APU_SAMPLE_RATE: ::core::ffi::c_int = 44100 as ::core::ffi::c_int;
pub const VRC7_CHANNELS: ::core::ffi::c_int = 6 as ::core::ffi::c_int;
pub const NES_APU_EXP_NONE: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const NES_APU_EXP_VRC6: ::core::ffi::c_int = 1;
pub const NES_APU_EXP_S5B: ::core::ffi::c_int = 2;
pub const NES_APU_EXP_N163: ::core::ffi::c_int = 3;
pub const NES_APU_EXP_MMC5: ::core::ffi::c_int = 4;
pub const NES_APU_EXP_VRC7: ::core::ffi::c_int = 5;
static mut length_counter_table: [uint8_t; 32] = [
    0xa as ::core::ffi::c_int as uint8_t,
    0xfe as ::core::ffi::c_int as uint8_t,
    0x14 as ::core::ffi::c_int as uint8_t,
    0x2 as ::core::ffi::c_int as uint8_t,
    0x28 as ::core::ffi::c_int as uint8_t,
    0x4 as ::core::ffi::c_int as uint8_t,
    0x50 as ::core::ffi::c_int as uint8_t,
    0x6 as ::core::ffi::c_int as uint8_t,
    0xa0 as ::core::ffi::c_int as uint8_t,
    0x8 as ::core::ffi::c_int as uint8_t,
    0x3c as ::core::ffi::c_int as uint8_t,
    0xa as ::core::ffi::c_int as uint8_t,
    0xe as ::core::ffi::c_int as uint8_t,
    0xc as ::core::ffi::c_int as uint8_t,
    0x1a as ::core::ffi::c_int as uint8_t,
    0xe as ::core::ffi::c_int as uint8_t,
    0xc as ::core::ffi::c_int as uint8_t,
    0x10 as ::core::ffi::c_int as uint8_t,
    0x18 as ::core::ffi::c_int as uint8_t,
    0x12 as ::core::ffi::c_int as uint8_t,
    0x30 as ::core::ffi::c_int as uint8_t,
    0x14 as ::core::ffi::c_int as uint8_t,
    0x60 as ::core::ffi::c_int as uint8_t,
    0x16 as ::core::ffi::c_int as uint8_t,
    0xc0 as ::core::ffi::c_int as uint8_t,
    0x18 as ::core::ffi::c_int as uint8_t,
    0x48 as ::core::ffi::c_int as uint8_t,
    0x1a as ::core::ffi::c_int as uint8_t,
    0x10 as ::core::ffi::c_int as uint8_t,
    0x1c as ::core::ffi::c_int as uint8_t,
    0x20 as ::core::ffi::c_int as uint8_t,
    0x1e as ::core::ffi::c_int as uint8_t,
];
static mut apu_pulse_wave: [[uint8_t; 8]; 4] = [
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
];
static mut apu_triangle_wave: [uint8_t; 32] = [
    15 as ::core::ffi::c_int as uint8_t,
    14 as ::core::ffi::c_int as uint8_t,
    13 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    11 as ::core::ffi::c_int as uint8_t,
    10 as ::core::ffi::c_int as uint8_t,
    9 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    7 as ::core::ffi::c_int as uint8_t,
    6 as ::core::ffi::c_int as uint8_t,
    5 as ::core::ffi::c_int as uint8_t,
    4 as ::core::ffi::c_int as uint8_t,
    3 as ::core::ffi::c_int as uint8_t,
    2 as ::core::ffi::c_int as uint8_t,
    1 as ::core::ffi::c_int as uint8_t,
    0 as ::core::ffi::c_int as uint8_t,
    0 as ::core::ffi::c_int as uint8_t,
    1 as ::core::ffi::c_int as uint8_t,
    2 as ::core::ffi::c_int as uint8_t,
    3 as ::core::ffi::c_int as uint8_t,
    4 as ::core::ffi::c_int as uint8_t,
    5 as ::core::ffi::c_int as uint8_t,
    6 as ::core::ffi::c_int as uint8_t,
    7 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    9 as ::core::ffi::c_int as uint8_t,
    10 as ::core::ffi::c_int as uint8_t,
    11 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    13 as ::core::ffi::c_int as uint8_t,
    14 as ::core::ffi::c_int as uint8_t,
    15 as ::core::ffi::c_int as uint8_t,
];
static mut noise_period_table: [uint16_t; 16] = [
    4 as ::core::ffi::c_int as uint16_t,
    8 as ::core::ffi::c_int as uint16_t,
    16 as ::core::ffi::c_int as uint16_t,
    32 as ::core::ffi::c_int as uint16_t,
    64 as ::core::ffi::c_int as uint16_t,
    96 as ::core::ffi::c_int as uint16_t,
    128 as ::core::ffi::c_int as uint16_t,
    160 as ::core::ffi::c_int as uint16_t,
    202 as ::core::ffi::c_int as uint16_t,
    254 as ::core::ffi::c_int as uint16_t,
    380 as ::core::ffi::c_int as uint16_t,
    508 as ::core::ffi::c_int as uint16_t,
    762 as ::core::ffi::c_int as uint16_t,
    1016 as ::core::ffi::c_int as uint16_t,
    2034 as ::core::ffi::c_int as uint16_t,
    4068 as ::core::ffi::c_int as uint16_t,
];
const NOISE_PERIOD_PAL: [u16; 16] = [
    4, 8, 14, 30, 60, 88, 118, 148, 188, 236, 354, 472, 708, 944, 1890, 3778,
];

#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_update_irq_line")
)]
unsafe extern "C" fn nes_apu_update_irq_line(mut nes: *mut nes_t) {
    (*nes).nes_apu.irq_line = (if (*nes)
        .nes_apu
        .c2rust_unnamed
        .c2rust_unnamed
        .frame_interrupt() as ::core::ffi::c_int
        != 0
        || (*nes).nes_apu.dmc.irq_flag as ::core::ffi::c_int != 0
    {
        1 as ::core::ffi::c_uint
    } else {
        0 as ::core::ffi::c_uint
    }) as uint8_t;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_irq_pending")
)]
pub unsafe extern "C" fn nes_apu_irq_pending(mut nes: *const nes_t) -> uint8_t {
    return (*nes).nes_apu.irq_line;
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_pulse_sweep")
)]
unsafe extern "C" fn nes_apu_pulse_sweep(mut pulse: *mut pulse_t, mut period_one: uint8_t) {
    if (*pulse).sweep_divider as ::core::ffi::c_int == 0 as ::core::ffi::c_int
        && (*pulse).c2rust_unnamed_0.c2rust_unnamed.enabled() as ::core::ffi::c_int != 0
        && (*pulse).c2rust_unnamed_0.c2rust_unnamed.shift() as ::core::ffi::c_int != 0
    {
        if (*pulse).cur_period as ::core::ffi::c_int >= 8 as ::core::ffi::c_int
            && (*pulse).cur_period as ::core::ffi::c_int <= 0x7ff as ::core::ffi::c_int
        {
            if (*pulse).c2rust_unnamed_0.c2rust_unnamed.negate() != 0 {
                (*pulse).cur_period = ((*pulse).cur_period as ::core::ffi::c_int
                    - ((*pulse).cur_period as ::core::ffi::c_int
                        >> (*pulse).c2rust_unnamed_0.c2rust_unnamed.shift() as ::core::ffi::c_int)
                    - period_one as ::core::ffi::c_int)
                    as uint16_t;
            } else {
                (*pulse).cur_period = ((*pulse).cur_period as ::core::ffi::c_int
                    + ((*pulse).cur_period as ::core::ffi::c_int
                        >> (*pulse).c2rust_unnamed_0.c2rust_unnamed.shift() as ::core::ffi::c_int))
                    as uint16_t;
            }
        }
    }
    if (*pulse).sweep_reload as ::core::ffi::c_int != 0
        || (*pulse).sweep_divider as ::core::ffi::c_int == 0 as ::core::ffi::c_int
    {
        (*pulse).sweep_reload = 0 as uint8_t;
        (*pulse).sweep_divider = (*pulse).c2rust_unnamed_0.c2rust_unnamed.period();
    } else {
        (*pulse).sweep_divider = (*pulse).sweep_divider.wrapping_sub(1);
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_length_counter_and_sweep")
)]
unsafe extern "C" fn nes_apu_length_counter_and_sweep(mut nes: *mut nes_t) {
    if (*nes)
        .nes_apu
        .pulse1
        .c2rust_unnamed
        .c2rust_unnamed
        .len_counter_halt()
        == 0
        && (*nes).nes_apu.pulse1.length_counter as ::core::ffi::c_int != 0
    {
        (*nes).nes_apu.pulse1.length_counter = (*nes).nes_apu.pulse1.length_counter.wrapping_sub(1);
    }
    if (*nes)
        .nes_apu
        .pulse2
        .c2rust_unnamed
        .c2rust_unnamed
        .len_counter_halt()
        == 0
        && (*nes).nes_apu.pulse2.length_counter as ::core::ffi::c_int != 0
    {
        (*nes).nes_apu.pulse2.length_counter = (*nes).nes_apu.pulse2.length_counter.wrapping_sub(1);
    }
    if (*nes)
        .nes_apu
        .triangle
        .c2rust_unnamed
        .c2rust_unnamed
        .len_counter_halt()
        == 0
        && (*nes).nes_apu.triangle.length_counter as ::core::ffi::c_int != 0
    {
        (*nes).nes_apu.triangle.length_counter =
            (*nes).nes_apu.triangle.length_counter.wrapping_sub(1);
    }
    if (*nes)
        .nes_apu
        .noise
        .c2rust_unnamed
        .c2rust_unnamed
        .len_counter_halt()
        == 0
        && (*nes).nes_apu.noise.length_counter as ::core::ffi::c_int != 0
    {
        (*nes).nes_apu.noise.length_counter = (*nes).nes_apu.noise.length_counter.wrapping_sub(1);
    }
    nes_apu_pulse_sweep(&raw mut (*nes).nes_apu.pulse1, 1 as uint8_t);
    nes_apu_pulse_sweep(&raw mut (*nes).nes_apu.pulse2, 0 as uint8_t);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_pulse_envelopes")
)]
unsafe extern "C" fn nes_apu_pulse_envelopes(mut pulse: *mut pulse_t) {
    if (*pulse).envelope_restart != 0 {
        (*pulse).envelope_restart = 0 as uint8_t;
        (*pulse).envelope_divider = (*pulse).c2rust_unnamed.c2rust_unnamed.envelope_lowers();
        (*pulse).envelope_volume = 15 as uint8_t;
    } else if (*pulse).envelope_divider != 0 {
        (*pulse).envelope_divider = (*pulse).envelope_divider.wrapping_sub(1);
    } else {
        (*pulse).envelope_divider = (*pulse).c2rust_unnamed.c2rust_unnamed.envelope_lowers();
        if (*pulse).envelope_volume != 0 {
            (*pulse).envelope_volume = (*pulse).envelope_volume.wrapping_sub(1);
        } else if (*pulse).c2rust_unnamed.c2rust_unnamed.len_counter_halt() != 0 {
            (*pulse).envelope_volume = 15 as uint8_t;
        }
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_noise_envelopes")
)]
unsafe extern "C" fn nes_apu_noise_envelopes(mut noise: *mut noise_t) {
    if (*noise).envelope_restart != 0 {
        (*noise).envelope_restart = 0 as uint8_t;
        (*noise).envelope_divider = (*noise).c2rust_unnamed.c2rust_unnamed.volume_envelope();
        (*noise).envelope_volume = 15 as uint8_t;
    } else if (*noise).envelope_divider != 0 {
        (*noise).envelope_divider = (*noise).envelope_divider.wrapping_sub(1);
    } else {
        (*noise).envelope_divider = (*noise).c2rust_unnamed.c2rust_unnamed.volume_envelope();
        if (*noise).envelope_volume != 0 {
            (*noise).envelope_volume = (*noise).envelope_volume.wrapping_sub(1);
        } else if (*noise).c2rust_unnamed.c2rust_unnamed.len_counter_halt() != 0 {
            (*noise).envelope_volume = 15 as uint8_t;
        }
    };
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_triangle_linear_counter")
)]
unsafe extern "C" fn nes_apu_triangle_linear_counter(mut triangle: *mut triangle_t) {
    if (*triangle).linear_restart != 0 {
        (*triangle).linear_counter = (*triangle)
            .c2rust_unnamed
            .c2rust_unnamed
            .linear_counter_load();
    } else if (*triangle).linear_counter != 0 {
        (*triangle).linear_counter = (*triangle).linear_counter.wrapping_sub(1);
    }
    if (*triangle).c2rust_unnamed.c2rust_unnamed.len_counter_halt() == 0 {
        (*triangle).linear_restart = 0 as uint8_t;
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_envelopes_and_linear_counter")
)]
unsafe extern "C" fn nes_apu_envelopes_and_linear_counter(mut nes: *mut nes_t) {
    nes_apu_pulse_envelopes(&raw mut (*nes).nes_apu.pulse1);
    nes_apu_pulse_envelopes(&raw mut (*nes).nes_apu.pulse2);
    nes_apu_triangle_linear_counter(&raw mut (*nes).nes_apu.triangle);
    nes_apu_noise_envelopes(&raw mut (*nes).nes_apu.noise);
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_play")
)]
unsafe extern "C" fn nes_apu_play(mut nes: *mut nes_t) {
    let mut apu: *mut nes_apu_t = &raw mut (*nes).nes_apu;
    let seg: uint16_t = ((*apu).clock_count & 3 as uint64_t) as uint16_t;
    let sample_start: uint16_t = (seg as ::core::ffi::c_int
        * (*nes).timing.samples_per_frame as ::core::ffi::c_int
        / 4 as ::core::ffi::c_int) as uint16_t;
    let sample_end: uint16_t = ((seg as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
        * (*nes).timing.samples_per_frame as ::core::ffi::c_int
        / 4 as ::core::ffi::c_int) as uint16_t;
    let mut p1: *mut pulse_t = &raw mut (*apu).pulse1;
    let p1_active: uint8_t =
        ((*apu).c2rust_unnamed.c2rust_unnamed.status_pulse1() as ::core::ffi::c_int != 0
            && (*p1).length_counter as ::core::ffi::c_int > 0 as ::core::ffi::c_int
            && (*p1).cur_period as ::core::ffi::c_int >= 8 as ::core::ffi::c_int
            && ((*p1).cur_period as ::core::ffi::c_int) < 0x800 as ::core::ffi::c_int)
            as ::core::ffi::c_int as uint8_t;
    let p1_vol: uint8_t = (if p1_active as ::core::ffi::c_int != 0 {
        if (*p1).c2rust_unnamed.c2rust_unnamed.constant_volume() as ::core::ffi::c_int != 0 {
            (*p1).c2rust_unnamed.c2rust_unnamed.envelope_lowers() as ::core::ffi::c_int
        } else {
            (*p1).envelope_volume as ::core::ffi::c_int
        }
    } else {
        0 as ::core::ffi::c_int
    }) as uint8_t;
    let p1_inc: uint32_t = if (*p1).cur_period as ::core::ffi::c_int >= 8 as ::core::ffi::c_int {
        ((*nes).timing.cpu_clock as uint64_t)
            .wrapping_mul(65536 as uint64_t)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as uint64_t)
                    .wrapping_mul(16 as uint64_t)
                    .wrapping_mul(
                        ((*p1).cur_period as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                            as uint64_t,
                    ),
            ) as uint32_t
    } else {
        0 as uint32_t
    };
    let mut p1_duty: *const uint8_t = &raw const *(&raw const apu_pulse_wave as *const [uint8_t; 8])
        .offset((*p1).c2rust_unnamed.c2rust_unnamed.duty() as isize)
        as *const uint8_t;
    let mut p2: *mut pulse_t = &raw mut (*apu).pulse2;
    let p2_active: uint8_t =
        ((*apu).c2rust_unnamed.c2rust_unnamed.status_pulse2() as ::core::ffi::c_int != 0
            && (*p2).length_counter as ::core::ffi::c_int > 0 as ::core::ffi::c_int
            && (*p2).cur_period as ::core::ffi::c_int >= 8 as ::core::ffi::c_int
            && ((*p2).cur_period as ::core::ffi::c_int) < 0x800 as ::core::ffi::c_int)
            as ::core::ffi::c_int as uint8_t;
    let p2_vol: uint8_t = (if p2_active as ::core::ffi::c_int != 0 {
        if (*p2).c2rust_unnamed.c2rust_unnamed.constant_volume() as ::core::ffi::c_int != 0 {
            (*p2).c2rust_unnamed.c2rust_unnamed.envelope_lowers() as ::core::ffi::c_int
        } else {
            (*p2).envelope_volume as ::core::ffi::c_int
        }
    } else {
        0 as ::core::ffi::c_int
    }) as uint8_t;
    let p2_inc: uint32_t = if (*p2).cur_period as ::core::ffi::c_int >= 8 as ::core::ffi::c_int {
        ((*nes).timing.cpu_clock as uint64_t)
            .wrapping_mul(65536 as uint64_t)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as uint64_t)
                    .wrapping_mul(16 as uint64_t)
                    .wrapping_mul(
                        ((*p2).cur_period as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                            as uint64_t,
                    ),
            ) as uint32_t
    } else {
        0 as uint32_t
    };
    let mut p2_duty: *const uint8_t = &raw const *(&raw const apu_pulse_wave as *const [uint8_t; 8])
        .offset((*p2).c2rust_unnamed.c2rust_unnamed.duty() as isize)
        as *const uint8_t;
    let mut tri: *mut triangle_t = &raw mut (*apu).triangle;
    let tri_active: uint8_t =
        ((*apu).c2rust_unnamed.c2rust_unnamed.status_triangle() as ::core::ffi::c_int != 0
            && (*tri).length_counter as ::core::ffi::c_int > 0 as ::core::ffi::c_int
            && (*tri).linear_counter as ::core::ffi::c_int > 0 as ::core::ffi::c_int
            && (*tri).cur_period as ::core::ffi::c_int >= 2 as ::core::ffi::c_int)
            as ::core::ffi::c_int as uint8_t;
    let tri_inc: uint32_t = if tri_active as ::core::ffi::c_int != 0 {
        ((*nes).timing.cpu_clock as uint64_t)
            .wrapping_mul(65536 as uint64_t)
            .wrapping_div(
                (NES_APU_SAMPLE_RATE as uint64_t)
                    .wrapping_mul(32 as uint64_t)
                    .wrapping_mul(
                        ((*tri).cur_period as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
                            as uint64_t,
                    ),
            ) as uint32_t
    } else {
        0 as uint32_t
    };
    let mut noi: *mut noise_t = &raw mut (*apu).noise;
    let noi_active: uint8_t =
        ((*apu).c2rust_unnamed.c2rust_unnamed.status_noise() as ::core::ffi::c_int != 0
            && (*noi).length_counter as ::core::ffi::c_int > 0 as ::core::ffi::c_int)
            as ::core::ffi::c_int as uint8_t;
    let noi_vol: uint8_t = (if noi_active as ::core::ffi::c_int != 0 {
        if (*noi).c2rust_unnamed.c2rust_unnamed.constant_volume() as ::core::ffi::c_int != 0 {
            (*noi).c2rust_unnamed.c2rust_unnamed.volume_envelope() as ::core::ffi::c_int
        } else {
            (*noi).envelope_volume as ::core::ffi::c_int
        }
    } else {
        0 as ::core::ffi::c_int
    }) as uint8_t;
    let noise_rate = (*noi).c2rust_unnamed_0.c2rust_unnamed.noise_period() as usize;
    let noi_period = if (*nes).timing.frame_rate == 50 {
        NOISE_PERIOD_PAL[noise_rate]
    } else {
        noise_period_table[noise_rate]
    };
    let noi_inc: uint32_t = if noi_active as ::core::ffi::c_int != 0 {
        ((*nes).timing.cpu_clock as uint64_t)
            .wrapping_mul(65536 as uint64_t)
            .wrapping_div((NES_APU_SAMPLE_RATE as uint64_t).wrapping_mul(noi_period as uint64_t))
            as uint32_t
    } else {
        0 as uint32_t
    };
    let noi_mode: uint8_t = (*noi).c2rust_unnamed_0.c2rust_unnamed.loop_noise();
    let mut dmc_step_q8: uint32_t = 0;
    let seg_samples: uint32_t =
        (sample_end as ::core::ffi::c_int - sample_start as ::core::ffi::c_int) as uint32_t;
    let seg_cycles: uint32_t = (*nes).timing.cpu_clock.wrapping_div(
        (4 as ::core::ffi::c_uint as uint32_t).wrapping_mul((*nes).timing.frame_rate as uint32_t),
    );
    dmc_step_q8 = if seg_samples != 0 as uint32_t {
        ((seg_cycles as uint64_t) << 8 as ::core::ffi::c_int).wrapping_div(seg_samples as uint64_t)
            as uint32_t
    } else {
        0 as uint32_t
    };
    let mut p1_phase: uint32_t = (*p1).phase_acc;
    let mut p2_phase: uint32_t = (*p2).phase_acc;
    let mut tri_phase: uint32_t = (*tri).phase_acc;
    let mut noi_acc: uint32_t = (*noi).lfsr_acc;
    let mut lfsr: uint16_t = (*noi).c2rust_unnamed_2.lfsr;
    let mut i: uint16_t = sample_start;
    while (i as ::core::ffi::c_int) < sample_end as ::core::ffi::c_int {
        let p1_out: uint8_t = (*p1_duty
            .offset((p1_phase >> 13 as ::core::ffi::c_int & 7 as uint32_t) as isize)
            as ::core::ffi::c_int
            * p1_vol as ::core::ffi::c_int) as uint8_t;
        p1_phase = p1_phase.wrapping_add(p1_inc);
        let p2_out: uint8_t = (*p2_duty
            .offset((p2_phase >> 13 as ::core::ffi::c_int & 7 as uint32_t) as isize)
            as ::core::ffi::c_int
            * p2_vol as ::core::ffi::c_int) as uint8_t;
        p2_phase = p2_phase.wrapping_add(p2_inc);
        let tri_out: uint8_t = (if tri_active as ::core::ffi::c_int != 0 {
            apu_triangle_wave[(tri_phase >> 11 as ::core::ffi::c_int & 31 as uint32_t) as usize]
                as ::core::ffi::c_int
        } else {
            0 as ::core::ffi::c_int
        }) as uint8_t;
        tri_phase = tri_phase.wrapping_add(tri_inc);
        let mut noi_out: uint8_t = 0 as uint8_t;
        if noi_active != 0 {
            noi_acc = noi_acc.wrapping_add(noi_inc);
            let mut steps: uint32_t = noi_acc >> 16 as ::core::ffi::c_int;
            noi_acc &= 0xffff as uint32_t;
            let mut s: uint32_t = 0 as uint32_t;
            while s < steps {
                let mut fb: uint16_t = 0;
                if noi_mode != 0 {
                    fb = (((lfsr as ::core::ffi::c_int
                        ^ lfsr as ::core::ffi::c_int >> 6 as ::core::ffi::c_int)
                        & 1 as ::core::ffi::c_int)
                        << 14 as ::core::ffi::c_int) as uint16_t;
                } else {
                    fb = (((lfsr as ::core::ffi::c_int
                        ^ lfsr as ::core::ffi::c_int >> 1 as ::core::ffi::c_int)
                        & 1 as ::core::ffi::c_int)
                        << 14 as ::core::ffi::c_int) as uint16_t;
                }
                lfsr = (lfsr as ::core::ffi::c_int >> 1 as ::core::ffi::c_int
                    | fb as ::core::ffi::c_int) as uint16_t;
                s = s.wrapping_add(1);
            }
            noi_out = ((lfsr as ::core::ffi::c_int & 1 as ::core::ffi::c_int)
                * noi_vol as ::core::ffi::c_int) as uint8_t;
        }
        let dmc_out: uint8_t = (*apu).dmc.out_level;
        let mut mixed: uint16_t = (247 as ::core::ffi::c_int
            * (p1_out as uint16_t as ::core::ffi::c_int + p2_out as ::core::ffi::c_int)
            + 279 as ::core::ffi::c_int * tri_out as ::core::ffi::c_int
            + 162 as ::core::ffi::c_int * noi_out as ::core::ffi::c_int
            + 110 as ::core::ffi::c_int * dmc_out as ::core::ffi::c_int
            >> 7 as ::core::ffi::c_int) as uint16_t;
        (*apu).sample_buffer[i as usize] =
            (if mixed as ::core::ffi::c_int > 255 as ::core::ffi::c_int {
                255 as ::core::ffi::c_int
            } else {
                mixed as ::core::ffi::c_int
            }) as uint8_t;
        if (*apu).dmc.enabled != 0 {
            nes_apu_dmc_advance(nes, dmc_step_q8);
        }
        i = i.wrapping_add(1);
    }
    (*p1).phase_acc = p1_phase;
    (*p2).phase_acc = p2_phase;
    (*tri).phase_acc = tri_phase;
    (*noi).lfsr_acc = noi_acc;
    (*noi).c2rust_unnamed_2.lfsr = lfsr;
    if seg as ::core::ffi::c_int == 3 as ::core::ffi::c_int {
        if let Some(callback) = (*nes).output.audio {
            let samples = ::core::slice::from_raw_parts(
                (*apu).sample_buffer.as_ptr(),
                (*nes).timing.samples_per_frame as usize,
            );
            callback((*nes).output.data, samples);
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_render_expansion")
)]
unsafe extern "C" fn nes_apu_render_expansion(mut nes: *mut nes_t) {
    let mut apu: *mut nes_apu_t = &raw mut (*nes).nes_apu;
    let seg: uint16_t = ((*apu).clock_count & 3 as uint64_t) as uint16_t;
    let sample_start: uint16_t = (seg as ::core::ffi::c_int
        * (*nes).timing.samples_per_frame as ::core::ffi::c_int
        / 4 as ::core::ffi::c_int) as uint16_t;
    let sample_end: uint16_t = ((seg as ::core::ffi::c_int + 1 as ::core::ffi::c_int)
        * (*nes).timing.samples_per_frame as ::core::ffi::c_int
        / 4 as ::core::ffi::c_int) as uint16_t;
    let seg_cycles: uint32_t = (*nes).timing.cpu_clock.wrapping_div(
        (4 as ::core::ffi::c_uint as uint32_t).wrapping_mul((*nes).timing.frame_rate as uint32_t),
    );
    nes_apu_expansion_render(
        nes,
        &raw mut (*apu).sample_buffer as *mut uint8_t,
        sample_start,
        (sample_end as ::core::ffi::c_int - sample_start as ::core::ffi::c_int) as uint16_t,
        seg_cycles,
    );
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_frame_irq")
)]
unsafe extern "C" fn nes_apu_frame_irq(mut nes: *mut nes_t) {
    if (*nes)
        .nes_apu
        .c2rust_unnamed_0
        .c2rust_unnamed
        .irq_inhibit_flag() as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        (*nes)
            .nes_apu
            .c2rust_unnamed
            .c2rust_unnamed
            .set_frame_interrupt(1 as uint8_t as uint8_t);
        nes_apu_update_irq_line(nes);
    }
}
static mut dmc_rate_table: [uint16_t; 16] = [
    428 as ::core::ffi::c_int as uint16_t,
    380 as ::core::ffi::c_int as uint16_t,
    340 as ::core::ffi::c_int as uint16_t,
    320 as ::core::ffi::c_int as uint16_t,
    286 as ::core::ffi::c_int as uint16_t,
    254 as ::core::ffi::c_int as uint16_t,
    226 as ::core::ffi::c_int as uint16_t,
    214 as ::core::ffi::c_int as uint16_t,
    190 as ::core::ffi::c_int as uint16_t,
    160 as ::core::ffi::c_int as uint16_t,
    142 as ::core::ffi::c_int as uint16_t,
    128 as ::core::ffi::c_int as uint16_t,
    106 as ::core::ffi::c_int as uint16_t,
    84 as ::core::ffi::c_int as uint16_t,
    72 as ::core::ffi::c_int as uint16_t,
    54 as ::core::ffi::c_int as uint16_t,
];
const DMC_RATE_PAL: [u16; 16] = [
    398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.dmc_period")
)]
unsafe fn dmc_period(nes: *const nes_t, rate: u8) -> u16 {
    if (*nes).timing.frame_rate == 50 {
        DMC_RATE_PAL[(rate & 15) as usize]
    } else {
        dmc_rate_table[(rate & 15) as usize]
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_stop")
)]
unsafe extern "C" fn nes_apu_dmc_stop(mut d: *mut dmc_t) {
    (*d).bytes_remaining = 0 as uint16_t;
    (*d).silence = 1 as uint8_t;
    (*d).bits_remaining = 0 as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_restart")
)]
unsafe extern "C" fn nes_apu_dmc_restart(mut d: *mut dmc_t) {
    (*d).cur_address = (0xc000 as ::core::ffi::c_uint).wrapping_add(
        (((*d).sample_address as uint16_t as ::core::ffi::c_int) << 6 as ::core::ffi::c_int)
            as ::core::ffi::c_uint,
    ) as uint16_t;
    (*d).bytes_remaining = ((((*d).sample_length as uint16_t as ::core::ffi::c_int)
        << 4 as ::core::ffi::c_int) as ::core::ffi::c_uint)
        .wrapping_add(1 as ::core::ffi::c_uint) as uint16_t;
    (*d).silence = 0 as uint8_t;
    (*d).bits_remaining = 0 as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_tick")
)]
unsafe extern "C" fn nes_apu_dmc_tick(mut nes: *mut nes_t) {
    let mut d: *mut dmc_t = &raw mut (*nes).nes_apu.dmc;
    if (*d).enabled == 0 {
        return;
    }
    if (*d).silence == 0 {
        if (*d).bits_remaining as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
            (*d).shift_reg = (*d).sample_buffer;
            (*d).bits_remaining = 8 as uint8_t;
        }
        if (*d).shift_reg as ::core::ffi::c_uint & 1 as ::core::ffi::c_uint != 0 {
            if (*d).out_level as ::core::ffi::c_uint <= 125 as ::core::ffi::c_uint {
                (*d).out_level = ((*d).out_level as ::core::ffi::c_uint)
                    .wrapping_add(2 as ::core::ffi::c_uint)
                    as uint8_t;
            }
        } else if (*d).out_level as ::core::ffi::c_uint >= 2 as ::core::ffi::c_uint {
            (*d).out_level = ((*d).out_level as ::core::ffi::c_uint)
                .wrapping_sub(2 as ::core::ffi::c_uint) as uint8_t;
        }
        (*d).shift_reg =
            ((*d).shift_reg as ::core::ffi::c_int >> 1 as ::core::ffi::c_int) as uint8_t;
        (*d).bits_remaining = (*d).bits_remaining.wrapping_sub(1);
    }
    if (*d).bits_remaining as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        && (*d).bytes_remaining as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint
    {
        (*d).sample_buffer = nes_cpu_dma_read(nes as *mut nes_t, (*d).cur_address);
        (*d).cur_address =
            (if (*d).cur_address as ::core::ffi::c_uint == 0xffff as ::core::ffi::c_uint {
                0x8000 as ::core::ffi::c_uint
            } else {
                ((*d).cur_address as ::core::ffi::c_uint).wrapping_add(1 as ::core::ffi::c_uint)
                    as uint16_t as ::core::ffi::c_uint
            }) as uint16_t;
        (*d).bytes_remaining = (*d).bytes_remaining.wrapping_sub(1);
        if (*d).bytes_remaining as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
            if (*d).c2rust_unnamed.c2rust_unnamed.loop_0() != 0 {
                nes_apu_dmc_restart(d);
            } else {
                (*d).silence = 1 as uint8_t;
                if (*d).c2rust_unnamed.c2rust_unnamed.irq_enable() != 0 {
                    (*d).irq_flag = 1 as uint8_t;
                    nes_apu_update_irq_line(nes);
                }
            }
        }
    }
}
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_dmc_advance")
)]
unsafe extern "C" fn nes_apu_dmc_advance(mut nes: *mut nes_t, mut cycles_q8: uint32_t) {
    let mut d: *mut dmc_t = &raw mut (*nes).nes_apu.dmc;
    let mut period: uint32_t = ((*d).timer_period as uint32_t) << 8 as ::core::ffi::c_int;
    if period == 0 as uint32_t {
        period = 256 as ::core::ffi::c_uint as uint32_t;
    }
    (*d).timer_acc = (*d).timer_acc.wrapping_add(cycles_q8);
    while (*d).timer_acc >= period {
        (*d).timer_acc = (*d).timer_acc.wrapping_sub(period);
        nes_apu_dmc_tick(nes);
        if !((*d).enabled == 0) {
            continue;
        }
        (*d).timer_acc = 0 as uint32_t;
        break;
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_frame")
)]
pub unsafe extern "C" fn nes_apu_frame(mut nes: *mut nes_t) {
    if (*nes).nes_apu.c2rust_unnamed_0.c2rust_unnamed.mode() != 0 {
        match (*nes).nes_apu.clock_count.wrapping_rem(5 as uint64_t) {
            0 => {
                nes_apu_envelopes_and_linear_counter(nes);
            }
            1 => {
                nes_apu_length_counter_and_sweep(nes);
                nes_apu_envelopes_and_linear_counter(nes);
            }
            2 => {
                nes_apu_envelopes_and_linear_counter(nes);
            }
            4 => {
                nes_apu_length_counter_and_sweep(nes);
                nes_apu_envelopes_and_linear_counter(nes);
            }
            _ => {}
        }
    } else {
        match (*nes).nes_apu.clock_count.wrapping_rem(4 as uint64_t) {
            0 => {
                nes_apu_envelopes_and_linear_counter(nes);
            }
            1 => {
                nes_apu_length_counter_and_sweep(nes);
                nes_apu_envelopes_and_linear_counter(nes);
            }
            2 => {
                nes_apu_envelopes_and_linear_counter(nes);
            }
            3 => {
                nes_apu_frame_irq(nes);
                nes_apu_length_counter_and_sweep(nes);
                nes_apu_envelopes_and_linear_counter(nes);
            }
            _ => {}
        }
    }
    nes_apu_play(nes);
    nes_apu_render_expansion(nes);
    (*nes).nes_apu.clock_count = (*nes).nes_apu.clock_count.wrapping_add(1);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_init")
)]
pub unsafe extern "C" fn nes_apu_init(mut nes: *mut nes_t) {
    (*nes).nes_apu.c2rust_unnamed.status = 0 as uint8_t;
    (*nes).nes_apu.noise.c2rust_unnamed_2.lfsr = 1 as uint16_t;
    (*nes).nes_apu.dmc.enabled = 0 as uint8_t;
    (*nes).nes_apu.dmc.silence = 1 as uint8_t;
    (*nes).nes_apu.dmc.timer_period = dmc_period(nes, 0);
    (*nes).nes_apu.dmc.out_level = 0 as uint8_t;
    (*nes).nes_apu.dmc.bytes_remaining = 0 as uint16_t;
    (*nes).nes_apu.dmc.irq_flag = 0 as uint8_t;
    (*nes).nes_apu.dmc.timer_acc = 0 as uint32_t;
    (*nes).nes_apu.irq_line = 0 as uint8_t;
    nes_apu_expansion_init(nes);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_read_apu_register")
)]
pub unsafe extern "C" fn nes_read_apu_register(
    mut nes: *mut nes_t,
    mut address: uint16_t,
) -> uint8_t {
    let mut data: uint8_t = 0 as uint8_t;
    if address as ::core::ffi::c_int == 0x4015 as ::core::ffi::c_int {
        data = ((if (*nes)
            .nes_apu
            .c2rust_unnamed
            .c2rust_unnamed
            .frame_interrupt() as ::core::ffi::c_int
            != 0
        {
            0x40 as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        }) | (if (*nes).nes_apu.dmc.irq_flag as ::core::ffi::c_int != 0 {
            0x80 as ::core::ffi::c_uint
        } else {
            0 as ::core::ffi::c_uint
        })) as uint8_t;
        if (*nes).nes_apu.pulse1.length_counter != 0 {
            data = (data as ::core::ffi::c_int | 1 as ::core::ffi::c_int) as uint8_t;
        }
        if (*nes).nes_apu.pulse2.length_counter != 0 {
            data = (data as ::core::ffi::c_int
                | (1 as ::core::ffi::c_int) << 1 as ::core::ffi::c_int)
                as uint8_t;
        }
        if (*nes).nes_apu.triangle.length_counter != 0 {
            data = (data as ::core::ffi::c_int
                | (1 as ::core::ffi::c_int) << 2 as ::core::ffi::c_int)
                as uint8_t;
        }
        if (*nes).nes_apu.noise.length_counter != 0 {
            data = (data as ::core::ffi::c_int
                | (1 as ::core::ffi::c_int) << 3 as ::core::ffi::c_int)
                as uint8_t;
        }
        if (*nes).nes_apu.dmc.bytes_remaining != 0 {
            data = (data as ::core::ffi::c_int
                | (1 as ::core::ffi::c_int) << 4 as ::core::ffi::c_int)
                as uint8_t;
        }
        (*nes)
            .nes_apu
            .c2rust_unnamed
            .c2rust_unnamed
            .set_frame_interrupt(0 as uint8_t as uint8_t);
        (*nes).nes_apu.dmc.irq_flag = 0 as uint8_t;
        nes_apu_update_irq_line(nes);
    }
    return data;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_write_apu_register")
)]
pub unsafe extern "C" fn nes_write_apu_register(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    match address as ::core::ffi::c_int {
        16384 => {
            (*nes).nes_apu.pulse1.c2rust_unnamed.control0 = data;
        }
        16385 => {
            (*nes).nes_apu.pulse1.c2rust_unnamed_0.control1 = data;
            (*nes).nes_apu.pulse1.sweep_reload = 1 as uint8_t;
        }
        16386 => {
            (*nes).nes_apu.pulse1.timer_low = data;
            (*nes).nes_apu.pulse1.cur_period = (((*nes)
                .nes_apu
                .pulse1
                .c2rust_unnamed_1
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.pulse1.timer_low as ::core::ffi::c_int)
                as uint16_t;
        }
        16387 => {
            (*nes).nes_apu.pulse1.c2rust_unnamed_1.control3 = data;
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_pulse1() != 0 {
                (*nes).nes_apu.pulse1.length_counter = length_counter_table[(*nes)
                    .nes_apu
                    .pulse1
                    .c2rust_unnamed_1
                    .c2rust_unnamed
                    .len_counter_load()
                    as usize];
            }
            (*nes).nes_apu.pulse1.cur_period = (((*nes)
                .nes_apu
                .pulse1
                .c2rust_unnamed_1
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.pulse1.timer_low as ::core::ffi::c_int)
                as uint16_t;
            (*nes).nes_apu.pulse1.envelope_restart = 1 as uint8_t;
            (*nes).nes_apu.pulse1.phase_acc = 0 as uint32_t;
        }
        16388 => {
            (*nes).nes_apu.pulse2.c2rust_unnamed.control0 = data;
        }
        16389 => {
            (*nes).nes_apu.pulse2.c2rust_unnamed_0.control1 = data;
            (*nes).nes_apu.pulse2.sweep_reload = 1 as uint8_t;
        }
        16390 => {
            (*nes).nes_apu.pulse2.timer_low = data;
            (*nes).nes_apu.pulse2.cur_period = (((*nes)
                .nes_apu
                .pulse2
                .c2rust_unnamed_1
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.pulse2.timer_low as ::core::ffi::c_int)
                as uint16_t;
        }
        16391 => {
            (*nes).nes_apu.pulse2.c2rust_unnamed_1.control3 = data;
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_pulse2() != 0 {
                (*nes).nes_apu.pulse2.length_counter = length_counter_table[(*nes)
                    .nes_apu
                    .pulse2
                    .c2rust_unnamed_1
                    .c2rust_unnamed
                    .len_counter_load()
                    as usize];
            }
            (*nes).nes_apu.pulse2.cur_period = (((*nes)
                .nes_apu
                .pulse2
                .c2rust_unnamed_1
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.pulse2.timer_low as ::core::ffi::c_int)
                as uint16_t;
            (*nes).nes_apu.pulse2.envelope_restart = 1 as uint8_t;
            (*nes).nes_apu.pulse2.phase_acc = 0 as uint32_t;
        }
        16392 => {
            (*nes).nes_apu.triangle.c2rust_unnamed.control0 = data;
        }
        16394 => {
            (*nes).nes_apu.triangle.timer_low = data;
            (*nes).nes_apu.triangle.cur_period = (((*nes)
                .nes_apu
                .triangle
                .c2rust_unnamed_0
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.triangle.timer_low as ::core::ffi::c_int)
                as uint16_t;
        }
        16395 => {
            (*nes).nes_apu.triangle.c2rust_unnamed_0.control3 = data;
            if (*nes)
                .nes_apu
                .c2rust_unnamed
                .c2rust_unnamed
                .status_triangle()
                != 0
            {
                (*nes).nes_apu.triangle.length_counter = length_counter_table[(*nes)
                    .nes_apu
                    .triangle
                    .c2rust_unnamed_0
                    .c2rust_unnamed
                    .len_counter_load()
                    as usize];
            }
            (*nes).nes_apu.triangle.cur_period = (((*nes)
                .nes_apu
                .triangle
                .c2rust_unnamed_0
                .c2rust_unnamed
                .timer_high()
                as ::core::ffi::c_int)
                << 8 as ::core::ffi::c_int
                | (*nes).nes_apu.triangle.timer_low as ::core::ffi::c_int)
                as uint16_t;
            (*nes).nes_apu.triangle.linear_restart = 1 as uint8_t;
        }
        16396 => {
            (*nes).nes_apu.noise.c2rust_unnamed.control0 = data;
        }
        16398 => {
            (*nes).nes_apu.noise.c2rust_unnamed_0.control2 = data;
        }
        16399 => {
            (*nes).nes_apu.noise.c2rust_unnamed_1.control3 = data;
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_noise() != 0 {
                (*nes).nes_apu.noise.length_counter = length_counter_table[(*nes)
                    .nes_apu
                    .noise
                    .c2rust_unnamed_1
                    .c2rust_unnamed
                    .len_counter_load()
                    as usize];
            }
            (*nes).nes_apu.noise.envelope_restart = 1 as uint8_t;
        }
        16400 => {
            (*nes).nes_apu.dmc.c2rust_unnamed.control0 = data;
            (*nes).nes_apu.dmc.timer_period = dmc_period(
                nes,
                (*nes).nes_apu.dmc.c2rust_unnamed.c2rust_unnamed.frequency(),
            );
            if (*nes)
                .nes_apu
                .dmc
                .c2rust_unnamed
                .c2rust_unnamed
                .irq_enable()
                != 0
            {
                (*nes).nes_apu.dmc.irq_flag = 0 as uint8_t;
                nes_apu_update_irq_line(nes);
            }
        }
        16401 => {
            (*nes).nes_apu.dmc.c2rust_unnamed_0.control1 = data;
            (*nes).nes_apu.dmc.out_level =
                (data as ::core::ffi::c_uint & 0x7f as ::core::ffi::c_uint) as uint8_t;
        }
        16402 => {
            (*nes).nes_apu.dmc.sample_address = data;
        }
        16403 => {
            (*nes).nes_apu.dmc.sample_length = data;
        }
        16405 => {
            (*nes).nes_apu.c2rust_unnamed.status = data;
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_pulse1() as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
            {
                (*nes).nes_apu.pulse1.length_counter = 0 as uint8_t;
            }
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_pulse2() as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
            {
                (*nes).nes_apu.pulse2.length_counter = 0 as uint8_t;
            }
            if (*nes)
                .nes_apu
                .c2rust_unnamed
                .c2rust_unnamed
                .status_triangle() as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
            {
                (*nes).nes_apu.triangle.length_counter = 0 as uint8_t;
            }
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_noise() as ::core::ffi::c_int
                == 0 as ::core::ffi::c_int
            {
                (*nes).nes_apu.noise.length_counter = 0 as uint8_t;
            }
            if (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_dmc() != 0 {
                if (*nes).nes_apu.dmc.bytes_remaining as ::core::ffi::c_uint
                    == 0 as ::core::ffi::c_uint
                {
                    nes_apu_dmc_restart(&raw mut (*nes).nes_apu.dmc);
                }
            } else {
                nes_apu_dmc_stop(&raw mut (*nes).nes_apu.dmc);
                (*nes).nes_apu.dmc.irq_flag = 0 as uint8_t;
            }
            (*nes).nes_apu.dmc.enabled = (*nes).nes_apu.c2rust_unnamed.c2rust_unnamed.status_dmc();
            nes_apu_update_irq_line(nes);
        }
        16407 => {
            (*nes).nes_apu.c2rust_unnamed_0.frame_counter = data;
            if (*nes)
                .nes_apu
                .c2rust_unnamed_0
                .c2rust_unnamed
                .irq_inhibit_flag()
                != 0
            {
                (*nes)
                    .nes_apu
                    .c2rust_unnamed
                    .c2rust_unnamed
                    .set_frame_interrupt(0 as uint8_t as uint8_t);
                nes_apu_update_irq_line(nes);
            }
            (*nes).nes_apu.clock_count = 0 as uint64_t;
            if (*nes).nes_apu.c2rust_unnamed_0.c2rust_unnamed.mode() != 0 {
                nes_apu_length_counter_and_sweep(nes);
                nes_apu_envelopes_and_linear_counter(nes);
            }
        }
        _ => {}
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_frequency")
)]
unsafe extern "C" fn n163_frequency(mut a: *mut nes_apu_exp_t, mut channel: uint8_t) -> uint32_t {
    let base: uint8_t = (0x40 as ::core::ffi::c_uint)
        .wrapping_add((channel as ::core::ffi::c_uint).wrapping_mul(8 as ::core::ffi::c_uint))
        as uint8_t;
    return (((*a).n163_ram[(base as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as usize]
        as ::core::ffi::c_uint
        & 0x3 as ::core::ffi::c_uint) as uint32_t)
        << 16 as ::core::ffi::c_int
        | ((*a).n163_ram[(base as ::core::ffi::c_int + 2 as ::core::ffi::c_int) as usize]
            as uint32_t)
            << 8 as ::core::ffi::c_int
        | (*a).n163_ram[(base as ::core::ffi::c_int + 0 as ::core::ffi::c_int) as usize]
            as uint32_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_set_phase")
)]
unsafe extern "C" fn n163_set_phase(
    mut a: *mut nes_apu_exp_t,
    mut channel: uint8_t,
    mut phase: uint32_t,
) {
    let base: uint8_t = (0x40 as ::core::ffi::c_uint)
        .wrapping_add((channel as ::core::ffi::c_uint).wrapping_mul(8 as ::core::ffi::c_uint))
        as uint8_t;
    (*a).n163_ram[(base as ::core::ffi::c_int + 5 as ::core::ffi::c_int) as usize] =
        (phase >> 16 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    (*a).n163_ram[(base as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as usize] =
        (phase >> 8 as ::core::ffi::c_int & 0xff as uint32_t) as uint8_t;
    (*a).n163_ram[(base as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize] =
        (phase & 0xff as uint32_t) as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_channel_count")
)]
unsafe extern "C" fn n163_channel_count(mut a: *mut nes_apu_exp_t) -> uint8_t {
    return (((*a).n163_ram[0x7f as ::core::ffi::c_int as usize] as ::core::ffi::c_int
        >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
        & 0x7 as ::core::ffi::c_uint) as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_output_level")
)]
unsafe extern "C" fn n163_output_level(mut a: *mut nes_apu_exp_t) -> int16_t {
    let count: uint8_t = n163_channel_count(a) as uint8_t;
    let mut summed: int16_t = 0 as int16_t;
    let mut i: ::core::ffi::c_int = 7 as ::core::ffi::c_int;
    let mut min: ::core::ffi::c_int = 7 as ::core::ffi::c_int - count as ::core::ffi::c_int;
    while i >= min {
        summed = (summed as ::core::ffi::c_int
            + (*a).n163_channel_out[i as usize] as ::core::ffi::c_int) as int16_t;
        i -= 1;
    }
    return (summed as ::core::ffi::c_int
        / (count as ::core::ffi::c_uint).wrapping_add(1 as ::core::ffi::c_uint) as int16_t
            as ::core::ffi::c_int) as int16_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_update_channel")
)]
unsafe extern "C" fn n163_update_channel(mut a: *mut nes_apu_exp_t, mut channel: uint8_t) {
    let base: uint8_t = (0x40 as ::core::ffi::c_uint)
        .wrapping_add((channel as ::core::ffi::c_uint).wrapping_mul(8 as ::core::ffi::c_uint))
        as uint8_t;
    let freq: uint32_t = n163_frequency(a, channel) as uint32_t;
    let length: uint16_t = (256 as ::core::ffi::c_uint).wrapping_sub(
        (*a).n163_ram[(base as ::core::ffi::c_int + 4 as ::core::ffi::c_int) as usize]
            as ::core::ffi::c_uint
            & 0xfc as ::core::ffi::c_uint,
    ) as uint16_t;
    let offset: uint8_t =
        (*a).n163_ram[(base as ::core::ffi::c_int + 6 as ::core::ffi::c_int) as usize];
    let volume: uint8_t = ((*a).n163_ram
        [(base as ::core::ffi::c_int + 7 as ::core::ffi::c_int) as usize]
        as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    let mut phase: uint32_t = ((*a).n163_ram
        [(base as ::core::ffi::c_int + 5 as ::core::ffi::c_int) as usize]
        as uint32_t)
        << 16 as ::core::ffi::c_int
        | ((*a).n163_ram[(base as ::core::ffi::c_int + 3 as ::core::ffi::c_int) as usize]
            as uint32_t)
            << 8 as ::core::ffi::c_int
        | (*a).n163_ram[(base as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
            as uint32_t;
    let modulo: uint32_t = (length as uint32_t) << 16 as ::core::ffi::c_int;
    phase = phase.wrapping_add(freq).wrapping_rem(modulo);
    let sample_position: uint8_t = ((phase >> 16 as ::core::ffi::c_int)
        .wrapping_add(offset as uint32_t)
        & 0xff as uint32_t) as uint8_t;
    let mut sample: int8_t = 0;
    if sample_position as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint != 0 {
        sample = ((*a).n163_ram
            [(sample_position as ::core::ffi::c_int / 2 as ::core::ffi::c_int) as usize]
            as ::core::ffi::c_int
            >> 4 as ::core::ffi::c_int) as int8_t;
    } else {
        sample = ((*a).n163_ram
            [(sample_position as ::core::ffi::c_int / 2 as ::core::ffi::c_int) as usize]
            as ::core::ffi::c_uint
            & 0xf as ::core::ffi::c_uint) as int8_t;
    }
    (*a).n163_channel_out[channel as usize] =
        ((sample as ::core::ffi::c_int - 8 as ::core::ffi::c_int)
            * volume as int8_t as ::core::ffi::c_int) as int16_t;
    (*a).n163_last_output = n163_output_level(a);
    n163_set_phase(a, channel, phase);
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.n163_advance")
)]
unsafe extern "C" fn n163_advance(mut a: *mut nes_apu_exp_t, mut cycles_q8: uint32_t) -> int16_t {
    if (*a).n163_disable != 0 {
        return 0 as int16_t;
    }
    (*a).n163_acc = (*a).n163_acc.wrapping_add(cycles_q8);
    while (*a).n163_acc >= (15 as uint32_t) << 8 as ::core::ffi::c_int {
        (*a).n163_acc = ((*a).n163_acc as ::core::ffi::c_uint)
            .wrapping_sub((15 as ::core::ffi::c_uint) << 8 as ::core::ffi::c_int)
            as uint32_t as uint32_t;
        n163_update_channel(a, (*a).n163_current_channel as uint8_t);
        (*a).n163_current_channel -= 1;
        if ((*a).n163_current_channel as ::core::ffi::c_int)
            < (7 as ::core::ffi::c_int - n163_channel_count(a) as ::core::ffi::c_int) as int8_t
                as ::core::ffi::c_int
        {
            (*a).n163_current_channel = 7 as int8_t;
        }
    }
    return (*a).n163_last_output;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_pulse_write")
)]
unsafe extern "C" fn vrc6_pulse_write(
    mut a: *mut nes_apu_exp_t,
    mut index: uint8_t,
    mut address: uint16_t,
    mut value: uint8_t,
) {
    match address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
        0 => {
            (*a).vrc6_pulse[index as usize].volume =
                (value as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t;
            (*a).vrc6_pulse[index as usize].duty =
                ((value as ::core::ffi::c_uint & 0x70 as ::core::ffi::c_uint)
                    >> 4 as ::core::ffi::c_int) as uint8_t;
            (*a).vrc6_pulse[index as usize].ignore_duty =
                (value as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
        }
        1 => {
            (*a).vrc6_pulse[index as usize].frequency =
                ((*a).vrc6_pulse[index as usize].frequency as ::core::ffi::c_uint
                    & 0xf00 as ::core::ffi::c_uint
                    | value as ::core::ffi::c_uint) as uint16_t;
        }
        _ => {
            (*a).vrc6_pulse[index as usize].frequency = ((*a).vrc6_pulse[index as usize].frequency
                as ::core::ffi::c_uint
                & 0xff as ::core::ffi::c_uint
                | (((value as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint16_t
                    as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as ::core::ffi::c_uint)
                as uint16_t;
            (*a).vrc6_pulse[index as usize].enabled =
                (value as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
            if (*a).vrc6_pulse[index as usize].enabled == 0 {
                (*a).vrc6_pulse[index as usize].step = 0 as uint8_t;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_saw_write")
)]
unsafe extern "C" fn vrc6_saw_write(
    mut a: *mut nes_apu_exp_t,
    mut address: uint16_t,
    mut value: uint8_t,
) {
    match address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
        0 => {
            (*a).vrc6_saw.acc_rate =
                (value as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
        }
        1 => {
            (*a).vrc6_saw.frequency = ((*a).vrc6_saw.frequency as ::core::ffi::c_uint
                & 0xf00 as ::core::ffi::c_uint
                | value as ::core::ffi::c_uint) as uint16_t;
        }
        _ => {
            (*a).vrc6_saw.frequency = ((*a).vrc6_saw.frequency as ::core::ffi::c_uint
                & 0xff as ::core::ffi::c_uint
                | (((value as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint16_t
                    as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as ::core::ffi::c_uint)
                as uint16_t;
            (*a).vrc6_saw.enabled = (value as ::core::ffi::c_uint & 0x80 as ::core::ffi::c_uint
                != 0 as ::core::ffi::c_uint)
                as ::core::ffi::c_int as uint8_t;
            if (*a).vrc6_saw.enabled == 0 {
                (*a).vrc6_saw.accumulator = 0 as uint8_t;
                (*a).vrc6_saw.step = 0 as uint8_t;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_pulse_volume")
)]
unsafe extern "C" fn vrc6_pulse_volume(mut a: *const nes_apu_exp_t, mut index: uint8_t) -> uint8_t {
    let volume: uint8_t = (*a).vrc6_pulse[index as usize].volume;
    if (*a).vrc6_pulse[index as usize].enabled == 0 {
        return 0 as uint8_t;
    }
    if (*a).vrc6_pulse[index as usize].ignore_duty != 0 {
        return volume;
    }
    return (if (*a).vrc6_pulse[index as usize].step as ::core::ffi::c_int
        <= (*a).vrc6_pulse[index as usize].duty as ::core::ffi::c_int
    {
        volume as ::core::ffi::c_uint
    } else {
        0 as ::core::ffi::c_uint
    }) as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_clock")
)]
unsafe extern "C" fn vrc6_clock(mut a: *mut nes_apu_exp_t) {
    if (*a).vrc6_halt != 0 {
        return;
    }
    let mut i: uint8_t = 0 as uint8_t;
    while (i as ::core::ffi::c_uint) < 2 as ::core::ffi::c_uint {
        if (*a).vrc6_pulse[i as usize].enabled != 0 {
            (*a).vrc6_pulse[i as usize].timer -= 1;
            if (*a).vrc6_pulse[i as usize].timer == 0 as int32_t {
                (*a).vrc6_pulse[i as usize].step =
                    (((*a).vrc6_pulse[i as usize].step as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint)
                        & 0xf as ::core::ffi::c_uint) as uint8_t;
                (*a).vrc6_pulse[i as usize].timer =
                    ((*a).vrc6_pulse[i as usize].frequency as ::core::ffi::c_int
                        >> (*a).vrc6_shift as ::core::ffi::c_int) as int32_t
                        + 1 as int32_t;
            }
        }
        i = i.wrapping_add(1);
    }
    if (*a).vrc6_saw.enabled != 0 {
        (*a).vrc6_saw.timer -= 1;
        if (*a).vrc6_saw.timer == 0 as int32_t {
            (*a).vrc6_saw.step = ((*a).vrc6_saw.step as ::core::ffi::c_uint)
                .wrapping_add(1 as ::core::ffi::c_uint)
                .wrapping_rem(14 as ::core::ffi::c_uint)
                as uint8_t;
            (*a).vrc6_saw.timer = ((*a).vrc6_saw.frequency as ::core::ffi::c_int
                >> (*a).vrc6_shift as ::core::ffi::c_int)
                as int32_t
                + 1 as int32_t;
            if (*a).vrc6_saw.step as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
                (*a).vrc6_saw.accumulator = 0 as uint8_t;
            } else if (*a).vrc6_saw.step as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint
                == 0 as ::core::ffi::c_uint
            {
                (*a).vrc6_saw.accumulator = ((*a).vrc6_saw.accumulator as ::core::ffi::c_int
                    + (*a).vrc6_saw.acc_rate as ::core::ffi::c_int)
                    as uint8_t;
            }
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc6_level")
)]
unsafe extern "C" fn vrc6_level(mut a: *const nes_apu_exp_t) -> uint8_t {
    let pulses: uint8_t = (vrc6_pulse_volume(a, 0 as uint8_t) as ::core::ffi::c_int
        + vrc6_pulse_volume(a, 1 as uint8_t) as ::core::ffi::c_int)
        as uint8_t;
    let saw: uint8_t = (if (*a).vrc6_saw.enabled as ::core::ffi::c_int != 0 {
        ((*a).vrc6_saw.accumulator as ::core::ffi::c_int >> 3 as ::core::ffi::c_int) as uint8_t
            as ::core::ffi::c_uint
    } else {
        0 as ::core::ffi::c_uint
    }) as uint8_t;
    return (pulses as ::core::ffi::c_int + saw as ::core::ffi::c_int) as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_build_volume_lut")
)]
unsafe extern "C" fn s5b_build_volume_lut(mut a: *mut nes_apu_exp_t) {
    let mut output_q16: uint32_t = 65536 as uint32_t;
    (*a).s5b_volume_lut[0 as ::core::ffi::c_int as usize] = 0 as uint8_t;
    let mut i: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
    while i < 0x10 as ::core::ffi::c_int {
        output_q16 = ((output_q16 as uint64_t).wrapping_mul(92564 as uint64_t)
            >> 16 as ::core::ffi::c_int) as uint32_t;
        (*a).s5b_volume_lut[i as usize] = (output_q16 >> 16 as ::core::ffi::c_int) as uint8_t;
        i += 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_clock")
)]
unsafe extern "C" fn s5b_clock(mut a: *mut nes_apu_exp_t) {
    let mut ch: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while ch < 3 as ::core::ffi::c_int {
        (*a).s5b_timer[ch as usize] -= 1;
        if (*a).s5b_timer[ch as usize] as ::core::ffi::c_int <= 0 as ::core::ffi::c_int {
            let period: uint16_t = ((*a).s5b_regs[(ch * 2 as ::core::ffi::c_int) as usize]
                as ::core::ffi::c_int
                | ((*a).s5b_regs[(ch * 2 as ::core::ffi::c_int + 1 as ::core::ffi::c_int) as usize]
                    as uint16_t as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as uint16_t;
            (*a).s5b_timer[ch as usize] = period as int16_t;
            (*a).s5b_step[ch as usize] = (((*a).s5b_step[ch as usize] as ::core::ffi::c_uint)
                .wrapping_add(1 as ::core::ffi::c_uint)
                & 0xf as ::core::ffi::c_uint) as uint8_t;
        }
        ch += 1;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.s5b_level")
)]
unsafe extern "C" fn s5b_level(mut a: *const nes_apu_exp_t) -> uint16_t {
    let mut summed: uint16_t = 0 as uint16_t;
    let mut ch: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
    while ch < 3 as ::core::ffi::c_int {
        let tone_enabled: uint8_t =
            (((*a).s5b_regs[7 as ::core::ffi::c_int as usize] as ::core::ffi::c_int >> ch)
                as ::core::ffi::c_uint
                & 0x1 as ::core::ffi::c_uint
                == 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
        if tone_enabled as ::core::ffi::c_int != 0
            && ((*a).s5b_step[ch as usize] as ::core::ffi::c_uint) < 0x8 as ::core::ffi::c_uint
        {
            summed = (summed as ::core::ffi::c_int
                + (*a).s5b_volume_lut[((*a).s5b_regs[(8 as ::core::ffi::c_int + ch) as usize]
                    as ::core::ffi::c_uint
                    & 0xf as ::core::ffi::c_uint) as usize] as ::core::ffi::c_int)
                as uint16_t;
        }
        ch += 1;
    }
    return summed;
}
static mut mmc5_duty_table: [[uint8_t; 8]; 4] = [
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        1 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
        1 as ::core::ffi::c_int as uint8_t,
    ],
];
static mut mmc5_length_table: [uint8_t; 32] = [
    10 as ::core::ffi::c_int as uint8_t,
    254 as ::core::ffi::c_int as uint8_t,
    20 as ::core::ffi::c_int as uint8_t,
    2 as ::core::ffi::c_int as uint8_t,
    40 as ::core::ffi::c_int as uint8_t,
    4 as ::core::ffi::c_int as uint8_t,
    80 as ::core::ffi::c_int as uint8_t,
    6 as ::core::ffi::c_int as uint8_t,
    160 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    60 as ::core::ffi::c_int as uint8_t,
    10 as ::core::ffi::c_int as uint8_t,
    14 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    26 as ::core::ffi::c_int as uint8_t,
    14 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    16 as ::core::ffi::c_int as uint8_t,
    24 as ::core::ffi::c_int as uint8_t,
    18 as ::core::ffi::c_int as uint8_t,
    48 as ::core::ffi::c_int as uint8_t,
    20 as ::core::ffi::c_int as uint8_t,
    96 as ::core::ffi::c_int as uint8_t,
    22 as ::core::ffi::c_int as uint8_t,
    192 as ::core::ffi::c_int as uint8_t,
    24 as ::core::ffi::c_int as uint8_t,
    72 as ::core::ffi::c_int as uint8_t,
    26 as ::core::ffi::c_int as uint8_t,
    16 as ::core::ffi::c_int as uint8_t,
    28 as ::core::ffi::c_int as uint8_t,
    32 as ::core::ffi::c_int as uint8_t,
    30 as ::core::ffi::c_int as uint8_t,
];
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_write")
)]
unsafe extern "C" fn mmc5_square_write(
    mut a: *mut nes_apu_exp_t,
    mut index: uint8_t,
    mut address: uint16_t,
    mut value: uint8_t,
) {
    match address as ::core::ffi::c_uint & 0x3 as ::core::ffi::c_uint {
        0 => {
            (*a).mmc5_square[index as usize].duty =
                ((value as ::core::ffi::c_int >> 6 as ::core::ffi::c_int) as ::core::ffi::c_uint
                    & 0x3 as ::core::ffi::c_uint) as uint8_t;
            (*a).mmc5_square[index as usize].halt =
                (value as ::core::ffi::c_uint & 0x20 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
            (*a).mmc5_square[index as usize].constant_volume =
                (value as ::core::ffi::c_uint & 0x10 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
            if (*a).mmc5_square[index as usize].constant_volume != 0 {
                (*a).mmc5_square[index as usize].volume =
                    (value as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t;
            }
        }
        1 => {}
        2 => {
            (*a).mmc5_square[index as usize].period =
                ((*a).mmc5_square[index as usize].period as ::core::ffi::c_uint
                    & 0x700 as ::core::ffi::c_uint
                    | value as ::core::ffi::c_uint) as uint16_t;
        }
        _ => {
            (*a).mmc5_square[index as usize].period = ((*a).mmc5_square[index as usize].period
                as ::core::ffi::c_uint
                & 0xff as ::core::ffi::c_uint
                | (((value as ::core::ffi::c_uint & 0x7 as ::core::ffi::c_uint) as uint16_t
                    as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int) as ::core::ffi::c_uint)
                as uint16_t;
            (*a).mmc5_square[index as usize].length_reload =
                (value as ::core::ffi::c_int >> 3 as ::core::ffi::c_int) as uint8_t;
            (*a).mmc5_square[index as usize].env_start = 1 as uint8_t;
            if (*a).mmc5_square[index as usize].enabled != 0 {
                (*a).mmc5_square[index as usize].length_counter = mmc5_length_table
                    [(value as ::core::ffi::c_int >> 3 as ::core::ffi::c_int) as usize];
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_tick")
)]
unsafe extern "C" fn mmc5_square_tick(mut a: *mut nes_apu_exp_t, mut index: uint8_t) {
    let mut sq: *mut nes_apu_mmc5_square_t =
        (&raw mut (*a).mmc5_square as *mut nes_apu_mmc5_square_t).offset(index as isize)
            as *mut nes_apu_mmc5_square_t;
    if (*sq).env_start != 0 {
        (*sq).env_start = 0 as uint8_t;
        (*sq).env_decay = 0xf as uint8_t;
        (*sq).env_divider = ((*sq).length_reload as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as uint8_t;
    } else if (*sq).env_divider as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
        (*sq).env_divider = (*sq).env_divider.wrapping_sub(1);
    } else {
        (*sq).env_divider = ((*sq).length_reload as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as uint8_t;
        if (*sq).env_decay as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
            (*sq).env_decay = (*sq).env_decay.wrapping_sub(1);
        } else if (*sq).halt != 0 {
            (*sq).env_decay = 0xf as uint8_t;
        }
    }
    if (*sq).constant_volume == 0 {
        (*sq).volume = (*sq).env_decay;
    }
    if (*sq).halt == 0 && (*sq).length_counter as ::core::ffi::c_uint > 0 as ::core::ffi::c_uint {
        (*sq).length_counter = (*sq).length_counter.wrapping_sub(1);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_square_output")
)]
unsafe extern "C" fn mmc5_square_output(
    mut a: *const nes_apu_exp_t,
    mut index: uint8_t,
) -> uint8_t {
    let mut sq: *const nes_apu_mmc5_square_t =
        (&raw const (*a).mmc5_square as *const nes_apu_mmc5_square_t).offset(index as isize)
            as *const nes_apu_mmc5_square_t;
    if (*sq).enabled == 0 || (*sq).length_counter as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
    {
        return 0 as uint8_t;
    }
    return mmc5_duty_table[(*sq).duty as usize][(*sq).duty_pos as usize];
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.mmc5_render")
)]
unsafe extern "C" fn mmc5_render(
    mut nes: *mut nes_t,
    mut buffer: *mut uint8_t,
    mut start: uint16_t,
    mut count: uint16_t,
    mut step_q8: uint32_t,
) {
    let mut a: *mut nes_apu_exp_t = &raw mut (*nes).nes_apu.exp_audio;
    let tick_q8: uint32_t = (7457 as uint32_t) << 8 as ::core::ffi::c_int;
    let mut i: uint16_t = 0 as uint16_t;
    while (i as ::core::ffi::c_int) < count as ::core::ffi::c_int {
        let mut ch: uint8_t = 0 as uint8_t;
        while (ch as ::core::ffi::c_uint) < 2 as ::core::ffi::c_uint {
            let mut sq: *mut nes_apu_mmc5_square_t =
                (&raw mut (*a).mmc5_square as *mut nes_apu_mmc5_square_t).offset(ch as isize)
                    as *mut nes_apu_mmc5_square_t;
            (*sq).timer -= step_q8 as int32_t;
            if (*sq).timer <= 0 as int32_t {
                (*sq).duty_pos = (((*sq).duty_pos as ::core::ffi::c_uint)
                    .wrapping_sub(1 as ::core::ffi::c_uint)
                    & 0x7 as ::core::ffi::c_uint) as uint8_t;
                (*sq).timer += ((2 as uint32_t)
                    .wrapping_mul(((*sq).period as uint32_t).wrapping_add(1 as uint32_t))
                    << 8 as ::core::ffi::c_int) as int32_t;
            }
            (*sq).tick_acc = (*sq).tick_acc.wrapping_add(step_q8);
            while (*sq).tick_acc >= tick_q8 {
                (*sq).tick_acc = (*sq).tick_acc.wrapping_sub(tick_q8);
                mmc5_square_tick(a, ch);
            }
            ch = ch.wrapping_add(1);
        }
        let sq1: int32_t = mmc5_square_output(a, 0 as uint8_t) as int32_t
            * (*a).mmc5_square[0 as ::core::ffi::c_int as usize].volume as int32_t;
        let sq2: int32_t = mmc5_square_output(a, 1 as uint8_t) as int32_t
            * (*a).mmc5_square[1 as ::core::ffi::c_int as usize].volume as int32_t;
        let squares: int32_t = (sq1 + sq2) * 247 as int32_t / 128 as int32_t;
        let pcm: int32_t = (*a).mmc5_pcm_output as int32_t / 2 as int32_t;
        let level: int32_t = -(squares + pcm);
        let mixed: int32_t = *buffer
            .offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize)
            as int32_t
            + level;
        *buffer.offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize) =
            (if mixed < 0 as int32_t {
                0 as int32_t
            } else if mixed > 255 as int32_t {
                255 as int32_t
            } else {
                mixed
            }) as uint8_t;
        i = i.wrapping_add(1);
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_init")
)]
pub unsafe extern "C" fn nes_apu_expansion_init(mut nes: *mut nes_t) {
    nes_memset(
        &raw mut (*nes).nes_apu.exp_audio.vrc7 as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<vrc7_t>() as size_t,
    );
    let mut a: *mut nes_apu_exp_t = &raw mut (*nes).nes_apu.exp_audio;
    nes_memset(
        a as *mut ::core::ffi::c_void,
        0 as ::core::ffi::c_int,
        ::core::mem::size_of::<nes_apu_exp_t>() as size_t,
    );
    (*a).vrc6_pulse[0 as ::core::ffi::c_int as usize].frequency = 1 as uint16_t;
    (*a).vrc6_pulse[1 as ::core::ffi::c_int as usize].frequency = 1 as uint16_t;
    (*a).vrc6_saw.frequency = 1 as uint16_t;
    (*a).vrc6_pulse[0 as ::core::ffi::c_int as usize].timer = 1 as ::core::ffi::c_int as int32_t;
    (*a).vrc6_pulse[1 as ::core::ffi::c_int as usize].timer = 1 as ::core::ffi::c_int as int32_t;
    (*a).vrc6_saw.timer = 1 as ::core::ffi::c_int as int32_t;
    (*a).n163_current_channel = 7 as int8_t;
    s5b_build_volume_lut(a);
}
static mut vrc7_sine: [int16_t; 256] = [
    101 as ::core::ffi::c_int as int16_t,
    302 as ::core::ffi::c_int as int16_t,
    503 as ::core::ffi::c_int as int16_t,
    704 as ::core::ffi::c_int as int16_t,
    905 as ::core::ffi::c_int as int16_t,
    1106 as ::core::ffi::c_int as int16_t,
    1307 as ::core::ffi::c_int as int16_t,
    1507 as ::core::ffi::c_int as int16_t,
    1708 as ::core::ffi::c_int as int16_t,
    1909 as ::core::ffi::c_int as int16_t,
    2110 as ::core::ffi::c_int as int16_t,
    2310 as ::core::ffi::c_int as int16_t,
    2511 as ::core::ffi::c_int as int16_t,
    2711 as ::core::ffi::c_int as int16_t,
    2911 as ::core::ffi::c_int as int16_t,
    3112 as ::core::ffi::c_int as int16_t,
    3312 as ::core::ffi::c_int as int16_t,
    3512 as ::core::ffi::c_int as int16_t,
    3712 as ::core::ffi::c_int as int16_t,
    3911 as ::core::ffi::c_int as int16_t,
    4111 as ::core::ffi::c_int as int16_t,
    4310 as ::core::ffi::c_int as int16_t,
    4509 as ::core::ffi::c_int as int16_t,
    4708 as ::core::ffi::c_int as int16_t,
    4907 as ::core::ffi::c_int as int16_t,
    5106 as ::core::ffi::c_int as int16_t,
    5305 as ::core::ffi::c_int as int16_t,
    5503 as ::core::ffi::c_int as int16_t,
    5701 as ::core::ffi::c_int as int16_t,
    5899 as ::core::ffi::c_int as int16_t,
    6096 as ::core::ffi::c_int as int16_t,
    6294 as ::core::ffi::c_int as int16_t,
    6491 as ::core::ffi::c_int as int16_t,
    6688 as ::core::ffi::c_int as int16_t,
    6885 as ::core::ffi::c_int as int16_t,
    7081 as ::core::ffi::c_int as int16_t,
    7277 as ::core::ffi::c_int as int16_t,
    7473 as ::core::ffi::c_int as int16_t,
    7669 as ::core::ffi::c_int as int16_t,
    7864 as ::core::ffi::c_int as int16_t,
    8059 as ::core::ffi::c_int as int16_t,
    8254 as ::core::ffi::c_int as int16_t,
    8448 as ::core::ffi::c_int as int16_t,
    8642 as ::core::ffi::c_int as int16_t,
    8836 as ::core::ffi::c_int as int16_t,
    9030 as ::core::ffi::c_int as int16_t,
    9223 as ::core::ffi::c_int as int16_t,
    9416 as ::core::ffi::c_int as int16_t,
    9608 as ::core::ffi::c_int as int16_t,
    9800 as ::core::ffi::c_int as int16_t,
    9992 as ::core::ffi::c_int as int16_t,
    10183 as ::core::ffi::c_int as int16_t,
    10374 as ::core::ffi::c_int as int16_t,
    10564 as ::core::ffi::c_int as int16_t,
    10754 as ::core::ffi::c_int as int16_t,
    10944 as ::core::ffi::c_int as int16_t,
    11133 as ::core::ffi::c_int as int16_t,
    11322 as ::core::ffi::c_int as int16_t,
    11511 as ::core::ffi::c_int as int16_t,
    11699 as ::core::ffi::c_int as int16_t,
    11886 as ::core::ffi::c_int as int16_t,
    12074 as ::core::ffi::c_int as int16_t,
    12260 as ::core::ffi::c_int as int16_t,
    12446 as ::core::ffi::c_int as int16_t,
    12632 as ::core::ffi::c_int as int16_t,
    12817 as ::core::ffi::c_int as int16_t,
    13002 as ::core::ffi::c_int as int16_t,
    13187 as ::core::ffi::c_int as int16_t,
    13370 as ::core::ffi::c_int as int16_t,
    13554 as ::core::ffi::c_int as int16_t,
    13736 as ::core::ffi::c_int as int16_t,
    13919 as ::core::ffi::c_int as int16_t,
    14101 as ::core::ffi::c_int as int16_t,
    14282 as ::core::ffi::c_int as int16_t,
    14462 as ::core::ffi::c_int as int16_t,
    14643 as ::core::ffi::c_int as int16_t,
    14822 as ::core::ffi::c_int as int16_t,
    15001 as ::core::ffi::c_int as int16_t,
    15180 as ::core::ffi::c_int as int16_t,
    15358 as ::core::ffi::c_int as int16_t,
    15535 as ::core::ffi::c_int as int16_t,
    15712 as ::core::ffi::c_int as int16_t,
    15888 as ::core::ffi::c_int as int16_t,
    16063 as ::core::ffi::c_int as int16_t,
    16238 as ::core::ffi::c_int as int16_t,
    16413 as ::core::ffi::c_int as int16_t,
    16586 as ::core::ffi::c_int as int16_t,
    16759 as ::core::ffi::c_int as int16_t,
    16932 as ::core::ffi::c_int as int16_t,
    17104 as ::core::ffi::c_int as int16_t,
    17275 as ::core::ffi::c_int as int16_t,
    17445 as ::core::ffi::c_int as int16_t,
    17615 as ::core::ffi::c_int as int16_t,
    17784 as ::core::ffi::c_int as int16_t,
    17953 as ::core::ffi::c_int as int16_t,
    18121 as ::core::ffi::c_int as int16_t,
    18288 as ::core::ffi::c_int as int16_t,
    18454 as ::core::ffi::c_int as int16_t,
    18620 as ::core::ffi::c_int as int16_t,
    18785 as ::core::ffi::c_int as int16_t,
    18950 as ::core::ffi::c_int as int16_t,
    19113 as ::core::ffi::c_int as int16_t,
    19276 as ::core::ffi::c_int as int16_t,
    19438 as ::core::ffi::c_int as int16_t,
    19600 as ::core::ffi::c_int as int16_t,
    19761 as ::core::ffi::c_int as int16_t,
    19921 as ::core::ffi::c_int as int16_t,
    20080 as ::core::ffi::c_int as int16_t,
    20238 as ::core::ffi::c_int as int16_t,
    20396 as ::core::ffi::c_int as int16_t,
    20553 as ::core::ffi::c_int as int16_t,
    20709 as ::core::ffi::c_int as int16_t,
    20865 as ::core::ffi::c_int as int16_t,
    21019 as ::core::ffi::c_int as int16_t,
    21173 as ::core::ffi::c_int as int16_t,
    21326 as ::core::ffi::c_int as int16_t,
    21479 as ::core::ffi::c_int as int16_t,
    21630 as ::core::ffi::c_int as int16_t,
    21781 as ::core::ffi::c_int as int16_t,
    21930 as ::core::ffi::c_int as int16_t,
    22079 as ::core::ffi::c_int as int16_t,
    22227 as ::core::ffi::c_int as int16_t,
    22375 as ::core::ffi::c_int as int16_t,
    22521 as ::core::ffi::c_int as int16_t,
    22667 as ::core::ffi::c_int as int16_t,
    22812 as ::core::ffi::c_int as int16_t,
    22956 as ::core::ffi::c_int as int16_t,
    23099 as ::core::ffi::c_int as int16_t,
    23241 as ::core::ffi::c_int as int16_t,
    23382 as ::core::ffi::c_int as int16_t,
    23522 as ::core::ffi::c_int as int16_t,
    23662 as ::core::ffi::c_int as int16_t,
    23801 as ::core::ffi::c_int as int16_t,
    23938 as ::core::ffi::c_int as int16_t,
    24075 as ::core::ffi::c_int as int16_t,
    24211 as ::core::ffi::c_int as int16_t,
    24346 as ::core::ffi::c_int as int16_t,
    24480 as ::core::ffi::c_int as int16_t,
    24613 as ::core::ffi::c_int as int16_t,
    24746 as ::core::ffi::c_int as int16_t,
    24877 as ::core::ffi::c_int as int16_t,
    25007 as ::core::ffi::c_int as int16_t,
    25137 as ::core::ffi::c_int as int16_t,
    25265 as ::core::ffi::c_int as int16_t,
    25393 as ::core::ffi::c_int as int16_t,
    25519 as ::core::ffi::c_int as int16_t,
    25645 as ::core::ffi::c_int as int16_t,
    25770 as ::core::ffi::c_int as int16_t,
    25893 as ::core::ffi::c_int as int16_t,
    26016 as ::core::ffi::c_int as int16_t,
    26138 as ::core::ffi::c_int as int16_t,
    26259 as ::core::ffi::c_int as int16_t,
    26378 as ::core::ffi::c_int as int16_t,
    26497 as ::core::ffi::c_int as int16_t,
    26615 as ::core::ffi::c_int as int16_t,
    26732 as ::core::ffi::c_int as int16_t,
    26848 as ::core::ffi::c_int as int16_t,
    26962 as ::core::ffi::c_int as int16_t,
    27076 as ::core::ffi::c_int as int16_t,
    27189 as ::core::ffi::c_int as int16_t,
    27300 as ::core::ffi::c_int as int16_t,
    27411 as ::core::ffi::c_int as int16_t,
    27521 as ::core::ffi::c_int as int16_t,
    27629 as ::core::ffi::c_int as int16_t,
    27737 as ::core::ffi::c_int as int16_t,
    27843 as ::core::ffi::c_int as int16_t,
    27949 as ::core::ffi::c_int as int16_t,
    28053 as ::core::ffi::c_int as int16_t,
    28157 as ::core::ffi::c_int as int16_t,
    28259 as ::core::ffi::c_int as int16_t,
    28360 as ::core::ffi::c_int as int16_t,
    28460 as ::core::ffi::c_int as int16_t,
    28560 as ::core::ffi::c_int as int16_t,
    28658 as ::core::ffi::c_int as int16_t,
    28755 as ::core::ffi::c_int as int16_t,
    28850 as ::core::ffi::c_int as int16_t,
    28945 as ::core::ffi::c_int as int16_t,
    29039 as ::core::ffi::c_int as int16_t,
    29131 as ::core::ffi::c_int as int16_t,
    29223 as ::core::ffi::c_int as int16_t,
    29313 as ::core::ffi::c_int as int16_t,
    29403 as ::core::ffi::c_int as int16_t,
    29491 as ::core::ffi::c_int as int16_t,
    29578 as ::core::ffi::c_int as int16_t,
    29664 as ::core::ffi::c_int as int16_t,
    29749 as ::core::ffi::c_int as int16_t,
    29832 as ::core::ffi::c_int as int16_t,
    29915 as ::core::ffi::c_int as int16_t,
    29997 as ::core::ffi::c_int as int16_t,
    30077 as ::core::ffi::c_int as int16_t,
    30156 as ::core::ffi::c_int as int16_t,
    30234 as ::core::ffi::c_int as int16_t,
    30311 as ::core::ffi::c_int as int16_t,
    30387 as ::core::ffi::c_int as int16_t,
    30462 as ::core::ffi::c_int as int16_t,
    30535 as ::core::ffi::c_int as int16_t,
    30607 as ::core::ffi::c_int as int16_t,
    30679 as ::core::ffi::c_int as int16_t,
    30749 as ::core::ffi::c_int as int16_t,
    30818 as ::core::ffi::c_int as int16_t,
    30885 as ::core::ffi::c_int as int16_t,
    30952 as ::core::ffi::c_int as int16_t,
    31017 as ::core::ffi::c_int as int16_t,
    31082 as ::core::ffi::c_int as int16_t,
    31145 as ::core::ffi::c_int as int16_t,
    31206 as ::core::ffi::c_int as int16_t,
    31267 as ::core::ffi::c_int as int16_t,
    31327 as ::core::ffi::c_int as int16_t,
    31385 as ::core::ffi::c_int as int16_t,
    31442 as ::core::ffi::c_int as int16_t,
    31498 as ::core::ffi::c_int as int16_t,
    31553 as ::core::ffi::c_int as int16_t,
    31607 as ::core::ffi::c_int as int16_t,
    31659 as ::core::ffi::c_int as int16_t,
    31710 as ::core::ffi::c_int as int16_t,
    31760 as ::core::ffi::c_int as int16_t,
    31809 as ::core::ffi::c_int as int16_t,
    31857 as ::core::ffi::c_int as int16_t,
    31903 as ::core::ffi::c_int as int16_t,
    31949 as ::core::ffi::c_int as int16_t,
    31993 as ::core::ffi::c_int as int16_t,
    32036 as ::core::ffi::c_int as int16_t,
    32077 as ::core::ffi::c_int as int16_t,
    32118 as ::core::ffi::c_int as int16_t,
    32157 as ::core::ffi::c_int as int16_t,
    32195 as ::core::ffi::c_int as int16_t,
    32232 as ::core::ffi::c_int as int16_t,
    32267 as ::core::ffi::c_int as int16_t,
    32302 as ::core::ffi::c_int as int16_t,
    32335 as ::core::ffi::c_int as int16_t,
    32367 as ::core::ffi::c_int as int16_t,
    32397 as ::core::ffi::c_int as int16_t,
    32427 as ::core::ffi::c_int as int16_t,
    32455 as ::core::ffi::c_int as int16_t,
    32482 as ::core::ffi::c_int as int16_t,
    32508 as ::core::ffi::c_int as int16_t,
    32533 as ::core::ffi::c_int as int16_t,
    32556 as ::core::ffi::c_int as int16_t,
    32578 as ::core::ffi::c_int as int16_t,
    32599 as ::core::ffi::c_int as int16_t,
    32619 as ::core::ffi::c_int as int16_t,
    32637 as ::core::ffi::c_int as int16_t,
    32655 as ::core::ffi::c_int as int16_t,
    32671 as ::core::ffi::c_int as int16_t,
    32685 as ::core::ffi::c_int as int16_t,
    32699 as ::core::ffi::c_int as int16_t,
    32711 as ::core::ffi::c_int as int16_t,
    32722 as ::core::ffi::c_int as int16_t,
    32732 as ::core::ffi::c_int as int16_t,
    32741 as ::core::ffi::c_int as int16_t,
    32748 as ::core::ffi::c_int as int16_t,
    32755 as ::core::ffi::c_int as int16_t,
    32759 as ::core::ffi::c_int as int16_t,
    32763 as ::core::ffi::c_int as int16_t,
    32766 as ::core::ffi::c_int as int16_t,
    32767 as ::core::ffi::c_int as int16_t,
];
static mut vrc7_patch_rom: [[uint8_t; 8]; 15] = [
    [
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x3 as ::core::ffi::c_int as uint8_t,
        0x21 as ::core::ffi::c_int as uint8_t,
        0x5 as ::core::ffi::c_int as uint8_t,
        0x6 as ::core::ffi::c_int as uint8_t,
        0xe8 as ::core::ffi::c_int as uint8_t,
        0x81 as ::core::ffi::c_int as uint8_t,
        0x42 as ::core::ffi::c_int as uint8_t,
        0x27 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x13 as ::core::ffi::c_int as uint8_t,
        0x41 as ::core::ffi::c_int as uint8_t,
        0x14 as ::core::ffi::c_int as uint8_t,
        0xd as ::core::ffi::c_int as uint8_t,
        0xd8 as ::core::ffi::c_int as uint8_t,
        0xf6 as ::core::ffi::c_int as uint8_t,
        0x23 as ::core::ffi::c_int as uint8_t,
        0x12 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x11 as ::core::ffi::c_int as uint8_t,
        0x11 as ::core::ffi::c_int as uint8_t,
        0x8 as ::core::ffi::c_int as uint8_t,
        0x8 as ::core::ffi::c_int as uint8_t,
        0xfa as ::core::ffi::c_int as uint8_t,
        0xb2 as ::core::ffi::c_int as uint8_t,
        0x20 as ::core::ffi::c_int as uint8_t,
        0x12 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x31 as ::core::ffi::c_int as uint8_t,
        0x61 as ::core::ffi::c_int as uint8_t,
        0xc as ::core::ffi::c_int as uint8_t,
        0x7 as ::core::ffi::c_int as uint8_t,
        0xa8 as ::core::ffi::c_int as uint8_t,
        0x64 as ::core::ffi::c_int as uint8_t,
        0x61 as ::core::ffi::c_int as uint8_t,
        0x27 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x32 as ::core::ffi::c_int as uint8_t,
        0x21 as ::core::ffi::c_int as uint8_t,
        0x1e as ::core::ffi::c_int as uint8_t,
        0x6 as ::core::ffi::c_int as uint8_t,
        0xe1 as ::core::ffi::c_int as uint8_t,
        0x76 as ::core::ffi::c_int as uint8_t,
        0x1 as ::core::ffi::c_int as uint8_t,
        0x28 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x2 as ::core::ffi::c_int as uint8_t,
        0x1 as ::core::ffi::c_int as uint8_t,
        0x6 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0xa3 as ::core::ffi::c_int as uint8_t,
        0xe2 as ::core::ffi::c_int as uint8_t,
        0xf4 as ::core::ffi::c_int as uint8_t,
        0xf4 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x21 as ::core::ffi::c_int as uint8_t,
        0x61 as ::core::ffi::c_int as uint8_t,
        0x1d as ::core::ffi::c_int as uint8_t,
        0x7 as ::core::ffi::c_int as uint8_t,
        0x82 as ::core::ffi::c_int as uint8_t,
        0x81 as ::core::ffi::c_int as uint8_t,
        0x11 as ::core::ffi::c_int as uint8_t,
        0x7 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x23 as ::core::ffi::c_int as uint8_t,
        0x21 as ::core::ffi::c_int as uint8_t,
        0x22 as ::core::ffi::c_int as uint8_t,
        0x17 as ::core::ffi::c_int as uint8_t,
        0xa2 as ::core::ffi::c_int as uint8_t,
        0x72 as ::core::ffi::c_int as uint8_t,
        0x1 as ::core::ffi::c_int as uint8_t,
        0x17 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x35 as ::core::ffi::c_int as uint8_t,
        0x11 as ::core::ffi::c_int as uint8_t,
        0x25 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0x40 as ::core::ffi::c_int as uint8_t,
        0x73 as ::core::ffi::c_int as uint8_t,
        0x72 as ::core::ffi::c_int as uint8_t,
        0x1 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0xb5 as ::core::ffi::c_int as uint8_t,
        0x1 as ::core::ffi::c_int as uint8_t,
        0xf as ::core::ffi::c_int as uint8_t,
        0xf as ::core::ffi::c_int as uint8_t,
        0xa8 as ::core::ffi::c_int as uint8_t,
        0xa5 as ::core::ffi::c_int as uint8_t,
        0x51 as ::core::ffi::c_int as uint8_t,
        0x2 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x17 as ::core::ffi::c_int as uint8_t,
        0xc1 as ::core::ffi::c_int as uint8_t,
        0x24 as ::core::ffi::c_int as uint8_t,
        0x7 as ::core::ffi::c_int as uint8_t,
        0xf8 as ::core::ffi::c_int as uint8_t,
        0xf8 as ::core::ffi::c_int as uint8_t,
        0x22 as ::core::ffi::c_int as uint8_t,
        0x12 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x71 as ::core::ffi::c_int as uint8_t,
        0x23 as ::core::ffi::c_int as uint8_t,
        0x11 as ::core::ffi::c_int as uint8_t,
        0x6 as ::core::ffi::c_int as uint8_t,
        0x65 as ::core::ffi::c_int as uint8_t,
        0x74 as ::core::ffi::c_int as uint8_t,
        0x18 as ::core::ffi::c_int as uint8_t,
        0x16 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x1 as ::core::ffi::c_int as uint8_t,
        0x2 as ::core::ffi::c_int as uint8_t,
        0xd3 as ::core::ffi::c_int as uint8_t,
        0x5 as ::core::ffi::c_int as uint8_t,
        0xc9 as ::core::ffi::c_int as uint8_t,
        0x95 as ::core::ffi::c_int as uint8_t,
        0x3 as ::core::ffi::c_int as uint8_t,
        0x2 as ::core::ffi::c_int as uint8_t,
    ],
    [
        0x61 as ::core::ffi::c_int as uint8_t,
        0x63 as ::core::ffi::c_int as uint8_t,
        0xc as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0x94 as ::core::ffi::c_int as uint8_t,
        0xc0 as ::core::ffi::c_int as uint8_t,
        0x33 as ::core::ffi::c_int as uint8_t,
        0xf6 as ::core::ffi::c_int as uint8_t,
    ],
];
pub const VRC7_EG_OFF: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const VRC7_EG_ATTACK: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const VRC7_EG_DECAY: ::core::ffi::c_int = 2;
pub const VRC7_EG_SUSTAIN: ::core::ffi::c_int = 3;
pub const VRC7_EG_RELEASE: ::core::ffi::c_int = 4 as ::core::ffi::c_int;
static mut vrc7_eg_shift: [uint8_t; 16] = [
    14 as ::core::ffi::c_int as uint8_t,
    13 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    11 as ::core::ffi::c_int as uint8_t,
    10 as ::core::ffi::c_int as uint8_t,
    9 as ::core::ffi::c_int as uint8_t,
    9 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    7 as ::core::ffi::c_int as uint8_t,
    6 as ::core::ffi::c_int as uint8_t,
    5 as ::core::ffi::c_int as uint8_t,
    4 as ::core::ffi::c_int as uint8_t,
    3 as ::core::ffi::c_int as uint8_t,
    2 as ::core::ffi::c_int as uint8_t,
    1 as ::core::ffi::c_int as uint8_t,
];
static mut vrc7_mul_x2: [uint8_t; 16] = [
    1 as ::core::ffi::c_int as uint8_t,
    2 as ::core::ffi::c_int as uint8_t,
    4 as ::core::ffi::c_int as uint8_t,
    6 as ::core::ffi::c_int as uint8_t,
    8 as ::core::ffi::c_int as uint8_t,
    10 as ::core::ffi::c_int as uint8_t,
    12 as ::core::ffi::c_int as uint8_t,
    14 as ::core::ffi::c_int as uint8_t,
    16 as ::core::ffi::c_int as uint8_t,
    18 as ::core::ffi::c_int as uint8_t,
    20 as ::core::ffi::c_int as uint8_t,
    20 as ::core::ffi::c_int as uint8_t,
    24 as ::core::ffi::c_int as uint8_t,
    24 as ::core::ffi::c_int as uint8_t,
    30 as ::core::ffi::c_int as uint8_t,
    30 as ::core::ffi::c_int as uint8_t,
];
#[inline]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sine_at")
)]
unsafe extern "C" fn vrc7_sine_at(mut index: uint32_t) -> int16_t {
    let quad: uint8_t = (index >> 8 as ::core::ffi::c_int & 3 as uint32_t) as uint8_t;
    let pos: uint8_t = (index & 0xff as uint32_t) as uint8_t;
    let s: int16_t = vrc7_sine[(if quad as ::core::ffi::c_uint & 1 as ::core::ffi::c_uint != 0 {
        (0xff as ::core::ffi::c_uint).wrapping_sub(pos as ::core::ffi::c_uint) as uint8_t
            as ::core::ffi::c_int
    } else {
        pos as ::core::ffi::c_int
    }) as usize];
    return (if quad as ::core::ffi::c_uint & 2 as ::core::ffi::c_uint != 0 {
        -(s as ::core::ffi::c_int) as int16_t as ::core::ffi::c_int
    } else {
        s as ::core::ffi::c_int
    }) as int16_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_decode")
)]
unsafe extern "C" fn vrc7_decode(mut dump: *const uint8_t, mut s: *mut vrc7_slot_t) {
    (*s).mul = (*dump.offset(0 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    (*s).tl = (*dump.offset(1 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0x3f as ::core::ffi::c_uint) as uint8_t;
    (*s).ar = ((*dump.offset(2 as ::core::ffi::c_int as isize) as ::core::ffi::c_int
        >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    (*s).dr = (*dump.offset(2 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    (*s).sl = ((*dump.offset(3 as ::core::ffi::c_int as isize) as ::core::ffi::c_int
        >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    (*s).rr = (*dump.offset(3 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0xf as ::core::ffi::c_uint) as uint8_t;
    (*s).am = (*dump.offset(0 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0x80 as ::core::ffi::c_uint
        != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
    (*s).vib = (*dump.offset(0 as ::core::ffi::c_int as isize) as ::core::ffi::c_uint
        & 0x40 as ::core::ffi::c_uint
        != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_set_instrument")
)]
unsafe extern "C" fn vrc7_set_instrument(mut v: *mut vrc7_t, mut ch: uint8_t, mut inst: uint8_t) {
    let mut d: *const uint8_t = if inst as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        &raw mut (*v).inst_dump as *mut uint8_t as *const uint8_t
    } else {
        &raw const *(&raw const vrc7_patch_rom as *const [uint8_t; 8])
            .offset((inst as ::core::ffi::c_uint).wrapping_sub(1 as ::core::ffi::c_uint) as isize)
            as *const uint8_t
    };
    vrc7_decode(
        d.offset(0 as ::core::ffi::c_int as isize) as *const uint8_t,
        (&raw mut (*v).slot as *mut vrc7_slot_t)
            .offset((ch as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as isize)
            as *mut vrc7_slot_t,
    );
    vrc7_decode(
        d.offset(4 as ::core::ffi::c_int as isize) as *const uint8_t,
        (&raw mut (*v).slot as *mut vrc7_slot_t).offset(
            (ch as ::core::ffi::c_uint)
                .wrapping_mul(2 as ::core::ffi::c_uint)
                .wrapping_add(1 as ::core::ffi::c_uint) as isize,
        ) as *mut vrc7_slot_t,
    );
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_update_inc")
)]
unsafe extern "C" fn vrc7_update_inc(mut v: *mut vrc7_t, mut ch: uint8_t) {
    let ctl: uint8_t =
        (*v).reg[(0x20 as ::core::ffi::c_uint).wrapping_add(ch as ::core::ffi::c_uint) as usize];
    let fnum: uint16_t = (((ctl as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint) as uint16_t
        as ::core::ffi::c_int)
        << 8 as ::core::ffi::c_int
        | (*v).reg[(0x10 as ::core::ffi::c_uint).wrapping_add(ch as ::core::ffi::c_uint) as usize]
            as ::core::ffi::c_int) as uint16_t;
    let blk: uint8_t = ((ctl as ::core::ffi::c_int >> 1 as ::core::ffi::c_int)
        as ::core::ffi::c_uint
        & 0x7 as ::core::ffi::c_uint) as uint8_t;
    let steps: uint32_t = (((fnum as uint64_t) << blk as ::core::ffi::c_int)
        .wrapping_mul(73871 as uint64_t)
        >> 10 as ::core::ffi::c_int) as uint32_t;
    (*v).slot[(ch as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as usize].inc =
        steps;
    (*v).slot[(ch as ::core::ffi::c_uint)
        .wrapping_mul(2 as ::core::ffi::c_uint)
        .wrapping_add(1 as ::core::ffi::c_uint) as usize]
        .inc = steps;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_key_on")
)]
unsafe extern "C" fn vrc7_key_on(mut v: *mut vrc7_t, mut ch: uint8_t, mut on: uint8_t) {
    let mut m: *mut vrc7_slot_t = (&raw mut (*v).slot as *mut vrc7_slot_t)
        .offset((ch as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as isize)
        as *mut vrc7_slot_t;
    let mut c: *mut vrc7_slot_t = (&raw mut (*v).slot as *mut vrc7_slot_t).offset(
        (ch as ::core::ffi::c_uint)
            .wrapping_mul(2 as ::core::ffi::c_uint)
            .wrapping_add(1 as ::core::ffi::c_uint) as isize,
    ) as *mut vrc7_slot_t;
    if on != 0 {
        (*c).key = 1 as uint8_t;
        (*m).key = (*c).key;
        (*c).eg_state = VRC7_EG_ATTACK as uint8_t;
        (*m).eg_state = (*c).eg_state;
        if (*m).eg as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
            (*m).eg = 1 as uint16_t;
        }
        if (*c).eg as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
            (*c).eg = 1 as uint16_t;
        }
        (*v).key_status = ((*v).key_status as ::core::ffi::c_int
            | ((1 as ::core::ffi::c_uint) << ch as ::core::ffi::c_int) as uint8_t
                as ::core::ffi::c_int) as uint8_t;
    } else {
        (*c).key = 0 as uint8_t;
        (*m).key = (*c).key;
        (*c).eg_state = VRC7_EG_RELEASE as uint8_t;
        (*m).eg_state = (*c).eg_state;
        (*v).key_status = ((*v).key_status as ::core::ffi::c_int
            & !((1 as ::core::ffi::c_uint) << ch as ::core::ffi::c_int) as uint8_t
                as ::core::ffi::c_int) as uint8_t;
    }
    (*v).active = ((*v).key_status as ::core::ffi::c_uint != 0 as ::core::ffi::c_uint)
        as ::core::ffi::c_int as uint8_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sustain_level")
)]
unsafe extern "C" fn vrc7_sustain_level(mut sl: uint8_t) -> uint16_t {
    return (0x3ff as ::core::ffi::c_uint).wrapping_sub(
        (sl as uint32_t)
            .wrapping_mul(0x3ff as uint32_t)
            .wrapping_div(15 as uint32_t)
            .wrapping_mul(3 as uint32_t)
            .wrapping_div(4 as uint32_t) as uint16_t as ::core::ffi::c_uint,
    ) as uint16_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_eg_tick")
)]
unsafe extern "C" fn vrc7_eg_tick(mut s: *mut vrc7_slot_t) {
    match (*s).eg_state as ::core::ffi::c_int {
        VRC7_EG_ATTACK => {
            if (*s).ar as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
                (*s).eg = 0x3ff as uint16_t;
                (*s).eg_state = VRC7_EG_DECAY as uint8_t;
            } else {
                (*s).eg = ((*s).eg as ::core::ffi::c_uint).wrapping_add(
                    ((0x3ff as ::core::ffi::c_uint).wrapping_sub((*s).eg as ::core::ffi::c_uint)
                        >> vrc7_eg_shift[(*s).ar as usize] as ::core::ffi::c_int)
                        .wrapping_add(1 as ::core::ffi::c_uint),
                ) as uint16_t;
                if (*s).eg as ::core::ffi::c_uint >= 0x3ff as ::core::ffi::c_uint {
                    (*s).eg = 0x3ff as uint16_t;
                    (*s).eg_state = VRC7_EG_DECAY as uint8_t;
                }
            }
        }
        VRC7_EG_DECAY => {
            let target: uint16_t = vrc7_sustain_level((*s).sl) as uint16_t;
            if (*s).eg as ::core::ffi::c_int > target as ::core::ffi::c_int {
                (*s).eg = ((*s).eg as ::core::ffi::c_uint).wrapping_sub(
                    (((*s).eg as ::core::ffi::c_int - target as ::core::ffi::c_int
                        >> vrc7_eg_shift[(*s).dr as usize] as ::core::ffi::c_int)
                        as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint),
                ) as uint16_t;
            }
            if (*s).eg as ::core::ffi::c_int <= target as ::core::ffi::c_int {
                (*s).eg = target;
                (*s).eg_state = VRC7_EG_SUSTAIN as uint8_t;
            }
        }
        VRC7_EG_SUSTAIN => {
            if (*s).key == 0 {
                (*s).eg_state = VRC7_EG_RELEASE as uint8_t;
            }
        }
        VRC7_EG_RELEASE | _ => {
            if (*s).eg as ::core::ffi::c_uint > 1 as ::core::ffi::c_uint {
                (*s).eg = ((*s).eg as ::core::ffi::c_uint).wrapping_sub(
                    (((*s).eg as ::core::ffi::c_int
                        >> vrc7_eg_shift[(*s).rr as usize] as ::core::ffi::c_int)
                        as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint),
                ) as uint16_t;
            } else {
                (*s).eg = 0 as uint16_t;
                (*s).eg_state = VRC7_EG_OFF as uint8_t;
            }
        }
    };
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.vrc7_sample")
)]
unsafe extern "C" fn vrc7_sample(mut v: *mut vrc7_t) -> int16_t {
    let mut acc: int32_t = 0 as int32_t;
    let mut ch: uint8_t = 0 as uint8_t;
    while (ch as ::core::ffi::c_int) < VRC7_CHANNELS {
        if !(((*v).key_status as ::core::ffi::c_int
            & ((1 as ::core::ffi::c_uint) << ch as ::core::ffi::c_int) as uint8_t
                as ::core::ffi::c_int) as ::core::ffi::c_uint
            == 0 as ::core::ffi::c_uint)
        {
            let mut m: *mut vrc7_slot_t = (&raw mut (*v).slot as *mut vrc7_slot_t)
                .offset((ch as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as isize)
                as *mut vrc7_slot_t;
            let mut c: *mut vrc7_slot_t = (&raw mut (*v).slot as *mut vrc7_slot_t).offset(
                (ch as ::core::ffi::c_uint)
                    .wrapping_mul(2 as ::core::ffi::c_uint)
                    .wrapping_add(1 as ::core::ffi::c_uint) as isize,
            ) as *mut vrc7_slot_t;
            let mut mod_0: int32_t =
                vrc7_sine_at((*m).phase >> 16 as ::core::ffi::c_int & 0x3ff as uint32_t) as int32_t;
            let mut gain: int32_t =
                ((*m).eg as ::core::ffi::c_int >> 2 as ::core::ffi::c_int) as int32_t;
            gain = gain
                * (64 as ::core::ffi::c_uint).wrapping_sub((*m).tl as ::core::ffi::c_uint)
                    as int32_t
                >> 6 as ::core::ffi::c_int;
            mod_0 = mod_0 * gain >> 8 as ::core::ffi::c_int;
            let mut idx: int32_t = ((*c).phase >> 16 as ::core::ffi::c_int & 0x3ff as uint32_t)
                as int32_t
                + (mod_0 >> 6 as ::core::ffi::c_int);
            let mut car: int32_t = vrc7_sine_at(idx as uint32_t & 0x3ff as uint32_t) as int32_t;
            gain = ((*c).eg as ::core::ffi::c_int >> 2 as ::core::ffi::c_int) as int32_t;
            gain = gain
                * (64 as ::core::ffi::c_uint).wrapping_sub((*c).tl as ::core::ffi::c_uint)
                    as int32_t
                >> 6 as ::core::ffi::c_int;
            car = car * gain >> 8 as ::core::ffi::c_int;
            acc += car
                * (16 as ::core::ffi::c_uint)
                    .wrapping_sub((*v).volume[ch as usize] as ::core::ffi::c_uint)
                    as int32_t
                >> 4 as ::core::ffi::c_int;
            (*m).phase = (*m).phase.wrapping_add(
                (*m).inc
                    .wrapping_mul(vrc7_mul_x2[(*m).mul as usize] as uint32_t)
                    >> 1 as ::core::ffi::c_int,
            );
            (*c).phase = (*c).phase.wrapping_add(
                (*c).inc
                    .wrapping_mul(vrc7_mul_x2[(*c).mul as usize] as uint32_t)
                    >> 1 as ::core::ffi::c_int,
            );
        }
        ch = ch.wrapping_add(1);
    }
    return (acc >> 6 as ::core::ffi::c_int) as int16_t;
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_exp_vrc7_write")
)]
unsafe extern "C" fn nes_exp_vrc7_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut v: *mut vrc7_t = &raw mut (*nes).nes_apu.exp_audio.vrc7;
    match address as ::core::ffi::c_uint & 0xf030 as ::core::ffi::c_uint {
        36880 => {
            (*v).current_reg = data;
            return;
        }
        36912 => {}
        57344 => {
            (*v).muted = (data as ::core::ffi::c_uint & 0x40 as ::core::ffi::c_uint
                != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int
                as uint8_t;
            return;
        }
        _ => return,
    }
    if (*v).muted != 0 {
        return;
    }
    let reg: uint8_t =
        ((*v).current_reg as ::core::ffi::c_uint & 0x3f as ::core::ffi::c_uint) as uint8_t;
    (*v).reg[reg as usize] = data;
    if reg as ::core::ffi::c_uint <= 0x7 as ::core::ffi::c_uint {
        (*v).inst_dump[reg as usize] = data;
        let mut ch: uint8_t = 0 as uint8_t;
        while (ch as ::core::ffi::c_int) < VRC7_CHANNELS {
            if ((*v).reg
                [(0x30 as ::core::ffi::c_uint).wrapping_add(ch as ::core::ffi::c_uint) as usize]
                as ::core::ffi::c_int
                >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
                & 0xf as ::core::ffi::c_uint
                == 0 as ::core::ffi::c_uint
            {
                vrc7_set_instrument(v, ch, 0 as uint8_t);
            }
            ch = ch.wrapping_add(1);
        }
    } else if reg as ::core::ffi::c_uint >= 0x30 as ::core::ffi::c_uint
        && reg as ::core::ffi::c_uint <= 0x38 as ::core::ffi::c_uint
    {
        let ch_0: uint8_t =
            (reg as ::core::ffi::c_uint).wrapping_sub(0x30 as ::core::ffi::c_uint) as uint8_t;
        (*v).volume[ch_0 as usize] =
            (data as ::core::ffi::c_uint & 0xf as ::core::ffi::c_uint) as uint8_t;
        vrc7_set_instrument(
            v,
            ch_0,
            ((data as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as ::core::ffi::c_uint
                & 0xf as ::core::ffi::c_uint) as uint8_t,
        );
    } else if reg as ::core::ffi::c_uint >= 0x10 as ::core::ffi::c_uint
        && reg as ::core::ffi::c_uint <= 0x18 as ::core::ffi::c_uint
    {
        vrc7_update_inc(
            v,
            (reg as ::core::ffi::c_uint).wrapping_sub(0x10 as ::core::ffi::c_uint) as uint8_t,
        );
    } else if reg as ::core::ffi::c_uint >= 0x20 as ::core::ffi::c_uint
        && reg as ::core::ffi::c_uint <= 0x28 as ::core::ffi::c_uint
    {
        let ch_1: uint8_t =
            (reg as ::core::ffi::c_uint).wrapping_sub(0x20 as ::core::ffi::c_uint) as uint8_t;
        vrc7_update_inc(v, ch_1);
        vrc7_key_on(
            v,
            ch_1,
            (data as ::core::ffi::c_uint & 0x10 as ::core::ffi::c_uint != 0 as ::core::ffi::c_uint)
                as ::core::ffi::c_int as uint8_t,
        );
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_exp_vrc7_render")
)]
unsafe extern "C" fn nes_exp_vrc7_render(
    mut nes: *mut nes_t,
    mut buffer: *mut uint8_t,
    mut start: uint16_t,
    mut count: uint16_t,
    mut step_q8: uint32_t,
) {
    let mut v: *mut vrc7_t = &raw mut (*nes).nes_apu.exp_audio.vrc7;
    if (*v).active as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint {
        return;
    }
    let eg_need: uint32_t = (256 as uint32_t)
        .wrapping_mul(4 as uint32_t)
        .wrapping_mul(44100 as uint32_t)
        .wrapping_div(49716 as uint32_t);
    let mut i: uint16_t = 0 as uint16_t;
    while (i as ::core::ffi::c_int) < count as ::core::ffi::c_int {
        let level: int16_t = vrc7_sample(v) as int16_t;
        let mut mixed: int32_t = *buffer
            .offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize)
            as int32_t
            + (level as int32_t >> 4 as ::core::ffi::c_int);
        if mixed > 255 as int32_t {
            mixed = 255 as ::core::ffi::c_int as int32_t;
        } else if mixed < 0 as int32_t {
            mixed = 0 as ::core::ffi::c_int as int32_t;
        }
        *buffer.offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize) =
            mixed as uint8_t;
        (*v).eg_acc = ((*v).eg_acc as ::core::ffi::c_uint).wrapping_add(256 as ::core::ffi::c_uint)
            as uint32_t as uint32_t;
        if (*v).eg_acc >= eg_need {
            (*v).eg_acc = (*v).eg_acc.wrapping_sub(eg_need);
            let mut ch: uint8_t = 0 as uint8_t;
            while (ch as ::core::ffi::c_int) < VRC7_CHANNELS {
                if !(((*v).key_status as ::core::ffi::c_int
                    & ((1 as ::core::ffi::c_uint) << ch as ::core::ffi::c_int) as uint8_t
                        as ::core::ffi::c_int) as ::core::ffi::c_uint
                    == 0 as ::core::ffi::c_uint)
                {
                    vrc7_eg_tick((&raw mut (*v).slot as *mut vrc7_slot_t).offset(
                        (ch as ::core::ffi::c_uint).wrapping_mul(2 as ::core::ffi::c_uint) as isize,
                    ) as *mut vrc7_slot_t);
                    vrc7_eg_tick(
                        (&raw mut (*v).slot as *mut vrc7_slot_t).offset(
                            (ch as ::core::ffi::c_uint)
                                .wrapping_mul(2 as ::core::ffi::c_uint)
                                .wrapping_add(1 as ::core::ffi::c_uint)
                                as isize,
                        ) as *mut vrc7_slot_t,
                    );
                }
                ch = ch.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_write")
)]
pub unsafe extern "C" fn nes_apu_expansion_write(
    mut nes: *mut nes_t,
    mut address: uint16_t,
    mut data: uint8_t,
) {
    let mut a: *mut nes_apu_exp_t = &raw mut (*nes).nes_apu.exp_audio;
    match (*nes).nes_mapper.mapper_audio as ::core::ffi::c_int {
        NES_APU_EXP_VRC6 => match address as ::core::ffi::c_uint & 0xf003 as ::core::ffi::c_uint {
            36864 | 36865 | 36866 => {
                vrc6_pulse_write(a, 0 as uint8_t, address, data);
            }
            36867 => {
                (*a).vrc6_halt = (data as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t;
                (*a).vrc6_shift = (if data as ::core::ffi::c_uint & 0x4 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint
                {
                    8 as ::core::ffi::c_uint
                } else if data as ::core::ffi::c_uint & 0x2 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint
                {
                    4 as ::core::ffi::c_uint
                } else {
                    0 as ::core::ffi::c_uint
                }) as uint8_t;
            }
            40960 | 40961 | 40962 => {
                vrc6_pulse_write(a, 1 as uint8_t, address, data);
            }
            45056 | 45057 | 45058 => {
                vrc6_saw_write(a, address, data);
            }
            _ => {}
        },
        NES_APU_EXP_N163 => match address as ::core::ffi::c_uint & 0xf800 as ::core::ffi::c_uint {
            18432 => {
                (*a).n163_ram[((*a).n163_ram_position as ::core::ffi::c_uint
                    & 0x7f as ::core::ffi::c_uint) as usize] = data;
                if (*a).n163_auto_increment != 0 {
                    (*a).n163_ram_position = (((*a).n163_ram_position as ::core::ffi::c_uint)
                        .wrapping_add(1 as ::core::ffi::c_uint)
                        & 0x7f as ::core::ffi::c_uint)
                        as uint8_t;
                }
            }
            57344 => {
                (*a).n163_disable = (data as ::core::ffi::c_uint & 0x40 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t;
            }
            63488 => {
                (*a).n163_ram_position =
                    (data as ::core::ffi::c_uint & 0x7f as ::core::ffi::c_uint) as uint8_t;
                (*a).n163_auto_increment = (data as ::core::ffi::c_uint
                    & 0x80 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t;
            }
            _ => {}
        },
        NES_APU_EXP_S5B => match address as ::core::ffi::c_uint & 0xe000 as ::core::ffi::c_uint {
            49152 => {
                (*a).s5b_current_register = data;
            }
            57344 => {
                if (*a).s5b_current_register as ::core::ffi::c_uint <= 0xf as ::core::ffi::c_uint {
                    (*a).s5b_regs[(*a).s5b_current_register as usize] = data;
                }
            }
            _ => {}
        },
        NES_APU_EXP_VRC7 => {
            nes_exp_vrc7_write(nes, address, data);
        }
        NES_APU_EXP_MMC5 => match address as ::core::ffi::c_int {
            20480 | 20481 | 20482 | 20483 => {
                mmc5_square_write(a, 0 as uint8_t, address, data);
            }
            20484 | 20485 | 20486 | 20487 => {
                mmc5_square_write(a, 1 as uint8_t, address, data);
            }
            20496 => {
                (*a).mmc5_pcm_read_mode = (data as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t;
                (*a).mmc5_pcm_irq_enabled = (data as ::core::ffi::c_uint
                    & 0x80 as ::core::ffi::c_uint
                    != 0 as ::core::ffi::c_uint)
                    as ::core::ffi::c_int as uint8_t;
            }
            20497 => {
                if (*a).mmc5_pcm_read_mode == 0
                    && data as ::core::ffi::c_uint != 0 as ::core::ffi::c_uint
                {
                    (*a).mmc5_pcm_output = data;
                }
            }
            20501 => {
                (*a).mmc5_square[0 as ::core::ffi::c_int as usize].enabled =
                    (data as ::core::ffi::c_uint & 0x1 as ::core::ffi::c_uint
                        != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int
                        as uint8_t;
                (*a).mmc5_square[1 as ::core::ffi::c_int as usize].enabled =
                    (data as ::core::ffi::c_uint & 0x2 as ::core::ffi::c_uint
                        != 0 as ::core::ffi::c_uint) as ::core::ffi::c_int
                        as uint8_t;
                if (*a).mmc5_square[0 as ::core::ffi::c_int as usize].enabled == 0 {
                    (*a).mmc5_square[0 as ::core::ffi::c_int as usize].length_counter =
                        0 as uint8_t;
                }
                if (*a).mmc5_square[1 as ::core::ffi::c_int as usize].enabled == 0 {
                    (*a).mmc5_square[1 as ::core::ffi::c_int as usize].length_counter =
                        0 as uint8_t;
                }
            }
            _ => {}
        },
        _ => {}
    };
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_read")
)]
pub unsafe extern "C" fn nes_apu_expansion_read(
    mut nes: *mut nes_t,
    mut address: uint16_t,
) -> uint8_t {
    let mut a: *mut nes_apu_exp_t = &raw mut (*nes).nes_apu.exp_audio;
    if (*nes).nes_mapper.mapper_audio as ::core::ffi::c_int == NES_APU_EXP_N163
        && address as ::core::ffi::c_uint & 0xf800 as ::core::ffi::c_uint
            == 0x4800 as ::core::ffi::c_uint
    {
        let value: uint8_t = (*a).n163_ram[((*a).n163_ram_position as ::core::ffi::c_uint
            & 0x7f as ::core::ffi::c_uint) as usize];
        if (*a).n163_auto_increment != 0 {
            (*a).n163_ram_position = (((*a).n163_ram_position as ::core::ffi::c_uint)
                .wrapping_add(1 as ::core::ffi::c_uint)
                & 0x7f as ::core::ffi::c_uint) as uint8_t;
        }
        return value;
    }
    if (*nes).nes_mapper.mapper_audio as ::core::ffi::c_int == NES_APU_EXP_MMC5 {
        match address as ::core::ffi::c_int {
            20496 => return 0 as uint8_t,
            20501 => {
                let mut status: uint8_t = 0 as uint8_t;
                if (*a).mmc5_square[0 as ::core::ffi::c_int as usize].length_counter
                    as ::core::ffi::c_uint
                    > 0 as ::core::ffi::c_uint
                {
                    status =
                        (status as ::core::ffi::c_uint | 0x1 as ::core::ffi::c_uint) as uint8_t;
                }
                if (*a).mmc5_square[1 as ::core::ffi::c_int as usize].length_counter
                    as ::core::ffi::c_uint
                    > 0 as ::core::ffi::c_uint
                {
                    status =
                        (status as ::core::ffi::c_uint | 0x2 as ::core::ffi::c_uint) as uint8_t;
                }
                return status;
            }
            _ => {}
        }
    }
    return 0 as uint8_t;
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_apu.nes_apu_expansion_render")
)]
pub unsafe extern "C" fn nes_apu_expansion_render(
    mut nes: *mut nes_t,
    mut buffer: *mut uint8_t,
    mut start: uint16_t,
    mut count: uint16_t,
    mut cycles: uint32_t,
) {
    let mut a: *mut nes_apu_exp_t = &raw mut (*nes).nes_apu.exp_audio;
    if count as ::core::ffi::c_uint == 0 as ::core::ffi::c_uint
        || (*nes).nes_mapper.mapper_audio as ::core::ffi::c_int == NES_APU_EXP_NONE
    {
        return;
    }
    let step_q8: uint32_t = ((cycles as uint64_t) << 8 as ::core::ffi::c_int)
        .wrapping_div(count as uint64_t) as uint32_t;
    match (*nes).nes_mapper.mapper_audio as ::core::ffi::c_int {
        NES_APU_EXP_N163 => {
            let mut i: uint16_t = 0 as uint16_t;
            while (i as ::core::ffi::c_int) < count as ::core::ffi::c_int {
                let level: int16_t = n163_advance(a, step_q8) as int16_t;
                let mixed: int32_t = *buffer
                    .offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize)
                    as int32_t
                    + level as int32_t / 3 as int32_t;
                *buffer.offset((start as ::core::ffi::c_int + i as ::core::ffi::c_int) as isize) =
                    (if mixed < 0 as int32_t {
                        0 as int32_t
                    } else if mixed > 255 as int32_t {
                        255 as int32_t
                    } else {
                        mixed
                    }) as uint8_t;
                i = i.wrapping_add(1);
            }
        }
        NES_APU_EXP_VRC6 => {
            let mut acc_q8: uint32_t = (*a).n163_acc;
            let mut i_0: uint16_t = 0 as uint16_t;
            while (i_0 as ::core::ffi::c_int) < count as ::core::ffi::c_int {
                acc_q8 = acc_q8.wrapping_add(step_q8);
                while acc_q8 >= 256 as uint32_t {
                    acc_q8 = (acc_q8 as ::core::ffi::c_uint)
                        .wrapping_sub(256 as ::core::ffi::c_uint)
                        as uint32_t as uint32_t;
                    vrc6_clock(a);
                }
                let mixed_0: int32_t = *buffer
                    .offset((start as ::core::ffi::c_int + i_0 as ::core::ffi::c_int) as isize)
                    as int32_t
                    + vrc6_level(a) as int32_t / 2 as int32_t;
                *buffer
                    .offset((start as ::core::ffi::c_int + i_0 as ::core::ffi::c_int) as isize) =
                    (if mixed_0 < 0 as int32_t {
                        0 as int32_t
                    } else if mixed_0 > 255 as int32_t {
                        255 as int32_t
                    } else {
                        mixed_0
                    }) as uint8_t;
                i_0 = i_0.wrapping_add(1);
            }
            (*a).n163_acc = acc_q8;
        }
        NES_APU_EXP_S5B => {
            let mut acc_q8_0: uint32_t = (*a).s5b_acc;
            let mut i_1: uint16_t = 0 as uint16_t;
            while (i_1 as ::core::ffi::c_int) < count as ::core::ffi::c_int {
                acc_q8_0 = acc_q8_0.wrapping_add(step_q8);
                while acc_q8_0 >= 512 as uint32_t {
                    acc_q8_0 = (acc_q8_0 as ::core::ffi::c_uint)
                        .wrapping_sub(512 as ::core::ffi::c_uint)
                        as uint32_t as uint32_t;
                    s5b_clock(a);
                }
                let mixed_1: int32_t = *buffer
                    .offset((start as ::core::ffi::c_int + i_1 as ::core::ffi::c_int) as isize)
                    as int32_t
                    + s5b_level(a) as int32_t / 3 as int32_t;
                *buffer
                    .offset((start as ::core::ffi::c_int + i_1 as ::core::ffi::c_int) as isize) =
                    (if mixed_1 < 0 as int32_t {
                        0 as int32_t
                    } else if mixed_1 > 255 as int32_t {
                        255 as int32_t
                    } else {
                        mixed_1
                    }) as uint8_t;
                i_1 = i_1.wrapping_add(1);
            }
            (*a).s5b_acc = acc_q8_0;
        }
        NES_APU_EXP_MMC5 => {
            mmc5_render(nes, buffer, start, count, step_q8);
        }
        NES_APU_EXP_VRC7 => {
            nes_exp_vrc7_render(nes, buffer, start, count, step_q8);
        }
        _ => {}
    };
}

#[cfg(test)]
mod pal_period_tests {
    use super::*;
    use crate::nes;

    #[test]
    fn region_selects_literal_dmc_periods_and_noise_shift_states() {
        // NESdev APU_DMC/APU_Noise hardware tables. Noise states result from
        // 183 NTSC / 220 PAL samples, floor(N * CPU / (44100 * period))
        // 15-bit shifts from 1 with bit0 XOR bit1 feedback into bit14.
        const DMC: [[u16; 16]; 2] = [
            [
                428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
            ],
            [
                398, 354, 316, 298, 276, 236, 210, 198, 176, 148, 132, 118, 98, 78, 66, 50,
            ],
        ];
        const NOISE: [[u16; 16]; 2] = [
            [
                13093, 32083, 8189, 383, 2079, 13056, 8199, 30720, 640, 16387, 3072, 2, 64, 256,
                4096, 16384,
            ],
            [
                21519, 24582, 10654, 864, 6168, 2720, 34, 30, 24578, 1280, 192, 12288, 16, 128,
                2048, 8192,
            ],
        ];
        unsafe {
            let core = nes::nes_init();
            assert!(!core.is_null());
            for region in 0..2 {
                if region == 0 {
                    nes::nes_timing_set_ntsc(core);
                } else {
                    nes::nes_timing_set_pal(core);
                }
                for rate in 0..16 {
                    core::ptr::write_bytes(core::ptr::addr_of_mut!((*core).nes_apu), 0, 1);
                    nes_apu_init(core);
                    assert_eq!((*core).nes_apu.dmc.timer_period, DMC[region][0]);
                    nes_write_apu_register(core, 0x4010, rate as u8);
                    assert_eq!((*core).nes_apu.dmc.timer_period, DMC[region][rate]);
                    nes_write_apu_register(core, 0x4015, 8);
                    nes_write_apu_register(core, 0x400c, 0x1f);
                    nes_write_apu_register(core, 0x400e, rate as u8);
                    nes_write_apu_register(core, 0x400f, 0);
                    nes_apu_frame(core);
                    assert_eq!(
                        (*core).nes_apu.noise.c2rust_unnamed_2.lfsr,
                        NOISE[region][rate],
                        "region{region} rate{rate}"
                    );
                }
            }
            nes::nes_deinit(core);
        }
    }
}
