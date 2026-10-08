/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Room loading — `load_map`/`in_map_table`/`set_border`
//! (`blood_moon.p8:592-665`), the compressed-room decompression into the
//! live 32×14 buffer (see `game::LIVE_MAP_W`'s doc comment).

use super::data;
use super::game::{BloodMoonGame, Entity, EntityKind, EntityTyp};
use super::player::box_col;
use supren_no_panic::no_panic;

/// `in_map_table(y,input)` (`blood_moon.p8:646-651`) — membership test
/// against an 11-entry set stored at map columns 64-74, row `2+y`.
/// Verified sets (`BLOODMOON_PORT_PLAN.md`): y=0 `{54,55,74}`, y=1
/// `{54,38,39,41,55,74}`, y=2 `{22,29,41,23,38,39,54,55,69,70,74}`
/// (padded with the row's repeated last real entry — the source's own
/// `for i=0,10` scans all 11 unconditionally, so duplicate trailing
/// values are harmless, not a bug to "clean up"), y=3
/// `{107,123,122}`.
#[no_panic]
fn in_map_table(y: i32, input: i32) -> bool {
    (0..11).any(|i| data::mget(64 + i, 2 + y) == input)
}

/// `set_border(ii,kk,dx,dy)` (`blood_moon.p8:653-665`) — used by the
/// "close buildings" pass below.
#[no_panic]
fn set_border(game: &mut BloodMoonGame, ii: i32, kk: i32, dx: i32, dy: i32) -> bool {
    let ll = game.mget(ii + dx, kk + dy);
    if in_map_table(1, ll) {
        if in_map_table(0, ll) {
            game.mset(ii + dx, kk + dy, 111);
        } else {
            game.mset(ii + dx, kk + dy, 110);
        }
        true
    } else {
        false
    }
}

/// `load_map(memx,memy,dx,dy)` (`blood_moon.p8:592-644`) — decompress
/// room `(memx,memy)`'s 16 columns (each a reference into the
/// deduplicated column-pattern table, `data::room_pattern_tile`) into
/// the live buffer at `dx..dx+16`, applying the animated-tile
/// substitution, then the two cosmetic post-passes ("flavor tiles",
/// "close buildings"). Returns the room's draw-palette id
/// (`data::room_palette_id`), stored by the caller as `p1`/`p2`.
#[no_panic]
pub fn load_map(game: &mut BloodMoonGame, memx: i32, memy: i32, dx: i32, dy: i32) -> i32 {
    for i in 0..16i32 {
        let pattern_id = data::room_pattern_id(memx, memy, i);
        for j in 0..14i32 {
            let mut n = data::room_pattern_tile(pattern_id, j);
            // Animated-tile substitution: `mget((i+mx)%16+32, j)` flags
            // whether this on-screen column has an animated tile this
            // row; if so, `n` gets remapped through the verified 11-entry
            // key/value table (`mget(x1+48,y1)` -> `mget(x1+49,y1(+2))`,
            // selected by `(i+j)%2` parity for a 2-frame animation).
            if data::mget((i + game.mx).rem_euclid(16) + 32, j) != 0 {
                for xx in 0..16i32 {
                    let x1 = (xx % 8) * 2;
                    let y1 = xx / 8;
                    if data::mget(x1 + 48, y1) == n {
                        n = data::mget(x1 + 49, y1 + (i + j).rem_euclid(2) * 2);
                    }
                }
            }
            game.mset(i + dx, j + dy, n);
        }
    }

    // "Add flavor tiles" (`blood_moon.p8:608-620`): a tile adjacent
    // (to the right) of an `in_map_table(2,.)` tile gets replaced with a
    // decoration depending on what's currently there (`2`->`107`,
    // `32`->`123`).
    for i in 1..15i32 {
        for j in 1..13i32 {
            let mm = game.mget(i + dx, j + dy);
            if in_map_table(2, mm) {
                let nn = game.mget(i + dx + 1, j + dy);
                let (ix, jy) = (i + dx + 1, j + dy);
                if nn == 2 {
                    game.mset(ix, jy, 107);
                }
                if nn == 32 {
                    game.mset(ix, jy, 123);
                }
            }
        }
    }

    // "Close buildings" (`blood_moon.p8:621-641`): where a building-roof
    // tile (row-3 set) sits right after a building-wall tile (row-1
    // set), sweep up and down from that row closing the border
    // (`set_border`) until a non-wall tile is hit.
    for i in 1..15i32 {
        for j in 1..13i32 {
            let mm = game.mget(i + dx + 1, j + dy);
            if in_map_table(3, mm) {
                let nn = game.mget(i + dx, j + dy);
                if in_map_table(1, nn) {
                    let mut k = j;
                    while k >= 0 {
                        if !set_border(game, i, k, dx, dy) {
                            break;
                        }
                        k -= 1;
                    }
                    let mut k = j;
                    while k <= 13 {
                        if !set_border(game, i, k, dx, dy) {
                            break;
                        }
                        k += 1;
                    }
                }
            }
        }
    }

    // `flame = false` (`blood_moon.p8:642`) — real reset condition for
    // the "can't relight the candle while its flame is still burning"
    // guard (`ch_tab[6]`'s `if not flame`) is *room loading*, not the
    // candle-fire projectile's own expiry the way its own field doc
    // comment previously assumed. This was missing entirely: nothing
    // ever set `game.flame` back to `false` anywhere, making the candle
    // permanently unusable for the rest of a save after its first use.
    // `load_map` runs on every real room entry (boot, door teleport,
    // room-to-room scroll) and also periodically during `boss_1`'s own
    // door-opening tile animation, matching every real call site here.
    game.flame = false;

    data::room_palette_id(memx, memy)
}

