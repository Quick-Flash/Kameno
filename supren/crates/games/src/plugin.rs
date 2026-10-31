/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game traits and shared data types.
//!
//! [`CoreGame`]: Inner-game contract — implemented by the core gameplay
//! type (e.g. `Snake`, `TetrisSession`). Handles input, ticking, and
//! freeze/score detection for the gameplay loop only; no persistent state.
//!
//! [`GamePlugin`]: Outer-session contract — implemented by the `*Live`
//! session wrapper (e.g. `SnakeLive`). Covers the full lifecycle including
//! menus, options, scores, save data, and rendering. Generated dispatch in
//! `define_games!` calls these methods; no per-game match arms needed.
//!
//! [`GameData<G>`]: Unified persistent-data container for a session type
//! `G: GamePlugin`. Holds options (with snapshot/restore cancel semantics),
//! scores, and save data — one instance per game in `PersistedGames`.

use crate::GameId;
use crate::input::GameControls;
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;
use supren_render::{PixelRow, fill_rect_rows};

pub(crate) use supren_render::InPlaceSlot;

/// Writes a struct field by field at `$dest` (`*mut $ty`), so large sessions
/// are built in place without a whole-struct temporary. Fields after
/// `in_place` are left for the caller to initialize. Adding a field to `$ty`
/// without listing it fails to compile.
///
/// Must be used inside `unsafe`: `$dest` must be valid for writes and
/// aligned.
macro_rules! init_fields {
    ($dest:expr, $ty:ident { $($field:ident: $value:expr),* $(,)? } in_place { $($rest:ident),* $(,)? }) => {{
        let dest: *mut $ty = $dest;
        $( core::ptr::addr_of_mut!((*dest).$field).write($value); )*
        let _every_field_listed = |$ty { $($field: _,)* $($rest: _,)* }: $ty| {};
    }};
}
pub(crate) use init_fields;

// ── Types fed into / returned from the trait ────────────────────────

/// What a game needs from the framework to create a session.
#[derive(Copy, Clone)]
pub struct SessionContext {
    /// Current wall-clock time, for physics / timing (gravity, lock delay, etc.).
    pub now_ms: u64,
    /// RNG seed for this run. By default the framework sets this to `now_ms` so
    /// each new run is unique; a future "pick your seed" feature will override it
    /// without touching `now_ms` so timing stays correct.
    pub seed: u64,
}

/// What the game tells the framework after handling input or a tick.
pub enum GameRequest {
    /// Nothing special — game continues.
    None,
    /// Game ended with a final score for the leaderboard.
    GameOver(ScoreEntry),
    /// Close the current overlay/menu and resume gameplay.
    Resume,
    /// Abandon the current run, back to this game's own title screen.
    Restart,
    /// Leave this game entirely, back to the games list.
    Quit,
    /// Return to this game's own start menu (the shared `GameMenu` page) —
    /// for "standard" games that have one, as opposed to `Quit`'s "leave
    /// to the games list" for self-managed games without a start menu.
    OpenMenu,
    /// Open the save-slot picker in this mode. The framework owns save-slot
    /// storage and the picker's own navigation (shared, flash-backed) — the
    /// game only asks for it to be shown.
    OpenSaveUi(SaveUiMode),
    /// Play a sound cue. No backend yet — DFPlayer is being replaced, so
    /// this is purely the interface, treated as a no-op by the framework
    /// until real audio lands. Lets game code be written against it now.
    PlaySound(u16),
}

