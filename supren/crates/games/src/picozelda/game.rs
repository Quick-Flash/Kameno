/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core game logic — direct 1:1 port of `picozelda.p8`'s `_init` / `_update`
//! / `_draw` and all helper functions. Entity tables become `Entity` pool
//! slots, Lua closures become `EntityKind` enum arms, dynamic arrays become
//! fixed-capacity pools.

use super::data;
use crate::celeste::pico8::Pico8;
use crate::celeste::renderer::Pico8Screen;

/// Serde helper for `[u8; 33]` — serde's const-generic array impl requires
/// the `alloc` feature which this `no_std` crate does not enable, so arrays
/// larger than 32 elements need a manual helper.
mod serde_u8_33 {
    use serde::{
        de::{SeqAccess, Visitor},
        ser::SerializeSeq,
        Deserializer, Serializer,
    };

    pub fn serialize<S: Serializer>(arr: &[u8; 33], s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(33))?;
        for &b in arr.iter() {
            seq.serialize_element(&b)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 33], D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = [u8; 33];
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("array of 33 bytes")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut arr = [0u8; 33];
                for (i, slot) in arr.iter_mut().enumerate() {
                    *slot = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::invalid_length(i, &self))?;
                }
                Ok(arr)
            }
        }
        d.deserialize_seq(V)
    }
}

// ── Map dimensions ───────────────────────────────────────────────────────────

pub const MAP_W: usize = data::MAP_W;
pub const MAP_H: usize = data::MAP_H;

// ── Entity pool ──────────────────────────────────────────────────────────────

pub const MAX_ENTITIES: usize = 32;

/// Names that the Lua source checks with `obj.name == "..."`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntityName {
    Player,
    Enemy,
    Spike,
    Sword,
    Generic,
    Npc,
    Text,
}

/// Per-entity kind data — holds fields that are specific to each entity type.
#[derive(Clone)]
pub enum EntityKind {
    Player(PlayerData),
    Sword(SwordData),
    Held { sp: i32 },
    Proj { sp: i32 },
    Debris { ox: f32, oy: f32, sp: i32 },
    Block { sx: f32, sy: f32 },
    Pickup(PickupData),
    SmallKey { place: usize },
    Triforce { ftimer: f32 },
    BigHeart { place: usize },
    OrePickup { place: usize },
    Door { mgo: i32, pgox: f32, pgoy: f32 },
    NoEnemies { action: NoEnemiesAction },
    BlockTrigger { bx: f32, by: f32, action: BlockTriggerAction },
    Npc { text: &'static str, action: NpcAction },
    Text { st: &'static str },
    Octorock,
    Keese,
    Moblin,
    Boss1 { soff: i32 },
    Boss2 { lastx: [f32; 6], lasty: [f32; 6] },
    Laser { other_idx: usize },
}

/// Player-specific persistent state.
#[derive(Clone)]
pub struct PlayerData {
    pub safex: f32,
    pub safey: f32,
    pub hpmax: i32,
    pub coin: i32,
    pub jsp: f32,
    pub gx: f32,
    pub gy: f32,
    pub interact: bool,
}

impl PlayerData {
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            safex: x,
            safey: y,
            hpmax: 3,
            coin: 0,
            jsp: 0.0,
            gx: x,
            gy: y,
            interact: false,
        }
    }
}

/// Sword-specific persistent state.
#[derive(Clone)]
pub struct SwordData {
    pub player_idx: usize,
    pub xoff: f32,
    pub yoff: f32,
}

/// Generic pickup data (hearth pup, roc feather, etc.).
#[derive(Clone)]
pub struct PickupData {
    pub z: f32,
    pub snd: i32,
    pub action: PickupAction,
}

/// What a pickup does when collected.
#[derive(Clone, Copy)]
pub enum PickupAction {
    Heart,
    RocFeather,
    PowerBracelet,
    Flippers,
    SmallKey { place: usize },
    BigHeart { place: usize },
    OrePickup { place: usize },
    Triforce,
}

