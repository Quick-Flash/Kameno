/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The sound synthesizer: four channels playing sound effects from cart
//! memory, and the music sequencer that starts them.
//!
//! Sound effects are 68 bytes at 0x3200: 32 notes of 16 bits (pitch 0-5,
//! waveform 6-8, volume 9-11, effect 12-14, custom instrument 15), then
//! editor mode, speed, loop start and loop end. Music patterns are four
//! bytes at 0x3100: an sfx per channel (bit 6 disables it), with the loop
//! start, loop end and stop flags in bit 7 of the first three.

use crate::fix::Fix;

pub const SAMPLE_RATE: u32 = 22050;
/// Samples per note at speed 1.
const SAMPLES_PER_TICK: u32 = 183;
const SFX: usize = 0x3200;
const MUSIC: usize = 0x3100;
/// Samples mixed at a time.
const RUN_MAX: usize = 128;

#[derive(Clone, Copy, Default)]
struct Note {
    pitch: u8,
    waveform: u8,
    volume: f32,
    effect: u8,
}

impl Note {
    fn read(memory: &[u8], sfx: usize, index: usize) -> Note {
        let at = SFX + sfx * 68 + index * 2;
        let bits = u16::from(memory[at]) | u16::from(memory[at + 1]) << 8;
        Note {
            pitch: (bits & 63) as u8,
            waveform: (bits >> 6 & 7) as u8,
            volume: f32::from((bits >> 9 & 7) as u8) / 7.0,
            effect: (bits >> 12 & 7) as u8,
        }
    }
}

/// A sound effect as read from memory.
#[derive(Default)]
struct Sound {
    sfx: Option<usize>,
    notes: [Note; 32],
    note_length: u32,
    loop_start: usize,
    loop_end: usize,
}

impl Sound {
    fn read(memory: &[u8], sfx: Option<usize>) -> Self {
        let Some(index) = sfx else { return Self::default() };
        let base = SFX + index * 68;
        Self {
            sfx,
            notes: core::array::from_fn(|note| Note::read(memory, index, note)),
            note_length: u32::from(memory[base + 65]).max(1) * SAMPLES_PER_TICK,
            loop_start: usize::from(memory[base + 66]),
            loop_end: usize::from(memory[base + 67]),
        }
    }
}

/// One channel playing one sound effect.
#[derive(Clone, Copy, Default)]
struct Channel {
    sfx: Option<usize>,
    /// Note index and samples into it.
    note: usize,
    sample: u32,
    end: usize,
    /// Oscillator phase in [0, 1) and the previous note (for slides).
    phase: f32,
    previous: Note,
    noise: u32,
    noise_value: f32,
    /// `sfx(-2)`: finish without looping again.
    released: bool,
    /// The last pitch played and its phase increment per sample.
    pitch: f32,
    increment: f32,
}

#[derive(Default)]
pub struct Audio {
    effects: [Channel; 4],
    /// The music's channels. One is silent, but goes on, while an effect
    /// plays on the same channel.
    music: [Channel; 4],
    pattern: Option<usize>,
    /// Channels that effects take only when asked for by number while music
    /// plays, and the pattern's progress in samples.
    reserved: u8,
    music_sample: u32,
    pattern_length: u32,
    music_volume: f32,
    fade_step: f32,
}

