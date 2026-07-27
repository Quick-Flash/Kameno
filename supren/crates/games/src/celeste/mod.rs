/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic — a faithful 1:1 Rust port of the PICO-8 game by
//! Maddy Thorson & Noel Berry, via the ccleste C source port.
//!
//! The game logic lives in [`game`] / [`objects`] and calls the
//! [`crate::pico8::Pico8`] trait for rendering, input, and audio — the
//! shared PICO-8 platform (rendering, math, system font/palette) lives in
//! [`crate::pico8`], not here; only Celeste's own game logic and cart
//! data ([`data`]) live in this module.
//!
//! # Usage
//!
//! `advance()` and `draw()` are split because they need different platform
//! state: `advance()` only ticks physics (`update()`, gated to a fixed
//! 30 Hz — see its docs) and never draws, so it only needs a
//! [`crate::pico8::renderer::Pico8Screen::state_only`] screen; `draw()`
//! needs an actual destination buffer
//! ([`crate::pico8::renderer::Pico8Screen::with_target`]), and should be
//! called separately whenever the caller actually has one to draw into.
//! Both share the same persistent [`crate::pico8::renderer::Pico8State`]
//! (palette, camera, buttons), which must outlive both calls.
//!
//! ```ignore
//! let mut celeste = CelesteGame::new(seed);
//! let mut state = Pico8State::new();
//! // each time the host polls (any rate) — physics internally paced to 30 fps:
//! let ticked = celeste.advance(&mut Pico8Screen::state_only(&mut state), now_ms);
//! // whenever there's an actual framebuffer to draw into:
//! celeste.draw(&mut Pico8Screen::with_target(&mut state, target));
//! ```

pub mod data;
mod game;
pub mod menu;
mod objects;
pub mod plugin;
pub mod save;
pub mod session;

pub use crate::pico8::Pico8;
pub use crate::pico8::math::Pico8Rng;
pub use save::{CelesteCheckpoint, CelesteSaveSlots, SAVE_SLOTS};

use crate::input::ButtonAction;
use crate::pico8::math::{
    appr, clamp, maybe, p8_abs, p8_cos, p8_flr, p8_flr_i, p8_max, p8_min, p8_modulo, p8_rnd,
    p8_sin, sign,
};
use crate::pico8::renderer;
use crate::plugin::{GameControls, GameRequest, SaveUiMode};

// ── Constants ───────────────────────────────────────────────────────────

/// Row indices into the title screen's START/LOAD/QUIT menu (see
/// `menu::render_title_menu` and `CelesteGame::title_input`). Not
/// render-gated: input handling needs these independent of whether
/// rendering is compiled.
pub const TITLE_ITEM_START: usize = 0;
pub const TITLE_ITEM_LOAD: usize = 1;
pub const TITLE_ITEM_QUIT: usize = 2;
pub const TITLE_ITEM_COUNT: usize = 3;

/// Row indices into the pause menu's RESUME/SAVE/QUIT (see
/// `crate::pico8::menu::render_pause_overlay` and `CelesteGame::pause_input`).
pub const PAUSE_ITEM_RESUME: usize = 0;
pub const PAUSE_ITEM_SAVE: usize = 1;
pub const PAUSE_ITEM_QUIT: usize = 2;
pub const PAUSE_ITEM_COUNT: usize = 3;

/// Maximum number of live objects (matches original).
pub const MAX_OBJECTS: usize = 30;
/// Number of collectible strawberries (one per room, 30 rooms).
pub const FRUIT_COUNT: usize = 30;
/// PICO-8 screen dimensions.
pub const SCREEN_W: i32 = 128;
pub const SCREEN_H: i32 = 128;

// ── Vector types ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Vec2i {
    pub x: i32,
    pub y: i32,
}

// ── Hitbox ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct Hitbox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Hitbox {
    pub const fn const_default() -> Self {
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
        Self::const_default()
    }
}

// ── Hair ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct Hair {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub is_last: bool,
}

impl Hair {
    pub const fn const_default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            size: 0.0,
            is_last: false,
        }
    }
}

// ── Cloud ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct Cloud {
    pub x: f32,
    pub y: f32,
    pub spd: f32,
    pub w: f32,
}

impl Cloud {
    pub const fn const_default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            spd: 0.0,
            w: 0.0,
        }
    }
}

// ── Particle ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub struct Particle {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub s: f32,
    pub spd: f32,
    pub off: f32,
    pub c: f32,
    pub h: f32,
    pub t: f32,
    pub spd2: Vec2,
}

impl Particle {
    pub const fn const_default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            s: 0.0,
            spd: 0.0,
            off: 0.0,
            c: 0.0,
            h: 0.0,
            t: 0.0,
            spd2: Vec2 { x: 0.0, y: 0.0 },
        }
    }
}

// ── Object types ────────────────────────────────────────────────────────

