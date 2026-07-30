/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Estimated total persistent-flash usage across every game's own saved
//! data (high scores, sprint times, per-game options, save slots) — all
//! stored under their own flash keys (`supren`'s `tasks/storage.rs`,
//! `GAME_SCORES_KEY` and friends), outside the settings registry that
//! `supren_core::settings::ESTIMATED_STORAGE_USAGE` already accounts for.
//! That constant is generated purely from the `define_settings!` macro's
//! registry and has no visibility into this crate's own types, so game
//! data was previously missing from the build's persistent-flash report
//! entirely — this module exists to close that gap.
//!
//! Every per-key size below comes from `<Type as
//! postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE` — a
//! `const` computed purely from the type's field types (see the
//! `#[derive(MaxSize)]` on each persisted struct/enum), the same way
//! `ESTIMATED_STORAGE_USAGE` is generated purely from the settings
//! registry by `define_settings!`. Nothing here is hand-measured or
//! hand-maintained: growing a struct or an array field grows its size
//! automatically, with no re-measurement step to remember.
//!
//! `aligned(n)` mirrors the per-item flash overhead
//! `ESTIMATED_STORAGE_USAGE`'s own macro-generated code applies (8 bytes
//! of `sequential_storage` map overhead, then rounded up to a 4-byte
//! word) — see `supren_core::settings`'s macro expansion — so this
//! total is directly comparable to, and can be added onto, that one.
const fn aligned(n: usize) -> usize {
    const OVERHEAD: usize = 8;
    const ALIGN: usize = 4;
    (n + OVERHEAD).div_ceil(ALIGN) * ALIGN
}

const fn max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

use postcard::experimental::max_size::MaxSize;

use crate::ardynia::state::ArdyniaSaveData;
use crate::balmung::save::BalmungSaveData;
use crate::blood_moon::game::BloodMoonSaveSlots;
use crate::cryomancer::CryomancerSaveData;
use crate::fissure_blade::save::FissureBladeSaveData;
use crate::pico2048::settings::Pico2048Settings;
use crate::picozelda::game::PicoZeldaSaveData;
use crate::{
    ArduventureSaveSlots, BlockDudeProgress, Celeste2SaveSlots, CelesteSaveSlots, HighScores,
    MinesweeperOptions, SnakeOptions, SprintScores, TetrisOptions, UncleWormOptions,
};

/// `HighScores` (`GAME_SCORES_KEY`, `SNAKE_SCORES_KEY`, `GAME2048_SCORES_KEY`,
/// `UNCLEWORM_SCORES_KEY`, `MINESWEEPER_SCORES_KEY`, `JOB_SCORES_KEY` — the
/// same type stored under 6 separate keys, one per game).
pub const HIGH_SCORES_SIZE: usize = HighScores::POSTCARD_MAX_SIZE;
/// `TetrisOptions` (`TETRIS_OPTIONS_KEY`).
pub const TETRIS_OPTIONS_SIZE: usize = TetrisOptions::POSTCARD_MAX_SIZE;
/// `SprintScores` (`SPRINT_SCORES_KEY`).
pub const SPRINT_SCORES_SIZE: usize = SprintScores::POSTCARD_MAX_SIZE;
/// `SnakeOptions` (`SNAKE_OPTIONS_KEY`).
pub const SNAKE_OPTIONS_SIZE: usize = SnakeOptions::POSTCARD_MAX_SIZE;
/// `UncleWormOptions` (`UNCLEWORM_OPTIONS_KEY`).
pub const UNCLEWORM_OPTIONS_SIZE: usize = UncleWormOptions::POSTCARD_MAX_SIZE;
/// `MinesweeperOptions` (`MINESWEEPER_OPTIONS_KEY`).
pub const MINESWEEPER_OPTIONS_SIZE: usize = MinesweeperOptions::POSTCARD_MAX_SIZE;
/// `BlockDudeProgress` (`BLOCKDUDE_PROGRESS_KEY`).
pub const BLOCKDUDE_PROGRESS_SIZE: usize = BlockDudeProgress::POSTCARD_MAX_SIZE;
/// `celeste::CelesteSaveSlots` (`CELESTE_SAVES_KEY`).
pub const CELESTE_SAVES_SIZE: usize = CelesteSaveSlots::POSTCARD_MAX_SIZE;
/// `ArduventureSaveSlots` (`ARDUVENTURE_SAVE_KEY`).
pub const ARDUVENTURE_SAVE_SIZE: usize = ArduventureSaveSlots::POSTCARD_MAX_SIZE;
/// `Celeste2SaveSlots` (`CELESTE2_SAVES_KEY`).
pub const CELESTE2_SAVES_SIZE: usize = Celeste2SaveSlots::POSTCARD_MAX_SIZE;
/// `ardynia::state::ArdyniaSaveData` (`ARDYNIA_SAVE_KEY`).
pub const ARDYNIA_SAVE_SIZE: usize = ArdyniaSaveData::POSTCARD_MAX_SIZE;
/// `balmung::save::BalmungSaveData` (`BALMUNG_SAVE_KEY`).
pub const BALMUNG_SAVE_SIZE: usize = BalmungSaveData::POSTCARD_MAX_SIZE;
/// `picozelda::game::PicoZeldaSaveData` (`PICOZELDA_SAVE_KEY`).
pub const PICOZELDA_SAVE_SIZE: usize = PicoZeldaSaveData::POSTCARD_MAX_SIZE;
/// `blood_moon::game::BloodMoonSaveSlots` (`BLOOD_MOON_SAVE_KEY`).
pub const BLOOD_MOON_SAVE_SIZE: usize = BloodMoonSaveSlots::POSTCARD_MAX_SIZE;
/// `fissure_blade::save::FissureBladeSaveData` (`FISSURE_BLADE_SAVE_KEY`).
pub const FISSURE_BLADE_SAVE_SIZE: usize = FissureBladeSaveData::POSTCARD_MAX_SIZE;
/// `Pico2048Settings` (`PICO2048_SETTINGS_KEY`).
pub const PICO2048_SETTINGS_SIZE: usize = Pico2048Settings::POSTCARD_MAX_SIZE;
/// `CryomancerSaveData` (`CRYOMANCER_SAVE_KEY`).
pub const CRYOMANCER_SAVE_SIZE: usize = CryomancerSaveData::POSTCARD_MAX_SIZE;

