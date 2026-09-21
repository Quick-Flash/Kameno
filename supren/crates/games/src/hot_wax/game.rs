/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Top-level turn loop — `_init`/`_update`'s globals (`hot_wax.p8:14-38`),
//! `init_game`/`update_game`/`end_turn`/`new_turn` (`hot_wax.p8:75-235`).
//!
//! # The state machine is not a clean enum — read this before touching it
//!
//! `update_game`'s dispatcher (`if TITLE then ... elseif GAMEOVER then
//! ... elseif wait then ... elseif playing then ... elseif dropping then
//! ... elseif bombing then ... elseif burning then ... elseif falling
//! then ...`) looks like it should collapse into one mutually-exclusive
//! Rust enum. It can't, because the underlying flags are **not** all
//! mutually exclusive — only the *dispatch priority* makes it look that
//! way:
//!
//! - `TITLE` and `GAMEOVER` are sticky overrides. `init_game`'s
//!   `new_turn()` sets `playing=true` (via `new_piece`) even while
//!   `TITLE` is still `true` (nothing clears `TITLE` until the player
//!   presses the drop button), and `new_piece`'s game-over check can set
//!   `GAMEOVER` while that *same* `new_turn()` call is also setting
//!   `playing=true` right after it. Both linger, checked-but-inert,
//!   underneath whichever of `playing`/`dropping`/etc. is separately
//!   true — because `TITLE`/`GAMEOVER` are checked *first* in the
//!   `if/elseif` chain, they win regardless.
//! - `wait` is a **pause overlay**, not a replacement state:
//!   `hot_wax.p8:167` (`if update_fires() then wait=wait or 0.25`) and
//!   `:172` (`else falling,burning=true`) — the *true* branch does **not**
//!   clear `burning`. So while `wait` counts down, `burning` is still
//!   `true` underneath; once `wait` clears (`nil`), dispatch falls
//!   through past it to `elseif burning then` again, re-entering
//!   `update_fires()`. Same pattern for `falling`+`wait=0.05`
//!   (`hot_wax.p8:174`).
//!
//! So this ports as independent fields (`title: bool`, `game_over:
//! Option<f32>`, `wait: Option<f32>`, `playing`/`dropping`/`bombing`/
//! `burning`/`falling`/`locking: bool`), exactly mirroring the source's
//! own flags, rather than a compressed enum that would silently need to
//! re-derive these exact coexistence rules to stay correct.
//!
//! A second landmine, specific to the *values* these flags get set to:
//! every transition in the source uses Lua's "fewer RHS values than LHS
//! variables" idiom to set one flag `true` and simultaneously clear
//! several others to `nil` in one statement — e.g. `end_turn`'s
//! `bombing,burning,dropping,playing = true` sets `bombing=true` and
//! sets `burning`/`dropping`/`playing` to `nil`, **not** all four to
//! `true`. Every occurrence below (`hot_wax.p8:132,160,168,219,232`) was
//! individually re-verified against the source text rather than assumed
//! from a first read — an easy place to introduce a silent behavior
//! change by porting it as "set all listed flags true".

use super::camera::Camera;
use super::screen::{MapRam, SpriteFlagsRam};
use super::tables::{CircleTables, ColorTables, PieceTables};
use super::{fire, gravity, particles, piece};
use crate::pico8::math::{Pico8Rng, p8_flr, p8_rnd};
use crate::plugin::GameControls;

/// `DIRS={[0]={-1,0}, {1,0}, {0,-1}, {0,1}}` (`hot_wax.p8:15`) — left,
/// right, up, down, in that index order (matches `fget`'s flag-bit
/// order elsewhere: bit0=left, bit1=right, bit2=up, bit3=down).
pub const DIRS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// `PLT` (`hot_wax.p8:24-25`) — the title-fade / `boom_fx` palette
/// table. Values are raw PICO-8 hardware color literals: 0-15 for the
/// normal palette, 0x80-0x8f (128-143) for the "secret" dark bank
/// `poke(0x5f2e,1)` unlocks — passed straight through to
/// `HotWaxScreen::pal_screen`, which already translates that range (see
/// its own doc comment). A plain constant, never mutated after
/// `_init()` sets it once.
pub const PLT: [i32; 16] = [
    0x80, 0x8c, 0x88, 0x03, 0x89, 0x8a, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
];