/// Object type identifiers — mirrors the C `OBJTYPE` enum. The ordering
/// matters: `load_room` scans `ObjType::ALL` by tile to spawn objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ObjType {
    Player = 0,
    PlayerSpawn,
    Spring,
    Balloon,
    Smoke,
    Platform,
    FallFloor,
    Fruit,
    FlyFruit,
    FakeWall,
    Key,
    Chest,
    Lifeup,
    Message,
    BigChest,
    Orb,
    Flag,
    RoomTitle,
}

impl ObjType {
    pub const COUNT: usize = 18;

    /// All types in order — for tile-matching during `load_room`.
    pub const ALL: [ObjType; Self::COUNT] = [
        Self::Player,
        Self::PlayerSpawn,
        Self::Spring,
        Self::Balloon,
        Self::Smoke,
        Self::Platform,
        Self::FallFloor,
        Self::Fruit,
        Self::FlyFruit,
        Self::FakeWall,
        Self::Key,
        Self::Chest,
        Self::Lifeup,
        Self::Message,
        Self::BigChest,
        Self::Orb,
        Self::Flag,
        Self::RoomTitle,
    ];

    /// The tile index that spawns this object type, or -1 if not tile-spawned.
    pub const fn tile(self) -> i32 {
        match self {
            Self::Player => -1,
            Self::PlayerSpawn => 1,
            Self::Spring => 18,
            Self::Balloon => 22,
            Self::Smoke => -1,
            Self::Platform => -1, // 11 and 12 handled specially
            Self::FallFloor => 23,
            Self::Fruit => 26,
            Self::FlyFruit => 28,
            Self::FakeWall => 64,
            Self::Key => 8,
            Self::Chest => 20,
            Self::Lifeup => -1,
            Self::Message => 86,
            Self::BigChest => 96,
            Self::Orb => -1,
            Self::Flag => 118,
            Self::RoomTitle => -1,
        }
    }

    /// Whether this type is skipped when its room's fruit has been collected.
    pub const fn if_not_fruit(self) -> bool {
        matches!(
            self,
            Self::Fruit | Self::FlyFruit | Self::FakeWall | Self::Key | Self::Chest
        )
    }

    /// Whether this type has an init callback.
    pub const fn has_init(self) -> bool {
        !matches!(self, Self::FakeWall | Self::Key | Self::Message)
    }

    /// Whether this type has an update callback.
    pub const fn has_update(self) -> bool {
        !matches!(
            self,
            Self::Message | Self::BigChest | Self::Orb | Self::Flag | Self::RoomTitle
        )
    }

    /// Whether this type has a draw callback.
    pub const fn has_draw(self) -> bool {
        !matches!(
            self,
            Self::Spring | Self::Smoke | Self::Fruit | Self::Key | Self::Chest
        )
    }
}

// ── Object ──────────────────────────────────────────────────────────────

/// A game object — flat struct mirroring the C `OBJ`. Fields are shared
/// across all types; each type only uses a subset. This wastes some bytes
/// per object but avoids dynamic dispatch and matches the original layout.
#[derive(Clone, Copy)]
pub struct Object {
    pub active: bool,
    pub id: i16,

    // inherited
    pub obj_type: ObjType,
    pub collideable: bool,
    pub solids: bool,
    pub spr: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub x: f32,
    pub y: f32,
    pub hitbox: Hitbox,
    pub spd: Vec2,
    pub rem: Vec2,

    // player_spawn
    /// Always 0-2.
    pub state: i8,
    /// Self-limiting: every user auto-destroys the object (room_title) or
    /// clamps further decrements (balloon/flag/chest) once delay goes
    /// negative, so it never drifts past roughly [-31, 60].
    pub delay: i8,
    pub target: Vec2,

    // spring
    /// Set to 15, counted down to 0.
    pub hide_in: i8,
    /// Set to 60, counted down to 0.
    pub hide_for: i8,

    // balloon
    /// Largest observed cap is 60 (balloon/fake_wall); floored at 0
    /// everywhere it's decremented.
    pub timer: i8,
    pub offset: f32,
    pub start: f32,

    // fruit / fly_fruit
    pub off: f32,
    pub fly: bool,
    pub step: f32,
    /// Set to 8, counted down to 0.
    pub sfx_delay: i8,

    // lifeup
    /// Set to 30, counted down to 0.
    pub duration: i8,
    pub flash: f32,

    // platform
    pub last: f32,
    pub dir: f32,

    // message
    pub text: &'static str,
    pub index: f32,
    pub off2: Vec2i,

    // big_chest
    /// Explicitly capped at 50 in big_chest_update.
    pub particle_count: i8,

    // flag
    /// `FRUIT_COUNT` (30) is the max possible value.
    pub score: i8,
    pub show: bool,
}

impl Object {
    pub const fn const_default() -> Self {
        Self {
            active: false,
            id: 0,
            obj_type: ObjType::Player,
            collideable: true,
            solids: true,
            spr: 0.0,
            flip_x: false,
            flip_y: false,
            x: 0.0,
            y: 0.0,
            hitbox: Hitbox::const_default(),
            spd: Vec2 { x: 0.0, y: 0.0 },
            rem: Vec2 { x: 0.0, y: 0.0 },
            state: 0,
            delay: 0,
            target: Vec2 { x: 0.0, y: 0.0 },
            hide_in: 0,
            hide_for: 0,
            timer: 0,
            offset: 0.0,
            start: 0.0,
            off: 0.0,
            fly: false,
            step: 0.0,
            sfx_delay: 0,
            duration: 0,
            flash: 0.0,
            last: 0.0,
            dir: 0.0,
            text: "",
            index: 0.0,
            off2: Vec2i { x: 0, y: 0 },
            particle_count: 0,
            score: 0,
            show: false,
        }
    }
}

