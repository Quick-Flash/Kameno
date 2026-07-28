/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity spawn system — port of `dq` class table, `s()`, `ej` queue, `tp()`.
//!
//! ## Original Lua structure
//! - `dq` — flat table of `{fn, props_str, fn, props_str, …}`, 55 entries.
//!   `dq[n*2-1]` = update function; `dq[n*2]` = comma-separated prop string.
//!   Prop fields (1-indexed): `flags,hp,points,sprt,col,dx,dy,w,ht,g,lyr,cdt,bdy,t2,t3`.
//! - `s(n,x,y,dx_ov,dy_ov)` — create entity of class `n` at (x,y).
//! - `ej` — spawn queue; entries pushed by `ie()` during `dc()` level decode.
//! - `tp()` — drains `ej`, spawning entities as the camera scrolls right.

use super::entity::{ColStr, Entity, EntityPool, SpriteStr, UpdateFn};

// ── ClassDef ──────────────────────────────────────────────────────────────

/// One entry in the `dq` class table.
/// Fields mirror the 15-element props string assigned to each entity on spawn.
#[derive(Clone, Copy)]
pub struct ClassDef {
    pub update_fn: UpdateFn,
    /// Integer bitmask flags (bits 0-7), used by entity update functions.
    pub flags: u8,
    /// Fractional spawn bits in 1/8-multiples (0-7).
    /// bit 0 (1) = 1/8 → singleton; bit 2 (4) = 1/2 → Luigi-only;
    /// bit 1 (2) = 1/4 → preserved for entity update-function use.
    pub frac: u8,
    pub hp: i32,
    pub points: i32,
    /// Initial sprite string (`"0"`, `"107"`, `"149:150"`, etc.)
    pub sprt: &'static str,
    /// Colour remap bytes as raw char string (`"a"`, `"ai"`, `"hi"`, etc.)
    pub col: &'static str,
    pub dx: f32,
    pub dy: f32,
    pub w: f32,
    pub ht: f32,
    pub g: f32,
    pub lyr: i8,
    pub cdt: i32,
    pub bdy: f32,
    pub t2: f32,
    pub t3: f32,
}

impl ClassDef {
    #[allow(clippy::too_many_arguments)]
    const fn new(
        update_fn: UpdateFn, flags: u8, frac: u8, hp: i32, points: i32,
        sprt: &'static str, col: &'static str,
        dx: f32, dy: f32, w: f32, ht: f32, g: f32, lyr: i8,
        cdt: i32, bdy: f32, t2: f32, t3: f32,
    ) -> Self {
        Self { update_fn, flags, frac, hp, points, sprt, col, dx, dy, w, ht, g, lyr, cdt, bdy, t2, t3 }
    }
}

// ── DQ — 55-entry class table ─────────────────────────────────────────────
//
// Transcribed directly from the Lua source. Indices are 0-based here;
// Lua class IDs are 1-based (class n → DQ[n-1]).
//
// `flags`: integer bitmask (0-255).
// `frac`:  fractional bits as 1/8-multiples. bit0=1/8(singleton), bit1=1/4, bit2=1/2(luigi).
//   frac=1 → 0.125, frac=2 → 0.25, frac=4 → 0.5, frac=5 → 0.625, etc.
//   Entity.flags = flags as f32 + frac as f32 * 0.125  (reconstruction on spawn)

use UpdateFn::*;