pub const BOARD_W: i32 = 9;
pub const BOARD_H: i32 = 20;
pub const BOARD_CELLS: usize = (BOARD_W * BOARD_H) as usize; // 180

/// `irnd(n) = flr(rnd(n))` (`hot_wax.p8:1943`).
pub fn irnd(rng: &mut Pico8Rng, n: f32) -> i32 {
    p8_flr(p8_rnd(rng, n)) as i32
}

/// One `BURNIN[a]` entry (`hot_wax.p8:552` onward, phase 5 territory —
/// only its *shape* and `init_game`'s two preset values matter yet).
/// `dirs[sd]` mirrors `tbl[sd]` for `sd` in `DIRS`' 0..3 index range;
/// `new`/`caught` mirror the named fields `spread_fire`/`catch_fire`
/// set on freshly-created entries.
#[derive(Clone, Copy, Default)]
pub struct BurnCell {
    pub dirs: [Option<f32>; 4],
    pub new: bool,
    pub caught: bool,
}

pub struct Player {
    pub cur: i32,
    pub a: i32,
    pub x: i32,
    pub y: i32,
    pub tim: f32,
    pub lvl: i32,
    pub prog: i32,
    /// `score`/`qscore` are only ever written by `add_score` (phase 7,
    /// not yet ported) — stored here for completeness with `_init`'s
    /// literal `ptbl(split"lvl,prog,score,qscore", split"1,0,0,0")`, but
    /// nothing in this phase reads or writes them beyond that initial 0.
    pub score: i32,
    pub qscore: i32,
    /// `p.nxt`/`p.nxta`/`p.nxtfire`/`p.nxtbomb` all start `nil` in the
    /// source and are read with `x or <default>` — since `0` is a
    /// *valid, meaningfully different from nil* value for every one of
    /// these (piece id 0 is the fire piece; rotation 0 is a real
    /// rotation), `Option<i32>` is required to distinguish "never set,
    /// use the default" from "explicitly 0". Modeling these as bare
    /// `i32` defaulting to 0 would silently break `new_piece`'s very
    /// first call (see that function's own doc comment).
    pub nxt: Option<i32>,
    pub nxta: Option<i32>,
    pub nxtfire: Option<i32>,
    pub nxtbomb: Option<i32>,
}

