/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Just One Boss — a Rust port of the PICO-8 game by Ayla~Nonsense
//! (formerly Bridgs).
//!
//! A single-screen boss duel where the player moves on an 8×5 grid,
//! fighting a magic mirror boss through 5 phases of escalating attack
//! patterns. Features a hard mode, score multiplier, timer tracking,
//! and high score persistence.
//!
//! Reuses the [`Pico8`] trait, renderer, and math helpers from the
//! Celeste Classic port. Game-specific data (full 128×128 sprite sheet,
//! sprite flags, map) lives in [`data`].

pub mod boss;
pub mod boss_patterns;
pub mod data;
pub mod drawing;
pub mod entity;
pub mod game_flow;
pub mod movement;
pub mod player;
pub mod plugin;
pub mod promise;
pub mod session;
pub mod supporting_entities;
pub mod title_menu;

use crate::pico8::Pico8;
use crate::pico8::math::Pico8Rng;
use crate::pico8::renderer::Pico8State;
use supren_no_panic::no_panic;

use entity::{EntityIdx, EntityPool};
use promise::{PromiseIdx, PromisePool};

// ── Constants ───────────────────────────────────────────────────────────

/// PICO-8 screen dimensions.
pub const SCREEN_W: i32 = 128;
pub const SCREEN_H: i32 = 128;

/// Maximum number of live entities.
pub const MAX_ENTITIES: usize = 128;

/// Maximum number of active promises.
pub const MAX_PROMISES: usize = 128;

/// Game runs at 30 fps (standard PICO-8).
pub const TARGET_FPS: u32 = 30;
pub const FRAME_MS: u64 = 1000 / TARGET_FPS as u64;

// ── Game state ──────────────────────────────────────────────────────────

/// Top-level game struct.
#[allow(dead_code)]
pub struct JustOneBossGame {
    pub rng: Pico8Rng,
    pub pico8: Pico8State,

    // ── Entities ────────────────────────────────────────────────────
    pub entities: EntityPool,

    // ── Promises ─────────────────────────────────────────────────────
    pub promises: PromisePool,

    // ── Named entity references ─────────────────────────────────────
    pub player: EntityIdx,
    pub player_health: EntityIdx,
    pub player_reflection: EntityIdx,
    pub player_figment: EntityIdx,
    pub boss: EntityIdx,
    pub boss_health: EntityIdx,
    pub boss_reflection: EntityIdx,
    pub curtains: EntityIdx,
    pub title_screen: EntityIdx,

    // ── Timing ──────────────────────────────────────────────────────
    /// Total frames elapsed (for advance() pacing).
    total_frames: u64,
    next_frame_ms: Option<u64>,

    // ── Scene state ─────────────────────────────────────────────────
    pub scene_frame: i32,
    pub freeze_frames: i32,
    pub screen_shake_frames: i32,
    pub timer_seconds: i32,
    pub rainbow_color: i32,
    pub boss_phase: i32,
    pub score: i32,
    pub score_mult: i32,
    pub is_paused: bool,
    pub hard_mode: bool,

    // ── Cart data indices ───────────────────────────────────────────
    pub score_data_index: i32,
    pub time_data_index: i32,

    // ── Input ────────────────────────────────────────────────────────
    pub buttons: u8,
    pub prev_buttons: u8,

    // ── Game over ────────────────────────────────────────────────────
    pub game_over: bool,
    pub game_over_score_taken: bool,
    pub victory_score_taken: bool,
    pub best_score: i32,
    pub best_time_seconds: i32,

    // ── Debug / startup ─────────────────────────────────────────────
    pub starting_phase: i32,
    pub conjure_flowers_counter: i32,
    pub next_reflection_color: i32,

    /// A magic-tile (re)spawn that failed because the fixed-size entity
    /// pool was full at that instant — real PICO-8's Lua table has no
    /// such cap, so the original game has no equivalent failure mode and
    /// no recovery for it either. Without a retry, this is a permanent
    /// dead end: `spawn_magic_tile`'s only caller for the normal 1-4
    /// phase progression is the *previous* tile's own `on_hurt`, so if a
    /// (re)spawn is ever silently dropped, nothing else in the game ever
    /// requeues one — the boss fight soft-locks with no way to damage the
    /// boss again. Retried once per frame (`update()`, after
    /// `filter_finished` frees up any newly-dead slots) until it
    /// succeeds; `None` means no retry is pending.
    pub pending_magic_tile: Option<i32>,
    pub pending_sfx: Option<u8>,
    pub pending_music: Option<i16>,
}

