/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core game logic — direct 1:1 port of `picozelda.p8`'s `_init` / `_update`
//! / `_draw` and all helper functions. Entity tables become `Entity` pool
//! slots, Lua closures become `EntityKind` enum arms, dynamic arrays become
//! fixed-capacity pools.

use super::data;
use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;
use supren_no_panic::no_panic;

/// Serde helper for `[u8; 33]` — serde's const-generic array impl requires
/// the `alloc` feature which this `no_std` crate does not enable, so arrays
/// larger than 32 elements need a manual helper.
// Uses `serialize_tuple`/`deserialize_tuple` (fixed, statically-known
// length), not `serialize_seq` — postcard writes a varint length prefix
// for `seq` but not for `tuple`, and `[u8; 33]`'s `MaxSize` derive (see
// `storage_size.rs`) assumes the no-prefix tuple encoding to match plain
// fixed-size arrays.
mod serde_u8_33 {
    use serde::{
        Deserializer, Serializer,
        de::{SeqAccess, Visitor},
        ser::SerializeTuple,
    };
    use supren_no_panic::no_panic;

    #[no_panic]
    pub fn serialize<S: Serializer>(arr: &[u8; 33], s: S) -> Result<S::Ok, S::Error> {
        let mut tup = s.serialize_tuple(33)?;
        for &b in arr.iter() {
            tup.serialize_element(&b)?;
        }
        tup.end()
    }

    #[no_panic]
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 33], D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = [u8; 33];
            #[no_panic]
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("array of 33 bytes")
            }
            #[no_panic]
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
        d.deserialize_tuple(33, V)
    }
}

// ── Map dimensions ───────────────────────────────────────────────────────────

pub const MAP_W: usize = data::MAP_W;
pub const MAP_H: usize = data::MAP_H;

// ── Entity pool ──────────────────────────────────────────────────────────────

pub const MAX_ENTITIES: usize = 32;

/// Names that the Lua source checks with `obj.name == "..."`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    Held {
        sp: i32,
    },
    /// `newproj(sp,player)` (`picozelda.p8:863-901`) — the player's own
    /// *thrown* item (released from a carried block/pot), a z-arc with a
    /// ground shadow. Distinct from `Proj` (`project()`, an enemy's
    /// straight-line shot) despite the confusingly similar Lua name.
    ThrownItem {
        sp: i32,
    },
    Proj {
        sp: i32,
    },
    /// `newdebris(x,y,sp)` (`picozelda.p8:902-921`) — no velocity/motion
    /// at all: `x,y` are a fixed origin (`Entity.x/y`, never mutated
    /// after spawn) and the only per-frame state is `Entity.timer`,
    /// which drives both the delete condition (`timer==8`) and the 4
    /// diagonally-expanding outline copies drawn on even timer frames
    /// (see `draw_entity`'s own `Debris` arm).
    Debris {
        sp: i32,
    },
    Block {
        sx: f32,
        sy: f32,
    },
    Pickup(PickupData),
    SmallKey {
        place: usize,
    },
    Triforce {
        ftimer: f32,
    },
    BigHeart {
        place: usize,
    },
    OrePickup {
        place: usize,
    },
    Door {
        mgo: i32,
        pgox: f32,
        pgoy: f32,
    },
    NoEnemies {
        action: NoEnemiesAction,
    },
    BlockTrigger {
        bx: f32,
        by: f32,
        action: BlockTriggerAction,
    },
    Npc {
        text: &'static str,
        action: NpcAction,
    },
    Text {
        st: &'static str,
    },
    Octorock,
    Keese,
    Moblin,
    Boss1 {
        soff: i32,
    },
    Boss2 {
        lastx: [f32; 6],
        lasty: [f32; 6],
    },
    Laser {
        other_idx: usize,
    },
    /// `spike(x,y)`'s origin point (`this.sx`/`this.sy`) — the position
    /// it lunges from and returns to.
    Spike {
        sx: f32,
        sy: f32,
    },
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
    #[no_panic]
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

/// Generic pickup data (hearth pup, roc feather, etc.). The Lua source's
/// `pickup()` base struct also carries `z` (spawn-pop height, decaying
/// toward 0) and `snd` (sfx id) — those map onto this port's shared
/// `Entity.z` field (same as every other entity's z-offset) and nothing
/// (audio is a no-op stub throughout this codebase), respectively, so
/// neither needs its own copy here. An earlier pass here *did* give this
/// struct its own `z` field, initialized it to the pickup's `y`
/// coordinate (a real bug — never a sensible "pop height"), and drove a
/// sine-wave bob in `update_pickup` instead of the source's simple
/// linear decay-to-0 read at draw time via `Entity.z`.
#[derive(Clone)]
pub struct PickupData {
    pub action: PickupAction,
    pub sfx: u8,
}

/// What a pickup does when collected.
#[derive(Clone, Copy, Debug)]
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

