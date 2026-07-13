/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic 2 — a faithful Rust port of the PICO-8 sequel by
//! Maddy Thorson, Noel Berry & Lena Raine.
//!
//! Reuses the [`Pico8`] trait, renderer, and math helpers from the
//! Celeste Classic 1 port. Game logic (player, objects, levels) is
//! entirely new — Celeste 2's grapple mechanic, holdable objects,
//! variable-size scrolling levels, and 8 camera modes replace C1's
//! dash / fixed-room design.
//!
//! # Usage
//!
//! Same `advance()`/`draw()` pattern as Celeste 1:
//! ```ignore
//! let mut game = Celeste2Game::new(seed);
//! let mut state = Pico8State::new();
//! game.init(&mut Pico8Screen::state_only(&mut state));
//! game.advance(&mut Pico8Screen::state_only(&mut state), now_ms);
//! game.draw(&mut Pico8Screen::with_target(&mut state, target));
//! ```

pub mod data;
mod game;
mod input;
mod levels;
mod objects;
mod player;
pub mod save;

pub use save::{Celeste2Checkpoint, Celeste2SaveSlots, SAVE_SLOTS};

use crate::celeste::math::Pico8Rng;
use crate::celeste::math::{
    appr, clamp, p8_abs, p8_cos, p8_flr, p8_flr_i, p8_max, p8_min, p8_rnd, p8_sin, sign,
};
use crate::celeste::pico8::Pico8;
use input::InputState;

// ── Constants ───────────────────────────────────────────────────────────

/// Maximum number of live objects.
pub const MAX_OBJECTS: usize = 96;
/// Total collectible berries across all levels.
pub const MAX_BERRIES: usize = 16;
/// Number of snow particles.
const MAX_SNOW: usize = 26;
/// Number of cloud particles.
const MAX_CLOUDS: usize = 26;
/// Number of scarf trail segments on the player.
pub const SCARF_LEN: usize = 5;
/// PICO-8 screen dimensions.
pub const SCREEN_W: i32 = 128;
pub const SCREEN_H: i32 = 128;

// ── Vector type ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default, Debug)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

// ── Hitbox ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Hitbox {
    pub const fn default_8x8() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 8,
            h: 8,
        }
    }
}

impl Default for Hitbox {
    fn default() -> Self {
        Self::default_8x8()
    }
}

// ── Snow / Cloud particles ──────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct Snow {
    pub x: f32,
    pub y: f32,
}

impl Snow {
    pub const fn const_default() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Cloud {
    pub x: f32,
    pub y: f32,
    pub s: f32,
}

impl Cloud {
    pub const fn const_default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            s: 0.0,
        }
    }
}

// ── Object types ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ObjType {
    Player = 0,
    GrapplePickup,
    Snowball,
    Springboard,
    Grappler,
    Bridge,
    Crumble,
    Berry,
    Checkpoint,
    SpawnerR,
    SpawnerL,
    SpikeV,
    SpikeH,
}

impl ObjType {
    /// Map a tile index to the object type it spawns, if any.
    pub const fn from_tile(tile: i32) -> Option<ObjType> {
        match tile {
            2 => Some(Self::Player),
            11 => Some(Self::Springboard),
            13 => Some(Self::Checkpoint),
            14 => Some(Self::SpawnerR),
            15 => Some(Self::SpawnerL),
            19 => Some(Self::Crumble),
            20 => Some(Self::GrapplePickup),
            21 => Some(Self::Berry),
            36 => Some(Self::SpikeV),
            37 => Some(Self::SpikeH),
            46 => Some(Self::Grappler),
            62 => Some(Self::Snowball),
            63 => Some(Self::Bridge),
            _ => None,
        }
    }

    /// Default sprite index for this type.
    pub const fn default_spr(self) -> i32 {
        match self {
            Self::Player => 2,
            Self::GrapplePickup => 20,
            Self::Snowball => 62,
            Self::Springboard => 11,
            Self::Grappler => 46,
            Self::Bridge => 63,
            Self::Crumble => 19,
            Self::Berry => 21,
            Self::Checkpoint => 13,
            Self::SpawnerR | Self::SpawnerL => -1,
            Self::SpikeV => 36,
            Self::SpikeH => 37,
        }
    }