/// One short audio event emitted by an active game.
///
/// Events cross the games/firmware boundary after simulation, never from a
/// draw call. The firmware decides how to render and mix them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameAudioEvent {
    Mario(crate::mario::audio::Command),
    /// Active game ended. Stop its generated voices without affecting SD
    /// music playback.
    StopGameAudio,
    CryomancerSfx(u8),
    CryomancerMusic {
        track: i16,
        fade: i16,
        mask: i16,
    },
    FissureBladeSfx(u8),
    FissureBladeMusic(i16),
    HotWaxSfx(u8),
    HotWaxMusic(i16),
    JustOneBossSfx(u8),
    JustOneBossMusic(i16),
    CursedFlailSfx(u8),
    CursedFlailMusic(i16),
    PicoZeldaSfx(u8),
    Pico2048Sfx(u8),
    Pico2048Music(i16),
    PicoCheckmateSfx(u8),
    PicoCheckmateMusic(i16),
    Celeste2Sfx {
        bank: u8,
        id: u8,
    },
    Celeste2Music {
        bank: u8,
        track: i16,
    },
    ArdyniaSfx(crate::ardynia::audio::Effect),
    ArduventureMusic(crate::arduventure::SongId),
    CelesteSfx(u8),
    CelesteMusic(i16),
    BloodMoonSfx(u8),
    BloodMoonMusic(i16),
    /// The Game Boy stream started: wakes the mixer, which then plays it
    /// for as long as it streams.
    GameBoyStream,
    /// NES APU stream started; samples use native 44.1 kHz cadence.
    NesStream,
}

/// Which save-slot flow the save-slot picker overlay is showing — reached
/// from a game's own pause menu (Save) or title screen (Load).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveUiMode {
    Save,
    Load,
}

/// Bookkeeping for a game whose `GamePlay` redraw incrementally recolors
/// just the moved head/tail cells (a per-step `stamp` counter) instead of
/// repainting the whole board every frame — shared shape for Snake and
/// Uncle Worm. `T` is the (x, y) cell-coordinate type. Framework-side
/// render-gating state, not game logic, but it's plain data (no hardware
/// dependency) and lives inside the game struct alongside everything else
/// scoped to one session's lifetime.
pub struct IncrementalRedraw<T> {
    /// Forces one full repaint (e.g. right after a fresh session starts).
    pub needs_full: bool,
    pub prev_tail: T,
    pub prev_len: usize,
    pub prev_stamp: u32,
}

impl<T: Default> Default for IncrementalRedraw<T> {
    #[no_panic]
    fn default() -> Self {
        Self {
            needs_full: true,
            prev_tail: T::default(),
            prev_len: 0,
            prev_stamp: 0,
        }
    }
}

// ── CoreGame — inner gameplay contract ───────────────────────────────

/// Inner gameplay contract — implemented by the core game type
/// (e.g. `Snake`, `TetrisSession`).
///
/// Covers only the in-play gameplay loop: input, ticking, freeze/score
/// detection. No persistent state — the outer `*Live` session wrapper owns
/// options, scores, and save data via [`GameData`] and implements
/// [`GamePlugin`].
pub trait CoreGame: Sized {
    /// Unique identifier used by the framework for routing.
    const ID: GameId;

    /// Per-game options (e.g. grid size, speed). `()` if none.
    type Options: Copy + Default;

    /// Create a new game session from context and game-specific options.
    fn new_session(ctx: SessionContext, opts: &Self::Options) -> Self;

    /// Map controls to game actions each frame.
    ///
    /// Returns `(changed, request)`:
    /// - `changed`: whether the display needs updating
    /// - `request`: any framework-level action the game wants
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest);

    /// Advance time-based state (gravity, timers, etc.). Called every
    /// frame with the current timestamp.
    fn tick(&mut self, now_ms: u64) -> (bool, GameRequest);

    /// Is the game in a frozen state (game over, sprint done, etc.)?
    fn is_frozen(&self) -> bool;

    /// Compact fingerprint of visual state for render-gating.
    /// `now_ms` is the current wall-clock time for time-dependent
    /// components (e.g. Tetris blink/pulse, Minesweeper timer).
    fn visual_key(&self, now_ms: u64) -> u64;

    /// Extract the final score exactly once after game-over.
    fn take_game_over_score(&mut self) -> Option<ScoreEntry>;
}

/// The subset of [`CoreGame`] usable as a trait object (`&dyn GameFrame`).
/// `CoreGame` itself can't be object-safe: `new_session` returns `Self`
/// and `Options` differs per game. But the per-frame queries the renderer
/// needs — frozen state, visual fingerprint — take no `Self`-shaped
/// arguments, so they can be. Every `CoreGame` implementor gets this for
/// free via the blanket impl; nothing needs to implement it directly.
pub trait GameFrame {
    /// See [`CoreGame::is_frozen`].
    fn is_frozen(&self) -> bool;
    /// See [`CoreGame::visual_key`].
    fn visual_key(&self, now_ms: u64) -> u64;
}

