/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Four shared music/effect voices reading Mario's mutable audio RAM.
//! Tracker timing follows the PICO-8 manual. PCM needs comparison against
//! original PICO-8 exports; waveform/noise synthesis is not bit-exact evidence.

use supren_no_panic::no_panic;

use super::audio::{AudioMemory, Command, RECORD};

const RATE: f32 = 44_100.0;
const TICK: u32 = 366;
const SEMITONES: [f32; 12] = [
    1.0,
    1.0594631,
    1.122462,
    1.1892071,
    1.2599211,
    1.3348398,
    core::f32::consts::SQRT_2,
    1.4983071,
    1.587401,
    1.6817929,
    1.7817974,
    1.8877486,
];

#[no_panic]
fn frequency(key: u8) -> f32 {
    32.703197 * SEMITONES[usize::from(key % 12)] * (1u32 << (key / 12)) as f32
}

/// Note `index` of a record: 32 little-endian words (`& 31` keeps the index
/// inside them).
#[no_panic]
fn note(record: &[u8; RECORD], index: usize) -> u16 {
    let index = (index & 31) * 2;
    u16::from_le_bytes([record[index], record[index + 1]])
}

#[no_panic]
fn period(record: &[u8; RECORD]) -> u32 {
    u32::from(record[65].max(1)) * TICK
}

#[derive(Clone, Copy)]
struct Cursor {
    id: Option<u8>,
    clock: f32,
    index: u8,
    previous_key: u8,
    previous_volume: f32,
    packed: u16,
    end: u8,
    music: bool,
    looped: bool,
    changed: bool,
}

impl Cursor {
    const EMPTY: Self = Self {
        id: None,
        clock: 0.0,
        index: 255,
        previous_key: 24,
        previous_volume: 0.0,
        packed: 0,
        end: 32,
        music: false,
        looped: false,
        changed: false,
    };

    #[no_panic]
    fn start(id: u8, music: bool, memory: &AudioMemory, clock: u32) -> Self {
        let record = memory.sound(id);
        let end = if record[67] == 0 && record[66] > 0 {
            record[66].min(32)
        } else if music || record[67] > record[66] {
            32
        } else {
            (0..32)
                .rfind(|&n| note(record, n) & 0x0e00 != 0)
                .map_or(0, |n| n as u8 + 1)
        };
        Self {
            id: Some(id),
            music,
            clock: clock as f32,
            end,
            ..Self::EMPTY
        }
    }

    #[no_panic]
    fn parameters(&mut self, memory: &AudioMemory, advance: f32) -> Option<Parameters> {
        let record = memory.sound(self.id?);
        let samples = period(record) as f32;
        self.looped = false;
        self.changed = false;
        let loop_start = f32::from(record[66].min(32)) * samples;
        let loop_end = f32::from(record[67].min(32)) * samples;
        if loop_end > loop_start && self.clock >= loop_end {
            // `x % len` for non-negative `x`, without the libm `fmodf` call.
            let (excess, length) = (self.clock - loop_start, loop_end - loop_start);
            self.clock = loop_start + excess - length * ((excess / length) as u32) as f32;
            self.looped = true;
        }
        if self.clock >= f32::from(self.end) * samples {
            self.id = None;
            return None;
        }
        let index = (self.clock / samples) as u8;
        if index != self.index || self.looped {
            if self.index != 255 {
                self.previous_key = (self.packed & 63) as u8;
                self.previous_volume = f32::from((self.packed >> 9) & 7) / 7.0;
            }
            self.index = index;
            self.changed = true;
        }
        self.packed = note(record, usize::from(index));
        let key = (self.packed & 63) as u8;
        let instrument = ((self.packed >> 6) & 7) as u8;
        let effect = ((self.packed >> 12) & 7) as u8;
        let fraction = self.clock / samples - f32::from(index);
        let mut pitch = frequency(key);
        let mut volume = f32::from((self.packed >> 9) & 7) / 7.0;
        match effect {
            1 => {
                pitch = frequency(self.previous_key) * (1.0 - fraction) + pitch * fraction;
                if self.previous_volume > 0.0 {
                    volume = self.previous_volume * (1.0 - fraction) + volume * fraction;
                }
            }
            2 => {
                let cycles = self.clock * 7.5 / RATE;
                let triangle = (2.0 * (cycles - (cycles as u32) as f32) - 1.0).abs();
                pitch *= 1.0 + (SEMITONES[1] - 1.0) * triangle;
            }
            3 if self.packed & 0x8000 == 0 => pitch *= 1.0 - fraction,
            4 => volume *= fraction,
            5 => volume *= 1.0 - fraction,
            6 | 7 => {
                let hz =
                    if record[65] <= 8 { 30.0 } else { 15.0 } * if effect == 6 { 2.0 } else { 1.0 };
                let index = (usize::from(index) & !3) | ((self.clock * hz / RATE) as usize & 3);
                pitch = frequency((note(record, index) & 63) as u8);
            }
            _ => {}
        }
        self.clock += advance;
        Some(Parameters {
            pitch: pitch * advance,
            volume,
            key,
            instrument,
            custom: self.packed & 0x8000 != 0,
            filters: record[64],
            effect,
        })
    }
}