pub static DQ: [ClassDef; 55] = [
    //                             flags frac  hp pts  sprt       col     dx    dy      w     ht    g   lyr cdt   bdy    t2    t3
    // 1 — ia: player
    ClassDef::new(Ia,      0, 0,  1,  0, "0",       "a",   0.0,  0.0,  6.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 2 — i9: goomba
    ClassDef::new(I9,    254, 0,  1,  2, "107",     "a",  -1.0,  0.0,  7.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 3 — j: green koopa walk
    ClassDef::new(J,     255, 0,  2,  2, "0",       "ai", -1.0,  0.0,  6.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 4 — j: red koopa walk
    ClassDef::new(J,     255, 0,  2,  2, "0",       "hi", -1.0,  0.0,  6.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 5 — j: red koopa shell (dy=6; lyr=-1)
    ClassDef::new(J,     255, 0,  2,  2, "0",       "hi",  0.0,  6.0,  7.0,  0.0, 1.0, -1,  -2,  0.0,  0.0,  0.0),
    // 6 — j: green koopa shell
    ClassDef::new(J,     255, 0,  2,  2, "0",       "ai",  0.0,  0.0,  6.0,  7.0, 0.0,  1,  -1, -2.0,  0.0,  0.0),
    // 7 — j: flying koopa
    ClassDef::new(J,     255, 0,  2,  2, "0",       "ai", -1.0,  0.0,  6.0,  7.0, 0.5,  1,  -1, -2.0,  0.0,  0.0),
    // 8 — j: blue koopa
    ClassDef::new(J,     251, 0,  2,  2, "0",       "ai", -1.0,  0.0,  6.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 9 — ic: chain chomp
    ClassDef::new(Ic,    247, 0,  1,  3, "0",       "a",   0.0, -1.5,  6.0,  7.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 10 — ib: bowser (frac=1: singleton 0.125)
    ClassDef::new(Ib,     95, 1,  0,  6, "0",       "a",   0.0,  0.0,  8.0,  7.0, 0.0,  1,  -1,  0.0,  0.0,  0.0),
    // 11 — ij: thwomp
    ClassDef::new(Ij,    222, 0,  1,  7, "0",       "a",   0.0,  0.0,  6.0, 15.0, 0.7,  1,  -1,  0.0,999.0,999.0),
    // 12 — is: lakitu
    ClassDef::new(Is,     86, 0,  1,  3, "0",       "a",   0.0,  0.0,  8.0, 15.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 13 — ix: bullet bill
    ClassDef::new(Ix,     27, 0,  1,  3, "134",     "a",  -0.8,  0.0,  8.0,  6.0, 0.0,  0, 910,  0.0,  0.0,  0.0),
    // 14 — ip: spiny (spawned by lakitu)
    ClassDef::new(Ip,      0, 0,  0,  1, "0",       "a",   0.0,  0.0,  0.0,  0.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 15 — ig: spiny egg / hammer (frac=5: singleton+luigi, 0.125+0.5=0.625)
    ClassDef::new(Ig,      0, 5,  0,  1, "0",       "a",   0.0,  0.0,  0.0,  0.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 16 — t8: question / brick block
    ClassDef::new(T8,     64, 0,  0,  1, "0",       "a",   0.0, -1.0,  8.0,  8.0, 0.0,  1,   9,  0.0,  0.0,  0.0),
    // 17 — iz: block item (mushroom/flower/star)
    ClassDef::new(Iz,      0, 0,  0,  3, "192",     "a",   0.0, -2.4,  8.0,  1.0, 1.0,  1,  24,  0.0,  0.0,  0.0),
    // 18 — n_: pipe plant (green, up)
    ClassDef::new(NPipe,   0, 0,  0,  7, "139",     "h",   0.0, -0.2,  6.0,  8.0, 0.0,  0, 935,  0.0,  0.0,  0.0),
    // 19 — n_: pipe plant (blue)
    ClassDef::new(NPipe,   0, 0,  0,  7, "140",     "a",   0.0, -0.2,  6.0,  8.0, 0.0,  0, 935,  0.0,  0.0,  0.0),
    // 20 — n_: pipe plant (variant)
    ClassDef::new(NPipe,   0, 0,  0,  7, "141",     "a",   0.0, -0.2,  6.0,  8.0, 0.0,  0, 935,  0.0,  0.0,  0.0),
    // 21 — n_: pipe plant (wide, col="c")
    ClassDef::new(NPipe,   0, 0,  0, 12, "139",     "c",   0.0, -0.2,  6.0,  8.0, 0.0,  0, 935,  0.0,  0.0,  0.0),
    // 22 — fd: fire bar segment
    ClassDef::new(Fd,      0, 0,  0,  0, "143",     "a",   0.0,-0.25,  8.0,  8.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 23-29 — na: moving platform variants
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.0, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.0, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0, -0.5, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.5, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.0, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.0, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Na,      0, 0,  0,  0, "0",       "a",   0.0,  0.0, 24.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 30 — ta: springboard
    ClassDef::new(Ta,     64, 0,  0,  0, "0",       "h",   0.0,  0.0,  8.0, 16.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 31 — i_: coin
    ClassDef::new(ICoin,  17, 0,  0,  0, "0",       "a",   0.0, -1.0,  6.0,  6.0, 0.2,  1, 256,  0.0,  0.0,  0.0),
    // 32 — iy: cheep-cheep
    ClassDef::new(Iy,     16, 0,  1,  0, "135",     "a",   0.0,  0.0,  8.0,  8.0,0.35,  1,   0,  0.0,  0.0,  0.0),
    // 33-38 — nm: sparkle variants
    ClassDef::new(Nm,    192, 0,  0,  0, "136",     "a",   0.0,  1.0,  4.0,  4.0, 1.0,  1, 256,-1.15,  0.0,  0.0),
    ClassDef::new(Nm,     16, 0,  0,  0, "0",       "a",   0.0,  0.0,  3.0,  3.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Nm,     16, 0,  0,  0, "0",       "a",   0.0,  0.0,  3.0,  3.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Nm,     16, 4,  0,  0, "0",       "a",   0.0,  0.0,  3.0,  3.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Nm,     16, 4,  0,  0, "0",       "a",   0.0,  0.0,  3.0,  3.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    ClassDef::new(Nm,     16, 4,  0,  0, "0",       "a",   0.0,  0.0,  3.0,  3.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 39 — iv: balance seesaw
    ClassDef::new(Iv,     81, 0,  0,  0, "149:150", "a",  -0.75, 0.0, 12.0,  4.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 40 — td: bowser fire (frac=2: 1/4 bit → entity.flags=214.25)
    ClassDef::new(Td,    214, 2,  5, 10, "0",       "a",   0.0,  0.0, 14.0, 15.0, 0.5,  1,  -1,  0.0,999.0,999.0),
    // 41 — t6: fireball (small)
    ClassDef::new(T6,      0, 0,  0,  0, "0",       "a",   0.0,  0.0,  8.0,  8.0, 0.0,  1,   5,  0.0,  0.0,  0.0),
    // 42 — t6: fireball (large, frac=2 → entity.flags=0.25)
    ClassDef::new(T6,      0, 2,  0,  5, "0",       "a",   0.0,  0.0,  8.0,  8.0, 0.0,  1,  20,  0.0,  0.0,  0.0),
    // 43 — im: falling platform
    ClassDef::new(Im,      0, 0,  0,  0, "197",     "a",   0.0,  0.0, 16.0,  8.0, 1.0,  1,  48,  0.0,  0.0,  0.0),
    // 44 — ik: cannon
    ClassDef::new(Ik,      0, 0,  0,  0, "203",     "a",   0.0, -0.3,  8.0,  8.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 45 — iq: cannonball
    ClassDef::new(Iq,      0, 0,  0,  0, "204",     "a",   0.0,  0.0,  4.0,  4.0, 1.0,  1,   0,  0.0,  0.0,  0.0),
    // 46 — fn: flagpole top (frac=2 → entity.flags=128.25)
    ClassDef::new(FlagpoleFn, 128, 2, 0, 0, "172",  "a",   0.0,  0.0,  9.0, 17.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 47 — f1: flag (frac=2 → entity.flags=0.25)
    ClassDef::new(F1,      0, 2,  0,  0, "188",     "a",   0.0,  0.0,  8.0,  8.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 48 — fe: score popup (frac=2 → entity.flags=0.25)
    ClassDef::new(Fe,      0, 2,  0,  0, "0",       "a",   0.0,  0.0, 10.0,  8.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
    // 49 — f0: mystery cleanup (cdt=240)
    ClassDef::new(FlagFn,  0, 0,  0,  0, "0",       "a",   0.0,  0.0,  0.0,  0.0, 0.0,  0, 240,  0.0,  0.0,  0.0),
    // 50 — t4: hammer bro (normal)
    ClassDef::new(T4,     84, 0,  0,  3, "0",       "a",   0.0,  0.0,  8.0,  7.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 51 — t4: hammer bro (large, frac=4: luigi-only → entity.flags=68.5)
    ClassDef::new(T4,     68, 4,  0,  3, "0",       "a",   0.0,  0.0,  6.0,  6.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 52 — dt: buzzy beetle (walk, col="vi")
    ClassDef::new(Dt,     87, 0,  0,  3, "0",       "vi", -0.2,  0.0,  6.0,  6.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 53 — dt: buzzy beetle (shell, col="hi")
    ClassDef::new(Dt,     87, 0,  0,  3, "0",       "hi", -0.4,  0.0,  6.0,  6.0, 0.0,  1,   0,  0.0,  0.0,  0.0),
    // 54 — dt: buzzy beetle (winged shell, col="hi")
    ClassDef::new(Dt,     95, 0,  0,  3, "0",       "hi",  0.0, -3.2,  4.0,  4.0,0.25,  1,   0,  0.0,  0.0,  0.0),
    // 55 — iw: lightning cloud (frac=1: singleton → entity.flags=0.125)
    ClassDef::new(Iw,      0, 1,  0,  0, "0",       "a",   0.0,  0.0,  0.0,  0.0, 0.0,  0,   0,  0.0,  0.0,  0.0),
];

// ── Spawn-condition helpers ───────────────────────────────────────────────

/// True if the 1/8 bit (singleton) is set in a ClassDef `frac` byte.
/// `frac` encodes fractional flags in 1/8-multiples; bit 0 = 1/8.
#[inline]
pub fn has_singleton_bit(frac: u8) -> bool {
    frac & 1 != 0
}

/// True if the 1/2 bit (Luigi-only) is set in a ClassDef `frac` byte.
/// `frac` encodes fractional flags in 1/8-multiples; bit 2 = 1/2.
#[inline]
pub fn has_luigi_bit(frac: u8) -> bool {
    frac & 4 != 0
}

// ── SpawnEntry ────────────────────────────────────────────────────────────

/// One entry in the `ej` spawn queue.  Created by `ie()` during `dc()`.
#[derive(Clone, Copy, Default)]
pub struct SpawnEntry {
    /// Entity slot index (1..=48), indexes into the `id` template table.
    pub entnum: u8,
    /// World X position (pixels).
    pub x: f32,
    /// World Y position (pixels).
    pub y: f32,
    /// 0 = not yet spawned; >0 = already processed.
    pub ents: u8,
    /// Initial X velocity override from the level stream.
    pub xv: f32,
    /// Initial Y velocity override from the level stream.
    pub yv: f32,
}

// ── SpawnQueue ────────────────────────────────────────────────────────────

pub const MAX_SPAWN_QUEUE: usize = 128;

/// Fixed-capacity `ej` spawn queue.
pub struct SpawnQueue {
    pub entries: [SpawnEntry; MAX_SPAWN_QUEUE],
    pub len: usize,
}

impl Default for SpawnQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl SpawnQueue {
    pub const fn new() -> Self {
        Self {
            entries: [SpawnEntry { entnum: 0, x: 0.0, y: 0.0, ents: 0, xv: 0.0, yv: 0.0 };
                      MAX_SPAWN_QUEUE],
            len: 0,
        }
    }

    /// Push one entry; returns false if queue is full.
    pub fn push(&mut self, e: SpawnEntry) -> bool {
        if self.len >= MAX_SPAWN_QUEUE {
            return false;
        }
        self.entries[self.len] = e;
        self.len += 1;
        true
    }

    /// Clear all entries (called on level load).
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

// ── spawn_entity ──────────────────────────────────────────────────────────

/// Port of `s(n, x, y, dx_override, dy_override)`.
///
/// Creates an entity of class `class_id` (1-indexed) at `(x, y)`.
/// Requires spawn context globals already set on `ctx`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_entity(
    g: &mut EntityPool,
    no: &mut Option<usize>,
    e2: &mut f32,
    ctx: &SpawnContext,
    class_id: u8,
    x: f32,
    y: f32,
    dx_override: Option<f32>,
    dy_override: Option<f32>,
) {
    let idx = class_id as usize;
    if idx == 0 || idx > DQ.len() {
        return;
    }
    let def = &DQ[idx - 1];

    // Singleton bit → spawn counter check (frac bit 0 = 1/8).
    let singleton_d = if has_singleton_bit(def.frac) { 0.125_f32 } else { 0.0_f32 };

    // Luigi-only check (frac bit 2 = 1/2): skip unless luigi mode or late world.
    if has_luigi_bit(def.frac) && ctx.c < 19 && !ctx.np {
        return;
    }
    // Koopa special case: not(fn==j and c==7).
    if def.update_fn == UpdateFn::J && ctx.c == 7 {
        return;
    }
    // Singleton: (d == 0 or d > e2).
    if singleton_d > 0.0 && singleton_d <= *e2 {
        return;
    }

    let mut entity = Entity {
        id: class_id,
        update_fn: def.update_fn,
        x,
        y,
        grnd: false,
        t: 0,
        hit_timer: 0,
        cx: ctx.i2,
        cy: ctx.it,
        n: ctx.i3,
        xv: ctx.ii,
        yv: ctx.io,
        // Reconstruct the PICO-8 fixed-point flags value from integer + frac parts.
        // All values are exact: frac ∈ {0..7}, 0.125 is 2^-3, so no rounding errors.
        flags: def.flags as f32 + def.frac as f32 * 0.125,
        hp: def.hp,
        points: def.points,
        sprt: SpriteStr::new(def.sprt),
        col: ColStr::new(def.col),
        dx: def.dx,
        dy: def.dy,
        w: def.w,
        ht: def.ht,
        g: def.g,
        lyr: def.lyr,
        cdt: def.cdt,
        bdy: def.bdy,
        t2: def.t2 as i32,
        t3: def.t3 as i32,
        ..Entity::default()
    };

    // Apply overrides (dx_override = `o`, dy_override = `h` in Lua).
    // `no.dx=(o or no.dx)*(no.flags&32>0 and d8 or 1)`
    let dir_factor = if (entity.flags as u8) & 32 != 0 { ctx.d8 } else { 1.0 };
    entity.dx = dx_override.unwrap_or(entity.dx) * dir_factor;
    if let Some(dy) = dy_override {
        entity.dy = dy;
    }

    // Koopa chain init: r"l,chain,0" — nothing yet (stub for later).

    let pool_idx = g.add(entity);
    *no = pool_idx;
    *e2 += singleton_d;
}

// ── SpawnContext ──────────────────────────────────────────────────────────

/// All spawn-system globals needed by `spawn_entity()` and `process_spawn_queue()`.
pub struct SpawnContext {
    /// Level index `c` (1-based), used for Luigi-only / koopa checks.
    pub c: i32,
    /// Luigi mode flag (`np` in Lua).
    pub np: bool,
    /// Player run-speed factor (`d8 = np and .4 or .25`).
    pub d8: f32,
    /// Spawn anchor X (`i2` in Lua, set by `tp()`).
    pub i2: f32,
    /// Spawn anchor Y (`it` in Lua, set by `tp()`).
    pub it: f32,
    /// Spawn group index (`i3` in Lua).
    pub i3: i32,
    /// X velocity override from spawn queue (`ii`).
    pub ii: f32,
    /// Y velocity override from spawn queue (`io`).
    pub io: f32,
}

// ── process_spawn_queue ───────────────────────────────────────────────────

/// Port of `tp()` — activate queued entities as the camera scrolls right.
///
/// `id` is the raw binary template string (split by `:` to get per-entity
/// spawn layout).  Extract from `mario.p8` like `dg` (TODO: id.bin).
///
/// Each entry in `ej` is eligible when `ents==0` and within camera range:
/// - entity 9 (chain chomp): activated when `entry.x >= h`
/// - others: activated when `entry.x >= h + 128`
/// - all: must be `< h + dk` (dk = 384 for water world 4, else 136).
#[allow(unused_variables)]
#[allow(clippy::too_many_arguments)]
pub fn process_spawn_queue(
    ej: &mut SpawnQueue,
    g: &mut EntityPool,
    no: &mut Option<usize>,
    e2: &mut f32,
    ctx: &mut SpawnContext,
    h: f32,
    w: i32,
    id: &[u8],
) {
    let dk = if w == 4 { 384.0_f32 } else { 136.0_f32 };

    for i in 0..ej.len {
        let b = &ej.entries[i];
        if b.ents != 0 {
            continue;
        }
        let in_range = if b.entnum == 9 {
            b.x >= h
        } else {
            b.x >= h + 128.0
        } && b.x < h + dk;

        if !in_range {
            continue;
        }

        // Parse id string: split(id, ':')[entnum] → "class,pos_bytes".
        // TODO: extract id.bin from mario.p8 and include_bytes! here.
        // For now, stub: only spawn if the id entry can be parsed from
        // the provided bytes slice.
        let entry_x = ej.entries[i].x;
        let entry_y = ej.entries[i].y;
        let entnum = ej.entries[i].entnum as usize;
        let xv = ej.entries[i].xv;
        let yv = ej.entries[i].yv;

        if let Some((class_id, pos_bytes)) = parse_id_entry(id, entnum) {
            ctx.i2 = entry_x + 4.0;
            ctx.it = entry_y + 4.0;
            ctx.ii = xv;
            ctx.io = yv;

            let mut e = 0usize;
            let mut group_idx = 0i32;
            while e < pos_bytes.len() {
                ctx.i3 = group_idx;
                let xo = pos_bytes[e] as f32;
                let yo = if e + 1 < pos_bytes.len() { pos_bytes[e + 1] as f32 } else { 0.0 };
                spawn_entity(g, no, e2, ctx, class_id, entry_x + xo, entry_y + yo, None, None);
                ej.entries[i].ents += 1;
                e += 2;
                group_idx += 1;
            }
        }
    }
}

/// Parse `split(id, ':')[entnum]` → `(class_id, pos_bytes)`.
/// Returns `None` if the id slice is empty (not yet extracted).
fn parse_id_entry(id: &[u8], entnum: usize) -> Option<(u8, &[u8])> {
    if id.is_empty() || entnum == 0 {
        return None;
    }
    // Split id by b':' and find the entnum-th segment (1-indexed).
    let mut seg_idx = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i <= id.len() {
        let end_of_seg = i == id.len() || id[i] == b':';
        if end_of_seg {
            seg_idx += 1;
            if seg_idx == entnum {
                let seg = &id[start..i];
                // seg = b"class_id,pos_bytes" — split at first comma.
                if let Some(comma) = seg.iter().position(|&b| b == b',') {
                    let class_bytes = &seg[..comma];
                    let pos_bytes = &seg[comma + 1..];
                    // Parse class_id as decimal ASCII.
                    let mut class_id = 0u16;
                    for &b in class_bytes {
                        if b.is_ascii_digit() {
                            class_id = class_id * 10 + (b - b'0') as u16;
                        }
                    }
                    if class_id > 0 && class_id <= 55 {
                        return Some((class_id as u8, pos_bytes));
                    }
                }
                return None;
            }
            start = i + 1;
        }
        i += 1;
    }
    None
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dq_has_55_entries() {
        assert_eq!(DQ.len(), 55);
    }

    #[test]
    fn dq_player_is_class1() {
        assert_eq!(DQ[0].update_fn, Ia);
        assert_eq!(DQ[0].flags, 0u8);
        assert_eq!(DQ[0].frac, 0u8);
        assert_eq!(DQ[0].hp, 1);
    }

    #[test]
    fn dq_bowser_singleton() {
        let bowser = &DQ[9]; // class 10
        assert_eq!(bowser.update_fn, Ib);
        assert_eq!(bowser.flags, 95u8);
        assert!(has_singleton_bit(bowser.frac), "Bowser should be singleton");
        assert!(!has_luigi_bit(bowser.frac), "Bowser should not be luigi-only");
    }

    #[test]
    fn dq_lightning_cloud_singleton() {
        let iw = &DQ[54]; // class 55
        assert!(has_singleton_bit(iw.frac));
    }

    #[test]
    fn dq_luigi_only_classes() {
        assert!(has_luigi_bit(DQ[35].frac), "class 36 nm should be luigi-only");
        assert!(has_luigi_bit(DQ[50].frac), "class 51 t4 should be luigi-only");
    }

    #[test]
    fn singleton_bit_helper() {
        assert!(has_singleton_bit(1));   // frac=1 → 0.125
        assert!(has_singleton_bit(1));   // frac=1 → 95.125 uses same bit
        assert!(has_singleton_bit(5));   // frac=5 → 0.625 (1+4)
        assert!(!has_singleton_bit(0));  // 0.0
        assert!(!has_singleton_bit(2));  // frac=2 → 0.25
        assert!(!has_singleton_bit(4));  // frac=4 → 0.5
        assert!(!has_singleton_bit(4));  // frac=4 → 68.5
        assert!(!has_singleton_bit(2));  // frac=2 → 128.25
    }

    #[test]
    fn luigi_bit_helper() {
        assert!(has_luigi_bit(4));    // frac=4 → 0.5
        assert!(has_luigi_bit(4));    // frac=4 → 68.5
        assert!(has_luigi_bit(4));    // frac=4 → 16.5
        assert!(has_luigi_bit(5));    // frac=5 → 0.625
        assert!(!has_luigi_bit(0));   // 0.0
        assert!(!has_luigi_bit(1));   // frac=1 → 0.125
        assert!(!has_luigi_bit(1));   // frac=1 → 95.125
        assert!(!has_luigi_bit(2));   // frac=2 → 0.25
    }

    #[test]
    fn spawn_queue_push_and_clear() {
        let mut q = SpawnQueue::new();
        assert_eq!(q.len, 0);
        let ok = q.push(SpawnEntry { entnum: 2, x: 100.0, y: 80.0, ents: 0, xv: 0.0, yv: 0.0 });
        assert!(ok);
        assert_eq!(q.len, 1);
        q.clear();
        assert_eq!(q.len, 0);
    }

    #[test]
    fn parse_id_entry_basic() {
        // id = "2,\x04\x50" means class 2, pos_bytes = [4, 80]
        let id = b"2,\x04\x50";
        let result = parse_id_entry(id, 1);
        assert!(result.is_some());
        let (class, pos) = result.unwrap();
        assert_eq!(class, 2);
        assert_eq!(pos, b"\x04\x50");
    }

    #[test]
    fn parse_id_entry_second_segment() {
        let id = b"2,:3,\x08\x10";
        let result = parse_id_entry(id, 2);
        assert!(result.is_some());
        let (class, pos) = result.unwrap();
        assert_eq!(class, 3);
        assert_eq!(pos, b"\x08\x10");
    }
}
