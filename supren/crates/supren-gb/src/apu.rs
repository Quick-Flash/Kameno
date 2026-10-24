/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// C2Rust output from Walnut-CGB; see retained upstream MIT license files.
// C2Rust output from Walnut-CGB examples/sdl2/minigb_apu.
#[derive(Copy, Clone, Default)]
pub struct ChanLenCtr {
    pub enabled: u8,
    pub counter: u32,
}
#[derive(Copy, Clone, Default)]
pub struct ChanVolEnv {
    pub step: u8,
    pub up: u8,
    pub counter: u32,
    pub inc: u32,
}
#[derive(Copy, Clone, Default)]
pub struct ChanFreqSweep {
    pub rate: u8,
    pub shift: u8,
    pub down: u8,
    pub freq: u16,
    pub counter: u32,
    pub enabled: bool,
    pub negate_used: bool,
}
#[derive(Copy, Clone, Default)]
pub struct Chan {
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
    pub len: ChanLenCtr,
    pub env: ChanVolEnv,
    pub sweep: ChanFreqSweep,
    pub square: SquareChannel,
    pub wave: WaveChannel,
    pub noise: NoiseChannel,
}
#[derive(Copy, Clone, Default)]
pub struct WaveChannel {
    pub sample: u8,
    pub position: u8,
    pub timer: u16,
    pub read_window: u8,
}
#[derive(Copy, Clone, Default)]
pub struct NoiseChannel {
    pub lfsr_reg: u16,
    pub lfsr_wide: u8,
    pub lfsr_div: u8,
}
#[derive(Copy, Clone, Default)]
pub struct SquareChannel {
    pub duty: u8,
    pub duty_counter: u8,
}
#[derive(Copy, Clone)]
pub struct ApuCtx {
    pub chans: [Chan; 4],
    pub vol_l: i32,
    pub vol_r: i32,
    pub audio_mem: [u8; 48],
    pub frame_step: u8,
    pub cgb_mode: bool,
}
impl Default for ApuCtx {
    fn default() -> Self {
        ApuCtx { chans: [Chan::default(); 4], vol_l: 0, vol_r: 0, audio_mem: [0; 48], frame_step: 0, cgb_mode: false }
    }
}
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
pub const DMG_CLOCK_FREQ_U: u32 = DMG_CLOCK_FREQ;
pub const AUDIO_NSAMPLES: u32 =
    AUDIO_SAMPLES.wrapping_mul(2);
pub const FREQ_INC_MULT: i32 = 105;
pub const FREQ_INC_REF: i32 = AUDIO_SAMPLE_RATE * FREQ_INC_MULT;
pub const MAX_CHAN_VOLUME: i32 = 15;
fn set_note_freq(ctx: &mut ApuCtx, idx: usize) {
    let freq: u32 = DMG_CLOCK_FREQ_U
        .wrapping_div(4)
        .wrapping_div((2048 - i32::from(ctx.chans[idx].freq)) as u32);
    ctx.chans[idx].freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as u32);
}
fn chan_enable(ctx: &mut ApuCtx, i: u8, enable: bool) {
    let val: u8;
    // A trigger cannot enable a channel whose DAC is off (Blargg sound
    // 02-len ctr, subtests 13–15).
    ctx.chans[usize::from(i)].enabled =
        u8::from(enable && ctx.chans[usize::from(i)].powered != 0);
    val = (ctx.audio_mem[(0xff26 - AUDIO_ADDR_COMPENSATION) as usize]
        as i32
        & 0x80
        | i32::from(ctx.chans[3].enabled)
            << 3
        | i32::from(ctx.chans[2].enabled)
            << 2
        | i32::from(ctx.chans[1].enabled)
            << 1
        | i32::from(ctx.chans[0].enabled)
            << 0) as u8;
    ctx.audio_mem[(0xff26 - AUDIO_ADDR_COMPENSATION) as usize] = val;
}
fn update_env(ctx: &mut ApuCtx, idx: usize) {
    ctx.chans[idx].env.counter = ctx.chans[idx].env.counter.wrapping_add(ctx.chans[idx].env.inc);
    while ctx.chans[idx].env.counter > FREQ_INC_REF as u32 {
        if ctx.chans[idx].env.step != 0 {
            ctx.chans[idx].volume = (i32::from(ctx.chans[idx].volume)
                + if ctx.chans[idx].env.up != 0 {
                    1
                } else {
                    -(1)
                }) as u8;
            if ctx.chans[idx].volume == 0
                || i32::from(ctx.chans[idx].volume) == MAX_CHAN_VOLUME
            {
                ctx.chans[idx].env.inc = 0;
            }
            ctx.chans[idx].volume = (if 0
                > (if 15 <= i32::from(ctx.chans[idx].volume) {
                    15
                } else {
                    i32::from(ctx.chans[idx].volume)
                }) {
                0
            } else if 15 <= i32::from(ctx.chans[idx].volume) {
                15
            } else {
                i32::from(ctx.chans[idx].volume)
            }) as u8;
        }
        ctx.chans[idx].env.counter = ctx.chans[idx].env.counter.wrapping_sub(FREQ_INC_REF as u32);
    }
}
/// DIV-APU falling edge (512 Hz at either CPU speed).
/// Blargg sound 02/03 and 07 constrain length clocks and write-side edges.
pub(crate) fn clock_frame_sequencer(ctx: &mut ApuCtx) {
    if ctx.audio_mem[0x16] & 0x80 == 0 {
        return;
    }
    if ctx.frame_step & 1 == 0 {
        for idx in 0..4 {
            clock_length(ctx, idx);
        }
    }
    if ctx.frame_step == 2 || ctx.frame_step == 6 {
        clock_sweep(ctx);
    }
    ctx.frame_step = (ctx.frame_step + 1) & 7;
}