impl<T: CoreGame> GameFrame for T {
    #[no_panic]
    fn is_frozen(&self) -> bool {
        CoreGame::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        CoreGame::visual_key(self, now_ms)
    }
}

// ── StripBuf ─────────────────────────────────────────────────────────

/// One strip of the display, handed to [`GamePlugin::draw_raw`] by the
/// strip renderer.
///
/// The strip covers screen rows `[window_y0, window_y0 + rows.len())`,
/// so a game drawing at screen row `y` writes to `rows[y - window_y0]`.
/// `display_w`/`display_h` are the full screen size — games resolve their
/// own letterbox geometry from those, not from the strip's dimensions.
pub struct StripBuf<'a> {
    /// This strip's rows of packed RGB444 pixels.
    pub rows: &'a mut [PixelRow],
    /// Screen-space Y of this strip's first row.
    pub window_y0: i32,
    /// Full display width in pixels.
    pub display_w: i32,
    /// Full display height in pixels.
    pub display_h: i32,
    /// Ping-pong back-buffer index, for games that track per-buffer damage.
    pub back_idx: usize,
}

impl StripBuf<'_> {
    /// Fills the black letterbox borders around a scaled game viewport,
    /// clipped to this strip. The viewport is the screen-space rectangle
    /// `(origin_x, origin_y, scaled_w, scaled_h)`; everything outside it
    /// that falls inside this strip is filled with black.
    #[no_panic]
    pub fn letterbox(&mut self, origin_x: i32, origin_y: i32, scaled_w: i32, scaled_h: i32) {
        let (w, h) = (self.display_w, self.display_h);
        let y0 = self.window_y0;
        let right = origin_x + scaled_w;
        let bottom = origin_y + scaled_h;
        let mut fill = |x0: i32, x1: i32, top: i32, bot: i32| {
            fill_rect_rows(self.rows, x0, x1.min(w), top - y0, bot - y0, [0; 2]);
        };
        fill(0, w, 0, origin_y); // top
        fill(0, w, bottom, bottom + h); // bottom
        fill(0, origin_x, origin_y, bottom); // left
        fill(right, w, origin_y, bottom); // right
    }
}

/// White/black RGB444, big-endian — the foreground/background pair the
/// 1-bit Arduboy ports (Arduventure, Ardynia) blit through. This crate's
/// own byte encoding, not derived from any display type.
pub const MONO_FG: [u8; 2] = 0x0FFFu16.to_be_bytes();
/// See [`MONO_FG`].
pub const MONO_BG: [u8; 2] = 0x0000u16.to_be_bytes();

/// Blits a paged 1-bit framebuffer (Arduboy/SSD1306 layout: byte
/// `x + page * width` holds column `x` of rows `page * 8 ..= page * 8 + 7`,
/// LSB on top) into `rows`, upscaled by `scale`, with its top-left at
/// `(origin_x, origin_y)` relative to `rows[0]`. Only rows inside `rows`
/// are visited. A negative `origin_x` must be a multiple of `scale`
/// (whole cropped columns), as the fit geometries produce.
#[no_panic]
#[allow(clippy::too_many_arguments)]
pub fn blit_mono_rows(
    rows: &mut [PixelRow],
    src: &[u8],
    width: usize,
    origin_x: i32,
    origin_y: i32,
    scale: i32,
    fg: [u8; 2],
    bg: [u8; 2],
) {
    let scale = scale.max(1);
    let dst_x = origin_x.max(0) as usize;
    let skip = ((dst_x as i32 - origin_x) / scale) as usize;
    // Rows repeated by the upscale copy the row above instead of decoding
    // the source again.
    let mut previous: Option<(usize, &PixelRow)> = None;
    for (y, row) in rows.iter_mut().enumerate() {
        let native_y = y as i32 - origin_y;
        if native_y < 0 {
            continue;
        }
        let sy = (native_y / scale) as usize;
        match previous {
            Some((previous_sy, above)) if previous_sy == sy => *row = *above,
            _ => {
                let start = sy / 8 * width;
                let Some(src_row) = src.get(start..start + width) else {
                    break;
                };
                let bit = sy % 8;
                for (index, &byte) in src_row.iter().skip(skip).enumerate() {
                    let x = dst_x + index * scale as usize;
                    supren_render::raw_pixels::fill_row(
                        row,
                        x,
                        x + scale as usize,
                        if (byte >> bit) & 1 != 0 { fg } else { bg },
                    );
                }
            }
        }
        previous = Some((sy, row));
    }
}