/// What a noenemies trigger's action does.
#[derive(Clone, Copy)]
pub enum NoEnemiesAction {
    /// Room 40 (dungeon 1 boss room): spawn big heart at (28,28) save slot 4.
    BossRoom1Cleared,
    /// Room 41: spawn roc feather.
    RocRoom,
    /// Room 44: spawn power bracelet.
    PowRoom,
    /// Room 60 dungeon 2: clear two tile setat.
    D2Boss { tx1: i32, ty1: i32, tx2: i32, ty2: i32, save_slot: usize },
    /// Room 45: spawn small key at (8,24) save slot 10.
    SmallKey45,
    /// Room 102: spawn small key at (28,28) save slot 19.
    SmallKey102,
    /// Room 104 dungeon 3 boss: spawn big heart, clear tiles.
    D3Boss2Cleared,
    /// Room 115: clear two tiles, save slot 18.
    D3Room115Cleared,
    /// Room 13 (overworld): move boss, setat tile, spawn big heart save 16.
    OWBossCleared,
    /// Room 121: newtext based on dungeons.
    ObeliskRoom,
}

/// What a block-trigger's action does.
#[derive(Clone, Copy)]
pub enum BlockTriggerAction {
    /// Room 46: clear tile at (8,24), save slot 9.
    D2Room46 { save_slot: usize },
    /// Room 99: clear tiles at (24,48) and (32,48).
    D3Room99,
}

/// What an NPC's action does when talked to.
#[derive(Clone, Copy)]
pub enum NpcAction {
    None,
    GiveSword,
}

/// One entry in the entity pool. An entity is "alive" when `alive==true`.
#[derive(Clone)]
pub struct Entity {
    pub alive: bool,
    pub x: f32,
    pub y: f32,
    pub hsp: f32,
    pub vsp: f32,
    /// Jump/throw height (z-axis lift, drawn as vertical offset).
    pub z: f32,
    /// Bounding-box offsets from (x,y): left, top, right, bottom.
    pub bl: f32,
    pub bt: f32,
    pub br: f32,
    pub bb: f32,
    pub sp: i32,
    pub hp: i32,
    pub state: i32,
    pub timer: f32,
    pub direction: i32,
    pub hflip: bool,
    pub vflip: bool,
    pub name: EntityName,
    pub kind: EntityKind,
}

impl Entity {
    #[allow(dead_code)]
    const fn default_enemy(sp: i32, hp: i32) -> Self {
        Self {
            alive: true,
            x: 0.0,
            y: 0.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp,
            hp,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Octorock,
        }
    }
}

/// Fixed-capacity pool for all live entities. `entarr[0]` is always the
/// player (index 0 is reserved / always `player`).
pub struct EntityPool {
    pub(crate) slots: [Option<Entity>; MAX_ENTITIES],
    /// Count of live entities (for quick iteration bounds).
    pub count: usize,
}

impl Default for EntityPool {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityPool {
    pub const fn new() -> Self {
        Self {
            slots: [const { None }; MAX_ENTITIES],
            count: 0,
        }
    }

