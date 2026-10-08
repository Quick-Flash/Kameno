/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Original `src/sfx.cpp` Playtune scores. Two square-wave generators,
//! MIDI pitches and millisecond delays; score bytes remain in flash.

use crate::plugin::GameAudioEvent;
use supren_no_panic::no_panic;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Sword,
    Boomerang,
    PlayerDamage,
    SuccessJingle,
    PickUpItem,
    BossRoar,
    MetalCling,
    DoorCrash,
}

impl Effect {
    #[no_panic]
    fn score(self) -> &'static [u8] {
        match self {
            Self::Sword => &[
                0x90, 9, 0, 20, 0x91, 39, 0, 40, 0x90, 69, 0, 20, 0x81, 0x80, 0xf0,
            ],
            Self::Boomerang => &[
                0x90, 39, 0, 40, 0x91, 29, 0, 40, 0x80, 0, 40, 0x81, 0x90, 39, 0, 40, 0x91, 29, 0,
                40, 0x80, 0, 40, 0x81, 0x90, 39, 0, 40, 0x91, 29, 0, 40, 0x80, 0, 40, 0x81, 0x90,
                39, 0, 40, 0x91, 29, 0, 40, 0x80, 0x81, 0xf0,
            ],
            Self::PlayerDamage => &[0x90, 24, 0, 200, 0x80, 0xf0],
            Self::SuccessJingle => &[
                0x90, 67, 0, 150, 0x80, 0, 50, 0x90, 67, 0x91, 74, 1, 200, 0x80, 0x81, 0xf0,
            ],
            Self::PickUpItem => &[0x90, 69, 0, 30, 0x80, 0xf0],
            Self::BossRoar => &[0x90, 39, 0, 200, 0x91, 49, 6, 0, 0x81, 0, 100, 0x80, 0xf0],
            Self::MetalCling => &[0x90, 109, 0, 15, 0x80, 0xf0],
            Self::DoorCrash => &[0x90, 29, 0, 100, 0x80, 0xf0],
        }
    }
}

/// Source replaces its previous score on every play. Keep last cue before
/// next host drain; no heap, global state or per-entity queues.
pub struct Audio {
    pub enabled: bool,
    pending: Option<GameAudioEvent>,
}

impl Default for Audio {
    #[no_panic]
    fn default() -> Self {
        Self {
            enabled: true,
            pending: None,
        }
    }
}

impl Audio {
    #[no_panic]
    pub fn play(&mut self, effect: Effect) {
        if self.enabled {
            self.pending = Some(GameAudioEvent::ArdyniaSfx(effect));
        }
    }

    #[no_panic]
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        if !self.enabled {
            self.pending = Some(GameAudioEvent::StopGameAudio);
        }
    }

    #[no_panic]
    pub fn take_event(&mut self) -> Option<GameAudioEvent> {
        self.pending.take()
    }
}

#[derive(Default)]
pub struct ScoreVoice {
    score: &'static [u8],
    cursor: usize,
    remaining: u32,
    fraction: u32,
    phase: [u32; 2],
    step: [u32; 2],
}

impl ScoreVoice {
    #[no_panic]
    pub fn start(&mut self, effect: Effect) {
        *self = Self {
            score: effect.score(),
            ..Self::default()
        };
    }

    #[no_panic]
    pub fn is_active(&self) -> bool {
        self.remaining != 0 || self.cursor < self.score.len()
    }

    /// Next score byte; a truncated score reads as its `0xf0` terminator.
    #[inline(always)]
    #[no_panic]
    fn take(&mut self) -> u8 {
        let byte = self.score.get(self.cursor).copied().unwrap_or(0xf0);
        self.cursor += 1;
        byte
    }

    #[no_panic]
    fn next_sample(&mut self) -> i16 {
        while self.remaining == 0 && self.cursor < self.score.len() {
            let command = self.take();
            match command {
                0x90 | 0x91 => {
                    let note = self.take();
                    let hz = 440.0 * supren_math::exp2((note as f32 - 69.0) / 12.0);
                    self.step[(command & 1) as usize] = (hz * (4_294_967_296.0 / 44_100.0)) as u32;
                }
                0x80 | 0x81 => self.step[(command & 1) as usize] = 0,
                0..=0x7f => {
                    let ms = u32::from(command) * 256 + u32::from(self.take());
                    let samples = ms * 44_100 + self.fraction;
                    self.remaining = samples / 1000;
                    self.fraction = samples % 1000;
                }
                _ => {
                    *self = Self::default();
                    return 0;
                }
            }
        }
        if self.remaining == 0 {
            return 0;
        }
        self.remaining -= 1;
        let mut sample = 0;
        for channel in 0..2 {
            if self.step[channel] != 0 {
                self.phase[channel] = self.phase[channel].wrapping_add(self.step[channel]);
                sample += if self.phase[channel] & 0x8000_0000 == 0 {
                    2500
                } else {
                    -2500
                };
            }
        }
        sample
    }