impl Player {
    /// `ptbl(split"lvl,prog,score,qscore", split"1,0,0,0")` (`hot_wax.p8:76`).
    pub fn new() -> Self {
        Self {
            cur: 0,
            a: 0,
            x: 0,
            y: 0,
            tim: 0.0,
            lvl: 1,
            prog: 0,
            score: 0,
            qscore: 0,
            nxt: None,
            nxta: None,
            nxtfire: None,
            nxtbomb: None,
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

/// All non-rendering game state — everything `update_game` and the
/// functions it calls touch. Rendering (`fb`/`HotWaxState`) stays on
/// `HotWaxLive`; this is the "PICO-8 globals" side of the port.
pub struct HotWaxGame {
    pub map_ram: MapRam,
    pub flags_ram: SpriteFlagsRam,
    pub colors: ColorTables,
    pub circles: CircleTables,
    pub pieces: PieceTables,

    pub player: Player,
    pub camera: Camera,
    pub rng: Pico8Rng,

    /// `t`/`dt` (`hot_wax.p8:14,39`) — elapsed time and this frame's
    /// step, advanced by a fixed `dt` per logic frame (0.03), not measured
    /// wall-clock delta. `slow` remains a visual effect flag; it must not
    /// throttle game simulation.
    /// source, where `_update` is called once per PICO-8 frame
    /// regardless of real elapsed time.
    pub t: f32,
    pub dt: f32,
    /// `SLOW` (`hot_wax.p8:39`) — set/cleared by `boom_fx` (phase 7, not
    /// yet ported); always `false` until then.
    pub slow: bool,

    /// `DIFF` (`hot_wax.p8:6`) — 1/2/3, selected on the title screen.
    pub diff: i32,

    pub title: bool,
    /// `GAMEOVER` (`hot_wax.p8:33` `nil`, set to `t` on game over).
    pub game_over: Option<f32>,
    /// `LVLUP` (`hot_wax.p8:33` `nil`, set to `t` in `new_turn` on a
    /// level-up) — drives `draw_ui`'s brief "LVL" text flash. `None`
    /// reads back as `t - (-5)`, same as the source's `LVLUP or -5`.
    pub lvlup: Option<f32>,
    pub wait: Option<f32>,
    pub playing: bool,
    pub locking: bool,
    pub dropping: bool,
    pub bombing: bool,
    pub burning: bool,
    pub falling: bool,

    /// `local _holddown` (`hot_wax.p8:94`) — a file-scoped Lua upvalue
    /// that persists across `update_game` calls, not a true per-call
    /// local; modeled as a field for the same reason.
    pub holddown: Option<i32>,

    pub burnin: [Option<BurnCell>; BOARD_CELLS],
    /// `GPN[g]` (`hot_wax.p8:76`) — live tile count per connected group
    /// id. 1-indexed to match `get_gn`'s `local i=1` start; index 0 is
    /// unused padding. Sized to the worst case (every board cell its own
    /// group) so `get_gn` can never run out of slots.
    pub gpn: [i32; BOARD_CELLS + 1],

    /// `local cont` (`hot_wax.p8:587`) — `update_fires`'s in-progress
    /// snapshot and cursor, resumed across calls. Kept in place so each
    /// burn tick does not move/copy the whole snapshot through an `Option`.
    pub fire_snapshot: [Option<BurnCell>; BOARD_CELLS],
    pub fire_cursor: usize,
    pub fire_active: bool,

    /// `gravdrop` (`hot_wax.p8:753`) — tile ids that just settled after
    /// a gravity drop, keyed by board index (`y*9+x`), consumed by
    /// `check_catch`. Populated by `gravity::drop_group`.
    pub gravdrop: [Option<i32>; BOARD_CELLS],

    pub gravity: gravity::GravityScratch,

    pub particles: particles::Particles,
    pub pending_sfx: Option<u8>,
    pub pending_music: Option<i16>,
}

impl HotWaxGame {
    pub fn new(
        map_ram: MapRam,
        flags_ram: SpriteFlagsRam,
        colors: ColorTables,
        circles: CircleTables,
        pieces: PieceTables,
        seed: u64,
    ) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed as u32);
        Self::new_with_rng(map_ram, flags_ram, colors, circles, pieces, rng)
    }

    /// Same as [`Self::new`], but takes an already-seeded (and possibly
    /// already-advanced) RNG directly instead of reseeding from scratch.
    /// `run()` (`hot_wax.p8:1487`, the cart-restart call reached from
    /// `draw_ui`'s GAMEOVER prompt) never calls `srand()` anywhere in the
    /// source, so PICO-8's RNG carries on from wherever it was rather
    /// than resetting — restarting through this entry point instead of
    /// [`Self::new`] preserves that.
    pub fn new_with_rng(
        map_ram: MapRam,
        flags_ram: SpriteFlagsRam,
        colors: ColorTables,
        circles: CircleTables,
        pieces: PieceTables,
        rng: Pico8Rng,
    ) -> Self {
        let mut burnin: [Option<BurnCell>; BOARD_CELLS] = [None; BOARD_CELLS];
        let preset = BurnCell {
            dirs: [None, Some(0.0), Some(2.0), None],
            new: false,
            caught: false,
        };
        burnin[169] = Some(preset);
        burnin[159] = Some(preset);
        let mut game = Self {
            map_ram,
            flags_ram,
            colors,
            circles,
            pieces,
            player: Player::new(),
            camera: Camera::new(),
            rng,
            t: 0.0,
            dt: 0.03,
            slow: false,
            diff: 1,
            title: true,
            game_over: None,
            lvlup: None,
            wait: None,
            playing: false,
            locking: false,
            dropping: false,
            bombing: false,
            burning: false,
            falling: false,
            holddown: None,
            burnin,
            gpn: [0; BOARD_CELLS + 1],
            fire_snapshot: [None; BOARD_CELLS],
            fire_cursor: 0,
            fire_active: false,
            gravdrop: [None; BOARD_CELLS],
            gravity: gravity::GravityScratch::new(),
            particles: particles::Particles::new(),
            pending_sfx: None,
            pending_music: None,
        };
        game.init_game();
        game.pending_music = Some(0);
        game
    }

    /// Caller supplies valid, aligned storage with no live game. Writes every
    /// field before returning; no references to partially initialized state.
    pub(super) unsafe fn init_unstarted(
        destination: *mut Self,
        map_ram: MapRam,
        flags_ram: SpriteFlagsRam,
        colors: ColorTables,
        circles: CircleTables,
        pieces: PieceTables,
        rng: Pico8Rng,
    ) {
        // init_game: BURNIN=ptbl(split"169,159",{{0,2},{0,2}}) —
        // BOTH keys 169 and 159 get their own `{0,2}` table (Lua array
        // literal: index 1=0, index 2=2 — *not* keyed 0..3 the way
        // `spread_fire`'s `tbl[sd]` reads elsewhere). dirs[0] (sd=0)
        // stays `None`: the literal has no key 0.
        let preset = BurnCell {
            dirs: [None, Some(0.0), Some(2.0), None],
            new: false,
            caught: false,
        };
        // SAFETY: destination is writable uninitialized Self storage. Each
        // field is assigned its normal constructor value. No field owns Drop
        // resources, so unwinding cannot leak a partially built resource.
        unsafe {
            core::ptr::addr_of_mut!((*destination).map_ram).write(map_ram);
            core::ptr::addr_of_mut!((*destination).flags_ram).write(flags_ram);
            core::ptr::addr_of_mut!((*destination).colors).write(colors);
            core::ptr::addr_of_mut!((*destination).circles).write(circles);
            core::ptr::addr_of_mut!((*destination).pieces).write(pieces);
            core::ptr::addr_of_mut!((*destination).player).write(Player::new());
            core::ptr::addr_of_mut!((*destination).camera).write(Camera::new());
            core::ptr::addr_of_mut!((*destination).rng).write(rng);
            core::ptr::addr_of_mut!((*destination).t).write(0.0);
            core::ptr::addr_of_mut!((*destination).dt).write(0.03);
            core::ptr::addr_of_mut!((*destination).slow).write(false);
            core::ptr::addr_of_mut!((*destination).diff).write(1);
            core::ptr::addr_of_mut!((*destination).title).write(true);
            core::ptr::addr_of_mut!((*destination).game_over).write(None);
            core::ptr::addr_of_mut!((*destination).lvlup).write(None);
            core::ptr::addr_of_mut!((*destination).wait).write(None);
            core::ptr::addr_of_mut!((*destination).playing).write(false);
            core::ptr::addr_of_mut!((*destination).locking).write(false);
            core::ptr::addr_of_mut!((*destination).dropping).write(false);
            core::ptr::addr_of_mut!((*destination).bombing).write(false);
            core::ptr::addr_of_mut!((*destination).burning).write(false);
            core::ptr::addr_of_mut!((*destination).falling).write(false);
            core::ptr::addr_of_mut!((*destination).holddown).write(None);
            for i in 0..BOARD_CELLS {
                core::ptr::addr_of_mut!((*destination).burnin[i]).write(None);
                core::ptr::addr_of_mut!((*destination).fire_snapshot[i]).write(None);
                core::ptr::addr_of_mut!((*destination).gravdrop[i]).write(None);
            }
            core::ptr::addr_of_mut!((*destination).burnin[169]).write(Some(preset));
            core::ptr::addr_of_mut!((*destination).burnin[159]).write(Some(preset));
            for i in 0..=BOARD_CELLS {
                core::ptr::addr_of_mut!((*destination).gpn[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).fire_cursor).write(0);
            core::ptr::addr_of_mut!((*destination).fire_active).write(false);
            core::ptr::addr_of_mut!((*destination).gravity).write(gravity::GravityScratch::new());
            core::ptr::addr_of_mut!((*destination).particles).write(particles::Particles::new());
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(None);
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
        }
    }

    /// Build ROM-derived tables directly in final storage. Large table values
    /// never coexist as caller locals during session creation.
    #[inline(never)]
    pub(super) unsafe fn init_from_rom(
        destination: *mut Self,
        rng: Pico8Rng,
        fb: &mut super::screen::IndexedFb,
    ) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).map_ram)
                .write(MapRam::from_rom(super::data::MAP_ROM));
            core::ptr::addr_of_mut!((*destination).flags_ram)
                .write(SpriteFlagsRam::from_rom(super::data::SPRITE_FLAGS));
            core::ptr::addr_of_mut!((*destination).colors)
                .write(ColorTables::build(super::data::GFX_DATA));
            let colors = &*core::ptr::addr_of!((*destination).colors);
            core::ptr::addr_of_mut!((*destination).circles)
                .write(CircleTables::build(&colors.lit, fb));
            let map = &*core::ptr::addr_of!((*destination).map_ram);
            let flags = &mut *core::ptr::addr_of_mut!((*destination).flags_ram);
            core::ptr::addr_of_mut!((*destination).pieces).write(super::tables::init_pieces(
                map,
                flags,
                super::data::GFX_DATA,
                colors,
            ));