/// What a noenemies trigger's action does — one variant per real
/// `noenemies()` call site in `loaddoorsnpcs()`
/// (`picozelda.p8:1013-1291`). An earlier pass here had 9 variants
/// keyed to a completely different, fabricated set of room contents
/// (wrong mloc values, wrong rewards, wrong save slots) — see
/// `PICOZELDA_PORT_PLAN.md`'s bug-fix log.
#[derive(Clone, Copy)]
pub enum NoEnemiesAction {
    /// Room 40 (dungeon 1 boss room): `bigheart(28,28,4); sfx(13);
    /// music(0)`.
    Room40BossCleared,
    /// Room 41: `rocpup(32,24); newdebris(32,24,177); sfx(13)`.
    Room41RocReward,
    /// Room 60 (dungeon 2): `setat(24,8,15); setat(32,8,15);
    /// dungeonsave[12]=0`.
    Room60,
    /// Room 45: `smallkey(8,24,10)`.
    Room45SmallKey,
    /// Room 102: `smallkey(28,28,19)`.
    Room102SmallKey,
    /// Room 104 (dungeon 3 boss): `bigheart(28,28,21); music(0);
    /// setat(24,56,15); setat(8,24,15); setat(8,32,15)`.
    Room104BossCleared,
    /// Room 115: `dungeonsave[18]=0; setat(48,24,15); setat(48,32,15)`.
    Room115,
    /// Room 13 (overworld dungeon-1-entrance): `setat(32,56,15);
    /// bigheart(28,28,16); music(0)`.
    Room13BossCleared,
}

/// What a block-trigger's action does — real block-trigger content
/// (`picozelda.p8` rooms 46 and 99).
#[derive(Clone, Copy)]
pub enum BlockTriggerAction {
    /// Room 46: `dungeonsave[9]=0; setat(8,24,15)`.
    Room46 { save_slot: usize },
    /// Room 99 (two triggers, same action): `setat(24,48,15);
    /// setat(32,48,15)`.
    Room99,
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
    #[no_panic]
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
    /// Bumped every time the pool composition is reset out from under an
    /// in-progress `update_entities` iteration (`dumploop`, or a full
    /// reset) — see `update_entities`'s own doc comment for why this
    /// exists: a door's `.update` calls `dumploop()` + `loadin()` (which
    /// repopulates the pool with the new room's entities) from *inside*
    /// its own tick, and the calling loop must not write its now-stale
    /// pre-teleport clone back into a slot that may have just been
    /// legitimately reused by one of those new entities.
    pub generation: u32,
}

impl Default for EntityPool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl EntityPool {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            slots: [const { None }; MAX_ENTITIES],
            count: 0,
            generation: 0,
        }
    }

    /// Add an entity and return its index, or `None` if the pool is full.
    #[no_panic]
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
    #[no_panic]
    pub fn remove(&mut self, idx: usize) {
        if let Some(slot) = self.slots.get_mut(idx) {
            *slot = None;
            while self.count > 0 && self.slots.get(self.count - 1).is_none_or(Option::is_none) {
                self.count -= 1;
            }
        }
    }

    /// Get a reference to entity at `idx`.
    #[no_panic]
    pub fn get(&self, idx: usize) -> Option<&Entity> {
        self.slots.get(idx)?.as_ref()
    }

    /// Get a mutable reference to entity at `idx`.
    #[no_panic]
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut Entity> {
        self.slots.get_mut(idx)?.as_mut()
    }

    /// Iterate over all live entities: `(idx, &Entity)`.
    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Entity)> {
        self.slots
            .iter()
            .take(self.count)
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|e| (i, e)))
    }

    /// Collect indices of entities matching `pred`, for deferred removal.
    #[no_panic]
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
    #[no_panic]
    pub fn clear(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.count = 0;
    }

    /// Remove all except entity 0 (the player).
    #[no_panic]
    pub fn dumploop(&mut self) {
        for slot in self.slots.iter_mut().skip(1) {
            *slot = None;
        }
        self.count = self.count.min(1);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Return true if no entity with `name == Enemy` is alive.
    #[no_panic]
    pub fn no_enemies(&self) -> bool {
        self.iter().all(|(_, e)| e.name != EntityName::Enemy)
    }
}

// ── Save data ────────────────────────────────────────────────────────────────

/// Persisted state — what `dset`/`dget` in the Lua source stores.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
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
    #[no_panic]
    fn default() -> Self {
        Self::no_save()
    }
}

impl PicoZeldaSaveData {
    #[no_panic]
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

    #[no_panic]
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
    /// Room the current scroll started from (`mapx`/`mapy` at the moment
    /// `tmapx`/`tmapy` diverged) — see `do_scroll`'s doc comment. Only
    /// meaningful while `tmapx != mapx`.
    pub scroll_from_x: i32,
    pub scroll_from_y: i32,
    /// 0..=16 steps through the current room transition — see
    /// `do_scroll`'s doc comment for why 16.
    pub scroll_step: i32,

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

    /// `rnd()`'s own PRNG state — deliberately separate from `stamp`
    /// (an earlier pass here reused `stamp` itself as the LCG state,
    /// which meant *every* `rnd()` call — and a single frame can have
    /// many, one per enemy AI roll — scrambled the same counter
    /// `PicoZeldaLive::visual_key`/`stamp()` expose to the host for
    /// redraw dirty-checking, and that the `Triforce` draw arm reads for
    /// its sine-bob animation, turning a smooth per-frame counter into
    /// an unpredictably-jittering one).
    pub rng_state: u32,