// ── DirtyRegions ─────────────────────────────────────────────────────

/// Strip render regions that changed this frame. Each element is an
/// optional `(top_y, bottom_y)` row band that the strip renderer must
/// repaint. `None` entries are ignored. Three slots cover the common
/// cases: head move, tail move, and a full-screen invalidation.
pub type DirtyRegions = [Option<(i32, i32)>; 3];

// ── GameData<G> ──────────────────────────────────────────────────────

/// Unified persistent-data container for a session type `G: GamePlugin`.
///
/// Holds all three categories of per-game persisted state:
/// - `options` — wrapped in [`Persisted`] for snapshot/restore cancel
///   semantics in the options menu.
/// - `scores` — high-score table or equivalent; written to flash when
///   [`mark_scores_dirty`](Self::mark_scores_dirty) is called.
/// - `save` — progress / save-slot data; written to flash when
///   [`mark_save_dirty`](Self::mark_save_dirty) is called.
///
/// One `GameData<G>` lives in `PersistedGames` for every registered game
/// regardless of which game is currently active, keeping all persisted
/// state resident and available without a flash read on game entry.
pub struct GameData<G: GamePlugin> {
    /// Options with snapshot/restore cancel semantics.
    pub options: crate::host::Persisted<G::Options>,
    /// High-score table or equivalent.
    pub scores: G::Scores,
    /// Progress / save-slot data.
    pub save: G::Save,
    scores_dirty: bool,
    save_dirty: bool,
}

impl<G: GamePlugin> Default for GameData<G> {
    #[no_panic]
    fn default() -> Self {
        Self {
            options: crate::host::Persisted::new(),
            scores: G::Scores::default(),
            save: G::Save::default(),
            scores_dirty: false,
            save_dirty: false,
        }
    }
}

impl<G: GamePlugin> GameData<G> {
    /// Mark scores as needing a flash write. Call after updating
    /// `self.scores` in place (e.g. via `scores.submit(entry)`).
    #[no_panic]
    pub fn mark_scores_dirty(&mut self) {
        self.scores_dirty = true;
    }

    /// Mark save data as needing a flash write. Call after mutating
    /// `self.save`.
    #[no_panic]
    pub fn mark_save_dirty(&mut self) {
        self.save_dirty = true;
    }

    /// Take scores for flash persistence if dirty, clearing the flag.
    #[no_panic]
    pub fn take_scores_if_dirty(&mut self) -> Option<G::Scores>
    where
        G::Scores: Clone,
    {
        if self.scores_dirty {
            self.scores_dirty = false;
            Some(self.scores.clone())
        } else {
            None
        }
    }

    /// Take save data for flash persistence if dirty, clearing the flag.
    #[no_panic]
    pub fn take_save_if_dirty(&mut self) -> Option<G::Save>
    where
        G::Save: Clone,
    {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.save.clone())
        } else {
            None
        }
    }
}

// ── GamePlugin — outer session contract ──────────────────────────────

/// Outer session contract — implemented by the `*Live` session wrapper
/// (e.g. `SnakeLive`, `TetrisLive`).
///
/// Covers the full game lifecycle: menus, options, gameplay, pause,
/// scores, initials, save/load, and rendering. The `define_games!` macro
/// generates `GamesHost` dispatch that calls these methods, eliminating
/// all per-game match arms in the framework.
///
/// # Associated types
///
/// Use `()` for absent data categories — `()` serializes to 0 bytes in
/// postcard, so phantom flash key slots are allocated but never written.
pub trait GamePlugin: Sized {
    /// Constructor stack estimate; default allows two whole-session temporaries.
    /// In-place overrides require release call-chain and disassembly checks.
    const SESSION_ENTRY_STACK_BYTES: usize = core::mem::size_of::<Self>() * 2;
    /// UI display name, e.g. `"Snake"`.
    const DISPLAY_NAME: &'static str;
    /// Scores-page header and formatting metadata.
    const SCORES_META: crate::ScoresMeta;
    /// Start-menu row kinds. Empty slice for self-managed games (those
    /// that go straight to their own title screen inside `GamePlay`).
    const MENU_ITEMS: &'static [crate::MenuItemKind];
    /// The session RAM code image this game's code runs from, loaded before
    /// the session starts (`crate::ram_code`). A game whose code calls into
    /// an image must name it here.
    const RAM_CODE: Option<crate::ram_code::RamCode> = None;