impl JustOneBossGame {
    /// Initialize base state directly in caller-owned session storage.
    /// Runtime construction must not materialize this large fixed-pool game
    /// as a stack temporary.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[inline(never)]
    #[no_panic]
    pub unsafe fn init_base(destination: *mut Self, seed: u32) {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        unsafe {
            core::ptr::addr_of_mut!((*destination).rng).write(rng);
            core::ptr::addr_of_mut!((*destination).pico8).write(Pico8State::new());
            EntityPool::init(core::ptr::addr_of_mut!((*destination).entities));
            PromisePool::init(core::ptr::addr_of_mut!((*destination).promises));
            core::ptr::addr_of_mut!((*destination).player).write(None);
            core::ptr::addr_of_mut!((*destination).player_health).write(None);
            core::ptr::addr_of_mut!((*destination).player_reflection).write(None);
            core::ptr::addr_of_mut!((*destination).player_figment).write(None);
            core::ptr::addr_of_mut!((*destination).boss).write(None);
            core::ptr::addr_of_mut!((*destination).boss_health).write(None);
            core::ptr::addr_of_mut!((*destination).boss_reflection).write(None);
            core::ptr::addr_of_mut!((*destination).curtains).write(None);
            core::ptr::addr_of_mut!((*destination).title_screen).write(None);
            core::ptr::addr_of_mut!((*destination).total_frames).write(0);
            core::ptr::addr_of_mut!((*destination).next_frame_ms).write(None);
            core::ptr::addr_of_mut!((*destination).scene_frame).write(0);
            core::ptr::addr_of_mut!((*destination).freeze_frames).write(0);
            core::ptr::addr_of_mut!((*destination).screen_shake_frames).write(0);
            core::ptr::addr_of_mut!((*destination).timer_seconds).write(0);
            core::ptr::addr_of_mut!((*destination).rainbow_color).write(8);
            core::ptr::addr_of_mut!((*destination).boss_phase).write(0);
            core::ptr::addr_of_mut!((*destination).score).write(0);
            core::ptr::addr_of_mut!((*destination).score_mult).write(0);
            core::ptr::addr_of_mut!((*destination).is_paused).write(false);
            core::ptr::addr_of_mut!((*destination).hard_mode).write(false);
            core::ptr::addr_of_mut!((*destination).score_data_index).write(0);
            core::ptr::addr_of_mut!((*destination).time_data_index).write(1);
            core::ptr::addr_of_mut!((*destination).buttons).write(0);
            core::ptr::addr_of_mut!((*destination).prev_buttons).write(0);
            core::ptr::addr_of_mut!((*destination).game_over).write(false);
            core::ptr::addr_of_mut!((*destination).game_over_score_taken).write(false);
            core::ptr::addr_of_mut!((*destination).victory_score_taken).write(false);
            core::ptr::addr_of_mut!((*destination).best_score).write(0);
            core::ptr::addr_of_mut!((*destination).best_time_seconds).write(0);
            core::ptr::addr_of_mut!((*destination).starting_phase).write(0);
            core::ptr::addr_of_mut!((*destination).conjure_flowers_counter).write(1);
            core::ptr::addr_of_mut!((*destination).next_reflection_color).write(1);
            core::ptr::addr_of_mut!((*destination).pending_magic_tile).write(None);
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(None);
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
        }
    }