fn clock_length(ctx: &mut ApuCtx, idx: usize) {
    if ctx.chans[idx].len.enabled != 0 && ctx.chans[idx].len.counter != 0 {
        ctx.chans[idx].len.counter -= 1;
        if ctx.chans[idx].len.counter == 0 {
            chan_enable(ctx, idx as u8, false);
        }
    }
}
fn update_freq(ctx: &mut ApuCtx, idx: usize, pos: &mut u32) -> bool {
    let inc: u32 = ctx.chans[idx].freq_inc.wrapping_sub(*pos);
    ctx.chans[idx].freq_counter = ctx.chans[idx].freq_counter.wrapping_add(inc);
    if ctx.chans[idx].freq_counter > FREQ_INC_REF as u32 {
        *pos = ctx.chans[idx]
            .freq_inc
            .wrapping_sub(ctx.chans[idx].freq_counter.wrapping_sub(FREQ_INC_REF as u32));
        ctx.chans[idx].freq_counter = 0;
        return true;
    } else {
        *pos = ctx.chans[idx].freq_inc;
        return false;
    };
}
fn sweep_calculate(ctx: &mut ApuCtx) -> u16 {
    let sweep = &mut ctx.chans[0].sweep;
    let delta = sweep.freq >> sweep.shift;
    let value = if sweep.down != 0 {
        sweep.negate_used = true;
        sweep.freq - delta
    } else {
        sweep.freq + delta
    };
    if value > 2047 {
        chan_enable(ctx, 0, false);
    }
    value
}