#[derive(Clone, Copy)]
struct Parameters {
    pitch: f32,
    volume: f32,
    key: u8,
    instrument: u8,
    custom: bool,
    filters: u8,
    effect: u8,
}

#[derive(Clone, Copy)]
struct Channel {
    main: Cursor,
    custom: Cursor,
    key: u8,
    instrument: u8,
    previous_volume: f32,
    phase: f32,
    phaser: f32,
    noise: u32,
    noise_value: f32,
    filter: [f32; 2],
}

impl Channel {
    const EMPTY: Self = Self {
        main: Cursor::EMPTY,
        custom: Cursor::EMPTY,
        key: 255,
        instrument: 255,
        previous_volume: 0.0,
        phase: 0.0,
        phaser: 0.0,
        noise: 0x12345678,
        noise_value: 0.0,
        filter: [0.0; 2],
    };

    #[no_panic]
    fn sample(&mut self, memory: &AudioMemory) -> f32 {
        let Some(mut params) = self.main.parameters(memory, 1.0) else {
            return 0.0;
        };
        if params.custom && params.volume > 0.0 {
            if params.key != self.key
                || params.instrument != self.instrument
                || self.previous_volume == 0.0
                || self.main.looped
                || self.main.changed && (self.custom.id.is_none() || params.effect == 3)
            {
                self.custom = Cursor::start(params.instrument, false, memory, 0);
            }
            self.key = params.key;
            self.instrument = params.instrument;
            self.previous_volume = params.volume;
            let Some(mut child) = self.custom.parameters(memory, params.pitch / frequency(24))
            else {
                return 0.0;
            };
            child.volume *= params.volume;
            params = child;
        } else {
            self.key = params.key;
            self.instrument = params.instrument;
            self.previous_volume = params.volume;
        }
        let raw = self.wave(params.instrument, params.pitch) * params.volume;
        // RBJ high shelf: 2400 Hz, Q=1, -6 dB. Keep filter state running
        // across dry notes; Mario's packed records use filter values 0/1/72/73.
        let filtered = 0.5359644 * raw + self.filter[0];
        self.filter[0] = -0.8232044 * raw + 1.6785247 * filtered + self.filter[1];
        self.filter[1] = 0.35961482 * raw - 0.75089955 * filtered;
        if params.filters / 72 % 3 == 1 {
            filtered
        } else {
            raw
        }
    }

    #[no_panic]
    fn wave(&mut self, instrument: u8, pitch: f32) -> f32 {
        let advance = pitch / RATE;
        self.phase += advance;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let phase = self.phase;
        match instrument {
            0 => (1.0 - (4.0 * phase - 2.0).abs()) * 0.5,
            1 => {
                if phase < 0.875 {
                    phase / 0.875 - 0.5
                } else {
                    (1.0 - phase) / 0.125 - 0.5
                }
            }
            2 => (if phase < 0.5 { phase } else { phase - 1.0 }) * 0.653,
            3 => {
                if phase < 0.5 {
                    0.25
                } else {
                    -0.25
                }
            }
            4 => {
                if phase < 0.316 {
                    0.25
                } else {
                    -0.25
                }
            }
            5 => {
                if phase < 0.5 {
                    (3.0 - (24.0 * phase - 6.0).abs()) / 9.0
                } else {
                    (1.0 - (16.0 * phase - 12.0).abs()) / 9.0
                }
            }
            6 => {
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let random = self.noise as i32 as f32 / i32::MAX as f32;
                self.noise_value += (random - self.noise_value) * (advance * 8.0).min(1.0);
                self.noise_value * 0.5
            }
            _ => {
                self.phaser += advance * (109.0 / 110.0);
                if self.phaser >= 1.0 {
                    self.phaser -= 1.0;
                }
                ((1.0 - (4.0 * phase - 2.0).abs()) + (1.0 - (4.0 * self.phaser - 2.0).abs())) / 6.0
            }
        }
    }
}