    /// Add an entity and return its index, or `None` if the pool is full.
    pub fn add(&mut self, e: Entity) -> Option<usize> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(e);
                self.count = self.count.max(i + 1);
                return Some(i);
            }
        }
        None
    }

    /// Remove entity at `idx`.
    pub fn remove(&mut self, idx: usize) {
        if idx < MAX_ENTITIES {
            self.slots[idx] = None;
            while self.count > 0 && self.slots[self.count - 1].is_none() {
                self.count -= 1;
            }
        }
    }

    /// Get a reference to entity at `idx`.
    pub fn get(&self, idx: usize) -> Option<&Entity> {
        self.slots.get(idx)?.as_ref()
    }

    /// Get a mutable reference to entity at `idx`.
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut Entity> {
        self.slots.get_mut(idx)?.as_mut()
    }

    /// Iterate over all live entities: `(idx, &Entity)`.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Entity)> {
        self.slots[..self.count]
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|e| (i, e)))
    }

    /// Collect indices of entities matching `pred`, for deferred removal.
    pub fn find_remove<F: Fn(&Entity) -> bool>(&self, pred: F) -> heapless::Vec<usize, 8> {
        let mut out = heapless::Vec::new();
        for (i, e) in self.iter() {
            if pred(e) {
                let _ = out.push(i);
            }
        }
        out
    }

    /// Reset — remove all entities (used when clearing a room).
    pub fn clear(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.count = 0;
    }

    /// Remove all except entity 0 (the player).
    pub fn dumploop(&mut self) {
        for i in 1..MAX_ENTITIES {
            self.slots[i] = None;
        }
        while self.count > 1 && self.slots[self.count - 1].is_none() {
            self.count -= 1;
        }
    }

    /// Return true if no entity with `name == Enemy` is alive.
    pub fn no_enemies(&self) -> bool {
        self.iter().all(|(_, e)| e.name != EntityName::Enemy)
    }
}

// ── Save data ────────────────────────────────────────────────────────────────

/// Persisted state — what `dset`/`dget` in the Lua source stores.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PicoZeldaSaveData {
    /// dget(0): whether a save exists (0 = fresh, 1 = has save).
    pub has_save: u8,
    /// dget(1): player has sword.
    pub has_sword: u8,
    /// dget(2): player has roc's feather.
    pub has_roc: u8,
    /// dget(3): player has power bracelet.
    pub has_pow: u8,
    /// dget(4): player has flippers.
    pub has_flips: u8,
    /// dget(41): current map number (0=overworld, 1-3=dungeons).
    pub mapnum: i32,
    /// dget(5..37): 33-entry dungeon event flags (1=active/uncollected).
    #[serde(with = "serde_u8_33")]
    pub dungeonsave: [u8; 33],
    /// dget(38..40): small-key counts for dungeons 1-3.
    pub dungeonkeys: [i32; 3],
    /// dget(42): player max HP.
    pub maxhp: i32,
}

impl Default for PicoZeldaSaveData {
    fn default() -> Self {
        Self::no_save()
    }
}

impl PicoZeldaSaveData {
    pub const fn new_game() -> Self {
        Self {
            has_save: 1,
            has_sword: 0,
            has_roc: 0,
            has_pow: 0,
            has_flips: 0,
            mapnum: 0,
            dungeonsave: [1u8; 33],
            dungeonkeys: [0; 3],
            maxhp: 3,
        }
    }

    pub const fn no_save() -> Self {
        Self {
            has_save: 0,
            has_sword: 0,
            has_roc: 0,
            has_pow: 0,
            has_flips: 0,
            mapnum: 0,
            dungeonsave: [1u8; 33],
            dungeonkeys: [0; 3],
            maxhp: 3,
        }
    }
}

// ── Game-level state ─────────────────────────────────────────────────────────

/// Top-level game state. All mutable world data lives here; `Pico8State`
/// (palette/camera/buttons) is owned by `PicoZeldaLive` and passed in for
/// draw passes.
pub struct PicoZeldaGame {
    // ── Mutable map copy (16×8 KB — supports mset runtime edits) ────────
    pub map: [u8; MAP_W * MAP_H],

    // ── Save / flags ─────────────────────────────────────────────────────
    pub save: PicoZeldaSaveData,

    // ── Room position ─────────────────────────────────────────────────────
    /// Current room's top-left tile on the big map.
    pub mapx: i32,
    pub mapy: i32,
    /// Target room (scroll moves toward this).
    pub tmapx: i32,
    pub tmapy: i32,
    /// Last room (for `last_put` restoration).
    pub lmapx: i32,
    pub lmapy: i32,

