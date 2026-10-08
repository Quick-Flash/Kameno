/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core game state — direct 1:1 port of `blood_moon.p8`'s `_init` /
//! `_update60` / `_draw` and all helper functions.
//!
//! Phase 1 (skeleton): just enough state to wire `GameId::BloodMoon`
//! end-to-end and show a placeholder screen. Real entity/world/player
//! logic (Phases 4+) fills this in.

use super::data;
use supren_no_panic::no_panic;

/// `load_bin(slot)`/`save(slot)` (`blood_moon.p8:1125-1200`)'s exact
/// 64-byte-per-slot layout, verified against the real cart in
/// `BLOODMOON_PORT_PLAN.md`'s memory-map table:
///
/// | offset | field |
/// |---|---|
/// | 0..32 | `sv_dat` flags, 8 bits/byte = 256 flags (`sub_dat[i*8+j]`) |
/// | 32 | `mhp` |
/// | 33 | `hp` |
/// | 34 | `money` |
/// | 35 | `arrows` |
/// | 36 | `bombs` |
/// | 37..45 | `item[1..8]` (`peek(24100+sl+i)`, i=1..8) |
/// | 45 | room location (`mx+my*16`) |
/// | 46 | player tile position within room (`x1+y1*16`) |
/// | 47 | `blood` |
/// | 48..64 | unused (never read/written by the source) |
///
/// Unlike PicoZelda's explicit `has_save` byte, the source has no
/// separate "does this slot have a save" flag — it's derived from
/// `mhp != 0` (`_init()`'s title loop: `hh = peek(24096+i*64)`, checked
/// for `!= 0` to show "bram N" vs "new game"). Ported the same way via
/// `has_save()` rather than inventing a stored field the source doesn't
/// have.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct BloodMoonSaveData {
    #[serde(with = "serde_u8_32")]
    pub sv_dat: [u8; 32],
    pub mhp: u8,
    pub hp: u8,
    pub money: u8,
    pub arrows: u8,
    pub bombs: u8,
    pub items: [u8; 8],
    pub loc_room: u8,
    pub loc_tile: u8,
    pub blood: u8,
}

/// Serde helper for `[u8; 32]` — serde's const-generic array impl requires
/// the `alloc` feature, which this `no_std` crate does not enable. Uses
/// `serialize_tuple`/`deserialize_tuple` (fixed, statically-known length),
/// not `serialize_seq` — postcard writes a varint length prefix for `seq`
/// but not for `tuple`, and `[u8; 32]`'s `MaxSize` derive (see
/// `storage_size.rs`) assumes the no-prefix tuple encoding to match plain
/// fixed-size arrays.
mod serde_u8_32 {
    use serde::{
        Deserializer, Serializer,
        de::{SeqAccess, Visitor},
        ser::SerializeTuple,
    };
    use supren_no_panic::no_panic;

    #[no_panic]
    pub fn serialize<S: Serializer>(arr: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        let mut tup = s.serialize_tuple(32)?;
        for &b in arr.iter() {
            tup.serialize_element(&b)?;
        }
        tup.end()
    }

    #[no_panic]
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = [u8; 32];
            #[no_panic]
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("array of 32 bytes")
            }
            #[no_panic]
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut arr = [0u8; 32];
                for (i, slot) in arr.iter_mut().enumerate() {
                    *slot = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::invalid_length(i, &self))?;
                }
                Ok(arr)
            }
        }
        d.deserialize_tuple(32, V)
    }
}

impl BloodMoonSaveData {
    #[no_panic]
    pub const fn empty() -> Self {
        Self {
            sv_dat: [0u8; 32],
            mhp: 0,
            hp: 0,
            money: 0,
            arrows: 0,
            bombs: 0,
            items: [0u8; 8],
            loc_room: 0,
            loc_tile: 0,
            blood: 0,
        }
    }

    /// `hh != 0` in `_init()`'s title-select loop (`blood_moon.p8:35-45`)
    /// — no explicit "has save" flag exists in the source; a fresh slot
    /// simply has every field zeroed, and `mhp == 0` is what the source
    /// itself checks to decide "new game" vs "bram N".
    #[no_panic]
    pub fn has_save(&self) -> bool {
        self.mhp != 0
    }

    /// `new_game(slot)` (`blood_moon.p8:1159-1170`).
    #[no_panic]
    pub fn new_game() -> Self {
        Self {
            sv_dat: [0u8; 32],
            mhp: 3,
            hp: 3,
            money: 0,
            arrows: 0,
            bombs: 0,
            items: [0u8; 8],
            // `mx,my,mx2,my2 = 7,5,7,5` -> room 7+5*16=87; player spawns at
            // (48,72) -> tile (6,9) -> 6+9*16=150.
            loc_room: 7 + 5 * 16,
            loc_tile: 6 + 9 * 16,
            blood: 0,
        }
    }
}

impl Default for BloodMoonSaveData {
    #[no_panic]
    fn default() -> Self {
        Self::empty()
    }
}