    #[no_panic]
    pub fn mix_into(&mut self, words: &mut [u32], volume: u8) {
        // Inactive voices add silence and change no state.
        if !self.is_active() {
            return;
        }
        for word in words {
            let sample = (i32::from(self.next_sample()) * i32::from(volume.min(100)) / 100) as i16;
            let left = ((*word >> 16) as u16 as i16).saturating_add(sample);
            let right = (*word as u16 as i16).saturating_add(sample);
            *word = ((left as u16 as u32) << 16) | right as u16 as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_scores_match_original_cpp() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../FOSS-games-source/in-progress/ardynia-master/ardynia-master/src/sfx.cpp"
        ));
        for (name, effect) in [
            ("sword_sfx[]", Effect::Sword),
            ("boomerang_sfx[]", Effect::Boomerang),
            ("playerDamage_sfx[]", Effect::PlayerDamage),
            ("successJingle_sfx[]", Effect::SuccessJingle),
            ("pickUpItem_sfx[]", Effect::PickUpItem),
            ("bossRoar_sfx[]", Effect::BossRoar),
            ("metalCling_sfx[]", Effect::MetalCling),
            ("doorCrash_sfx[]", Effect::DoorCrash),
        ] {
            let body = source
                .split_once(name)
                .unwrap()
                .1
                .split_once('{')
                .unwrap()
                .1
                .split_once('}')
                .unwrap()
                .0;
            let mut bytes = heapless::Vec::<u8, 64>::new();
            for token in body.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let byte = if let Some((call, arg)) = token.split_once('(') {
                    let value: u8 = arg.trim_end_matches(')').parse().unwrap();
                    match call {
                        "startNote" => 0x90 | value,
                        "stopNote" => 0x80 | value,
                        "delayHigh" => value & 0x7f,
                        "delayLow" => value,
                        _ => panic!("unknown command"),
                    }
                } else if token == "endOfScore" {
                    0xf0
                } else if token == "MIDDLE_A" {
                    69
                } else if let Some(value) = token.strip_prefix("MIDDLE_A - ") {
                    69 - value.parse::<u8>().unwrap()
                } else if let Some(value) = token.strip_prefix("MIDDLE_A + ") {
                    69 + value.parse::<u8>().unwrap()
                } else {
                    panic!("unknown score expression")
                };
                bytes.push(byte).unwrap();
            }
            assert_eq!(bytes.as_slice(), effect.score());
        }
    }

    #[test]
    fn scores_have_original_durations_and_finish_silent() {
        for (effect, ms) in [
            (Effect::Sword, 80),
            (Effect::Boomerang, 440),
            (Effect::PlayerDamage, 200),
            (Effect::SuccessJingle, 656),
            (Effect::PickUpItem, 30),
            (Effect::BossRoar, 1836),
            (Effect::MetalCling, 15),
            (Effect::DoorCrash, 100),
        ] {
            let mut voice = ScoreVoice::default();
            voice.start(effect);
            let mut audible = false;
            for _ in 0..ms * 44_100 / 1000 {
                assert!(voice.is_active());
                audible |= voice.next_sample() != 0;
            }
            assert!(audible);
            assert_eq!(voice.next_sample(), 0);
            assert!(!voice.is_active());
        }
    }

    #[test]
    fn toggle_stops_and_discards_muted_cues() {
        let mut audio = Audio::default();
        audio.play(Effect::Sword);
        audio.play(Effect::BossRoar);
        assert_eq!(
            audio.take_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::BossRoar))
        );
        audio.toggle();
        audio.play(Effect::Sword);
        assert_eq!(audio.take_event(), Some(GameAudioEvent::StopGameAudio));
        assert_eq!(audio.take_event(), None);
        audio.toggle();
        audio.play(Effect::Sword);
        assert_eq!(
            audio.take_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::Sword))
        );
    }

    #[test]
    fn success_jingle_has_gap_then_two_channels() {
        let mut voice = ScoreVoice::default();
        voice.start(Effect::SuccessJingle);
        for _ in 0..6615 {
            voice.next_sample();
        }
        for _ in 0..2205 {
            assert_eq!(voice.next_sample(), 0);
        }
        voice.next_sample();
        assert!(voice.step.iter().all(|step| *step != 0));
        voice.start(Effect::PickUpItem);
        voice.next_sample();
        assert_eq!(voice.step[1], 0);
    }
}
