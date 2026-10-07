/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ATMlib score playback. Scores stay in flash; four oscillators run at
//! original 31,250 Hz before conversion to the audio output's 44,100 Hz.
//! Reference: MrBlinky/Arduboy-homemade-package, libraries/ATMlib/src/ATMlib.cpp.
use core::num::NonZeroU8;
use supren_no_panic::no_panic;

use super::{SongId, audio_data::SONGS};

const NOTES: [u16; 64] = [
    0, 262, 277, 294, 311, 330, 349, 370, 392, 415, 440, 466, 494, 523, 554, 587, 622, 659, 698,
    740, 784, 831, 880, 932, 988, 1047, 1109, 1175, 1245, 1319, 1397, 1480, 1568, 1661, 1760, 1865,
    1976, 2093, 2217, 2349, 2489, 2637, 2794, 2960, 3136, 3322, 3520, 3729, 3951, 4186, 4435, 4699,
    4978, 5274, 5588, 5920, 6272, 6645, 7040, 7459, 7902, 8372, 8870, 9397,
];
#[derive(Clone, Copy, Default)]
struct Frame {
    ptr: usize,
    track: u8,
    counter: u8,
}
#[derive(Clone, Copy, Default)]
struct Channel {
    frame: Frame,
    stack: [Frame; 7],
    depth: usize,
    delay: u16,
    note: u8,
    freq: u16,
    phase: u16,
    volume: u8,
    reset_volume: u8,
    transpose: u8,
    slide: i8,
    cut: Option<u8>,
    cut_count: u8,
    vibrato: u8,
    vibrato_config: u8,
    vibrato_count: u8,
}
/// Tempo a song starts at.
const START_TEMPO: NonZeroU8 = NonZeroU8::new(25).unwrap();

pub struct MusicVoice {
    score: &'static [u8],
    channels: [Channel; 4],
    repeats: [u8; 4],
    /// Never zero: it divides the sample rate, and a score that sets zero is
    /// rejected as a fault.
    tempo: NonZeroU8,
    countdown: u16,
    fraction: u32,
    sample: i16,
    noise: u16,
    active: bool,
    fault: bool,
}
impl Default for MusicVoice {
    #[no_panic]
    fn default() -> Self {
        Self {
            score: &[],
            channels: [Channel::default(); 4],
            repeats: [0; 4],
            tempo: START_TEMPO,
            countdown: 0,
            fraction: 0,
            sample: 0,
            noise: 0,
            active: false,
            fault: false,
        }
    }
}