impl Audio {
    /// `sfx(n, channel, offset, length)`: -1 stops, -2 releases a loop;
    /// channel -1 picks a free channel.
    pub fn sfx(&mut self, n: i32, channel: i32, offset: i32, length: i32) {
        if n < 0 {
            let stop = |c: &mut Channel| {
                if n == -1 {
                    c.sfx = None;
                } else {
                    // Release: let the effect run to its end without looping.
                    c.released = true;
                }
            };
            match usize::try_from(channel).ok().filter(|&c| c < 4) {
                Some(c) if self.effects[c].sfx.is_some() => stop(&mut self.effects[c]),
                Some(c) => stop(&mut self.music[c]),
                None => self.effects.iter_mut().for_each(stop),
            }
            return;
        }
        let sfx = (n & 63) as usize;
        let index = match usize::try_from(channel).ok().filter(|&c| c < 4) {
            Some(c) => c,
            None => {
                // Prefer a channel already playing this effect, then a
                // silent one, then one with only music.
                let reserved = if self.pattern.is_some() { self.reserved } else { 0 };
                let pick = |wanted: &dyn Fn(usize) -> bool| (0..4).find(|&c| reserved >> c & 1 == 0 && wanted(c));
                let effect = |c: usize| self.effects[c].sfx;
                match pick(&|c| effect(c) == Some(sfx))
                    .or_else(|| pick(&|c| effect(c).is_none() && self.music[c].sfx.is_none()))
                    .or_else(|| pick(&|c| effect(c).is_none()))
                    .or_else(|| pick(&|_| true))
                {
                    Some(c) => c,
                    None => return,
                }
            }
        };
        let offset = offset.clamp(0, 31) as usize;
        self.effects[index] = Channel {
            sfx: Some(sfx),
            note: offset,
            end: (offset + length.clamp(0, 32) as usize).min(32),
            noise: self.effects[index].noise | 1,
            ..Channel::default()
        };
    }

    /// `music(n, fade, mask)`: -1 stops.
    pub fn music(&mut self, memory: &[u8], n: i32, fade: i32, mask: i32) {
        if n < 0 {
            if fade > 0 {
                self.fade_step = -1.0 / (fade as f32 * SAMPLE_RATE as f32 / 1000.0);
            } else {
                self.stop_music();
            }
            return;
        }
        self.reserved = mask as u8 & 15;
        self.music_volume = if fade > 0 { 0.0 } else { 1.0 };
        self.fade_step = if fade > 0 {
            1.0 / (fade as f32 * SAMPLE_RATE as f32 / 1000.0)
        } else {
            0.0
        };
        self.start_pattern(memory, (n & 63) as usize);
    }

    fn stop_music(&mut self) {
        self.pattern = None;
        for channel in &mut self.music {
            channel.sfx = None;
        }
    }

    fn start_pattern(&mut self, memory: &[u8], pattern: usize) {
        self.pattern = Some(pattern);
        self.music_sample = 0;
        let bytes = &memory[MUSIC + pattern * 4..MUSIC + pattern * 4 + 4];
        let mut length = None;
        let mut longest = 0;
        for (index, &byte) in bytes.iter().enumerate() {
            let channel = &mut self.music[index];
            channel.sfx = None;
            if byte & 0x40 != 0 {
                continue;
            }
            let sfx = usize::from(byte & 63);
            let speed = u32::from(memory[SFX + sfx * 68 + 65]).max(1);
            let (loop_start, loop_end) = (memory[SFX + sfx * 68 + 66], memory[SFX + sfx * 68 + 67]);
            let duration = speed * SAMPLES_PER_TICK * 32;
            longest = longest.max(duration);
            // The pattern lasts as long as its first channel that does not loop.
            if length.is_none() && loop_end <= loop_start {
                length = Some(duration);
            }
            *channel = Channel {
                sfx: Some(sfx),
                end: 32,
                noise: channel.noise | 1,
                ..Channel::default()
            };
        }
        self.pattern_length = length.unwrap_or(longest).max(SAMPLES_PER_TICK);
    }

    /// Advance the music to its next pattern at the end of this one.
    fn next_pattern(&mut self, memory: &[u8]) {
        let Some(pattern) = self.pattern else { return };
        let flags = |p: usize, i: usize| memory[MUSIC + p * 4 + i] & 0x80 != 0;
        if flags(pattern, 2) {
            self.stop_music();
            return;
        }
        let next = if flags(pattern, 1) {
            // Back to the nearest loop start at or before this pattern.
            (0..=pattern).rev().find(|&p| flags(p, 0)).unwrap_or(0)
        } else if pattern + 1 < 64 {
            pattern + 1
        } else {
            self.stop_music();
            return;
        };
        // An empty pattern (all channels off) ends the music.
        if (0..4).all(|i| memory[MUSIC + next * 4 + i] & 0x40 != 0) {
            self.stop_music();
            return;
        }
        self.start_pattern(memory, next);
    }