/// The source's `_init()` shows all 3 save slots (`for i=0,2 do hh =
/// peek(24096+i*64) ...`) and lets the player pick one at its own
/// in-game title screen — unlike PicoZelda (a single implicit save),
/// slot *selection* is part of this game's own state machine, not
/// something the host/menu layer resolves before entering. So
/// `BloodMoonLive` is constructed with all 3 slots, not one.
pub const BLOOD_MOON_SAVE_SLOTS: usize = 3;

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct BloodMoonSaveSlots {
    pub slots: [Option<BloodMoonSaveData>; BLOOD_MOON_SAVE_SLOTS],
}

impl BloodMoonSaveSlots {
    #[no_panic]
    pub const fn const_default() -> Self {
        Self {
            slots: [None; BLOOD_MOON_SAVE_SLOTS],
        }
    }
}

impl Default for BloodMoonSaveSlots {
    #[no_panic]
    fn default() -> Self {
        Self::const_default()
    }
}

/// Live gameplay map dimensions. `load_map(memx,memy,dx,dy)` writes a
/// 16×14 room into columns `dx..dx+16` (`dx` is 0 or 16 — the *other*
/// half holds the next room mid-scroll, `scroll()`'s `p1`/`p2` split),
/// so the *working* live map needs 32 columns, not just 16 — a
/// meaningfully different shape from PicoZelda's one-big-static-map
/// design: Blood Moon has no persistent world map at all, just this
/// small buffer that `load_map` completely rebuilds (from the verified
/// compressed room-pattern tables, `data::room_pattern_id`/
/// `room_pattern_tile`) every time a new room loads. Columns 64+/rows
/// 16+ of the *cart's static* map double as data tables (verified in
/// `BLOODMOON_PORT_PLAN.md`) and are never touched by `load_map`'s
/// writes (which stay within columns 0-31, rows 0-13) — so this live
/// buffer only ever needs to cover the gameplay area, not the whole
/// cart map.
pub const LIVE_MAP_W: usize = 32;
pub const LIVE_MAP_H: usize = 14;

/// `intro()`/`outro()` (`blood_moon.p8:1885-1895`) both call the shared
/// `cutscene()`; `kind` is only needed to pick which fixed dialogue
/// string plays and what happens on exit — `intro` resumes the boot
/// sequence (`new_game`'s caller, `_init`'s title loop), `outro` calls
/// the source's `run()` (a full cart reset back to the title screen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CutsceneKind {
    Intro,
    Outro,
}

/// What [`GameState::TransitionOut`] should do once its 16 steps finish
/// — the source's `transition_out()` is called from three different
/// places (`_init`'s boot sequence, `flag_tab[2]`'s door teleport,
/// `game_over()`), each with a different "instant setup" step in
/// between the wipe out and (for two of them) the wipe back in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransitionOutNext {
    /// `_init()`'s boot sequence (`blood_moon.p8:64-74`): load the
    /// active slot's room (`load_map`/`load_secret`/`spawn`/`load_objs`,
    /// all *before* the matching `transition_in()` — unlike the door
    /// path below, note the different ordering), then
    /// [`GameState::TransitionIn`] with [`TransitionInNext::Playing`].
    BootRoom,
    /// `flag_tab[2]`'s door teleport (`blood_moon.p8:336-357`): move to
    /// the destination room/tile, `load_map`/`dump`/`spawn` (but *not*
    /// `load_secret`/`load_objs` yet — those run *after* the matching
    /// `transition_in()` on this path, per the source's own literal
    /// ordering), then [`GameState::TransitionIn`] with
    /// [`TransitionInNext::DoorArrival`].
    DoorTeleport,
    /// `game_over()` (`blood_moon.p8:1202-1215`): once the wipe finishes,
    /// go straight to [`GameState::GameOver`] — there's no matching
    /// `transition_in()` on this path, the screen just stays wiped-out
    /// behind the "game over" text.
    GameOver,
}

/// What [`GameState::TransitionIn`] should do once its 16 steps finish —
/// see [`TransitionOutNext`]'s doc comment for why the door-teleport
/// path needs extra work here that the boot path already did earlier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransitionInNext {
    Playing,
    DoorArrival,
}

/// What [`GameState::BossCut`] should run once its 13-step camera pan
/// finishes and the boss(es) are spawned. In the source, `boss_cut()`
/// is a *blocking* call made from inside `load_secret()`'s own
/// `sec_table[12..15]` handlers — once it returns, whichever function
/// called `load_secret()` keeps running its own remaining statements
/// (`_init()`'s boot sequence still calls `spawn()`/`load_objs()`/
/// `transition_in()` afterward regardless of whether a boss was just
/// spawned; `scroll()`'s room-arrival tail still calls `load_objs()`/
/// updates `safe_x,safe_y`; `flag_tab[2]`'s door-arrival tail only
/// still needs `load_objs()`). Since this port can't literally resume
/// in the middle of a suspended call the way Lua can, each of those
/// three distinct "everything after `load_secret()` returns" tails is
/// its own variant here, run once [`BossCut`]'s pan finishes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BossCutResume {
    /// `_init()`'s boot sequence (`blood_moon.p8:72-74`): `spawn()`,
    /// `load_objs()`, clamp bombs/arrows, then
    /// [`GameState::TransitionIn`].
    BootRemainder,
    /// `_update60`'s room-transition tail (`blood_moon.p8:103-105`):
    /// `load_objs()`, re-derive `safe_x,safe_y` from the player's
    /// post-scroll position, then [`GameState::Playing`].
    ScrollArrivalRemainder,
    /// `flag_tab[2]`'s door-teleport tail (`blood_moon.p8:355`): just
    /// `load_objs()` (position was already set before the wipe), then
    /// [`GameState::Playing`].
    DoorArrivalRemainder,
}

