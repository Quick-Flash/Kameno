/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The settings registry: the frame base (`frame_settings`: volume and
//! backlight) extended with this device's own, through
//! `extend_registry!`. It generates the protocol descriptors and dispatch,
//! the storage glue (`crate::settings::storage`) and the combined `AppCache`.

use kameno_settings_macros::extend_registry;

extend_registry! {
    base = frame_settings,
    pub struct HardwareSettings {
        /// Seconds per photo in the slideshow.
        slide_seconds: u16 = 8 in 2..=3600,
        /// Show the photo viewer at boot (1) or the status screen (0).
        start_in_photos: u8 = 1 in 0..=1,
        /// GBA picture between the on-screen controls (1) or full height
        /// under them (0).
        gba_fit: u8 = 0 in 0..=1,
    }
    // What the player and the slideshow had chosen, kept apart from
    // `HardwareSettings` so its saved values still load.
    pub struct PlayerSettings {
        /// The playlist, a folder in /MUSIC (empty: /MUSIC itself or the first).
        music_playlist: [u8; 32] = "",
        /// Play shuffled (1) or by name (0).
        music_shuffle: u8 = 0 in 0..=1,
        /// The album, a folder in /PHOTOS (empty: /PHOTOS itself or the first).
        photo_album: [u8; 32] = "",
    }
    pub struct ClockSettings {
        /// Show the time and date over the photos (1) or not (0).
        clock_on_photos: u8 = 0 in 0..=1,
        /// Time zone: Hawaii, Alaska, Pacific, Arizona, Mountain, Central,
        /// Eastern, UTC (`frame_ui::clock::ZONES`).
        clock_zone: u8 = 4 in 0..=7,
    }
    pub struct WeatherSettings {
        /// Town or ZIP code whose weather the photos show (empty: none).
        weather_place: [u8; 32] = "",
    }
    // Apart from `WeatherSettings` so a saved place still loads.
    pub struct WeatherSwitchSettings {
        /// Show the weather over the photos (1) or not (0).
        weather_on_photos: u8 = 1 in 0..=1,
    }
    pub struct SlideshowSettings {
        /// Show an album shuffled (1) or in order (0).
        photo_shuffle: u8 = 0 in 0..=1,
        /// Play a video's own sound (1), or let the music play on (0).
        video_sound: u8 = 1 in 0..=1,
    }
    pub struct NameSettings {
        /// What the person calls this frame (empty: Kameno).
        frame_name: [u8; 32] = "",
    }
    pub struct GameSettings {
        /// Colors of black and white Game Boy games: green, gray, brown,
        /// blue (`frame_ui::screens::options::PALETTES`).
        gb_palette: u8 = 0 in 0..=3,
    }
    registry {
        hardware_settings: HardwareSettings,
        player_settings: PlayerSettings,
        clock_settings: ClockSettings,
        weather_settings: WeatherSettings,
        weather_switch_settings: WeatherSwitchSettings,
        slideshow_settings: SlideshowSettings,
        name_settings: NameSettings,
        game_settings: GameSettings,
    }
}
