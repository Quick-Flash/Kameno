/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared game-audio event dispatch and voices. No hardware, heap or PCM buffers.

use crate::GameAudioEvent;
use crate::blood_moon::data::{
    MUSIC_DATA as BLOOD_MOON_MUSIC_DATA, SFX_DATA as BLOOD_MOON_SFX_DATA,
};
use crate::celeste::data::{MUSIC_DATA as CELESTE_MUSIC_DATA, SFX_DATA as CELESTE_SFX_DATA};
use crate::cryomancer::audio::{MusicPlayer, SfxVoice};
use crate::cursed_flail::data::{
    MUSIC_DATA as CURSED_FLAIL_MUSIC_DATA, SFX_DATA as CURSED_FLAIL_SFX_DATA,
};
use crate::fissure_blade::data::{
    MUSIC_DATA as FISSURE_BLADE_MUSIC_DATA, SFX_DATA as FISSURE_BLADE_SFX_DATA,
};
use crate::hot_wax::data::{MUSIC_DATA as HOT_WAX_MUSIC_DATA, SFX_DATA as HOT_WAX_SFX_DATA};
use crate::just_one_boss::data::{
    MUSIC_DATA as JUST_ONE_BOSS_MUSIC_DATA, SFX_DATA as JUST_ONE_BOSS_SFX_DATA,
};
use crate::pico_checkmate::data::{
    MUSIC_DATA as PICO_CHECKMATE_MUSIC_DATA, SFX_DATA as PICO_CHECKMATE_SFX_DATA,
};
use crate::pico2048::data::{MUSIC_DATA as PICO2048_MUSIC_DATA, SFX_DATA as PICO2048_SFX_DATA};
use crate::picozelda::data::SFX_DATA as PICOZELDA_SFX_DATA;
use supren_no_panic::no_panic;

pub struct GameAudioPlayer {
    mario: crate::mario::playback::AudioPlayer,
    game_voice: SfxVoice,
    game_voices: [SfxVoice; 2],
    game_music: MusicPlayer,
    arduventure_voice: crate::arduventure::audio::MusicVoice,
    ardynia_voice: crate::ardynia::audio::ScoreVoice,
    gameboy: crate::gameboy::audio::GbVoice,
}

impl Default for GameAudioPlayer {
    #[no_panic]
    fn default() -> Self {
        Self {
            mario: crate::mario::playback::AudioPlayer::default(),
            game_voice: SfxVoice::new(),
            game_voices: [SfxVoice::new(); 2],
            game_music: MusicPlayer::new(),
            arduventure_voice: crate::arduventure::audio::MusicVoice::default(),
            ardynia_voice: crate::ardynia::audio::ScoreVoice::default(),
            gameboy: crate::gameboy::audio::GbVoice::new(),
        }
    }
}

