/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small PICO-8 SFX voice used by Cryomancer's firmware audio bridge.

use super::data::{MUSIC_DATA, SFX_DATA};

const SAMPLE_RATE: u32 = 44_100;
// PICO-8 exports 183 samples per tracker tick at 22,050 Hz.
const PICO8_SAMPLES_PER_TICK: u32 = 366;
const SFX_RECORD_BYTES: usize = 68;
const SFX_NOTES: usize = 32;
const MUSIC_PATTERNS: usize = 64;
const MUSIC_CHANNELS: usize = 4;
const SEMITONE_Q12: [u32; 12] = [
    4096, 4340, 4598, 4871, 5161, 5468, 5793, 6138, 6504, 6892, 7306, 7744,
];

/// One allocation-free, replacement-only SFX voice. PICO-8's extracted
/// sound data stores 32 packed notes plus four control bytes per effect.
#[derive(Clone, Copy)]
pub struct SfxVoice {
    data: &'static [u8],
    effect: u8,
    note: usize,
    samples_left: u16,
    phase: u32,
    phase_step: u32,
    volume: i16,
    waveform: u8,
    samples_per_note: u16,
    note_end: usize,
    loop_start: usize,
    loop_end: usize,
    loop_enabled: bool,
    noise: u16,
    active: bool,
}

impl SfxVoice {
    pub const fn new() -> Self {
        Self {
            data: SFX_DATA,
            effect: 0,
            note: 0,
            samples_left: 0,
            phase: 0,
            phase_step: 0,
            volume: 0,
            waveform: 0,
            samples_per_note: 0,
            note_end: SFX_NOTES,
            loop_start: 0,
            loop_end: 0,
            loop_enabled: false,
            noise: 0xace1,
            active: false,
        }
    }

    pub fn start(&mut self, effect: u8) {
        self.start_from(SFX_DATA, effect);
    }

    /// Starts an SFX from another PICO-8 cart's flash bank.
    pub fn start_from(&mut self, data: &'static [u8], effect: u8) {
        self.data = data;
        self.start_inner(effect, true);
    }

    fn start_music(&mut self, effect: u8) {
        // Pattern timing must advance even when cart author left an SFX loop
        // marker in an instrument. Music itself owns repetition.
        self.start_inner(effect, false);
    }