    /// Default grapple mode for this type.
    pub const fn default_grapple_mode(self) -> u8 {
        match self {
            Self::Snowball | Self::Springboard => 3,
            Self::Grappler => 2,
            Self::Crumble => 1,
            _ => 0,
        }
    }

    /// Whether this type is a solid object.
    pub const fn is_solid(self) -> bool {
        matches!(self, Self::Crumble)
    }
}

// ── Object ──────────────────────────────────────────────────────────────

/// A game object — flat struct mirroring the PICO-8 object model.
/// Each type uses only a subset of fields; the union approach avoids
/// dynamic dispatch and matches the Celeste 1 port pattern.
#[derive(Clone, Copy)]
pub struct Object {
    pub active: bool,
    pub obj_type: ObjType,

    // position & physics
    pub x: f32,
    pub y: f32,
    pub speed_x: f32,
    pub speed_y: f32,
    pub remainder_x: f32,
    pub remainder_y: f32,

    // display
    pub spr: i32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub facing: i32,

    // collision
    pub hitbox: Hitbox,
    pub solid: bool,
    pub grapple_mode: u8,
    /// Hazard direction: 0=none, 2=up, 3=down, 4=right, 5=left.
    pub hazard: u8,

    // lifecycle
    pub freeze: i32,
    pub destroyed: bool,
    pub id: i32,

    // ── Player fields ──────────────────────────────────────────────
    pub state: i32,
    pub t_jump_grace: i32,
    pub t_var_jump: i32,
    pub var_jump_speed: f32,
    pub auto_var_jump: bool,
    pub grapple_x: f32,
    pub grapple_y: f32,
    pub grapple_dir: i32,
    /// Index into `objects[]`, -1 = none.
    pub grapple_hit: i16,
    pub grapple_wave: f32,
    pub grapple_boost: bool,
    pub t_grapple_cooldown: i32,
    pub grapple_retract: bool,
    /// Index into `objects[]`, -1 = none.
    pub holding: i16,
    pub wipe_timer: i32,
    pub finished: bool,
    pub t_grapple_jump_grace: i32,
    pub t_grapple_pickup: i32,
    pub jump_grace_y: f32,
    pub grapple_jump_grace_y: f32,
    pub scarf: [Vec2; SCARF_LEN],
    pub last_berry: i16,
    pub spr_anim: f32,
    /// Index of springboard the player is riding, -1 = none.
    pub springboard: i16,

    // ── Holdable fields (snowball, springboard) ────────────────────
    pub hp: i32,
    pub stop: bool,
    pub thrown_timer: i32,
    pub held: bool,

    // ── Berry fields ───────────────────────────────────────────────
    pub timer: i32,
    pub flash: i32,
    pub ground: i32,
    pub collected: bool,
    /// Index into `objects[]`, -1 = none.
    pub berry_player: i16,

    // ── Crumble fields ─────────────────────────────────────────────
    pub breaking: bool,
    pub ox: f32,
    pub oy: f32,

    // ── Spawner ────────────────────────────────────────────────────
    pub dir: i32,

    // ── Bridge ─────────────────────────────────────────────────────
    pub falling: bool,

    // ── Springboard extra ──────────────────────────────────────────
    /// Player index standing on this springboard, -1 = none.
    pub sb_player: i16,
}