impl GameAudioPlayer {
    /// Initialize mixer directly in task-owned storage.
    ///
    /// # Safety
    /// Destination must be aligned, writable, and exclusively owned, with no
    /// live value. Every field receives its normal default before return.
    #[no_panic]
    pub unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            crate::mario::playback::AudioPlayer::init_in_place(core::ptr::addr_of_mut!(
                (*destination).mario
            ));
            core::ptr::addr_of_mut!((*destination).game_voice).write(SfxVoice::new());
            core::ptr::addr_of_mut!((*destination).game_voices).write([SfxVoice::new(); 2]);
            core::ptr::addr_of_mut!((*destination).game_music).write(MusicPlayer::new());
            core::ptr::addr_of_mut!((*destination).arduventure_voice)
                .write(crate::arduventure::audio::MusicVoice::default());
            core::ptr::addr_of_mut!((*destination).ardynia_voice)
                .write(crate::ardynia::audio::ScoreVoice::default());
            core::ptr::addr_of_mut!((*destination).gameboy)
                .write(crate::gameboy::audio::GbVoice::new());
        }
    }

    #[no_panic]
    fn start_polyphonic_sfx(&mut self, data: &'static [u8], id: u8) {
        if let Some(voice) = self.game_voices.iter_mut().find(|voice| !voice.is_active()) {
            voice.start_from(data, id);
        }
    }

    #[no_panic]
    pub fn handle_event(&mut self, event: GameAudioEvent) {
        match event {
            GameAudioEvent::Mario(command) => self.mario.handle(command),
            GameAudioEvent::StopGameAudio => {
                self.mario.reset();
                self.game_voice = SfxVoice::new();
                self.game_voices = [SfxVoice::new(); 2];
                self.game_music.stop();
                self.ardynia_voice = crate::ardynia::audio::ScoreVoice::default();
                self.arduventure_voice = crate::arduventure::audio::MusicVoice::default();
            }
            GameAudioEvent::GameBoyStream => self.gameboy = crate::gameboy::audio::GbVoice::new(),
            GameAudioEvent::NesStream => self.gameboy = crate::gameboy::audio::GbVoice::new_nes(),
            GameAudioEvent::ArdyniaSfx(effect) => self.ardynia_voice.start(effect),
            GameAudioEvent::ArduventureMusic(song) => self.arduventure_voice.start(song),
            GameAudioEvent::CryomancerSfx(id) => self.game_voice.start(id),
            GameAudioEvent::FissureBladeSfx(id) => {
                self.game_voice.start_from(FISSURE_BLADE_SFX_DATA, id);
            }
            GameAudioEvent::FissureBladeMusic(track) => {
                self.game_music.start_from(
                    FISSURE_BLADE_MUSIC_DATA,
                    FISSURE_BLADE_SFX_DATA,
                    track,
                    7,
                );
            }
            GameAudioEvent::HotWaxSfx(id) => self.game_voice.start_from(HOT_WAX_SFX_DATA, id),
            GameAudioEvent::HotWaxMusic(track) => {
                self.game_music
                    .start_from(HOT_WAX_MUSIC_DATA, HOT_WAX_SFX_DATA, track, 8);
            }
            GameAudioEvent::JustOneBossSfx(id) => {
                self.game_voice.start_from(JUST_ONE_BOSS_SFX_DATA, id);
            }
            GameAudioEvent::JustOneBossMusic(track) => {
                self.game_music.start_from(
                    JUST_ONE_BOSS_MUSIC_DATA,
                    JUST_ONE_BOSS_SFX_DATA,
                    track,
                    0,
                );
            }
            GameAudioEvent::CursedFlailSfx(id) => {
                self.game_voice.start_from(CURSED_FLAIL_SFX_DATA, id)
            }
            GameAudioEvent::CursedFlailMusic(track) => {
                self.game_music.start_from(
                    CURSED_FLAIL_MUSIC_DATA,
                    CURSED_FLAIL_SFX_DATA,
                    track,
                    0,
                );
            }
            GameAudioEvent::PicoZeldaSfx(id) => self.game_voice.start_from(PICOZELDA_SFX_DATA, id),
            GameAudioEvent::Pico2048Sfx(id) => self.game_voice.start_from(PICO2048_SFX_DATA, id),
            GameAudioEvent::Pico2048Music(track) => {
                self.game_music
                    .start_from(PICO2048_MUSIC_DATA, PICO2048_SFX_DATA, track, 0);
            }
            GameAudioEvent::PicoCheckmateSfx(id) => {
                self.game_voice.start_from(PICO_CHECKMATE_SFX_DATA, id)
            }
            GameAudioEvent::PicoCheckmateMusic(track) => {
                self.game_music.start_from(
                    PICO_CHECKMATE_MUSIC_DATA,
                    PICO_CHECKMATE_SFX_DATA,
                    track,
                    0,
                );
            }
            GameAudioEvent::Celeste2Sfx { bank, id } => {
                let (_, sfx) = crate::celeste2::data::audio_bank(bank);
                self.game_voice.start_from(sfx, id);
            }
            GameAudioEvent::Celeste2Music { bank, track } => {
                let (music, sfx) = crate::celeste2::data::audio_bank(bank);
                self.game_music.start_from(music, sfx, track, 7);
            }
            GameAudioEvent::CelesteSfx(id) => self.game_voice.start_from(CELESTE_SFX_DATA, id),
            GameAudioEvent::CelesteMusic(track) => {
                self.game_music
                    .start_from(CELESTE_MUSIC_DATA, CELESTE_SFX_DATA, track, 7)
            }
            GameAudioEvent::BloodMoonSfx(id) => self.start_polyphonic_sfx(BLOOD_MOON_SFX_DATA, id),
            GameAudioEvent::BloodMoonMusic(track) => {
                self.game_music
                    .start_from(BLOOD_MOON_MUSIC_DATA, BLOOD_MOON_SFX_DATA, track, 0);
            }
            GameAudioEvent::CryomancerMusic {
                track,
                fade: _,
                mask,
            } => {
                self.game_music.start(track, mask);
            }
        }
    }

    #[no_panic]
    pub fn is_active(&self) -> bool {
        self.mario.is_active()
            || self.game_voice.is_active()
            || self.game_voices.iter().any(SfxVoice::is_active)
            || self.game_music.is_active()
            || self.ardynia_voice.is_active()
            || self.arduventure_voice.is_active()
            || self.gameboy.is_active()
    }

    #[no_panic]
    pub fn mix_into(&mut self, words: &mut [u32], volume: u8) {
        self.mario.mix_into(words, volume);
        self.game_voice.mix_into(words, volume);
        for voice in &mut self.game_voices {
            voice.mix_into(words, volume);
        }
        self.game_music.mix_into(words, volume);
        self.ardynia_voice.mix_into(words, volume);
        self.arduventure_voice.mix_into(words, volume);
        self.gameboy.mix_into(words, volume);
    }

    /// Preserve existing SD playback policy: PICO-8 background music pauses
    /// while SD audio plays; effects and Arduboy voices continue over SD PCM.
    /// Mixing order stays unchanged because saturated sums are order-sensitive.
    #[no_panic]
    pub fn mix_over_sd(&mut self, words: &mut [u32], volume: u8) {
        self.mario.mix_over_sd(words, volume);
        self.game_voice.mix_into(words, volume);
        self.ardynia_voice.mix_into(words, volume);
        self.arduventure_voice.mix_into(words, volume);
        for voice in &mut self.game_voices {
            voice.mix_into(words, volume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_in_place_mixer_matches_default_pcm_and_activity() {
        let _audio_guard = crate::gameboy::audio::TEST_AUDIO_LOCK.lock().unwrap();
        let mut storage = core::mem::MaybeUninit::<GameAudioPlayer>::uninit();
        let mut placed = unsafe {
            storage.as_mut_ptr().write_bytes(0xa5, 1);
            GameAudioPlayer::init_in_place(storage.as_mut_ptr());
            storage.assume_init()
        };
        let mut expected = GameAudioPlayer::default();
        assert_eq!(placed.is_active(), expected.is_active());
        for event in [
            GameAudioEvent::Mario(crate::mario::audio::Command::Track {
                id: 1,
                hurried: false,
            }),
            GameAudioEvent::Mario(crate::mario::audio::Command::Sound { id: 1, slot: 0 }),
            GameAudioEvent::StopGameAudio,
            GameAudioEvent::NesStream,
            GameAudioEvent::CelesteMusic(0),
            GameAudioEvent::CelesteSfx(0),
            GameAudioEvent::BloodMoonSfx(0),
            GameAudioEvent::PicoCheckmateMusic(0),
            GameAudioEvent::HotWaxMusic(0),
            GameAudioEvent::FissureBladeSfx(0),
            GameAudioEvent::ArdyniaSfx(crate::ardynia::audio::Effect::Sword),
            GameAudioEvent::ArduventureMusic(crate::arduventure::SongId::Title),
            GameAudioEvent::StopGameAudio,
        ] {
            expected.handle_event(event);
            placed.handle_event(event);
            for frame in 0..8 {
                let mut actual = [0x0100ff00; 512];
                let mut reference = actual;
                if frame % 2 == 0 {
                    expected.mix_into(&mut reference, 75);
                    placed.mix_into(&mut actual, 75);
                } else {
                    expected.mix_over_sd(&mut reference, 100);
                    placed.mix_over_sd(&mut actual, 100);
                }
                assert_eq!(actual, reference);
                assert_eq!(placed.is_active(), expected.is_active());
            }
        }
    }

    #[test]
    fn sd_mixing_preserves_background_music_position() {
        let _audio_guard = crate::gameboy::audio::TEST_AUDIO_LOCK.lock().unwrap();
        let mut player = GameAudioPlayer::default();
        player.handle_event(GameAudioEvent::CelesteMusic(0));
        let mut direct = MusicPlayer::new();
        direct.start_from(CELESTE_MUSIC_DATA, CELESTE_SFX_DATA, 0, 7);
        assert!(player.game_music.is_active());
        let mut sd = [0x01000100; 512];
        player.mix_over_sd(&mut sd, 100);
        assert_eq!(sd, [0x01000100; 512]);
        let mut expected = [0; 512];
        let mut actual = [0; 512];
        direct.mix_into(&mut expected, 100);
        player.mix_into(&mut actual, 100);
        assert_eq!(actual, expected);
    }

    #[test]
    fn stop_resets_all_backends_and_leaves_existing_pcm_untouched() {
        let _audio_guard = crate::gameboy::audio::TEST_AUDIO_LOCK.lock().unwrap();
        let mut player = GameAudioPlayer::default();
        player.handle_event(GameAudioEvent::CelesteMusic(0));
        player.handle_event(GameAudioEvent::BloodMoonSfx(0));
        player.handle_event(GameAudioEvent::ArdyniaSfx(
            crate::ardynia::audio::Effect::Sword,
        ));
        player.handle_event(GameAudioEvent::ArduventureMusic(
            crate::arduventure::SongId::Title,
        ));
        assert!(player.is_active());
        player.handle_event(GameAudioEvent::StopGameAudio);
        assert!(!player.is_active());
        let mut words = [0x1234abcd; 128];
        player.mix_into(&mut words, 100);
        assert_eq!(words, [0x1234abcd; 128]);
        player.mix_over_sd(&mut words, 100);
        assert_eq!(words, [0x1234abcd; 128]);
    }

    #[test]
    fn ardynia_dispatch_matches_direct_voice_in_both_playback_paths() {
        let _audio_guard = crate::gameboy::audio::TEST_AUDIO_LOCK.lock().unwrap();
        let effect = crate::ardynia::audio::Effect::Sword;
        let mut direct = crate::ardynia::audio::ScoreVoice::default();
        direct.start(effect);
        let mut expected = [0; 128];
        direct.mix_into(&mut expected, 75);
        for sd in [false, true] {
            let mut player = GameAudioPlayer::default();
            player.handle_event(GameAudioEvent::ArdyniaSfx(effect));
            let mut actual = [0; 128];
            if sd {
                player.mix_over_sd(&mut actual, 75);
            } else {
                player.mix_into(&mut actual, 75);
            }
            assert_eq!(actual, expected);
        }
    }
}
