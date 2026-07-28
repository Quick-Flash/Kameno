/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Super Mario Bros. PICO-8 — Rust port of smbp8 V1.04 by jakelomar.
//!
//! A full Mario platformer: 8 worlds × ~5 levels each (38 total), two
//! playable characters (Mario/Luigi), 60 fps, faithful 1:1 port of the
//! original minified PICO-8 Lua source.
//!
//! Reuses `crate::pico8::Pico8` and `crate::pico8::renderer` from the
//! shared PICO-8 platform layer. Game-specific data (sprite sheet, level
//! Huffman blob, offset table) lives in [`data`]; the runtime Huffman
//! decoder lives in [`decode`].

pub mod data;
pub mod decode;
pub mod entity;
pub mod helpers;
pub mod physics;
pub mod plugin;
pub mod session;
pub mod spawn;

use crate::pico8::Pico8;
use crate::pico8::math::Pico8Rng;
use crate::pico8::renderer::Pico8State;

use entity::EntityPool;
use spawn::SpawnQueue;
use heapless::Vec as HVec;

// ── Constants ────────────────────────────────────────────────────────────

/// PICO-8 screen dimensions.
pub const SCREEN_W: i32 = 128;
pub const SCREEN_H: i32 = 128;

/// Game runs at 60 fps (`_update60`).
pub const TARGET_FPS: u32 = 60;
pub const FRAME_MS: u64 = 1000 / TARGET_FPS as u64;

/// Maximum live entities in `g[]` at once.
pub const MAX_ENTITIES: usize = 64;

/// Tile-cache width — covers the maximum level column count derived from
/// the `dx` offset table (last entry 8619 ÷ ~8 nibbles/col ≈ 1077 cols).
pub const NQ_COLS: usize = 1080;

/// Tile-cache layer count (layers 0–13 used by `dc()`).
pub const NQ_LAYERS: usize = 14;

// ── MarioGame ────────────────────────────────────────────────────────────

/// Top-level game struct — owns all global state from the original Lua.
///
/// Variable names intentionally preserved from the minified source for the
/// 1:1 porting pass; a later refactoring session will rename everything.
#[allow(dead_code, non_snake_case)]
pub struct MarioGame {
    // ── PICO-8 platform state ────────────────────────────────────────
    pub pico8: Pico8State,
    pub rng: Pico8Rng,

    // ── Input ────────────────────────────────────────────────────────
    /// Current frame button bitmask (bits 0-5 = left/right/up/down/O/X).
    pub buttons: u8,
    /// Previous frame button bitmask (for `btnp` edge detection).
    pub prev_buttons: u8,

    // ── Entity system ────────────────────────────────────────────────
    /// Entity list (`g` in Lua).
    pub g: EntityPool,

    // ── Camera / scroll ──────────────────────────────────────────────
    /// Camera pixel X (`h` in Lua).
    pub h: f32,

    // ── Level / world ────────────────────────────────────────────────
    /// Current world index 1-8 (`w` in Lua).
    pub w: i32,
    /// Current level index within the world (`c` in Lua).
    pub c: i32,
    /// Screen index within the level (`y` in Lua — named after the variable).
    pub y_screen: i32,

    // ── Tile cache ───────────────────────────────────────────────────
    /// Decoded tile cache — `nq[layer][col]` (`nq` in Lua).
    pub nq: [[u8; NQ_COLS]; NQ_LAYERS],

    // ── Level nibble stream ───────────────────────────────────────────
    /// Nibble source array built from `EL_SRC` at init — `el` in Lua.
    /// el[0] is padding (Lua is 1-indexed); el[1..=8619] hold nibble data.
    pub el: [u8; 8620],

    // ── dc() / level-decode globals ──────────────────────────────────
    /// Column-phase accumulator set by `dc()` — `dp` in Lua.
    pub dp: i32,
    /// DG header byte 1 — `i0` in Lua (tile cols per pattern).
    pub i0: u8,
    /// DG header byte 2 — `i1` in Lua.
    pub i1: u8,
    /// DG header byte 3 — `fa` in Lua.
    pub fa: u8,
    /// World index decoded from level header by `dc()` — `w` already present.
    /// Extra decode output: `tb` in Lua.
    pub tb: i32,
    /// End-frame decoded from level header by `dc()` — `ef` in Lua.
    pub ef: i32,

    // ── Player / HUD state ───────────────────────────────────────────
    /// Player HP 1/2/3 (small/big/fire), 0 = dead (`a.hp` via player entity).
    pub player_hp: i32,
    /// Lives remaining (`ni` in Lua).
    pub ni: i32,
    /// Coin count (`nz` in Lua).
    pub nz: i32,
    /// Score (`d` in Lua, mapped to named field to avoid conflict with Rust `d`).
    pub score: i32,
    /// Timer countdown (`t` in Lua — note: `t` is also entity timer, context-dep).
    pub timer: i32,
    /// Star invincibility timer (`nd` in Lua).
    pub nd: i32,
    /// End-of-level sequence flag (`v` in Lua).
    pub v: i32,