impl Object {
    pub const fn const_default() -> Self {
        Self {
            active: false,
            obj_type: ObjType::Player,
            x: 0.0,
            y: 0.0,
            speed_x: 0.0,
            speed_y: 0.0,
            remainder_x: 0.0,
            remainder_y: 0.0,
            spr: 0,
            flip_x: false,
            flip_y: false,
            facing: 1,
            hitbox: Hitbox::default_8x8(),
            solid: false,
            grapple_mode: 0,
            hazard: 0,
            freeze: 0,
            destroyed: false,
            id: 0,
            state: 0,
            t_jump_grace: 0,
            t_var_jump: 0,
            var_jump_speed: 0.0,
            auto_var_jump: false,
            grapple_x: 0.0,
            grapple_y: 0.0,
            grapple_dir: 0,
            grapple_hit: -1,
            grapple_wave: 0.0,
            grapple_boost: false,
            t_grapple_cooldown: 0,
            grapple_retract: false,
            holding: -1,
            wipe_timer: 0,
            finished: false,
            t_grapple_jump_grace: 0,
            t_grapple_pickup: 0,
            jump_grace_y: 0.0,
            grapple_jump_grace_y: 0.0,
            scarf: [Vec2 { x: 0.0, y: 0.0 }; SCARF_LEN],
            last_berry: -1,
            spr_anim: 0.0,
            springboard: -1,
            hp: 0,
            stop: false,
            thrown_timer: 0,
            held: false,
            timer: 0,
            flash: 0,
            ground: 0,
            collected: false,
            berry_player: -1,
            breaking: false,
            ox: 0.0,
            oy: 0.0,
            dir: 0,
            falling: false,
            sb_player: -1,
        }
    }
}

impl Default for Object {
    fn default() -> Self {
        Self::const_default()
    }
}

// ── Core game state ─────────────────────────────────────────────────────

/// All mutable game state. No allocations; everything is inline arrays.
pub struct Celeste2Game {
    pub rng: Pico8Rng,

    // current level
    pub level_index: i32,
    pub level_checkpoint: i32,

    // timing
    pub freeze_time: i32,
    pub frames: i32,
    pub seconds: i32,
    pub minutes: i32,
    pub shake: i32,
    pub sfx_timer: i32,
    pub infade: i32,

    // scoring
    pub berry_count: i32,
    pub death_count: i32,
    pub show_score: i32,

    // collected berry IDs
    pub collected: [i32; MAX_BERRIES],
    pub collected_count: usize,

    // camera
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_target_x: f32,
    pub camera_target_y: f32,
    pub c_offset: f32,
    pub c_flag: bool,

    // grapple availability
    pub have_grapple: bool,

    // title screen
    pub titlescreen_flash: i32,
    pub current_music: i32,

    // level intro
    pub level_intro: i32,

    // input
    pub input: InputState,

    // effects
    pub snow: [Snow; MAX_SNOW],
    pub clouds: [Cloud; MAX_CLOUDS],

    // objects
    pub objects: [Object; MAX_OBJECTS],

    // level tile data buffer (loaded per-level)
    pub level_map: [u8; data::MAX_MAP_SIZE],
    pub level_map_len: usize,

    // monotonic frame counter
    pub total_frames: u32,

    // fixed-rate timing
    next_tick_ms: Option<u64>,
}