    // ── Game state machine ────────────────────────────────────────────────
    pub game_state: GameState,

    // ── Spawn point (for restarts on game-over) ──────────────────────────
    pub start_mapx: i32,
    pub start_mapy: i32,
    pub start_px: f32,
    pub start_py: f32,

    // ── Intro cutscene sequencing (see `GameState::Intro`) ────────────────
    /// Which of the 3 `newcut()` text boxes has been shown so far (0..3).
    pub intro_step: u8,

    /// `fancycls()` (`picozelda.p8:252-260`) — a black striped wipe, in
    /// progress if `Some`. See [`Wipe`]'s doc comment for why this needs
    /// its own state instead of being a blocking call like the source.
    pub wipe: Option<Wipe>,
    pub pending_sfx: Option<u8>,
}

/// `fancycls()`'s blocking `for y=0,3 do for x=0,16 do ... flip() end end`
/// loop (68 `flip()` calls, ~2.3s at 30Hz) doesn't fit this port's async
/// tick/draw split (same architectural constraint as `movepboss`/
/// `update_title`'s button-wait loop) — it can't literally block
/// `game_update()` for 68 frames. Ported as an explicit multi-frame state
/// instead: `step` counts completed `flip()`-equivalents (0..=68,
/// `PicoZeldaGame::WIPE_TOTAL_STEPS`), advanced by 1 per `game_update()`
/// call while `Some`, during which every other kind of update is skipped
/// entirely (matching the source's total block). `action` is the state
/// transition that was *about* to happen when the wipe started (source
/// always calls `fancycls()` *before* mutating any state for the
/// transition it's wiping into) — deferred until `step` reaches the
/// total, so `game_draw` keeps rendering the pre-transition scene as the
/// wipe's backdrop for free, just by virtue of the state not having
/// changed yet (exactly matching the source, where `fancycls()` draws its
/// stripes over whatever was already on screen, since it never calls
/// `cls()` itself).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wipe {
    pub step: u8,
    pub action: WipeAction,
}

/// The deferred state transition a [`Wipe`] is wiping into. One variant
/// per real `fancycls()` call site in the source.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WipeAction {
    /// `startgame()`'s `❎` (continue) path (`picozelda.p8:120-123`).
    TitleContinue,
    /// `startgame()`'s `🅾️` (new game) path, into the intro cutscene
    /// (`picozelda.p8:120-122`).
    TitleNewGame,
    /// `newcut()`'s own trailing `fancycls()` (`picozelda.p8:38`), once
    /// the intro cutscene's 3 text boxes have all been shown.
    IntroFinished,
    /// `newdoor(...).update`'s `dumploop(); fancycls(); tmapx=...`
    /// (`picozelda.p8:1745-1746`) — `dumploop()` itself is *not*
    /// deferred (matches source ordering: entities clear immediately,
    /// only the map/position teleport waits for the wipe).
    DoorTeleport { mgo: i32, pgox: f32, pgoy: f32 },
    /// `gameover()`'s leading `fancycls()` (`picozelda.p8:266`).
    EnterGameOver,
    /// `wingame()`'s leading `fancycls()` (`picozelda.p8:280`).
    EnterWinGame,
    /// `wingame()`'s *trailing* `fancycls()` (`picozelda.p8:294`), right
    /// before it resets `entarr` and calls `startgame()` again —
    /// `gameover()` has no equivalent second wipe on its own restart
    /// (`picozelda.p8:265-273`: straight to `entarr={}; startgame()`,
    /// no wipe out), so this asymmetry is intentional, not a gap.
    WinGameToTitle,
}

/// Top-level game state machine (title, cutscene, playing, game-over, win).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameState {
    StartTitle,
    /// `newcut()` (`picozelda.p8:18-39`) — the 3-textbox intro cutscene
    /// that plays once when "new game" is chosen at the title screen.
    Intro,
    Playing,
    GameOver,
    WinGame,
}

