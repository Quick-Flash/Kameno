/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `GamesHost` — owns per-game state and provides the full input → tick
//! → draw lifecycle as plain data-in/data-out calls.
//!
//! Each game is a self-contained state machine that manages its own
//! menu, options, pause, scores, and initials pages internally. The
//! renderer delegates to `GamesHost` and only needs to know whether a
//! game is active and when it requests `Quit`.
//!
//! Split into two halves, since only one game is ever played at a time:
//! - [`PersistedGames`] — ten small, always-resident structs (options,
//!   scores, save slots). Loaded once from flash at boot, read/written
//!   whenever that game is (re)entered, polled by the display task's
//!   flash-write drain every frame — so these have to survive regardless
//!   of which game (if any) is currently active.
//! - [`ActiveGame`] — an enum holding *only* the currently active game's
//!   gameplay + chrome/menu state, sized to its largest variant rather
//!   than the sum of all ten. Switching to a different game discards
//!   whatever run was in progress (options/scores/saves are unaffected —
//!   they live in `PersistedGames`, never touched by this); re-entering
//!   the game you're already in is a no-op.
use crate::GameId;
use crate::arduventure::ArduventureSaveSlots;
use crate::ardynia::state::ArdyniaSaveData;
use crate::balmung::save::BalmungSaveData;
use crate::blockdude::BlockDudeProgress;
use crate::celeste::CelesteSaveSlots;
use crate::celeste2::Celeste2SaveSlots;
use crate::minesweeper::options::MinesweeperOptions;
use crate::plugin::GameControls;
use crate::scores::{HighScores, ScoreEntry, SprintEntry, SprintScores};
use crate::snake::options::SnakeOptions;
use crate::tetris::options::TetrisOptions;
use crate::uncleworm::options::UncleWormOptions;

// ── Persisted<T> ──────────────────────────────────────────────────────

/// A value with snapshot/restore (for edit-cancel) and a pending slot
/// queued for flash persistence.  Plain data — no hardware dependency.
#[derive(Clone, Copy)]
pub struct Persisted<T: Copy> {
    pub val: T,
    backup: T,
    pending: Option<T>,
}

impl<T: Copy + Default> Default for Persisted<T> {
    fn default() -> Self {
        Self {
            val: T::default(),
            backup: T::default(),
            pending: None,
        }
    }
}

impl<T: Copy + Default> Persisted<T> {
    pub fn new() -> Self {
        Self::default()
    }
}

impl<T: Copy> Persisted<T> {
    pub fn snapshot(&mut self) {
        self.backup = self.val;
    }
    pub fn restore(&mut self) {
        self.val = self.backup;
    }
    pub fn persist(&mut self) {
        self.pending = Some(self.val);
    }
    pub fn take_pending(&mut self) -> Option<T> {
        self.pending.take()
    }
}

// ── Output types ─────────────────────────────────────────────────────

/// What the host returns after processing input or a tick.
pub struct UpdateOutput {
    /// Whether the display needs updating this frame.
    pub redraw: bool,
    /// Any framework-level action the active game is requesting.
    pub request: HostRequest,
}

/// Framework-level requests from a self-contained game.
pub enum HostRequest {
    /// No action needed.
    None,
    /// Game wants to return to the games list.
    Quit,
}

/// A pending game-data write for the display task to persist to flash.
/// Entirely plain per-game data (no hardware dependency), so it lives
/// here alongside `GamesHost` rather than in `supren-core`.
pub enum PendingGameData {
    TetrisOptions(TetrisOptions),
    SnakeOptions(SnakeOptions),
    UncleWormOptions(UncleWormOptions),
    MinesweeperOptions(MinesweeperOptions),
    BlockDudeProgress(BlockDudeProgress),
    CelesteSaves(CelesteSaveSlots),
    Celeste2Saves(Celeste2SaveSlots),
    ArduventureSaves(ArduventureSaveSlots),
    ArdyniaSave(ArdyniaSaveData),
    BalmungSave(BalmungSaveData),
    PicoZeldaSave(crate::picozelda::game::PicoZeldaSaveData),
    BloodMoonSave(crate::blood_moon::game::BloodMoonSaveSlots),
    FissureBladeSave(crate::fissure_blade::save::FissureBladeSaveData),
    CryomancerSave(crate::cryomancer::CryomancerSaveData),
    Pico2048Settings(crate::pico2048::settings::Pico2048Settings),
}

// ── PersistedGames ───────────────────────────────────────────────────

/// Small, always-resident, per-game persisted values — survive
/// regardless of which game (if any) is currently active.
#[derive(Default)]
struct PersistedGames {
    snake: crate::snake::session::SnakePersisted,
    game2048: crate::game2048::session::Game2048Persisted,
    uncleworm: crate::uncleworm::session::UncleWormPersisted,
    minesweeper: crate::minesweeper::session::MinesweeperPersisted,
    blockdude: crate::blockdude::session::BlockDudePersisted,
    tetris: crate::tetris::lifecycle::TetrisPersisted,
    celeste: crate::celeste::session::CelestePersisted,
    celeste2: crate::celeste2::session::Celeste2Persisted,
    arduventure: ArduventureSaveSlots,
    ardynia: ArdyniaSaveData,
    balmung: BalmungSaveData,
    just_one_boss: crate::just_one_boss::session::JustOneBossPersisted,
    picozelda: crate::picozelda::game::PicoZeldaSaveData,
    blood_moon: crate::blood_moon::game::BloodMoonSaveSlots,
    fissure_blade: crate::fissure_blade::save::FissureBladeSaveData,
    mario: crate::mario::session::MarioPersisted,
    cryomancer: crate::cryomancer::CryomancerSaveData,
}

// ── ActiveGame (feature-gated: only meaningful with real gameplay types) ──

/// Only the currently active game's gameplay + chrome state is ever
/// resident — sized to the largest variant, not the sum of all nine.
// Variants differ in size (Arduventure/Celeste2 carry the largest
// gameplay structs); boxing the small ones to close the gap would need
// an allocator, which this `no_std` firmware doesn't have. This is
// exactly the tradeoff this whole enum exists to make: one variant's
// worth of stack space beats nine games' worth resident simultaneously
// (`GamesHost`'s old always-alive-per-game design) regardless of the
// size spread between variants.
#[allow(clippy::large_enum_variant)]
enum ActiveGame {
    None,
    Snake(crate::snake::session::SnakeLive),
    Pico2048(crate::pico2048::live::Pico2048Live),
    UncleWorm(crate::uncleworm::session::UncleWormLive),
    Minesweeper(crate::minesweeper::session::MinesweeperLive),
    BlockDude(crate::blockdude::session::BlockDudeLive),
    Tetris(crate::tetris::lifecycle::TetrisLive),
    Celeste(crate::celeste::session::CelesteLive),
    Celeste2(crate::celeste2::session::Celeste2Live),
    Arduventure(crate::arduventure::session::ArduventureLive),
    Ardynia(crate::ardynia::session::ArdyniaLive),
    Balmung(crate::balmung::BalmungLive),
    JustOneBoss(crate::just_one_boss::session::JustOneBossLive),
    PicoZelda(crate::picozelda::PicoZeldaLive),
    BloodMoon(crate::blood_moon::BloodMoonLive),
    FissureBlade(crate::fissure_blade::FissureBladeLive),
    Mario(crate::mario::session::MarioLive),
    Cryomancer(crate::cryomancer::CryomancerLive),
}