            let preset = BurnCell {
                dirs: [None, Some(0.0), Some(2.0), None],
                new: false,
                caught: false,
            };
            core::ptr::addr_of_mut!((*destination).player).write(Player::new());
            core::ptr::addr_of_mut!((*destination).camera).write(Camera::new());
            core::ptr::addr_of_mut!((*destination).rng).write(rng);
            core::ptr::addr_of_mut!((*destination).t).write(0.0);
            core::ptr::addr_of_mut!((*destination).dt).write(0.03);
            core::ptr::addr_of_mut!((*destination).slow).write(false);
            core::ptr::addr_of_mut!((*destination).diff).write(1);
            core::ptr::addr_of_mut!((*destination).title).write(true);
            core::ptr::addr_of_mut!((*destination).game_over).write(None);
            core::ptr::addr_of_mut!((*destination).lvlup).write(None);
            core::ptr::addr_of_mut!((*destination).wait).write(None);
            core::ptr::addr_of_mut!((*destination).playing).write(false);
            core::ptr::addr_of_mut!((*destination).locking).write(false);
            core::ptr::addr_of_mut!((*destination).dropping).write(false);
            core::ptr::addr_of_mut!((*destination).bombing).write(false);
            core::ptr::addr_of_mut!((*destination).burning).write(false);
            core::ptr::addr_of_mut!((*destination).falling).write(false);
            core::ptr::addr_of_mut!((*destination).holddown).write(None);
            for i in 0..BOARD_CELLS {
                core::ptr::addr_of_mut!((*destination).burnin[i]).write(None);
                core::ptr::addr_of_mut!((*destination).fire_snapshot[i]).write(None);
                core::ptr::addr_of_mut!((*destination).gravdrop[i]).write(None);
            }
            core::ptr::addr_of_mut!((*destination).burnin[169]).write(Some(preset));
            core::ptr::addr_of_mut!((*destination).burnin[159]).write(Some(preset));
            for i in 0..=BOARD_CELLS {
                core::ptr::addr_of_mut!((*destination).gpn[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).fire_cursor).write(0);
            core::ptr::addr_of_mut!((*destination).fire_active).write(false);
            core::ptr::addr_of_mut!((*destination).gravity).write(gravity::GravityScratch::new());
            core::ptr::addr_of_mut!((*destination).particles).write(particles::Particles::new());
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(None);
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
        }
    }

    pub(super) fn start(&mut self) {
        self.init_game();
        self.pending_music = Some(0);
    }

    /// `init_game()` — `hot_wax.p8:75-93`. The board-clearing loop is
    /// commented out in the source (see the port plan's board-clear
    /// note); not ported here either, for the same reason.
    fn init_game(&mut self) {
        self.camera = Camera::new(); // init_camera()
        new_turn(self);
    }

    /// `get_gn()` — `hot_wax.p8:1925`: smallest unused group id (1-based).
    pub fn get_gn(&self) -> i32 {
        let mut i = 1usize;
        while i < self.gpn.len() && self.gpn[i] != 0 {
            i += 1;
        }
        // Table exhausted (every group-id slot occupied) — every caller
        // writes this id straight into `gpn`/`verify_done` with no bounds
        // check, so returning one past the end (`gpn.len()`, "nil"-sentinel
        // slot 0 is never a valid answer either) would panic on that write
        // and crash the whole device under panic = "immediate-abort".
        // Clamping to the last valid slot means a fully-saturated board
        // mis-merges one group into another instead — a rare-case visual
        // glitch, not a crash.
        i.min(self.gpn.len() - 1) as i32
    }

    /// `rem_tile(x, y)` — `hot_wax.p8:1911-1924`. Out-of-bounds `(x, y)`
    /// is a defensive no-op on the `BURNIN` index (real PICO-8 would
    /// just write into whatever unrelated memory `y*9+x` lands on for a
    /// wildly out-of-range call — not worth reproducing, and every real
    /// call site already keeps `(x, y)` on the 9×20 board).
    pub fn rem_tile(&mut self, x: i32, y: i32) {
        let g = self.map_ram.gget(x, y);
        if g != 0 {
            let slot = &mut self.gpn[g as usize];
            *slot -= 1;
            if *slot <= 0 {
                *slot = 0; // "nil" sentinel — see `gpn`'s own doc comment
            }
            self.map_ram.gset(x, y, 0);
        }
        self.map_ram.bset(x, y, 0);
        if (0..BOARD_W).contains(&x) && (0..BOARD_H).contains(&y) {
            self.burnin[(y * BOARD_W + x) as usize] = None;
        }
    }
}