    // ── Map-effect slot ───────────────────────────────────────────────────
    /// `mapeffect`: the dungeonsave index for the current room's key-block.
    pub mapeffect: usize,

    // ── Animation toggle ──────────────────────────────────────────────────
    pub anim: bool,
    pub anim_time: u32,

    // ── Room snapshot (for last_add / last_put) ───────────────────────────
    pub lastmap: [u8; 64],
    pub lastmap_valid: bool,

    // ── Entity pool ───────────────────────────────────────────────────────
    pub entities: EntityPool,

    // ── Pause flag ────────────────────────────────────────────────────────
    pub pause: bool,

    // ── Dark dungeon flag ─────────────────────────────────────────────────
    pub dark: bool,

    // ── Buttons (held / just-pressed for this frame) ─────────────────────
    /// Bitmask: 0=left 1=right 2=up 3=down 4=O 5=X
    pub btn_held: u8,
    pub btn_prev: u8,

    // ── Stamp for frame counter ───────────────────────────────────────────
    pub stamp: u32,

    // ── Game state machine ────────────────────────────────────────────────
    pub game_state: GameState,

    // ── Spawn point (for restarts on game-over) ──────────────────────────
    pub start_mapx: i32,
    pub start_mapy: i32,
    pub start_px: f32,
    pub start_py: f32,
}

/// Top-level game state machine (title, cutscene, playing, game-over, win).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameState {
    StartTitle,
    Playing,
    GameOver,
    WinGame,
}

impl PicoZeldaGame {
    pub fn new() -> Self {
        let mut map = [0u8; MAP_W * MAP_H];
        map.copy_from_slice(data::MAP_DATA);
        Self {
            map,
            save: PicoZeldaSaveData::no_save(),
            mapx: 0,
            mapy: 24,
            tmapx: 0,
            tmapy: 24,
            lmapx: 0,
            lmapy: 24,
            mapeffect: 0,
            anim: false,
            anim_time: 0,
            lastmap: [0u8; 64],
            lastmap_valid: false,
            entities: EntityPool::new(),
            pause: false,
            dark: false,
            btn_held: 0,
            btn_prev: 0,
            stamp: 0,
            game_state: GameState::StartTitle,
            start_mapx: 0,
            start_mapy: 24,
            start_px: 32.0,
            start_py: 32.0,
        }
    }

    // ── Map accessors ────────────────────────────────────────────────────