fn clock_sweep(ctx: &mut ApuCtx) {
    let sweep = &mut ctx.chans[0].sweep;
    if sweep.counter != 0 {
        sweep.counter -= 1;
    }
    if sweep.counter != 0 {
        return;
    }
    sweep.counter = if sweep.rate == 0 { 8 } else { u32::from(sweep.rate) };
    if !sweep.enabled || sweep.rate == 0 {
        return;
    }
    let value = sweep_calculate(ctx);
    if value <= 2047 && ctx.chans[0].sweep.shift != 0 {
        ctx.chans[0].sweep.freq = value;
        ctx.chans[0].freq = value;
        ctx.audio_mem[3] = value as u8;
        ctx.audio_mem[4] = (ctx.audio_mem[4] & !7) | (value >> 8) as u8;
        sweep_calculate(ctx);
    }
}
fn update_square(ctx: &mut ApuCtx, samples: &mut [i16], ch2: bool) {
    let idx = usize::from(ch2);
    if ctx.chans[idx].powered == 0 || ctx.chans[idx].enabled == 0 {
        return;
    }
    set_note_freq(ctx, idx);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES {
        if ctx.chans[idx].enabled == 0 {
            return;
        }
        update_env(ctx, idx);
        if !(ctx.chans[idx].volume == 0) {
            let mut pos: u32 = 0;
            let mut prev_pos: u32 = 0;
            let mut sample: i32 = 0;
            while update_freq(ctx, idx, &mut pos) {
                ctx.chans[idx].square.duty_counter =
                    (i32::from(ctx.chans[idx].square.duty_counter)
                        + 1
                        & 7) as u8;
                sample = (sample as u32).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div(ctx.chans[idx].freq_inc)
                        .wrapping_mul(ctx.chans[idx].val as u32),
                ) as i32;
                ctx.chans[idx].val = if i32::from(ctx.chans[idx].square.duty)
                    & (1)
                        << i32::from(ctx.chans[idx].square.duty_counter)
                    != 0
                {
                    VOL_INIT_MAX / MAX_CHAN_VOLUME
                } else {
                    VOL_INIT_MIN / MAX_CHAN_VOLUME
                };
                prev_pos = pos;
            }
            sample += ctx.chans[idx].val;
            sample = sample * i32::from(ctx.chans[idx].volume);
            sample = sample / 4;
            let left_sample = &mut samples[i.wrapping_add(0) as usize];
            *left_sample = (*left_sample as i32
                + (sample * i32::from(ctx.chans[idx].on_left) * ctx.vol_l))
                as i16;
            let right_sample = &mut samples[i.wrapping_add(1) as usize];
            *right_sample = (*right_sample as i32
                + (sample * i32::from(ctx.chans[idx].on_right) * ctx.vol_r))
                as i16;
        }
        i = i.wrapping_add(2);
    }
}
/// Wave RAM accesses follow the channel timer, including when volume is zero.
pub(crate) fn advance_wave(ctx: &mut ApuCtx, cycles: u32) {
    let channel = &mut ctx.chans[2];
    channel.wave.read_window = channel.wave.read_window.saturating_sub(cycles.min(2) as u8);
    if channel.enabled == 0 || channel.powered == 0 || cycles == 0 {
        return;
    }
    if cycles < u32::from(channel.wave.timer) {
        channel.wave.timer -= cycles as u16;
        return;
    }
    let period = u32::from((2048 - channel.freq) * 2);
    let elapsed = cycles - u32::from(channel.wave.timer);
    let samples = 1 + elapsed / period;
    let since_fetch = elapsed % period;
    channel.wave.timer = (period - since_fetch) as u16;
    channel.wave.position = ((u32::from(channel.wave.position) + samples) & 31) as u8;
    channel.wave.read_window = 2u32.saturating_sub(since_fetch) as u8;
}

fn wave_ram_address(ctx: &ApuCtx, addr: u16) -> Option<usize> {
    if ctx.chans[2].enabled == 0 {
        Some(usize::from(addr - 0xff10))
    } else if ctx.cgb_mode || ctx.chans[2].wave.read_window != 0 {
        Some(0x20 + usize::from(ctx.chans[2].wave.position / 2))
    } else {
        None
    }
}