/// `add_score(n)` — `hot_wax.p8:1227-1233`. Small and self-contained
/// enough, and directly updating real `Player` fields, to port here in
/// full rather than stub it alongside `render.rs`'s other phase-7 work.
pub fn add_score(game: &mut HotWaxGame, n: i32) {
    game.player.score += n;
    if game.player.score >= 10000 {
        game.player.score -= 10000;
        game.player.qscore += 1;
    }
}

/// `end_turn()` — `hot_wax.p8:213-220`.
///
/// `bombing,burning,dropping,playing = true` sets **only** `bombing`;
/// Lua's multi-assignment sets the extra LHS variables to `nil` when the
/// RHS runs out of values, it does not repeat the single `true`. See
/// this module's own doc comment.
pub fn end_turn(game: &mut HotWaxGame) {
    piece::place(game);
    game.bombing = true;
    game.burning = false;
    game.dropping = false;
    game.playing = false;
}

/// `new_turn()` — `hot_wax.p8:222-234`.
///
/// `playing,locking,dropping,falling,burning = true` sets **only**
/// `playing`; `bombing` is untouched (already `false` by the time this
/// runs in every real call path — see the module doc comment for why
/// that's not accidental).
pub fn new_turn(game: &mut HotWaxGame) {
    if game.player.prog >= 12 {
        game.player.lvl += 1;
        game.player.prog -= 12;
        game.pending_sfx = Some(18);
        game.lvlup = Some(game.t);
    }

    piece::new_piece(game);

    game.playing = true;
    game.locking = false;
    game.dropping = false;
    game.falling = false;
    game.burning = false;
}