/// Top-level game state machine — direct analog of the source's various
/// blocking `repeat`/`while` loops (`_init`'s title screen, `pause()`,
/// `game_over()`, `cutscene()`, `scroll()`, `transition_out`/`_in()`,
/// `boss_cut()`), each of which can't literally block this port's async
/// tick/draw split (same constraint PicoZelda's own `GameState`/`Wipe`
/// solved first — mirrored here). Every non-`Playing` variant advances
/// (or waits on input) exactly one step per real [`state::game_update`]
/// call, matching one `flip()`/loop-iteration of the source.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GameState {
    /// `_init()`'s slot-select loop (`blood_moon.p8:30-61`).
    Title { aty: i32, x_hold: i32 },
    /// `cutscene()` (`blood_moon.p8:1914-1948`), played by `intro()`/
    /// `outro()`. `word_idx` is the source's own `i` (1-based count of
    /// words consumed so far, advanced once per real frame) — genuinely
    /// observable state, not just a draw concern: the source only
    /// *commits* a text line to the (never-cleared) screen once enough
    /// words have accumulated to overflow the 32-char line width, so
    /// which lines are visible depends on exactly how many frames have
    /// passed, not a simple "reveal one more character" counter.
    Cutscene { kind: CutsceneKind, word_idx: i32 },
    /// `transition_out()` (`blood_moon.p8:759-769`) — 16 steps.
    TransitionOut { step: i32, next: TransitionOutNext },
    /// `transition_in()` (`blood_moon.p8:771-782`) — 16 steps.
    TransitionIn { step: i32, next: TransitionInNext },
    /// `_update60`'s normal per-entity-update branch.
    Playing,
    /// `scroll(ox,oy)` (`blood_moon.p8:709-740`) — the room-to-room
    /// camera pan, `ox`/`oy` counting down toward `(0,0)` by ±4/frame.
    /// `ox2`/`oy2` are the *starting* values (`scroll`'s own upvalues,
    /// fixed for the whole pan) — needed by the draw path's `p2` layer
    /// offset (`ox-ox2`, `blood_moon.p8:717`), not re-derivable from the
    /// live `ox`/`oy` alone once they've started counting down.
    Scrolling {
        ox: i32,
        oy: i32,
        ox2: i32,
        oy2: i32,
    },
    /// `pause()` (`blood_moon.p8:1218-1247`).
    Pause,
    /// `game_over()`'s own `repeat...until btn(🅾️)` wait
    /// (`blood_moon.p8:1206-1213`) — note `btn`, not `btnp`: held, not
    /// just-pressed, matching the source exactly.
    GameOver,
    /// `boss_cut()` (`blood_moon.p8:1556-1566`) — 13 steps (`for i=0,12`),
    /// then spawns `boss`/`pickup_n`'s specific boss set (position table
    /// per boss id, `sec_table[12..15]`, `blood_moon.p8:1306-1335`).
    BossCut {
        step: i32,
        boss: u8,
        pickup_n: i32,
        resume: BossCutResume,
    },
    /// `sec_table[10]`'s own trailing wait (`blood_moon.p8:1297-1304`) —
    /// a dungeon-name banner sits on screen, frozen, until dismissed
    /// with ❎/🅾️, then the room's flag is set and the caller's own
    /// remaining "everything after `load_secret()` returns" work runs,
    /// same [`BossCutResume`] shape [`GameState::BossCut`] uses (this
    /// wait is reached from the exact same 3 call sites).
    DungeonBanner {
        text_idx: usize,
        resume: BossCutResume,
    },
    /// `item_cut(this)`'s blocking fanfare wait (`blood_moon.p8:1896-
    /// 1912`) — the source blocks on `while not silent() do _draw();
    /// flip() end`, waiting for the "got item" jingle to finish; this
    /// port's audio is a stubbed no-op (no channel is ever busy), so
    /// that condition can't be replicated literally — [`state::
    /// ITEM_FANFARE_FRAMES`] is a fixed, chosen substitute duration
    /// instead (there's no real jingle length left to derive one from).
    ///
    /// `pickup_idx` is the collected pickup's own pool slot — `item_cut`
    /// repositions `this` to hover over the player's head
    /// (`this.x=pl().x, this.y=pl().y-8, this.z=pl().z`) and leaves it
    /// alive (still drawn, still bobbing via its own unconditional
    /// `s_time`/`z` update) for the whole freeze; `del(earr,this)` only
    /// runs once the source's blocking wait *returns*, not before it —
    /// so this state must keep the pickup alive too, not remove it on
    /// collection the way the non-fanfare pickups do.
    ItemFanfare {
        step: i32,
        pickup_idx: usize,
        resume: ItemFanfareResume,
    },
}