impl ActiveGame {
    /// Read the active game's monotonic frame/change counter.
    /// Returns 0 for `None` (no game active).
    fn game_stamp(&self) -> u32 {
        match self {
            Self::Snake(l) => l.game.as_ref().map_or(0, |g| g.stamp()),
            Self::Pico2048(l) => l.game.frame,
            Self::UncleWorm(l) => l.game.as_ref().map_or(0, |g| g.stamp()),
            Self::Minesweeper(l) => l.game.as_ref().map_or(0, |g| g.stamp()),
            Self::BlockDude(l) => l.game.as_ref().map_or(0, |g| g.stamp()),
            Self::Tetris(l) => l.game.as_ref().map_or(0, |g| g.stamp()),
            Self::Celeste(l) => l.stamp(),
            Self::Celeste2(l) => l.stamp(),
            Self::Arduventure(l) => l.stamp(),
            Self::Ardynia(l) => l.stamp(),
            Self::Balmung(l) => l.stamp(),
            Self::JustOneBoss(l) => l.stamp(),
            Self::PicoZelda(l) => l.stamp(),
            Self::BloodMoon(l) => l.stamp(),
            Self::FissureBlade(l) => l.stamp(),
            Self::Mario(l) => l.stamp(),
            Self::Cryomancer(l) => l.stamp(),
            Self::None => 0,
        }
    }
}

// ── GamesHost ─────────────────────────────────────────────────────────

/// Wrapper owning every game's persisted state plus (at most) one
/// active game's live gameplay/chrome state.
pub struct GamesHost {
    active_game: Option<GameId>,
    persisted: PersistedGames,
    active: ActiveGame,
    /// Monotonic stamp incremented by [`tick`] when game state changes
    /// (physics advanced). The renderer compares against its own cached
    /// copy to decide whether strip rendering is needed this iteration.
    draw_stamp: u32,
}

impl Default for GamesHost {
    fn default() -> Self {
        Self {
            active_game: None,
            persisted: PersistedGames::default(),
            active: ActiveGame::None,
            draw_stamp: 0,
        }
    }
}

impl GamesHost {
    pub fn new() -> Self {
        Self::default()
    }

    // ── Query ─────────────────────────────────────────────────────

    /// Which game the user has entered, if any.
    pub fn active_game_id(&self) -> Option<GameId> {
        self.active_game
    }

    /// Current draw stamp — incremented each time game state changes.
    pub fn draw_stamp(&self) -> u32 {
        self.draw_stamp
    }

    /// Whether this host manages the given game — now all nine.
    pub fn manages(&self, _game: GameId) -> bool {
        true
    }

    // ── Persistence API (display task) ────────────────────────────

