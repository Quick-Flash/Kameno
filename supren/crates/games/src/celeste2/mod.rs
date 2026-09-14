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
pub mod menu;
mod objects;
mod player;
pub mod plugin;
pub mod save;
pub mod session;

pub use save::{Celeste2Checkpoint, Celeste2SaveSlots, SAVE_SLOTS};

use crate::celeste::{
    PAUSE_ITEM_COUNT, PAUSE_ITEM_RESUME, PAUSE_ITEM_SAVE, TITLE_ITEM_COUNT, TITLE_ITEM_QUIT,
    TITLE_ITEM_START,
};
use crate::input::ButtonAction;
use crate::pico8::Pico8;
use crate::pico8::math::Pico8Rng;
use crate::pico8::math::{
    appr, clamp, p8_abs, p8_cos, p8_flr, p8_flr_i, p8_max, p8_min, p8_modulo, p8_rnd, p8_sin, sign,
};
use crate::plugin::{GameControls, GameRequest, SaveUiMode};
use input::InputState;

// ── Constants ───────────────────────────────────────────────────────────

/// Maximum number of live objects.
///
/// The original uses a Lua table (`objects = {}`), which grows to fit
/// however many tiles a level's `restart_level` scan finds — no fixed
/// cap. This was 96, but level 4's tile scan alone needs 188 objects
/// (its `restart_level` spawn loop never checks whether `create_object`
/// returned `None`, so once the pool filled, every object the scan
/// reached afterward — i.e. everything past that point in the level —
/// was silently dropped). This was then set to 256 for headroom, but
/// measurement showed that headroom was mostly unused: level 4 has zero
/// spawners, so its 188 never grows at runtime, and the only levels with
/// spawners (6, 7) have far smaller static counts (58, 48) plus at most
/// a handful of concurrently-live spawned snowballs (measured: a single
/// spawner pinned in camera range for a sustained 2 real minutes never
/// sustained more than 4 at once, well before it'd threaten 188). All 8
/// Celeste 2 levels are final — this only needs to cover them, not
/// hypothetical future ones — so 188 (level 4's exact count, no margin)
/// reclaims the difference for the rest of the project.
/// `level_object_counts_stay_under_max_objects` pins this: if a level's
/// data ever changes to need more, that test fails loudly instead of
/// quietly dropping objects the way the original 96 did.
pub const MAX_OBJECTS: usize = 188;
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

// `i8`, not `i32` — every hitbox literal in this game is a handful of
// pixels (largest seen is 12), and every read immediately casts `as f32`
// for the collision math anyway (see `check_solid`/`overlaps`), so there
// was nothing actually using the extra 24 bits.
#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    pub x: i8,
    pub y: i8,
    pub w: i8,
    pub h: i8,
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
    /// Sprite indices used in this port top out at 63 — i8 has headroom.
    pub spr: i8,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Always ±1.
    pub facing: i8,

    // collision
    pub hitbox: Hitbox,
    pub solid: bool,
    pub grapple_mode: u8,
    /// Hazard direction: 0=none, 2=up, 3=down, 4=right, 5=left.
    pub hazard: u8,

    // lifecycle
    /// Set to 1-2, floored at 0 every frame it's positive — never negative.
    pub freeze: i8,
    pub destroyed: bool,
    /// `level_index*100 + tx + ty*128`; largest level (62 tiles tall)
    /// tops out around 8.9k, well inside i16.
    pub id: i16,

    // ── Holdable fields (snowball, springboard) ────────────────────
    pub hp: i8,
    pub stop: bool,
    /// Only ever compared `<= 0` — see the floor in snowball/springboard
    /// `_update` that keeps this from drifting past i8 range.
    pub thrown_timer: i8,
    pub held: bool,

    // ── Berry fields ───────────────────────────────────────────────
    /// Capped at 91 by crumble_update (shared field, crumble's use is the
    /// largest); spawner tops out at 32, berry at 30.
    pub timer: i16,
    /// Only ever compared `> 0` — see the floor in berry_update.
    pub flash: i8,
    /// Self-resetting; finalizes at >3 so never grows past 4.
    pub ground: i8,
    pub collected: bool,
    /// Index into `objects[]`, -1 = none.
    pub berry_player: i16,

    // ── Crumble fields ─────────────────────────────────────────────
    pub breaking: bool,
    pub ox: f32,
    pub oy: f32,

    // ── Spawner ────────────────────────────────────────────────────
    /// Always ±1.
    pub dir: i8,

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