/// What [`GameState::ItemFanfare`] does once its frozen wait ends —
/// mirrors `item_cut(this)`'s own three real call sites inside
/// `pickup(x,y,n).s_table[1]` (`blood_moon.p8:1472-1508`): `n==10`
/// continues into `outro()` (`blood_moon.p8:1481`); `n==15` continues
/// into `flag_tab[2](pl())`'s door teleport plus the deferred autosave
/// (`blood_moon.p8:1489-1494`, `save_exit=true`); every other
/// fanfare-eligible `n` (1, and 2..=9) just resumes normal play.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemFanfareResume {
    Playing,
    Outro,
    DoorTeleportAndSave,
}

/// Top-level game state — direct analog of the source's globals
/// (`earr`, `mx`/`my`/`mx2`/`my2`, `p1`/`p2`, the live `mset`-able map).
pub struct BloodMoonGame {
    pub slots: BloodMoonSaveSlots,
    /// `aty` — which slot is selected/active (`None` until the title
    /// screen's slot-select loop picks one).
    pub active_slot: Option<usize>,
    pub stamp: u32,
    /// `rnd(...)` — the source's own PICO-8 `rnd()` calls (dash particle
    /// chance, boss sprite variety, enemy spawn spots). No need to match
    /// PICO-8's exact RNG bit-for-bit (nothing here depends on a
    /// specific replayable sequence); reuses this codebase's existing
    /// `XorShift64` utility rather than a bespoke one.
    pub rng: crate::rng::XorShift64,

    pub entities: EntityPool,
    /// Live, `mset`-able room buffer — see [`LIVE_MAP_W`]'s doc comment.
    pub live_map: [u8; LIVE_MAP_W * LIVE_MAP_H],
    /// `mx,my` — current room (tile-space room coordinates, `mx = mapx/8`
    /// equivalent — source stores the room coordinate directly, not a
    /// pixel offset).
    pub mx: i32,
    pub my: i32,
    /// `mx2,my2` — target room; `_update60` triggers a room load once
    /// these differ from `mx,my` (`move(this)`'s edge-crossing checks
    /// increment/decrement them).
    pub mx2: i32,
    pub my2: i32,
    /// `p1,p2` — the current/next room's draw-palette id, `load_map`'s
    /// own return value (`data::room_palette_id`).
    pub p1: i32,
    pub p2: i32,

    // ── Live session state (mirrors the source's own globals; only
    // synced into `BloodMoonSaveData` at `save()` time, exactly like the
    // source keeps these as plain globals separate from the persisted
    // `dset`/peek slot storage — see `save(slot)`/`load_bin(slot)`) ────
    pub mhp: i32,
    pub money: i32,
    pub arrows: i32,
    pub bombs: i32,
    pub blood: i32,
    pub items: [u8; 8],
    /// `sv_dat` — 256 event/collected flags, packed as `sv_dat[i*8+j]`
    /// (1-based in the source; stored here as a plain bitset matching
    /// `BloodMoonSaveData::sv_dat`'s on-disk packing).
    pub sv_dat: [u8; 32],
    /// `i_ch` — which of the 6 action-item slots (bomb/arrow/candle/
    /// fireball/jump/dash) is currently selected for the O button.
    pub i_ch: i32,
    /// `flame` (`ch_tab[6]`'s `if not flame`) — set once the candle is
    /// lit, blocking relighting until it resets. Despite reading like a
    /// "still burning" flag, the source's *only* reset site is
    /// `load_map`'s own trailing `flame = false` (`blood_moon.p8:642`)
    /// — a candle stays permanently unusable within a room until the
    /// room itself reloads (any real room entry, or `boss_1`'s own
    /// periodic `load_map` calls during its door-opening animation),
    /// regardless of whether the candle-fire projectile it spawned has
    /// actually expired yet.
    pub flame: bool,
    pub safe_x: f32,
    pub safe_y: f32,

    // ── Top-level state machine (see [`GameState`]'s doc comment) ──────
    pub game_state: GameState,
    /// `an` (`blood_moon.p8:86-87`) — a free-running 0..20 animation
    /// counter, incremented once per real frame regardless of state.
    pub an: i32,
    /// `flash` (`blood_moon.p8:85,118-121`) — this frame's screen-flash
    /// request (`b_dm`'s hit-flash), reset every frame; a draw-time
    /// concern, reported by [`super::bosses::BossUpdate::flash`] into
    /// here rather than acted on directly.
    pub flash: bool,
    /// `save_exit` (`blood_moon.p8:27,122-125`) — a deferred autosave
    /// request, drained once per frame.
    pub save_exit: bool,
    /// `n2` at the moment a boss secret was triggered — see
    /// [`super::world::SecretEffect::SpawnBoss`]'s doc comment for why
    /// this needs to be threaded through explicitly rather than a bare
    /// global; stored here (not per-boss-entity) because the source's
    /// own `n2` genuinely is a single shared value every segment of one
    /// boss fight reads back from at defeat time, matching how every
    /// other source global in this port (`mx`, `p1`, `sv_dat`, ...)
    /// already becomes a named [`BloodMoonGame`] field.
    pub boss_pickup_n: i32,
    /// `btn(b)`'s current bitmask (bits 0-5 match `move(this)`'s own
    /// layout — 0=left,1=right,2=up,3=down,4=❎,5=🅾️; bit 6 is the
    /// dedicated pause/menu button `poke(0x5f30,1)` remaps `btn(6)` to,
    /// `pause()`'s own entry/exit condition).
    pub btn_held: u8,
    pub btn_prev: u8,
    pub pending_sfx: Option<u8>,
    pub pending_music: Option<i16>,
    pub boss_death_sfx_ticks: u8,
}