    // -- Snake --
    pub fn set_snake_options(&mut self, opts: SnakeOptions) {
        self.persisted.snake.set_options(opts);
    }
    pub fn set_snake_scores(&mut self, scores: HighScores) {
        self.persisted.snake.set_scores(scores);
    }
    pub fn take_pending_snake_options(&mut self) -> Option<SnakeOptions> {
        self.persisted.snake.take_pending_options()
    }
    pub fn take_pending_snake_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.persisted.snake.take_pending_score()
    }

    // -- Game2048 --
    pub fn set_game2048_scores(&mut self, scores: HighScores) {
        self.persisted.game2048.set_scores(scores);
    }
    pub fn take_pending_game2048_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.persisted.game2048.take_pending_score()
    }
    pub fn set_pico2048_settings(&mut self, settings: crate::pico2048::settings::Pico2048Settings) {
        self.persisted.game2048.set_settings(settings);
    }
    pub fn take_pending_pico2048_settings(
        &mut self,
    ) -> Option<crate::pico2048::settings::Pico2048Settings> {
        self.persisted.game2048.take_pending_settings()
    }

    // -- UncleWorm --
    pub fn set_uncleworm_options(&mut self, opts: UncleWormOptions) {
        self.persisted.uncleworm.set_options(opts);
    }
    pub fn set_uncleworm_scores(&mut self, scores: HighScores) {
        self.persisted.uncleworm.set_scores(scores);
    }
    pub fn take_pending_uncleworm_options(&mut self) -> Option<UncleWormOptions> {
        self.persisted.uncleworm.take_pending_options()
    }
    pub fn take_pending_uncleworm_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.persisted.uncleworm.take_pending_score()
    }

    // -- Minesweeper --
    pub fn set_minesweeper_options(&mut self, opts: MinesweeperOptions) {
        self.persisted.minesweeper.set_options(opts);
    }
    pub fn take_pending_minesweeper_options(&mut self) -> Option<MinesweeperOptions> {
        self.persisted.minesweeper.take_pending_options()
    }

    // -- BlockDude --
    pub fn set_blockdude_progress(&mut self, p: BlockDudeProgress) {
        self.persisted.blockdude.set_progress(p);
    }
    pub fn take_pending_blockdude_progress(&mut self) -> Option<BlockDudeProgress> {
        self.persisted.blockdude.take_pending_progress()
    }

    // -- Tetris --
    pub fn set_tetris_options(&mut self, opts: TetrisOptions) {
        self.persisted.tetris.set_options(opts);
    }
    pub fn set_tetris_marathon_scores(&mut self, scores: HighScores) {
        self.persisted.tetris.set_marathon_scores(scores);
    }
    pub fn set_tetris_sprint_scores(&mut self, scores: SprintScores) {
        self.persisted.tetris.set_sprint_scores(scores);
    }
    pub fn take_pending_tetris_options(&mut self) -> Option<TetrisOptions> {
        self.persisted.tetris.take_pending_options()
    }
    pub fn take_pending_tetris_marathon_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.persisted.tetris.take_pending_marathon_score()
    }
    pub fn take_pending_tetris_sprint_score(&mut self) -> Option<(SprintEntry, bool)> {
        self.persisted.tetris.take_pending_sprint_score()
    }

    // -- Celeste --
    pub fn set_celeste_saves(&mut self, saves: CelesteSaveSlots) {
        self.persisted.celeste.set_saves(saves);
    }
    pub fn take_pending_celeste_saves(&mut self) -> Option<CelesteSaveSlots> {
        self.persisted.celeste.take_pending_saves()
    }

    // -- Celeste 2 --
    pub fn set_celeste2_saves(&mut self, saves: Celeste2SaveSlots) {
        self.persisted.celeste2.set_saves(saves);
    }
    pub fn take_pending_celeste2_saves(&mut self) -> Option<Celeste2SaveSlots> {
        self.persisted.celeste2.take_pending_saves()
    }

    // -- Arduventure --
    pub fn set_arduventure_saves(&mut self, saves: ArduventureSaveSlots) {
        self.persisted.arduventure = saves;
    }
    pub fn take_pending_arduventure_saves(&mut self) -> Option<ArduventureSaveSlots> {
        if let ActiveGame::Arduventure(live) = &mut self.active {
            live.take_pending_saves(&mut self.persisted.arduventure)
        } else {
            None
        }
    }

    // -- Ardynia --
    pub fn set_ardynia_save(&mut self, save: ArdyniaSaveData) {
        self.persisted.ardynia = save;
    }
    pub fn take_pending_ardynia_save(&mut self) -> Option<ArdyniaSaveData> {
        if let ActiveGame::Ardynia(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.ardynia = save;
            Some(save)
        } else {
            None
        }
    }

    // -- Balmung --
    pub fn set_balmung_save(&mut self, save: BalmungSaveData) {
        self.persisted.balmung = save;
    }
    pub fn take_pending_balmung_save(&mut self) -> Option<BalmungSaveData> {
        if let ActiveGame::Balmung(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.balmung = save;
            Some(save)
        } else {
            None
        }
    }

    // -- PicoZelda --
    pub fn set_picozelda_save(&mut self, save: crate::picozelda::game::PicoZeldaSaveData) {
        self.persisted.picozelda = save;
    }
    pub fn take_pending_picozelda_save(
        &mut self,
    ) -> Option<crate::picozelda::game::PicoZeldaSaveData> {
        if let ActiveGame::PicoZelda(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.picozelda = save;
            Some(save)
        } else {
            None
        }
    }

    // -- Blood Moon --
    pub fn set_blood_moon_save(&mut self, save: crate::blood_moon::game::BloodMoonSaveSlots) {
        self.persisted.blood_moon = save;
    }
    pub fn take_pending_blood_moon_save(
        &mut self,
    ) -> Option<crate::blood_moon::game::BloodMoonSaveSlots> {
        if let ActiveGame::BloodMoon(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.blood_moon = save;
            Some(save)
        } else {
            None
        }
    }

    // -- Fissure Blade --
    pub fn set_fissure_blade_save(
        &mut self,
        save: crate::fissure_blade::save::FissureBladeSaveData,
    ) {
        self.persisted.fissure_blade = save;
    }
    pub fn take_pending_fissure_blade_save(
        &mut self,
    ) -> Option<crate::fissure_blade::save::FissureBladeSaveData> {
        if let ActiveGame::FissureBlade(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.fissure_blade = save;
            Some(save)
        } else {
            None
        }
    }

    pub fn set_cryomancer_save(&mut self, save: crate::cryomancer::CryomancerSaveData) {
        self.persisted.cryomancer = save;
    }

    pub fn take_pending_cryomancer_save(&mut self) -> Option<crate::cryomancer::CryomancerSaveData> {
        if let ActiveGame::Cryomancer(live) = &mut self.active {
            let save = live.take_pending_save()?;
            self.persisted.cryomancer = save;
            Some(save)
        } else { None }
    }

    /// Feed one game's persisted data (loaded from flash at startup, or
    /// after a profile switch) into the matching slot. The one entry
    /// point the display task needs, regardless of which game the data
    /// belongs to.
    pub fn load_game_data(&mut self, data: PendingGameData) {
        match data {
            PendingGameData::TetrisOptions(v) => self.set_tetris_options(v),
            PendingGameData::SnakeOptions(v) => self.set_snake_options(v),
            PendingGameData::UncleWormOptions(v) => self.set_uncleworm_options(v),
            PendingGameData::MinesweeperOptions(v) => self.set_minesweeper_options(v),
            PendingGameData::BlockDudeProgress(v) => self.set_blockdude_progress(v),
            PendingGameData::CelesteSaves(v) => self.set_celeste_saves(v),
            PendingGameData::Celeste2Saves(v) => self.set_celeste2_saves(v),
            PendingGameData::ArduventureSaves(v) => self.set_arduventure_saves(v),
            PendingGameData::ArdyniaSave(v) => self.set_ardynia_save(v),
            PendingGameData::BalmungSave(v) => self.set_balmung_save(v),
            PendingGameData::PicoZeldaSave(v) => self.set_picozelda_save(v),
            PendingGameData::BloodMoonSave(v) => self.set_blood_moon_save(v),
            PendingGameData::FissureBladeSave(v) => self.set_fissure_blade_save(v),
            PendingGameData::Pico2048Settings(v) => self.set_pico2048_settings(v),
            PendingGameData::CryomancerSave(v) => self.set_cryomancer_save(v),
        }
    }

    /// Drains the next pending game-data write, if any. Call in a loop
    /// until `None` to flush all pending options/saves/progress to flash.
    pub fn take_next_pending_game_data(&mut self) -> Option<PendingGameData> {
        if let Some(v) = self.take_pending_tetris_options() {
            return Some(PendingGameData::TetrisOptions(v));
        }
        if let Some(v) = self.take_pending_snake_options() {
            return Some(PendingGameData::SnakeOptions(v));
        }
        if let Some(v) = self.take_pending_uncleworm_options() {
            return Some(PendingGameData::UncleWormOptions(v));
        }
        if let Some(v) = self.take_pending_minesweeper_options() {
            return Some(PendingGameData::MinesweeperOptions(v));
        }
        if let Some(v) = self.take_pending_blockdude_progress() {
            return Some(PendingGameData::BlockDudeProgress(v));
        }
        if let Some(v) = self.take_pending_celeste_saves() {
            return Some(PendingGameData::CelesteSaves(v));
        }
        if let Some(v) = self.take_pending_celeste2_saves() {
            return Some(PendingGameData::Celeste2Saves(v));
        }
        if let Some(v) = self.take_pending_arduventure_saves() {
            return Some(PendingGameData::ArduventureSaves(v));
        }
        if let Some(v) = self.take_pending_ardynia_save() {
            return Some(PendingGameData::ArdyniaSave(v));
        }
        if let Some(v) = self.take_pending_balmung_save() {
            return Some(PendingGameData::BalmungSave(v));
        }
        if let Some(v) = self.take_pending_picozelda_save() {
            return Some(PendingGameData::PicoZeldaSave(v));
        }
        if let Some(v) = self.take_pending_blood_moon_save() {
            return Some(PendingGameData::BloodMoonSave(v));
        }
        if let Some(v) = self.take_pending_fissure_blade_save() {
            return Some(PendingGameData::FissureBladeSave(v));
        }
        if let Some(v) = self.take_pending_cryomancer_save() {
            return Some(PendingGameData::CryomancerSave(v));
        }
        if let Some(v) = self.take_pending_pico2048_settings() {
            return Some(PendingGameData::Pico2048Settings(v));
        }
        None
    }

    // ── Unified persistence API (called by renderer's display-task setters) ──

    /// Feed high scores for a managed game.
    pub fn set_high_scores(&mut self, game: GameId, scores: HighScores) {
        match game {
            GameId::Snake => self.persisted.snake.set_scores(scores),
            GameId::Game2048 => self.persisted.game2048.set_scores(scores),
            GameId::UncleWorm => self.persisted.uncleworm.set_scores(scores),
            GameId::Tetris => self.persisted.tetris.set_marathon_scores(scores),
            GameId::JustOneBoss => self.persisted.just_one_boss.set_scores(scores),
            _ => {} // Minesweeper/BlockDude have no high scores
        }
    }

    /// Drain the next pending score submission from any managed game.
    pub fn take_pending_score(&mut self) -> Option<(GameId, ScoreEntry)> {
        if let Some((entry, _placed)) = self.persisted.snake.take_pending_score() {
            return Some((GameId::Snake, entry));
        }
        if let Some((entry, _placed)) = self.persisted.game2048.take_pending_score() {
            return Some((GameId::Game2048, entry));
        }
        if let Some((entry, _placed)) = self.persisted.uncleworm.take_pending_score() {
            return Some((GameId::UncleWorm, entry));
        }
        if let Some((entry, _placed)) = self.persisted.tetris.take_pending_marathon_score() {
            return Some((GameId::Tetris, entry));
        }
        if let Some((entry, _placed)) = self.persisted.just_one_boss.take_pending_score() {
            return Some((GameId::JustOneBoss, entry));
        }
        None
    }

    /// Feed sprint scores.
    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.persisted.tetris.set_sprint_scores(scores);
    }

    /// Drain the next pending sprint result from any managed game.
    pub fn take_pending_sprint(&mut self) -> Option<SprintEntry> {
        self.persisted
            .tetris
            .take_pending_sprint_score()
            .map(|(e, _)| e)
    }

    // ── Game lifecycle ────────────────────────────────────────────

    /// Enter a game from the games list. Re-entering the game you're
    /// already in is a no-op (whatever run was in progress stays as-is);
    /// switching to a different game constructs that game's live state
    /// fresh, discarding the old game's in-progress run.
    ///
    /// `now_ms` is the current wall-clock time, used to seed the RNG for
    /// self-managed games (Ardynia, Balmung, JustOneBoss, Celeste, Celeste2)
    /// that construct their full game state at this point. Standard games
    /// (Tetris, Snake, etc.) are seeded later, when the player presses
    /// Start in the game's own menu, via `SessionContext::seed`.
    pub fn enter_game(&mut self, game: GameId, now_ms: u64) {
        if self.active_game == Some(game) {
            return;
        }
        self.active_game = Some(game);
        self.active = match game {
            GameId::Snake => ActiveGame::Snake(crate::snake::session::SnakeLive::new()),
            GameId::Game2048 => ActiveGame::Pico2048(crate::pico2048::live::Pico2048Live::new(
                self.persisted.game2048.scores.entries[0].score,
                now_ms,
                self.persisted.game2048.settings,
            )),
            GameId::UncleWorm => {
                ActiveGame::UncleWorm(crate::uncleworm::session::UncleWormLive::new())
            }
            GameId::Minesweeper => {
                ActiveGame::Minesweeper(crate::minesweeper::session::MinesweeperLive::new())
            }
            GameId::BlockDude => {
                ActiveGame::BlockDude(crate::blockdude::session::BlockDudeLive::new())
            }
            GameId::Tetris => ActiveGame::Tetris(crate::tetris::lifecycle::TetrisLive::new()),
            GameId::Celeste => {
                ActiveGame::Celeste(crate::celeste::session::CelesteLive::new(now_ms as u32))
            }
            GameId::Celeste2 => {
                ActiveGame::Celeste2(crate::celeste2::session::Celeste2Live::new(now_ms as u32))
            }
            GameId::Arduventure => ActiveGame::Arduventure(
                crate::arduventure::session::ArduventureLive::new(&self.persisted.arduventure),
            ),
            GameId::Ardynia => ActiveGame::Ardynia(crate::ardynia::session::ArdyniaLive::new(
                &self.persisted.ardynia,
                now_ms,
            )),
            GameId::Balmung => ActiveGame::Balmung(crate::balmung::BalmungLive::new(
                &self.persisted.balmung,
                now_ms,
            )),
            GameId::JustOneBoss => {
                ActiveGame::JustOneBoss(crate::just_one_boss::session::JustOneBossLive::new(
                    now_ms,
                    &self.persisted.just_one_boss,
                ))
            }
            GameId::PicoZelda => ActiveGame::PicoZelda(crate::picozelda::PicoZeldaLive::new(
                &self.persisted.picozelda,
            )),
            GameId::BloodMoon => ActiveGame::BloodMoon(crate::blood_moon::BloodMoonLive::new(
                &self.persisted.blood_moon,
            )),
            GameId::FissureBlade => ActiveGame::FissureBlade(
                crate::fissure_blade::FissureBladeLive::new(&self.persisted.fissure_blade),
            ),
            GameId::Mario => ActiveGame::Mario(crate::mario::session::MarioLive::new(
                now_ms,
                &self.persisted.mario,
            )),
            GameId::Cryomancer => ActiveGame::Cryomancer(crate::cryomancer::CryomancerLive::new(
                &self.persisted.cryomancer,
            )),
        };
        // `BalmungLive::start` must run through a `&mut` reference into
        // `self.active`'s already-final location, never on a local
        // that then gets moved again — see `BalmungLive::new`'s own
        // doc comment for why (a real crash, not theoretical).
        if let ActiveGame::Balmung(live) = &mut self.active {
            live.start();
        }
    }

    /// Leave the current game (called when renderer navigates away).
    pub fn leave_game(&mut self) {
        self.active_game = None;
        self.active = ActiveGame::None;
    }
}