    // ── Spawn system ─────────────────────────────────────────────────
    /// Spawn queue — entities waiting to be activated (`ej` in Lua).
    pub ej: SpawnQueue,
    /// Last spawned entity pool index (`no` in Lua).
    pub no: Option<usize>,
    /// Singleton spawn counter — tracks how many singleton-flagged entities
    /// are alive (`e2` in Lua).
    pub e2: f32,
    /// Luigi mode flag (`np` in Lua).
    pub np: bool,
    /// Player run-speed direction factor (`d8 = np and .4 or .25`).
    pub d8: f32,
    /// Spawn anchor X — set by `tp()` before calling `s()` (`i2` in Lua).
    pub i2: f32,
    /// Spawn anchor Y (`it` in Lua).
    pub it: f32,
    /// Spawn group index within the current `tp()` pattern (`i3` in Lua).
    pub i3: i32,
    /// X velocity passed to spawned entity from spawn queue (`ii` in Lua).
    pub ii: f32,
    /// Y velocity passed to spawned entity from spawn queue (`io` in Lua).
    pub io: f32,

    // ── Misc flags / counters ────────────────────────────────────────
    /// Global gravity (`tc` in Lua).
    pub tc: f32,
    /// Game-over flag (`eb` in Lua).
    pub eb: bool,
    /// Monotonic frame stamp for renderer change detection.
    pub stamp: u32,

    // ── Player physics state ──────────────────────────────────────────
    /// Pool index of the player entity (`a = g[1]` in Lua).
    pub player_idx: usize,
    /// Horizontal direction intent — `nb` in Lua (-1/0/1).
    pub nb: i32,
    /// Current sprite index into n8 — `nv` in Lua.
    pub nv: usize,
    /// Walk-cycle phase 0-2 — `ev` in Lua.
    pub ev: i32,
    /// Walk-cycle counter — `em` in Lua.
    pub em: i32,
    /// Jump frame counter — `nc` in Lua.
    pub nc: i32,
    /// Direction hold timer — `t2` in Lua.
    pub t2: i32,
    /// Fire-effect timer — `eo` in Lua.
    pub eo: i32,
    /// Stomp bounce timer — `e3` in Lua.
    pub e3: i32,
    /// On-vine flag — `e5` in Lua.
    pub e5: bool,
    /// Vine attachment X — `t7` in Lua.
    pub t7: f32,
    /// Underwater-entry timer — `nu` in Lua.
    pub nu: i32,
    /// Death-sequence active — `ds` in Lua.
    pub ds: bool,

    // ── Timers / counters ─────────────────────────────────────────────
    /// Monotonic frame counter — `n3` in Lua.
    pub n3: i32,
    /// Transition countdown timer — `d` in Lua.
    pub d_timer: i32,
    /// Next-level guard timer — `ng` in Lua.
    pub ng: i32,
    /// Invincibility / big-mario timer — `m` in Lua.
    pub m: i32,
    /// Stomp-combo counter — `df` in Lua.
    pub df: i32,
    /// Level-end progress counter — `x` in Lua.
    pub x: i32,
    /// Flagpole score-display timer — `en` in Lua.
    pub en: i32,
    /// Shrink / flash timer — `e0` in Lua.
    pub e0: i32,

    // ── Level-flow flags ──────────────────────────────────────────────
    /// Player is at the flagpole — `nh` in Lua.
    pub nh: bool,
    /// Castle end sequence active — `n9` in Lua.
    pub n9: bool,
    /// Beanstalk / vine-climb timer — `nn` in Lua.
    pub nn: i32,
    /// Saved sublevel before beanstalk — `f3` in Lua.
    pub f3: i32,
    /// Axe-hit flag (Bowser bridge) — `ek` in Lua.
    pub ek: bool,
    /// Bowser alive — `nw` in Lua.
    pub nw: bool,
    /// Title / game-over screen active — `n0` in Lua.
    pub n0: bool,
    /// Warp zone number (0 = none) — `n4` in Lua.
    pub n4: i32,
    /// Warp direction (entering underground) — `du` in Lua.
    pub du: bool,
    /// World-6 secret-level flag — `es` in Lua.
    pub es: bool,
    /// Death-continue flag — `ew` in Lua.
    pub ew: bool,

    // ── Camera / level bounds ─────────────────────────────────────────
    /// Camera target X — `nx` in Lua.
    pub nx: f32,
    /// Entity-spawn distance threshold — `dk` in Lua.
    pub dk: f32,
    /// Camera X lock max (0 = none) — `d6` in Lua.
    pub d6: f32,
    /// Camera Y lock max (0 = none) — `dr` in Lua.
    pub dr: f32,

    // ── Per-frame tg() accumulators ───────────────────────────────────
    /// Fireball count for this frame — `dz` / `i8` in Lua.
    pub i8: i32,
    /// Chain-chomp count for this frame — `d0` / `t1` in Lua.
    pub t1: i32,
    /// Platform X-velocity addon — `dn` in Lua.
    pub dn: f32,
    /// Platform Y-velocity addon — `i4` in Lua.
    pub i4: f32,