    fn start_inner(&mut self, effect: u8, loop_enabled: bool) {
        self.effect = effect;
        self.note = 0;
        self.samples_left = 0;
        self.phase = 0;
        self.noise = 0xace1 ^ effect as u16;
        self.loop_enabled = loop_enabled;
        self.active = (effect as usize) < self.data.len() / SFX_RECORD_BYTES;
        if self.active {
            let base = effect as usize * SFX_RECORD_BYTES;
            self.samples_per_note = (self.data[base + 65] as u32 * PICO8_SAMPLES_PER_TICK)
                .clamp(1, u16::MAX as u32) as u16;
            self.loop_start = (self.data[base + 66] as usize).min(SFX_NOTES - 1);
            self.loop_end = (self.data[base + 67] as usize).min(SFX_NOTES - 1);
            self.note_end = if self.loop_end == 0 && self.loop_start > 0 {
                self.loop_start
            } else {
                SFX_NOTES
            };
            self.loop_enabled &= self.loop_end > self.loop_start;
        }
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Mixes next mono SFX samples into packed stereo I2S words.
    pub fn mix_into(&mut self, words: &mut [u32], master_volume: u8) {
        // Inactive voices add silence and change no state.
        if !self.active {
            return;
        }
        for word in words {
            let sample = (self.next_sample() as i32 * master_volume.min(100) as i32 / 100) as i16;
            *word = mix_word(*word, sample);
        }
    }

    fn next_sample(&mut self) -> i16 {
        while self.active && self.samples_left == 0 {
            if self.note >= self.note_end {
                if self.loop_enabled && self.loop_end > self.loop_start {
                    self.note = self.loop_start;
                } else {
                    self.active = false;
                    return 0;
                }
            }
            self.load_note();
        }
        if !self.active {
            return 0;
        }
        self.samples_left -= 1;
        self.phase = self.phase.wrapping_add(self.phase_step);
        self.waveform_sample()
    }

    fn load_note(&mut self) {
        let offset = self.effect as usize * SFX_RECORD_BYTES + self.note * 2;
        let packed = u16::from_le_bytes([self.data[offset], self.data[offset + 1]]);
        self.note += 1;
        self.samples_left = self.samples_per_note;
        let pitch = (packed & 0x3f) as u8;
        self.waveform = ((packed >> 6) & 0x07) as u8;
        self.volume = ((((packed >> 9) & 0x07) as i32 * 5_000) / 7) as i16;
        self.phase_step = phase_step(pitch);
    }

    fn waveform_sample(&mut self) -> i16 {
        let phase = (self.phase >> 16) as i32;
        let raw = match self.waveform {
            // PICO-8 instruments: triangle, tilted saw, saw, long square,
            // short square, organ, noise, phaser.
            0 => triangle(phase),
            1 => phase - i16::MAX as i32,
            2 => i16::MAX as i32 - phase,
            3 => {
                if phase < 32_768 {
                    i16::MAX as i32
                } else {
                    i16::MIN as i32
                }
            }
            4 => {
                if phase < 16_384 {
                    i16::MAX as i32
                } else {
                    i16::MIN as i32
                }
            }
            5 => {
                let fundamental = if phase < 32_768 { 18_000 } else { -18_000 };
                let octave = if phase % 32_768 < 16_384 {
                    10_000
                } else {
                    -10_000
                };
                fundamental + octave
            }
            6 => {
                let bit =
                    (self.noise ^ (self.noise >> 2) ^ (self.noise >> 3) ^ (self.noise >> 5)) & 1;
                self.noise = (self.noise >> 1) | (bit << 15);
                self.noise as i16 as i32
            }
            _ => triangle((phase + 16_384) & 0xffff),
        };
        ((raw * self.volume as i32) / i16::MAX as i32) as i16
    }
}

/// Four PICO-8 music channels. Pattern and SFX bytes stay in flash; runtime
/// state is four tiny voices and one pattern timer.
pub struct MusicPlayer {
    voices: [SfxVoice; MUSIC_CHANNELS],
    music_data: &'static [u8],
    sfx_data: &'static [u8],
    pattern: usize,
    loop_start: usize,
    samples_left: u32,
    active: bool,
}

impl MusicPlayer {
    pub const fn new() -> Self {
        Self {
            voices: [SfxVoice::new(); MUSIC_CHANNELS],
            music_data: MUSIC_DATA,
            sfx_data: SFX_DATA,
            pattern: 0,
            loop_start: 0,
            samples_left: 0,
            active: false,
        }
    }

    pub fn start(&mut self, track: i16, mask: i16) {
        self.start_from(MUSIC_DATA, SFX_DATA, track, mask);
    }

    /// Starts PICO-8 music from another cart's flash banks.
    pub fn start_from(
        &mut self,
        music_data: &'static [u8],
        sfx_data: &'static [u8],
        track: i16,
        mask: i16,
    ) {
        if track < 0 || track as usize >= MUSIC_PATTERNS {
            self.stop();
            return;
        }
        self.music_data = music_data;
        self.sfx_data = sfx_data;
        self.pattern = track as usize;
        self.loop_start = self.pattern;
        self.active = true;
        self.load_pattern(mask as u8);
    }