// ── Per-frame dispatch ───────────────────────────────────────────────

impl GamesHost {
    /// Whether the active gameplay is in a frozen state (game over).
    pub fn is_frozen(&self) -> bool {
        match &self.active {
            ActiveGame::Snake(live) => live.is_frozen(),
            ActiveGame::Pico2048(live) => live.is_frozen(),
            ActiveGame::UncleWorm(live) => live.is_frozen(),
            ActiveGame::Minesweeper(live) => live.is_frozen(),
            ActiveGame::BlockDude(live) => live.is_frozen(),
            ActiveGame::Tetris(live) => live.is_frozen(),
            ActiveGame::Celeste(live) => live.is_frozen(),
            ActiveGame::Celeste2(live) => live.is_frozen(),
            ActiveGame::Arduventure(live) => live.is_frozen(),
            ActiveGame::Ardynia(live) => live.is_frozen(),
            ActiveGame::Balmung(live) => live.is_frozen(),
            ActiveGame::JustOneBoss(live) => live.is_frozen(),
            ActiveGame::PicoZelda(live) => live.is_frozen(),
            ActiveGame::BloodMoon(live) => live.is_frozen(),
            ActiveGame::FissureBlade(live) => live.is_frozen(),
            ActiveGame::Mario(live) => live.is_frozen(),
            ActiveGame::Cryomancer(live) => live.is_frozen(),
            ActiveGame::None => false,
        }
    }