    /// Create a new game with the given RNG seed.
    #[no_panic]
    pub fn new(seed: u32) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        Self {
            rng,
            pico8: Pico8State::new(),
            entities: EntityPool::new(),
            promises: PromisePool::new(),
            player: None,
            player_health: None,
            player_reflection: None,
            player_figment: None,
            boss: None,
            boss_health: None,
            boss_reflection: None,
            curtains: None,
            title_screen: None,
            total_frames: 0,
            next_frame_ms: None,
            scene_frame: 0,
            freeze_frames: 0,
            screen_shake_frames: 0,
            timer_seconds: 0,
            rainbow_color: 8,
            boss_phase: 0,
            score: 0,
            score_mult: 0,
            is_paused: false,
            hard_mode: false,
            score_data_index: 0,
            time_data_index: 1,
            buttons: 0,
            prev_buttons: 0,
            game_over: false,
            game_over_score_taken: false,
            victory_score_taken: false,
            best_score: 0,
            best_time_seconds: 0,
            starting_phase: 0,
            conjure_flowers_counter: 1,
            next_reflection_color: 1,
            pending_magic_tile: None,
            pending_sfx: None,
            pending_music: None,
        }
    }

    /// Monotonic frame counter — increments every `update()` call.
    /// Used by the UI layer's render gating to detect visual changes.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.total_frames as u32
    }

    /// PICO-8 `btnp(n)` — button n was just pressed this frame.
    #[inline]
    #[no_panic]
    pub fn btnp(&self, n: u8) -> bool {
        let mask = 1u8 << n;
        (self.buttons & mask) != 0 && (self.prev_buttons & mask) == 0
    }

    /// PICO-8 `btn(n)` — button n is currently held.
    #[inline]
    #[no_panic]
    pub fn btn(&self, n: u8) -> bool {
        (self.buttons & (1u8 << n)) != 0
    }

    /// Initialize the game (equivalent to PICO-8 `_init()`).
    #[no_panic]
    pub fn init(&mut self, _p8: &mut dyn Pico8) {
        self.game_init();
    }

    /// Advance game state by one frame if enough time has passed.
    /// Returns `true` if a tick was consumed.
    #[no_panic]
    pub fn advance(&mut self, p8: &mut dyn Pico8, now_ms: u64) -> bool {
        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_frame_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            self.total_frames += 1;
            self.update(p8);
        }
        self.next_frame_ms = Some(deadline);
        frames > 0
    }

    /// One frame of game logic (equivalent to PICO-8 `_update()`).
    #[no_panic]
    fn update(&mut self, _p8: &mut dyn Pico8) {
        // Build player input from button state
        let player_input = player::PlayerInput {
            btnp: [
                self.btnp(0), // left
                self.btnp(1), // right
                self.btnp(2), // up
                self.btnp(3), // down
            ],
        };

        if self.freeze_frames > 0 {
            self.freeze_frames = decrement_counter(self.freeze_frames);
            // Check inputs during freeze (buffer step direction)
            if self.player.is_some() {
                player::player_check_inputs(self, &player_input);
            }
            self.prev_buttons = self.buttons;
            return;
        }

        // Update timer
        if self.scene_frame % 30 == 0 && !self.is_paused && self.boss_phase > 0 {
            self.timer_seconds = (self.timer_seconds + 1).min(5999);
        }

        // Increment counters
        self.screen_shake_frames = decrement_counter(self.screen_shake_frames);
        self.scene_frame = increment_counter(self.scene_frame);

        // Rainbow color cycle
        self.rainbow_color = (self.scene_frame / 4) % 6 + 8;
        if self.rainbow_color == 13 {
            self.rainbow_color = 14;
        }

        // Update promises
        self.promises.tick();
        self.dispatch_pending_actions();
        self.promises.cleanup();

        let mut frame_entities = [false; MAX_ENTITIES];
        for (idx, _) in self.entities.iter_render_order() {
            frame_entities[idx as usize] = true;
        }

        // Player update (handles input, movement, collision)
        if self.player.is_some() && !self.is_paused {
            player::player_update(self, &player_input);
        }

        // Update entities
        self.update_entities(&frame_entities);

        // Hit detection
        if !self.is_paused {
            let hits = self.entities.detect_hits_in(&frame_entities);
            for &(attacker, victim) in hits.iter() {
                supporting_entities::on_hurt(self, victim, attacker);
            }
        }

        self.dispatch_entity_deaths();

        // Remove finished entities
        self.entities.filter_finished();

        // Retry a magic-tile (re)spawn that previously failed because the
        // entity pool was full — see `pending_magic_tile`'s own doc
        // comment. `filter_finished` just ran, so this is the best chance
        // this frame has of finding a free slot; `spawn_magic_tile` sets
        // the flag again itself if it fails again, so this naturally
        // keeps retrying every frame until it succeeds.
        if let Some(frames) = self.pending_magic_tile.take() {
            self.spawn_magic_tile(frames);
        }

        // Sort entities for rendering
        self.entities.sort_for_render();

        // Save button state for edge detection next frame
        self.prev_buttons = self.buttons;
    }

    /// Per-frame entity update loop.
    /// Mirrors PICO-8: for each entity, call update, apply_velocity,
    /// decrement counters, check frames_to_death.
    #[no_panic]
    fn update_entities(&mut self, frame_entities: &[bool; MAX_ENTITIES]) {
        for i in 0..MAX_ENTITIES as u8 {
            if !frame_entities[i as usize] {
                continue;
            }
            let should_update = self
                .entities
                .get(i)
                .map(|e| !e.finished && (!self.is_paused || e.is_pause_immune))
                .unwrap_or(false);

            if !should_update {
                continue;
            }

            // Decrement default_counter, pass "reached zero" flag to update
            let counter_reached_zero;
            {
                let e = self.entities.get_mut(i).unwrap();
                counter_reached_zero = decrement_counter_prop(&mut e.default_counter);
            }

            let ur = supporting_entities::update_entity(self, i, counter_reached_zero);
            let skip_velocity = ur.skip_velocity;

            // `update_entity` may have torn down the entity pool (e.g. a
            // game-over/title screen retry resets entities down to just
            // curtains+title), removing entity `i` itself mid-update.
            if let Some(e) = self.entities.get_mut(i) {
                if !skip_velocity {
                    e.apply_velocity();
                }
                decrement_counter_prop(&mut e.invincibility_frames);
                e.frames_alive = increment_counter(e.frames_alive);
                if decrement_counter_prop(&mut e.frames_to_death) {
                    e.die();
                }
            }
        }
    }

    /// Run each entity's `on_death` callback once before removing it.
    #[no_panic]
    fn dispatch_entity_deaths(&mut self) {
        loop {
            let mut death = None;
            for i in 0..MAX_ENTITIES as u8 {
                if self
                    .entities
                    .get(i)
                    .is_some_and(|e| e.finished && !e.death_handled)
                {
                    self.entities.get_mut(i).unwrap().death_handled = true;
                    death = Some(i);
                    break;
                }
            }
            let Some(idx) = death else {
                break;
            };
            supporting_entities::on_death(self, idx);
        }
    }

    /// Freeze and shake screen (max of current and new values).
    #[no_panic]
    pub fn freeze_and_shake_screen(&mut self, freeze: i32, shake: i32) {
        self.freeze_frames = self.freeze_frames.max(freeze);
        self.screen_shake_frames = self.screen_shake_frames.max(shake);
    }

    // ── Promise helpers (entity:promise / entity:promise_sequence) ─────

    /// Equivalent to PICO-8 `entity:promise(fn, args)`.
    /// Creates and starts a promise with the given entity as context.
    #[no_panic]
    pub fn entity_promise(&mut self, entity_idx: u8, action: promise::Action) -> PromiseIdx {
        self.promises.start_promise(Some(entity_idx), action)
    }

    /// Equivalent to PICO-8 `entity:promise_sequence(a, b, c, ...)`.
    /// Creates a no-op promise (finishes immediately) then chains actions.
    #[no_panic]
    pub fn entity_promise_sequence(
        &mut self,
        entity_idx: u8,
        actions: &[promise::Action],
    ) -> PromiseIdx {
        let root = self
            .promises
            .start_promise(Some(entity_idx), promise::Action::Noop)?;
        self.promises
            .and_then_sequence(root, Some(entity_idx), actions)
    }

    /// Equivalent to PICO-8 `entity:cancel_promises()`.
    /// Cancels all promises belonging to the given entity. Returns `false`
    /// (matching the Lua return used to clear `is_holding_wand`).
    #[no_panic]
    pub fn cancel_entity_promises(&mut self, entity_idx: u8) -> bool {
        self.promises.cancel_for_entity(entity_idx);
        false
    }

    /// Draw the current frame (equivalent to PICO-8 `_draw()`).
    #[no_panic]
    pub fn draw(&self, p8: &mut dyn Pico8) {
        self.draw_frame(p8);
    }
}