    /// What is heard on a channel, if anything.
    fn heard(&self, channel: usize) -> Option<&Channel> {
        let playing = |channels: &'_ [Channel; 4]| channels.get(channel).is_some_and(|c| c.sfx.is_some());
        if playing(&self.effects) {
            self.effects.get(channel)
        } else if playing(&self.music) {
            self.music.get(channel)
        } else {
            None
        }
    }

    pub fn channel_sfx(&self, channel: usize) -> Fix {
        Fix::from_int(self.heard(channel).and_then(|c| c.sfx).map_or(-1, |s| s as i32))
    }

    pub fn channel_note(&self, channel: usize) -> Fix {
        Fix::from_int(self.heard(channel).map_or(-1, |c| c.note as i32))
    }

    pub fn music_pattern(&self) -> Fix {
        Fix::from_int(self.pattern.map_or(-1, |p| p as i32))
    }

    /// Mix `out.len()` mono samples at [`SAMPLE_RATE`].
    pub fn render(&mut self, memory: &[u8], out: &mut [i16]) {
        if out.is_empty() {
            return;
        }
        let effects = self.effects.map(|c| Sound::read(memory, c.sfx));
        let mut music = self.music.map(|c| Sound::read(memory, c.sfx));
        let mut out = out;
        while !out.is_empty() {
            let mut run = out.len().min(RUN_MAX);
            if self.pattern.is_some() {
                if self.fade_step != 0.0 {
                    // The volume changes with every sample.
                    run = 1;
                    self.music_volume = (self.music_volume + self.fade_step).clamp(0.0, 1.0);
                    if self.fade_step < 0.0 && self.music_volume <= 0.0 {
                        self.stop_music();
                        self.fade_step = 0.0;
                    } else if self.fade_step > 0.0 && self.music_volume >= 1.0 {
                        self.fade_step = 0.0;
                    }
                }
                run = run.min(self.pattern_length.saturating_sub(self.music_sample).max(1) as usize);
            }
            let mut mix = [0.0; RUN_MAX];
            let mix = &mut mix[..run];
            for index in 0..4 {
                let covered = self.effects[index].sfx.is_some();
                self.effects[index].add(&effects[index], 1.0, mix);
                self.music[index].add(&music[index], if covered { 0.0 } else { self.music_volume }, mix);
            }
            let (samples, rest) = out.split_at_mut(run);
            for (sample, mix) in samples.iter_mut().zip(mix) {
                *sample = (*mix * 0.25 * 32767.0).clamp(-32767.0, 32767.0) as i16;
            }
            out = rest;
            if self.pattern.is_some() {
                self.music_sample += run as u32;
                if self.music_sample >= self.pattern_length {
                    self.next_pattern(memory);
                    for (sound, channel) in music.iter_mut().zip(&self.music) {
                        if sound.sfx != channel.sfx {
                            *sound = Sound::read(memory, channel.sfx);
                        }
                    }
                }
            }
        }
    }
}

/// Frequency of a PICO-8 pitch: 33 is A4, 440 Hz.
fn frequency(pitch: f32) -> f32 {
    440.0 * exp2((pitch - 33.0) / 12.0)
}

fn exp2(x: f32) -> f32 {
    let whole = x.floor_approx();
    let fraction = x - whole;
    // 2^f on [0, 1) by a cubic, max error about 1e-4.
    let poly = 1.0 + fraction * (0.695_556_2 + fraction * (0.226_173_6 + fraction * 0.078_024_5));
    poly * f32::from_bits(((whole as i32 + 127).clamp(1, 254) as u32) << 23)
}

trait FloorApprox {
    fn floor_approx(self) -> f32;
}

impl FloorApprox for f32 {
    fn floor_approx(self) -> f32 {
        let truncated = self as i32 as f32;
        if truncated > self {
            truncated - 1.0
        } else {
            truncated
        }
    }
}

