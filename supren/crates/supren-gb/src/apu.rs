/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
// C2Rust output from Walnut-CGB examples/sdl2/minigb_apu.
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct chan_len_ctr {
    pub load: u8,
    pub enabled: u8,
    pub counter: u32,
    pub inc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct chan_vol_env {
    pub step: u8,
    pub up: u8,
    pub counter: u32,
    pub inc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct chan_freq_sweep {
    pub rate: u8,
    pub shift: u8,
    pub down: u8,
    pub freq: u16,
    pub counter: u32,
    pub inc: u32,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct chan {
    pub enabled: u8,
    pub powered: u8,
    pub on_left: u8,
    pub on_right: u8,
    pub volume: u8,
    pub volume_init: u8,
    pub freq: u16,
    pub freq_counter: u32,
    pub freq_inc: u32,
    pub val: i32,
    pub len: chan_len_ctr,
    pub env: chan_vol_env,
    pub sweep: chan_freq_sweep,
    pub square: SquareChannel,
    pub wave: WaveChannel,
    pub noise: NoiseChannel,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct WaveChannel {
    pub sample: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct NoiseChannel {
    pub lfsr_reg: u16,
    pub lfsr_wide: u8,
    pub lfsr_div: u8,
}
#[derive(Copy, Clone, Default)]
#[repr(C)]
pub struct SquareChannel {
    pub duty: u8,
    pub duty_counter: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
pub struct minigb_apu_ctx {
    pub chans: [chan; 4],
    pub vol_l: i32,
    pub vol_r: i32,
    pub audio_mem: [u8; 48],
}
pub const true_0: i32 = 1;
pub const false_0: i32 = 0;
pub const INT16_MIN: i32 = -(32767) - 1;
pub const INT16_MAX: i32 = 32767;
pub const AUDIO_SAMPLE_RATE: i32 = 32768;
pub const AUDIO_SAMPLE_MAX: i32 = INT16_MAX;
pub const AUDIO_SAMPLE_MIN: i32 = INT16_MIN;
pub const VOL_INIT_MAX: i32 = AUDIO_SAMPLE_MAX / 8;
pub const VOL_INIT_MIN: i32 = AUDIO_SAMPLE_MIN / 8;
pub const DMG_CLOCK_FREQ: u32 = 4194304;
pub const SCREEN_REFRESH_CYCLES: u32 = 70224;
pub const AUDIO_SAMPLES: u32 =
    (AUDIO_SAMPLE_RATE as u64 * SCREEN_REFRESH_CYCLES as u64 / DMG_CLOCK_FREQ as u64) as u32;
pub const AUDIO_SAMPLES_TOTAL: u32 =
    AUDIO_SAMPLES.wrapping_mul(2);
pub const AUDIO_ADDR_COMPENSATION: i32 = 0xff10;
pub const DMG_CLOCK_FREQ_U: u32 = DMG_CLOCK_FREQ as u32;
pub const AUDIO_NSAMPLES: u32 =
    AUDIO_SAMPLES.wrapping_mul(2);
pub const FREQ_INC_MULT: i32 = 105;
pub const FREQ_INC_REF: i32 = AUDIO_SAMPLE_RATE * FREQ_INC_MULT;
pub const MAX_CHAN_VOLUME: i32 = 15;
fn set_note_freq(ctx: &mut minigb_apu_ctx, idx: usize) {
    let mut freq: u32 = (DMG_CLOCK_FREQ_U as u32)
        .wrapping_div(4)
        .wrapping_div((2048 - ctx.chans[idx].freq as i32) as u32);
    ctx.chans[idx].freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as u32);
}
fn chan_enable(ctx: &mut minigb_apu_ctx, i: u8, enable: bool) {
    let mut val: u8 = 0;
    ctx.chans[i as usize].enabled = enable as u8;
    val = (ctx.audio_mem[(0xff26 - AUDIO_ADDR_COMPENSATION) as usize]
        as i32
        & 0x80
        | (ctx.chans[3].enabled as i32)
            << 3
        | (ctx.chans[2].enabled as i32)
            << 2
        | (ctx.chans[1].enabled as i32)
            << 1
        | (ctx.chans[0].enabled as i32)
            << 0) as u8;
    ctx.audio_mem[(0xff26 - AUDIO_ADDR_COMPENSATION) as usize] = val;
}
fn update_env(ctx: &mut minigb_apu_ctx, idx: usize) {
    ctx.chans[idx].env.counter = ctx.chans[idx].env.counter.wrapping_add(ctx.chans[idx].env.inc);
    while ctx.chans[idx].env.counter > FREQ_INC_REF as u32 {
        if ctx.chans[idx].env.step != 0 {
            ctx.chans[idx].volume = (ctx.chans[idx].volume as i32
                + if ctx.chans[idx].env.up != 0 {
                    1
                } else {
                    -(1)
                }) as u8;
            if ctx.chans[idx].volume == 0
                || ctx.chans[idx].volume as i32 == MAX_CHAN_VOLUME
            {
                ctx.chans[idx].env.inc = 0;
            }
            ctx.chans[idx].volume = (if 0
                > (if 15 <= ctx.chans[idx].volume as i32 {
                    15
                } else {
                    ctx.chans[idx].volume as i32
                }) {
                0
            } else if 15 <= ctx.chans[idx].volume as i32 {
                15
            } else {
                ctx.chans[idx].volume as i32
            }) as u8;
        }
        ctx.chans[idx].env.counter = ctx.chans[idx].env.counter.wrapping_sub(FREQ_INC_REF as u32);
    }
}
fn update_len(ctx: &mut minigb_apu_ctx, idx: usize) {
    if ctx.chans[idx].len.enabled == 0 {
        return;
    }
    ctx.chans[idx].len.counter = ctx.chans[idx].len.counter.wrapping_add(ctx.chans[idx].len.inc);
    if ctx.chans[idx].len.counter > FREQ_INC_REF as u32 {
        chan_enable(
            ctx,
            idx as u8,
            0 != 0,
        );
        ctx.chans[idx].len.counter = 0;
    }
}
fn update_freq(ctx: &mut minigb_apu_ctx, idx: usize, pos: &mut u32) -> bool {
    let mut inc: u32 = ctx.chans[idx].freq_inc.wrapping_sub(*pos);
    ctx.chans[idx].freq_counter = ctx.chans[idx].freq_counter.wrapping_add(inc);
    if ctx.chans[idx].freq_counter > FREQ_INC_REF as u32 {
        *pos = ctx.chans[idx]
            .freq_inc
            .wrapping_sub(ctx.chans[idx].freq_counter.wrapping_sub(FREQ_INC_REF as u32));
        ctx.chans[idx].freq_counter = 0;
        return true_0 != 0;
    } else {
        *pos = ctx.chans[idx].freq_inc;
        return false_0 != 0;
    };
}
fn update_sweep(ctx: &mut minigb_apu_ctx, idx: usize) {
    ctx.chans[idx].sweep.counter = ctx.chans[idx].sweep.counter.wrapping_add(ctx.chans[idx].sweep.inc);
    while ctx.chans[idx].sweep.counter > FREQ_INC_REF as u32 {
        if ctx.chans[idx].sweep.shift != 0 {
            let mut inc: u16 = (ctx.chans[idx].sweep.freq as i32
                >> ctx.chans[idx].sweep.shift as i32)
                as u16;
            if ctx.chans[idx].sweep.down != 0 {
                inc = (inc as i32 * -(1)) as u16;
            }
            ctx.chans[idx].freq =
                (ctx.chans[idx].sweep.freq as i32 + inc as i32) as u16;
            if ctx.chans[idx].freq as i32 > 2047 {
                ctx.chans[idx].enabled = 0;
            } else {
                set_note_freq(ctx, idx);
                ctx.chans[idx].sweep.freq = ctx.chans[idx].freq;
            }
        } else if ctx.chans[idx].sweep.rate != 0 {
            ctx.chans[idx].enabled = 0;
        }
        ctx.chans[idx].sweep.counter = ctx.chans[idx].sweep.counter.wrapping_sub(FREQ_INC_REF as u32);
    }
}
fn update_square(ctx: &mut minigb_apu_ctx, samples: &mut [i16], ch2: bool) {
    let idx = ch2 as usize;
    if ctx.chans[idx].powered == 0 || ctx.chans[idx].enabled == 0 {
        return;
    }
    set_note_freq(ctx, idx);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES as u32 {
        update_len(ctx, idx);
        if ctx.chans[idx].enabled == 0 {
            return;
        }
        update_env(ctx, idx);
        if !(ctx.chans[idx].volume == 0) {
            if !ch2 {
                update_sweep(ctx, idx);
            }
            let mut pos: u32 = 0;
            let mut prev_pos: u32 = 0;
            let mut sample: i32 = 0;
            while update_freq(ctx, idx, &mut pos) {
                ctx.chans[idx].square.duty_counter =
                    (ctx.chans[idx].square.duty_counter as i32
                        + 1
                        & 7) as u8;
                sample = (sample as u32).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div(ctx.chans[idx].freq_inc)
                        .wrapping_mul(ctx.chans[idx].val as u32),
                ) as i32 as i32;
                ctx.chans[idx].val = (if ctx.chans[idx].square.duty as i32
                    & (1)
                        << ctx.chans[idx].square.duty_counter as i32
                    != 0
                {
                    VOL_INIT_MAX / MAX_CHAN_VOLUME
                } else {
                    VOL_INIT_MIN / MAX_CHAN_VOLUME
                }) as i32;
                prev_pos = pos;
            }
            sample += ctx.chans[idx].val;
            sample = (sample as i32 * ctx.chans[idx].volume as i32) as i32;
            sample = (sample as i32 / 4) as i32;
            let left_sample = &mut samples[i.wrapping_add(0) as usize];
            *left_sample = (*left_sample as i32
                + (sample * ctx.chans[idx].on_left as i32 * ctx.vol_l) as i32)
                as i16;
            let right_sample = &mut samples[i.wrapping_add(1) as usize];
            *right_sample = (*right_sample as i32
                + (sample * ctx.chans[idx].on_right as i32 * ctx.vol_r) as i32)
                as i16;
        }
        i = i.wrapping_add(2);
    }
}
fn wave_sample(ctx: &mut minigb_apu_ctx,
    pos: u32,
    volume: u32,
) -> u8 {
    let mut sample: u8 = 0;
    sample = ctx.audio_mem[(0xff30u32)
        .wrapping_add(pos.wrapping_div(2))
        .wrapping_sub(AUDIO_ADDR_COMPENSATION as u32)
        as usize];
    if pos & 1 != 0 {
        sample = (sample as i32 & 0xf) as u8;
    } else {
        sample = (sample as i32 >> 4) as u8;
    }
    return (if volume != 0 {
        sample as i32 >> volume.wrapping_sub(1)
    } else {
        0
    }) as u8;
}
fn update_wave(ctx: &mut minigb_apu_ctx, samples: &mut [i16]) {
    let idx = 2;
    if ctx.chans[idx].powered == 0 || ctx.chans[idx].enabled == 0 || ctx.chans[idx].volume == 0 {
        return;
    }
    set_note_freq(ctx, idx);
    ctx.chans[idx].freq_inc = ctx.chans[idx].freq_inc.wrapping_mul(2);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES as u32 {
        update_len(ctx, idx);
        if ctx.chans[idx].enabled == 0 {
            return;
        }
        let mut pos: u32 = 0;
        let mut prev_pos: u32 = 0;
        let mut sample: i16 = 0;
        ctx.chans[idx].wave.sample = wave_sample(
            ctx,
            ctx.chans[idx].val as u32,
            ctx.chans[idx].volume as u32,
        );
        while update_freq(ctx, idx, &mut pos) {
            ctx.chans[idx].val = ctx.chans[idx].val + 1 & 31;
            sample = (sample as u32).wrapping_add(
                pos.wrapping_sub(prev_pos)
                    .wrapping_div(ctx.chans[idx].freq_inc)
                    .wrapping_mul(
                        (ctx.chans[idx].wave.sample as i16 as i32
                            - 8) as u32,
                    )
                    .wrapping_mul((AUDIO_SAMPLE_MAX / 64) as u32),
            ) as i16 as i16;
            ctx.chans[idx].wave.sample = wave_sample(
                ctx,
                ctx.chans[idx].val as u32,
                ctx.chans[idx].volume as u32,
            );
            prev_pos = pos;
        }
        sample = (sample as i32
            + (ctx.chans[idx].wave.sample as i16 as i32
                - 8)
                * (AUDIO_SAMPLE_MAX / 64) as i16
                    as i32) as i16;
        let mut div: [i16; 4] = [
            AUDIO_SAMPLE_MAX as i16,
            1,
            2,
            4,
        ];
        sample = (sample as i32 / div[ctx.chans[idx].volume as usize] as i32)
            as i16;
        sample = (sample as i32 / 4) as i16;
        let left_sample = &mut samples[i.wrapping_add(0) as usize];
        *left_sample = (*left_sample as i32
            + (sample as i32 * ctx.chans[idx].on_left as i32 * ctx.vol_l) as i32)
            as i16;
        let right_sample = &mut samples[i.wrapping_add(1) as usize];
        *right_sample = (*right_sample as i32
            + (sample as i32 * ctx.chans[idx].on_right as i32 * ctx.vol_r) as i32)
            as i16;
        i = i.wrapping_add(2);
    }
}
fn update_noise(ctx: &mut minigb_apu_ctx, samples: &mut [i16]) {
    let idx = 3;
    if ctx.chans[idx].freq as i32 >= 14 {
        ctx.chans[idx].enabled = 0;
    }
    if ctx.chans[idx].powered == 0 || ctx.chans[idx].enabled == 0 {
        return;
    }
    let lfsr_div_lut: [u32; 8] = [
        8,
        16,
        32,
        48,
        64,
        80,
        96,
        112,
    ];
    let mut freq: u32 = 0;
    freq = (DMG_CLOCK_FREQ_U as u32).wrapping_div(
        lfsr_div_lut[ctx.chans[idx].noise.lfsr_div as usize]
            << ctx.chans[idx].freq as i32,
    );
    ctx.chans[idx].freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as u32);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES as u32 {
        update_len(ctx, idx);
        if ctx.chans[idx].enabled == 0 {
            return;
        }
        update_env(ctx, idx);
        if !(ctx.chans[idx].volume == 0) {
            let mut pos: u32 = 0;
            let mut prev_pos: u32 = 0;
            let mut sample: i32 = 0;
            while update_freq(ctx, idx, &mut pos) {
                ctx.chans[idx].noise.lfsr_reg =
                    ((ctx.chans[idx].noise.lfsr_reg as i32)
                        << 1
                        | (ctx.chans[idx].val >= VOL_INIT_MAX as i32 / MAX_CHAN_VOLUME as i32)
                            as i32) as u16;
                if ctx.chans[idx].noise.lfsr_wide != 0 {
                    ctx.chans[idx].val = (if ctx.chans[idx].noise.lfsr_reg as i32
                        >> 14
                        & 1
                        ^ ctx.chans[idx].noise.lfsr_reg as i32
                            >> 13
                            & 1
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    }) as i32;
                } else {
                    ctx.chans[idx].val = (if ctx.chans[idx].noise.lfsr_reg as i32
                        >> 6
                        & 1
                        ^ ctx.chans[idx].noise.lfsr_reg as i32
                            >> 5
                            & 1
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    }) as i32;
                }
                sample = (sample as u32).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div(ctx.chans[idx].freq_inc)
                        .wrapping_mul(ctx.chans[idx].val as u32),
                ) as i32 as i32;
                prev_pos = pos;
            }
            sample += ctx.chans[idx].val;
            sample = (sample as i32 * ctx.chans[idx].volume as i32) as i32;
            sample = (sample as i32 / 4) as i32;
            let left_sample = &mut samples[i.wrapping_add(0) as usize];
            *left_sample = (*left_sample as i32
                + (sample * ctx.chans[idx].on_left as i32 * ctx.vol_l) as i32)
                as i16;
            let right_sample = &mut samples[i.wrapping_add(1) as usize];
            *right_sample = (*right_sample as i32
                + (sample * ctx.chans[idx].on_right as i32 * ctx.vol_r) as i32)
                as i16;
        }
        i = i.wrapping_add(2);
    }
}
pub fn minigb_apu_audio_callback(ctx: &mut minigb_apu_ctx, stream: &mut [i16]) {
    stream.fill(0);
    update_square(ctx, stream, 0 != 0);
    update_square(ctx, stream, 1 != 0);
    update_wave(ctx, stream);
    update_noise(ctx, stream);
}
fn chan_trigger(ctx: &mut minigb_apu_ctx, i: u8) {
    let idx = i as usize;
    chan_enable(ctx, i, 1 != 0);
    ctx.chans[idx].volume = ctx.chans[idx].volume_init;
    let inc_lut: [u32; 8] = [
        840,
        6720,
        3360,
        2240,
        1680,
        1344,
        1120,
        960,
    ];
    let mut val: u8 = 0;
    val = ctx.audio_mem[(0xff12
        + i as i32 * 5
        - AUDIO_ADDR_COMPENSATION) as usize];
    ctx.chans[idx].env.step = (val as i32 & 0x7) as u8;
    ctx.chans[idx].env.up = (val as i32 & 0x8) as u8;
    ctx.chans[idx].env.inc = inc_lut[ctx.chans[idx].env.step as usize];
    ctx.chans[idx].env.counter = 0;
    if i == 0 {
        let mut val_0: u8 =
            ctx.audio_mem[(0xff10 - AUDIO_ADDR_COMPENSATION) as usize];
        ctx.chans[idx].sweep.freq = ctx.chans[idx].freq;
        ctx.chans[idx].sweep.rate = (val_0 as i32 >> 4
            & 0x7) as u8;
        ctx.chans[idx].sweep.down = (val_0 as i32 & 0x8) as u8;
        ctx.chans[idx].sweep.shift = (val_0 as i32 & 0x7) as u8;
        ctx.chans[idx].sweep.inc = (if ctx.chans[idx].sweep.rate != 0 {
            128u32
                .wrapping_mul(FREQ_INC_REF as u32)
                .wrapping_div(
                    (ctx.chans[idx].sweep.rate as i32 * AUDIO_SAMPLE_RATE)
                        as u32,
                )
        } else {
            0
        }) as u32;
        ctx.chans[idx].sweep.counter = FREQ_INC_REF as u32;
    }
    let mut len_max: i32 = 64;
    if i as i32 == 2 {
        len_max = 256;
        ctx.chans[idx].val = 0;
    } else if i as i32 == 3 {
        ctx.chans[idx].noise.lfsr_reg = 0xffff;
        ctx.chans[idx].val = (VOL_INIT_MIN / MAX_CHAN_VOLUME) as i32;
    }
    ctx.chans[idx].len.inc = 256u32
        .wrapping_mul(FREQ_INC_REF as u32)
        .wrapping_div(
            (AUDIO_SAMPLE_RATE * (len_max - ctx.chans[idx].len.load as i32))
                as u32,
        ) as u32;
    ctx.chans[idx].len.counter = 0;
}
pub fn minigb_apu_audio_read(
    ctx: &mut minigb_apu_ctx,
    addr: u16,
) -> u8 {
    static ortab: [u8; 48] = [
        0x80,
        0x3f,
        0,
        0xff,
        0xbf,
        0xff,
        0x3f,
        0,
        0xff,
        0xbf,
        0x7f,
        0xff,
        0x9f,
        0xff,
        0xbf,
        0xff,
        0xff,
        0,
        0,
        0xbf,
        0,
        0,
        0x70,
        0xff,
        0xff,
        0xff,
        0xff,
        0xff,
        0xff,
        0xff,
        0xff,
        0xff,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    return (ctx.audio_mem[(addr as i32 - AUDIO_ADDR_COMPENSATION) as usize]
        as i32
        | ortab[(addr as i32 - AUDIO_ADDR_COMPENSATION) as usize]
            as i32) as u8;
}
pub fn minigb_apu_audio_write(
    ctx: &mut minigb_apu_ctx,
    addr: u16,
    val: u8,
) {
    let mut i: u8 = 0;
    if addr == 0xff26 {
        ctx.audio_mem[(addr as i32 - AUDIO_ADDR_COMPENSATION) as usize] =
            (val as i32 & 0x80) as u8;
        if val as i32 & 0x80 == 0 {
            ctx.audio_mem[..(0xff26 - AUDIO_ADDR_COMPENSATION) as usize].fill(0);
            ctx.chans[0].enabled = false_0 as u8;
            ctx.chans[1].enabled = false_0 as u8;
            ctx.chans[2].enabled = false_0 as u8;
            ctx.chans[3].enabled = false_0 as u8;
        }
        return;
    }
    if ctx.audio_mem[(0xff26 - AUDIO_ADDR_COMPENSATION) as usize]
        as i32
        == 0
    {
        return;
    }
    ctx.audio_mem[(addr as i32 - AUDIO_ADDR_COMPENSATION) as usize] = val;
    i = ((addr as i32 - AUDIO_ADDR_COMPENSATION) / 5)
        as u8;
    let mut current_block_52: u64;
    match addr as i32 {
        65298 | 65303 | 65313 => {
            ctx.chans[i as usize].volume_init =
                (val as i32 >> 4) as u8;
            ctx.chans[i as usize].powered =
                (val as i32 >> 3 != 0)
                    as i32 as u8;
            if ctx.chans[i as usize].powered != 0
                && ctx.chans[i as usize].enabled != 0
            {
                if ctx.chans[i as usize].env.step as i32
                    == 0
                    && ctx.chans[i as usize].env.inc != 0
                {
                    if val as i32 & 0x8 != 0 {
                        ctx.chans[i as usize].volume =
                            ctx.chans[i as usize].volume.wrapping_add(1);
                    } else {
                        ctx.chans[i as usize].volume =
                            (ctx.chans[i as usize].volume as i32
                                + 2) as u8;
                    }
                } else {
                    ctx.chans[i as usize].volume = (16
                        - ctx.chans[i as usize].volume as i32)
                        as u8;
                }
                ctx.chans[i as usize].volume =
                    (ctx.chans[i as usize].volume as i32
                        & 0xf) as u8;
                ctx.chans[i as usize].env.step =
                    (val as i32 & 0x7) as u8;
            }
            current_block_52 = 5891011138178424807;
        }
        65308 => {
            ctx.chans[i as usize].volume_init =
                (val as i32 >> 5 & 0x3)
                    as u8;
            ctx.chans[i as usize].volume = ctx.chans[i as usize].volume_init;
            current_block_52 = 5891011138178424807;
        }
        65297 | 65302 | 65312 => {
            let duty_lookup: [u8; 4] = [
                0x10,
                0x30,
                0x3c,
                0xcf,
            ];
            ctx.chans[i as usize].len.load =
                (val as i32 & 0x3f) as u8;
            ctx.chans[i as usize].square.duty =
                duty_lookup[(val as i32 >> 6) as usize];
            current_block_52 = 5891011138178424807;
        }
        65307 => {
            ctx.chans[i as usize].len.load = val;
            current_block_52 = 5891011138178424807;
        }
        65299 | 65304 | 65309 => {
            ctx.chans[i as usize].freq = (ctx.chans[i as usize].freq as i32
                & 0xff00)
                as u16;
            ctx.chans[i as usize].freq = (ctx.chans[i as usize].freq as i32
                | val as i32)
                as u16;
            current_block_52 = 5891011138178424807;
        }
        65306 => {
            ctx.chans[i as usize].powered =
                (val as i32 & 0x80 != 0)
                    as i32 as u8;
            chan_enable(
                ctx,
                i,
                val as i32 & 0x80 != 0,
            );
            current_block_52 = 5891011138178424807;
        }
        65300 | 65305 | 65310 => {
            ctx.chans[i as usize].freq = (ctx.chans[i as usize].freq as i32
                & 0xff)
                as u16;
            ctx.chans[i as usize].freq = (ctx.chans[i as usize].freq as i32
                | (val as i32 & 0x7)
                    << 8)
                as u16;
            current_block_52 = 9196619179599823550;
        }
        65315 => {
            current_block_52 = 9196619179599823550;
        }
        65314 => {
            ctx.chans[3].freq =
                (val as i32 >> 4) as u16;
            ctx.chans[3]
                .noise
                .lfsr_wide = (val as i32 & 0x8 == 0)
                as i32 as u8;
            ctx.chans[3]
                .noise
                .lfsr_div = (val as i32 & 0x7) as u8;
            current_block_52 = 5891011138178424807;
        }
        65316 => {
            ctx.vol_l = (val as i32 >> 4
                & 0x7) as i32;
            ctx.vol_r = (val as i32 & 0x7) as i32;
            current_block_52 = 5891011138178424807;
        }
        65317 => {
            let mut j: u8 = 0;
            while (j as i32) < 4 {
                ctx.chans[j as usize].on_left =
                    (val as i32 >> 4 + j as i32
                        & 1) as u8;
                ctx.chans[j as usize].on_right = (val as i32
                    >> j as i32
                    & 1)
                    as u8;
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
            ctx.chans[i as usize].len.enabled =
                (val as i32 & 0x40) as u8;
            if val as i32 & 0x80 != 0 {
                chan_trigger(ctx, i);
            }
        }
        _ => {}
    };
}
pub fn minigb_apu_audio_init(ctx: &mut minigb_apu_ctx) {
    ctx.chans = Default::default();
    ctx.chans[1].val = -(1) as i32;
    ctx.chans[0].val =
        ctx.chans[1].val;
    let regs_init: [u8; 23] = [
        0x80,
        0xbf,
        0xf3,
        0xff,
        0x3f,
        0xff,
        0x3f,
        0,
        0xff,
        0x3f,
        0x7f,
        0xff,
        0x9f,
        0xff,
        0x3f,
        0xff,
        0xff,
        0,
        0,
        0x3f,
        0x77,
        0xf3,
        0xf1,
    ];
    let mut i: u8 = 0;
    while (i as usize) < ::core::mem::size_of::<[u8; 23]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff10 + i as i32) as u16,
            regs_init[i as usize],
        );
        i = i.wrapping_add(1);
    }
    let wave_init: [u8; 16] = [
        0xac,
        0xdd,
        0xda,
        0x48,
        0x36,
        0x2,
        0xcf,
        0x16,
        0x2c,
        0x4,
        0xe5,
        0x2c,
        0xac,
        0xdd,
        0xda,
        0x48,
    ];
    let mut i_0: u8 = 0;
    while (i_0 as usize) < ::core::mem::size_of::<[u8; 16]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff30 + i_0 as i32) as u16,
            wave_init[i_0 as usize],
        );
        i_0 = i_0.wrapping_add(1);
    }
}