/// `btn(b)` — "currently held", checked once per real frame in the
/// source. Reads `c.raw` (the framework's plain currently-down bits,
/// never cleared) rather than the `ButtonAction` edge fields, matching
/// Celeste's already-established `c.raw.a`->bit4/`c.raw.b`->bit5
/// convention (`celeste/plugin.rs`) for O/X — `ButtonAction` fields are
/// for `btnp` below, and get cleared once consumed (see
/// `HotWaxLive::tick`'s doc comment), so checking them here for "is
/// still held" would go stale after a single logic frame.
pub(super) fn btn(c: &GameControls, b: i32) -> bool {
    let held = match b {
        0 => c.raw.left,
        1 => c.raw.right,
        2 => c.raw.up,
        3 => c.raw.down,
        4 => c.raw.a,
        5 => c.raw.b,
        _ => return false,
    };
    held
}

/// `btnp(b)` — "just pressed, held, or auto-repeat pulse", using the
/// framework's own `ButtonAction` edge/repeat computation rather than
/// hand-rolling PICO-8's undocumented repeat timer (a documented,
/// deliberate divergence — see the port plan). Reads the `ButtonAction`
/// fields, which `HotWaxLive::tick` clears back to `None` right after
/// each logic frame consumes them (see its own doc comment) so a
/// `Pressed`/`HeldRepeating` edge fires exactly once, not once per
/// catch-up iteration or real tick until the next fresh input poll.
pub(super) fn btnp(c: &GameControls, b: i32) -> bool {
    let a = match b {
        0 => c.left,
        1 => c.right,
        2 => c.up,
        3 => c.down,
        _ => return false,
    };
    action_active(a)
}