    /// Compact fingerprint of visual state for render-gating.
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match &self.active {
            ActiveGame::Snake(live) => live.visual_key(now_ms),
            ActiveGame::Pico2048(live) => live.visual_key(now_ms),
            ActiveGame::UncleWorm(live) => live.visual_key(now_ms),
            ActiveGame::Minesweeper(live) => live.visual_key(now_ms),
            ActiveGame::BlockDude(live) => live.visual_key(now_ms),
            ActiveGame::Tetris(live) => live.visual_key(now_ms),
            ActiveGame::Celeste(live) => live.visual_key(now_ms),
            ActiveGame::Celeste2(live) => live.visual_key(now_ms),
            ActiveGame::Arduventure(live) => live.visual_key(now_ms),
            ActiveGame::Ardynia(live) => live.visual_key(now_ms),
            ActiveGame::Balmung(live) => live.visual_key(now_ms),
            ActiveGame::JustOneBoss(live) => live.visual_key(now_ms),
            ActiveGame::PicoZelda(live) => live.visual_key(now_ms),
            ActiveGame::BloodMoon(live) => live.visual_key(now_ms),
            ActiveGame::FissureBlade(live) => live.visual_key(now_ms),
            ActiveGame::Mario(live) => live.visual_key(now_ms),
            ActiveGame::Cryomancer(live) => live.visual_key(now_ms),
            ActiveGame::None => 0,
        }
    }

    /// Per-phase render timing, see `balmung::game::DrawPhaseTimings`'s
    /// own doc comment — `None` unless Balmung is the active game.
    pub fn balmung_draw_timings(&self) -> Option<crate::balmung::game::DrawPhaseTimings> {
        match &self.active {
            ActiveGame::Balmung(live) => Some(live.last_draw_timings()),
            _ => None,
        }
    }

    /// Screen-space rows occupied by raw-draw game pixels. Letterbox rows are
    /// painted on game entry and remain unchanged, so later frames only need
    /// to render and transmit this band. `None` keeps full-screen behavior for
    /// games whose renderer does not expose one fixed viewport.
    pub fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let rows = match &self.active {
            ActiveGame::Celeste(_)
            | ActiveGame::Celeste2(_)
            | ActiveGame::Pico2048(_)
            | ActiveGame::PicoZelda(_)
            | ActiveGame::BloodMoon(_)
            | ActiveGame::FissureBlade(_)
            | ActiveGame::Mario(_)
            | ActiveGame::Cryomancer(_) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                (geo.origin_y, geo.origin_y + geo.scaled_h)
            }
            ActiveGame::Arduventure(_) => {
                let geo = crate::arduventure::session::fit_geometry(display_w, display_h);
                (geo.origin_y, geo.origin_y + geo.scaled_h)
            }
            ActiveGame::Ardynia(_) => {
                let geo = crate::ardynia::render::fit_geometry(display_w, display_h);
                (geo.origin_y, geo.origin_y + geo.scaled_h)
            }
            ActiveGame::Balmung(_) => {
                let geo = crate::balmung::renderer::fit_geometry(display_w, display_h);
                (
                    geo.origin_y,
                    geo.origin_y + crate::balmung::renderer::VISIBLE_H,
                )
            }
            _ => return None,
        };
        Some((rows.0.max(0), rows.1.min(display_h)))
    }

    /// Tight screen-row damage for games that can prove it. `None` keeps
    /// conservative content/full-screen behavior.
    pub fn dirty_regions(&mut self, display_h: i32) -> Option<[Option<(i32, i32)>; 3]> {
        match &mut self.active {
            ActiveGame::Tetris(live) => Some(live.strip_dirty_regions()),
            ActiveGame::BlockDude(live) => Some(live.strip_dirty_regions()),
            ActiveGame::Snake(live) => Some(live.strip_dirty_regions()),
            ActiveGame::UncleWorm(live) => Some(live.strip_dirty_regions()),
            ActiveGame::Balmung(live) => Some(live.strip_dirty_regions(display_h)),
            _ => None,
        }
    }

    /// Whether a managed game needs a single persistent framebuffer
    /// (incremental rendering) rather than the double-buffered ping-pong.
    pub fn wants_single_buffer(&self) -> bool {
        match &self.active {
            ActiveGame::Snake(live) => live.is_playing(),
            ActiveGame::UncleWorm(live) => live.is_playing(),
            ActiveGame::Minesweeper(live) => live.is_playing(),
            _ => false,
        }
    }

    /// Map controls to the active game's input handler.
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let out = match &mut self.active {
            ActiveGame::Snake(live) => live.handle_input(c, &mut self.persisted.snake),
            ActiveGame::Pico2048(live) => live.handle_input(c, &mut self.persisted.game2048),
            ActiveGame::UncleWorm(live) => live.handle_input(c, &mut self.persisted.uncleworm),
            ActiveGame::Minesweeper(live) => live.handle_input(c, &mut self.persisted.minesweeper),
            ActiveGame::BlockDude(live) => live.handle_input(c, &mut self.persisted.blockdude),
            ActiveGame::Tetris(live) => live.handle_input(c, &mut self.persisted.tetris),
            ActiveGame::Celeste(live) => live.handle_input(c, &mut self.persisted.celeste),
            ActiveGame::Celeste2(live) => live.handle_input(c, &mut self.persisted.celeste2),
            ActiveGame::Arduventure(live) => live.handle_input(c),
            ActiveGame::Ardynia(live) => live.handle_input(c),
            ActiveGame::Balmung(live) => live.handle_input(c),
            ActiveGame::JustOneBoss(live) => live.handle_input(c),
            ActiveGame::PicoZelda(live) => live.handle_input(c),
            ActiveGame::BloodMoon(live) => live.handle_input(c),
            ActiveGame::FissureBlade(live) => live.handle_input(c),
            ActiveGame::Mario(live) => live.handle_input(c),
            ActiveGame::Cryomancer(live) => live.handle_input(c),
            ActiveGame::None => UpdateOutput {
                redraw: false,
                request: HostRequest::None,
            },
        };
        if matches!(out.request, HostRequest::Quit) {
            self.leave_game();
        }
        out
    }

    /// Advance time-based state for the active game. Most games only ever
    /// request `Quit` from `handle_input` (a menu selection); Arduventure
    /// is the exception — its own in-game "confirm exit" is detected at
    /// tick time (see `ArduventureLive::tick`).
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        let stamp_before = self.active.game_stamp();
        let request = match &mut self.active {
            ActiveGame::Snake(live) => {
                live.tick(now_ms, &self.persisted.snake);
                HostRequest::None
            }
            ActiveGame::Pico2048(live) => live.tick(now_ms, &mut self.persisted.game2048),
            ActiveGame::UncleWorm(live) => {
                live.tick(now_ms, &self.persisted.uncleworm);
                HostRequest::None
            }
            ActiveGame::Minesweeper(live) => {
                live.tick(now_ms);
                HostRequest::None
            }
            ActiveGame::BlockDude(live) => {
                live.tick(now_ms);
                HostRequest::None
            }
            ActiveGame::Tetris(live) => {
                live.tick(now_ms, &mut self.persisted.tetris);
                HostRequest::None
            }
            ActiveGame::Celeste(live) => {
                live.tick(now_ms);
                HostRequest::None
            }
            ActiveGame::Celeste2(live) => {
                live.tick(now_ms);
                HostRequest::None
            }
            ActiveGame::Arduventure(live) => live.tick(now_ms),
            ActiveGame::Ardynia(live) => live.tick(now_ms),
            ActiveGame::Balmung(live) => live.tick(now_ms),
            ActiveGame::JustOneBoss(live) => live.tick(now_ms, &mut self.persisted.just_one_boss),
            ActiveGame::PicoZelda(live) => live.tick(now_ms),
            ActiveGame::BloodMoon(live) => live.tick(now_ms),
            ActiveGame::FissureBlade(live) => live.tick(now_ms),
            ActiveGame::Mario(live) => live.tick(now_ms),
            ActiveGame::Cryomancer(live) => live.tick(now_ms, &mut self.persisted.cryomancer),
            ActiveGame::None => HostRequest::None,
        };
        if self.active.game_stamp() != stamp_before {
            self.draw_stamp = self.draw_stamp.wrapping_add(1);
        }
        if matches!(request, HostRequest::Quit) {
            self.leave_game();
        }
        request
    }

    /// Draw the active game's current page, if it's one of the six
    /// "standard" games rendered through `embedded_graphics`'s
    /// `DrawTarget`. Returns whether it handled the draw — `false` means
    /// either no game is active or the active game is a raw-framebuffer
    /// game (see `draw_raw`), which the caller should try next.
    ///
    /// The `supren_render::RawPixelBytes` bound is only actually used by
    /// Tetris so far (rendering overhaul Phase 4 — see `tetris/render.rs`)
    /// — it's on this shared signature because `D` is generic here, not
    /// because every game needs it yet. Adding it is a no-op for the
    /// other five: the real concrete `D` (`RawFrameBuf`, from the
    /// `supren-core` caller) already implements it.
    pub fn draw<
        D: embedded_graphics::draw_target::DrawTarget<
                Color = embedded_graphics::pixelcolor::Rgb565,
            > + supren_render::RawPixelBytes,
    >(
        &mut self,
        target: &mut D,
        needs_full: bool,
        back_idx: usize,
    ) -> bool {
        match &mut self.active {
            ActiveGame::Snake(live) => {
                live.draw(target, needs_full, back_idx, &self.persisted.snake);
                true
            }
            ActiveGame::UncleWorm(live) => {
                live.draw(target, needs_full, back_idx, &self.persisted.uncleworm);
                true
            }
            ActiveGame::Minesweeper(live) => {
                live.draw(target, needs_full, back_idx, &self.persisted.minesweeper);
                true
            }
            ActiveGame::BlockDude(live) => {
                live.draw(target, needs_full, back_idx, &self.persisted.blockdude);
                true
            }
            ActiveGame::Tetris(live) => {
                live.draw(target, needs_full, back_idx, &self.persisted.tetris);
                true
            }
            _ => false,
        }
    }

    // ── Raw-framebuffer games (PICO-8 / mono blit — no `DrawTarget`) ────
    //
    // Celeste/Celeste2/Arduventure draw straight into raw RGB565 bytes
    // rather than through `embedded_graphics` primitives (see each
    // session's own doc comment for why). This is the only place that
    // needs to know which of the three (if any) is active and how each
    // one's geometry/blit is shaped — the caller just hands in the real
    // framebuffer's raw bytes, stride, and resolution (plain numbers, no
    // hardware type), the same way `draw` above never needs to know the
    // screen's own size either.
    ///
    /// Returns the display row band that changed (for the caller to union
    /// into its own dirty-row tracking), or `None` if nothing here needs
    /// retransmitting (no raw-draw game active, or this frame produced no
    /// visible change).
    pub fn draw_raw(
        &mut self,
        dst: &mut [u8],
        stride_px: usize,
        display_w: i32,
        display_h: i32,
        needs_full_repaint: bool,
        back_idx: usize,
    ) -> Option<(i32, i32)> {
        match &mut self.active {
            ActiveGame::Celeste(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.celeste);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Celeste2(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.celeste2);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Arduventure(live) => {
                let geo = crate::arduventure::session::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let fg = ARDU_FG;
                let bg = ARDU_BG;
                let native_dirty = live.draw(
                    dst,
                    stride_px,
                    geo.blit_origin_x,
                    geo.origin_y,
                    geo.scale,
                    fg,
                    bg,
                    back_idx,
                );
                if needs_full_repaint {
                    return None;
                }
                native_dirty.map(|(r0, r1)| {
                    (
                        geo.origin_y + r0 as i32 * geo.scale,
                        geo.origin_y + r1 as i32 * geo.scale,
                    )
                })
            }
            ActiveGame::Ardynia(live) => {
                let geo = crate::ardynia::render::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let fg = ARDU_FG;
                let bg = ARDU_BG;
                live.draw();
                live.renderer.blit_to_rgb565(
                    dst,
                    stride_px,
                    geo.blit_origin_x,
                    geo.origin_y,
                    geo.scale,
                    fg,
                    bg,
                );
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Balmung(live) => {
                let geo = crate::balmung::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        crate::balmung::renderer::NATIVE_W,
                        crate::balmung::renderer::VISIBLE_H,
                    );
                }
                let target = crate::balmung::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                };
                let (r0, r1) = live.draw(target, back_idx);
                if needs_full_repaint {
                    return None;
                }
                Some((geo.origin_y + r0, geo.origin_y + r1))
            }
            ActiveGame::JustOneBoss(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let job_native_h = (display_h - geo.origin_y) / geo.scale;
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: job_native_h,
                };
                live.draw(target, &self.persisted.just_one_boss);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Pico2048(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.game2048.scores);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::PicoZelda(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::BloodMoon(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::FissureBlade(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Mario(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(
                        dst,
                        stride_px,
                        display_w,
                        display_h,
                        geo.origin_x,
                        geo.origin_y,
                        geo.scaled_w,
                        geo.scaled_h,
                    );
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            ActiveGame::Cryomancer(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                if needs_full_repaint {
                    draw_letterbox_borders(dst, stride_px, display_w, display_h, geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);
                }
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst, stride_px, origin_x: geo.origin_x, origin_y: geo.origin_y,
                    scale: geo.scale, crop_x: geo.crop_x, native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                Some((geo.origin_y, geo.origin_y + geo.scaled_h))
            }
            _ => None,
        }
    }

    /// Run once-per-frame draw preparation before the strip loop starts.
    ///
    /// Strip rendering calls each game's `draw()` multiple times per frame
    /// (once per strip). This method ensures side-effect state updates
    /// (particle positions, internal framebuffer renders, etc.) happen
    /// exactly once. Call before the first [`draw_strip`] /
    /// [`draw_raw_strip`] of a frame.
    pub fn prepare_draw(&mut self) {
        match &mut self.active {
            // Celeste / Celeste2: advance cloud/particle/snow positions
            ActiveGame::Celeste(live) => live.prepare_draw(),
            ActiveGame::Celeste2(live) => live.prepare_draw(),
            // Arduventure: render to internal framebuffer once
            ActiveGame::Arduventure(live) => live.prepare_draw(),
            // Ardynia: render to internal framebuffer once
            ActiveGame::Ardynia(live) => live.draw(),
            // Balmung: compute + cache bg_rows from dirty_state
            ActiveGame::Balmung(live) => live.prepare_draw(0),
            // JustOneBoss: PICO-8 screen (no-op prepare)
            ActiveGame::JustOneBoss(live) => live.prepare_draw(),
            _ => {}
        }
    }

    /// Strip-mode variant of [`GamesHost::draw`] for the six `DrawTarget`
    /// games. Wraps the strip buffer bytes in a [`supren_render::WindowedTarget`]
    /// that translates Y coordinates by `-window_y0` and clips to the strip.
    /// Returns `true` if the active game is one of the six handled here.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_strip(
        &mut self,
        buf: &mut [u8],
        buf_width: usize,
        buf_height: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
        back_idx: usize,
    ) -> bool {
        let mut wt = supren_render::WindowedTarget::new(
            buf, buf_width, buf_height, window_y0, display_w, display_h,
        );
        match &mut self.active {
            ActiveGame::Snake(live) => {
                live.draw(&mut wt, true, back_idx, &self.persisted.snake);
                true
            }
            ActiveGame::UncleWorm(live) => {
                live.draw(&mut wt, true, back_idx, &self.persisted.uncleworm);
                true
            }
            ActiveGame::Minesweeper(live) => {
                live.draw(&mut wt, true, back_idx, &self.persisted.minesweeper);
                true
            }
            ActiveGame::BlockDude(live) => {
                live.draw(&mut wt, true, back_idx, &self.persisted.blockdude);
                true
            }
            ActiveGame::Tetris(live) => {
                live.draw(&mut wt, true, back_idx, &self.persisted.tetris);
                true
            }
            _ => false,
        }
    }

    /// Strip-mode variant of [`GamesHost::draw_raw`] for the five raw-draw
    /// games. `dst` is the strip buffer (not a full framebuffer), `stride_px`
    /// is the strip width (same as display width). `window_y0` is the
    /// screen-space Y of the strip's first row. Origin coordinates are
    /// adjusted by `-window_y0` so the game draws into the correct strip
    /// position; writes that fall outside the strip are clipped by the
    /// `fill_rect_windowed` helper's bounds checks.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_raw_strip(
        &mut self,
        dst: &mut [u8],
        stride_px: usize,
        strip_height: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
        back_idx: usize,
    ) -> bool {
        match &mut self.active {
            ActiveGame::Celeste(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.celeste);
                true
            }
            ActiveGame::Celeste2(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.celeste2);
                true
            }
            ActiveGame::Pico2048(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target, &self.persisted.game2048.scores);
                true
            }
            ActiveGame::Arduventure(live) => {
                let geo = crate::arduventure::session::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                // game.draw() already called in prepare_draw — only blit here
                live.blit_strip(
                    dst,
                    stride_px,
                    geo.blit_origin_x,
                    geo.origin_y - window_y0,
                    geo.scale,
                    ARDU_FG,
                    ARDU_BG,
                );
                true
            }
            ActiveGame::Ardynia(live) => {
                let geo = crate::ardynia::render::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                // live.draw() already called in prepare_draw — only blit here
                live.renderer.blit_to_rgb565(
                    dst,
                    stride_px,
                    geo.blit_origin_x,
                    geo.origin_y - window_y0,
                    geo.scale,
                    ARDU_FG,
                    ARDU_BG,
                );
                true
            }
            ActiveGame::Balmung(live) => {
                let geo = crate::balmung::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    crate::balmung::renderer::NATIVE_W,
                    crate::balmung::renderer::VISIBLE_H,
                );
                let target = crate::balmung::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                };
                live.draw(target, back_idx);
                true
            }
            ActiveGame::JustOneBoss(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let job_native_h = (display_h - geo.origin_y) / geo.scale;
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: job_native_h,
                };
                live.draw(target, &self.persisted.just_one_boss);
                true
            }
            ActiveGame::PicoZelda(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                true
            }
            ActiveGame::BloodMoon(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                true
            }
            ActiveGame::FissureBlade(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                true
            }
            ActiveGame::Mario(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(
                    dst,
                    stride_px,
                    strip_height,
                    window_y0,
                    display_w,
                    geo.origin_x,
                    geo.origin_y,
                    geo.scaled_w,
                    geo.scaled_h,
                );
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst,
                    stride_px,
                    origin_x: geo.origin_x,
                    origin_y: geo.origin_y - window_y0,
                    scale: geo.scale,
                    crop_x: geo.crop_x,
                    native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                true
            }
            ActiveGame::Cryomancer(live) => {
                let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
                draw_letterbox_borders_windowed(dst, stride_px, strip_height, window_y0, display_w, geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);
                let target = crate::pico8::renderer::ScreenTarget {
                    buf: dst, stride_px, origin_x: geo.origin_x, origin_y: geo.origin_y - window_y0,
                    scale: geo.scale, crop_x: geo.crop_x, native_h: crate::pico8::renderer::NATIVE_H,
                };
                live.draw(target);
                true
            }
            _ => false,
        }
    }
}