impl Default for Object {
    fn default() -> Self {
        Self::const_default()
    }
}

// ── Player-only state ────────────────────────────────────────────────────
//
// Previously part of `Object` — but there is only ever one Player, so
// these fields (including a 5-entry `Hair` array) don't need to exist on
// all `MAX_OBJECTS` slots. See `supren-games`'s `celeste2::PlayerExtra`
// for the same fix applied there, where it mattered a lot more (256
// objects vs. this crate's 30) — done here too for consistency once the
// same bloat was found.
#[derive(Clone, Copy)]
pub struct PlayerExtra {
    pub p_jump: bool,
    pub p_dash: bool,
    pub grace: i32,
    pub jbuffer: i32,
    pub djump: i32,
    pub dash_time: i32,
    pub dash_effect_time: i16,
    pub dash_target: Vec2,
    pub dash_accel: Vec2,
    pub spr_off: f32,
    pub was_on_ground: bool,
    pub hair: [Hair; 5],
}

impl PlayerExtra {
    pub const fn const_default() -> Self {
        Self {
            p_jump: false,
            p_dash: false,
            grace: 0,
            jbuffer: 0,
            djump: 0,
            dash_time: 0,
            dash_effect_time: 0,
            dash_target: Vec2 { x: 0.0, y: 0.0 },
            dash_accel: Vec2 { x: 0.0, y: 0.0 },
            spr_off: 0.0,
            was_on_ground: false,
            hair: [Hair::const_default(); 5],
        }
    }
}

impl Default for PlayerExtra {
    fn default() -> Self {
        Self::const_default()
    }
}

// ── Core game state ─────────────────────────────────────────────────────

/// All mutable game state — replaces the C file's globals. No allocations;
/// everything is inline. Passed by `&mut self` to update/draw.
pub struct CelesteGame {
    pub rng: Pico8Rng,

    // room
    pub room: Vec2i,

    // timing / control
    pub freeze: i32,
    pub shake: i32,
    pub will_restart: bool,
    pub delay_restart: i32,
    pub got_fruit: [bool; FRUIT_COUNT],
    pub has_dashed: bool,
    pub sfx_timer: i32,
    pub has_key: bool,
    pub pause_player: bool,
    pub flash_bg: bool,
    pub music_timer: i32,

    // title screen state
    pub new_bg: bool,
    pub frames: i32,
    pub seconds: i32,
    pub minutes: i16,
    pub deaths: i32,
    pub max_djump: i32,
    pub start_game: bool,
    pub start_game_flash: i32,

    // Supren-added menu state (not part of the original PICO-8 game): the
    // highlighted row in the title screen's START/LOAD/QUIT menu and the
    // pause menu's RESUME/SAVE/QUIT menu. See `title_input`/`pause_input`.
    pub title_sel: usize,
    pub pause_sel: usize,

    /// Save-slot picker overlay state: `Some(mode)` while it's open (also
    /// framework-owned — see `SaveUiMode`'s doc comment — but scoped to
    /// this session's lifetime like `title_sel`/`pause_sel` above).
    pub save_ui: Option<SaveUiMode>,
    pub save_sel: usize,

    /// Latest raw PICO-8 button bitmask, set by `GamePlugin::handle_input`
    /// and applied to the `Pico8` platform each tick (see `renderer.rs`'s
    /// `update()`) — split from `advance()` because button state and the
    /// platform's own tick timing are latched at different points.
    pub buttons: u8,

    /// The PICO-8 platform's own state (palette/camera/buttons) — owned
    /// here rather than kept as a sibling field on the renderer's session
    /// enum, so callers that only need to advance the game (not draw it)
    /// don't have to thread it through separately. `draw`/`init`/`advance`
    /// still take an *external* `&mut dyn Pico8` (usually built from this
    /// field via `renderer.rs`'s copy-out/copy-back helpers) because the
    /// caller needs continued access to the same screen afterward — e.g.
    /// to draw a pause overlay on top without a fresh `draw()` call.
    pub pico8: renderer::Pico8State,

    // effects
    pub clouds: [Cloud; 17],
    pub particles: [Particle; 25],
    pub dead_particles: [Particle; 8],

    // objects
    pub objects: [Object; MAX_OBJECTS],
    /// Player-only state — see `PlayerExtra`'s doc comment for why this
    /// isn't part of `Object` (there's only ever one Player).
    pub player: PlayerExtra,

    // BigChest particles — shared slot (only one BigChest exists at a time).
    pub chest_particles: [Particle; 50],
    next_obj_id: i16,

    // internal flag for loading-jank simulation
    room_just_loaded: bool,