    // ── Scoring / title ───────────────────────────────────────────────
    /// Score — `ei` in Lua.
    pub ei: i64,
    /// High score — `e7` in Lua.
    pub e7: i64,
    /// Title character-select index — `et` in Lua.
    pub et: usize,
    /// Title character selected (0=Mario 1=Luigi) — `ey` in Lua.
    pub ey: usize,
    /// Timer decrement per frame — `eg` in Lua.
    pub eg: f32,
    /// Character name string ("mario" / "luigi") — `e9` in Lua.
    pub e9: &'static str,
    /// Character sprite-prefix string — `d4` in Lua.
    pub d4: &'static str,

    // ── Flagpole / castle sequencing ─────────────────────────────────
    /// Flagpole score tier — `tr` in Lua.
    pub tr: usize,
    /// Flagpole animation offset — `en` alias used in i7 (reused field).
    pub f4: u8,
    /// Castle flag x — `fh` in Lua.
    pub fh: u8,

    // ── Pipe / warp ───────────────────────────────────────────────────
    /// Pipe destination data [sublevel, col, dest, x_tile, y_tile] — `ed` in Lua.
    pub ed: HVec<i32, 5>,
    /// Pipe entry r() string active — `er` in Lua (non-empty = pending).
    pub er: heapless::String<64>,
}

impl MarioGame {
    pub fn new(seed: u32) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed);
        Self {
            pico8: Pico8State::new(),
            rng,
            buttons: 0,
            prev_buttons: 0,
            g: EntityPool::new(),
            h: 0.0,
            w: 1,
            c: 1,
            y_screen: 1,
            nq: [[0u8; NQ_COLS]; NQ_LAYERS],
            el: [0u8; 8620],
            dp: 0,
            i0: 0,
            i1: 0,
            fa: 0,
            tb: 0,
            ef: 0,
            player_hp: 1,
            ni: 3,
            nz: 0,
            score: 0,
            timer: 300,
            nd: 0,
            v: 0,
            ej: SpawnQueue::new(),
            no: None,
            e2: 0.0,
            np: false,
            d8: 0.25,
            i2: 0.0,
            it: 0.0,
            i3: 0,
            ii: 0.0,
            io: 0.0,
            tc: 0.2,
            eb: false,
            stamp: 0,
            player_idx: 0,
            nb: 0,
            nv: 1,
            ev: 0,
            em: 0,
            nc: 0,
            t2: 0,
            eo: 0,
            e3: 0,
            e5: false,
            t7: 0.0,
            nu: 0,
            ds: false,
            n3: 0,
            d_timer: 0,
            ng: 0,
            m: 0,
            df: 0,
            x: 0,
            en: 0,
            e0: 0,
            nh: false,
            n9: false,
            nn: 0,
            f3: 0,
            ek: false,
            nw: false,
            n0: true,
            n4: 0,
            du: false,
            es: false,
            ew: false,
            nx: 60.0,
            dk: 136.0,
            d6: 0.0,
            dr: 0.0,
            i8: 0,
            t1: 0,
            dn: 0.0,
            i4: 0.0,
            ei: 0,
            e7: 0,
            et: 0,
            ey: 1,
            eg: 0.0,
            e9: "mario",
            d4: "dhije",
            tr: 0,
            f4: 0,
            fh: 0,
            ed: HVec::new(),
            er: heapless::String::new(),
        }
    }

    // ── Input helpers ─────────────────────────────────────────────────

    /// `btn(b)` — is button `b` currently held?
    pub fn btn(&self, b: i32) -> bool {
        self.buttons & (1 << b) != 0
    }

    /// `btnp(b)` — was button `b` just pressed this frame?
    pub fn btnp(&self, b: i32) -> bool {
        let mask = 1u8 << b;
        (self.buttons & mask != 0) && (self.prev_buttons & mask == 0)
    }

    // ── Lifecycle ────────────────────────────────────────────────────

    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// `_init()` — initialise game state, decode levels, spawn player.
    pub fn game_init(&mut self) {
        // Build el nibble array from EL_SRC (mirrors `for n=8192,12501 do
        // add(el,@n\16) add(el,@n%16) end` in the original _init()).
        // el[0] stays 0 (Lua is 1-indexed); el[1..=8619] hold nibbles.
        decode::build_el(data::EL_SRC, &mut self.el);
        // TODO: call dc() for template and first level
    }

    /// `_update60()` — advance one frame of game logic.
    pub fn advance(&mut self, _screen: &mut crate::pico8::renderer::Pico8Screen<'_>) {
        // TODO: port _update60()
        self.prev_buttons = self.buttons;
        self.stamp = self.stamp.wrapping_add(1);
    }

    /// `_draw()` — render the current frame.
    pub fn draw(&mut self, screen: &mut crate::pico8::renderer::Pico8Screen<'_>) {
        // TODO: port _draw()
        screen.rectfill(0, 0, SCREEN_W - 1, SCREEN_H - 1, 0);
    }
}