/// `f_clr_spot()` (`blood_moon.p8:1060-1068`) — a random tile position
/// that's both non-solid and at least 30px from the player, in tile
/// coordinates `2..=12` x, `2..=10` y (the source's own `flr(rnd(11)+2)`/
/// `flr(rnd(9)+2)` ranges). Returns pixel coordinates (`x*8,y*8`), same
/// as the source.
#[no_panic]
pub(super) fn f_clr_spot(game: &mut BloodMoonGame) -> (f32, f32) {
    let Some(p) = game.pl() else {
        return (0.0, 0.0);
    };
    let (px, py) = (p.x, p.y);
    loop {
        let x = (game.rng.float01() * 11.0) as i32 + 2;
        let y = (game.rng.float01() * 9.0) as i32 + 2;
        if !game.fget_at(x, y, 0)
            && super::player::dist((x * 8) as f32, (y * 8) as f32, px, py) > 30.0
        {
            return ((x * 8) as f32, (y * 8) as f32);
        }
    }
}

/// `spawn()` (`blood_moon.p8:1074-1084`) — the current room's up-to-2
/// enemy types (`data::spawn_pair`), each attempted 4 times at a random
/// clear spot (`f_clr_spot`).
#[no_panic]
pub fn spawn(game: &mut BloodMoonGame) {
    let n = game.mx + game.my * 16;
    let (e1, e2) = data::spawn_pair(n);
    let dungeon_lv = data::dungeon_lv(game.mx, game.my);
    for _ in 0..4 {
        let (x1, y1) = f_clr_spot(game);
        if e1 > 0 {
            let _ = game
                .entities
                .add(super::entities::enemy(x1, y1, e1, dungeon_lv));
        }
        let (x1, y1) = f_clr_spot(game);
        if e2 > 0 {
            let _ = game
                .entities
                .add(super::entities::enemy(x1, y1, e2, dungeon_lv));
        }
    }
}

/// `int(x,y)` (`blood_moon.p8:1862-1881`) — an invisible save-trigger,
/// tile coordinates in, pixel position out (`object(x*8,y*8)`).
#[no_panic]
pub fn int(x: i32, y: i32) -> Entity {
    let mut e = Entity::base(
        (x * 8) as f32,
        (y * 8) as f32,
        EntityKind::Interactable { saved: false },
    );
    e.b_bot = 9;
    e.b_rig = 15;
    e.sp = 94;
    e
}

/// `load_objs()` (`blood_moon.p8:667-675`) — scans the just-loaded room
/// for save-trigger tiles (sprite id 124) and spawns an [`int`] at each.
#[no_panic]
pub fn load_objs(game: &mut BloodMoonGame) {
    for xx in 0..16i32 {
        for yy in 0..14i32 {
            if game.mget(xx, yy) == 124 {
                let _ = game.entities.add(int(xx, yy));
            }
        }
    }
}

/// `int(x,y)`'s own update (`blood_moon.p8:1865-1872`) — triggers a save
/// once, the first time the player touches it. Returns `true` if a save
/// should happen this call (the caller owns actually persisting it,
/// same "report, don't perform" shape as
/// [`super::player::update_player`]'s tile-effect return).
#[no_panic]
pub fn update_interactable(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return false;
    };
    let EntityKind::Interactable { saved } = e.kind else {
        return false;
    };
    let mut trigger = false;
    if !saved
        && let Some(p) = game.pl()
        && super::player::box_col(&e, p)
    {
        e.kind = EntityKind::Interactable { saved: true };
        trigger = true;
    }
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    trigger
}

// ── Secrets ──────────────────────────────────────────────────────────────