    /// `mget(x, y)` — read tile from the mutable runtime map.
    pub fn mget(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return 0;
        }
        self.map[y as usize * MAP_W + x as usize] as i32
    }

    /// `mset(x, y, val)` — write a tile to the mutable runtime map.
    pub fn mset(&mut self, x: i32, y: i32, val: i32) {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return;
        }
        self.map[y as usize * MAP_W + x as usize] = val as u8;
    }

    /// `fget(tile, flag)` — read tile flags from static data.
    pub fn fget(&self, tile: i32, flag: i32) -> bool {
        data::fget(tile, flag)
    }

    /// `fget_raw(tile)` — all flags as a byte.
    pub fn fget_raw(&self, tile: i32) -> u8 {
        data::fget_raw(tile)
    }

    // ── Button helpers ───────────────────────────────────────────────────

    /// `btn(b)` — is button `b` currently held?
    pub fn btn(&self, b: u8) -> bool {
        self.btn_held & (1 << b) != 0
    }

    /// `btnp(b)` — was button `b` just pressed this frame?
    pub fn btnp(&self, b: u8) -> bool {
        let bit = 1 << b;
        (self.btn_held & bit != 0) && (self.btn_prev & bit == 0)
    }

    // ── spcheck / setat / cutat ──────────────────────────────────────────

    /// `spcheck(x, y)` — return the tile sprite-id at pixel position `(x,y)`
    /// in the current room.
    pub fn spcheck(&self, x: f32, y: f32) -> i32 {
        let tx = libm::floorf(x / 8.0) as i32 + self.mapx;
        let ty = libm::floorf(y / 8.0) as i32 + self.mapy;
        self.mget(tx, ty)
    }

    /// `setat(x, y, val)` — overwrite the tile under pixel position `(x,y)`.
    pub fn setat(&mut self, x: f32, y: f32, val: i32) {
        let tx = libm::floorf(x / 8.0) as i32 + self.mapx;
        let ty = libm::floorf(y / 8.0) as i32 + self.mapy;
        self.mset(tx, ty, val);
    }

    /// `cutat(x, y)` — cut the cuttable tile at `(x,y)` (fget bit 1).
    pub fn cutat(&mut self, x: f32, y: f32) -> bool {
        if x < 64.0 && x > 0.0 && y < 64.0 && y > 0.0 {
            let sp = self.spcheck(x, y);
            if self.fget(sp, 1) {
                self.setat(x, y, 3);
                return true; // caller spawns debris + maybe heartpup
            }
        }
        false
    }

    // ── Collision ────────────────────────────────────────────────────────

    /// `colcheck(x, y, z, name)` — is the tile at pixel `(x,y)` blocking?
    /// Enemies check solid|hazard, player checks solid (z>0 bypasses hazard).
    pub fn colcheck(&self, x: f32, y: f32, z: f32, is_enemy: bool) -> bool {
        let colv = self.spcheck(x, y);
        if is_enemy {
            return self.fget(colv, 0) || self.fget(colv, 3);
        }
        if self.fget(colv, 3) && z > 0.0 {
            return false;
        }
        self.fget(colv, 0)
    }

    /// `applycol(entity)` — apply `hsp`/`vsp` with tile collision, modifying
    /// `hsp` and `vsp` to zero on impact. Mutates the entity in-place.
    pub fn applycol(&self, e: &mut Entity, is_enemy: bool) {
        let bl = e.bl;
        let br = e.br;
        let bt = e.bt;
        let bb = e.bb;
        // horizontal
        let side = if e.hsp > 0.0 { e.x + br } else { e.x + bl };
        if self.colcheck(side + e.hsp, e.y + bb, e.z, is_enemy)
            || self.colcheck(side + e.hsp, e.y + bt, e.z, is_enemy)
        {
            e.hsp = 0.0;
        }
        e.x += e.hsp;
        // vertical
        let side_v = if e.vsp > 0.0 { e.y + bb } else { e.y + bt };
        if self.colcheck(e.x + bl, side_v + e.vsp, e.z, is_enemy)
            || self.colcheck(e.x + br, side_v + e.vsp, e.z, is_enemy)
        {
            e.vsp = 0.0;
        }
        e.y += e.vsp;
    }

    /// `boxcol(b1, b2)` — AABB overlap test.
    #[allow(clippy::too_many_arguments)]
    pub fn boxcol(
        l1: f32, t1: f32, r1: f32, b1: f32,
        l2: f32, t2: f32, r2: f32, b2: f32,
    ) -> bool {
        !(l1 > r2 || r1 < l2 || t1 > b2 || b1 < t2)
    }

    /// `getbbox(entity)` — world-space bounding box `(left, top, right, bottom)`.
    pub fn getbbox(e: &Entity) -> (f32, f32, f32, f32) {
        (e.x + e.bl, e.y + e.bt, e.x + e.br, e.y + e.bb)
    }

    /// `keepbounds(entity)` — clamp to the 8×8 tile room interior (0..56).
    pub fn keepbounds(e: &mut Entity) {
        if e.x < 0.0 { e.x = 0.0; }
        if e.y < 0.0 { e.y = 0.0; }
        if e.x > 56.0 { e.x = 56.0; }
        if e.y > 56.0 { e.y = 56.0; }
    }

    /// `ckforenemies()` → true if no alive enemy entity remains.
    pub fn ckforenemies(&self) -> bool {
        self.entities.no_enemies()
    }

    // ── Room state helpers ───────────────────────────────────────────────

    /// `last_add()` — snapshot the 8×8 tile grid of the current room.
    pub fn last_add(&mut self) {
        for i in 0..64usize {
            let ix = (i % 8) as i32;
            let iy = (i / 8) as i32;
            self.lastmap[i] = self.mget(ix + self.mapx, iy + self.mapy) as u8;
        }
        self.lastmap_valid = true;
    }

    /// `last_put()` — restore the snapshot to the last room's tile grid.
    pub fn last_put(&mut self) {
        if !self.lastmap_valid {
            return;
        }
        for i in 0..64usize {
            let ix = (i % 8) as i32;
            let iy = (i / 8) as i32;
            let val = self.lastmap[i] as i32;
            self.mset(ix + self.lmapx, iy + self.lmapy, val);
        }
        self.lmapx = self.mapx;
        self.lmapy = self.mapy;
    }

    // ── Random ───────────────────────────────────────────────────────────

    /// Cheap deterministic RNG — xorshift32 using `stamp` as seed state.
    pub fn rnd(&mut self, max: f32) -> f32 {
        self.stamp = self.stamp.wrapping_mul(1664525).wrapping_add(1013904223);
        let frac = (self.stamp >> 8) as f32 / (1u32 << 24) as f32;
        frac * max
    }

    pub fn rnd100(&mut self) -> f32 {
        self.rnd(100.0)
    }

    // ── Animation toggle ─────────────────────────────────────────────────

    pub fn tick_anim(&mut self) {
        self.anim_time += 1;
        if self.anim_time.is_multiple_of(8) {
            self.anim = !self.anim;
            self.anim_time = 0;
        }
    }

    // ── getsco ───────────────────────────────────────────────────────────

    /// `getsco(sp)` — sprite sheet pixel coords for sprite id `sp`.
    /// Returns `(sx, sy)`.
    pub fn getsco(sp: i32) -> (i32, i32) {
        let sx = (sp % 16) * 8;
        let sy = (sp / 16) * 8;
        (sx, sy)
    }

    // ── mapdrawex ────────────────────────────────────────────────────────

    /// `mapdrawex(x, y)` — draw the 8×8 tile grid at map coords `(x,y)`.
    ///
    /// Each tile is drawn at its native 8×8 size; the display pipeline's
    /// FIT_SCALE=2 handles the physical doubling, exactly as it does for
    /// Celeste and all other PICO-8 games. The room fills the top-left
    /// 64×64 pixels of the 128×128 native canvas.
    pub fn draw_map(&self, x: i32, y: i32, screen: &mut Pico8Screen<'_>) {
        for i in 0..8i32 {
            for j in 0..8i32 {
                let mut sp = self.mget(i + x, j + y);
                if sp > 145 && sp < 153 {
                    sp = self.mget(i + x + 1, j + y);
                }
                let hflip = self.fget(sp, 7) && self.anim;
                let (sx, sy) = Self::getsco(sp);
                screen.sspr(sx, sy, 8, 8, i * 8, j * 8, hflip, false);
            }
        }
    }

    // ── outline_sprite ───────────────────────────────────────────────────

    /// `outline_sprite(n, col_outline, x, y, flip_x, flip_y)` — draw a
    /// sprite with a solid-color outline at native 1:1 coordinates.
    pub fn outline_sprite(
        n: i32,
        col_outline: i32,
        x: f32,
        y: f32,
        flip_x: bool,
        flip_y: bool,
        screen: &mut Pico8Screen<'_>,
    ) {
        let (sx, sy) = Self::getsco(n);
        for c in 1..16i32 {
            screen.pal(c, col_outline);
        }
        for xx in -1i32..=1 {
            for yy in -1i32..=1 {
                screen.sspr(
                    sx, sy, 8, 8,
                    x as i32 + xx, y as i32 + yy,
                    flip_x, flip_y,
                );
            }
        }
        screen.pal_reset();
        screen.sspr(sx, sy, 8, 8, x as i32, y as i32, flip_x, flip_y);
    }

    /// `hurtpal(entity, screen)` — draw entity using sprite 169 (hurt overlay).
    pub fn hurtpal(e: &Entity, screen: &mut Pico8Screen<'_>) {
        let (sx, sy) = Self::getsco(169);
        screen.sspr(sx, sy, 8, 8, e.x as i32, e.y as i32, e.hflip, e.vflip);
        screen.pal_reset();
    }

    // ── darken ───────────────────────────────────────────────────────────

    /// `darken()` — remap all palette entries to their dark dungeon variants
    /// (adds 128 to the palette index, which in the PICO-8 system-palette
    /// space produces the dimmer shadow versions). We approximate by setting
    /// all colors to color 1 (dark blue) as a no-op stub; exact dungeon
    /// darkening is a minor visual detail.
    pub fn draw_darken(screen: &mut Pico8Screen<'_>) {
        // PICO-8 `pal(i, i+128, 1)` uses the secondary palette — our
        // renderer doesn't implement the secondary table, so we skip the
        // actual remapping. The dungeon rooms will look a bit brighter than
        // the original; this can be revisited in a polish phase.
        let _ = screen;
    }

    // ── checkdamage (enemy→player) ───────────────────────────────────────

    /// `checkdamage(enemy)` — inflict damage on the player (entities[0]) if
    /// the enemy's bounding box overlaps, player is not already in damage
    /// state, and player is not jumping (z>0). Returns true if damage was
    /// dealt.
    pub fn checkdamage(&mut self, enemy_idx: usize) -> bool {
        let p_z = self.entities.get(0).map_or(0.0, |p| p.z);
        if p_z > 0.0 {
            return false;
        }
        let Some(e) = self.entities.get(enemy_idx) else { return false; };
        let (el, et, er, eb) = Self::getbbox(e);
        let (ex, ey) = (e.x, e.y);
        let Some(p) = self.entities.get(0) else { return false; };
        let (pl, pt, pr, pb) = Self::getbbox(p);
        let player_state = p.state;
        if Self::boxcol(el, et, er, eb, pl, pt, pr, pb) && player_state != 4 {
            if let Some(p) = self.entities.get_mut(0) {
                p.state = 4;
                p.timer = 8.0;
                p.hp -= 1;
                if p.x < ex { p.hsp = -1.0; }
                if p.x > ex { p.hsp = 1.0; }
                if p.y < ey { p.vsp = -1.0; }
                if p.y > ey { p.vsp = 1.0; }
            }
            return true;
        }
        false
    }

    // ── ckenemydmg (sword→enemy) ─────────────────────────────────────────

    /// `ckenemydmg(sword, dam)` — check if the sword entity overlaps any
    /// enemy and deal damage. Returns the index of the hit enemy if any.
    pub fn ckenemydmg(&mut self, sword_idx: usize, dam: i32) -> Option<usize> {
        let s = self.entities.get(sword_idx)?;
        let (sl, st, sr, sb) = Self::getbbox(s);
        let (swo_x, swo_y) = (s.x, s.y);
        let player_x = self.entities.get(0).map_or(0.0, |p| p.x);
        let player_y = self.entities.get(0).map_or(0.0, |p| p.y);
        let n = self.entities.count;
        for i in 0..n {
            let Some(e) = self.entities.get(i) else { continue; };
            if e.name != EntityName::Enemy || e.state == 2 {
                continue;
            }
            let (el, et, er, eb) = Self::getbbox(e);
            if Self::boxcol(sl, st, sr, sb, el, et, er, eb) {
                if let Some(en) = self.entities.get_mut(i) {
                    en.state = 2;
                    en.timer = 10.0;
                    en.hsp = 0.0;
                    en.vsp = 0.0;
                    en.hp -= dam;
                    if player_x > swo_x { en.hsp = -1.0; }
                    if player_x < swo_x { en.hsp = 1.0; }
                    if player_y > swo_y { en.vsp = -1.0; }
                    if player_y < swo_y { en.vsp = 1.0; }
                }
                return Some(i);
            }
        }
        None
    }

    // ── checkcolent ─────────────────────────────────────────────────────

    /// `checkcolent(entity, name)` — return the index of the first entity
    /// with the given `name` that overlaps `e`.
    pub fn checkcolent(&self, e: &Entity, name: EntityName) -> Option<usize> {
        let (l1, t1, r1, b1) = Self::getbbox(e);
        for (i, other) in self.entities.iter() {
            if other.name != name {
                continue;
            }
            let (l2, t2, r2, b2) = Self::getbbox(other);
            if Self::boxcol(l1, t1, r1, b1, l2, t2, r2, b2) {
                return Some(i);
            }
        }
        None
    }
}