// ── Helper functions ────────────────────────────────────────────────────

/// Decrement a counter but not below 0.
#[inline]
#[no_panic]
pub fn decrement_counter(n: i32) -> i32 {
    (n - 1).max(0)
}

/// Decrement a counter property in-place. Returns `true` when it reaches 0.
/// Equivalent to PICO-8's `decrement_counter_prop(obj, k)`.
#[inline]
#[no_panic]
pub fn decrement_counter_prop(val: &mut i32) -> bool {
    if *val > 0 {
        *val = decrement_counter(*val);
        *val <= 0
    } else {
        false
    }
}

/// Increment a counter, wrapping to 20000 if it risks overflowing.
#[inline]
#[no_panic]
pub fn increment_counter(n: i32) -> i32 {
    if n > 32000 { n - 12000 + 1 } else { n + 1 }
}

/// Format a timer value as "M:SS" into a fixed buffer.
/// Returns the number of bytes written (always ≤ 8).
#[no_panic]
pub fn format_timer(seconds: i32, buf: &mut [u8; 8]) -> usize {
    let mins = seconds / 60;
    let secs = seconds % 60;
    let mut pos = 0;

    // Write minutes (up to 2 digits)
    if mins >= 10 {
        buf[pos] = b'0' + (mins / 10) as u8;
        pos += 1;
    }
    buf[pos] = b'0' + (mins % 10) as u8;
    pos += 1;

    buf[pos] = b':';
    pos += 1;

    // Write seconds (always 2 digits)
    buf[pos] = b'0' + (secs / 10) as u8;
    pos += 1;
    buf[pos] = b'0' + (secs % 10) as u8;
    pos += 1;

    pos
}