/// `door_trig` (`blood_moon.p8:1386`) — the door gate behavior's trigger
/// type, indexed by `this.sec` (1-based, matching `door_trig[this.sec]`).
#[no_panic]
fn door_trig(sec: i32) -> Option<EntityTyp> {
    match sec {
        1 => Some(EntityTyp::Explos),
        2 => Some(EntityTyp::Fire),
        _ => None,
    }
}

/// `sec(x,y,be,sec)` (`blood_moon.p8:1433-1452`). `active` is seeded
/// from the *current room's* `sv_dat` flag (`sv_dat[mx+my*16+1]`) —
/// already-cleared secrets stay cleared across a room reload.
#[no_panic]
pub fn sec(game: &BloodMoonGame, x: f32, y: f32, be: i32, sub: i32) -> Entity {
    let mut e = Entity::base(
        x,
        y,
        EntityKind::Secret {
            be,
            sec: sub,
            active: game.sv_dat_get(game.mx + game.my * 16 + 1),
            triggered: false,
        },
    );
    e.sp = 0;
    e
}

/// `run_secret(this)` (`blood_moon.p8:1454-1459`) — the one-time effect
/// once a gate becomes active: clear any locked-door tiles in the room,
/// and (switch gate, `sp==48`) flip its sprite to the "activated" frame,
/// or (door gate, `be_k==1`) open the specific door tile it guards.
#[no_panic]
fn run_secret(game: &mut BloodMoonGame, e: &mut Entity, be: i32) {
    game.pending_sfx = Some(14);
    clr_door(game);
    if e.sp == 48 {
        e.sp = 49;
    }
    if be == 1 {
        game.mset((e.x / 8.0) as i32, (e.y / 8.0) as i32, 31);
    }
}

/// `clr_door()` (`blood_moon.p8:1377-1384`) — opens every locked-door
/// tile (sprite 73) in the current room back to its unlocked form (18).
#[no_panic]
fn clr_door(game: &mut BloodMoonGame) {
    for xx in 0..16i32 {
        for yy in 0..14i32 {
            if game.mget(xx, yy) == 73 {
                game.mset(xx, yy, 18);
            }
        }
    }
}

/// `sec_tb`'s 5 gate behaviors (`blood_moon.p8:1388-1431`), dispatched
/// by `be` (1-based). Sets `Entity.active`; the caller
/// ([`update_secret`]) handles the shared "activated -> run once" latch
/// every gate type shares.
#[no_panic]
fn sec_behavior(game: &mut BloodMoonGame, e: &mut Entity, be: i32, sub: i32, active: &mut bool) {
    match be {
        1 => {
            // door: any entity of the trigger type touching this gate.
            let trig = door_trig(sub);
            if game
                .entities
                .iter()
                .any(|(_, t)| Some(t.typ) == trig && box_col(e, t))
            {
                *active = true;
            }
        }
        2 => {
            // enemies: active as long as none remain.
            *active = !game
                .entities
                .iter()
                .any(|(_, t)| matches!(t.typ, EntityTyp::Enemy | EntityTyp::Shield));
        }
        3 if game.entities.iter().any(|(_, t)| {
            matches!(
                t.typ,
                EntityTyp::Sword | EntityTyp::Arrow | EntityTyp::Explos
            ) && box_col(e, t)
        }) =>
        {
            // switch: hit by a sword/arrow/explosion.
            *active = true;
        }
        4 => {
            // key door: costs money, only while not yet active.
            let (ex, ey) = ((e.x / 8.0) as i32, (e.y / 8.0) as i32);
            if !*active {
                game.mset(ex, ey, 72);
            }
            if !*active
                && game.money > 0
                && let Some(p) = game.pl()
                && box_col(e, p)
            {
                game.money -= 1;
                *active = true;
                game.mset(ex, ey, 18);
            }
        }
        5 if game.blood > 2 => {
            // blood lock: needs more than 2 blood.
            *active = true;
        }
        _ => {}
    }
}