impl BloodMoonGame {
    #[no_panic]
    pub const fn new(slots: BloodMoonSaveSlots) -> Self {
        Self {
            slots,
            active_slot: None,
            stamp: 0,
            rng: crate::rng::XorShift64::new(0x5eed_1234),
            entities: EntityPool::new(),
            live_map: [0u8; LIVE_MAP_W * LIVE_MAP_H],
            mx: 0,
            my: 0,
            mx2: 0,
            my2: 0,
            p1: 0,
            p2: 0,
            mhp: 0,
            money: 0,
            arrows: 0,
            bombs: 0,
            blood: 0,
            items: [0u8; 8],
            sv_dat: [0u8; 32],
            i_ch: 1,
            flame: false,
            safe_x: 0.0,
            safe_y: 0.0,
            game_state: GameState::Title { aty: 0, x_hold: 0 },
            an: 0,
            flash: false,
            save_exit: false,
            boss_pickup_n: 0,
            btn_held: 0,
            btn_prev: 0,
            pending_sfx: None,
            pending_music: Some(36),
            boss_death_sfx_ticks: 0,
        }
    }

    /// `get_music()` (`blood_moon.p8:691-696`).
    #[no_panic]
    pub fn room_music(&self) -> i16 {
        if self.my > 7 {
            16
        } else if self.mx > 13 {
            36
        } else {
            2
        }
    }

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

    /// The active slot's save data, or an empty one if none is active yet
    /// (title screen) or the active slot has never been played.
    #[no_panic]
    pub fn active_save(&self) -> BloodMoonSaveData {
        self.active_slot
            .and_then(|i| self.slots.slots[i])
            .unwrap_or_default()
    }

    /// `mget(x, y)` against the *live* room buffer (not the static cart
    /// map — see `LIVE_MAP_W`'s doc comment). Out-of-bounds reads return
    /// 0, matching PICO-8's own `mget`.
    #[no_panic]
    pub fn mget(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= LIVE_MAP_W as i32 || y >= LIVE_MAP_H as i32 {
            return 0;
        }
        self.live_map[y as usize * LIVE_MAP_W + x as usize] as i32
    }

    #[no_panic]
    pub fn mset(&mut self, x: i32, y: i32, v: i32) {
        if x < 0 || y < 0 || x >= LIVE_MAP_W as i32 || y >= LIVE_MAP_H as i32 {
            return;
        }
        self.live_map[y as usize * LIVE_MAP_W + x as usize] = v as u8;
    }

    /// `fget(mget(x,y), flag)` shorthand, reading tile flags from the
    /// *static* cart's verified `TILE_FLAGS` table (flags are a property
    /// of the sprite id, not the live room state).
    #[no_panic]
    pub fn fget_at(&self, x: i32, y: i32, flag: i32) -> bool {
        data::fget(self.mget(x, y), flag)
    }

    /// `pl()` (`blood_moon.p8:330-332`) — the player always lives at
    /// entity-pool slot 0.
    #[no_panic]
    pub fn pl(&self) -> Option<&Entity> {
        self.entities.get(0)
    }

    #[no_panic]
    pub fn pl_mut(&mut self) -> Option<&mut Entity> {
        self.entities.get_mut(0)
    }

    /// `load_bin(slot)` (`blood_moon.p8:1125-1157`)'s field-copy half —
    /// room/location loading is a separate step (`load_bin` also derives
    /// `mx,my,safe_x,safe_y` from the slot; ported as
    /// [`Self::apply_save_location`] since it needs the live map/entity
    /// pool, not just these plain fields).
    #[no_panic]
    pub fn load_save_fields(&mut self, save: &BloodMoonSaveData) {
        self.sv_dat = save.sv_dat;
        self.mhp = save.mhp as i32;
        self.money = save.money as i32;
        self.arrows = save.arrows as i32;
        self.bombs = save.bombs as i32;
        self.blood = save.blood as i32;
        self.items = save.items;
        self.mx = save.loc_room as i32 % 16;
        self.my = save.loc_room as i32 / 16;
        self.mx2 = self.mx;
        self.my2 = self.my;
        self.safe_x = (save.loc_tile as i32 % 16) as f32 * 8.0;
        self.safe_y = (save.loc_tile as i32 / 16) as f32 * 8.0;
    }

    /// `save(slot)` (`blood_moon.p8:1172-1200`)'s field-copy half —
    /// captures the live session fields into a [`BloodMoonSaveData`].
    /// `hp`/player position are read from the player entity itself
    /// (source's own `hp = mhp; pl().hp = hp` / `x1 = flr(pl().x/8)`).
    #[no_panic]
    pub fn to_save_data(&self) -> BloodMoonSaveData {
        let (hp, x1, y1) = self
            .pl()
            .map(|p| {
                (
                    p.hp,
                    supren_math::floor(p.x / 8.0) as i32,
                    supren_math::floor(p.y / 8.0) as i32 + 1,
                )
            })
            .unwrap_or((self.mhp, 0, 0));
        BloodMoonSaveData {
            sv_dat: self.sv_dat,
            mhp: self.mhp as u8,
            hp: hp as u8,
            money: self.money as u8,
            arrows: self.arrows as u8,
            bombs: self.bombs as u8,
            items: self.items,
            loc_room: (self.mx + self.my * 16) as u8,
            loc_tile: (x1 + y1 * 16) as u8,
            blood: self.blood as u8,
        }
    }