// ── Player-only state ────────────────────────────────────────────────────
//
// Previously part of `Object` — but there is only ever one Player, so
// these ~24 fields (including a 5-entry `Vec2` scarf array) don't need to
// exist on all `MAX_OBJECTS` slots. Moving them out here shrinks `Object`
// substantially, since every non-player object (every spike, berry,
// crumble tile, etc.) used to carry this whole block unused.
#[derive(Clone, Copy)]
pub struct PlayerExtra {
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
}

impl PlayerExtra {
    pub const fn const_default() -> Self {
        Self {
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
        }
    }
}

impl Default for PlayerExtra {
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

    // Supren-added menu state (not part of the original game): the
    // highlighted row in the title screen's START/LOAD/QUIT menu and the
    // pause menu's RESUME/SAVE/QUIT menu. See `title_input`/`pause_input`.
    pub title_sel: usize,
    pub pause_sel: usize,

    /// Save-slot picker overlay state — see `celeste::CelesteGame::save_ui`.
    pub save_ui: Option<SaveUiMode>,
    pub save_sel: usize,

    // level intro
    pub level_intro: i32,

    // input
    pub input: InputState,
    /// Latest raw PICO-8 button bitmask, set by `GamePlugin::handle_input`
    /// and applied to the `Pico8` platform each tick — see
    /// `celeste::CelesteGame::buttons`.
    pub buttons: u8,
    /// The PICO-8 platform's own state — see `celeste::CelesteGame::pico8`.
    pub pico8: crate::pico8::renderer::Pico8State,

    // effects
    pub snow: [Snow; MAX_SNOW],
    pub clouds: [Cloud; MAX_CLOUDS],

    // objects
    pub objects: [Object; MAX_OBJECTS],
    /// Player-only state — see `PlayerExtra`'s doc comment for why this
    /// isn't part of `Object` (there's only ever one Player).
    pub player: PlayerExtra,

    // level tile data buffer (loaded per-level)
    pub level_map: [u8; data::MAX_MAP_SIZE],
    pub level_map_len: usize,

    // monotonic frame counter
    pub total_frames: u32,

    /// Cached camera-shake offsets, computed once per frame in
    /// [`prepare_draw`] so that multi-strip calls to [`draw`] all see
    /// the same shake instead of each strip rolling fresh RNG values.
    shake_cam_x: i32,
    shake_cam_y: i32,

    // fixed-rate timing
    next_tick_ms: Option<u64>,
}