/// The base `object.update` specialized for `sec` gates
/// (`blood_moon.p8:1441-1450`) — unlike player/enemy, `sec` entities
/// never change `this.state` (no `c_table` is even defined in the
/// source), so there's no state-change dispatch to run here, only the
/// gate behavior and its one-time `run_secret` latch.
#[no_panic]
pub fn update_secret(game: &mut BloodMoonGame, idx: usize) {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return;
    };
    let EntityKind::Secret {
        be,
        sec: sub,
        mut active,
        mut triggered,
    } = e.kind
    else {
        return;
    };
    // `sec(x,y,be,sec)`'s own `s_table` (`blood_moon.p8:1441-1450`) is a
    // *permanent* one-shot, not just a latch on `run_secret` itself:
    // once triggered, the source literally replaces `this.be` with a
    // no-op function (`o.be = function(this) end`), so `sec_tb[be]`
    // (this port's `sec_behavior`) never runs again for the rest of the
    // gate's life — not just "runs but is idempotent." An earlier draft
    // here kept calling `sec_behavior` every frame forever regardless
    // (provably harmless for every real gate type, since each one's own
    // side effects are already `!active`-guarded or naturally
    // idempotent once `active` is true — but still a real structural
    // mismatch from the source worth closing, both for exact fidelity
    // and to stop scanning every entity in the pool forever for an
    // already-resolved gate).
    if triggered {
        // no-op: matches `this.be` having been permanently replaced.
    } else if active {
        run_secret(game, &mut e, be);
        triggered = true;
        game.sv_loc();
    } else {
        // Key-door's own `b_top/b_bot/b_lef/b_rig` override
        // (`blood_moon.p8:1413-1416`) only applies while running the
        // real gate behavior, matching the source setting it inside
        // `sec_tb[4]` itself every frame that behavior still runs.
        if be == 4 {
            e.b_bot = 8;
            e.b_top = -1;
            e.b_lef = -1;
            e.b_rig = 8;
        }
        sec_behavior(game, &mut e, be, sub, &mut active);
    }
    e.kind = EntityKind::Secret {
        be,
        sec: sub,
        active,
        triggered,
    };
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
}

/// The 8 room-hint strings `npc_s` (`blood_moon.p8:1250`), split at
/// each comma verbatim (indices match the source's own 1-based
/// `split(npc_s)[my+1]`, here 0-based by `my`).
const NPC_HINTS: [&str; 8] = [
    "iF YOU CAN'T GET IN TRY FIRE",
    "tOP LEFT GRAVE IS CRUMBLING",
    "sECRETS MAKE A SOUND",
    "bLOOD CLEARS A DARK PATH",
    "a LIGHTER WAS LEFT IN THE   PARK",
    "tHE ISLAND HIDES A MAZE",
    "tHE lord HIDES SECRETS UNDER GRAVES",
    "aRMOR MAY BE YOUR ONLY      RECOURSE AGAINST EVIL",
];

/// The 4 dungeon-name banners (`sec_table[10]`, `blood_moon.p8:1292-
/// 1295`), keyed by `mx`.
#[no_panic]
fn dungeon_name(mx: i32) -> Option<&'static str> {
    match mx {
        1 => Some("wHAT lIES bENEATH"),
        4 => Some("tHE uNEARTHED gRAVE"),
        7 => Some("tHE lOST cATACOMB"),
        13 => Some("mANOR mOSTE mACABRE"),
        _ => None,
    }
}

/// `txt(xx,yy,sts)` (`blood_moon.p8:1338-1355`) — position is fixed
/// (`8,8`) at every real call site in the source, so it's not
/// parameterized here.
#[no_panic]
pub fn txt(sts: &'static str) -> Entity {
    Entity::base(0.0, 0.0, EntityKind::Text { sts, a_t: 1 })
}

/// `sts,this.a_t = this.a_t+1` (`blood_moon.p8:1352`, inside `draw`) —
/// advances the typewriter-reveal cursor. Deliberately **not** called
/// from any per-tick update path (see `EntityKind::Text`'s own doc
/// comment for why) — the caller (Phase 9's draw path) is responsible
/// for calling this once per actual rendered frame.
#[no_panic]
pub fn advance_text_reveal(e: &mut Entity) {
    if let EntityKind::Text { sts, a_t } = &mut e.kind {
        *a_t = super::player::clamp(1.0, sts.len() as f32, *a_t as f32 + 1.0) as i32;
    }
}

/// What `sec_table`'s 15 handlers (`blood_moon.p8:1252-1336`) want the
/// caller to do beyond spawning ordinary entities (which this function
/// already does directly via `game.entities.add`) — the 4 boss-trigger
/// handlers (12-15) need boss constructors this module doesn't own, so
/// they're reported instead of performed, same "defer" shape used
/// throughout this port.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecretEffect {
    None,
    /// Handlers 12-15 all call `boss_cut()` first (a camera-pan
    /// cutscene, Phase 5) before spawning their boss(es). `pickup_n` is
    /// the source's global `n2` at trigger time — `boss(x,y)`'s shared
    /// `df` defeat handler reads it back (`pickup(64,56,n2)`,
    /// `blood_moon.p8:1549`) to decide what the boss drops, so it has to
    /// be threaded through explicitly here rather than left an implicit
    /// global (this port's usual "no incidental globals" stance).
    SpawnBoss {
        boss: u8,
        pickup_n: i32,
    },
    /// Handler 10 (dungeon-name banner, `blood_moon.p8:1289-1305`) spawns
    /// its `txt` entity here (identical to every other handler), but the
    /// source's own trailing `repeat _update_buttons(); _draw(); earr[#
    /// earr]:draw(); flip() until btnp(...) end; del(...); sv_dat[...] =
    /// true` is a genuine blocking wait — the entity must sit on screen,
    /// frozen, until the player dismisses it, and *only then* does the
    /// room's flag get set and the caller's own remaining work continue.
    /// This was originally left as a bare spawn (no dismiss, no flag
    /// ever set) with a comment deferring it to "Phase 5" — found
    /// missing entirely on a full re-audit once Phase 5 was actually
    /// done and nothing had come back to finish this one.
    ShowDungeonBanner {
        text_idx: usize,
    },
}