/// Sum of every game-data key's `aligned()` worst-case flash footprint —
/// add this to `supren_core::settings::ESTIMATED_STORAGE_USAGE` for the
/// real total persistent-flash usage estimate. `HighScores` counts 6
/// times (one key per game that uses the shared high-score table); every
/// other type counts once (one key each).
pub const ESTIMATED_GAME_DATA_FLASH_USAGE: usize = aligned(HIGH_SCORES_SIZE) * 6
    + aligned(TETRIS_OPTIONS_SIZE)
    + aligned(SPRINT_SCORES_SIZE)
    + aligned(SNAKE_OPTIONS_SIZE)
    + aligned(UNCLEWORM_OPTIONS_SIZE)
    + aligned(MINESWEEPER_OPTIONS_SIZE)
    + aligned(BLOCKDUDE_PROGRESS_SIZE)
    + aligned(CELESTE_SAVES_SIZE)
    + aligned(ARDUVENTURE_SAVE_SIZE)
    + aligned(CELESTE2_SAVES_SIZE)
    + aligned(ARDYNIA_SAVE_SIZE)
    + aligned(BALMUNG_SAVE_SIZE)
    + aligned(PICOZELDA_SAVE_SIZE)
    + aligned(BLOOD_MOON_SAVE_SIZE)
    + aligned(FISSURE_BLADE_SAVE_SIZE)
    + aligned(PICO2048_SETTINGS_SIZE)
    + aligned(CRYOMANCER_SAVE_SIZE);