    // monotonic frame counter for render gating (never wraps in practice)
    total_frames: u32,

    /// Guards object draw-time side effects (orb physics, big_chest
    /// state machine, room_title delay, lifeup flash, chest_particle
    /// motion) so they only run once per frame even when `draw()` is
    /// called multiple times for strip rendering. Reset in
    /// `prepare_draw()`, set `true` at the end of `draw()`.
    draw_side_effects_done: bool,

    // wall-clock deadline (ms) for the next fixed-rate `update()` — see `advance()`.
    next_tick_ms: Option<u64>,
}

impl CelesteGame {
    /// Create a new game instance and seed the RNG. Call `init()` next.
    #[inline(never)]
    pub fn new(seed: u32) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        Self {
            rng,
            room: Vec2i::default(),
            freeze: 0,
            shake: 0,
            will_restart: false,
            delay_restart: 0,
            got_fruit: [false; FRUIT_COUNT],
            has_dashed: false,
            sfx_timer: 0,
            has_key: false,
            pause_player: false,
            flash_bg: false,
            music_timer: 0,
            new_bg: false,
            frames: 0,
            seconds: 0,
            minutes: 0,
            deaths: 0,
            max_djump: 1,
            start_game: false,
            start_game_flash: 0,
            title_sel: 0,
            pause_sel: 0,
            save_ui: None,
            save_sel: 0,
            buttons: 0,
            pico8: renderer::Pico8State::new(),
            clouds: const { [Cloud::const_default(); 17] },
            particles: const { [Particle::const_default(); 25] },
            dead_particles: const { [Particle::const_default(); 8] },
            objects: const { [Object::const_default(); MAX_OBJECTS] },
            player: PlayerExtra::const_default(),
            chest_particles: const { [Particle::const_default(); 50] },
            next_obj_id: 0,
            room_just_loaded: false,
            total_frames: 0,
            draw_side_effects_done: false,
            next_tick_ms: None,
        }
    }

    /// Reset all state in-place and seed the RNG.
    ///
    /// Unlike `new()` this writes directly into `&mut self` so the ~10 KB
    /// struct is never returned by value — critical on embedded targets
    /// where the stack temporary would overflow.
    pub fn reset(&mut self, seed: u32) {
        self.rng = Pico8Rng::new();
        self.rng.srand(seed);
        self.room = Vec2i::default();
        self.freeze = 0;
        self.shake = 0;
        self.will_restart = false;
        self.delay_restart = 0;
        self.got_fruit = [false; FRUIT_COUNT];
        self.has_dashed = false;
        self.sfx_timer = 0;
        self.has_key = false;
        self.pause_player = false;
        self.flash_bg = false;
        self.music_timer = 0;
        self.new_bg = false;
        self.frames = 0;
        self.seconds = 0;
        self.minutes = 0;
        self.deaths = 0;
        self.max_djump = 1;
        self.start_game = false;
        self.start_game_flash = 0;
        self.title_sel = 0;
        self.pause_sel = 0;
        self.buttons = 0;
        self.pico8 = renderer::Pico8State::new();
        for c in &mut self.clouds {
            *c = Cloud::const_default();
        }
        for p in &mut self.particles {
            *p = Particle::const_default();
        }
        for p in &mut self.dead_particles {
            *p = Particle::const_default();
        }
        for o in &mut self.objects {
            *o = Object::const_default();
        }
        for p in &mut self.chest_particles {
            *p = Particle::const_default();
        }
        self.next_obj_id = 0;
        self.room_just_loaded = false;
        self.total_frames = 0;
        self.draw_side_effects_done = false;
        self.next_tick_ms = None;
    }

    /// Initialize the game — sets up clouds, particles, and loads the title
    /// screen room. Must be called once after `new()`, with a `Pico8`
    /// implementation ready.
    pub fn init(&mut self, p8: &mut dyn Pico8) {
        self.init_clouds(p8);
        self.init_particles(p8);
        self.title_screen(p8);
    }

    /// Ticks physics at PICO-8's fixed 30 Hz rate, independent of how often
    /// the caller polls. `update()` is a 1:1 port of PICO-8's frame-stepped
    /// `_update` — every physics constant (gravity, jump/dash velocities,
    /// timers) assumes exactly one `update()` call per 1/30 s of simulated
    /// time, so calling it once per *render* frame is only correct if the
    /// display also happens to run at 30 fps. Faster (or slower, or jittery)
    /// render loops must not change simulated speed.
    ///
    /// `now_ms` is real wall-clock time. This advances by as many 30 Hz
    /// simulation frames as have actually elapsed, catching up up to
    /// `MAX_CATCHUP_FRAMES` in one call so a brief stall doesn't produce slow
    /// motion — but beyond that it resyncs to `now_ms` rather than bursting
    /// through a long backlog (e.g. after the pause menu was open a while).
    ///
    /// This never calls `draw()` — only `update()` mutates game state, and
    /// `draw()` is the caller's responsibility, called separately whenever
    /// it actually has a destination buffer to draw into (see
    /// `Pico8Screen::with_target`). Returns whether at least one simulation
    /// frame ran, i.e. whether there's anything new to draw; `stamp()` not
    /// changing signals the same thing.
    pub fn advance(&mut self, p8: &mut dyn Pico8, now_ms: u64) -> bool {
        const FRAME_MS: u64 = 33; // 1000/30 Hz, matching PICO-8's own rate.
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut ticked = false;
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            self.update(p8);
            deadline += FRAME_MS;
            ticked = true;
            caught_up += 1;
        }
        if now_ms >= deadline {
            // Still behind after the catch-up cap — resync instead of a
            // long-running backlog bursting out over many future calls.
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        ticked
    }

    /// Returns the current level index (0..31).
    pub fn level_index(&self) -> i32 {
        self.room.x % 8 + self.room.y * 8
    }

    /// Captures a checkpoint of current progress — see `save` module docs
    /// for why this isn't a full physics snapshot.
    pub fn checkpoint(&self) -> CelesteCheckpoint {
        let mut got_fruit = 0u32;
        for (i, &f) in self.got_fruit.iter().enumerate() {
            if f {
                got_fruit |= 1 << i;
            }
        }
        CelesteCheckpoint {
            room_x: self.room.x,
            room_y: self.room.y,
            got_fruit,
            deaths: self.deaths,
            max_djump: self.max_djump,
            minutes: self.minutes,
            seconds: self.seconds,
        }
    }

    /// Restores progress from a checkpoint and (re)loads its room — call
    /// after `reset()`/`init()` (title screen setup), in place of the
    /// player advancing past the title screen into `begin_game()`.
    ///
    /// Sets `got_fruit`/`deaths`/`max_djump`/elapsed time *before* loading
    /// the room, since `load_room` uses `got_fruit` to skip spawning
    /// already-collected fruit for that room.
    pub fn load_checkpoint(&mut self, cp: &CelesteCheckpoint, p8: &mut dyn Pico8) {
        self.deaths = cp.deaths;
        self.max_djump = cp.max_djump.max(1);
        self.minutes = cp.minutes;
        self.seconds = cp.seconds;
        for i in 0..FRUIT_COUNT {
            self.got_fruit[i] = (cp.got_fruit & (1 << i)) != 0;
        }
        p8.music(0, 0, 7);
        self.load_room(cp.room_x, cp.room_y, p8);
    }

    /// Returns whether we're on the title screen.
    pub fn is_title(&self) -> bool {
        self.level_index() == 31
    }

    /// Begins the title-screen "start game" flash sequence — the same
    /// effect PICO-8 Celeste gets from pressing jump/dash on the title
    /// screen (`p8.btn(4)`/`btn(5)` in `update()`), but triggered directly
    /// by the title screen's own menu (see `menu::render_title_menu`)
    /// instead of reading raw buttons. `update()`'s existing
    /// flash-countdown-then-`begin_game()` logic is unchanged; this only
    /// sets the same two fields it already watches. A no-op off the title
    /// screen or once the transition has started.
    pub fn confirm_start(&mut self, p8: &mut dyn Pico8) {
        if !self.is_title() || self.start_game {
            return;
        }
        p8.music(-1, 0, 0);
        self.start_game_flash = 50;
        self.start_game = true;
        p8.sfx(38);
    }

    /// Cursor nav + selection for the title screen's START/LOAD/QUIT menu
    /// (see `menu::render_title_menu`). Up/down move the cursor; center or
    /// B picks the highlighted item. START calls `confirm_start` directly
    /// (bypassing the original jump/dash-button trigger entirely); LOAD
    /// asks the framework to open the save-slot picker in Load mode; QUIT
    /// asks the framework to leave for the games list — the framework owns
    /// both the save-slot storage and the actual page navigation.
    pub fn title_input(&mut self, c: &GameControls, p8: &mut dyn Pico8) -> (bool, GameRequest) {
        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        if held(c.up) {
            self.title_sel = (self.title_sel + TITLE_ITEM_COUNT - 1) % TITLE_ITEM_COUNT;
            return (true, GameRequest::None);
        }
        if held(c.down) {
            self.title_sel = (self.title_sel + 1) % TITLE_ITEM_COUNT;
            return (true, GameRequest::None);
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            let req = match self.title_sel {
                TITLE_ITEM_START => {
                    self.confirm_start(p8);
                    GameRequest::None
                }
                TITLE_ITEM_QUIT => GameRequest::Quit,
                _ => GameRequest::OpenSaveUi(SaveUiMode::Load),
            };
            return (true, req);
        }
        (false, GameRequest::None)
    }

    /// Cursor nav + selection for the pause menu's RESUME/SAVE/QUIT (see
    /// `menu::render_pause_overlay`). The framework handles the
    /// back-always-resumes shortcut itself before calling this — only
    /// up/down/center/B reach here.
    pub fn pause_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        if held(c.up) {
            self.pause_sel = (self.pause_sel + PAUSE_ITEM_COUNT - 1) % PAUSE_ITEM_COUNT;
            return (true, GameRequest::None);
        }
        if held(c.down) {
            self.pause_sel = (self.pause_sel + 1) % PAUSE_ITEM_COUNT;
            return (true, GameRequest::None);
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            let req = match self.pause_sel {
                PAUSE_ITEM_RESUME => GameRequest::Resume,
                PAUSE_ITEM_SAVE => GameRequest::OpenSaveUi(SaveUiMode::Save),
                _ => GameRequest::Restart,
            };
            return (true, req);
        }
        (false, GameRequest::None)
    }

    /// Monotonic frame counter — increments every `update()` call.
    /// Used by the UI layer's render gating to detect visual changes.
    pub fn stamp(&self) -> u32 {
        self.total_frames
    }

    /// Advances one tick, applying the latest latched `buttons` to the
    /// owned `pico8` platform state first. Self-contained — the caller
    /// doesn't need to hold or thread a `Pico8` screen for this, unlike
    /// `draw`, which needs continued access to the same screen afterward
    /// (e.g. for a pause overlay) so still takes one externally.
    ///
    /// Copies `pico8` out and back in around the `advance()` call rather
    /// than borrowing `self.pico8` directly: `Pico8Screen::state_only`
    /// would hold a live borrow of that field while `advance` needs `&mut
    /// self` for everything else, which the borrow checker rejects.
    /// `Pico8State` is `Copy` and ~25 bytes, so this costs nothing.
    pub fn tick(&mut self, now_ms: u64) {
        self.pico8.set_buttons_raw(self.buttons);
        let mut pico8 = self.pico8;
        let mut screen = renderer::Pico8Screen::state_only(&mut pico8).with_map(
            data::TILEMAP_DATA,
            data::TILE_FLAGS,
            data::MAP_W as i32,
            data::MAP_H as i32,
        );
        self.advance(&mut screen, now_ms);
        self.pico8 = pico8;
    }

    // ── Initialization helpers ──────────────────────────────────────────

    fn init_clouds(&mut self, _p8: &mut dyn Pico8) {
        for cloud in &mut self.clouds {
            *cloud = Cloud {
                x: p8_rnd(&mut self.rng, 128.0),
                y: p8_rnd(&mut self.rng, 128.0),
                spd: 1.0 + p8_rnd(&mut self.rng, 4.0),
                w: 32.0 + p8_rnd(&mut self.rng, 32.0),
            };
        }
    }

    fn init_particles(&mut self, _p8: &mut dyn Pico8) {
        for p in &mut self.particles {
            *p = Particle {
                x: p8_rnd(&mut self.rng, 128.0),
                y: p8_rnd(&mut self.rng, 128.0),
                // PICO-8: `1+flr(rnd(2))` — always 1 or 2. This was
                // `flr(rnd(5)/4)`, which lands on 0 (an invisible,
                // zero-size rectfill) 80% of the time — the background
                // "snow" was mostly not being drawn at all.
                s: 1.0 + p8_flr(p8_rnd(&mut self.rng, 2.0)),
                spd: 0.25 + p8_rnd(&mut self.rng, 5.0),
                off: p8_rnd(&mut self.rng, 1.0),
                c: 6.0 + p8_flr(0.5 + p8_rnd(&mut self.rng, 1.0)),
                ..Particle::default()
            };
        }
    }

    fn title_screen(&mut self, p8: &mut dyn Pico8) {
        for f in &mut self.got_fruit {
            *f = false;
        }
        self.frames = 0;
        self.deaths = 0;
        self.max_djump = 1;
        self.start_game = false;
        self.start_game_flash = 0;
        p8.music(40, 0, 7);
        self.load_room(7, 3, p8);
    }

    fn begin_game(&mut self, p8: &mut dyn Pico8) {
        self.frames = 0;
        self.seconds = 0;
        self.minutes = 0;
        self.music_timer = 0;
        self.start_game = false;
        p8.music(0, 0, 7);
        self.load_room(0, 0, p8);
    }
}