/// RGB565 White/Black, big-endian, as `blit_to_rgb565` expects — this
/// crate's own encoding, not derived from any display type.
const ARDU_FG: [u8; 2] = 0xFFFFu16.to_be_bytes();
const ARDU_BG: [u8; 2] = 0x0000u16.to_be_bytes();

/// Fills the black letterbox borders around a scaled+cropped game
/// viewport in `dst`'s raw RGB565 bytes. Shared by Celeste/Celeste2/
/// Arduventure's `draw_raw` arms above — same 4-rect (top/bottom/left/
/// right) shape, just different resolved geometry.
#[allow(clippy::too_many_arguments)]
fn draw_letterbox_borders(
    dst: &mut [u8],
    stride_px: usize,
    display_w: i32,
    display_h: i32,
    origin_x: i32,
    origin_y: i32,
    scaled_w: i32,
    scaled_h: i32,
) {
    let stride_bytes = stride_px * 2;
    let mut fill_rect = |x0: i32, y0: i32, w: i32, h: i32| {
        let x0 = x0.max(0);
        let w = w.min(display_w - x0).max(0);
        if w == 0 {
            return;
        }
        for y in y0.max(0)..(y0 + h).min(display_h) {
            let row_start = y as usize * stride_bytes + x0 as usize * 2;
            let row_end = row_start + w as usize * 2;
            if let Some(row) = dst.get_mut(row_start..row_end) {
                row.fill(0); // RGB565 black
            }
        }
    };
    fill_rect(0, 0, display_w, origin_y); // top
    fill_rect(
        0,
        origin_y + scaled_h,
        display_w,
        display_h - origin_y - scaled_h,
    ); // bottom
    fill_rect(0, origin_y, origin_x, scaled_h); // left
    fill_rect(
        origin_x + scaled_w,
        origin_y,
        display_w - origin_x - scaled_w,
        scaled_h,
    ); // right
}