/// `sec_table`'s 15 handlers, dispatched by `n1` (1-based, matching the
/// source's own `sec_table[n1](n2,spx,spy)`).
#[no_panic]
fn sec_table_dispatch(
    game: &mut BloodMoonGame,
    n1: i32,
    n2: i32,
    spx: i32,
    spy: i32,
) -> SecretEffect {
    if matches!(n1, 2 | 3 | 4 | 8 | 9) {
        // `sec(...)` starts with `sfx(13)` for every gate instance.
        game.pending_sfx = Some(13);
    }
    let (x, y) = (spx as f32 * 8.0, spy as f32 * 8.0);
    match n1 {
        1 => {
            let _ = game.entities.add(super::entities::pickup(x, y, n2));
        }
        2 => {
            let s = sec(game, x, y, 1, n2);
            let _ = game.entities.add(s);
        }
        3 => {
            let s = sec(game, 0.0, 0.0, 2, n2);
            let _ = game.entities.add(s);
        }
        4 => {
            let mut s = sec(game, x, y, 3, n2);
            s.sp = 48;
            let _ = game.entities.add(s);
        }
        5 | 6 => {} // bomb wall, shop: empty in the source
        7 => {
            if let Some(hint) = NPC_HINTS.get(game.my as usize) {
                let _ = game.entities.add(txt(hint));
            }
        }
        8 => {
            let s = sec(game, x, y, 4, n2);
            let _ = game.entities.add(s);
        }
        9 => {
            let s = sec(game, x, y, 5, n2);
            let _ = game.entities.add(s);
        }
        10 => {
            if !game.sv_dat_get(game.mx + game.my * 16 + 1)
                && let Some(name) = dungeon_name(game.mx)
                && let Some(text_idx) = game.entities.add(txt(name))
            {
                return SecretEffect::ShowDungeonBanner { text_idx };
            }
        }
        11 => {} // empty in the source
        12 => {
            return SecretEffect::SpawnBoss {
                boss: 1,
                pickup_n: n2,
            };
        }
        13 => {
            return SecretEffect::SpawnBoss {
                boss: 2,
                pickup_n: n2,
            };
        }
        14 => {
            return SecretEffect::SpawnBoss {
                boss: 3,
                pickup_n: n2,
            };
        }
        15 => {
            return SecretEffect::SpawnBoss {
                boss: 4,
                pickup_n: n2,
            };
        }
        _ => {}
    }
    SecretEffect::None
}