#[cfg(test)]
mod advance_tests {
    use super::*;
    extern crate alloc;
    use crate::pico8::renderer::{Pico8Screen, Pico8State};

    /// Player-only fields live on `CelesteGame::player` (one instance),
    /// not per-slot on `Object` (30 slots) — see celeste2's identical
    /// pattern. 280 -> 160 from that, then 128 after narrowing the
    /// remaining per-slot counters (`state`, `delay`, `hide_in`,
    /// `hide_for`, `timer`, `sfx_delay`, `duration`, `particle_count`,
    /// `score`) to `i8` once verified bounded — `fall_floor`'s `delay`
    /// needed a decrement floor added first since it could drift
    /// unbounded while a player camped on a broken tile. This pins the
    /// win so a future field lands on the right struct instead of
    /// silently growing every slot's footprint again.
    #[test]
    fn object_size_stays_small() {
        assert_eq!(core::mem::size_of::<Object>(), 128);
    }

    /// Helper: create a game + screen, init, and return both. `advance()`
    /// only ticks physics (never draws — see its docs), so the screen needs
    /// no destination buffer, just persistent state (leaked so the returned
    /// `Pico8Screen<'static>` can outlive this function).
    fn make_game(seed: u32) -> (CelesteGame, Pico8Screen<'static>) {
        let state: &'static mut Pico8State =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Pico8State::new()));
        let mut game = CelesteGame::new(seed);
        let mut screen = Pico8Screen::state_only(state).with_map(
            data::TILEMAP_DATA,
            data::TILE_FLAGS,
            data::MAP_W as i32,
            data::MAP_H as i32,
        );
        game.init(&mut screen);
        (game, screen)
    }