impl Channel {
    /// Add the next samples of this channel, each in [-1, 1] times `gain`.
    fn add(&mut self, sound: &Sound, gain: f32, mut mix: &mut [f32]) {
        let &Sound { ref notes, note_length, loop_start, loop_end, .. } = sound;
        while self.sfx.is_some() && !mix.is_empty() {
            if self.sample >= note_length {
                self.sample = 0;
                self.previous = notes[self.note];
                self.note += 1;
                if loop_end > loop_start && self.note >= loop_end && !self.released {
                    self.note = loop_start;
                }
                if self.note >= self.end || self.note >= 32 {
                    self.sfx = None;
                    return;
                }
            }
            let note = notes[self.note];
            let left = note_length.saturating_sub(self.sample).max(1) as usize;
            let (run, rest) = mix.split_at_mut(left.min(mix.len()));
            mix = rest;
            if note.volume * gain == 0.0 {
                self.sample += run.len() as u32;
            } else if note.effect != 0 || note.waveform >= 6 {
                for mix in run {
                    *mix += self.step(note, notes, note_length) * gain;
                }
            } else {
                self.sample += run.len() as u32;
                self.tune(f32::from(note.pitch));
                match note.waveform {
                    0 => self.play(note.volume, gain, run, triangle),
                    1 => self.play(note.volume, gain, run, tilted_saw),
                    2 => self.play(note.volume, gain, run, saw),
                    3 => self.play(note.volume, gain, run, square),
                    4 => self.play(note.volume, gain, run, pulse),
                    _ => self.play(note.volume, gain, run, organ),
                }
            }
        }
    }

    /// Add samples of a steady note.
    #[inline(always)]
    fn play(&mut self, volume: f32, gain: f32, run: &mut [f32], wave: impl Fn(f32) -> f32) {
        let (mut phase, increment) = (self.phase, self.increment);
        for mix in run {
            phase = fraction_nonnegative(phase + increment);
            *mix += wave(phase) * volume * 0.5 * gain;
        }
        self.phase = phase;
    }

    fn tune(&mut self, pitch: f32) {
        if pitch != self.pitch || self.increment == 0.0 {
            self.pitch = pitch;
            self.increment = frequency(pitch) / SAMPLE_RATE as f32;
        }
    }

    /// The next sample of a note, in [-1, 1].
    fn step(&mut self, note: Note, notes: &[Note; 32], note_length: u32) -> f32 {
        let sample = self.sample;
        self.sample += 1;
        // Only pitch/envelope effects and waveform 7 use note progress.
        // The other common effects avoid a divide on every sample.
        let progress = if (1..=5).contains(&note.effect) || note.waveform == 7 {
            sample as f32 / note_length as f32
        } else {
            0.0
        };
        let mut pitch = f32::from(note.pitch);
        let mut volume = note.volume;
        match note.effect {
            1 => {
                let previous = f32::from(self.previous.pitch);
                pitch = previous + (pitch - previous) * progress;
            }
            2 => pitch += 0.25 * triangle(fraction_nonnegative(progress * 8.0)),
            3 => pitch *= 1.0 - progress,
            4 => volume *= progress,
            5 => volume *= 1.0 - progress,
            6 | 7 => {
                // Arpeggio over the group of four notes this one is in.
                let rate = if note.effect == 6 { 4.0 } else { 8.0 };
                let group = self.note & !3;
                let step = ((self.sample as f32 / (rate * SAMPLES_PER_TICK as f32)) as usize) & 3;
                pitch = f32::from(notes[group + step].pitch);
            }
            _ => {}
        }
        self.tune(pitch);
        let increment = self.increment;
        let previous_phase = self.phase;
        self.phase = fraction_nonnegative(self.phase + increment);
        let t = self.phase;
        let wave = match note.waveform {
            0 => triangle(t),
            1 => tilted_saw(t),
            2 => saw(t),
            3 => square(t),
            4 => pulse(t),
            5 => organ(t),
            6 => {
                // Noise: a new random level each oscillator period.
                if self.phase < previous_phase || self.noise_value == 0.0 {
                    self.noise ^= self.noise << 13;
                    self.noise ^= self.noise >> 17;
                    self.noise ^= self.noise << 5;
                    self.noise_value = (self.noise & 0xffff) as f32 / 32768.0 - 1.0;
                }
                self.noise_value
            }
            _ => (triangle(t) + triangle(fraction_nonnegative(t + progress * 0.25))) * 0.5,
        };
        wave * volume * 0.5
    }
}