fn wave_sample(ctx: &mut ApuCtx,
    pos: u32,
    volume: u32,
) -> u8 {
    let mut sample: u8;
    sample = ctx.audio_mem[(0xff30u32)
        .wrapping_add(pos.wrapping_div(2))
        .wrapping_sub(AUDIO_ADDR_COMPENSATION as u32)
        as usize];
    if pos & 1 != 0 {
        sample = sample & 0xf;
    } else {
        sample = (i32::from(sample) >> 4) as u8;
    }
    return (if volume != 0 {
        i32::from(sample) >> volume.wrapping_sub(1)
    } else {
        0
    }) as u8;
}
fn update_wave(ctx: &mut ApuCtx, samples: &mut [i16]) {
    let idx = 2;
    if ctx.chans[idx].powered == 0 || ctx.chans[idx].enabled == 0 || ctx.chans[idx].volume == 0 {
        return;
    }
    set_note_freq(ctx, idx);
    ctx.chans[idx].freq_inc = ctx.chans[idx].freq_inc.wrapping_mul(2);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES {
        if ctx.chans[idx].enabled == 0 {
            return;
        }
        let mut pos: u32 = 0;
        let mut prev_pos: u32 = 0;
        let mut sample: i16 = 0;
        ctx.chans[idx].wave.sample = wave_sample(
            ctx,
            ctx.chans[idx].val as u32,
            u32::from(ctx.chans[idx].volume),
        );
        while update_freq(ctx, idx, &mut pos) {
            ctx.chans[idx].val = ctx.chans[idx].val + 1 & 31;
            sample = (sample as u32).wrapping_add(
                pos.wrapping_sub(prev_pos)
                    .wrapping_div(ctx.chans[idx].freq_inc)
                    .wrapping_mul(
                        (i16::from(ctx.chans[idx].wave.sample) as i32
                            - 8) as u32,
                    )
                    .wrapping_mul((AUDIO_SAMPLE_MAX / 64) as u32),
            ) as i16;
            ctx.chans[idx].wave.sample = wave_sample(
                ctx,
                ctx.chans[idx].val as u32,
                u32::from(ctx.chans[idx].volume),
            );
            prev_pos = pos;
        }
        sample = (i32::from(sample)
            + (i16::from(ctx.chans[idx].wave.sample) as i32
                - 8)
                * (AUDIO_SAMPLE_MAX / 64) as i16
                    as i32) as i16;
        let div: [i16; 4] = [
            AUDIO_SAMPLE_MAX as i16,
            1,
            2,
            4,
        ];
        sample = (i32::from(sample) / div[usize::from(ctx.chans[idx].volume)] as i32)
            as i16;
        sample = (i32::from(sample) / 4) as i16;
        let left_sample = &mut samples[i.wrapping_add(0) as usize];
        *left_sample = (*left_sample as i32
            + (i32::from(sample) * i32::from(ctx.chans[idx].on_left) * ctx.vol_l))
            as i16;
        let right_sample = &mut samples[i.wrapping_add(1) as usize];
        *right_sample = (*right_sample as i32
            + (i32::from(sample) * i32::from(ctx.chans[idx].on_right) * ctx.vol_r))
            as i16;
        i = i.wrapping_add(2);
    }
}
fn update_noise(ctx: &mut ApuCtx, samples: &mut [i16]) {
    let idx = 3;
    if i32::from(ctx.chans[idx].freq) >= 14 {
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
    let freq: u32;
    freq = DMG_CLOCK_FREQ_U.wrapping_div(
        lfsr_div_lut[usize::from(ctx.chans[idx].noise.lfsr_div)]
            << i32::from(ctx.chans[idx].freq),
    );
    ctx.chans[idx].freq_inc = freq.wrapping_mul((FREQ_INC_REF / AUDIO_SAMPLE_RATE) as u32);
    let mut i: u32 = 0;
    while i < AUDIO_NSAMPLES {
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
                    (i32::from(ctx.chans[idx].noise.lfsr_reg)
                        << 1
                        | (ctx.chans[idx].val >= VOL_INIT_MAX / MAX_CHAN_VOLUME)
                            as i32) as u16;
                if ctx.chans[idx].noise.lfsr_wide != 0 {
                    ctx.chans[idx].val = if i32::from(ctx.chans[idx].noise.lfsr_reg)
                        >> 14
                        & 1
                        ^ i32::from(ctx.chans[idx].noise.lfsr_reg)
                            >> 13
                            & 1
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    };
                } else {
                    ctx.chans[idx].val = if i32::from(ctx.chans[idx].noise.lfsr_reg)
                        >> 6
                        & 1
                        ^ i32::from(ctx.chans[idx].noise.lfsr_reg)
                            >> 5
                            & 1
                        == 0
                    {
                        VOL_INIT_MAX / MAX_CHAN_VOLUME
                    } else {
                        VOL_INIT_MIN / MAX_CHAN_VOLUME
                    };
                }
                sample = (sample as u32).wrapping_add(
                    pos.wrapping_sub(prev_pos)
                        .wrapping_div(ctx.chans[idx].freq_inc)
                        .wrapping_mul(ctx.chans[idx].val as u32),
                ) as i32;
                prev_pos = pos;
            }
            sample += ctx.chans[idx].val;
            sample = sample * i32::from(ctx.chans[idx].volume);
            sample = sample / 4;
            let left_sample = &mut samples[i.wrapping_add(0) as usize];
            *left_sample = (*left_sample as i32
                + (sample * i32::from(ctx.chans[idx].on_left) * ctx.vol_l))
                as i16;
            let right_sample = &mut samples[i.wrapping_add(1) as usize];
            *right_sample = (*right_sample as i32
                + (sample * i32::from(ctx.chans[idx].on_right) * ctx.vol_r))
                as i16;
        }
        i = i.wrapping_add(2);
    }
}
pub fn minigb_apu_audio_callback(ctx: &mut ApuCtx, stream: &mut [i16]) {
    stream.fill(0);
    update_square(ctx, stream, 0 != 0);
    update_square(ctx, stream, 1 != 0);
    update_wave(ctx, stream);
    update_noise(ctx, stream);
}
fn chan_trigger(ctx: &mut ApuCtx, i: u8) {
    let idx = usize::from(i);
    // DMG retrigger during the fetch pipeline corrupts the first RAM bytes.
    // Blargg dmg_sound/10-wave trigger while on checks the hardware pattern.
    if idx == 2 && !ctx.cgb_mode && ctx.chans[2].enabled != 0
        && ctx.chans[2].wave.timer == 2
    {
        let source = usize::from(((ctx.chans[2].wave.position + 1) & 31) / 2);
        if source < 4 {
            ctx.audio_mem[0x20] = ctx.audio_mem[0x20 + source];
        } else {
            let start = 0x20 + (source & !3);
            ctx.audio_mem.copy_within(start..start + 4, 0x20);
        }
    }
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
    let val: u8;
    val = ctx.audio_mem[(0xff12
        + i32::from(i) * 5
        - AUDIO_ADDR_COMPENSATION) as usize];
    ctx.chans[idx].env.step = val & 0x7;
    ctx.chans[idx].env.up = val & 0x8;
    ctx.chans[idx].env.inc = inc_lut[usize::from(ctx.chans[idx].env.step)];
    ctx.chans[idx].env.counter = 0;
    if i == 0 {
        let val_0: u8 =
            ctx.audio_mem[(0xff10 - AUDIO_ADDR_COMPENSATION) as usize];
        ctx.chans[idx].sweep.freq = ctx.chans[idx].freq;
        ctx.chans[idx].sweep.rate = (i32::from(val_0) >> 4
            & 0x7) as u8;
        ctx.chans[idx].sweep.down = val_0 & 0x8;
        ctx.chans[idx].sweep.shift = val_0 & 0x7;
        ctx.chans[idx].sweep.counter = if ctx.chans[idx].sweep.rate == 0 {
            8
        } else {
            u32::from(ctx.chans[idx].sweep.rate)
        };
        ctx.chans[idx].sweep.enabled =
            ctx.chans[idx].sweep.rate != 0 || ctx.chans[idx].sweep.shift != 0;
        ctx.chans[idx].sweep.negate_used = false;
        if ctx.chans[idx].sweep.shift != 0 {
            sweep_calculate(ctx);
        }
    }
    let mut len_max: i32 = 64;
    if i32::from(i) == 2 {
        len_max = 256;
        ctx.chans[idx].wave.position = 0;
        ctx.chans[idx].wave.timer = (2048 - ctx.chans[idx].freq) * 2 + 6;
        ctx.chans[idx].wave.read_window = 0;
        ctx.chans[idx].val = 0;
    } else if i32::from(i) == 3 {
        ctx.chans[idx].noise.lfsr_reg = 0xffff;
        ctx.chans[idx].val = VOL_INIT_MIN / MAX_CHAN_VOLUME;
    }
    if ctx.chans[idx].len.counter == 0 {
        ctx.chans[idx].len.counter = len_max as u32;
        if ctx.chans[idx].len.enabled != 0 && ctx.frame_step & 1 != 0 {
            clock_length(ctx, idx);
        }
    }
}
pub fn minigb_apu_audio_read(
    ctx: &mut ApuCtx,
    addr: u16,
) -> u8 {
    if addr >= 0xff30 {
        return wave_ram_address(ctx, addr).map_or(0xff, |offset| ctx.audio_mem[offset]);
    }
    static ORTAB: [u8; 48] = [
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
    return (ctx.audio_mem[(i32::from(addr) - AUDIO_ADDR_COMPENSATION) as usize]
        as i32
        | ORTAB[(i32::from(addr) - AUDIO_ADDR_COMPENSATION) as usize]
            as i32) as u8;
}
pub fn minigb_apu_audio_write(
    ctx: &mut ApuCtx,
    addr: u16,
    val: u8,
) {
    let i: u8;
    if addr >= 0xff30 {
        if let Some(offset) = wave_ram_address(ctx, addr) {
            ctx.audio_mem[offset] = val;
        }
        return;
    }
    if addr == 0xff26 {
        let was_on = ctx.audio_mem[0x16] & 0x80 != 0;
        let on = val & 0x80 != 0;
        if was_on && !on {
            ctx.audio_mem[..0x16].fill(0);
            for channel in &mut ctx.chans {
                let length = channel.len;
                *channel = Chan::default();
                if !ctx.cgb_mode {
                    channel.len.counter = length.counter;
                }
            }
            ctx.vol_l = 0;
            ctx.vol_r = 0;
        }
        if !was_on && on {
            ctx.frame_step = 0;
        }
        ctx.audio_mem[0x16] = if on { 0x80 | (ctx.audio_mem[0x16] & 0x0f) } else { 0 };
        return;
    }
    if ctx.audio_mem[0x16] & 0x80 == 0 {
        // DMG length registers remain writable while powered off; CGB ignores them.
        if !ctx.cgb_mode {
            match addr {
                0xff11 | 0xff16 | 0xff20 => {
                    let idx = usize::from((addr - 0xff10) / 5);
                    ctx.chans[idx].len.counter = 64 - u32::from(val & 0x3f);
                }
                0xff1b => {
                    ctx.chans[2].len.counter = 256 - u32::from(val);
                }
                _ => {}
            }
        }
        return;
    }
    ctx.audio_mem[(i32::from(addr) - AUDIO_ADDR_COMPENSATION) as usize] = val;
    i = ((i32::from(addr) - AUDIO_ADDR_COMPENSATION) / 5)
        as u8;
    let current_block_52: u64;
    match i32::from(addr) {
        65296 => {
            if ctx.chans[0].sweep.negate_used && val & 8 == 0 {
                chan_enable(ctx, 0, false);
            }
            ctx.chans[0].sweep.rate = (val >> 4) & 7;
            ctx.chans[0].sweep.down = val & 8;
            ctx.chans[0].sweep.shift = val & 7;
            current_block_52 = 5891011138178424807;
        }
        65298 | 65303 | 65313 => {
            ctx.chans[usize::from(i)].volume_init =
                (i32::from(val) >> 4) as u8;
            ctx.chans[usize::from(i)].powered =
                (i32::from(val) >> 3 != 0)
                    as i32 as u8;
            if ctx.chans[usize::from(i)].powered == 0 {
                chan_enable(ctx, i, false);
            }
            if ctx.chans[usize::from(i)].powered != 0
                && ctx.chans[usize::from(i)].enabled != 0
            {
                if ctx.chans[usize::from(i)].env.step as i32
                    == 0
                    && ctx.chans[usize::from(i)].env.inc != 0
                {
                    if i32::from(val) & 0x8 != 0 {
                        ctx.chans[usize::from(i)].volume =
                            ctx.chans[usize::from(i)].volume.wrapping_add(1);
                    } else {
                        ctx.chans[usize::from(i)].volume =
                            ctx.chans[usize::from(i)].volume.wrapping_add(2);
                    }
                } else {
                    ctx.chans[usize::from(i)].volume = (16
                        - ctx.chans[usize::from(i)].volume as i32)
                        as u8;
                }
                ctx.chans[usize::from(i)].volume =
                    ctx.chans[usize::from(i)].volume & 0xf;
                ctx.chans[usize::from(i)].env.step =
                    val & 0x7;
            }
            current_block_52 = 5891011138178424807;
        }
        65308 => {
            ctx.chans[usize::from(i)].volume_init =
                (i32::from(val) >> 5 & 0x3)
                    as u8;
            ctx.chans[usize::from(i)].volume = ctx.chans[usize::from(i)].volume_init;
            current_block_52 = 5891011138178424807;
        }
        65297 | 65302 | 65312 => {
            let duty_lookup: [u8; 4] = [
                0x10,
                0x30,
                0x3c,
                0xcf,
            ];
            ctx.chans[usize::from(i)].len.counter = 64 - u32::from(val & 0x3f);
            ctx.chans[usize::from(i)].square.duty =
                duty_lookup[(i32::from(val) >> 6) as usize];
            current_block_52 = 5891011138178424807;
        }
        65307 => {
            ctx.chans[usize::from(i)].len.counter = 256 - u32::from(val);
            current_block_52 = 5891011138178424807;
        }
        65299 | 65304 | 65309 => {
            ctx.chans[usize::from(i)].freq = ctx.chans[usize::from(i)].freq & 0xff00;
            ctx.chans[usize::from(i)].freq = (ctx.chans[usize::from(i)].freq as i32
                | i32::from(val))
                as u16;
            current_block_52 = 5891011138178424807;
        }
        65306 => {
            ctx.chans[usize::from(i)].powered =
                (i32::from(val) & 0x80 != 0)
                    as i32 as u8;
            // Powering the wave DAC on does not trigger the channel.
            if ctx.chans[usize::from(i)].powered == 0 {
                chan_enable(ctx, i, false);
            }
            current_block_52 = 5891011138178424807;
        }
        65300 | 65305 | 65310 => {
            ctx.chans[usize::from(i)].freq = ctx.chans[usize::from(i)].freq & 0xff;
            ctx.chans[usize::from(i)].freq = (ctx.chans[usize::from(i)].freq as i32
                | (i32::from(val) & 0x7)
                    << 8)
                as u16;
            current_block_52 = 9196619179599823550;
        }
        65315 => {
            current_block_52 = 9196619179599823550;
        }
        65314 => {
            ctx.chans[3].freq =
                (i32::from(val) >> 4) as u16;
            ctx.chans[3]
                .noise
                .lfsr_wide = (i32::from(val) & 0x8 == 0)
                as i32 as u8;
            ctx.chans[3]
                .noise
                .lfsr_div = val & 0x7;
            current_block_52 = 5891011138178424807;
        }
        65316 => {
            ctx.vol_l = i32::from(val) >> 4
                & 0x7;
            ctx.vol_r = i32::from(val) & 0x7;
            current_block_52 = 5891011138178424807;
        }
        65317 => {
            let mut j: u8 = 0;
            while i32::from(j) < 4 {
                ctx.chans[usize::from(j)].on_left =
                    (i32::from(val) >> 4 + i32::from(j)
                        & 1) as u8;
                ctx.chans[usize::from(j)].on_right = (i32::from(val)
                    >> i32::from(j)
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
            let was_enabled = ctx.chans[usize::from(i)].len.enabled != 0;
            ctx.chans[usize::from(i)].len.enabled = val & 0x40;
            if !was_enabled && val & 0x40 != 0 && ctx.frame_step & 1 != 0 {
                clock_length(ctx, usize::from(i));
            }
            if i32::from(val) & 0x80 != 0 {
                chan_trigger(ctx, i);
            }
        }
        _ => {}
    };
}
pub fn minigb_apu_audio_init(ctx: &mut ApuCtx) {
    ctx.chans = Default::default();
    ctx.chans[1].val = -1_i32;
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
    while usize::from(i) < ::core::mem::size_of::<[u8; 23]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff10 + i32::from(i)) as u16,
            regs_init[usize::from(i)],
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
    while usize::from(i_0) < ::core::mem::size_of::<[u8; 16]>() as usize {
        minigb_apu_audio_write(
            ctx,
            (0xff30 + i32::from(i_0)) as u16,
            wave_init[usize::from(i_0)],
        );
        i_0 = i_0.wrapping_add(1);
    }
}

#[cfg(test)]
mod dac_tests {
    use super::*;

    // Blargg dmg_sound/cgb_sound source/02-len ctr.s, subtests 13–15:
    // DAC off disables immediately; DAC on alone does not enable; triggering
    // with DAC off does not enable. NR52 exposes channel state to the CPU.
    const CHANNELS: [(u16, u16, u8, u8); 4] = [
        (0xff12, 0xff14, 0x08, 1),
        (0xff17, 0xff19, 0x08, 2),
        (0xff1a, 0xff1e, 0x80, 4),
        (0xff21, 0xff23, 0x08, 8),
    ];

    #[test]
    fn dac_power_and_channel_trigger_are_distinct() {
        for (dac, trigger, on, mask) in CHANNELS {
            let mut ctx = ApuCtx::default();
            minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
            minigb_apu_audio_write(&mut ctx, dac, on);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, 0);
            minigb_apu_audio_write(&mut ctx, trigger, 0x80);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, mask);
            minigb_apu_audio_write(&mut ctx, dac, 0);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, 0);
            minigb_apu_audio_write(&mut ctx, trigger, 0x80);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, 0);
            minigb_apu_audio_write(&mut ctx, dac, on);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, 0);
            minigb_apu_audio_write(&mut ctx, trigger, 0x80);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, mask);
        }
    }

    #[test]
    fn power_cycle_clears_dac_enable_before_next_trigger() {
        // Blargg sound source/11-regs after power.s: powering off clears
        // NR12; a later NR14 trigger cannot enable channel 1. Check all DACs.
        for (dac, trigger, on, mask) in CHANNELS {
            let mut ctx = ApuCtx::default();
            minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
            minigb_apu_audio_write(&mut ctx, dac, on);
            minigb_apu_audio_write(&mut ctx, trigger, 0x80);
            minigb_apu_audio_write(&mut ctx, 0xff26, 0);
            minigb_apu_audio_write(&mut ctx, dac, on);
            minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
            minigb_apu_audio_write(&mut ctx, trigger, 0x80);
            assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & mask, 0);
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    #[test]
    fn length_keeps_counting_when_channel_is_disabled() {
        let mut ctx = ApuCtx::default();
        minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
        minigb_apu_audio_write(&mut ctx, 0xff11, 60);
        minigb_apu_audio_write(&mut ctx, 0xff14, 0x40);
        for _ in 0..4 {
            clock_frame_sequencer(&mut ctx);
        }
        assert_eq!(ctx.chans[0].len.counter, 2);
        minigb_apu_audio_write(&mut ctx, 0xff12, 8);
        minigb_apu_audio_write(&mut ctx, 0xff14, 0xc0);
        assert_eq!(ctx.chans[0].len.counter, 2);
        assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & 1, 1);
        for _ in 0..4 {
            clock_frame_sequencer(&mut ctx);
        }
        assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & 1, 0);
    }

    #[test]
    fn trigger_reload_obeys_extra_length_clock() {
        let mut ctx = ApuCtx::default();
        minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
        minigb_apu_audio_write(&mut ctx, 0xff12, 8);
        ctx.frame_step = 1;
        minigb_apu_audio_write(&mut ctx, 0xff11, 63);
        minigb_apu_audio_write(&mut ctx, 0xff14, 0xc0);
        assert_eq!(ctx.chans[0].len.counter, 63);
        assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & 1, 1);
    }

    #[test]
    fn sweep_trigger_checks_overflow_without_updating_frequency() {
        let mut ctx = ApuCtx::default();
        minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
        minigb_apu_audio_write(&mut ctx, 0xff12, 8);
        minigb_apu_audio_write(&mut ctx, 0xff10, 0x11);
        minigb_apu_audio_write(&mut ctx, 0xff13, 0xff);
        minigb_apu_audio_write(&mut ctx, 0xff14, 0x87);
        assert_eq!(ctx.chans[0].freq, 2047);
        assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff26) & 1, 0);
    }

    #[test]
    fn wave_timer_runs_at_zero_volume_without_audio_callback() {
        let mut ctx = ApuCtx::default();
        ctx.cgb_mode = true;
        minigb_apu_audio_write(&mut ctx, 0xff26, 0x80);
        minigb_apu_audio_write(&mut ctx, 0xff31, 0x11);
        minigb_apu_audio_write(&mut ctx, 0xff1a, 0x80);
        minigb_apu_audio_write(&mut ctx, 0xff1d, 0xff);
        minigb_apu_audio_write(&mut ctx, 0xff1e, 0x87);
        advance_wave(&mut ctx, 10);
        assert_eq!(minigb_apu_audio_read(&mut ctx, 0xff30), 0x11);
    }
}