/// Strip-mode variant of [`draw_letterbox_borders`]: `dst` is a strip
/// buffer covering rows `[window_y0, window_y0 + strip_height)`. Fills
/// the same four border rectangles, but coordinates are translated to
/// strip-local space and clipped to `[0, strip_height)`.
#[allow(clippy::too_many_arguments)]
fn draw_letterbox_borders_windowed(
    dst: &mut [u8],
    stride_px: usize,
    strip_height: usize,
    window_y0: i32,
    display_w: i32,
    origin_x: i32,
    origin_y: i32,
    scaled_w: i32,
    scaled_h: i32,
) {
    let strip_h = strip_height as i32;
    let stride_bytes = stride_px * 2;
    let mut fill_rect = |x0: i32, y0_global: i32, w: i32, h: i32| {
        let x0 = x0.max(0);
        let w = w.min(display_w - x0).max(0);
        if w == 0 {
            return;
        }
        let y0_local = (y0_global - window_y0).max(0);
        let y1_local = (y0_global + h - window_y0).min(strip_h);
        for y in y0_local..y1_local {
            let row_start = y as usize * stride_bytes + x0 as usize * 2;
            let row_end = row_start + w as usize * 2;
            if let Some(row) = dst.get_mut(row_start..row_end) {
                row.fill(0); // RGB565 black
            }
        }
    };
    fill_rect(0, 0, display_w, origin_y); // top
    fill_rect(
        0,
        origin_y + scaled_h,
        display_w,
        display_w, // large enough to cover remaining bottom
    ); // bottom
    fill_rect(0, origin_y, origin_x, scaled_h); // left
    fill_rect(
        origin_x + scaled_w,
        origin_y,
        display_w - origin_x - scaled_w,
        scaled_h,
    ); // right
}