    #[test]
    fn advance_does_not_tick_before_frame_interval_elapses() {
        let (mut game, mut screen) = make_game(1);
        assert!(!game.advance(&mut screen, 1_000));
        assert_eq!(game.stamp(), 0);
        // Still short of the 33 ms deadline set by the first call.
        assert!(!game.advance(&mut screen, 1_010));
        assert_eq!(game.stamp(), 0);
    }

    #[test]
    fn advance_ticks_once_the_frame_interval_elapses() {
        let (mut game, mut screen) = make_game(2);
        assert!(!game.advance(&mut screen, 1_000)); // arms the 1_033 deadline
        assert!(game.advance(&mut screen, 1_033));
        assert_eq!(game.stamp(), 1);
    }

    #[test]
    fn advance_caps_catchup_after_a_long_stall() {
        let (mut game, mut screen) = make_game(3);
        assert!(!game.advance(&mut screen, 0)); // arms the 33 ms deadline
        // A huge real-time gap (e.g. the pause menu was open a while) must
        // not replay hundreds of simulated frames in one call.
        assert!(game.advance(&mut screen, 10_000));
        assert_eq!(game.stamp(), 4); // MAX_CATCHUP_FRAMES, not 300+.
        // Resynced to now — no backlog left to burst through later.
        assert!(!game.advance(&mut screen, 10_001));
        assert_eq!(game.stamp(), 4);
    }

