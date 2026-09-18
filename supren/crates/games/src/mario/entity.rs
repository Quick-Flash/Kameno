/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity system for the Mario port.
//!
//! The original Lua uses a flat `g[]` table where every entity is a
//! dynamic table with arbitrary fields. Here each entity is a fat struct
//! carrying every field any entity type ever uses. `UpdateFn` is the
//! dispatch enum replacing the `o.fn` function-pointer field.

use super::MAX_ENTITIES;

// ── UpdateFn ──────────────────────────────────────────────────────────────

/// Which update function this entity runs each frame (`o.fn` in Lua).
/// Variant names match the original minified Lua function names for the
/// 1:1 porting pass — a later refactor will rename them descriptively.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UpdateFn {
    #[default]
    NoFn,
    /// Player update (`ia`)
    Ia,
    /// Goomba (`i9`)
    I9,
    /// Koopa / shell (`j`)
    J,
    /// Chain chomp (`ic`)
    Ic,
    /// Lakitu (`is`)
    Is,
    /// Spiny (`ip`)
    Ip,
    /// Spiny egg / hammer-suit variant (`ig`)
    Ig,
    /// Bullet Bill (`ix`)
    Ix,
    /// Hammer Bro (`t4`)
    T4,
    /// Buzzy Beetle (`dt`)
    Dt,
    /// Thwomp (`ij`)
    Ij,
    /// Lightning cloud (`iw`)
    Iw,
    /// Moving platform (`na`)
    Na,
    /// Springboard (`ta`)
    Ta,
    /// Falling platform (`im`)
    Im,
    /// Balance seesaw (`iv`)
    Iv,
    /// Pipe plant (`n_`)
    NPipe,
    /// Flagpole top (`fn` — reserved word avoided)
    FlagpoleFn,
    /// Flagpole flag (`f1`)
    F1,
    /// Question / brick block (`t8`)
    T8,
    /// Block item (mushroom/flower/star) (`iz`)
    Iz,
    /// Coin (`i_`)
    ICoin,
    /// Fireball player (`t6`)
    T6,
    /// Cannonball (`iq`)
    Iq,
    /// Cannon (`ik`)
    Ik,
    /// Fire bar segment (`fd`)
    Fd,
    /// Score popup (`fe`)
    Fe,
    /// Sparkle particle (`nm`)
    Nm,
    /// Fish / Cheep-cheep (`iy`)
    Iy,
    /// Bowser (`ib`)
    Ib,
    /// Bowser fire (`td`)
    Td,
    /// Vine top (`fn` vine variant)
    FlagFn,
}

// ── Entity ────────────────────────────────────────────────────────────────

/// A live entity — fat struct carrying every field any entity ever uses.
///
/// Unset fields for a given entity type are left at their zero/default value.
/// Field names are preserved from the minified Lua source for the 1:1 pass.
#[derive(Clone, Default)]
#[allow(dead_code, non_snake_case)]
pub struct Entity {
    // ── Identity ─────────────────────────────────────────────────────
    /// Entity-class ID string (e.g. `"1"` = player, `"2"` = goomba).
    pub id: u8,
    /// Update function for this frame (`o.fn`).
    pub update_fn: UpdateFn,

    // ── Position / velocity ──────────────────────────────────────────
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,

    // ── Hitbox ───────────────────────────────────────────────────────
    pub w: f32,
    pub ht: f32,

    // ── Physics flags ────────────────────────────────────────────────
    pub g: f32,
    pub grnd: bool,

    // ── Sprite / rendering ───────────────────────────────────────────
    /// Sprite index or colon/comma string ("96:97"). Stored as a small
    /// fixed-capacity array; index 0 = first sprite, 0xFF = end marker.
    pub sprt: SpriteStr,
    pub xflip: bool,
    pub yflip: bool,
    /// Layer (0 = background, 1 = normal, -1 = shell). `lyr` in Lua.
    pub lyr: i8,
    /// Draw Y origin for multi-tile sprites (`cy`, `ry`).
    pub cy: f32,
    pub ry: f32,
    /// Colour remap string (colon-encoded palette override). `col` in Lua.
    pub col: ColStr,

    // ── Timers ───────────────────────────────────────────────────────
    pub t: i32,
    pub t2: i32,
    pub t3: i32,
    /// Cooldown / countdown (`cdt`).
    pub cdt: i32,
    pub hit_timer: i32,