/// Largest single serialized size among all game-data entities — used by
/// `supren`'s `tasks/storage.rs` to size its flash write scratch buffer
/// (must be at least as big as the biggest thing ever written through it).
/// Computed as an automatic max across every type above rather than a
/// manually-picked "currently largest" constant, so it can never go stale
/// the way a hand-picked pointer to one specific type's size previously did.
pub const LARGEST_GAME_DATA_ENTITY_SIZE: usize = max(
    max(
        max(
            max(HIGH_SCORES_SIZE, TETRIS_OPTIONS_SIZE),
            max(SPRINT_SCORES_SIZE, SNAKE_OPTIONS_SIZE),
        ),
        max(
            max(UNCLEWORM_OPTIONS_SIZE, MINESWEEPER_OPTIONS_SIZE),
            max(BLOCKDUDE_PROGRESS_SIZE, CELESTE_SAVES_SIZE),
        ),
    ),
    max(
        max(
            max(ARDUVENTURE_SAVE_SIZE, CELESTE2_SAVES_SIZE),
            max(ARDYNIA_SAVE_SIZE, BALMUNG_SAVE_SIZE),
        ),
        max(
            max(PICOZELDA_SAVE_SIZE, BLOOD_MOON_SAVE_SIZE),
            max(
                max(FISSURE_BLADE_SAVE_SIZE, PICO2048_SETTINGS_SIZE),
                CRYOMANCER_SAVE_SIZE,
            ),
        ),
    ),
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::game::{BLOOD_MOON_SAVE_SLOTS, BloodMoonSaveData};
    use crate::{
        ArduventureSaveData, Celeste2Checkpoint, CelesteCheckpoint, MinesweeperPreset, ScoreEntry,
        SnakeSize, SprintEntry, WormSpeed,
    };

    fn postcard_len<T: serde::Serialize>(val: &T) -> usize {
        postcard::to_allocvec(val).unwrap().len()
    }

    // `MaxSize` claims to be an upper bound on postcard's own encoding.
    // These checks don't hardcode expected byte counts (that's the thing
    // the automation replaced) — they just cross-check the claim against a
    // real `postcard::to_allocvec` of a maxed-out instance for each type,
    // so a `MaxSize` derive that's wrong in the unsafe direction (too
    // small) gets caught immediately rather than silently under-sizing
    // flash storage.

    #[test]
    fn high_scores_fits_max_size() {
        let entry = ScoreEntry {
            score: u32::MAX,
            level: u8::MAX,
            lines: u16::MAX,
            initials: *b"ZZZ",
        };
        let val = HighScores {
            entries: [entry; crate::NUM_SCORES],
        };
        assert!(postcard_len(&val) <= HIGH_SCORES_SIZE);
    }

    #[test]
    fn tetris_options_fits_max_size() {
        let val = TetrisOptions {
            start_level: u8::MAX,
            garbage_height: u8::MAX,
        };
        assert!(postcard_len(&val) <= TETRIS_OPTIONS_SIZE);
    }

    #[test]
    fn sprint_scores_fits_max_size() {
        let entry = SprintEntry {
            time_ms: u32::MAX,
            level: u8::MAX,
            initials: *b"ZZZ",
        };
        let val = SprintScores {
            entries: [entry; crate::NUM_SCORES],
        };
        assert!(postcard_len(&val) <= SPRINT_SCORES_SIZE);
    }

    #[test]
    fn snake_options_fits_max_size() {
        let val = SnakeOptions {
            size: SnakeSize::Large,
            wrap: true,
        };
        assert!(postcard_len(&val) <= SNAKE_OPTIONS_SIZE);
    }

    #[test]
    fn uncleworm_options_fits_max_size() {
        let val = UncleWormOptions {
            speed: WormSpeed::Fast,
        };
        assert!(postcard_len(&val) <= UNCLEWORM_OPTIONS_SIZE);
    }

    #[test]
    fn minesweeper_options_fits_max_size() {
        let val = MinesweeperOptions {
            preset: MinesweeperPreset::Custom,
            custom_cols: u8::MAX,
            custom_rows: u8::MAX,
            custom_mine_pct: u8::MAX,
            cell_px: u8::MAX,
        };
        assert!(postcard_len(&val) <= MINESWEEPER_OPTIONS_SIZE);
    }

    #[test]
    fn blockdude_progress_fits_max_size() {
        let val = BlockDudeProgress {
            best_moves: [u16::MAX; crate::blockdude::NUM_LEVELS],
        };
        assert!(postcard_len(&val) <= BLOCKDUDE_PROGRESS_SIZE);
    }

    #[test]
    fn celeste_saves_fit_max_size() {
        let cp = CelesteCheckpoint {
            room_x: i32::MAX,
            room_y: i32::MAX,
            got_fruit: u32::MAX,
            deaths: i32::MAX,
            max_djump: i32::MAX,
            minutes: i16::MAX,
            seconds: i32::MAX,
        };
        let val = CelesteSaveSlots {
            slots: [Some(cp); crate::SAVE_SLOTS],
        };
        assert!(postcard_len(&val) <= CELESTE_SAVES_SIZE);
    }

    #[test]
    fn arduventure_save_fits_max_size() {
        let save = ArduventureSaveData {
            x: i16::MAX,
            y: i16::MAX,
            health: u8::MAX,
            health_total: u8::MAX,
            magic: u8::MAX,
            magic_total: u8::MAX,
            gold: u16::MAX,
            experience: u8::MAX,
            current_region: u8::MAX,
            level: u8::MAX,
            attack: u8::MAX,
            attack_addition: u8::MAX,
            defense: u8::MAX,
            defense_addition: u8::MAX,
            speed: u8::MAX,
            speed_addition: u8::MAX,
            last_door: u8::MAX,
            boss_active_alive: u8::MAX,
            game_triggers: [u8::MAX; 4],
            has_stuff: [u8::MAX; 8],
            items_amount: [u8::MAX; 8],
            name: *b"ZZZZZZ",
            map_fog: [u8::MAX; 2],
        };
        let val = ArduventureSaveSlots {
            slots: [Some(save); crate::arduventure::ARDUVENTURE_SAVE_SLOTS],
        };
        assert!(postcard_len(&val) <= ARDUVENTURE_SAVE_SIZE);
    }

    #[test]
    fn celeste2_saves_fit_max_size() {
        let cp = Celeste2Checkpoint {
            level_index: i32::MAX,
            level_checkpoint: i32::MAX,
            collected: [i32::MAX; crate::celeste2::MAX_BERRIES],
            collected_count: u8::MAX,
            berry_count: i32::MAX,
            death_count: i32::MAX,
            have_grapple: true,
            minutes: i32::MAX,
            seconds: i32::MAX,
        };
        let val = Celeste2SaveSlots {
            slots: [Some(cp); crate::celeste2::save::SAVE_SLOTS],
        };
        assert!(postcard_len(&val) <= CELESTE2_SAVES_SIZE);
    }

    #[test]
    fn ardynia_save_fits_max_size() {
        let val = ArdyniaSaveData {
            total_health: i8::MAX,
            has_sword: i8::MAX,
            num_acquired_items: i8::MAX,
            num_keys: [i8::MAX; crate::ardynia::state::MAX_DUNGEON_COUNT],
            boss_keys: [i8::MAX; crate::ardynia::state::MAX_DUNGEON_COUNT],
            current_dungeon: u8::MAX,
            room_states: [u8::MAX; crate::ardynia::state::ROOM_STATE_BYTE_COUNT],
            map_states: [[u8::MAX; 8]; 4],
        };
        assert!(postcard_len(&val) <= ARDYNIA_SAVE_SIZE);
    }

    #[test]
    fn balmung_save_fits_max_size() {
        let val = BalmungSaveData {
            spawn_x: u8::MAX,
            spawn_y: u8::MAX,
            max_health: u16::MAX,
            max_stamina: u16::MAX,
            attack_power: u16::MAX,
            curse: u32::MAX,
            deaths: u32::MAX,
            money: u32::MAX,
            health_buy_price: u32::MAX,
            stamina_buy_price: u32::MAX,
            keys: u8::MAX,
            savelocs: [u8::MAX; crate::balmung::save::SAVELOCS_BYTES],
        };
        assert!(postcard_len(&val) <= BALMUNG_SAVE_SIZE);
    }

    #[test]
    fn picozelda_save_fits_max_size() {
        let val = PicoZeldaSaveData {
            has_save: u8::MAX,
            has_sword: u8::MAX,
            has_roc: u8::MAX,
            has_pow: u8::MAX,
            has_flips: u8::MAX,
            mapnum: i32::MAX,
            dungeonsave: [u8::MAX; 33],
            dungeonkeys: [i32::MAX; 3],
            maxhp: i32::MAX,
        };
        assert!(postcard_len(&val) <= PICOZELDA_SAVE_SIZE);
    }

    #[test]
    fn blood_moon_saves_fit_max_size() {
        let save = BloodMoonSaveData {
            sv_dat: [u8::MAX; 32],
            mhp: u8::MAX,
            hp: u8::MAX,
            money: u8::MAX,
            arrows: u8::MAX,
            bombs: u8::MAX,
            items: [u8::MAX; 8],
            loc_room: u8::MAX,
            loc_tile: u8::MAX,
            blood: u8::MAX,
        };
        let val = BloodMoonSaveSlots {
            slots: [Some(save); BLOOD_MOON_SAVE_SLOTS],
        };
        assert!(postcard_len(&val) <= BLOOD_MOON_SAVE_SIZE);
    }

    #[test]
    fn fissure_blade_save_fits_max_size() {
        use crate::fissure_blade::save::FissureBladeSaveData;
        let val = FissureBladeSaveData {
            current_hp: i16::MAX,
            max_hp: i16::MAX,
            ammo: u8::MAX,
            max_num_heals: u8::MAX,
            num_heals: u8::MAX,
            beat_boss_1: true,
            beat_boss_2: true,
            beat_boss_3: true,
            beat_boss_3_phase2: true,
            checkpoint_x: i16::MAX,
            checkpoint_y: i16::MAX,
            checkpoint_map_x: i16::MAX,
            checkpoint_map_y: i16::MAX,
            can_leave_room: true,
        };
        assert!(postcard_len(&val) <= FISSURE_BLADE_SAVE_SIZE);
    }

    #[test]
    fn cryomancer_save_fits_max_size() {
        let val = crate::CryomancerSaveData {
            best_actions: [u16::MAX; 37],
        };
        assert!(postcard_len(&val) <= CRYOMANCER_SAVE_SIZE);
    }
}