pub struct AudioPlayer {
    memory: AudioMemory,
    channels: [Channel; 4],
    pattern: Option<u8>,
    clock: u32,
    duration: u32,
    music_ids: [Option<u8>; 4],
}

impl Default for AudioPlayer {
    #[no_panic]
    fn default() -> Self {
        Self {
            memory: AudioMemory::new(),
            channels: [Channel::EMPTY; 4],
            pattern: None,
            clock: 0,
            duration: 0,
            music_ids: [None; 4],
        }
    }
}

impl AudioPlayer {
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub(crate) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            AudioMemory::init_in_place(core::ptr::addr_of_mut!((*destination).memory));
            core::ptr::addr_of_mut!((*destination).channels).write([Channel::EMPTY; 4]);
            core::ptr::addr_of_mut!((*destination).pattern).write(None);
            core::ptr::addr_of_mut!((*destination).clock).write(0);
            core::ptr::addr_of_mut!((*destination).duration).write(0);
            core::ptr::addr_of_mut!((*destination).music_ids).write([None; 4]);
        }
    }

    #[no_panic]
    pub(crate) fn reset(&mut self) {
        self.memory.reset();
        self.channels.fill(Channel::EMPTY);
        self.pattern = None;
        self.clock = 0;
        self.duration = 0;
        self.music_ids.fill(None);
    }

    #[no_panic]
    pub fn handle(&mut self, command: Command) {
        self.memory.apply(command);
        match command {
            Command::Track { .. } => self.start_pattern(0),
            Command::StopMusic => {
                self.pattern = None;
                self.music_ids = [None; 4];
                for channel in &mut self.channels {
                    if channel.main.music {
                        channel.main.id = None;
                    }
                }
            }
            Command::Sound { slot, .. } => {
                let id = 60 + slot;
                let index = self
                    .channels
                    .iter()
                    .position(|channel| channel.main.id.is_none() || channel.main.id == Some(id))
                    .or_else(|| self.channels.iter().position(|channel| channel.main.music))
                    .unwrap_or_else(|| {
                        // Every channel is playing an effect: take the one
                        // with the lowest speed byte, the later one on a tie.
                        self.channels
                            .iter()
                            .enumerate()
                            .min_by_key(|&(n, channel)| {
                                let speed =
                                    channel.main.id.map_or(0, |id| self.memory.sound(id)[65]);
                                (speed, 3 - n)
                            })
                            .map_or(0, |(n, _)| n)
                    });
                for channel in &mut self.channels {
                    if channel.main.id == Some(id) {
                        channel.main.id = None;
                    }
                }
                if let Some(channel) = self.channels.get_mut(index) {
                    channel.main = Cursor::start(id, false, &self.memory, 0);
                    channel.custom = Cursor::EMPTY;
                }
            }
        }
    }

    #[no_panic]
    fn start_pattern(&mut self, pattern: u8) {
        self.pattern = Some(pattern);
        self.clock = 0;
        let row = self.memory.pattern(pattern);
        let mut first_duration = None;
        let mut longest = 32 * TICK;
        for (index, &entry) in row.iter().enumerate() {
            let id = (entry & 64 == 0).then_some(entry & 63);
            if let Some(slot) = self.music_ids.get_mut(index) {
                *slot = id;
            }
            if let Some(id) = id {
                let record = self.memory.sound(id);
                let length = if record[67] == 0 && record[66] > 0 {
                    u32::from(record[66].min(32))
                } else {
                    32
                };
                let duration = length * period(record);
                longest = longest.max(duration);
                if record[67] <= record[66] && first_duration.is_none() {
                    first_duration = Some(duration);
                }
            }
            if let Some(channel) = self.channels.get_mut(index)
                && (channel.main.id.is_none() || channel.main.music)
            {
                channel.main =
                    id.map_or(Cursor::EMPTY, |id| Cursor::start(id, true, &self.memory, 0));
                channel.custom = Cursor::EMPTY;
            }
        }
        self.duration = first_duration.unwrap_or(longest);
    }

    #[no_panic]
    pub fn is_active(&self) -> bool {
        self.pattern.is_some()
            || self
                .channels
                .iter()
                .any(|channel| channel.main.id.is_some())
    }

    #[no_panic]
    pub fn mix_into(&mut self, words: &mut [u32], volume: u8) {
        self.mix(words, volume, false);
    }
    #[no_panic]
    pub fn mix_over_sd(&mut self, words: &mut [u32], volume: u8) {
        self.mix(words, volume, true);
    }

    #[no_panic]
    fn mix(&mut self, words: &mut [u32], volume: u8, effects_only: bool) {
        if !self.is_active() {
            return;
        }
        let gain = 32767.0 * f32::from(volume.min(100)) / 100.0;
        for word in words {
            if !effects_only
                && self.clock >= self.duration
                && let Some(pattern) = self.pattern
            {
                let flags = self.memory.pattern(pattern);
                if flags[2] & 128 != 0 || pattern == 63 {
                    self.handle(Command::StopMusic);
                } else {
                    let next = if flags[1] & 128 != 0 {
                        (0..=pattern)
                            .rev()
                            .find(|&n| self.memory.pattern(n)[0] & 128 != 0)
                            .unwrap_or(0)
                    } else {
                        pattern + 1
                    };
                    self.start_pattern(next);
                }
            }
            let mut sum = 0.0;
            for (index, channel) in self.channels.iter_mut().enumerate() {
                if channel.main.id.is_none()
                    && !channel.main.music
                    && !effects_only
                    && let Some(id) = self.music_ids[index]
                {
                    channel.main = Cursor::start(id, true, &self.memory, self.clock);
                    channel.custom = Cursor::EMPTY;
                }
                if !effects_only || !channel.main.music {
                    sum += channel.sample(&self.memory);
                }
            }
            if !effects_only && self.pattern.is_some() {
                self.clock += 1;
            }
            let sample = (sum * gain).clamp(-32768.0, 32767.0) as i16;
            let left = (*word as u16 as i16).saturating_add(sample);
            let right = ((*word >> 16) as u16 as i16).saturating_add(sample);
            *word = u32::from(left as u16) | (u32::from(right as u16) << 16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_matches_fresh_player_after_music_and_effects() {
        let mut player = AudioPlayer::default();
        player.handle(Command::Track {
            id: 1,
            hurried: true,
        });
        player.handle(Command::Sound { id: 3, slot: 2 });
        player.mix_into(&mut [0; 512], 100);
        player.reset();
        let mut fresh = AudioPlayer::default();
        for id in 0..64 {
            assert_eq!(player.memory.sound(id), fresh.memory.sound(id));
        }
        for id in 0..64 {
            assert_eq!(player.memory.pattern(id), fresh.memory.pattern(id));
        }
        assert!(!player.is_active());
        for command in [
            Command::Track {
                id: 2,
                hurried: false,
            },
            Command::Sound { id: 7, slot: 1 },
        ] {
            player.handle(command);
            fresh.handle(command);
        }
        for _ in 0..16 {
            let mut actual = [0; 256];
            let mut expected = [0; 256];
            player.mix_into(&mut actual, 75);
            fresh.mix_into(&mut expected, 75);
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn source_slots_select_ram_records_not_physical_channels() {
        let mut player = AudioPlayer::default();
        player.handle(Command::Sound { id: 1, slot: 3 });
        assert_eq!(player.channels[0].main.id, Some(63));
        assert!(player.channels[3].main.id.is_none());
        player.handle(Command::Sound { id: 2, slot: 1 });
        assert_eq!(player.channels[1].main.id, Some(61));
        player.handle(Command::Sound { id: 3, slot: 3 });
        // Free earlier channel? Channel zero already uses same record: restart it.
        assert_eq!(player.channels[0].main.id, Some(63));
        assert_eq!(player.channels[1].main.id, Some(61));
        assert!(player.channels[2].main.id.is_none());
    }

    #[test]
    fn music_stop_preserves_playing_effect_and_effect_ram() {
        let mut player = AudioPlayer::default();
        player.handle(Command::Track {
            id: 1,
            hurried: false,
        });
        player.handle(Command::Sound { id: 1, slot: 0 });
        let index = player
            .channels
            .iter()
            .position(|c| c.main.id == Some(60))
            .unwrap();
        let effect = player.memory.sound(60).to_vec();
        player.handle(Command::StopMusic);
        assert!(player.pattern.is_none());
        assert_eq!(player.channels[index].main.id, Some(60));
        assert_eq!(player.memory.sound(60).as_slice(), effect.as_slice());
        for (n, c) in player.channels.iter().enumerate() {
            if n != index {
                assert!(c.main.id.is_none());
            }
        }
    }

    #[test]
    fn tracker_uses_leftmost_nonlooping_channel_duration() {
        let mut player = AudioPlayer::default();
        for id in 1..=11 {
            player.handle(Command::Track { id, hurried: false });
            let first = player
                .music_ids
                .iter()
                .flatten()
                .find(|&&n| {
                    let record = player.memory.sound(n);
                    record[67] <= record[66]
                })
                .copied();
            if let Some(n) = first {
                let record = player.memory.sound(n);
                let end = if record[67] == 0 && record[66] > 0 {
                    u32::from(record[66])
                } else {
                    32
                };
                assert_eq!(player.duration, end * u32::from(record[65].max(1)) * TICK);
            }
            let duration = player.duration;
            let mut chunk = [0; 256];
            for _ in 0..duration / 256 {
                player.mix_into(&mut chunk, 0);
            }
            player.mix_into(&mut chunk[..(duration % 256) as usize], 0);
            assert_eq!(player.pattern, Some(0));
            player.mix_into(&mut chunk[..1], 0);
            if player.memory.pattern(0)[2] & 128 != 0 {
                assert!(player.pattern.is_none());
            } else if player.memory.pattern(0)[1] & 128 == 0 {
                assert_eq!(player.pattern, Some(1));
                assert_eq!(player.clock, 1);
            }
        }
    }

    #[test]
    fn interrupted_music_resumes_at_current_pattern_time() {
        let mut player = AudioPlayer::default();
        player.handle(Command::Track {
            id: 1,
            hurried: false,
        });
        // Occupy any unused music channel, then interrupt first music channel.
        for slot in 0..4 {
            player.handle(Command::Sound { id: 1, slot });
        }
        let index = player
            .channels
            .iter()
            .enumerate()
            .find(|(n, c)| player.music_ids[*n].is_some() && !c.main.music)
            .unwrap()
            .0;
        let music_id = player.music_ids[index].unwrap();
        let clock = 1234;
        player.clock = clock;
        player.channels[index].main.id = None;
        player.mix_into(&mut [0], 100);
        assert_eq!(player.channels[index].main.id, Some(music_id));
        assert_eq!(player.channels[index].main.clock, (clock + 1) as f32);
        assert!(player.channels[index].main.music);
    }

    #[test]
    fn sd_mix_advances_effects_while_music_clock_pauses() {
        let mut player = AudioPlayer::default();
        player.handle(Command::Track {
            id: 1,
            hurried: false,
        });
        let initial: [f32; 4] = core::array::from_fn(|n| player.channels[n].main.clock);
        let mut words = [0x10001000; 512];
        player.mix_over_sd(&mut words, 100);
        assert_eq!(player.clock, 0);
        assert_eq!(words, [0x10001000; 512]);
        for (index, clock) in initial.iter().enumerate() {
            assert_eq!(player.channels[index].main.clock, *clock);
        }
        player.handle(Command::Sound { id: 1, slot: 0 });
        player.mix_over_sd(&mut words, 100);
        assert_eq!(player.clock, 0);
        assert!(words.iter().any(|&word| word != 0x10001000));
    }

    #[test]
    fn all_source_effects_end_and_all_tracks_produce_pcm() {
        let mut player = AudioPlayer::default();
        let mut chunk = [0; 512];
        for id in 1..=18 {
            player.handle(Command::Sound { id, slot: 0 });
            let mut audible = false;
            for _ in 0..700 {
                chunk.fill(0);
                player.mix_into(&mut chunk, 100);
                audible |= chunk.iter().any(|&sample| sample != 0);
                if !player.is_active() {
                    break;
                }
            }
            assert!(audible, "effect {id}");
            assert!(!player.is_active(), "effect {id} failed to end");
        }
        for id in 1..=11 {
            player.handle(Command::Track { id, hurried: false });
            let mut audible = false;
            for _ in 0..90 {
                chunk.fill(0);
                player.mix_into(&mut chunk, 100);
                audible |= chunk.iter().any(|&sample| sample != 0);
            }
            assert!(audible, "track {id}");
        }
    }
}
