/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic — a faithful 1:1 Rust port of the PICO-8 game by
//! Maddy Thorson & Noel Berry, via the ccleste C source port.
//!
//! The game logic lives in [`game`] / [`objects`] and calls the [`Pico8`]
//! trait for rendering, input, and audio. The math helpers in [`math`]
//! reproduce PICO-8's RNG and trig exactly. Data (tilemap, sprites, font,
//! palette) will live in [`data`] once Phase 2 lands.
//!
//! # Usage
//!
//! ```ignore
//! let mut celeste = CelesteGame::new(seed);
//! // each frame (30 fps):
//! celeste.update(&mut platform);
//! celeste.draw(&mut platform);
//! ```

pub mod data;
mod game;
pub mod math;
mod objects;
pub mod pico8;
pub mod renderer;

pub use math::Pico8Rng;
pub use pico8::Pico8;

use math::{
    appr, clamp, maybe, p8_abs, p8_cos, p8_flr, p8_flr_i, p8_max, p8_min, p8_modulo, p8_rnd,
    p8_sin, sign,
};

// ── Constants ───────────────────────────────────────────────────────────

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
        Self { x: 0.0, y: 0.0, size: 0.0, is_last: false }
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
        Self { x: 0.0, y: 0.0, spd: 0.0, w: 0.0 }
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
            x: 0.0, y: 0.0, s: 0.0, spd: 0.0,
            off: 0.0, c: 0.0, h: 0.0, t: 0.0,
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

    // player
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

    // player_spawn
    pub state: i32,
    pub delay: i32,
    pub target: Vec2,

    // spring
    pub hide_in: i32,
    pub hide_for: i32,

    // balloon
    pub timer: i32,
    pub offset: f32,
    pub start: f32,

    // fruit / fly_fruit
    pub off: f32,
    pub fly: bool,
    pub step: f32,
    pub sfx_delay: i32,

    // lifeup
    pub duration: i32,
    pub flash: f32,

    // platform
    pub last: f32,
    pub dir: f32,

    // message
    pub text: &'static str,
    pub index: f32,
    pub off2: Vec2i,

    // big_chest
    pub particle_count: i32,

    // flag
    pub score: i32,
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

    // effects
    pub clouds: [Cloud; 17],
    pub particles: [Particle; 25],
    pub dead_particles: [Particle; 8],

    // objects
    pub objects: [Object; MAX_OBJECTS],

    // BigChest particles — shared slot (only one BigChest exists at a time).
    pub chest_particles: [Particle; 50],
    next_obj_id: i16,

    // internal flag for loading-jank simulation
    room_just_loaded: bool,

    // monotonic frame counter for render gating (never wraps in practice)
    total_frames: u32,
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
            clouds: const { [Cloud::const_default(); 17] },
            particles: const { [Particle::const_default(); 25] },
            dead_particles: const { [Particle::const_default(); 8] },
            objects: const { [Object::const_default(); MAX_OBJECTS] },
            chest_particles: const { [Particle::const_default(); 50] },
            next_obj_id: 0,
            room_just_loaded: false,
            total_frames: 0,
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
        for c in &mut self.clouds { *c = Cloud::const_default(); }
        for p in &mut self.particles { *p = Particle::const_default(); }
        for p in &mut self.dead_particles { *p = Particle::const_default(); }
        for o in &mut self.objects { *o = Object::const_default(); }
        for p in &mut self.chest_particles { *p = Particle::const_default(); }
        self.next_obj_id = 0;
        self.room_just_loaded = false;
        self.total_frames = 0;
    }

    /// Initialize the game — sets up clouds, particles, and loads the title
    /// screen room. Must be called once after `new()`, with a `Pico8`
    /// implementation ready.
    pub fn init(&mut self, p8: &mut dyn Pico8) {
        self.init_clouds(p8);
        self.init_particles(p8);
        self.title_screen(p8);
    }

    /// Returns the current level index (0..31).
    pub fn level_index(&self) -> i32 {
        self.room.x % 8 + self.room.y * 8
    }

    /// Returns whether we're on the title screen.
    pub fn is_title(&self) -> bool {
        self.level_index() == 31
    }

    /// Monotonic frame counter — increments every `update()` call.
    /// Used by the UI layer's render gating to detect visual changes.
    pub fn stamp(&self) -> u32 {
        self.total_frames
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
                s: p8_flr(p8_rnd(&mut self.rng, 5.0) / 4.0),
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