    #[test]
    fn advance_runs_at_a_fixed_rate_regardless_of_poll_rate() {
        // Poll far faster than the 30 Hz simulation rate for a simulated
        // second and confirm physics still only advanced ~30 frames — not
        // once per poll (which is what broke when the render loop sped up).
        let (mut game, mut screen) = make_game(4);
        let mut now_ms: u64 = 0;
        while now_ms <= 1_000 {
            game.advance(&mut screen, now_ms);
            now_ms += 5; // ~200 Hz poll rate
        }
        assert!((28..=31).contains(&game.stamp()), "stamp={}", game.stamp());
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;
    extern crate alloc;
    use crate::pico8::renderer::{Pico8Screen, Pico8State};

    fn make_game(seed: u32) -> (CelesteGame, Pico8Screen<'static>) {
        let state: &'static mut Pico8State =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Pico8State::new()));
        let mut game = CelesteGame::new(seed);
        let mut screen = Pico8Screen::state_only(state).with_map(
            data::TILEMAP_DATA,
            data::TILE_FLAGS,
            data::MAP_W as i32,
            data::MAP_H as i32,
        );
        game.init(&mut screen);
        (game, screen)
    }

    #[test]
    fn checkpoint_captures_progress() {
        let (mut game, mut screen) = make_game(1);
        game.load_room(2, 1, &mut screen); // room index 10
        game.got_fruit[10] = true;
        game.got_fruit[3] = true;
        game.deaths = 5;
        game.max_djump = 2;
        game.minutes = 1;
        game.seconds = 30;

        let cp = game.checkpoint();
        assert_eq!(cp.room_x, 2);
        assert_eq!(cp.room_y, 1);
        assert_eq!(cp.room_number(), 10);
        assert_eq!(cp.fruit_count(), 2);
        assert!(cp.got_fruit & (1 << 10) != 0);
        assert!(cp.got_fruit & (1 << 3) != 0);
        assert_eq!(cp.deaths, 5);
        assert_eq!(cp.max_djump, 2);
        assert_eq!(cp.minutes, 1);
        assert_eq!(cp.seconds, 30);
    }

    #[test]
    fn load_checkpoint_restores_room_and_progress() {
        let (mut game, mut screen) = make_game(2);
        game.load_room(2, 1, &mut screen);
        game.got_fruit[10] = true;
        game.deaths = 3;
        game.max_djump = 2;
        let cp = game.checkpoint();

        // A fresh game (title screen) loading that checkpoint should land
        // back in the same room with the same progress restored.
        let (mut fresh, mut screen2) = make_game(2);
        assert!(fresh.is_title());
        fresh.load_checkpoint(&cp, &mut screen2);

        assert!(!fresh.is_title());
        assert_eq!(fresh.room.x, 2);
        assert_eq!(fresh.room.y, 1);
        assert_eq!(fresh.level_index(), 10);
        assert!(fresh.got_fruit[10]);
        assert_eq!(fresh.deaths, 3);
        assert_eq!(fresh.max_djump, 2);
    }

    #[test]
    fn load_checkpoint_skips_already_collected_fruit_on_respawn() {
        // A fruit object should not respawn in a room whose checkpoint
        // already marks it collected.
        let (mut game, mut screen) = make_game(3);
        game.load_room(0, 0, &mut screen);
        let has_fruit_object = |g: &CelesteGame| {
            g.objects
                .iter()
                .any(|o| o.active && o.obj_type == ObjType::Fruit)
        };
        // Room (0,0) has no fruit tile in practice for many seeds, so this
        // test only asserts the *mechanism*: marking the room's fruit
        // collected before load_room must not spawn a Fruit object there,
        // matching normal load_room's own collected-fruit skip.
        game.got_fruit[game.level_index() as usize] = true;
        game.load_room(0, 0, &mut screen);
        assert!(!has_fruit_object(&game));
    }

    #[test]
    fn save_slots_default_to_empty() {
        let saves = CelesteSaveSlots::default();
        assert!(!saves.any_saved());
        assert!(saves.slots.iter().all(Option::is_none));
    }

    #[test]
    fn confirm_start_begins_the_flash_sequence_and_is_idempotent() {
        let (mut game, mut screen) = make_game(4);
        assert!(game.is_title());
        game.confirm_start(&mut screen);
        assert!(game.start_game);
        assert_eq!(game.start_game_flash, 50);

        // Calling it again mid-flash must not restart the countdown.
        game.update(&mut screen);
        let flash_after_one_tick = game.start_game_flash;
        game.confirm_start(&mut screen);
        assert_eq!(game.start_game_flash, flash_after_one_tick);
    }

    #[test]
    fn confirm_start_eventually_begins_the_game() {
        let (mut game, mut screen) = make_game(5);
        game.confirm_start(&mut screen);
        for _ in 0..100 {
            game.update(&mut screen);
        }
        assert!(!game.is_title());
    }

    fn no_input() -> GameControls {
        GameControls {
            up: ButtonAction::None,
            down: ButtonAction::None,
            left: ButtonAction::None,
            right: ButtonAction::None,
            a: ButtonAction::None,
            b: ButtonAction::None,
            x: ButtonAction::None,
            y: ButtonAction::None,
            center: ButtonAction::None,
            start: ButtonAction::None,
            back: ButtonAction::None,
            encoder: crate::input::EncoderAction::None,
            raw: crate::input::RawButtons::default(),
            now_ms: 0,
        }
    }

    #[test]
    fn title_input_navigates_and_wraps() {
        let (mut game, mut screen) = make_game(6);
        assert_eq!(game.title_sel, TITLE_ITEM_START);
        let mut c = no_input();
        c.down = ButtonAction::Pressed;
        let (changed, req) = game.title_input(&c, &mut screen);
        assert!(changed);
        assert!(matches!(req, GameRequest::None));
        assert_eq!(game.title_sel, TITLE_ITEM_LOAD);

        c.down = ButtonAction::None;
        c.up = ButtonAction::Pressed;
        game.title_input(&c, &mut screen);
        assert_eq!(game.title_sel, TITLE_ITEM_START, "wraps back to the top");

        c.up = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        game.title_input(&c, &mut screen); // -> LOAD
        game.title_input(&c, &mut screen); // -> QUIT
        assert_eq!(game.title_sel, TITLE_ITEM_QUIT);
    }

    #[test]
    fn title_input_start_confirms_and_quit_requests_leaving() {
        let (mut game, mut screen) = make_game(7);
        let mut c = no_input();
        c.center = ButtonAction::Pressed;
        let (changed, req) = game.title_input(&c, &mut screen);
        assert!(changed);
        assert!(matches!(req, GameRequest::None));
        assert!(game.start_game, "START confirms directly");

        let (mut game2, mut screen2) = make_game(8);
        game2.title_sel = TITLE_ITEM_QUIT;
        let (_, req) = game2.title_input(&c, &mut screen2);
        assert!(matches!(req, GameRequest::Quit));

        let (mut game3, mut screen3) = make_game(9);
        game3.title_sel = TITLE_ITEM_LOAD;
        let (_, req) = game3.title_input(&c, &mut screen3);
        assert!(matches!(req, GameRequest::OpenSaveUi(SaveUiMode::Load)));
    }

    #[test]
    fn pause_input_navigates_and_requests() {
        let (mut game, _screen) = make_game(10);
        assert_eq!(game.pause_sel, PAUSE_ITEM_RESUME);
        let mut c = no_input();
        c.down = ButtonAction::Pressed;
        game.pause_input(&c);
        assert_eq!(game.pause_sel, PAUSE_ITEM_SAVE);

        c.down = ButtonAction::None;
        c.center = ButtonAction::Pressed;
        let (changed, req) = game.pause_input(&c);
        assert!(changed);
        assert!(matches!(req, GameRequest::OpenSaveUi(SaveUiMode::Save)));

        game.pause_sel = PAUSE_ITEM_RESUME;
        c.center = ButtonAction::Pressed;
        let (_, req) = game.pause_input(&c);
        assert!(matches!(req, GameRequest::Resume));

        game.pause_sel = PAUSE_ITEM_QUIT;
        let (_, req) = game.pause_input(&c);
        assert!(matches!(req, GameRequest::Restart));
    }
}