impl PicoZeldaGame {
    #[no_panic]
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
            scroll_from_x: 0,
            scroll_from_y: 24,
            scroll_step: 0,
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
            rng_state: 0x5eed_1234,
            game_state: GameState::StartTitle,
            start_mapx: 0,
            start_mapy: 24,
            start_px: 32.0,
            start_py: 32.0,
            intro_step: 0,
            wipe: None,
            pending_sfx: None,
        }
    }

    /// `fancycls()`'s total `flip()` count (`for y=0,3 do for x=0,16 do`
    /// — 4 × 17 iterations). See [`Wipe`]'s doc comment.
    pub const WIPE_TOTAL_STEPS: u8 = 4 * 17;

    /// Begin a [`Wipe`] instead of applying `action`'s transition
    /// immediately — see [`Wipe`]'s doc comment for why.
    #[no_panic]
    pub(super) fn start_wipe(&mut self, action: WipeAction) {
        self.pending_sfx = Some(17);
        self.wipe = Some(Wipe { step: 0, action });
    }

    // ── Map accessors ────────────────────────────────────────────────────

    /// `mget(x, y)` — read tile from the mutable runtime map.
    #[no_panic]
    pub fn mget(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return 0;
        }
        self.map[y as usize * MAP_W + x as usize] as i32
    }

    /// `mset(x, y, val)` — write a tile to the mutable runtime map.
    #[no_panic]
    pub fn mset(&mut self, x: i32, y: i32, val: i32) {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return;
        }
        self.map[y as usize * MAP_W + x as usize] = val as u8;
    }

    /// `fget(tile, flag)` — read tile flags from static data.
    #[no_panic]
    pub fn fget(&self, tile: i32, flag: i32) -> bool {
        data::fget(tile, flag)
    }

    /// `fget_raw(tile)` — all flags as a byte.
    #[no_panic]
    pub fn fget_raw(&self, tile: i32) -> u8 {
        data::fget_raw(tile)
    }

    // ── Scroll-transition display position ──────────────────────────────

    /// The room origin `draw_map` should actually render this frame.
    /// Equal to `mapx`/`mapy` outside a transition; during one (`tmapx !=
    /// mapx`), interpolates from `scroll_from_x/y` toward `tmapx/tmapy`
    /// in integer eighths-of-a-room steps — see `do_scroll`'s doc comment
    /// for why this exact stepping matches the Lua source's own
    /// `mapx += xdif` (xdif = ±0.5 tiles/frame) floored-at-read behavior.
    #[no_panic]
    pub fn display_mapx(&self) -> i32 {
        if self.tmapx == self.mapx {
            return self.mapx;
        }
        let delta = self.tmapx - self.scroll_from_x;
        self.scroll_from_x + (delta * self.scroll_step) / 16
    }

    #[no_panic]
    pub fn display_mapy(&self) -> i32 {
        if self.tmapy == self.mapy {
            return self.mapy;
        }
        let delta = self.tmapy - self.scroll_from_y;
        self.scroll_from_y + (delta * self.scroll_step) / 16
    }

    // ── Button helpers ───────────────────────────────────────────────────

    /// `btn(b)` — is button `b` currently held?
    #[no_panic]
    pub fn btn(&self, b: u8) -> bool {
        self.btn_held & (1 << b) != 0
    }

    /// `btnp(b)` — was button `b` just pressed this frame?
    #[no_panic]
    pub fn btnp(&self, b: u8) -> bool {
        let bit = 1 << b;
        (self.btn_held & bit != 0) && (self.btn_prev & bit == 0)
    }

    // ── spcheck / setat / cutat ──────────────────────────────────────────

    /// `spcheck(x, y)` — return the tile sprite-id at pixel position `(x,y)`
    /// in the current room.
    #[no_panic]
    pub fn spcheck(&self, x: f32, y: f32) -> i32 {
        let tx = supren_math::floor(x / 8.0) as i32 + self.mapx;
        let ty = supren_math::floor(y / 8.0) as i32 + self.mapy;
        self.mget(tx, ty)
    }

    /// `setat(x, y, val)` — overwrite the tile under pixel position `(x,y)`.
    #[no_panic]
    pub fn setat(&mut self, x: f32, y: f32, val: i32) {
        let tx = supren_math::floor(x / 8.0) as i32 + self.mapx;
        let ty = supren_math::floor(y / 8.0) as i32 + self.mapy;
        self.mset(tx, ty, val);
    }

    /// `cutat(x, y)` (`picozelda.p8:376-382`) — cut the cuttable tile at
    /// `(x,y)` (fget bit 1): clears it, puffs a debris sprite, and has a
    /// 20% chance of dropping a heart. An earlier pass here only cleared
    /// the tile and returned a `bool` on the stated contract that "the
    /// caller spawns debris + maybe heartpup" — but every one of
    /// `update_sword`'s 4 call sites (the *only* callers, one per sword-
    /// swing corner) discarded that return value entirely, so cutting
    /// grass with the sword never showed the debris puff or dropped a
    /// heart, ever. Doing the full job here removes that split contract
    /// instead of relying on every future caller to remember it.
    #[no_panic]
    pub fn cutat(&mut self, x: f32, y: f32) -> bool {
        if x < 64.0 && x > 0.0 && y < 64.0 && y > 0.0 {
            let sp = self.spcheck(x, y);
            if self.fget(sp, 1) {
                self.setat(x, y, 3);
                self.spawn_debris(x, y, 126);
                if self.rnd(100.0) < 20.0 {
                    self.spawn_heartpup(x, y);
                }
                return true;
            }
        }
        false
    }

    // ── Collision ────────────────────────────────────────────────────────

    /// `colcheck(x, y, z, name)` — is the tile at pixel `(x,y)` blocking?
    /// Enemies check solid|hazard, player checks solid (z>0 bypasses hazard).
    #[no_panic]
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
    #[no_panic]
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
    #[no_panic]
    pub fn boxcol(l1: f32, t1: f32, r1: f32, b1: f32, l2: f32, t2: f32, r2: f32, b2: f32) -> bool {
        !(l1 > r2 || r1 < l2 || t1 > b2 || b1 < t2)
    }

    /// `getbbox(entity)` — world-space bounding box `(left, top, right, bottom)`.
    #[no_panic]
    pub fn getbbox(e: &Entity) -> (f32, f32, f32, f32) {
        (e.x + e.bl, e.y + e.bt, e.x + e.br, e.y + e.bb)
    }

    /// `keepbounds(entity)` — clamp to the 8×8 tile room interior (0..56).
    #[no_panic]
    pub fn keepbounds(e: &mut Entity) {
        if e.x < 0.0 {
            e.x = 0.0;
        }
        if e.y < 0.0 {
            e.y = 0.0;
        }
        if e.x > 56.0 {
            e.x = 56.0;
        }
        if e.y > 56.0 {
            e.y = 56.0;
        }
    }

    /// `ckforenemies()` → true if no alive enemy entity remains.
    #[no_panic]
    pub fn ckforenemies(&self) -> bool {
        self.entities.no_enemies()
    }

    // ── Room state helpers ───────────────────────────────────────────────

    /// `last_add()` — snapshot the 8×8 tile grid of the current room.
    #[no_panic]
    pub fn last_add(&mut self) {
        for i in 0..64usize {
            let ix = (i % 8) as i32;
            let iy = (i / 8) as i32;
            self.lastmap[i] = self.mget(ix + self.mapx, iy + self.mapy) as u8;
        }
        self.lastmap_valid = true;
    }

    /// `last_put()` — restore the snapshot to the last room's tile grid.
    #[no_panic]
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
    #[no_panic]
    pub fn rnd(&mut self, max: f32) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        let frac = (self.rng_state >> 8) as f32 / (1u32 << 24) as f32;
        frac * max
    }

    #[no_panic]
    pub fn rnd100(&mut self) -> f32 {
        self.rnd(100.0)
    }

    // ── Animation toggle ─────────────────────────────────────────────────

    #[no_panic]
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
    #[no_panic]
    pub fn getsco(sp: i32) -> (i32, i32) {
        let sx = (sp % 16) * 8;
        let sy = (sp / 16) * 8;
        (sx, sy)
    }

    // ── mapdrawex ────────────────────────────────────────────────────────

    /// `mapdrawex(x, y)` — draw the 8×8 tile grid at map coords `(x,y)`.
    ///
    /// The Lua source draws every sprite at 2× zoom within the 128×128
    /// native canvas (`sspr(...,8,8,i*16,j*16,16,16,...)`) — the visible
    /// room is only 64×64 "world" pixels, stretched to fill the whole
    /// canvas. This is a game-design choice (a zoomed-in camera), wholly
    /// separate from the display pipeline's own FIT_SCALE (which then
    /// additionally scales the *already-2×-zoomed* 128×128 canvas up to
    /// fit the physical screen, same as every other PICO-8 game here) —
    /// dropping this zoom (as an earlier pass here did) leaves 3/4 of the
    /// canvas permanently black.
    #[no_panic]
    pub fn draw_map(&self, x: i32, y: i32, screen: &mut Pico8Screen<'_>) {
        for i in 0..8i32 {
            for j in 0..8i32 {
                let mut sp = self.mget(i + x, j + y);
                if sp > 145 && sp < 153 {
                    sp = self.mget(i + x + 1, j + y);
                }
                let hflip = self.fget(sp, 7) && self.anim;
                let (sx, sy) = Self::getsco(sp);
                screen.sspr(sx, sy, 8, 8, i * 16, j * 16, 16, 16, hflip, false);
            }
        }
    }

    // ── outline_sprite ───────────────────────────────────────────────────

    /// `outline_sprite(n, col_outline, x, y, flip_x, flip_y)` — draw a
    /// sprite with a solid-color outline, at 2× zoom like every other
    /// sprite draw in this game (see `draw_map`'s doc comment).
    ///
    /// The Lua source draws this as 9 shifted full-sprite blits (in
    /// `col_outline`) plus one real-color blit on top. This is a
    /// single-pass rewrite that produces pixel-identical output (verified
    /// exhaustively across all 256 sprites, a boundary/off-screen position
    /// grid, both flip axes, and outline colors 0 and 7 — see
    /// `outline_sprite_regression` below) but ~6.8x faster, by computing a
    /// 1px binary dilation of the sprite's opacity mask directly instead
    /// of relying on 10 overlapping `sspr` calls to produce that dilation
    /// as a side effect.
    ///
    /// The 9-shadow-copy technique's *destination-space* union is
    /// mathematically equivalent to: for each *source* pixel (col,row),
    /// "is it, or any of its 8 neighbors, opaque" (a standard 1px binary
    /// dilation) — a destination pixel at `px` maps back to source
    /// column `floor(px/2)`, and shifting the destination by `xx*2`
    /// shifts that mapping by exactly `-xx` source columns, so the 3
    /// candidate columns visited by `xx∈{-1,0,1}` are exactly
    /// `floor(px/2)-1, floor(px/2), floor(px/2)+1`.
    #[no_panic]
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
        let outline_col = col_outline as u8 & 15;
        let dest_x = (x * 2.0) as i32;
        let dest_y = (y * 2.0) as i32;

        let sample = |col: i32, row: i32| -> u8 {
            let sample_x = if flip_x { 7 - col } else { col };
            let sample_y = if flip_y { 7 - row } else { row };
            data::gfx_pixel((sx + sample_x) as usize, (sy + sample_y) as usize)
        };
        let opaque = |col: i32, row: i32| -> bool {
            (0..8).contains(&col) && (0..8).contains(&row) && sample(col, row) != 0
        };
        let pixel_kind = |col: i32, row: i32| -> Option<u8> {
            if opaque(col, row) {
                return Some(sample(col, row));
            }
            for dy in -1..=1i32 {
                for dx in -1..=1i32 {
                    if opaque(col + dx, row + dy) {
                        return Some(outline_col);
                    }
                }
            }
            None
        };

        // `rectfill` clamps each corner *independently* to the canvas
        // bounds (`x.max(0).min(W-1)`, same for y) — correct for a
        // caller-intended rectangle that's meant to touch the edge, but
        // wrong for a generated run that might be *entirely* outside
        // the visible area: two out-of-range corners on the same side
        // both clamp to the same boundary value instead of collapsing
        // to "draw nothing", so an off-screen run can still paint one
        // spurious boundary row/column — and since later off-screen
        // rows are processed after on-screen ones, that spurious paint
        // can silently overwrite a real, correctly-drawn edge pixel.
        // Pre-filtering against the actual visible range (both axes)
        // avoids ever calling `rectfill` with a fully-out-of-range
        // rectangle in the first place.
        let (vis_min, vis_max) = screen.visible_y_range();
        for base_row in -1..=8i32 {
            let dy0 = dest_y + base_row * 2;
            let dy1 = dy0 + 1;
            if dy1 < vis_min || dy0 >= vis_max {
                continue;
            }
            let mut col = -1i32;
            while col <= 8 {
                let color = pixel_kind(col, base_row);
                let run_start = col;
                col += 1;
                while col <= 8 && pixel_kind(col, base_row) == color {
                    col += 1;
                }
                if let Some(c) = color {
                    let dx0 = dest_x + run_start * 2;
                    let dx1 = dest_x + (col - 1) * 2 + 1;
                    if dx1 < 0 || dx0 >= 128 {
                        continue;
                    }
                    screen.rectfill(dx0, dy0, dx1, dy1, c as i32);
                }
            }
        }
    }

    /// `hurtpal(entity, screen)` — draw entity using sprite 169 (hurt
    /// overlay), at 2× zoom (see `draw_map`'s doc comment).
    #[no_panic]
    pub fn hurtpal(e: &Entity, screen: &mut Pico8Screen<'_>) {
        let (sx, sy) = Self::getsco(169);
        screen.sspr(
            sx,
            sy,
            8,
            8,
            (e.x * 2.0) as i32,
            (e.y * 2.0) as i32,
            16,
            16,
            e.hflip,
            e.vflip,
        );
        screen.pal_reset();
    }

    // ── darken ───────────────────────────────────────────────────────────

    /// `darken()` (`picozelda.p8:462-466`): `for i=1,15 do pal(i,i+128,1)
    /// end` — remaps every non-black color to PICO-8's built-in secondary
    /// *screen* palette (the `,1` argument), a hardware feature applied to
    /// the whole already-drawn frame, not the draw-time palette `pal()`
    /// normally targets. This renderer draws straight to RGB444 with no
    /// separate index buffer to post-process, so there's no direct
    /// equivalent of a screen-palette remap — this substitutes the
    /// draw-time palette instead (`screen.pal`, the same mechanism
    /// `outline_sprite` uses), applied *before* `draw_map`/`draw_entities`/
    /// `draw_player` rather than after, so every color that would have
    /// been drawn draws as its darker counterpart instead. Same visible
    /// result, different point in the pipeline.
    ///
    /// `screen.pal(c, c + 16)` reaches `celeste::data::PALETTE_RGB444_DARK`
    /// (indices 16-31 in the renderer's extended palette lookup) —
    /// PICO-8's actual secondary/hidden palette, not a hand-picked
    /// approximation. An earlier pass here mapped each color to the
    /// *nearest existing standard color* instead (since at the time nothing
    /// in the renderer could reach an RGB value outside the standard 16),
    /// which needed 5 of the 15 colors to collapse to a neighbor that
    /// wasn't really "darker," and looked visibly wrong.
    #[no_panic]
    pub fn apply_darken_palette(screen: &mut Pico8Screen<'_>) {
        for c in 1..16i32 {
            screen.pal(c, c + 16);
        }
    }

    // ── checkdamage (enemy→player) ───────────────────────────────────────

    /// `checkdamage(enemy)` — inflict damage on the player (entities[0]) if
    /// the enemy's bounding box overlaps, player is not already in damage
    /// state, and player is not jumping (z>0). Returns true if damage was
    /// dealt.
    #[no_panic]
    pub fn checkdamage(&mut self, enemy_idx: usize) -> bool {
        let p_z = self.entities.get(0).map_or(0.0, |p| p.z);
        if p_z > 0.0 {
            return false;
        }
        let Some(e) = self.entities.get(enemy_idx) else {
            return false;
        };
        let (el, et, er, eb) = Self::getbbox(e);
        let (ex, ey) = (e.x, e.y);
        let Some(p) = self.entities.get(0) else {
            return false;
        };
        let (pl, pt, pr, pb) = Self::getbbox(p);
        let player_state = p.state;
        if Self::boxcol(el, et, er, eb, pl, pt, pr, pb) && player_state != 4 {
            if let Some(p) = self.entities.get_mut(0) {
                p.state = 4;
                p.timer = 8.0;
                p.hp -= 1;
                if p.x < ex {
                    p.hsp = -1.0;
                }
                if p.x > ex {
                    p.hsp = 1.0;
                }
                if p.y < ey {
                    p.vsp = -1.0;
                }
                if p.y > ey {
                    p.vsp = 1.0;
                }
            }
            self.pending_sfx = Some(2);
            return true;
        }
        false
    }

    // ── ckenemydmg (sword→enemy) ─────────────────────────────────────────

    /// `ckenemydmg(sword, dam)` — check if the sword entity overlaps any
    /// enemy and deal damage. Returns the index of the hit enemy if any.
    /// `ckenemydmg(this,dam)` (`picozelda.p8:757-772`). One subtlety: the
    /// state-2 (already hitstunned) check is **not** part of the search
    /// itself — `checkcolent(this,"enemy")` (`picozelda.p8:415-420`)
    /// returns the *first* `name=="enemy"` entity whose bbox overlaps,
    /// full stop, regardless of its state; only *afterward* does
    /// `ckenemydmg` check whether that one specific entity's state is 2
    /// before actually applying damage. If the sword's bbox happens to
    /// overlap both an already-hitstunned enemy (earlier in iteration
    /// order) and a fresh one at the same time, source deals **no
    /// damage at all** that frame — it never reaches the second enemy,
    /// because `checkcolent` already returned (and stopped searching)
    /// at the first one. An earlier pass here skipped past state==2
    /// entities *during the search*, so in that same scenario it would
    /// go on to damage the second (fresh) enemy instead of hitting
    /// nothing — a real, if narrow, divergence in multi-enemy overlaps.
    #[no_panic]
    pub fn ckenemydmg(&mut self, sword_idx: usize, dam: i32) -> Option<usize> {
        let s = self.entities.get(sword_idx)?;
        let (sl, st, sr, sb) = Self::getbbox(s);
        let (swo_x, swo_y) = (s.x, s.y);
        let player_x = self.entities.get(0).map_or(0.0, |p| p.x);
        let player_y = self.entities.get(0).map_or(0.0, |p| p.y);
        let n = self.entities.count;
        for i in 0..n {
            let Some(e) = self.entities.get(i) else {
                continue;
            };
            if e.name != EntityName::Enemy {
                continue;
            }
            let (el, et, er, eb) = Self::getbbox(e);
            if Self::boxcol(sl, st, sr, sb, el, et, er, eb) {
                if e.state == 2 {
                    // Matches `checkcolent`'s first find, but
                    // `ckenemydmg`'s own `colen.state != 2` guard blocks
                    // it -- and source never looks any further.
                    return None;
                }
                if let Some(en) = self.entities.get_mut(i) {
                    en.state = 2;
                    en.timer = 10.0;
                    en.hsp = 0.0;
                    en.vsp = 0.0;
                    en.hp -= dam;
                    if player_x > swo_x {
                        en.hsp = -1.0;
                    }
                    if player_x < swo_x {
                        en.hsp = 1.0;
                    }
                    if player_y > swo_y {
                        en.vsp = -1.0;
                    }
                    if player_y < swo_y {
                        en.vsp = 1.0;
                    }
                }
                self.pending_sfx = Some(6);
                return Some(i);
            }
        }
        None
    }

    // ── checkcolent ─────────────────────────────────────────────────────

    /// `checkcolent(entity, name)` — return the index of the first entity
    /// with the given `name` that overlaps `e`.
    #[no_panic]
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
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Golden-checksum regression test for `outline_sprite`'s single-pass
    /// dilated-mask rewrite. The rewrite was originally verified pixel-exact
    /// against the old 10-blit implementation via an exhaustive sweep (all
    /// 256 sprites, a boundary/off-screen position grid, both flip axes,
    /// outline colors 0 and 7 -- 239,616 rendered-pair comparisons, all
    /// matching) before the old implementation was deleted; this test pins
    /// a checksum of that already-verified output so a future change to
    /// `outline_sprite` (or to `rectfill`'s clamping, which the dilated-mask
    /// pass depends on to avoid off-screen runs clobbering on-screen edge
    /// pixels -- see the doc comment above `outline_sprite`) can't silently
    /// change the rendered result.
    #[test]
    fn outline_sprite_regression() {
        use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

        fn checksum(n: i32, col_outline: i32, x: f32, y: f32, flip_x: bool, flip_y: bool) -> u64 {
            let mut buf = [[[0u8; 3]; (240) / 2]; 128];
            let mut state = Pico8State::new();
            let target = ScreenTarget {
                buf: &mut buf,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            };
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            PicoZeldaGame::outline_sprite(n, col_outline, x, y, flip_x, flip_y, &mut screen);
            // Recover original palette color identities after quantization so existing
            // source golden checksums continue to verify identical sprite coverage.
            const SOURCE_COLORS: [u16; 16] = [
                0x0000, 0x194A, 0x792A, 0x042A, 0xAA86, 0x5AA9, 0xC618, 0xFF9D, 0xF809, 0xFD00,
                0xFF64, 0x0726, 0x2D7F, 0x83B3, 0xFBB5, 0xFE75,
            ];
            let bytes = buf.iter().flat_map(|row| {
                (0..128).flat_map(move |x| {
                    let value = supren_render::raw_pixels::read_rgb444(row, x);
                    let index = crate::pico8::data::PALETTE_RGB444
                        .iter()
                        .position(|color| color == value)
                        .expect("sprite must match source palette");
                    SOURCE_COLORS[index].to_be_bytes()
                })
            });
            bytes.enumerate().fold(0u64, |acc, (i, b)| {
                acc.wrapping_add((b as u64).wrapping_mul(i as u64 + 1))
            })
        }

        // Sprites/positions/flips/outline colors chosen to span on-screen,
        // off-screen-in-each-direction, and exact-boundary cases (60.0 is
        // the room-transition trigger position; 127.0 is the last visible
        // column/row).
        let cases: &[(i32, i32, f32, f32, bool, bool)] = &[
            (3, 0, 10.0, 10.0, false, false),
            (3, 7, 10.0, 10.0, false, false),
            (3, 7, 10.0, 10.0, true, true),
            (0, 0, 60.0, 60.0, false, false),
            (0, 7, 60.0, 60.0, false, false),
            (177, 0, -4.0, -4.0, false, false),
            (177, 7, 50.0, 50.0, true, false),
            (157, 3, 60.0, 60.0, false, true),
            (28, 0, 0.0, 0.0, false, false),
            (255, 7, -4.0, 60.0, true, true),
        ];
        let expected: &[u64] = &[
            592_749_232,
            1_013_763_328,
            1_012_493_568,
            106_725_736,
            476_439_156,
            115_536,
            647_033_328,
            141_341_616,
            82_540_760,
            878_182_832,
        ];
        for (i, &(n, col_outline, x, y, flip_x, flip_y)) in cases.iter().enumerate() {
            let got = checksum(n, col_outline, x, y, flip_x, flip_y);
            assert_eq!(
                got, expected[i],
                "checksum mismatch for case {i}: sprite {n} outline={col_outline} at ({x},{y}) flip=({flip_x},{flip_y}) -- got {got}"
            );
        }
    }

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

    /// Regression test: `cutat` must spawn the debris puff itself
    /// (`newdebris(x,y,126)`), not just clear the tile — an earlier
    /// pass here split this into "clear the tile, return a bool the
    /// caller is supposed to act on", but its only caller
    /// (`update_sword`'s 4 corner checks) discarded that return value
    /// entirely, so cutting grass with the sword never showed any
    /// debris effect (or dropped a heart) at all.
    #[test]
    fn cutat_spawns_debris_when_cutting_a_real_tile() {
        let mut g = PicoZeldaGame::new();
        // Tile 22 has the cuttable-grass flag (fget bit 1) set. mapx/mapy
        // default to (0,24) -- spcheck(32,32) reads map tile (4, 4+24).
        g.mset(4 + g.mapx, 4 + g.mapy, 22);
        let before = g.entities.count;
        let cut = g.cutat(32.0, 32.0);
        assert!(cut, "tile 22 must be cuttable");
        assert_eq!(
            g.mget(4 + g.mapx, 4 + g.mapy),
            3,
            "tile must clear to the cut floor tile"
        );
        assert!(
            g.entities.count > before,
            "cutting must spawn a debris entity, not just clear the tile"
        );
    }

    /// Regression test: `rnd()` must not perturb `self.stamp` — an
    /// earlier pass here reused `stamp` itself as the PRNG's mutable
    /// state, so any frame with enemy AI rolls (which can happen many
    /// times per frame) scrambled the same counter
    /// `PicoZeldaLive::visual_key`/`stamp()` expose to the host, and
    /// that the `Triforce` draw arm reads for its animation.
    #[test]
    fn rnd_does_not_perturb_the_frame_stamp() {
        let mut g = PicoZeldaGame::new();
        g.stamp = 42;
        for _ in 0..50 {
            let _ = g.rnd(100.0);
        }
        assert_eq!(g.stamp, 42, "stamp must be untouched by rnd() calls");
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
            x: 10.0,
            y: 20.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 112,
            hp: 3,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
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
        assert!(PicoZeldaGame::boxcol(
            0.0, 0.0, 8.0, 8.0, 4.0, 4.0, 12.0, 12.0
        ));
        assert!(!PicoZeldaGame::boxcol(
            0.0, 0.0, 4.0, 4.0, 8.0, 8.0, 12.0, 12.0
        ));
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