    /// `sv_dat[flag]` read, 1-based like the source. Matches
    /// `load_bin`/`save`'s exact bit-packing: flag `i*8+j` (`j=1..8`) is
    /// bit `8-j` counting from the LSB of byte `i` — i.e. within each
    /// byte, `j=1` (the flag with the smallest `j`) is the *most*
    /// significant bit, not the least (`to_bin(n,8)` builds its string
    /// MSB-first, and `sv_dat[i*8+j] = sub(bin,j,j)` reads it
    /// left-to-right).
    #[no_panic]
    pub fn sv_dat_get(&self, flag_1based: i32) -> bool {
        let idx = flag_1based - 1;
        let byte = (idx / 8) as usize;
        let bit = 7 - (idx % 8);
        self.sv_dat
            .get(byte)
            .is_some_and(|&bits| bits & (1 << bit) != 0)
    }

    #[no_panic]
    pub fn sv_dat_set(&mut self, flag_1based: i32, val: bool) {
        let idx = flag_1based - 1;
        let byte = (idx / 8) as usize;
        let bit = 7 - (idx % 8);
        let Some(bits) = self.sv_dat.get_mut(byte) else {
            return;
        };
        if val {
            *bits |= 1 << bit;
        } else {
            *bits &= !(1 << bit);
        }
    }

    /// `sv_loc()` (`blood_moon.p8:1511-1513`) — marks the current room
    /// as having its "collected" flag set (used by dungeon-name banners,
    /// pickups, and secrets alike to remember "already seen/taken").
    #[no_panic]
    pub fn sv_loc(&mut self) {
        let flag = self.mx + self.my * 16 + 1;
        self.sv_dat_set(flag, true);
    }
}

// ── Entity ───────────────────────────────────────────────────────────────

/// `this.typ`/`this.look` (`object(x,y)`, `blood_moon.p8:149-221`) — a
/// dynamic string in the source, used both as "what kind of thing is
/// this" and as the collision-matching key (`this.typ == t.look`).
/// Enumerated directly from every literal `.typ = "..."`/`typ == "..."`
/// in the source (grepped, not recalled from memory): `base` (the
/// default before a constructor sets a real one), `player`, `enemy`,
/// `shield` (an enemy in its parry/invulnerable stance), `sword`,
/// `bomb`, `arrow`, `fire` (candle flame), `flame` (the invincible
/// roaming fire enemy, `es_table[9]` — distinct from `fire`), `explos`
/// (bomb/TNT explosion), `damage` (the shared base for sword/arrow/fire
/// hit-detection objects, `dm(...)`), `anim` (transient visual effects,
/// `a_obj`), `jump` (the player mid-jump).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityTyp {
    Base,
    Player,
    Enemy,
    Shield,
    Sword,
    Bomb,
    Arrow,
    Fire,
    Flame,
    Explos,
    Damage,
    Anim,
    Jump,
}

/// Common fields every `object(x,y)` (`blood_moon.p8:149-173`) carries,
/// regardless of subtype. Subtype-specific extra data lives in
/// [`EntityKind`], mirroring this port's own established pattern
/// (PicoZelda's `Entity`/`EntityKind`, Balmung's `Mob`/`MobKind`) rather
/// than the source's per-instance Lua closures.
#[derive(Clone)]
pub struct Entity {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub typ: EntityTyp,
    /// `this.look` — `None` for the source's unmatchable sentinels
    /// (`"none"`/`"nil"`/`"aa"`, all three meaning "never collides",
    /// used interchangeably by different constructors).
    pub look: Option<EntityTyp>,
    pub state: i32,
    pub solid: bool,
    pub hp: i32,
    pub lv: i32,
    pub sp: i32,
    /// `this.pl` — draw-palette id passed to `set_pal` (not "player").
    pub pl: i32,
    /// `this.hsf` — hit-sound index (`sfx(this.hsf)` in `damage()`); a
    /// no-op read in this port (audio is a no-op stub throughout this
    /// codebase) but kept for 1:1 field fidelity.
    pub hsf: i32,
    pub hsp: f32,
    pub vsp: f32,
    /// `this.bpl` — the palette id actually applied at draw time
    /// (`set_pal(this.bpl)` in the base `draw`), refreshed from `this.pl`
    /// every `update()` (`this.bpl = this.pl`).
    pub bpl: i32,
    pub dir: i32,
    pub bspd: f32,
    pub a_time: i32,
    pub a_spd: i32,
    /// `this.s_time` — a per-state countdown/timer. Kept as `f32`
    /// because at least one use (`pickup`'s bob animation,
    /// `this.s_time += 0.01`) is fractional, not just an integer
    /// countdown like most other uses.
    pub s_time: f32,
    pub b_top: i32,
    pub b_bot: i32,
    pub b_lef: i32,
    pub b_rig: i32,
    /// `this.af` — animation-frame-class index into the verified
    /// `anim_lookup` table (`data::anim_lookup`).
    pub af: i32,
    pub kind: EntityKind,
}