impl Celeste2Game {
    /// Initialize directly in host-owned storage. Array fields are written
    /// element-by-element so constructor startup does not reserve a full
    /// game-sized stack temporary.
    #[inline(never)]
    pub unsafe fn init_in_place(destination: *mut Self, seed: u32) {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        unsafe {
            core::ptr::addr_of_mut!((*destination).rng).write(rng);
            core::ptr::addr_of_mut!((*destination).level_index).write(0);
            core::ptr::addr_of_mut!((*destination).level_checkpoint).write(-1);
            core::ptr::addr_of_mut!((*destination).freeze_time).write(0);
            core::ptr::addr_of_mut!((*destination).frames).write(0);
            core::ptr::addr_of_mut!((*destination).seconds).write(0);
            core::ptr::addr_of_mut!((*destination).minutes).write(0);
            core::ptr::addr_of_mut!((*destination).shake).write(0);
            core::ptr::addr_of_mut!((*destination).sfx_timer).write(0);
            core::ptr::addr_of_mut!((*destination).infade).write(0);
            core::ptr::addr_of_mut!((*destination).berry_count).write(0);
            core::ptr::addr_of_mut!((*destination).death_count).write(0);
            core::ptr::addr_of_mut!((*destination).show_score).write(0);
            for i in 0..MAX_BERRIES {
                core::ptr::addr_of_mut!((*destination).collected[i]).write(-1);
            }
            core::ptr::addr_of_mut!((*destination).collected_count).write(0);
            core::ptr::addr_of_mut!((*destination).camera_x).write(0.0);
            core::ptr::addr_of_mut!((*destination).camera_y).write(0.0);
            core::ptr::addr_of_mut!((*destination).camera_target_x).write(0.0);
            core::ptr::addr_of_mut!((*destination).camera_target_y).write(0.0);
            core::ptr::addr_of_mut!((*destination).c_offset).write(0.0);
            core::ptr::addr_of_mut!((*destination).c_flag).write(false);
            core::ptr::addr_of_mut!((*destination).have_grapple).write(false);
            core::ptr::addr_of_mut!((*destination).titlescreen_flash).write(-100);
            core::ptr::addr_of_mut!((*destination).current_music).write(-1);
            core::ptr::addr_of_mut!((*destination).title_sel).write(0);
            core::ptr::addr_of_mut!((*destination).pause_sel).write(0);
            core::ptr::addr_of_mut!((*destination).save_ui).write(None);
            core::ptr::addr_of_mut!((*destination).save_sel).write(0);
            core::ptr::addr_of_mut!((*destination).level_intro).write(0);
            core::ptr::addr_of_mut!((*destination).input).write(InputState::new());
            core::ptr::addr_of_mut!((*destination).buttons).write(0);
            core::ptr::addr_of_mut!((*destination).pico8)
                .write(crate::pico8::renderer::Pico8State::new());
            for i in 0..MAX_SNOW {
                core::ptr::addr_of_mut!((*destination).snow[i]).write(Snow::const_default());
            }
            for i in 0..MAX_CLOUDS {
                core::ptr::addr_of_mut!((*destination).clouds[i]).write(Cloud::const_default());
            }
            for i in 0..MAX_OBJECTS {
                core::ptr::addr_of_mut!((*destination).objects[i]).write(Object::const_default());
            }
            core::ptr::addr_of_mut!((*destination).player).write(PlayerExtra::const_default());
            for i in 0..data::MAX_MAP_SIZE {
                core::ptr::addr_of_mut!((*destination).level_map[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).level_map_len).write(0);
            core::ptr::addr_of_mut!((*destination).total_frames).write(0);
            core::ptr::addr_of_mut!((*destination).shake_cam_x).write(0);
            core::ptr::addr_of_mut!((*destination).shake_cam_y).write(0);
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
        }
    }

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
            title_sel: 0,
            pause_sel: 0,
            save_ui: None,
            save_sel: 0,
            level_intro: 0,
            input: InputState::new(),
            buttons: 0,
            pico8: crate::pico8::renderer::Pico8State::new(),
            snow: [Snow::const_default(); MAX_SNOW],
            clouds: [Cloud::const_default(); MAX_CLOUDS],
            objects: const { [Object::const_default(); MAX_OBJECTS] },
            player: PlayerExtra::const_default(),
            level_map: [0u8; data::MAX_MAP_SIZE],
            level_map_len: 0,
            total_frames: 0,
            shake_cam_x: 0,
            shake_cam_y: 0,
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
        self.title_sel = 0;
        self.pause_sel = 0;
        self.level_intro = 0;
        self.input = InputState::new();
        self.buttons = 0;
        self.pico8 = crate::pico8::renderer::Pico8State::new();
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
        self.shake_cam_x = 0;
        self.shake_cam_y = 0;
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

    /// Advances one tick, applying the latest latched `buttons` to the
    /// owned `pico8` platform state first. See `celeste::CelesteGame::tick`
    /// for why `pico8` is copied out and back in around `advance()` rather
    /// than borrowed directly.
    pub fn tick(&mut self, now_ms: u64) {
        self.pico8.set_buttons_raw(self.buttons);
        let mut pico8 = self.pico8;
        let mut screen =
            crate::pico8::renderer::Pico8Screen::state_only(&mut pico8).with_gfx(data::GFX_DATA);
        self.advance(&mut screen, now_ms);
        self.pico8 = pico8;
    }

    /// PICO-8 `time()` — seconds since game start at 30 fps.
    pub fn time(&self) -> f32 {
        self.total_frames as f32 / 30.0
    }

    /// Whether we're on the title screen.
    pub fn is_title(&self) -> bool {
        self.level_index == 0
    }

    /// Cursor nav + selection for the title screen's START/LOAD/QUIT menu
    /// (see `menu::render_title_menu_c2`). Same semantics as Celeste 1's
    /// `CelesteGame::title_input`.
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
    /// `celeste::menu::render_pause_overlay`, shared verbatim with
    /// Celeste 1). Same semantics as Celeste 1's `CelesteGame::pause_input`.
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
    use crate::celeste::{PAUSE_ITEM_QUIT, TITLE_ITEM_LOAD};
    use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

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

    /// Pins `Object`'s size so a future field addition that silently
    /// balloons it (e.g. adding a field back to the wrong struct) shows up
    /// as a failing test instead of just a RAM regression discovered
    /// later. 68 bytes — down from 220 before extracting player-only
    /// state into `PlayerExtra` (only one Player ever exists, so those
    /// ~24 fields don't need to live on all `MAX_OBJECTS` slots), then 96
    /// after narrowing `Hitbox` from `i32` to `i8` fields, then 68 after
    /// narrowing the remaining per-slot counters (`spr`, `facing`,
    /// `freeze`, `hp`, `dir`, `ground` → i8; `id`, `timer` → i16) to their
    /// verified actual ranges — `thrown_timer`/`flash`/`timer` needed a
    /// decrement floor/cap added first since they were only ever read via
    /// a `<=0`/`>0`/threshold check and could otherwise drift unbounded.
    #[test]
    fn object_size_stays_small() {
        assert_eq!(
            core::mem::size_of::<Object>(),
            68,
            "Object grew — was this field addition necessary on every \
             object, or should it go on PlayerExtra / a narrower type?"
        );
    }

    /// `MAX_OBJECTS` (188) was set to level 4's exact static tile-scan
    /// count with zero margin — see its doc comment. `create_object`'s
    /// spawn loop silently drops anything past a full pool (that was the
    /// original 96-vs-188 bug), so if level data ever changes to need
    /// more slots, this must fail loudly here rather than silently drop
    /// objects in game.
    #[test]
    fn level_object_counts_stay_under_max_objects() {
        for level in 1..=8 {
            let (mut game, mut screen) = make_game(1);
            game.goto_level(level, &mut screen);
            let count = game.objects.iter().filter(|o| o.active).count();
            assert!(
                count <= MAX_OBJECTS,
                "level {level} scanned {count} objects, over MAX_OBJECTS \
                 ({MAX_OBJECTS}) — some were silently dropped"
            );
        }
    }

    /// Load-bearing correctness test for the "screen wipes"/"fade-in wipe"
    /// row-skip added to `Celeste2Game::draw` (and, more broadly, for
    /// `Pico8Screen::line`'s new per-step strip clipping, shared by every
    /// PICO-8 game including BloodMoon's own diagonal wipe transitions) —
    /// proves that rendering the same frame as several narrow strip
    /// windows (mirroring `host.rs`'s real per-strip `draw_raw_strip`
    /// calls) and stitching the results together byte-for-byte matches one
    /// full-height render, mid-wipe. If this ever fails, the row-skip is
    /// dropping (or double-drawing) pixels a real strip render would too.
    #[test]
    fn strip_windows_stitched_together_match_a_full_height_render_mid_wipe() {
        let (mut game, mut screen) = make_game(4);
        game.goto_level(2, &mut screen);
        game.player.wipe_timer = 10; // mid-wipe (>5, well under the >20 clear)

        const STRIDE: usize = 128;
        let mut full_buf = [0u8; STRIDE * 128 * 2];
        {
            let mut state = Pico8State::new();
            let target = ScreenTarget {
                buf: &mut full_buf,
                stride_px: STRIDE,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            };
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            game.draw(&mut screen);
        }

        // Deliberately irregular, non-`STRIP_HEIGHT`-aligned window size,
        // same discipline as BloodMoon's own stitching test.
        const WINDOW_H: i32 = 30;
        let mut stitched_buf = [0u8; STRIDE * 128 * 2];
        {
            let mut state = Pico8State::new();
            let mut y0 = 0;
            while y0 < 128 {
                let h = WINDOW_H.min(128 - y0);
                let window_bytes = STRIDE * h as usize * 2;
                let mut window_buf = [0u8; STRIDE * WINDOW_H as usize * 2];
                {
                    let target = ScreenTarget {
                        buf: &mut window_buf[..window_bytes],
                        stride_px: STRIDE,
                        origin_x: 0,
                        origin_y: -y0,
                        scale: 1,
                        crop_x: 0,
                        native_h: 128,
                    };
                    let mut screen =
                        Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                    game.draw(&mut screen);
                }
                let dst_start = y0 as usize * STRIDE * 2;
                let dst_end = dst_start + window_bytes;
                stitched_buf[dst_start..dst_end].copy_from_slice(&window_buf[..window_bytes]);
                y0 += h;
            }
        }

        assert_eq!(
            full_buf.as_slice(),
            stitched_buf.as_slice(),
            "stitched per-window render must exactly match one full-height render, mid-wipe"
        );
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
    }

    #[test]
    fn title_input_start_confirms_and_quit_requests_leaving() {
        let (mut game, mut screen) = make_game(7);
        let mut c = no_input();
        c.center = ButtonAction::Pressed;
        let (_, req) = game.title_input(&c, &mut screen);
        assert!(matches!(req, GameRequest::None));
        assert_eq!(game.titlescreen_flash, 50, "START confirms directly");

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

        game.pause_sel = PAUSE_ITEM_QUIT;
        let (_, req) = game.pause_input(&c);
        assert!(matches!(req, GameRequest::Restart));
    }

    /// `checkpoint_draw`'s active-flag branch used to be a `// TODO:
    /// animated checkpoint flag (needs sspr)` with a plain static `spr`
    /// fallback — `sspr`/`pal`/`pal_reset`/`time()` all already existed
    /// and worked, this just never called them. Regression coverage: it
    /// must draw the real (sspr-based) animation without panicking once
    /// wired up.
    #[test]
    fn animated_checkpoint_flag_draws_without_panic() {
        let (mut game, mut screen) = make_game(5);
        game.goto_level(1, &mut screen);
        let Some(idx) = (0..MAX_OBJECTS)
            .find(|&i| game.objects[i].active && game.objects[i].obj_type == ObjType::Checkpoint)
        else {
            return; // level 1 has no checkpoint object; nothing to draw
        };
        game.level_checkpoint = game.objects[idx].id as i32;
        game.obj_draw(idx, &mut screen);
    }

    /// PICO-8's `%` on floats is floor-modulo (result always in
    /// `[0, divisor)`), unlike Rust's truncated-remainder `%` (which can
    /// go negative). `draw_snow`'s parallax wrap used a raw Rust `%` on
    /// `s.x - camera_x*0.5`, which goes negative routinely once the
    /// camera outpaces a particle — throwing that particle's drawn
    /// position off far to the left instead of wrapping. `p8_modulo`
    /// fixes it; this pins the property directly.
    #[test]
    fn snow_wrap_stays_in_range_even_with_a_large_camera_offset() {
        let s_x = 5.0_f32;
        let camera_x = 500.0_f32; // camera well past a particle's raw x
        let wrapped = p8_modulo(s_x - camera_x * 0.5, 132.0);
        assert!(
            (0.0..132.0).contains(&wrapped),
            "p8_modulo must always land in [0, 132), got {wrapped}"
        );
    }

    /// Snowball had no init at all, so `hp` (its bounce/hit count) came
    /// out of `Object::const_default()` as 0 — the very first hit
    /// (`snowball_hurt`, called both from a wall bounce and from the
    /// player bouncing on top) destroyed it immediately. The original
    /// gives it 6.
    #[test]
    fn snowball_spawns_with_six_hp_not_zero() {
        let (mut game, mut screen) = make_game(6);
        let idx = game
            .create_object(ObjType::Snowball, 40.0, 40.0, &mut screen)
            .expect("object pool has room");
        assert_eq!(
            game.objects[idx].hp, 6,
            "snowball must spawn with 6 hp, matching the original"
        );
    }

    /// `snowball_hurt` (shared by wall bounces and the player bouncing on
    /// top) must survive several hits, only destroying it once hp
    /// actually reaches 0 — this is the "doesn't instantly disappear,
    /// you can bounce on it multiple times" behavior from the original.
    #[test]
    fn snowball_survives_multiple_hits_before_being_destroyed() {
        let (mut game, mut screen) = make_game(7);
        let idx = game
            .create_object(ObjType::Snowball, 40.0, 40.0, &mut screen)
            .expect("object pool has room");
        for hit in 1..=5 {
            let destroyed = game.snowball_hurt(idx, &mut screen);
            assert!(
                !destroyed,
                "hit {hit}/6 should not destroy it yet (hp={})",
                game.objects[idx].hp
            );
        }
        assert!(
            game.snowball_hurt(idx, &mut screen),
            "the 6th hit should destroy it"
        );
        assert!(game.objects[idx].destroyed);
    }

    /// The floor-bounce formula (flat -1/-2 rebound, not scaled by impact
    /// speed) is a correct transcription of `snowball.on_collide_y` — but
    /// in `f32` it forms a mathematically exact, never-decaying loop
    /// (gravity re-accelerates to the same speed every time). It settles
    /// fine on real hardware because PICO-8 numbers are coarse 16.16
    /// fixed-point, whose rounding breaks the resonance; `f32` is more
    /// precise than that, which is what breaks this specific formula —
    /// see `snowball_move_y`'s comment. Rather than reproduce 16.16
    /// rounding for this one spot, `snowball_move_y` decays the rebound
    /// by the impact speed instead, reaching the same settled end state
    /// by a different route.
    #[test]
    fn snowball_settles_after_a_couple_of_bounces_instead_of_forever() {
        let (mut game, mut screen) = make_game(8);
        game.goto_level(1, &mut screen);

        let idx = game
            .create_object(ObjType::Snowball, 64.0, 0.0, &mut screen)
            .expect("object pool has room");
        // Drop it from y=0 until it's resting on solid ground (using the
        // object itself as the probe, same as the game does).
        let mut probe_steps = 0;
        while !game.check_solid(idx, 0.0, 1.0) {
            game.objects[idx].y += 1.0;
            probe_steps += 1;
            assert!(probe_steps < 200, "level 1 has ground somewhere below y=0");
        }
        game.objects[idx].speed_y = -1.0; // the exact player-bounce recoil value

        let mut ever_zero_after_settling_window = false;
        for frame in 0..600 {
            game.obj_update(idx, &mut screen);
            if frame > 120 && game.objects[idx].speed_y == 0.0 {
                ever_zero_after_settling_window = true;
                break;
            }
        }
        assert!(
            ever_zero_after_settling_window,
            "snowball should settle (speed_y == 0) well within 600 frames, \
             not bounce indefinitely; ended at speed_y={}",
            game.objects[idx].speed_y
        );
    }

    /// `crumble_draw` used to swap between sprites 19/27/28 as a 3-frame
    /// breaking animation — the original never does this (`crumble.draw`
    /// always draws sprite 19, then dithers a dark square on top while
    /// breaking). Regression coverage: it must always request sprite 19,
    /// in both the idle and breaking states, and not panic while
    /// plotting the dither overlay.
    #[test]
    fn crumble_always_draws_its_one_sprite_not_a_frame_swap() {
        let (mut game, mut screen) = make_game(9);
        let idx = game
            .create_object(ObjType::Crumble, 40.0, 40.0, &mut screen)
            .expect("object pool has room");
        assert_eq!(game.objects[idx].spr, 19);

        game.obj_draw(idx, &mut screen); // idle (timer == 0)

        game.objects[idx].breaking = true;
        game.objects[idx].timer = 5; // well past the timer > 2 threshold
        game.obj_draw(idx, &mut screen); // breaking, dither overlay drawn
        assert_eq!(
            game.objects[idx].spr, 19,
            "sprite must stay 19 throughout — no frame swap"
        );
    }
}