impl Celeste2Game {
    /// Create a new game instance. Call `init()` next.
    #[inline(never)]
    pub fn new(seed: u32) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        Self {
            rng,
            level_index: 0,
            level_checkpoint: -1,
            freeze_time: 0,
            frames: 0,
            seconds: 0,
            minutes: 0,
            shake: 0,
            sfx_timer: 0,
            infade: 0,
            berry_count: 0,
            death_count: 0,
            show_score: 0,
            collected: [-1; MAX_BERRIES],
            collected_count: 0,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_target_x: 0.0,
            camera_target_y: 0.0,
            c_offset: 0.0,
            c_flag: false,
            have_grapple: false,
            titlescreen_flash: -100,
            current_music: -1,
            level_intro: 0,
            input: InputState::new(),
            snow: [Snow::const_default(); MAX_SNOW],
            clouds: [Cloud::const_default(); MAX_CLOUDS],
            objects: const { [Object::const_default(); MAX_OBJECTS] },
            level_map: [0u8; data::MAX_MAP_SIZE],
            level_map_len: 0,
            total_frames: 0,
            next_tick_ms: None,
        }
    }

    /// Reset all state in-place.
    pub fn reset(&mut self, seed: u32) {
        self.rng = Pico8Rng::new();
        self.rng.srand(seed);
        self.level_index = 0;
        self.level_checkpoint = -1;
        self.freeze_time = 0;
        self.frames = 0;
        self.seconds = 0;
        self.minutes = 0;
        self.shake = 0;
        self.sfx_timer = 0;
        self.infade = 0;
        self.berry_count = 0;
        self.death_count = 0;
        self.show_score = 0;
        self.collected = [-1; MAX_BERRIES];
        self.collected_count = 0;
        self.camera_x = 0.0;
        self.camera_y = 0.0;
        self.camera_target_x = 0.0;
        self.camera_target_y = 0.0;
        self.c_offset = 0.0;
        self.c_flag = false;
        self.have_grapple = false;
        self.titlescreen_flash = -100;
        self.current_music = -1;
        self.level_intro = 0;
        self.input = InputState::new();
        for s in &mut self.snow {
            *s = Snow::const_default();
        }
        for c in &mut self.clouds {
            *c = Cloud::const_default();
        }
        for o in &mut self.objects {
            *o = Object::const_default();
        }
        self.level_map = [0u8; data::MAX_MAP_SIZE];
        self.level_map_len = 0;
        self.total_frames = 0;
        self.next_tick_ms = None;
    }

    /// Initialize the game — sets up particles and starts the title screen.
    pub fn init(&mut self, p8: &mut dyn Pico8) {
        self.game_start(p8);
    }

    /// Tick physics at 30 Hz, independent of caller poll rate.
    /// Same pattern as Celeste 1 — see its docs for details.
    pub fn advance(&mut self, p8: &mut dyn Pico8, now_ms: u64) -> bool {
        const FRAME_MS: u64 = 33;
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut ticked = false;
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            self.update(p8);
            self.total_frames = self.total_frames.wrapping_add(1);
            deadline += FRAME_MS;
            ticked = true;
            caught_up += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        ticked
    }

    /// Monotonic frame counter for render gating.
    pub fn stamp(&self) -> u32 {
        self.total_frames
    }

    /// PICO-8 `time()` — seconds since game start at 30 fps.
    pub fn time(&self) -> f32 {
        self.total_frames as f32 / 30.0
    }

    /// Whether we're on the title screen.
    pub fn is_title(&self) -> bool {
        self.level_index == 0
    }

    /// Captures a checkpoint of current progress — see `save` module docs.
    pub fn checkpoint(&self) -> Celeste2Checkpoint {
        Celeste2Checkpoint {
            level_index: self.level_index,
            level_checkpoint: self.level_checkpoint,
            collected: self.collected,
            collected_count: self.collected_count as u8,
            berry_count: self.berry_count,
            death_count: self.death_count,
            have_grapple: self.have_grapple,
            minutes: self.minutes,
            seconds: self.seconds,
        }
    }

    /// Restores progress from a checkpoint and (re)loads its level — call
    /// after `reset()`/`init()`, in place of the player advancing past
    /// the title screen. Mirrors Celeste 1's `load_checkpoint`.
    pub fn load_checkpoint(&mut self, cp: &Celeste2Checkpoint, p8: &mut dyn Pico8) {
        self.death_count = cp.death_count;
        self.berry_count = cp.berry_count;
        self.have_grapple = cp.have_grapple;
        self.minutes = cp.minutes;
        self.seconds = cp.seconds;
        self.collected = cp.collected;
        self.collected_count = cp.collected_count as usize;
        self.goto_level(cp.level_index, p8);
        self.level_checkpoint = cp.level_checkpoint;
        // restart_level was already called by goto_level; re-call with
        // the checkpoint set so the player spawns at the checkpoint.
        self.restart_level(p8);
    }

    /// Check if a berry ID has been collected.
    pub fn is_collected(&self, berry_id: i32) -> bool {
        self.collected[..self.collected_count].contains(&berry_id)
    }

    /// Mark a berry ID as collected.
    pub fn mark_collected(&mut self, berry_id: i32) {
        if !self.is_collected(berry_id) && self.collected_count < MAX_BERRIES {
            self.collected[self.collected_count] = berry_id;
            self.collected_count += 1;
        }
    }

    /// Compute a unique object ID from tile coordinates (matches PICO-8).
    pub fn obj_id(&self, tx: i32, ty: i32) -> i32 {
        self.level_index * 100 + p8_flr_i(tx as f32) + p8_flr_i(ty as f32) * 128
    }

    /// Current level definition, or `None` on title screen.
    pub fn level(&self) -> Option<&'static levels::LevelDef> {
        if self.level_index >= 1 && self.level_index <= 8 {
            Some(&levels::LEVELS[(self.level_index - 1) as usize])
        } else {
            None
        }
    }

    /// Play a sound effect, gated by sfx_timer.
    pub(crate) fn psfx(&mut self, id: i32, p8: &mut dyn Pico8) {
        if self.sfx_timer <= 0 {
            p8.sfx(id);
        }
    }

    /// Play a sound effect with an sfx_timer lock to prevent overlapping.
    #[allow(dead_code)]
    pub(crate) fn psfx_lock(&mut self, id: i32, lock: i32, p8: &mut dyn Pico8) {
        if self.sfx_timer <= 0 || lock > 0 {
            p8.sfx(id);
            if lock > 0 {
                self.sfx_timer = lock;
            }
        }
    }

    /// Get tile at (x, y) in the current level.
    pub(crate) fn tile_at(&self, x: i32, y: i32) -> i32 {
        if let Some(lev) = self.level() {
            data::tile_at(
                x,
                y,
                lev.width,
                lev.height,
                &self.level_map[..self.level_map_len],
            )
        } else {
            0
        }
    }

    /// Clamp a Y pixel coordinate to valid tile range for this level.
    pub(crate) fn tile_y(&self, py: f32) -> i32 {
        if let Some(lev) = self.level() {
            p8_flr_i(py / 8.0).max(0).min(lev.height - 1)
        } else {
            0
        }
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;
    extern crate alloc;
    use crate::celeste::renderer::{Pico8Screen, Pico8State};

    fn make_game(seed: u32) -> (Celeste2Game, Pico8Screen<'static>) {
        let state: &'static mut Pico8State =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Pico8State::new()));
        let mut game = Celeste2Game::new(seed);
        let mut screen = Pico8Screen::state_only(state);
        game.init(&mut screen);
        (game, screen)
    }

    #[test]
    fn checkpoint_captures_progress() {
        let (mut game, mut screen) = make_game(1);
        game.goto_level(3, &mut screen);
        game.berry_count = 2;
        game.death_count = 5;
        game.minutes = 1;
        game.seconds = 30;
        game.have_grapple = true;

        let cp = game.checkpoint();
        assert_eq!(cp.level_index, 3);
        assert_eq!(cp.berry_count, 2);
        assert_eq!(cp.death_count, 5);
        assert_eq!(cp.minutes, 1);
        assert_eq!(cp.seconds, 30);
        assert!(cp.have_grapple);
    }

    #[test]
    fn load_checkpoint_restores_level_and_progress() {
        let (mut game, mut screen) = make_game(2);
        game.goto_level(4, &mut screen);
        game.berry_count = 3;
        game.death_count = 7;
        game.have_grapple = true;
        let cp = game.checkpoint();

        let (mut fresh, mut screen2) = make_game(2);
        assert!(fresh.is_title());
        fresh.load_checkpoint(&cp, &mut screen2);

        assert!(!fresh.is_title());
        assert_eq!(fresh.level_index, 4);
        assert_eq!(fresh.berry_count, 3);
        assert_eq!(fresh.death_count, 7);
        assert!(fresh.have_grapple);
    }

    #[test]
    fn save_slots_default_to_empty() {
        let saves = Celeste2SaveSlots::default();
        assert!(!saves.any_saved());
        assert!(saves.slots.iter().all(Option::is_none));
    }

    #[test]
    fn confirm_start_begins_flash_and_is_idempotent() {
        let (mut game, mut screen) = make_game(3);
        assert!(game.is_title());
        game.confirm_start(&mut screen);
        assert_eq!(game.titlescreen_flash, 50);

        game.update(&mut screen);
        let flash_after_tick = game.titlescreen_flash;
        game.confirm_start(&mut screen);
        assert_eq!(game.titlescreen_flash, flash_after_tick);
    }

    #[test]
    fn confirm_start_eventually_begins_the_game() {
        let (mut game, mut screen) = make_game(4);
        game.confirm_start(&mut screen);
        for _ in 0..200 {
            game.update(&mut screen);
        }
        assert!(!game.is_title());
    }
}