    pub fn stop(&mut self) {
        self.active = false;
        for voice in &mut self.voices {
            *voice = SfxVoice::new();
        }
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub fn mix_into(&mut self, words: &mut [u32], master_volume: u8) {
        if !self.active {
            return;
        }
        for word in words {
            let mut sample = 0i16;
            for voice in &mut self.voices {
                sample = sample.saturating_add(voice.next_sample());
            }
            sample = (sample as i32 * master_volume.min(100) as i32 / 100) as i16;
            *word = mix_word(*word, sample);
            self.samples_left -= 1;
            if self.samples_left == 0 {
                self.advance_pattern();
            }
        }
    }

    fn load_pattern(&mut self, mask: u8) {
        let base = self.pattern * MUSIC_CHANNELS;
        let mut duration = None;
        for channel in 0..MUSIC_CHANNELS {
            let entry = self.music_data[base + channel];
            let enabled = entry & 0x40 == 0;
            let sfx = entry & 0x3f;
            if enabled && (mask == 0 || mask & (1 << channel) != 0) {
                self.voices[channel].data = self.sfx_data;
                self.voices[channel].start_music(sfx);
                if duration.is_none() && !self.voices[channel].loop_enabled {
                    duration = Some(
                        self.voices[channel].samples_per_note as u32
                            * self.voices[channel].note_end as u32,
                    );
                }
            } else {
                self.voices[channel] = SfxVoice::new();
            }
        }
        self.samples_left = duration.unwrap_or(1);
    }

    fn advance_pattern(&mut self) {
        let base = self.pattern * MUSIC_CHANNELS;
        if self.music_data[base] & 0x80 != 0 {
            self.loop_start = self.pattern;
        }
        if self.music_data[base + 2] & 0x80 != 0 {
            self.stop();
            return;
        }
        if self.music_data[base + 1] & 0x80 != 0 {
            self.pattern = self.loop_start;
        } else {
            self.pattern = (self.pattern + 1) % MUSIC_PATTERNS;
        }
        self.load_pattern(0);
    }
}

fn phase_step(pitch: u8) -> u32 {
    let octave = (pitch / 12) as u32;
    let semitone = SEMITONE_Q12[(pitch % 12) as usize];
    // PICO key 33 is A4 (440 Hz), so key 0 is C2, not C0.
    let hz = ((65 * semitone) >> 12) << octave;
    ((hz as u64 * u32::MAX as u64) / SAMPLE_RATE as u64) as u32
}

fn triangle(phase: i32) -> i32 {
    if phase < 32_768 {
        phase * 2 - i16::MAX as i32
    } else {
        i16::MAX as i32 - (phase - 32_768) * 2
    }
}

fn mix_word(word: u32, sample: i16) -> u32 {
    let left = ((word >> 16) as u16 as i16).saturating_add(sample);
    let right = (word as u16 as i16).saturating_add(sample);
    ((left as u16 as u32) << 16) | right as u16 as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_note_volumes_scale_without_signed_overflow() {
        static NOTES: [u8; SFX_RECORD_BYTES] = {
            let mut data = [0; SFX_RECORD_BYTES];
            let mut volume = 0;
            while volume < 8 {
                let packed = (volume as u16) << 9;
                let bytes = packed.to_le_bytes();
                data[volume * 2] = bytes[0];
                data[volume * 2 + 1] = bytes[1];
                volume += 1;
            }
            data
        };
        let mut voice = SfxVoice::new();
        voice.data = &NOTES;
        for volume in 0..8 {
            voice.load_note();
            assert_eq!(voice.volume, (volume * 5000 / 7) as i16);
        }
        assert_eq!(voice.volume, 5000);
    }

    #[test]
    fn valid_effect_produces_audio_then_ends() {
        let mut voice = SfxVoice::new();
        voice.start(0);
        let mut words = [0; 256];
        voice.mix_into(&mut words, 100);
        assert!(words.iter().any(|&word| word != 0));

        for _ in 0..190 {
            voice.mix_into(&mut words, 100);
        }
        assert!(!voice.is_active());
    }

    #[test]
    fn invalid_effect_is_silent() {
        let mut voice = SfxVoice::new();
        voice.start((SFX_DATA.len() / SFX_RECORD_BYTES) as u8);
        let mut words = [0; 4];
        voice.mix_into(&mut words, 100);
        assert_eq!(words, [0; 4]);
    }

    #[test]
    fn music_track_produces_audio() {
        let mut music = MusicPlayer::new();
        music.start(0, 0);
        let mut words = [0; 256];
        music.mix_into(&mut words, 100);
        assert!(music.is_active());
        assert!(words.iter().any(|&word| word != 0));
    }
}