#[cfg(test)]
mod enter_game_tests {
    use super::*;

    /// Regression test for the crash fixed alongside
    /// `active_game_size_is_known_and_bounded` (see that test's doc
    /// comment): `enter_game(Balmung)` must actually run
    /// `BalmungLive::start` (via the `&mut self.active` reference in
    /// `enter_game`, not a pre-move local) — checked here by a real
    /// observable effect only `start` produces (`GameSession::new`
    /// leaves every mob slot `delete: true`; only `start`'s
    /// `spawn_mobs` call populates any). If this ever breaks again
    /// (e.g. someone re-inlines `start()` into `new()`), Balmung would
    /// load into a world with no mobs at all — not a hang, but a
    /// silent, wrong-feeling bug, which is exactly the kind of thing
    /// worth locking in a test for after a hard-to-diagnose crash.
    #[test]
    fn entering_balmung_actually_starts_the_session() {
        let mut host = GamesHost::new();
        host.enter_game(GameId::Balmung, 0);
        let ActiveGame::Balmung(live) = &host.active else {
            panic!("expected ActiveGame::Balmung after enter_game(Balmung)");
        };
        assert!(
            live.session().mobs.iter().any(|m| !m.delete),
            "start() must have spawned at least one mob"
        );
    }

    #[test]
    fn raw_game_content_rows_exclude_letterbox_bars() {
        let mut host = GamesHost::new();

        host.enter_game(GameId::Ardynia, 0);
        assert_eq!(host.content_rows(240, 320), Some((96, 224)));

        host.enter_game(GameId::Balmung, 0);
        assert_eq!(host.content_rows(240, 320), Some((72, 248)));
    }
}

#[cfg(test)]
mod size_diag_tests {
    /// `ActiveGame` is a plain (non-`Box`ed) enum, so its size is its
    /// largest variant's size — currently `FissureBladeGame` (~49 KB:
    /// EntityPool 240 × 64 B = 15 KB, World maps 17 KB, ParticlePool
    /// 11 KB, PlayerData ~76 B, misc). `BalmungLive` (~49 KB) is
    /// similar. For comparison, `ArdyniaLive` is ~1.8 KB.
    ///
    /// `PlayerData` is held by `FissureBladeGame` directly (not in
    /// `EntityKind`) to keep `Entity` small; `BossData` stays in the
    /// pool (removing it saves negligible space vs. the refactor cost).
    ///
    /// TODO: investigate BalmungLive's ~49 KB footprint — it may have
    /// similar opportunities to reduce its largest data structures.
    ///
    /// This matters because `ActiveGame` is embedded directly (not
    /// boxed) in `GamesHost`, itself a field of `UiRenderer` — a local
    /// held across `.await` points in `display_task`, so this size is
    /// baked into that task's statically-sized future. A crash
    /// investigation (see `project-balmung-draw-side-effects` memory)
    /// found that constructing this value through a named local (rather
    /// than directly into its final resting place) causes a silent
    /// freeze on real hardware — this test exists so the size is
    /// visible and doesn't silently grow further without notice.
    #[test]
    fn active_game_size_is_known_and_bounded() {
        let size = core::mem::size_of::<super::ActiveGame>();
        assert!(
            size < 54_000,
            "ActiveGame grew to {size} bytes (was ~50 KB, FissureBladeGame and BalmungLive are similar in size) — see this test's own doc comment"
        );
    }
}