/// Fractional part for the small, nonnegative phase values used by the
/// oscillators. The callers keep `value` below 8, so truncation is floor and
/// this avoids the floating remainder helper emitted for `% 1.0`.
#[inline(always)]
fn fraction_nonnegative(value: f32) -> f32 {
    value - (value as u32 as f32)
}

/// A triangle wave over phase [0, 1), in [-1, 1].
fn triangle(t: f32) -> f32 {
    if t < 0.5 {
        t * 4.0 - 1.0
    } else {
        3.0 - t * 4.0
    }
}

/// Rises for 7/8 of the period.
fn tilted_saw(t: f32) -> f32 {
    if t < 0.875 {
        t / 0.875 * 2.0 - 1.0
    } else {
        (1.0 - t) / 0.125 * 2.0 - 1.0
    }
}

fn saw(t: f32) -> f32 {
    t * 2.0 - 1.0
}

fn square(t: f32) -> f32 {
    if t < 0.5 { 1.0 } else { -1.0 }
}

fn pulse(t: f32) -> f32 {
    if t < 0.3125 { 1.0 } else { -1.0 }
}

fn organ(t: f32) -> f32 {
    (triangle(t) + triangle(fraction_nonnegative(t * 2.0)) * 0.5) * 0.66
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    /// Sfx `sfx`: 32 loud square notes, one tick each.
    fn loud(memory: &mut [u8], sfx: usize) {
        for note in 0..32 {
            let bits: u16 = 33 | 3 << 6 | 7 << 9;
            memory[SFX + sfx * 68 + note * 2..][..2].copy_from_slice(&bits.to_le_bytes());
        }
        memory[SFX + sfx * 68 + 65] = 1;
    }

    /// Render `ticks` note lengths; the loudest sample.
    fn play(audio: &mut Audio, memory: &[u8], ticks: usize) -> i16 {
        let mut out = vec![0; ticks * SAMPLES_PER_TICK as usize];
        audio.render(memory, &mut out);
        out.iter().map(|s| s.abs()).max().unwrap_or(0)
    }

    fn cart(channels: usize) -> Vec<u8> {
        let mut memory = vec![0; 0x8000];
        for sfx in 0..4 {
            loud(&mut memory, sfx);
            memory[MUSIC + sfx] = if sfx < channels { sfx as u8 } else { 0x40 };
        }
        // An effect of four notes: the rest is silent, and it ends there.
        loud(&mut memory, 9);
        memory
    }

    #[test]
    fn music_goes_on_after_an_effect_on_its_channel() {
        let memory = cart(1);
        let mut audio = Audio::default();
        audio.music(&memory, 0, 0, 0);
        assert!(play(&mut audio, &memory, 2) > 0);
        audio.sfx(9, 0, 0, 4);
        play(&mut audio, &memory, 2);
        assert_eq!(audio.channel_sfx(0), Fix::from_int(9), "the effect covers the music");
        play(&mut audio, &memory, 3);
        assert_eq!(audio.channel_sfx(0), Fix::from_int(0));
        assert!(play(&mut audio, &memory, 1) > 0, "heard again");
        assert!(audio.channel_note(0) >= Fix::from_int(7), "where it would have been");
    }

    #[test]
    fn effects_borrow_channels_the_music_does_not_reserve() {
        let memory = cart(4);
        let mut audio = Audio::default();
        audio.music(&memory, 0, 0, 0b0111);
        audio.sfx(9, -1, 0, 4);
        assert_eq!(audio.channel_sfx(3), Fix::from_int(9), "the one left over");
        audio.music(&memory, 0, 0, 15);
        audio.sfx(-1, -1, 0, 0);
        audio.sfx(9, -1, 0, 4);
        assert!((0..4).all(|c| audio.channel_sfx(c) == Fix::from_int(c as i32)), "all reserved");
        audio.sfx(9, 2, 0, 4);
        assert_eq!(audio.channel_sfx(2), Fix::from_int(9), "unless asked for");
        audio.sfx(-1, 2, 0, 0);
        assert_eq!(audio.channel_sfx(2), Fix::from_int(2), "music again");
    }
}