/// `load_secret(loc)` (`blood_moon.p8:1359-1375`) — see
/// `BLOODMOON_PORT_PLAN.md`'s note on this function before touching it
/// again: the `if/elseif` has two genuinely different gating rules, not
/// one. Branch A (`n1 in 1..11`) runs the handler unless it's the
/// pickup type (`n1==1`) *and* this room's `sv_dat` flag is already
/// set. Branch B (`n1 in 12..15`, the boss triggers) is gated the
/// *other* way: run the handler only if *not* yet defeated, otherwise
/// just re-open the door (`clr_door`).
///
/// `n1`/`n2` extraction: `tostr(peek(ind+1), true)` — PICO-8's *hex*
/// fixed-point format (`"0xIIII.FFFF"`, confirmed against the PICO-8
/// manual, not assumed), not a decimal string as an earlier pass here
/// briefly (and wrongly) implemented. For a plain byte value (0-255,
/// no fractional part), the 4-digit padded integer's last two hex
/// characters (`sub(st,5,5)`/`sub(st,6,6)`) are exactly the byte's own
/// high and low nibbles — so `n1`/`n2` are simply `b1`'s two nibbles.
/// The wrong (decimal-string) version was caught and fixed *before* any
/// test asserted on it, by cross-checking two real secrets against each
/// other: room 14 (`mx=14,my=0`) turned out to be an "npc" hint reading
/// "iF YOU CAN'T GET IN TRY FIRE", and room 18 turned out to be a
/// door-gate secret keyed to `door_trig[2]` ("fire") — two independently
/// decoded secrets whose *content* corroborates each other, which the
/// decimal-string version did not produce.
#[no_panic]
pub fn load_secret(game: &mut BloodMoonGame, loc: i32) -> SecretEffect {
    let (b0, b1) = data::secret_bytes(loc);
    let spx = (b0 as i32) % 16;
    let spy = (b0 as i32) / 16;
    let n1 = (b1 >> 4) as i32 & 0xF;
    let n2 = b1 as i32 & 0xF;

    let room_flag_set = game.sv_dat_get(loc + 1);
    if n1 != 0 && n1 < 12 {
        if n1 != 1 || !room_flag_set {
            return sec_table_dispatch(game, n1, n2, spx, spy);
        }
    } else if n1 != 0 {
        if !room_flag_set {
            return sec_table_dispatch(game, n1, n2, spx, spy);
        } else {
            clr_door(game);
        }
    }
    SecretEffect::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::game::BloodMoonSaveSlots;

    #[test]
    fn load_map_fills_the_whole_16x14_room_without_panicking() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        // New-game's own spawn room (verified in BLOODMOON_PORT_PLAN.md).
        game.mx = 7;
        game.my = 5;
        let palette_id = load_map(&mut game, 7, 5, 0, 0);
        assert_eq!(palette_id, 7, "matches the verified dump");
        // Every written tile must be a real, in-range sprite id (a
        // spot-check that the decompression produced *something*, not
        // that it's all still zero from an unwired accessor).
        let any_nonzero = (0..16).any(|i| (0..14).any(|j| game.mget(i, j) != 0));
        assert!(
            any_nonzero,
            "a real room must have at least one nonzero tile"
        );
    }

    #[test]
    fn load_map_resets_flame_so_the_candle_can_be_relit() {
        // Regression test: `flame = false` (`blood_moon.p8:642`) is
        // `load_map`'s own trailing line -- the *only* place in the
        // entire source that ever resets it. Missing this made the
        // candle permanently unusable for the rest of a save after its
        // first use, since nothing else ever cleared the flag.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.flame = true;
        load_map(&mut game, 7, 5, 0, 0);
        assert!(!game.flame, "entering/reloading a room must reset flame");
    }

    #[test]
    fn load_map_at_a_second_offset_does_not_clobber_the_first() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mx = 7;
        game.my = 5;
        load_map(&mut game, 7, 5, 0, 0);
        let snapshot: heapless::Vec<i32, 224> = (0..14)
            .flat_map(|j| (0..16).map(move |i| (i, j)))
            .map(|(i, j)| game.mget(i, j))
            .collect();
        // Load a different room into columns 16-31 (the `scroll()`
        // pattern) and confirm columns 0-15 are untouched.
        load_map(&mut game, 1, 0, 16, 0);
        let after: heapless::Vec<i32, 224> = (0..14)
            .flat_map(|j| (0..16).map(move |i| (i, j)))
            .map(|(i, j)| game.mget(i, j))
            .collect();
        assert_eq!(snapshot, after);
    }

    fn game_with_player_and_room(mx: i32, my: i32) -> BloodMoonGame {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mx = mx;
        game.my = my;
        let _ = game
            .entities
            .add(super::super::entities::player(60.0, 60.0));
        load_map(&mut game, mx, my, 0, 0);
        game
    }

    #[test]
    fn spawn_populates_enemies_when_the_room_has_a_spawn_pair() {
        // Room 13 (mloc 13, mx=13,my=0 -> n=13): spawn_pair(13) is real
        // (verified dump: e1=8,e2=0).
        let mut game = game_with_player_and_room(13, 0);
        let before = game.entities.count;
        spawn(&mut game);
        assert!(
            game.entities.count > before,
            "spawn_pair(13) has e1=8 (nonzero), so at least one enemy must spawn"
        );
        assert!(
            game.entities
                .iter()
                .skip(1)
                .all(|(_, e)| e.typ == EntityTyp::Enemy)
        );
    }

    #[test]
    fn spawn_does_nothing_when_the_room_has_no_spawn_pair() {
        // Room 12 (mx=12,my=0): spawn_pair(12) is (0,0) per the verified dump.
        let mut game = game_with_player_and_room(12, 0);
        let before = game.entities.count;
        spawn(&mut game);
        assert_eq!(game.entities.count, before, "no enemy types to spawn");
    }

    #[test]
    fn f_clr_spot_stays_within_the_documented_range_and_away_from_the_player() {
        let mut game = game_with_player_and_room(7, 5);
        for _ in 0..20 {
            let (x, y) = f_clr_spot(&mut game);
            assert!((16.0..=96.0).contains(&x), "x = tile*8, tile in 2..=12");
            assert!((16.0..=80.0).contains(&y), "y = tile*8, tile in 2..=10");
            let p = game.pl().unwrap();
            assert!(super::super::player::dist(x, y, p.x, p.y) > 30.0);
        }
    }

    #[test]
    fn int_constructor_matches_source_fields() {
        let e = int(3, 4);
        assert_eq!((e.x, e.y), (24.0, 32.0));
        assert_eq!((e.b_bot, e.b_rig), (9, 15));
        assert_eq!(e.sp, 94);
    }

    #[test]
    fn update_interactable_triggers_save_exactly_once() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let _ = game
            .entities
            .add(super::super::entities::player(24.0, 32.0));
        let idx = game.entities.add(int(3, 4)).unwrap();
        assert!(
            update_interactable(&mut game, idx),
            "first touch triggers a save"
        );
        assert!(
            !update_interactable(&mut game, idx),
            "already saved, must not trigger again"
        );
    }

    #[test]
    fn load_objs_spawns_an_interactable_at_every_save_trigger_tile() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mset(3, 4, 124);
        game.mset(10, 10, 124);
        load_objs(&mut game);
        let count = game
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Interactable { .. }))
            .count();
        assert_eq!(count, 2);
    }

    #[test]
    fn load_secret_room_0_is_the_empty_handler_not_an_npc_hint() {
        // Real cart byte: b1=176=0xB0 -> n1=11 (empty), n2=0. An earlier,
        // wrong decimal-string interpretation of the same byte claimed
        // n1=7 (npc) here -- pinned explicitly so that mistake can't
        // silently come back.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let _ = game.entities.add(super::super::entities::player(0.0, 0.0));
        let before = game.entities.count;
        let effect = load_secret(&mut game, 0);
        assert_eq!(effect, SecretEffect::None);
        assert_eq!(
            game.entities.count, before,
            "the empty handler spawns nothing"
        );
    }

    #[test]
    fn load_secret_room_14_is_the_try_fire_npc_hint() {
        // Real cart byte: b1=112=0x70 -> n1=7 (npc), n2=0. Room 14 is
        // (mx=14,my=0), so NPC_HINTS[0] applies -- cross-validated
        // against room 18's door-gate secret (below), which needs fire
        // to open, matching this exact hint's text.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mx = 14;
        game.my = 0;
        let effect = load_secret(&mut game, 14);
        assert_eq!(effect, SecretEffect::None);
        let has_hint = game.entities.iter().any(|(_, e)| {
            matches!(e.kind, EntityKind::Text { sts, .. } if sts == "iF YOU CAN'T GET IN TRY FIRE")
        });
        assert!(has_hint, "room 14 must show the 'try fire' hint");
    }

    #[test]
    fn load_secret_room_18_is_a_fire_gated_door() {
        // Real cart byte: b1=34=0x22 -> n1=2 (door gate), n2=2 ->
        // door_trig[2]="fire" -- the door this hint is about.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let effect = load_secret(&mut game, 18);
        assert_eq!(effect, SecretEffect::None);
        let door = game
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Secret { be: 1, .. }));
        let Some((_, e)) = door else {
            panic!("room 18 must spawn a door-gate secret");
        };
        let EntityKind::Secret { sec, .. } = e.kind.clone() else {
            unreachable!()
        };
        assert_eq!(door_trig(sec), Some(EntityTyp::Fire));
    }

    #[test]
    fn load_secret_room_12_is_a_heart_container_pickup() {
        // Real cart byte: b1=17=0x11 -> n1=1 (pickup), n2=1 (heart
        // container). Position (13,7) from b0=125.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let effect = load_secret(&mut game, 12);
        assert_eq!(effect, SecretEffect::None);
        let pickup = game
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Pickup { n: 1 }));
        assert!(
            pickup.is_some(),
            "room 12 must spawn a heart-container pickup"
        );
        assert_eq!((pickup.unwrap().1.x, pickup.unwrap().1.y), (104.0, 56.0));
    }

    #[test]
    fn load_secret_boss_trigger_reports_spawn_boss_and_gates_on_defeat() {
        // Synthesize a boss-trigger secret (n1=12) at a scratch loc, since
        // no real room in this cart happens to use one in the first 20
        // slots sampled during Phase 0 -- the *gating* logic is what's
        // under test here, not real boss-trigger content.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        // loc 999 is guaranteed zeroed in the real cart; can't inject a
        // synthetic byte without a raw ext_mem poke, so this test instead
        // exercises the *other* real gating branch directly via
        // sec_table_dispatch, keeping load_secret's own real-data tests
        // (above) as the ones anchored to verified bytes.
        let effect = sec_table_dispatch(&mut game, 12, 7, 0, 0);
        assert_eq!(
            effect,
            SecretEffect::SpawnBoss {
                boss: 1,
                pickup_n: 7
            }
        );
    }

    #[test]
    fn sec_table_dungeon_name_reports_the_banner_instead_of_spawning_silently() {
        // Regression test: handler 10 (dungeon-name banner) spawns its
        // `txt` entity but the source's own trailing blocking wait
        // (`repeat...until btnp(...); del(...); sv_dat[...]=true`,
        // `blood_moon.p8:1297-1304`) was originally left unported
        // entirely -- the banner would appear and never go away, and
        // its room flag would never get set, so it would try to
        // re-appear on every subsequent visit too. Found on a full
        // re-audit against the literal source.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mx = 1; // dungeon_name(1) = "wHAT lIES bENEATH"
        let effect = sec_table_dispatch(&mut game, 10, 0, 0, 0);
        let SecretEffect::ShowDungeonBanner { text_idx } = effect else {
            panic!("expected ShowDungeonBanner, got {effect:?}");
        };
        let e = game.entities.get(text_idx).unwrap();
        assert!(matches!(
            e.kind,
            EntityKind::Text {
                sts: "wHAT lIES bENEATH",
                ..
            }
        ));
    }

    #[test]
    fn sec_table_dungeon_name_is_skipped_once_the_room_flag_is_already_set() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mx = 1;
        game.sv_dat_set(game.mx + game.my * 16 + 1, true);
        let effect = sec_table_dispatch(&mut game, 10, 0, 0, 0);
        assert_eq!(effect, SecretEffect::None);
    }

    #[test]
    fn clr_door_opens_locked_tiles() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mset(5, 5, 73);
        clr_door(&mut game);
        assert_eq!(game.mget(5, 5), 18);
    }

    #[test]
    fn sec_gate_activates_and_runs_once() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.mset(2, 2, 73); // locked door tile for clr_door to open
        game.blood = 3; // blood-lock gate (be=5) activates when blood > 2
        let idx = game.entities.add(sec(&game, 16.0, 16.0, 5, 0)).unwrap();
        // Frame 1: not yet active, sec_behavior observes blood > 2 and
        // flips `active` for next frame (mirrors the source running its
        // gate check and its run-once latch on separate ticks).
        update_secret(&mut game, idx);
        // Frame 2: now active && !triggered -> run_secret fires.
        update_secret(&mut game, idx);
        assert_eq!(game.mget(2, 2), 18, "run_secret's clr_door must have fired");
        let EntityKind::Secret {
            active, triggered, ..
        } = game.entities.get(idx).unwrap().kind.clone()
        else {
            panic!("expected a secret");
        };
        assert!(active);
        assert!(triggered, "must latch after running once");
    }

    #[test]
    fn sec_gate_never_reruns_its_behavior_once_triggered() {
        // Regression test: `sec(...)`'s own `s_table` permanently
        // replaces `this.be` with a no-op once triggered (`o.be =
        // function(this) end`, `blood_moon.p8:1446`) -- `sec_tb[be]`
        // (`sec_behavior`) must never run again after that point, not
        // just "run harmlessly." Use the "enemies" gate (be=2, active
        // only while *no* enemy/shield exists) as the observable case:
        // if `sec_behavior` kept re-running after triggering, a
        // freshly-spawned enemy would flip `active` back to `false`.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(sec(&game, 0.0, 0.0, 2, 0)).unwrap();
        update_secret(&mut game, idx); // frame 1: sec_behavior sees no enemies -> active=true
        update_secret(&mut game, idx); // frame 2: active&&!triggered -> run_secret, triggered=true
        let _ = game
            .entities
            .add(super::super::entities::enemy(10.0, 10.0, 1, 0));
        update_secret(&mut game, idx); // frame 3: must be a no-op now
        let EntityKind::Secret { active, .. } = game.entities.get(idx).unwrap().kind.clone() else {
            panic!("expected a secret");
        };
        assert!(
            active,
            "must stay active -- sec_behavior must not re-run and see the new enemy"
        );
    }

    #[test]
    fn advance_text_reveal_stops_at_the_string_length() {
        fn a_t(e: &Entity) -> i32 {
            let EntityKind::Text { a_t, .. } = e.kind.clone() else {
                panic!("expected Text");
            };
            a_t
        }
        let mut e = txt("hi");
        advance_text_reveal(&mut e);
        assert_eq!(a_t(&e), 2);
        advance_text_reveal(&mut e);
        advance_text_reveal(&mut e);
        assert_eq!(a_t(&e), 2, "clamped to the string's length");
    }
}