// ── Easing functions ────────────────────────────────────────────────────

#[inline]
#[no_panic]
pub fn linear(t: f32) -> f32 {
    t
}

#[inline]
#[no_panic]
pub fn ease_in(t: f32) -> f32 {
    1.0 - ease_out(1.0 - t)
}

#[inline]
#[no_panic]
pub fn ease_out(t: f32) -> f32 {
    t * t
}

#[inline]
#[no_panic]
pub fn ease_out_in(t: f32) -> f32 {
    if t < 0.5 {
        ease_out(2.0 * t) / 2.0
    } else {
        (1.0 + ease_in(2.0 * t - 1.0)) / 2.0
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrement_counter_clamps() {
        assert_eq!(decrement_counter(5), 4);
        assert_eq!(decrement_counter(1), 0);
        assert_eq!(decrement_counter(0), 0);
    }

    #[test]
    fn increment_counter_normal() {
        assert_eq!(increment_counter(0), 1);
        assert_eq!(increment_counter(100), 101);
    }

    #[test]
    fn increment_counter_wraps() {
        assert_eq!(increment_counter(32001), 20002);
    }

    #[test]
    fn format_timer_basic() {
        let mut buf = [0u8; 8];
        let n = format_timer(0, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "0:00");
        let n = format_timer(59, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "0:59");
        let n = format_timer(60, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "1:00");
        let n = format_timer(125, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "2:05");
        let n = format_timer(5999, &mut buf);
        assert_eq!(core::str::from_utf8(&buf[..n]).unwrap(), "99:59");
    }

    #[test]
    fn easing_endpoints() {
        assert!((linear(0.0)).abs() < 1e-6);
        assert!((linear(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_in(0.0)).abs() < 1e-6);
        assert!((ease_in(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out(0.0)).abs() < 1e-6);
        assert!((ease_out(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out_in(0.0)).abs() < 1e-6);
        assert!((ease_out_in(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn rainbow_color_skips_13() {
        // 13 (lavender) should be replaced with 14 (pink)
        for frame in 0..200 {
            let color = (frame / 4) % 6 + 8;
            let color = if color == 13 { 14 } else { color };
            assert_ne!(color, 13);
            assert!((8..=14).contains(&color));
        }
    }

    #[test]
    fn game_new_defaults() {
        let g = JustOneBossGame::new(42);
        assert_eq!(g.scene_frame, 0);
        assert_eq!(g.boss_phase, 0);
        assert_eq!(g.score, 0);
        assert!(!g.hard_mode);
        assert!(!g.is_paused);
        assert_eq!(g.entities.count(), 0);
    }

    #[test]
    fn advance_uses_first_call_as_timing_epoch() {
        let mut g = JustOneBossGame::new(42);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        assert!(!g.advance(&mut screen, 50_000));
        assert_eq!(g.stamp(), 0);
        assert!(g.advance(&mut screen, 50_000 + FRAME_MS));
        assert_eq!(g.stamp(), 1);
    }

    #[test]
    fn advance_caps_backlog_and_resynchronizes() {
        let mut g = JustOneBossGame::new(42);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        assert!(!g.advance(&mut screen, 1_000));
        assert!(g.advance(&mut screen, 10_000));
        assert_eq!(g.stamp(), 4);
        assert!(!g.advance(&mut screen, 10_000));
    }

    #[test]
    fn decrement_counter_prop_fires_once() {
        let mut v = 3;
        assert!(!decrement_counter_prop(&mut v)); // 3→2
        assert_eq!(v, 2);
        assert!(!decrement_counter_prop(&mut v)); // 2→1
        assert_eq!(v, 1);
        assert!(decrement_counter_prop(&mut v)); // 1→0, fires!
        assert_eq!(v, 0);
        assert!(!decrement_counter_prop(&mut v)); // already 0
    }

    #[test]
    fn freeze_and_shake_takes_max() {
        let mut g = JustOneBossGame::new(1);
        g.freeze_and_shake_screen(5, 10);
        assert_eq!(g.freeze_frames, 5);
        assert_eq!(g.screen_shake_frames, 10);
        g.freeze_and_shake_screen(3, 15);
        assert_eq!(g.freeze_frames, 5); // max(5, 3)
        assert_eq!(g.screen_shake_frames, 15); // max(10, 15)
    }

    #[test]
    fn update_loop_entity_dies_on_frames_to_death() {
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        let mut e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        e.frames_to_death = 3;
        let idx = g.entities.spawn(e).unwrap();

        // Tick 3 update frames (using a dummy Pico8)
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..3 {
            g.update(&mut screen);
        }

        // Entity should be gone after filter_finished
        assert!(g.entities.get(idx).is_none());
    }

    #[test]
    fn magic_tile_spawn_retries_instead_of_permanently_dropping_when_pool_is_full() {
        // Regression test: `spawn_magic_tile`'s only caller for the normal
        // 1-4 phase progression is the *previous* tile's own `on_hurt` —
        // if a (re)spawn is ever silently lost because the fixed-size
        // entity pool happened to be full at that instant (a failure mode
        // the original game's unbounded Lua table has no equivalent of),
        // nothing else ever requeues one and the boss fight soft-locks
        // forever. `pending_magic_tile` must catch that and retry once a
        // slot frees up, instead of the game just going silent.
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        // Saturate the pool.
        let mut filler_idxs = heapless::Vec::<u8, { MAX_ENTITIES }>::new();
        for _ in 0..MAX_ENTITIES {
            let idx = g
                .entities
                .spawn(Entity::new(3, 10.0, 10.0, EntityKind::Bunny))
                .expect("pool has room while filling it");
            let _ = filler_idxs.push(idx);
        }
        assert_eq!(g.entities.count(), MAX_ENTITIES);

        // A magic-tile spawn attempt now has nowhere to go.
        g.spawn_magic_tile(1);
        assert!(
            !g.entities
                .iter_render_order()
                .any(|(_, e)| matches!(e.kind, EntityKind::MagicTileSpawn)),
            "pool was full -- nothing should have actually spawned"
        );
        assert_eq!(
            g.pending_magic_tile,
            Some(1),
            "the failed spawn must be queued for retry, not silently dropped"
        );

        // Free exactly one slot, then let a normal update tick run --
        // filter_finished frees the slot, and the retry (right after it
        // in update()) should claim it.
        g.entities.get_mut(filler_idxs[0]).unwrap().die();
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        g.update(&mut screen);

        assert_eq!(g.pending_magic_tile, None, "the retry must have run");
        assert!(
            g.entities
                .iter_render_order()
                .any(|(_, e)| matches!(e.kind, EntityKind::MagicTileSpawn)),
            "the magic tile spawn must actually land once a slot is free"
        );
    }

    #[test]
    fn timed_magic_tile_spawn_runs_on_death() {
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        let mut spawn = Entity::new(14, 25.0, 12.0, EntityKind::MagicTileSpawn);
        spawn.frames_to_death = 1;
        g.entities.spawn(spawn).unwrap();

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        g.update(&mut screen);

        assert!(
            g.entities
                .iter_render_order()
                .any(|(_, e)| matches!(e.kind, EntityKind::MagicTile { .. }))
        );
    }

    #[test]
    fn spawned_magic_tile_can_be_collected() {
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        g.spawn_player();
        g.spawn_boss_health();
        let mut spawn = Entity::new(14, 45.0, 20.0, EntityKind::MagicTileSpawn);
        spawn.frames_to_death = 1;
        g.entities.spawn(spawn).unwrap();

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        g.update(&mut screen);
        g.update(&mut screen);

        assert_eq!(g.score_mult, 1);
        assert_eq!(g.score, 1);
    }

    #[test]
    fn tutorial_collectibles_reveal_and_start_boss() {
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(0);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..5 {
            let player = g.entities.get(g.player.unwrap()).unwrap();
            let mut spawn = Entity::new(14, player.x, player.y, EntityKind::MagicTileSpawn);
            spawn.frames_to_death = 1;
            g.entities.spawn(spawn).unwrap();
            for _ in 0..70 {
                g.update(&mut screen);
            }
        }

        assert_eq!(g.get_boss_health(), 60);
        let boss = g.entities.get(g.boss.unwrap()).unwrap();
        assert!(matches!(
            boss.kind,
            EntityKind::MagicMirror(data) if data.visible
        ));

        g.entities
            .get_mut(g.player.unwrap())
            .unwrap()
            .invincibility_frames = 5_000;
        let mut saw_attack = false;
        for _ in 0..600 {
            g.update(&mut screen);
            saw_attack |= g.entities.iter_render_order().any(|(_, e)| {
                matches!(
                    e.kind,
                    EntityKind::PlayingCard { .. }
                        | EntityKind::MirrorLaser { .. }
                        | EntityKind::FlowerPatch { .. }
                        | EntityKind::Coin { .. }
                        | EntityKind::CoinSlam { .. }
                )
            });
        }
        assert_eq!(g.boss_phase, 1);
        assert!(matches!(
            g.entities.get(g.player_health.unwrap()).unwrap().kind,
            EntityKind::PlayerHealth { visible: true, .. }
        ));

        for _ in 0..1_500 {
            g.update(&mut screen);
            saw_attack |= g.entities.iter_render_order().any(|(_, e)| {
                matches!(
                    e.kind,
                    EntityKind::PlayingCard { .. }
                        | EntityKind::MirrorLaser { .. }
                        | EntityKind::FlowerPatch { .. }
                        | EntityKind::Coin { .. }
                        | EntityKind::CoinSlam { .. }
                )
            });
        }
        assert!(
            saw_attack,
            "phase={}, game_over={}, promises={}",
            g.boss_phase,
            g.game_over,
            g.promises.count()
        );
    }

    #[test]
    fn update_loop_increments_frames_alive() {
        use entity::{Entity, EntityKind};

        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        // Override frames_to_death to 0 so entity lives forever
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        g.update(&mut screen);
        g.update(&mut screen);

        assert_eq!(g.entities.get(idx).unwrap().frames_alive, 2);
    }

    #[test]
    fn entity_promise_sequence_chains_and_ticks() {
        use entity::{Entity, EntityKind};
        use promise::Action;

        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        let last = g.entity_promise_sequence(idx, &[Action::Wait(2), Action::Wait(1)]);
        assert!(last.is_some());

        // Tick 2 for first Wait(2), then 1 for Wait(1)
        g.promises.tick();
        g.promises.tick();
        g.promises.tick();
        assert!(g.promises.get(last.unwrap()).unwrap().finished);
    }

    #[test]
    fn cancel_entity_promises_clears_all() {
        use entity::{Entity, EntityKind};
        use promise::Action;

        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        let p1 = g.entity_promise(idx, Action::Wait(10));
        let p2 = g.entity_promise(idx, Action::Wait(20));
        assert!(p1.is_some());
        assert!(p2.is_some());

        let result = g.cancel_entity_promises(idx);
        assert!(!result); // returns false (for is_holding_wand)
        assert!(g.promises.get(p1.unwrap()).unwrap().canceled);
        assert!(g.promises.get(p2.unwrap()).unwrap().canceled);
    }

    #[test]
    fn promises_tick_in_update_loop() {
        use entity::{Entity, EntityKind};
        use promise::Action;

        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        let p = g.entity_promise(idx, Action::Wait(2));
        assert!(p.is_some());

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        g.update(&mut screen);
        g.update(&mut screen);
        // Promise should be finished and cleaned up
        assert!(g.promises.get(p.unwrap()).is_none());
    }
}
