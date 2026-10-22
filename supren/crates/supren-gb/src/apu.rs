/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
// C2Rust output from Walnut-CGB examples/sdl2/minigb_apu.
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint_fast8_t = ::core::ffi::c_uchar;
pub type uint_fast16_t = ::core::ffi::c_ulong;
pub type size_t = usize;
pub type audio_sample_t = int16_t;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_len_ctr {
    pub load: uint8_t,
    pub enabled: uint8_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_vol_env {
    pub step: uint8_t,
    pub up: uint8_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan_freq_sweep {
    pub rate: uint8_t,
    pub shift: uint8_t,
    pub down: uint8_t,
    pub freq: uint16_t,
    pub counter: uint32_t,
    pub inc: uint32_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct chan {
    pub enabled: uint8_t,
    pub powered: uint8_t,
    pub on_left: uint8_t,
    pub on_right: uint8_t,
    pub volume: uint8_t,
    pub volume_init: uint8_t,
    pub freq: uint16_t,
    pub freq_counter: uint32_t,
    pub freq_inc: uint32_t,
    pub val: int32_t,
    pub len: chan_len_ctr,
    pub env: chan_vol_env,
    pub sweep: chan_freq_sweep,
    pub c2rust_unnamed: C2RustUnnamed,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub union C2RustUnnamed {
    pub square: C2RustUnnamed_2,
    pub noise: C2RustUnnamed_1,
    pub wave: C2RustUnnamed_0,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_0 {
    pub sample: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_1 {
    pub lfsr_reg: uint16_t,
    pub lfsr_wide: uint8_t,
    pub lfsr_div: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct C2RustUnnamed_2 {
    pub duty: uint8_t,
    pub duty_counter: uint8_t,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct minigb_apu_ctx {
    pub chans: [chan; 4],
    pub vol_l: int32_t,
    pub vol_r: int32_t,
    pub audio_mem: [uint8_t; 48],
}
pub const true_0: ::core::ffi::c_int = 1 as ::core::ffi::c_int;
pub const false_0: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const INT16_MIN: ::core::ffi::c_int = -(32767 as ::core::ffi::c_int) - 1 as ::core::ffi::c_int;
pub const INT16_MAX: ::core::ffi::c_int = 32767 as ::core::ffi::c_int;
pub const AUDIO_SAMPLE_RATE: ::core::ffi::c_int = 32768 as ::core::ffi::c_int;
pub const AUDIO_SAMPLE_MAX: ::core::ffi::c_int = INT16_MAX;
pub const AUDIO_SAMPLE_MIN: ::core::ffi::c_int = INT16_MIN;
pub const VOL_INIT_MAX: ::core::ffi::c_int = AUDIO_SAMPLE_MAX / 8 as ::core::ffi::c_int;
pub const VOL_INIT_MIN: ::core::ffi::c_int = AUDIO_SAMPLE_MIN / 8 as ::core::ffi::c_int;
pub const DMG_CLOCK_FREQ: ::core::ffi::c_double = 4194304.0f64;
pub const SCREEN_REFRESH_CYCLES: ::core::ffi::c_double = 70224.0f64;
pub const VERTICAL_SYNC: ::core::ffi::c_double = DMG_CLOCK_FREQ / SCREEN_REFRESH_CYCLES;
pub const AUDIO_SAMPLES: ::core::ffi::c_uint =
    (AUDIO_SAMPLE_RATE as ::core::ffi::c_double / VERTICAL_SYNC) as ::core::ffi::c_uint;
pub const AUDIO_SAMPLES_TOTAL: ::core::ffi::c_uint =
    AUDIO_SAMPLES.wrapping_mul(2 as ::core::ffi::c_uint);
pub const AUDIO_ADDR_COMPENSATION: ::core::ffi::c_int = 0xff10 as ::core::ffi::c_int;
pub const DMG_CLOCK_FREQ_U: ::core::ffi::c_uint = DMG_CLOCK_FREQ as ::core::ffi::c_uint;
pub const AUDIO_NSAMPLES: ::core::ffi::c_uint =
    AUDIO_SAMPLES.wrapping_mul(2 as ::core::ffi::c_uint);
pub const FREQ_INC_MULT: ::core::ffi::c_int = 105 as ::core::ffi::c_int;
pub const FREQ_INC_REF: ::core::ffi::c_int = AUDIO_SAMPLE_RATE * FREQ_INC_MULT;
pub const MAX_CHAN_VOLUME: ::core::ffi::c_int = 15 as ::core::ffi::c_int;
unsafe extern "C" fn set_note_freq(mut c: *mut chan) {
    let mut freq: uint32_t = (DMG_CLOCK_FREQ_U as uint32_t)
        .wrapping_div(4 as uint32_t)
        .wrapping_div((2048 as ::core::ffi::c_int - (*c).freq as ::core::ffi::c_int) as uint32_t);
    (*c).freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as uint32_t);
}
unsafe extern "C" fn chan_enable(mut ctx: *mut minigb_apu_ctx, i: uint_fast8_t, enable: bool) {
    let mut val: uint8_t = 0;
    (*ctx).chans[i as usize].enabled = enable as uint8_t;
    val = ((*ctx).audio_mem[(0xff26 as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize]
        as ::core::ffi::c_int
        & 0x80 as ::core::ffi::c_int
        | ((*ctx).chans[3 as ::core::ffi::c_int as usize].enabled as ::core::ffi::c_int)
            << 3 as ::core::ffi::c_int
        | ((*ctx).chans[2 as ::core::ffi::c_int as usize].enabled as ::core::ffi::c_int)
            << 2 as ::core::ffi::c_int
        | ((*ctx).chans[1 as ::core::ffi::c_int as usize].enabled as ::core::ffi::c_int)
            << 1 as ::core::ffi::c_int
        | ((*ctx).chans[0 as ::core::ffi::c_int as usize].enabled as ::core::ffi::c_int)
            << 0 as ::core::ffi::c_int) as uint8_t;
    (*ctx).audio_mem[(0xff26 as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize] = val;
}
unsafe extern "C" fn update_env(mut c: *mut chan) {
    (*c).env.counter = (*c).env.counter.wrapping_add((*c).env.inc);
    while (*c).env.counter > FREQ_INC_REF as uint32_t {
        if (*c).env.step != 0 {
            (*c).volume = ((*c).volume as ::core::ffi::c_int
                + if (*c).env.up as ::core::ffi::c_int != 0 {
                    1 as ::core::ffi::c_int
                } else {
                    -(1 as ::core::ffi::c_int)
                }) as uint8_t;
            if (*c).volume as ::core::ffi::c_int == 0 as ::core::ffi::c_int
                || (*c).volume as ::core::ffi::c_int == MAX_CHAN_VOLUME
            {
                (*c).env.inc = 0 as uint32_t;
            }
            (*c).volume = (if 0 as ::core::ffi::c_int
                > (if 15 as ::core::ffi::c_int <= (*c).volume as ::core::ffi::c_int {
                    15 as ::core::ffi::c_int
                } else {
                    (*c).volume as ::core::ffi::c_int
                }) {
                0 as ::core::ffi::c_int
            } else if 15 as ::core::ffi::c_int <= (*c).volume as ::core::ffi::c_int {
                15 as ::core::ffi::c_int
            } else {
                (*c).volume as ::core::ffi::c_int
            }) as uint8_t;
        }
        (*c).env.counter = (*c).env.counter.wrapping_sub(FREQ_INC_REF as uint32_t);
    }
}
unsafe extern "C" fn update_len(mut ctx: *mut minigb_apu_ctx, mut c: *mut chan) {
    if (*c).len.enabled == 0 {
        return;
    }
    (*c).len.counter = (*c).len.counter.wrapping_add((*c).len.inc);
    if (*c).len.counter > FREQ_INC_REF as uint32_t {
        chan_enable(
            ctx,
            c.offset_from(&raw mut (*ctx).chans as *mut chan) as ::core::ffi::c_long
                as uint_fast8_t,
            0 as ::core::ffi::c_int != 0,
        );
        (*c).len.counter = 0 as uint32_t;
    }
}
unsafe extern "C" fn update_freq(mut c: *mut chan, mut pos: *mut uint32_t) -> bool {
    let mut inc: uint32_t = (*c).freq_inc.wrapping_sub(*pos);
    (*c).freq_counter = (*c).freq_counter.wrapping_add(inc);
    if (*c).freq_counter > FREQ_INC_REF as uint32_t {
        *pos = (*c)
            .freq_inc
            .wrapping_sub((*c).freq_counter.wrapping_sub(FREQ_INC_REF as uint32_t));
        (*c).freq_counter = 0 as uint32_t;
        return true_0 != 0;
    } else {
        *pos = (*c).freq_inc;
        return false_0 != 0;
    };
}
unsafe extern "C" fn update_sweep(mut c: *mut chan) {
    (*c).sweep.counter = (*c).sweep.counter.wrapping_add((*c).sweep.inc);
    while (*c).sweep.counter > FREQ_INC_REF as uint32_t {
        if (*c).sweep.shift != 0 {
            let mut inc: uint16_t = ((*c).sweep.freq as ::core::ffi::c_int
                >> (*c).sweep.shift as ::core::ffi::c_int)
                as uint16_t;
            if (*c).sweep.down != 0 {
                inc = (inc as ::core::ffi::c_int * -(1 as ::core::ffi::c_int)) as uint16_t;
            }
            (*c).freq =
                ((*c).sweep.freq as ::core::ffi::c_int + inc as ::core::ffi::c_int) as uint16_t;
            if (*c).freq as ::core::ffi::c_int > 2047 as ::core::ffi::c_int {
                (*c).enabled = 0 as uint8_t;
            } else {
                set_note_freq(c);
                (*c).sweep.freq = (*c).freq;
            }
        } else if (*c).sweep.rate != 0 {
            (*c).enabled = 0 as uint8_t;
        }
        (*c).sweep.counter = (*c).sweep.counter.wrapping_sub(FREQ_INC_REF as uint32_t);
    }
}
unsafe extern "C" fn update_square(
    mut ctx: *mut minigb_apu_ctx,
    mut samples: *mut audio_sample_t,
    ch2: bool,
) {
    let mut c: *mut chan = (&raw mut (*ctx).chans as *mut chan).offset(ch2 as isize) as *mut chan;
    if (*c).powered == 0 || (*c).enabled == 0 {
        return;
    }
    set_note_freq(c);
    let mut i: uint_fast16_t = 0 as uint_fast16_t;
    while i < AUDIO_NSAMPLES as uint_fast16_t {
        update_len(ctx, c);
        if (*c).enabled == 0 {
            return;
        }
        update_env(c);
        if !((*c).volume == 0) {
            if !ch2 {
                update_sweep(c);
            }
            let mut pos: uint32_t = 0 as uint32_t;
            let mut prev_pos: uint32_t = 0 as uint32_t;
            let mut sample: int32_t = 0 as int32_t;
            while update_freq(c, &raw mut pos) {
                (*c).c2rust_unnamed.square.duty_counter =
                    ((*c).c2rust_unnamed.square.duty_counter as ::core::ffi::c_int
                        + 1 as ::core::ffi::c_int
                        & 7 as ::core::ffi::c_int) as uint8_t;
                sample = (sample as uint32_t).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div((*c).freq_inc)
                        .wrapping_mul((*c).val as uint32_t),
                ) as int32_t as int32_t;
                (*c).val = (if (*c).c2rust_unnamed.square.duty as ::core::ffi::c_int
                    & (1 as ::core::ffi::c_int)
                        << (*c).c2rust_unnamed.square.duty_counter as ::core::ffi::c_int
                    != 0
                {
                    VOL_INIT_MAX / MAX_CHAN_VOLUME
                } else {
                    VOL_INIT_MIN / MAX_CHAN_VOLUME
                }) as int32_t;
                prev_pos = pos;
            }
            sample += (*c).val;
            sample = (sample as ::core::ffi::c_int * (*c).volume as ::core::ffi::c_int) as int32_t;
            sample = (sample as ::core::ffi::c_int / 4 as ::core::ffi::c_int) as int32_t;
            let ref mut fresh4 = *samples.offset(i.wrapping_add(0 as uint_fast16_t) as isize);
            *fresh4 = (*fresh4 as ::core::ffi::c_int
                + (sample * (*c).on_left as int32_t * (*ctx).vol_l) as ::core::ffi::c_int)
                as audio_sample_t;
            let ref mut fresh5 = *samples.offset(i.wrapping_add(1 as uint_fast16_t) as isize);
            *fresh5 = (*fresh5 as ::core::ffi::c_int
                + (sample * (*c).on_right as int32_t * (*ctx).vol_r) as ::core::ffi::c_int)
                as audio_sample_t;
        }
        i = i.wrapping_add(2 as uint_fast16_t);
    }
}
unsafe extern "C" fn wave_sample(
    mut ctx: *mut minigb_apu_ctx,
    pos: ::core::ffi::c_uint,
    volume: ::core::ffi::c_uint,
) -> uint8_t {
    let mut sample: uint8_t = 0;
    sample = (*ctx).audio_mem[(0xff30 as ::core::ffi::c_uint)
        .wrapping_add(pos.wrapping_div(2 as ::core::ffi::c_uint))
        .wrapping_sub(AUDIO_ADDR_COMPENSATION as ::core::ffi::c_uint)
        as usize];
    if pos & 1 as ::core::ffi::c_uint != 0 {
        sample = (sample as ::core::ffi::c_int & 0xf as ::core::ffi::c_int) as uint8_t;
    } else {
        sample = (sample as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as uint8_t;
    }
    return (if volume != 0 {
        sample as ::core::ffi::c_int >> volume.wrapping_sub(1 as ::core::ffi::c_uint)
    } else {
        0 as ::core::ffi::c_int
    }) as uint8_t;
}
unsafe extern "C" fn update_wave(mut ctx: *mut minigb_apu_ctx, mut samples: *mut audio_sample_t) {
    let mut c: *mut chan =
        (&raw mut (*ctx).chans as *mut chan).offset(2 as ::core::ffi::c_int as isize) as *mut chan;
    if (*c).powered == 0 || (*c).enabled == 0 || (*c).volume == 0 {
        return;
    }
    set_note_freq(c);
    (*c).freq_inc = (*c).freq_inc.wrapping_mul(2 as uint32_t);
    let mut i: uint_fast16_t = 0 as uint_fast16_t;
    while i < AUDIO_NSAMPLES as uint_fast16_t {
        update_len(ctx, c);
        if (*c).enabled == 0 {
            return;
        }
        let mut pos: uint32_t = 0 as uint32_t;
        let mut prev_pos: uint32_t = 0 as uint32_t;
        let mut sample: audio_sample_t = 0 as audio_sample_t;
        (*c).c2rust_unnamed.wave.sample = wave_sample(
            ctx,
            (*c).val as ::core::ffi::c_uint,
            (*c).volume as ::core::ffi::c_uint,
        );
        while update_freq(c, &raw mut pos) {
            (*c).val = (*c).val + 1 as int32_t & 31 as int32_t;
            sample = (sample as uint32_t).wrapping_add(
                pos.wrapping_sub(prev_pos)
                    .wrapping_div((*c).freq_inc)
                    .wrapping_mul(
                        ((*c).c2rust_unnamed.wave.sample as audio_sample_t as ::core::ffi::c_int
                            - 8 as ::core::ffi::c_int) as uint32_t,
                    )
                    .wrapping_mul((AUDIO_SAMPLE_MAX / 64 as ::core::ffi::c_int) as uint32_t),
            ) as audio_sample_t as audio_sample_t;
            (*c).c2rust_unnamed.wave.sample = wave_sample(
                ctx,
                (*c).val as ::core::ffi::c_uint,
                (*c).volume as ::core::ffi::c_uint,
            );
            prev_pos = pos;
        }
        sample = (sample as ::core::ffi::c_int
            + ((*c).c2rust_unnamed.wave.sample as audio_sample_t as ::core::ffi::c_int
                - 8 as ::core::ffi::c_int)
                * (AUDIO_SAMPLE_MAX / 64 as ::core::ffi::c_int) as audio_sample_t
                    as ::core::ffi::c_int) as audio_sample_t;
        let mut div: [audio_sample_t; 4] = [
            AUDIO_SAMPLE_MAX as audio_sample_t,
            1 as ::core::ffi::c_int as audio_sample_t,
            2 as ::core::ffi::c_int as audio_sample_t,
            4 as ::core::ffi::c_int as audio_sample_t,
        ];
        sample = (sample as ::core::ffi::c_int / div[(*c).volume as usize] as ::core::ffi::c_int)
            as audio_sample_t;
        sample = (sample as ::core::ffi::c_int / 4 as ::core::ffi::c_int) as audio_sample_t;
        let ref mut fresh2 = *samples.offset(i.wrapping_add(0 as uint_fast16_t) as isize);
        *fresh2 = (*fresh2 as ::core::ffi::c_int
            + (sample as int32_t * (*c).on_left as int32_t * (*ctx).vol_l) as ::core::ffi::c_int)
            as audio_sample_t;
        let ref mut fresh3 = *samples.offset(i.wrapping_add(1 as uint_fast16_t) as isize);
        *fresh3 = (*fresh3 as ::core::ffi::c_int
            + (sample as int32_t * (*c).on_right as int32_t * (*ctx).vol_r) as ::core::ffi::c_int)
            as audio_sample_t;
        i = i.wrapping_add(2 as uint_fast16_t);
    }
}
unsafe extern "C" fn update_noise(mut ctx: *mut minigb_apu_ctx, mut samples: *mut audio_sample_t) {
    let mut c: *mut chan =
        (&raw mut (*ctx).chans as *mut chan).offset(3 as ::core::ffi::c_int as isize) as *mut chan;
    if (*c).freq as ::core::ffi::c_int >= 14 as ::core::ffi::c_int {
        (*c).enabled = 0 as uint8_t;
    }
    if (*c).powered == 0 || (*c).enabled == 0 {
        return;
    }
    let lfsr_div_lut: [uint32_t; 8] = [
        8 as ::core::ffi::c_int as uint32_t,
        16 as ::core::ffi::c_int as uint32_t,
        32 as ::core::ffi::c_int as uint32_t,
        48 as ::core::ffi::c_int as uint32_t,
        64 as ::core::ffi::c_int as uint32_t,
        80 as ::core::ffi::c_int as uint32_t,
        96 as ::core::ffi::c_int as uint32_t,
        112 as ::core::ffi::c_int as uint32_t,
    ];
    let mut freq: uint32_t = 0;
    freq = (DMG_CLOCK_FREQ_U as uint32_t).wrapping_div(
        lfsr_div_lut[(*c).c2rust_unnamed.noise.lfsr_div as usize]
            << (*c).freq as ::core::ffi::c_int,
    );
    (*c).freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as uint32_t);
    let mut i: uint_fast16_t = 0 as uint_fast16_t;
    while i < AUDIO_NSAMPLES as uint_fast16_t {
        update_len(ctx, c);
        if (*c).enabled == 0 {
            return;
        }
        update_env(c);
        if !((*c).volume == 0) {
            let mut pos: uint32_t = 0 as uint32_t;
            let mut prev_pos: uint32_t = 0 as uint32_t;
            let mut sample: int32_t = 0 as int32_t;
            while update_freq(c, &raw mut pos) {
                (*c).c2rust_unnamed.noise.lfsr_reg =
                    (((*c).c2rust_unnamed.noise.lfsr_reg as ::core::ffi::c_int)
                        << 1 as ::core::ffi::c_int
                        | ((*c).val >= VOL_INIT_MAX as int32_t / MAX_CHAN_VOLUME as int32_t)
                            as ::core::ffi::c_int) as uint16_t;
                if (*c).c2rust_unnamed.noise.lfsr_wide != 0 {
                    (*c).val = (if (*c).c2rust_unnamed.noise.lfsr_reg as ::core::ffi::c_int
                        >> 14 as ::core::ffi::c_int
                        & 1 as ::core::ffi::c_int
                        ^ (*c).c2rust_unnamed.noise.lfsr_reg as ::core::ffi::c_int
                            >> 13 as ::core::ffi::c_int
                            & 1 as ::core::ffi::c_int
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    }) as int32_t;
                } else {
                    (*c).val = (if (*c).c2rust_unnamed.noise.lfsr_reg as ::core::ffi::c_int
                        >> 6 as ::core::ffi::c_int
                        & 1 as ::core::ffi::c_int
                        ^ (*c).c2rust_unnamed.noise.lfsr_reg as ::core::ffi::c_int
                            >> 5 as ::core::ffi::c_int
                            & 1 as ::core::ffi::c_int
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    }) as int32_t;
                }
                sample = (sample as uint32_t).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div((*c).freq_inc)
                        .wrapping_mul((*c).val as uint32_t),
                ) as int32_t as int32_t;
                prev_pos = pos;
            }
            sample += (*c).val;
            sample = (sample as ::core::ffi::c_int * (*c).volume as ::core::ffi::c_int) as int32_t;
            sample = (sample as ::core::ffi::c_int / 4 as ::core::ffi::c_int) as int32_t;
            let ref mut fresh0 = *samples.offset(i.wrapping_add(0 as uint_fast16_t) as isize);
            *fresh0 = (*fresh0 as ::core::ffi::c_int
                + (sample * (*c).on_left as int32_t * (*ctx).vol_l) as ::core::ffi::c_int)
                as audio_sample_t;
            let ref mut fresh1 = *samples.offset(i.wrapping_add(1 as uint_fast16_t) as isize);
            *fresh1 = (*fresh1 as ::core::ffi::c_int
                + (sample * (*c).on_right as int32_t * (*ctx).vol_r) as ::core::ffi::c_int)
                as audio_sample_t;
        }
        i = i.wrapping_add(2 as uint_fast16_t);
    }
}
#[no_mangle]
pub unsafe extern "C" fn minigb_apu_audio_callback(
    mut ctx: *mut minigb_apu_ctx,
    mut stream: *mut audio_sample_t,
) {
    ::core::ptr::write_bytes(stream, 0, AUDIO_SAMPLES_TOTAL as usize);
    update_square(ctx, stream, 0 as ::core::ffi::c_int != 0);
    update_square(ctx, stream, 1 as ::core::ffi::c_int != 0);
    update_wave(ctx, stream);
    update_noise(ctx, stream);
}
unsafe extern "C" fn chan_trigger(mut ctx: *mut minigb_apu_ctx, mut i: uint_fast8_t) {
    let mut c: *mut chan = (&raw mut (*ctx).chans as *mut chan).offset(i as isize) as *mut chan;
    chan_enable(ctx, i, 1 as ::core::ffi::c_int != 0);
    (*c).volume = (*c).volume_init;
    let inc_lut: [uint32_t; 8] = [
        840 as ::core::ffi::c_int as uint32_t,
        6720 as ::core::ffi::c_int as uint32_t,
        3360 as ::core::ffi::c_int as uint32_t,
        2240 as ::core::ffi::c_int as uint32_t,
        1680 as ::core::ffi::c_int as uint32_t,
        1344 as ::core::ffi::c_int as uint32_t,
        1120 as ::core::ffi::c_int as uint32_t,
        960 as ::core::ffi::c_int as uint32_t,
    ];
    let mut val: uint8_t = 0;
    val = (*ctx).audio_mem[(0xff12 as ::core::ffi::c_int
        + i as ::core::ffi::c_int * 5 as ::core::ffi::c_int
        - AUDIO_ADDR_COMPENSATION) as usize];
    (*c).env.step = (val as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
    (*c).env.up = (val as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int) as uint8_t;
    (*c).env.inc = inc_lut[(*c).env.step as usize];
    (*c).env.counter = 0 as uint32_t;
    if i as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
        let mut val_0: uint8_t =
            (*ctx).audio_mem[(0xff10 as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize];
        (*c).sweep.freq = (*c).freq;
        (*c).sweep.rate = (val_0 as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
            & 0x7 as ::core::ffi::c_int) as uint8_t;
        (*c).sweep.down = (val_0 as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int) as uint8_t;
        (*c).sweep.shift = (val_0 as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
        (*c).sweep.inc = (if (*c).sweep.rate as ::core::ffi::c_int != 0 {
            (128 as ::core::ffi::c_uint)
                .wrapping_mul(FREQ_INC_REF as ::core::ffi::c_uint)
                .wrapping_div(
                    ((*c).sweep.rate as ::core::ffi::c_int * AUDIO_SAMPLE_RATE)
                        as ::core::ffi::c_uint,
                )
        } else {
            0 as ::core::ffi::c_uint
        }) as uint32_t;
        (*c).sweep.counter = FREQ_INC_REF as uint32_t;
    }
    let mut len_max: ::core::ffi::c_int = 64 as ::core::ffi::c_int;
    if i as ::core::ffi::c_int == 2 as ::core::ffi::c_int {
        len_max = 256 as ::core::ffi::c_int;
        (*c).val = 0 as ::core::ffi::c_int as int32_t;
    } else if i as ::core::ffi::c_int == 3 as ::core::ffi::c_int {
        (*c).c2rust_unnamed.noise.lfsr_reg = 0xffff as uint16_t;
        (*c).val = (VOL_INIT_MIN / MAX_CHAN_VOLUME) as int32_t;
    }
    (*c).len.inc = (256 as ::core::ffi::c_uint)
        .wrapping_mul(FREQ_INC_REF as ::core::ffi::c_uint)
        .wrapping_div(
            (AUDIO_SAMPLE_RATE * (len_max - (*c).len.load as ::core::ffi::c_int))
                as ::core::ffi::c_uint,
        ) as uint32_t;
    (*c).len.counter = 0 as uint32_t;
}
#[no_mangle]
pub unsafe extern "C" fn minigb_apu_audio_read(
    mut ctx: *mut minigb_apu_ctx,
    addr: uint16_t,
) -> uint8_t {
    static mut ortab: [uint8_t; 48] = [
        0x80 as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xbf as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xbf as ::core::ffi::c_int as uint8_t,
        0x7f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x9f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xbf as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0xbf as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0x70 as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
    ];
    return ((*ctx).audio_mem[(addr as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize]
        as ::core::ffi::c_int
        | ortab[(addr as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize]
            as ::core::ffi::c_int) as uint8_t;
}
#[no_mangle]
pub unsafe extern "C" fn minigb_apu_audio_write(
    mut ctx: *mut minigb_apu_ctx,
    addr: uint16_t,
    val: uint8_t,
) {
    let mut i: uint_fast8_t = 0;
    if addr as ::core::ffi::c_int == 0xff26 as ::core::ffi::c_int {
        (*ctx).audio_mem[(addr as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize] =
            (val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int) as uint8_t;
        if val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int == 0 as ::core::ffi::c_int {
            ::core::ptr::write_bytes(
                &raw mut (*ctx).audio_mem as *mut uint8_t,
                0,
                (0xff26 as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize,
            );
            (*ctx).chans[0 as ::core::ffi::c_int as usize].enabled = false_0 as uint8_t;
            (*ctx).chans[1 as ::core::ffi::c_int as usize].enabled = false_0 as uint8_t;
            (*ctx).chans[2 as ::core::ffi::c_int as usize].enabled = false_0 as uint8_t;
            (*ctx).chans[3 as ::core::ffi::c_int as usize].enabled = false_0 as uint8_t;
        }
        return;
    }
    if (*ctx).audio_mem[(0xff26 as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize]
        as ::core::ffi::c_int
        == 0 as ::core::ffi::c_int
    {
        return;
    }
    (*ctx).audio_mem[(addr as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) as usize] = val;
    i = ((addr as ::core::ffi::c_int - AUDIO_ADDR_COMPENSATION) / 5 as ::core::ffi::c_int)
        as uint_fast8_t;
    let mut current_block_52: u64;
    match addr as ::core::ffi::c_int {
        65298 | 65303 | 65313 => {
            (*ctx).chans[i as usize].volume_init =
                (val as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as uint8_t;
            (*ctx).chans[i as usize].powered =
                (val as ::core::ffi::c_int >> 3 as ::core::ffi::c_int != 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t;
            if (*ctx).chans[i as usize].powered as ::core::ffi::c_int != 0
                && (*ctx).chans[i as usize].enabled as ::core::ffi::c_int != 0
            {
                if (*ctx).chans[i as usize].env.step as ::core::ffi::c_int
                    == 0 as ::core::ffi::c_int
                    && (*ctx).chans[i as usize].env.inc != 0 as uint32_t
                {
                    if val as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int != 0 {
                        (*ctx).chans[i as usize].volume =
                            (*ctx).chans[i as usize].volume.wrapping_add(1);
                    } else {
                        (*ctx).chans[i as usize].volume =
                            ((*ctx).chans[i as usize].volume as ::core::ffi::c_int
                                + 2 as ::core::ffi::c_int) as uint8_t;
                    }
                } else {
                    (*ctx).chans[i as usize].volume = (16 as ::core::ffi::c_int
                        - (*ctx).chans[i as usize].volume as ::core::ffi::c_int)
                        as uint8_t;
                }
                (*ctx).chans[i as usize].volume =
                    ((*ctx).chans[i as usize].volume as ::core::ffi::c_int
                        & 0xf as ::core::ffi::c_int) as uint8_t;
                (*ctx).chans[i as usize].env.step =
                    (val as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
            }
            current_block_52 = 5891011138178424807;
        }
        65308 => {
            (*ctx).chans[i as usize].volume_init =
                (val as ::core::ffi::c_int >> 5 as ::core::ffi::c_int & 0x3 as ::core::ffi::c_int)
                    as uint8_t;
            (*ctx).chans[i as usize].volume = (*ctx).chans[i as usize].volume_init;
            current_block_52 = 5891011138178424807;
        }
        65297 | 65302 | 65312 => {
            let duty_lookup: [uint8_t; 4] = [
                0x10 as ::core::ffi::c_int as uint8_t,
                0x30 as ::core::ffi::c_int as uint8_t,
                0x3c as ::core::ffi::c_int as uint8_t,
                0xcf as ::core::ffi::c_int as uint8_t,
            ];
            (*ctx).chans[i as usize].len.load =
                (val as ::core::ffi::c_int & 0x3f as ::core::ffi::c_int) as uint8_t;
            (*ctx).chans[i as usize].c2rust_unnamed.square.duty =
                duty_lookup[(val as ::core::ffi::c_int >> 6 as ::core::ffi::c_int) as usize];
            current_block_52 = 5891011138178424807;
        }
        65307 => {
            (*ctx).chans[i as usize].len.load = val;
            current_block_52 = 5891011138178424807;
        }
        65299 | 65304 | 65309 => {
            (*ctx).chans[i as usize].freq = ((*ctx).chans[i as usize].freq as ::core::ffi::c_int
                & 0xff00 as ::core::ffi::c_int)
                as uint16_t;
            (*ctx).chans[i as usize].freq = ((*ctx).chans[i as usize].freq as ::core::ffi::c_int
                | val as ::core::ffi::c_int)
                as uint16_t;
            current_block_52 = 5891011138178424807;
        }
        65306 => {
            (*ctx).chans[i as usize].powered =
                (val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int != 0 as ::core::ffi::c_int)
                    as ::core::ffi::c_int as uint8_t;
            chan_enable(
                ctx,
                i,
                val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int != 0,
            );
            current_block_52 = 5891011138178424807;
        }
        65300 | 65305 | 65310 => {
            (*ctx).chans[i as usize].freq = ((*ctx).chans[i as usize].freq as ::core::ffi::c_int
                & 0xff as ::core::ffi::c_int)
                as uint16_t;
            (*ctx).chans[i as usize].freq = ((*ctx).chans[i as usize].freq as ::core::ffi::c_int
                | (val as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int)
                    << 8 as ::core::ffi::c_int)
                as uint16_t;
            current_block_52 = 9196619179599823550;
        }
        65315 => {
            current_block_52 = 9196619179599823550;
        }
        65314 => {
            (*ctx).chans[3 as ::core::ffi::c_int as usize].freq =
                (val as ::core::ffi::c_int >> 4 as ::core::ffi::c_int) as uint16_t;
            (*ctx).chans[3 as ::core::ffi::c_int as usize]
                .c2rust_unnamed
                .noise
                .lfsr_wide = (val as ::core::ffi::c_int & 0x8 as ::core::ffi::c_int == 0)
                as ::core::ffi::c_int as uint8_t;
            (*ctx).chans[3 as ::core::ffi::c_int as usize]
                .c2rust_unnamed
                .noise
                .lfsr_div = (val as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as uint8_t;
            current_block_52 = 5891011138178424807;
        }
        65316 => {
            (*ctx).vol_l = (val as ::core::ffi::c_int >> 4 as ::core::ffi::c_int
                & 0x7 as ::core::ffi::c_int) as int32_t;
            (*ctx).vol_r = (val as ::core::ffi::c_int & 0x7 as ::core::ffi::c_int) as int32_t;
            current_block_52 = 5891011138178424807;
        }
        65317 => {
            let mut j: uint_fast8_t = 0 as uint_fast8_t;
            while (j as ::core::ffi::c_int) < 4 as ::core::ffi::c_int {
                (*ctx).chans[j as usize].on_left =
                    (val as ::core::ffi::c_int >> 4 as ::core::ffi::c_int + j as ::core::ffi::c_int
                        & 1 as ::core::ffi::c_int) as uint8_t;
                (*ctx).chans[j as usize].on_right = (val as ::core::ffi::c_int
                    >> j as ::core::ffi::c_int
                    & 1 as ::core::ffi::c_int)
                    as uint8_t;
                j = j.wrapping_add(1);
            }
            current_block_52 = 5891011138178424807;
        }
        _ => {
            current_block_52 = 5891011138178424807;
        }
    }
    match current_block_52 {
        9196619179599823550 => {
            (*ctx).chans[i as usize].len.enabled =
                (val as ::core::ffi::c_int & 0x40 as ::core::ffi::c_int) as uint8_t;
            if val as ::core::ffi::c_int & 0x80 as ::core::ffi::c_int != 0 {
                chan_trigger(ctx, i);
            }
        }
        _ => {}
    };
}
#[no_mangle]
pub unsafe extern "C" fn minigb_apu_audio_init(mut ctx: *mut minigb_apu_ctx) {
    ::core::ptr::write_bytes(
        &raw mut (*ctx).chans as *mut chan,
        0,
        ::core::mem::size_of::<[chan; 4]>() / ::core::mem::size_of::<chan>(),
    );
    (*ctx).chans[1 as ::core::ffi::c_int as usize].val = -(1 as ::core::ffi::c_int) as int32_t;
    (*ctx).chans[0 as ::core::ffi::c_int as usize].val =
        (*ctx).chans[1 as ::core::ffi::c_int as usize].val;
    let regs_init: [uint8_t; 23] = [
        0x80 as ::core::ffi::c_int as uint8_t,
        0xbf as ::core::ffi::c_int as uint8_t,
        0xf3 as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0x7f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x9f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0xff as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0 as ::core::ffi::c_int as uint8_t,
        0x3f as ::core::ffi::c_int as uint8_t,
        0x77 as ::core::ffi::c_int as uint8_t,
        0xf3 as ::core::ffi::c_int as uint8_t,
        0xf1 as ::core::ffi::c_int as uint8_t,
    ];
    let mut i: uint_fast8_t = 0 as uint_fast8_t;
    while (i as usize) < ::core::mem::size_of::<[uint8_t; 23]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff10 as ::core::ffi::c_int + i as ::core::ffi::c_int) as uint16_t,
            regs_init[i as usize],
        );
        i = i.wrapping_add(1);
    }
    let wave_init: [uint8_t; 16] = [
        0xac as ::core::ffi::c_int as uint8_t,
        0xdd as ::core::ffi::c_int as uint8_t,
        0xda as ::core::ffi::c_int as uint8_t,
        0x48 as ::core::ffi::c_int as uint8_t,
        0x36 as ::core::ffi::c_int as uint8_t,
        0x2 as ::core::ffi::c_int as uint8_t,
        0xcf as ::core::ffi::c_int as uint8_t,
        0x16 as ::core::ffi::c_int as uint8_t,
        0x2c as ::core::ffi::c_int as uint8_t,
        0x4 as ::core::ffi::c_int as uint8_t,
        0xe5 as ::core::ffi::c_int as uint8_t,
        0x2c as ::core::ffi::c_int as uint8_t,
        0xac as ::core::ffi::c_int as uint8_t,
        0xdd as ::core::ffi::c_int as uint8_t,
        0xda as ::core::ffi::c_int as uint8_t,
        0x48 as ::core::ffi::c_int as uint8_t,
    ];
    let mut i_0: uint_fast8_t = 0 as uint_fast8_t;
    while (i_0 as usize) < ::core::mem::size_of::<[uint8_t; 16]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff30 as ::core::ffi::c_int + i_0 as ::core::ffi::c_int) as uint16_t,
            wave_init[i_0 as usize],
        );
        i_0 = i_0.wrapping_add(1);
    }
}