fn action_active(action: crate::input::ButtonAction) -> bool {
    use crate::input::ButtonAction::{Held, HeldRepeating, Pressed};
    matches!(action, Pressed | Held | HeldRepeating)
}

pub(super) fn accept(c: &GameControls) -> bool {
    use crate::input::ButtonAction::Pressed;
    c.b == Pressed || c.center == Pressed
}

/// `mid(a,b,c)` clamp, PICO-8's three-argument median (`hot_wax.p8:108`).
fn mid(a: i32, b: i32, c: i32) -> i32 {
    a.max(b.min(c)).min(b.max(c))
}

/// `update_game()` — `hot_wax.p8:94-181`.
#[inline(never)]
pub fn update_game(game: &mut HotWaxGame, c: &GameControls) {
    // Keep simulation rate stable during boom effects. The old 0.005 value
    // made every wait and particle lifetime take six times longer.
    game.dt = 0.03;
    game.t += game.dt;

    game.camera
        .update(game.title || game.game_over.is_some(), &mut game.rng);
    particles::update_particles(game);

    if game.title {
        if accept(c) {
            for _ in 0..=20 {
                fire::update_fires(game);
            }
            game.title = false;
            game.pending_sfx = Some(4);
        }

        let dd = if btnp(c, 1) {
            1
        } else if btnp(c, 0) {
            -1
        } else {
            0
        };
        game.diff = mid(game.diff + dd, 1, 3);
        if dd != 0 {
            game.pending_sfx = Some(5);
        }
        game.player.lvl = [1, 10, 15][(game.diff - 1) as usize];
    } else if game.game_over.is_some() {
        // elseif GAMEOVER then — empty branch in the source: once set,
        // GAMEOVER is never cleared and update_game does nothing else.
    } else if let Some(w) = game.wait {
        let w = w - game.dt;
        game.wait = if w <= 0.0 { None } else { Some(w) };
    } else if game.playing {
        game.player.tim -= 1.0;

        let dx = if btnp(c, 0) {
            -1
        } else if btnp(c, 1) {
            1
        } else {
            0
        };
        let da = if c.y == crate::input::ButtonAction::Pressed {
            -1
        } else if c.x == crate::input::ButtonAction::Pressed {
            1
        } else {
            0
        };
        let mut dy = if game.player.tim < 0.0 { 1 } else { 0 };

        if accept(c) {
            // -- drop: `dropping,dy,playing = true,2` clears playing too.
            game.dropping = true;
            dy = 2;
            game.playing = false;
            game.pending_sfx = Some(10);
        } else if btn(c, 3) {
            // -- lower
            if game.holddown.is_none_or(|h| h <= 0) {
                game.pending_sfx = Some(game.holddown.unwrap_or(8) as u8);
                game.holddown = Some(2);
                dy = 1;
            } else {
                game.holddown = game.holddown.map(|h| h - 1);
            }
        } else {
            game.holddown = None;
        }

        piece::attempt_move(game, dx, dy, da);
    } else if game.dropping {
        piece::attempt_move(game, 0, 2, 0);
    } else if game.bombing {
        fire::check_bombs(game);
        game.burning = true;
        game.bombing = false;
    } else if game.burning {
        if fire::update_fires(game) {
            // Short pause keeps burn sequencing visible without making a
            // board full of fires feel like quarter-speed gameplay.
            game.wait = Some(game.wait.unwrap_or(0.05));
        } else {
            game.falling = true;
            game.burning = false;
        }
    } else if game.falling {
        if gravity::update_gravity(game) {
            // `wait=0.05` (`hot_wax.p8:174`) throttles gravity to one
            // row per ~2 logic ticks. That's the source's own value —
            // halved here to 0.025 (~1 tick) as an approved, deliberate
            // deviation: a group falling many rows after a big burn
            // pays this pause once per row, so a 19-row fall measured
            // at ~1.74s of mostly-idle waiting (only ~20 of 58 ticks
            // did any actual gravity work — the throttle dominates, not
            // computation). Halving it still animates row-by-row
            // rather than teleporting, just resolves roughly 2x faster.
            game.wait = Some(0.025);
        } else {
            fire::check_snuf(game);
            fire::check_catch(game);
            new_turn(game);
        }
    }
}