impl Entity {
    /// `object(x,y)`'s field defaults (`blood_moon.p8:149-174`).
    #[no_panic]
    pub fn base(x: f32, y: f32, kind: EntityKind) -> Self {
        Self {
            x,
            y,
            z: 0.0,
            typ: EntityTyp::Base,
            look: None,
            state: 1,
            solid: true,
            hp: 0,
            lv: 0,
            sp: 0,
            pl: 0,
            hsf: 0,
            hsp: 0.0,
            vsp: 0.0,
            bpl: 0,
            dir: 0,
            bspd: 0.5,
            a_time: 0,
            a_spd: 15,
            s_time: 0.0,
            b_top: 0,
            b_bot: 7,
            b_lef: 0,
            b_rig: 7,
            af: 0,
            kind,
        }
    }
}

/// Which per-instance behavior/draw dispatch an [`Entity`] uses, plus
/// any subtype-specific extra fields the base struct doesn't carry.
/// Replaces the source's per-instance `s_table`/`c_table`/`draw` Lua
/// closures with a match-based dispatch (see `Phase 6`'s `update_entity`/
/// `draw_entity`).
#[derive(Clone)]
pub enum EntityKind {
    Player(PlayerData),
    /// `enemy(x,y,n)` (`blood_moon.p8:1090-1122`) — `n` (1-based type id)
    /// indexes the verified stat table (`data::enemy_stats`); `s_idx`
    /// caches its two `es_table` behavior indices (idle/move) so update
    /// dispatch doesn't need to re-peek every frame.
    Enemy {
        n: i32,
        s_idx: [i32; 2],
        ind: i32,
    },
    Boss1,
    Boss2 {
        sx: f32,
        sy: f32,
        jsp: f32,
        inv: i32,
    },
    Boss3,
    Boss4,
    Sword {
        /// `dm(...)`'s `ref` — index into the entity pool of the entity
        /// (usually the player) this hit-object belongs to.
        owner: usize,
    },
    /// `bomb(x,y,this)` (`blood_moon.p8:812-832`) — its custom `s_table`
    /// entirely replaces the shared `du_tab` (no `apply_move` call), so
    /// unlike other damage-objects it never moves after being placed;
    /// the explosion ring it spawns on expiry reads straight off
    /// `Entity.x`/`y` rather than needing its own copy.
    Bomb {
        owner: usize,
    },
    /// `projectile(...)` (arrow/fireball/candle-fire) and `dm(...)`'s
    /// other damage-object uses collapse to one variant — the source's
    /// own `dm(x,y,sp,fl,ref,pl,look)` base constructor is shared by all
    /// of them; what differs is only `typ`/`look`/velocity, already
    /// captured by `Entity`'s own fields.
    Projectile {
        owner: usize,
    },
    /// `a_obj(x,y,sp)` (`blood_moon.p8:901-913`) — transient visual
    /// effect (poof, explosion particle), 3-frame sprite cycle.
    /// `spawn_x`/`spawn_y` pin the source's own literal quirk: `o.draw`
    /// is a closure over `a_obj`'s `x,y` *parameters* (`spr(this.sp+
    /// this.s_time%3,x,y)`), not `this.x`/`this.y` — so if the entity's
    /// live position is later moved by something outside its own state
    /// machine (the only real case: `scroll(...)`'s per-entity `e.x+=
    /// oxs; e.y+=oys` sweep during a room-transition pan,
    /// `blood_moon.p8:729-732`), the sprite stays frozen at its original
    /// spawn spot on screen while everything else pans underneath it,
    /// for the rest of its ~10-frame life. `Entity.x`/`y` stay live (used
    /// for hitbox/tile checks, `e_bbox`/`des_tile` read `this.x`/`this.y`
    /// directly in the source), only the *draw* position is frozen.
    Anim {
        spawn_x: f32,
        spawn_y: f32,
    },
    Explosion {
        spawn_x: f32,
        spawn_y: f32,
    },
    Pickup {
        n: i32,
    },
    /// `int(x,y)` (`blood_moon.p8:1862-1881`) — invisible save-trigger.
    Interactable {
        saved: bool,
    },
    /// `sec(x,y,be,sec)` (`blood_moon.p8:1433-1452`) — a secret's gate
    /// object (door/enemies/switch/key-door/blood-lock). `be` (1-5)
    /// selects which `sec_tb` behavior; `sec` is the sub-id passed
    /// through to it (e.g. `door_trig[sec]`'s trigger-type index).
    /// `triggered` mirrors the source's own `this.be_f` — relying on
    /// Lua's "undefined field reads as `nil`" (`this.be_f != -1` is true
    /// until explicitly set to `-1`) as a run-once latch; ported as an
    /// explicit bool since Rust has no such implicit-nil fallback.
    Secret {
        be: i32,
        sec: i32,
        active: bool,
        triggered: bool,
    },
    /// `txt(xx,yy,sts)` (`blood_moon.p8:1338-1355`) — a persistent text
    /// popup. `a_t` (the typewriter-reveal cursor) is advanced in the
    /// source's own `draw`, *not* `update` (`o.update = function(this)
    /// end` is a literal no-op, overriding the entire base
    /// `object.update` dispatch, not just its `s_table`) — ported the
    /// same way: nothing here mutates on tick, only on draw (see
    /// `world::advance_text_reveal`, called from the draw path once
    /// rendering exists).
    Text {
        sts: &'static str,
        a_t: i32,
    },
}