    /// Per-game options (e.g. grid size, speed). `()` if none.
    type Options: Copy + Default;
    /// High-score table or equivalent. `()` if none.
    type Scores: Clone + Default;
    /// Save-slot / progress data. `()` if none.
    type Save: Clone + Default;

    /// Construct a new live session from context and persisted data.
    /// Called by `enter_game` when the user enters this game.
    fn new_session(ctx: SessionContext, data: &GameData<Self>) -> Self;

    /// Initialize a session in host-owned storage. Large sessions override
    /// this to initialize fields separately without a whole-session temporary.
    ///
    /// # Safety
    /// Caller provides valid, aligned, writable storage for Self containing no
    /// live value. Implementation must initialize every field before returning
    /// and must not form references to uninitialized fields. If it unwinds,
    /// implementation must clean up any partially initialized owned resources.
    #[inline(never)]
    #[no_panic]
    unsafe fn init_session(destination: *mut Self, ctx: SessionContext, data: &GameData<Self>) {
        unsafe { destination.write(Self::new_session(ctx, data)) };
    }

    /// Initialize session through a safe value move when in-place construction
    /// is not needed by the game.
    #[inline(never)]
    #[no_panic]
    fn initialize_session(
        slot: &mut InPlaceSlot<Self>,
        ctx: SessionContext,
        data: &GameData<Self>,
    ) {
        if let Some(code) = Self::RAM_CODE {
            crate::ram_code::load(code);
        }
        // SAFETY: this method owns the empty slot and initializer fully writes it.
        unsafe { slot.initialize(|destination| Self::init_session(destination, ctx, data)) };
    }

    /// Optional post-construction hook — called once after `new_session`
    /// for games that need a separate start step (replaces the Balmung
    /// special-case in the old `enter_game`).
    #[no_panic]
    fn post_start(&mut self) {}

    /// Once-per-frame draw preparation, called before the strip loop begins.
    ///
    /// Strip rendering calls [`draw_raw`](Self::draw_raw) / [`draw`](Self::draw)
    /// once per strip, so any side-effecting render work — advancing particle
    /// or cloud positions, rendering into an internal framebuffer, computing a
    /// per-frame damage cache — must happen here instead, exactly once.
    #[no_panic]
    fn prepare_draw(&mut self) {}

    /// Process one frame of button/encoder input. Returns whether the
    /// display needs updating and any framework-level action.
    fn handle_input(&mut self, c: &GameControls, data: &mut GameData<Self>) -> (bool, GameRequest);

    /// Advance time-based state for the current frame.
    fn tick(&mut self, now_ms: u64, data: &mut GameData<Self>) -> GameRequest;