impl MusicVoice {
    #[no_panic]
    pub fn start(&mut self, song: SongId) {
        *self = Self {
            score: SONGS[song as usize],
            tempo: START_TEMPO,
            noise: 1,
            ..Self::default()
        };
        if self.score.is_empty() {
            return;
        }
        self.active = true;
        let header = 1 + self.score[0] as usize * 2;
        for i in 0..4 {
            if let Some(&track) = self.score.get(header + i) {
                if let Some(ptr) = self.track(track) {
                    self.channels[i].frame.ptr = ptr;
                } else {
                    self.fail();
                }
            } else {
                self.fail();
            }
        }
    }
    #[no_panic]
    pub fn is_active(&self) -> bool {
        self.active
    }
    #[no_panic]
    fn fail(&mut self) {
        self.active = false;
        self.fault = true;
        self.sample = 0;
    }
    #[no_panic]
    fn track(&self, track: u8) -> Option<usize> {
        if track >= *self.score.first()? {
            return None;
        }
        let index = 1 + track as usize * 2;
        let offset = u16::from_le_bytes([*self.score.get(index)?, *self.score.get(index + 1)?]);
        let ptr = 1 + self.score[0] as usize * 2 + 4 + offset as usize;
        (ptr < self.score.len()).then_some(ptr)
    }
    #[no_panic]
    fn byte(&self, ch: &mut Channel) -> Option<u8> {
        let value = *self.score.get(ch.frame.ptr)?;
        ch.frame.ptr += 1;
        Some(value)
    }
    #[no_panic]
    fn vle(&self, ch: &mut Channel) -> Option<u16> {
        let mut value = 0u32;
        for _ in 0..3 {
            let byte = self.byte(ch)?;
            value = (value << 7) | u32::from(byte & 127);
            if byte & 128 == 0 {
                return u16::try_from(value).ok();
            }
        }
        None
    }
    #[no_panic]
    fn commands(&mut self, ch: &mut Channel) -> Option<()> {
        for _ in 0..512 {
            let cmd = self.byte(ch)?;
            match cmd {
                0..=63 => {
                    ch.note = if cmd == 0 {
                        0
                    } else {
                        cmd.wrapping_add(ch.transpose)
                    };
                    ch.freq = *NOTES.get(ch.note as usize)?;
                    ch.volume = ch.reset_volume;
                    if ch.cut.is_some_and(|v| v & 32 != 0) {
                        ch.cut_count = 0;
                    }
                }
                0x40 => {
                    ch.volume = self.byte(ch)?;
                    ch.reset_volume = ch.volume;
                }
                0x41 => ch.slide = self.byte(ch)? as i8,
                0x43 => ch.slide = 0,
                0x4b => ch.transpose = ch.transpose.wrapping_add(self.byte(ch)?),
                0x4c => ch.transpose = self.byte(ch)?,
                0x4d => ch.transpose = 0,
                0x4e | 0x50 => {
                    ch.vibrato = self.byte(ch)?;
                    ch.vibrato_config =
                        self.byte(ch)?
                            .wrapping_add(if cmd == 0x50 { 64 } else { 0 });
                }
                0x4f | 0x51 => ch.vibrato = 0,
                0x54 => ch.cut = Some(self.byte(ch)?),
                0x55 => ch.cut = None,
                0x9c | 0x9d => {
                    let tempo = self.byte(ch)?;
                    self.tempo = NonZeroU8::new(if cmd == 0x9c {
                        self.tempo.get().wrapping_add(tempo)
                    } else {
                        tempo
                    })?;
                }
                0x9e => {
                    for i in 0..4 {
                        self.repeats[i] = self.byte(ch)?;
                    }
                }
                0x9f => {
                    ch.volume = 0;
                    ch.delay = u16::MAX;
                }
                0xa0..=0xdf => ch.delay = u16::from(cmd - 159),
                0xe0 => ch.delay = self.vle(ch)?.checked_add(65)?,
                0xfc | 0xfd => {
                    let counter = if cmd == 0xfd { self.byte(ch)? } else { 0 };
                    let track = self.byte(ch)?;
                    if track != ch.frame.track {
                        *ch.stack.get_mut(ch.depth)? = ch.frame;
                        ch.depth += 1;
                    }
                    ch.frame = Frame {
                        ptr: self.track(track)?,
                        track,
                        counter,
                    };
                }
                0xfe => {
                    if ch.frame.counter > 0 || ch.depth == 0 {
                        ch.frame.counter = ch.frame.counter.saturating_sub(1);
                        ch.frame.ptr = self.track(ch.frame.track)?;
                    } else {
                        ch.depth -= 1;
                        ch.frame = *ch.stack.get(ch.depth)?;
                    }
                }
                _ => return None,
            }
            if ch.delay != 0 {
                return Some(());
            }
        }
        None
    }
    #[no_panic]
    fn tick(&mut self) {
        for i in 0..4 {
            let mut ch = self.channels[i];
            // AVR volume arithmetic preserves values above 63 (some scores use 80).
            ch.volume = (i16::from(ch.volume) + i16::from(ch.slide)).max(0) as u8;
            if let Some(timing) = ch.cut.filter(|_| ch.note != 0) {
                if ch.cut_count & 31 < timing & 31 {
                    ch.cut_count += 1;
                } else {
                    ch.cut_count = if ch.cut_count & 0xe0 == 0 { 32 } else { 0 };
                    let note = if ch.cut_count == 0 { ch.note } else { 0 };
                    ch.freq = NOTES
                        .get(note.wrapping_add(ch.transpose) as usize)
                        .copied()
                        .unwrap_or(0);
                }
            }
            if ch.vibrato != 0 {
                let frequency = ch.vibrato_config & 64 != 0;
                let value = if frequency { ch.freq } else { ch.volume as u16 } as i32;
                let delta =
                    i32::from(ch.vibrato) * if ch.vibrato_count & 128 != 0 { 1 } else { -1 };
                if frequency {
                    ch.freq = (value + delta).clamp(0, 9397) as u16;
                } else {
                    ch.volume = (value + delta).max(0) as u8;
                }
                if ch.vibrato_count & 31 < ch.vibrato_config & 31 {
                    ch.vibrato_count += 1;
                } else {
                    ch.vibrato_count = if ch.vibrato_count & 128 == 0 { 128 } else { 0 };
                }
            }
            if ch.delay == 0 && self.commands(&mut ch).is_none() {
                self.fail();
                return;
            }
            if ch.delay != u16::MAX {
                ch.delay = ch.delay.saturating_sub(1);
            }
            self.channels[i] = ch;
        }
        if self.channels.iter().all(|ch| ch.delay == u16::MAX) {
            if self.repeats.iter().all(|v| *v == 0) {
                self.active = false;
            } else {
                for i in 0..4 {
                    let Some(ptr) = self.track(self.repeats[i]) else {
                        self.fail();
                        return;
                    };
                    self.channels[i].frame.ptr = ptr;
                    self.channels[i].delay = 0;
                }
            }
        }
    }
    #[no_panic]
    fn native_sample(&mut self) -> i16 {
        if !self.active {
            return 0;
        }
        if self.countdown == 0 {
            self.tick();
            if !self.active {
                return 0;
            }
            self.countdown = 15_625 / core::num::NonZeroU16::from(self.tempo);
        }
        self.countdown -= 1;
        if !self.active {
            return 0;
        }
        let mut sum = 0i32;
        for (i, ch) in self.channels.iter_mut().enumerate() {
            ch.phase = ch.phase.wrapping_add(ch.freq);
            let vol = i32::from(ch.volume);
            sum += match i {
                0 => {
                    if ch.phase < 0xc000 {
                        vol
                    } else {
                        -vol
                    }
                }
                1 => {
                    if ch.phase < 0x8000 {
                        vol
                    } else {
                        -vol
                    }
                }
                2 => {
                    let mut phase = (ch.phase >> 8) as u8 as i8;
                    if phase < 0 {
                        phase = !phase;
                    }
                    let triangle = i32::from(phase) * 2 - 128;
                    (triangle * vol) >> 7
                }
                _ => {
                    self.noise <<= 1;
                    if self.noise & 0x8000 != 0 {
                        self.noise ^= 1;
                    }
                    if self.noise & 0x4000 != 0 {
                        self.noise ^= 1;
                    }
                    if self.noise & 0x8000 == 0 {
                        vol / 2
                    } else {
                        -vol / 2
                    }
                }
            };
        }
        (sum * 48).clamp(i16::MIN as i32, i16::MAX as i32) as i16
    }
    #[no_panic]
    pub fn mix_into(&mut self, words: &mut [u32], volume: u8) {
        // Every path that clears `active` also leaves `sample` at 0, and
        // `start` resets `fraction`, so skipping adds the same silence.
        if !self.active {
            return;
        }
        for word in words {
            self.fraction += 31_250;
            if self.fraction >= 44_100 {
                self.fraction -= 44_100;
                self.sample = self.native_sample();
            }
            let sample = (i32::from(self.sample) * i32::from(volume.min(100)) / 100) as i16;
            let left = ((*word >> 16) as u16 as i16).saturating_add(sample);
            let right = (*word as u16 as i16).saturating_add(sample);
            *word = (u32::from(left as u16) << 16) | u32::from(right as u16);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_note_timing_slide_and_repeat_match_score() {
        let mut voice = MusicVoice::default();
        voice.start(SongId::Field);
        voice.tick();
        assert_eq!(voice.channels[0].note, 14);
        assert_eq!(voice.channels[0].freq, 554);
        assert_eq!(voice.channels[0].volume, 48);
        assert_eq!(voice.channels[0].delay, 7);
        for _ in 0..7 {
            voice.tick();
        }
        assert_eq!(voice.channels[0].volume, 0);
        assert_eq!(voice.channels[0].delay, 0);
        voice.tick();
        assert_eq!(voice.channels[0].volume, 48);
        assert_eq!(voice.channels[0].delay, 3);
        for _ in 0..9000 {
            voice.tick();
        }
        assert!(voice.is_active());
        assert!(!voice.fault);
    }

    #[test]
    fn title_nested_calls_set_tempo_and_advance_notes() {
        let mut voice = MusicVoice::default();
        voice.start(SongId::Title);
        voice.tick();
        assert_eq!(voice.tempo.get(), 50);
        assert_eq!(voice.channels[1].note, 37);
        assert_eq!(voice.channels[1].depth, 2);
        for _ in 0..16 {
            voice.tick();
        }
        assert_eq!(voice.channels[1].note, 40);
    }

    #[test]
    fn pulse_and_square_have_original_duty_cycles() {
        for (channel, expected) in [(0, [48, 48, -48, 48]), (1, [48, -48, -48, 48])] {
            let mut voice = MusicVoice {
                active: true,
                countdown: 10,
                ..MusicVoice::default()
            };
            voice.channels[channel].freq = 16_384;
            voice.channels[channel].volume = 1;
            for sample in expected {
                assert_eq!(voice.native_sample(), sample);
            }
        }
    }

    #[test]
    fn invalid_score_stops_without_panicking_or_emitting_audio() {
        // One track, four entries, illegal zero tempo.
        let mut voice = MusicVoice {
            score: &[1, 0, 0, 0, 0, 0, 0, 0x9d, 0],
            active: true,
            tempo: START_TEMPO,
            ..MusicVoice::default()
        };
        for ch in &mut voice.channels {
            ch.frame.ptr = 7;
        }
        assert_eq!(voice.native_sample(), 0);
        assert!(voice.fault);
        assert!(!voice.is_active());
    }

    #[test]
    fn every_score_plays_without_invalid_commands() {
        for song in [
            SongId::Field,
            SongId::Swamp,
            SongId::DarkForest,
            SongId::Canyon,
            SongId::BadNews,
            SongId::Name,
            SongId::Title,
            SongId::Battle,
            SongId::YouDied,
        ] {
            let mut voice = MusicVoice::default();
            voice.start(song);
            let mut words = [0; 441];
            let mut audible = false;
            for _ in 0..200 {
                words.fill(0);
                voice.mix_into(&mut words, 100);
                audible |= words.iter().any(|v| *v != 0);
            }
            assert!(!voice.fault, "invalid intro {song:?}");
            assert!(audible, "silent {song:?}");
            for tick in 0..30_000 {
                if !voice.active {
                    break;
                }
                voice.tick();
                assert!(!voice.fault, "invalid {song:?} at tick {tick}");
            }
            voice.start(SongId::None);
            words.fill(0);
            voice.mix_into(&mut words, 100);
            assert!(words.iter().all(|v| *v == 0));
        }
    }
}