    // ── State flags (common) ─────────────────────────────────────────
    pub hp: i32,
    pub points: i32,
    pub flags: f32,
    pub bdy: f32,
    pub landed: bool,
    /// Entity number within `g[]` (`num`).
    pub num: usize,
    /// Extra velocity components (`xv`, `yv`).
    pub xv: f32,
    pub yv: f32,
    /// Spawn X/Y origin (`cx`, `cy` also used as spawn anchor).
    pub cx: f32,
    /// Walking sprite (`wspr`).
    pub wspr: i32,
    /// Entity-specific value slots (`v1`, `v2`, `v3`).
    pub v1: f32,
    pub v2: f32,
    /// Direction (`d`).
    pub d: f32,
    /// `n` — entity-specific index (used by platforms, fire bars, etc.).
    pub n: i32,
    /// `ld` — landing/locked flag (springboard, seesaw).
    pub ld: bool,
    /// `hb` — half-bounds slot (Thwomp).
    pub hb: i32,
    /// `z` — misc float slot (Bowser z-oscillation).
    pub z: f32,
    /// Crouch flag (player).
    pub crouch: bool,
    /// Shell kill combo counter (`chain` in Lua, used by `j` entity).
    pub chain: i32,

    // ── Flags bitmask (fget/fset) ─────────────────────────────────────
    // stored in `flags` above as f32 to match PICO-8 fixed-point semantics
}

// ── SpriteStr ────────────────────────────────────────────────────────────

/// Compact sprite descriptor — stores the colon/comma-separated string the
/// original Lua holds in `o.sprt` (`"96:97"`, `"80:64,81:65"`, etc.).
/// Max 32 bytes covers all observed values.
#[derive(Clone, Copy, Default)]
pub struct SpriteStr {
    buf: [u8; 32],
    len: u8,
}

impl SpriteStr {
    pub fn new(s: &str) -> Self {
        let bytes = s.as_bytes();
        let len = bytes.len().min(31) as u8;
        let mut buf = [0u8; 32];
        buf[..len as usize].copy_from_slice(&bytes[..len as usize]);
        Self { buf, len }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Parse the first integer from the sprite string (single-sprite case).
    pub fn first_id(&self) -> Option<i32> {
        let s = self.as_str();
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        s[..end].parse().ok()
    }
}

// ── ColStr ────────────────────────────────────────────────────────────────

/// Palette override string (`o.col`) — holds up to 8 color indices as
/// colon-separated bytes. The original Lua stores these as single-character
/// strings (`"dhije"`) where each char is an index via `ord()`.
#[derive(Clone, Copy, Default)]
pub struct ColStr {
    buf: [u8; 8],
    len: u8,
}

impl ColStr {
    pub fn new(s: &str) -> Self {
        let bytes = s.as_bytes();
        let len = bytes.len().min(8) as u8;
        let mut buf = [0u8; 8];
        buf[..len as usize].copy_from_slice(&bytes[..len as usize]);
        Self { buf, len }
    }

    /// `ord(s, n)` — return the byte at 1-indexed position `n`.
    pub fn ord(&self, n: usize) -> u8 {
        if n == 0 || n > self.len as usize {
            return 0;
        }
        self.buf[n - 1]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }
}

// ── EntityPool ───────────────────────────────────────────────────────────

/// Fixed-capacity pool of live entities (equivalent to Lua's `g[]` table).
pub struct EntityPool {
    slots: [Option<Entity>; MAX_ENTITIES],
    count: usize,
}

impl Default for EntityPool {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityPool {
    pub fn new() -> Self {
        Self {
            slots: core::array::from_fn(|_| None),
            count: 0,
        }
    }

    /// Add an entity to the pool. Returns its index, or `None` if full.
    pub fn add(&mut self, e: Entity) -> Option<usize> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(e);
                self.count += 1;
                return Some(i);
            }
        }
        None
    }

    /// Remove the entity at index `i`.
    pub fn remove(&mut self, i: usize) {
        let Some(slot) = self.slots.get_mut(i) else {
            return;
        };
        if slot.is_some() {
            *slot = None;
            self.count -= 1;
        }
    }

    pub fn get(&self, i: usize) -> Option<&Entity> {
        self.slots.get(i).and_then(|s| s.as_ref())
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Entity> {
        self.slots.get_mut(i).and_then(|s| s.as_mut())
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Iterate over all live entities with their pool index.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Entity)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|e| (i, e)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut Entity)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| s.as_mut().map(|e| (i, e)))
    }
}