    /// Drains one audio event produced by simulation. Called until empty once
    /// per UI frame, before strip rendering begins.
    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        None
    }

    /// True when the session is in a frozen end-state (game over, sprint
    /// complete, etc.) and awaiting a post-game action from the player.
    fn is_frozen(&self) -> bool;

    /// Compact fingerprint of visual state for render-gating.
    /// The framework skips rendering when this hasn't changed between frames.
    fn visual_key(&self, now_ms: u64) -> u64;

    /// Monotonic frame/change counter incremented whenever game state
    /// advances. The strip renderer uses this to detect dirty regions.
    fn stamp(&self) -> u32;

    /// The screen-row viewport that the game draws into, as `(first_row,
    /// last_row_exclusive)` in display-pixel coordinates. `None` means the
    /// game occupies the full screen (default).
    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let _ = (display_w, display_h);
        None
    }

    /// Which strip row bands changed this frame (for incremental repaints).
    /// `display_h` is the physical screen height in pixels; used by games
    /// whose viewport geometry depends on it. Default: no dirty-band info.
    #[no_panic]
    fn dirty_regions(&mut self, display_h: i32) -> DirtyRegions {
        let _ = display_h;
        [None, None, None]
    }

    /// True if the game requires a single (non-ping-pong) display buffer.
    #[no_panic]
    fn wants_single_buffer(&self) -> bool {
        false
    }

    /// Preferred simulation and display rate in millihertz while this game is
    /// active. `None` keeps the user-selected frame rate.
    #[no_panic]
    fn preferred_frame_rate_millihz(&self) -> Option<u32> {
        None
    }

    /// Render the current frame into a [`DrawTarget`]. Returns `true` when the
    /// draw was handled, `false` for raw-framebuffer games (caller uses
    /// [`draw_raw`](Self::draw_raw) instead). Default implementation returns
    /// `false`, so raw-only games do not need to override this method.
    #[no_panic]
    fn draw<D>(
        &mut self,
        target: &mut D,
        needs_full: bool,
        back_idx: usize,
        data: &GameData<Self>,
    ) -> bool
    where
        D: embedded_graphics::draw_target::DrawTarget<Color = supren_render::Rgb444>
            + supren_render::RawPixelBytes,
    {
        let _ = (target, needs_full, back_idx, data);
        false
    }

    /// Render this frame's strip into packed RGB444 bytes — the path used by
    /// games that blit directly (PICO-8 games, mono Arduboy ports, Balmung)
    /// rather than going through `embedded_graphics` primitives.
    ///
    /// Returns `true` if the game handled the draw. Default returns `false`,
    /// so `DrawTarget`-path games do not need to override this.
    ///
    /// Called once per strip per frame. Anything that must happen exactly
    /// once per frame belongs in [`prepare_draw`](Self::prepare_draw).
    #[no_panic]
    fn draw_raw(&mut self, buf: StripBuf<'_>, data: &GameData<Self>) -> bool {
        let _ = (buf, data);
        false
    }
}

#[cfg(test)]
mod session_storage_tests {
    use crate::input::{ButtonAction, EncoderAction};
    extern crate std;
    use super::*;
    use core::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn shared_menu_controls_match_firmware_navigation() {
        let clockwise = GameControls {
            encoder: EncoderAction::ClockwiseDetent,
            ..GameControls::default()
        };
        assert!(clockwise.menu_next());
        assert!(!clockwise.menu_previous());

        let confirm = GameControls {
            center: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert!(confirm.confirm_pressed());

        let cancel = GameControls {
            back: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert!(cancel.cancel_pressed());
    }

    struct Tracked(&'static AtomicU32);
    impl Drop for Tracked {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    impl GamePlugin for Tracked {
        const DISPLAY_NAME: &'static str = "test";
        const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
            header: b"",
            sub_unit: "",
            show_level: false,
        };
        const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
        type Options = ();
        type Scores = ();
        type Save = Option<&'static AtomicU32>;
        fn new_session(ctx: SessionContext, data: &GameData<Self>) -> Self {
            assert_ne!(ctx.seed, u64::MAX, "constructor failure");
            Self(data.save.unwrap())
        }
        fn handle_input(
            &mut self,
            _: &GameControls,
            _: &mut GameData<Self>,
        ) -> (bool, GameRequest) {
            (false, GameRequest::None)
        }
        fn tick(&mut self, _: u64, _: &mut GameData<Self>) -> GameRequest {
            GameRequest::None
        }
        fn is_frozen(&self) -> bool {
            false
        }
        fn visual_key(&self, _: u64) -> u64 {
            0
        }
        fn stamp(&self) -> u32 {
            0
        }
    }

    #[test]
    fn session_storage_drops_only_completed_construction() {
        static DROPS: AtomicU32 = AtomicU32::new(0);
        let data = GameData::<Tracked> {
            save: Some(&DROPS),
            ..Default::default()
        };
        drop(unsafe { InPlaceSlot::<Tracked>::empty() });
        assert_eq!(DROPS.load(Ordering::Relaxed), 0);

        let mut slot = unsafe { InPlaceSlot::<Tracked>::empty() };
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            slot.initialize(|destination| {
                Tracked::init_session(
                    destination,
                    SessionContext {
                        now_ms: 0,
                        seed: u64::MAX,
                    },
                    &data,
                )
            });
        }));
        assert!(failed.is_err());
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = &*slot;
            }))
            .is_err()
        );
        assert_eq!(DROPS.load(Ordering::Relaxed), 0);

        unsafe {
            slot.initialize(|destination| {
                Tracked::init_session(destination, SessionContext { now_ms: 0, seed: 0 }, &data)
            });
        }
        let second = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            slot.initialize(|destination| {
                Tracked::init_session(destination, SessionContext { now_ms: 0, seed: 0 }, &data)
            });
        }));
        assert!(second.is_err());
        assert_eq!(DROPS.load(Ordering::Relaxed), 0);
        drop(slot);
        assert_eq!(DROPS.load(Ordering::Relaxed), 1);
    }
}