/// Player-specific persistent state not already covered by `Entity`'s
/// common fields.
#[derive(Clone)]
pub struct PlayerData {
    pub safe_x: f32,
    pub safe_y: f32,
    /// `jsp` — vertical jump speed, only meaningful while `typ == Jump`.
    pub jsp: f32,
}

// ── Entity pool ──────────────────────────────────────────────────────────

/// `earr` (a dynamic Lua array) as a fixed-capacity pool — same pattern
/// as PicoZelda's `EntityPool` (generation counter included from the
/// start here, rather than added reactively after hitting the same
/// entity-pool-corruption bug class PicoZelda's own port took until
/// round 11 to find: a room-transition handler clearing/repopulating the
/// pool *during* an in-progress iteration over it). Sized generously:
/// `boss_2`'s fight alone spawns 11 simultaneous segments
/// (`blood_moon.p8:1317-1322`), on top of the player, sword, and any
/// projectiles/pickups/explosions already alive.
pub const MAX_ENTITIES: usize = 48;

pub struct EntityPool {
    pub(crate) slots: [Option<Entity>; MAX_ENTITIES],
    pub count: usize,
    pub generation: u32,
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

    #[no_panic]
    pub fn remove(&mut self, idx: usize) {
        if let Some(slot) = self.slots.get_mut(idx) {
            *slot = None;
            while self.count > 0 && self.slots.get(self.count - 1).is_none_or(Option::is_none) {
                self.count -= 1;
            }
        }
    }

    #[no_panic]
    pub fn get(&self, idx: usize) -> Option<&Entity> {
        self.slots.get(idx)?.as_ref()
    }

    #[no_panic]
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut Entity> {
        self.slots.get_mut(idx)?.as_mut()
    }

    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Entity)> {
        self.slots
            .iter()
            .take(self.count)
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|e| (i, e)))
    }

    #[no_panic]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut Entity)> {
        self.slots
            .iter_mut()
            .take(self.count)
            .enumerate()
            .filter_map(|(i, s)| s.as_mut().map(|e| (i, e)))
    }

    /// Reset — remove all entities.
    #[no_panic]
    pub fn clear(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.count = 0;
    }

    /// `dump()` (`blood_moon.p8:79-82`: `e = pl(); earr = {e}`) — remove
    /// all except entity 0 (the player).
    #[no_panic]
    pub fn dumploop(&mut self) {
        for slot in self.slots.iter_mut().skip(1) {
            *slot = None;
        }
        self.count = self.count.min(1);
        self.generation = self.generation.wrapping_add(1);
    }

    /// `sec_tb[2]`'s enemy-gate check (`blood_moon.p8:1396-1404`): true
    /// once no `enemy`/`shield`-typed entity remains alive.
    #[no_panic]
    pub fn no_enemies_or_shields(&self) -> bool {
        self.iter()
            .all(|(_, e)| !matches!(e.typ, EntityTyp::Enemy | EntityTyp::Shield))
    }
}

impl Default for EntityPool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_save_has_no_save() {
        assert!(!BloodMoonSaveData::empty().has_save());
    }

    #[test]
    fn new_game_has_save_and_starting_stats() {
        let s = BloodMoonSaveData::new_game();
        assert!(s.has_save());
        assert_eq!(s.mhp, 3);
        assert_eq!(s.hp, 3);
        assert_eq!(s.loc_room, 87);
    }

    #[test]
    fn sv_dat_bit_packing_matches_source_msb_first_layout() {
        let mut g = BloodMoonGame::new(BloodMoonSaveSlots::default());
        // Flag 1 (i=0,j=1) is the MSB (bit 7) of byte 0; flag 8 (i=0,j=8)
        // is the LSB (bit 0) of byte 0 — matching `to_bin(n,8)`'s
        // MSB-first string built by `load_bin`/read the same way by
        // `save`.
        g.sv_dat_set(1, true);
        assert_eq!(g.sv_dat[0], 0b1000_0000);
        g.sv_dat_set(8, true);
        assert_eq!(g.sv_dat[0], 0b1000_0001);
        assert!(g.sv_dat_get(1));
        assert!(g.sv_dat_get(8));
        assert!(!g.sv_dat_get(2));
        // Flag 9 (i=1,j=1) is the MSB of byte 1.
        g.sv_dat_set(9, true);
        assert_eq!(g.sv_dat[1], 0b1000_0000);
    }

    #[test]
    fn sv_dat_round_trips_through_save_data() {
        let mut g = BloodMoonGame::new(BloodMoonSaveSlots::default());
        g.mx = 3;
        g.my = 2;
        g.sv_loc(); // flag = 3+2*16+1 = 36
        assert!(g.sv_dat_get(36));
        let saved = g.to_save_data();
        let mut g2 = BloodMoonGame::new(BloodMoonSaveSlots::default());
        g2.load_save_fields(&saved);
        assert!(
            g2.sv_dat_get(36),
            "flag must survive a save/load round trip"
        );
    }
}