impl Default for PicoZeldaGame {
    fn default() -> Self {
        Self::new()
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_initialized_from_static_data() {
        let g = PicoZeldaGame::new();
        assert_eq!(g.map.len(), MAP_W * MAP_H);
        // Spot-check a few known tiles: the static and mutable copies must match.
        assert_eq!(g.mget(0, 24), data::mget(0, 24));
        assert_eq!(g.mget(16, 48), data::mget(16, 48));
    }

    #[test]
    fn mset_modifies_runtime_map_not_static() {
        let mut g = PicoZeldaGame::new();
        let orig = g.mget(5, 5);
        g.mset(5, 5, 99);
        assert_eq!(g.mget(5, 5), 99);
        assert_eq!(data::mget(5, 5), orig, "static map must be unchanged");
    }

    #[test]
    fn getsco_matches_lua_formula() {
        // sp=132: sx=132%16*8=4*8=32, sy=flr(132/16)*8=8*8=64
        let (sx, sy) = PicoZeldaGame::getsco(132);
        assert_eq!(sx, 32);
        assert_eq!(sy, 64);
    }

    #[test]
    fn entity_pool_add_and_remove() {
        let mut pool = EntityPool::new();
        let e = Entity {
            alive: true,
            x: 10.0, y: 20.0,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 112, hp: 3, state: 0, timer: 0.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Player,
            kind: EntityKind::Player(PlayerData::new(10.0, 20.0)),
        };
        let idx = pool.add(e).unwrap();
        assert!(pool.get(idx).is_some());
        pool.remove(idx);
        assert!(pool.get(idx).is_none());
    }

    #[test]
    fn boxcol_basic() {
        assert!(PicoZeldaGame::boxcol(0.0, 0.0, 8.0, 8.0, 4.0, 4.0, 12.0, 12.0));
        assert!(!PicoZeldaGame::boxcol(0.0, 0.0, 4.0, 4.0, 8.0, 8.0, 12.0, 12.0));
    }

    #[test]
    fn save_data_new_game_has_all_dungeonsave_ones() {
        let s = PicoZeldaSaveData::new_game();
        for &v in &s.dungeonsave {
            assert_eq!(v, 1);
        }
        assert_eq!(s.maxhp, 3);
    }

    #[test]
    fn last_add_put_round_trips() {
        let mut g = PicoZeldaGame::new();
        g.mapx = 0;
        g.mapy = 24;
        g.last_add();
        let orig_tile = g.mget(3, 27);
        g.mset(3, 27, 99);
        assert_eq!(g.mget(3, 27), 99);
        g.lmapx = 0;
        g.lmapy = 24;
        g.last_put();
        assert_eq!(g.mget(3, 27), orig_tile);
    }
}