#[cfg(test)]
mod blit_mono_tests {
    extern crate std;
    use super::*;
    use supren_render::STRIP_WIDTH;

    /// The per-pixel blit `blit_mono_rows` replaced, over a byte buffer.
    #[allow(clippy::too_many_arguments)]
    fn reference(
        dst: &mut [u8],
        src: &[u8],
        width: usize,
        origin_x: i32,
        origin_y: i32,
        scale: i32,
        fg: [u8; 2],
        bg: [u8; 2],
    ) {
        for page in 0..src.len() / width {
            for x in 0..width {
                let byte = src[x + page * width];
                for bit in 0..8 {
                    let color = if (byte >> bit) & 1 != 0 { fg } else { bg };
                    for dy in 0..scale {
                        let y = origin_y + (page * 8 + bit) as i32 * scale + dy;
                        for dx in 0..scale {
                            let px = origin_x + x as i32 * scale + dx;
                            if y < 0 || px < 0 || px >= STRIP_WIDTH as i32 {
                                continue;
                            }
                            let i = (y as usize * STRIP_WIDTH + px as usize) * 2;
                            if i + 1 < dst.len() {
                                dst[i..i + 2].copy_from_slice(&color);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn matches_per_pixel_blit_across_strips_crop_and_scale() {
        let src: std::vec::Vec<u8> = (0..128 * 8).map(|i| (i * 37 % 251) as u8).collect();
        let (fg, bg) = ([0x0F, 0xFE], [0x01, 0x02]);
        for (origin_x, origin_y, scale) in [(-8, 32, 2), (0, 0, 1), (56, -5, 1), (-6, 10, 3)] {
            const H: usize = 320;
            let mut expected = std::vec![0u8; STRIP_WIDTH * H * 2];
            for pixel in expected.as_chunks_mut::<2>().0 {
                *pixel = 0x555u16.to_be_bytes();
            }
            reference(&mut expected, &src, 128, origin_x, origin_y, scale, fg, bg);
            let mut actual = std::vec![[[0x55u8; 3]; (STRIP_WIDTH) / 2]; H];
            for y0 in (0..H).step_by(32) {
                blit_mono_rows(
                    &mut actual[y0..y0 + 32],
                    &src,
                    128,
                    origin_x,
                    origin_y - y0 as i32,
                    scale,
                    fg,
                    bg,
                );
            }
            let packed: std::vec::Vec<u8> = expected
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[a, b, c, d]| {
                    let r0 = a & 15;
                    let g0 = b >> 4;
                    let b0 = b & 15;
                    let r1 = c & 15;
                    let g1 = d >> 4;
                    let b1 = d & 15;
                    [r0 << 4 | g0, b0 << 4 | r1, g1 << 4 | b1]
                })
                .collect();
            assert!(
                actual.as_flattened().as_flattened() == &packed[..],
                "{origin_x},{origin_y},{scale}"
            );
        }
    }
}

/// Test helpers for drawing into strip-shaped rows from native-resolution
/// tests.
#[cfg(test)]
pub(crate) mod test_rows {
    use supren_render::PixelRow;

    pub fn pixels(rows: &[PixelRow]) -> impl Iterator<Item = [u8; 2]> + '_ {
        rows.iter().flat_map(|row| {
            (0..supren_render::STRIP_WIDTH)
                .map(move |x| supren_render::raw_pixels::read_color_bytes(row, x))
        })
    }
}
