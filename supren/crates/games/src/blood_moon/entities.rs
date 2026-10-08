/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Damage-object constructors (`blood_moon.p8`'s "damage object" section:
//! `dm`/`sword`/`projectile`/`a_obj`/`bomb`/`explosion`) — shared between
//! the player's items and enemy attacks.

use super::data;
use super::game::{BloodMoonGame, Entity, EntityKind, EntityTyp};
use super::player::{apply_col, apply_move, box_col, calc_off_e, damage, dist, is_sword};
use supren_no_panic::no_panic;

/// `dm(x,y,sp,fl,ref,pl,look)` (`blood_moon.p8:848-864`) — the shared
/// base every damage-object (sword/arrow/fireball/candle-fire) builds
/// on. `ref_dir`/`ref_lv`/`ref_s_time` are the fields the source reads
/// off `ref` (the owning entity) at construction time; `look` is the
/// `EntityTyp` this object damages on contact.
#[allow(clippy::too_many_arguments)] // matches the source's own `dm(x,y,sp,fl,ref,pl,look)` shape
#[no_panic]
fn dm(
    x: f32,
    y: f32,
    sp: i32,
    ref_dir: i32,
    ref_lv: i32,
    ref_s_time: f32,
    pl: i32,
    look: Option<EntityTyp>,
    owner: usize,
) -> Entity {
    let mut e = Entity::base(x, y, EntityKind::Projectile { owner });
    e.typ = EntityTyp::Damage;
    e.look = look;
    e.solid = false;
    e.sp = sp;
    e.dir = ref_dir;
    e.af = 3;
    e.pl = pl;
    e.lv = ref_lv;
    e.s_time = ref_s_time;
    e
}

/// `sword(x,y,sp,fl,ref,pl)` (`blood_moon.p8:866-877`) — `ref_s_time` is
/// `dm`'s own `o.s_time = ref.s_time` read, i.e. the *owner's* `s_time`
/// at construction time. The only real call site (`ch_tab[2]`,
/// `player.rs`) always calls `base_it_st(this)` immediately before
/// spawning the sword, which sets the player's own `s_time` to `10` —
/// so the sword inherits that as its lifetime. This must be threaded
/// through explicitly (unlike `bomb`'s own hardcoded `0.0`, which is
/// harmless because `bomb` immediately overwrites `s_time = 120` right
/// after — the source does the exact same override); a sword's `s_time`
/// is never touched again after construction, so getting this wrong
/// makes it expire on its very first `du_tab` update instead of
/// lasting the whole swing.
#[no_panic]
pub fn sword(
    x: f32,
    y: f32,
    sp: i32,
    ref_dir: i32,
    ref_lv: i32,
    ref_s_time: f32,
    owner: usize,
) -> Entity {
    let mut e = dm(
        x,
        y,
        sp,
        ref_dir,
        ref_lv,
        ref_s_time,
        14,
        Some(EntityTyp::Enemy),
        owner,
    );
    e.typ = EntityTyp::Sword;
    e.b_top = -1;
    e.b_bot = 8;
    e.b_lef = -1;
    e.b_rig = 8;
    e.state = 2;
    e.kind = EntityKind::Sword { owner };
    e
}

/// `projectile(x,y,sp,fl,ref,pl,look)` (`blood_moon.p8:879-887`) —
/// velocity comes from the verified direction LUT
/// (`data::projectile_velocity_x/y`), keyed by `ref_dir` (copied onto
/// the object by `dm`, so read back off the constructed entity's own
/// `dir`, matching the source's `mget(64+o.dir,1)` reading `o.dir`
/// *after* `dm` already set it).
#[allow(clippy::too_many_arguments)] // matches the source's own `projectile(x,y,sp,fl,ref,pl,look)` shape
#[no_panic]
pub fn projectile(
    x: f32,
    y: f32,
    sp: i32,
    ref_dir: i32,
    ref_lv: i32,
    ref_s_time: f32,
    pl: i32,
    look: Option<EntityTyp>,
    owner: usize,
) -> Entity {
    let mut e = dm(x, y, sp, ref_dir, ref_lv, ref_s_time, pl, look, owner);
    e.bspd = 1.2;
    e.s_time = 128.0;
    e.state = 2;
    e.hsp = data::projectile_velocity_x(e.dir) as f32;
    e.vsp = data::projectile_velocity_y(e.dir) as f32;
    e
}

/// `a_obj(x,y,sp)` (`blood_moon.p8:901-913`) — transient visual effect
/// (poof/explosion particle), no collision.
#[no_panic]
pub fn a_obj(x: f32, y: f32, sp: i32) -> Entity {
    let mut e = Entity::base(
        x,
        y,
        EntityKind::Anim {
            spawn_x: x,
            spawn_y: y,
        },
    );
    e.typ = EntityTyp::Anim;
    e.look = None;
    e.s_time = 10.0;
    e.sp = sp;
    e
}

/// `bomb(x,y,this)` (`blood_moon.p8:812-832`).
#[no_panic]
pub fn bomb(x: f32, y: f32, ref_dir: i32, owner: usize) -> Entity {
    let mut e = dm(x, y, 93, ref_dir, 0, 0.0, 0, Some(EntityTyp::Enemy), owner);
    e.dir = 0;
    e.typ = EntityTyp::Bomb;
    // `look = "asd"` — another unmatchable sentinel, same family as
    // "none"/"nil"/"aa" (no real `typ` is ever the literal string
    // "asd" either), so it maps to `None` the same way those do.
    e.look = None;
    e.s_time = 120.0;
    e.kind = EntityKind::Bomb { owner };
    e
}

/// `explosion(x,y)` (`blood_moon.p8:834-845`).
#[no_panic]
pub fn explosion(x: f32, y: f32) -> Entity {
    let mut e = a_obj(x, y, 164);
    e.typ = EntityTyp::Explos;
    e.look = Some(EntityTyp::Enemy);
    e.state = 1;
    e.kind = EntityKind::Explosion {
        spawn_x: x,
        spawn_y: y,
    };
    e
}

// ── Damage-object lifetime (`du_tab`/`a_table`/`des_tile`) ──────────────

/// `des_tile(this)`/`f_cor(this,4,d_funcs[1])`/`bbox(this)`/`check_int`
/// (`blood_moon.p8:265-277,804-811`) — a damage-object's 5 bbox sample
/// points (4 corners + center, `bbox`'s own literal shape, not a
/// generic "check every corner" helper) each independently checked
/// against tile flag 4 (destructible wall); every one that hits breaks
/// that tile to id 1 (no early-exit — `check_int` runs unconditionally
/// for all 5 points, matching the source's own unconditional loop).
#[no_panic]
fn des_tile(game: &mut BloodMoonGame, e: &Entity) {
    let (l, r) = (e.x + e.b_lef as f32, e.x + e.b_rig as f32);
    let (t, b) = (e.y + e.b_top as f32, e.y + e.b_bot as f32);
    let points = [(l, t), (r, t), (l, b), (r, b), (e.x, e.y)];
    for (px, py) in points {
        // `mget`/`fget` floor non-integer coordinates (real PICO-8
        // behavior) — a plain `as i32` truncation gives the wrong tile
        // for negative sub-pixel offsets (e.g. a sword's `b_lef=-1` near
        // a room's negative-x edge), same class of bug `apply_col` had.
        let (tx, ty) = (
            supren_math::floor(px / 8.0) as i32,
            supren_math::floor(py / 8.0) as i32,
        );
        if game.fget_at(tx, ty, 4) {
            game.mset(tx, ty, 1);
            game.pending_sfx = Some(5);
        }
    }
}

/// `du_tab[1]` (`blood_moon.p8:794-797`) — every non-bomb damage-object's
/// shared lifetime: expire once `s_time` runs out (checked *before* the
/// decrement, matching the source's own ordering), otherwise keep
/// drifting on its own velocity. Returns `true` if this call expired it.
#[no_panic]
fn du_tab_1(e: &mut Entity) -> bool {
    let expired = e.s_time < 1.0;
    e.s_time -= 1.0;
    apply_move(e, e.spd());
    expired
}

/// `du_tab[2]` (`blood_moon.p8:798-802`) — `sword`/`projectile` both
/// start (and, per the verified dump, always stay) in state 2, so this
/// is the one that actually runs for them. Also retracts a sword early
/// once its owner's swing animation has finished (`this.ref.state==1
/// and this.typ=="sword"`), and breaks destructible walls it touches.
#[no_panic]
fn du_tab_2(game: &mut BloodMoonGame, e: &mut Entity, owner: usize) -> bool {
    let mut expired = du_tab_1(e);
    if e.typ == EntityTyp::Sword
        && let Some(o) = game.entities.get(owner)
        && o.state == 1
    {
        expired = true;
    }
    des_tile(game, e);
    expired
}

/// `sword`/`projectile`/`fireball`/`candle`-fire's shared per-frame
/// update (`dm(...)`'s `o.s_table = du_tab`, dispatched by `this.state`
/// same as every other object). `idx` is the entity pool slot; returns
/// `false` once it should be removed.
#[no_panic]
pub fn update_damage(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return false;
    };
    let owner = match e.kind {
        EntityKind::Sword { owner } | EntityKind::Projectile { owner } => owner,
        _ => return true,
    };
    let expired = match e.state {
        1 => du_tab_1(&mut e),
        _ => du_tab_2(game, &mut e, owner),
    };
    let alive = !expired;
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    alive
}

/// `a_table[1]` (`blood_moon.p8:896-899`) — [`a_obj`]'s (and
/// [`explosion`]'s, via `explosion`'s own `s_table` calling it directly)
/// simple lifetime: count down, expire at 0.
#[no_panic]
fn a_table_1(e: &mut Entity) -> bool {
    e.s_time -= 1.0;
    e.s_time <= 0.0
}

/// `a_obj`'s own `s_table[1]` — just [`a_table_1`], no extra behavior.
#[no_panic]
pub fn update_anim(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return false;
    };
    let expired = a_table_1(&mut e);
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    !expired
}

/// `explosion`'s own `s_table[1]` (`blood_moon.p8:839-843`) —
/// [`a_table_1`]'s lifetime *plus* breaking destructible walls it
/// overlaps (an explosion is solid-adjacent-tile-breaking, unlike a
/// plain [`a_obj`] poof).
#[no_panic]
pub fn update_explosion(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return false;
    };
    let expired = a_table_1(&mut e);
    des_tile(game, &e);
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    !expired
}

/// `bomb(x,y,this).s_table[1]` (`blood_moon.p8:818-830`) — its own
/// custom, `du_tab`-replacing timer: on expiry, spawns 6 explosions in a
/// 3×3 grid around itself, skipping the *diagonal* cells (`i!=j`, i.e.
/// top-left/center/bottom-right — not "every cell but the center", a
/// detail easy to mis-derive from the shape alone rather than the
/// literal `i!=j` condition), plus one poof at its own position. The
/// bomb never moves (no `apply_move` in its source `s_table`), so the
/// closure's captured `x,y` upvalues equal `this.x,this.y` throughout —
/// safe to read straight off `e.x,e.y` here.
#[no_panic]
pub fn update_bomb(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return false;
    };
    e.s_time -= 1.0;
    let expired = e.s_time < 1.0;
    if expired {
        game.pending_sfx = Some(4);
        let (x, y) = (e.x, e.y);
        for i in 0..3i32 {
            for j in 0..3i32 {
                if i != j {
                    let _ = game.entities.add(explosion(
                        x - 8.0 + i as f32 * 8.0,
                        y - 8.0 + j as f32 * 8.0,
                    ));
                }
            }
        }
        let _ = game.entities.add(a_obj(x, y, 160));
    }
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    !expired
}

/// `player(x,y)` (`blood_moon.p8:570-589`) — note `object(x,y)`'s own
/// `hp = hp` field default reads the *global* `hp` (whatever
/// `load_bin`'s `hp = peek(24097+sl)` last set it to), not a fixed
/// value; this constructor has no such ambient global to read, so `hp`
/// stays `Entity::base`'s `0` default here. The one real call site
/// (`state::boot_active_slot`) sets it explicitly to `game.mhp`
/// immediately after (see that function's own doc comment for why that
/// equals the source's loaded `hp` for any real save). Any test that
/// constructs a player and then runs it through
/// `state::update_all_entities` must set a nonzero `hp` itself, or the
/// hp≤0 death check fires on the very first frame.
#[no_panic]
pub fn player(x: f32, y: f32) -> Entity {
    use super::game::PlayerData;
    let mut e = Entity::base(
        x,
        y,
        EntityKind::Player(PlayerData {
            safe_x: x,
            safe_y: y,
            jsp: 0.0,
        }),
    );
    e.typ = EntityTyp::Player;
    e.sp = 128;
    e.pl = 2;
    e.bspd = 1.0;
    e.b_top = 3;
    e.b_lef = 1;
    e.b_rig = 6;
    e.af = 0;
    e.hsf = 3;
    e
}

/// `enemy(x,y,n)` (`blood_moon.p8:1090-1122`) — `n` is the 1-based enemy
/// type id, `lv` is derived from the current dungeon's difficulty tile
/// (`mget(flr(mx/2),flr(my/2)+18)`, verified as part of `enemy_stats`'s
/// own address family... actually a *separate* `mget` call the source
/// makes inline, not part of the 16-byte stat block — kept as a
/// caller-supplied `dungeon_lv` parameter here rather than re-deriving
/// `mx`/`my` inside this constructor, since spawn-time room coordinates
/// belong to the caller ([`spawn`], Phase 8) not this constructor).
#[no_panic]
pub fn enemy(x: f32, y: f32, n: i32, dungeon_lv: i32) -> Entity {
    let stats = data::enemy_stats(n);
    let ind = 10240 + (n - 1) * 16;
    let lv = 1 + dungeon_lv;
    let mut e = Entity::base(
        x,
        y,
        EntityKind::Enemy {
            n,
            s_idx: stats.s_table_idx,
            ind,
        },
    );
    e.lv = lv;
    e.hp = stats.hp_mult * lv;
    e.typ = EntityTyp::Enemy;
    e.look = Some(EntityTyp::Player);
    e.sp = stats.sp;
    e.af = stats.af;
    e.bspd = stats.bspd_x2 as f32 / 2.0;
    e.solid = stats.solid;
    e.pl = lv;
    e
}

// ── Enemy AI (es_table) ──────────────────────────────────────────────────

/// `shield(this)` (`blood_moon.p8:933-940`) — an enemy facing the
/// player (in its current `dir`) becomes an invulnerable "shield"
/// instead of a damageable "enemy".
#[no_panic]
fn shield(game: &BloodMoonGame, e: &mut Entity) {
    let Some(p) = game.pl() else { return };
    let becomes_shield = (e.dir == 0 && p.x > e.x)
        || (e.dir == 1 && p.y > e.y)
        || (e.dir == 2 && p.x < e.x)
        || (e.dir == 3 && p.y < e.y);
    e.typ = if becomes_shield {
        EntityTyp::Shield
    } else {
        EntityTyp::Enemy
    };
}

/// `base_move(this)` (`blood_moon.p8:942-946`).
#[no_panic]
pub(super) fn base_move(game: &BloodMoonGame, e: &mut Entity) {
    e.s_time -= 1.0;
    if e.s_time <= 0.0 {
        e.state = 2;
    }
    apply_col(game, e, e.spd());
}

/// `r_rng(b,t)` (`blood_moon.p8:1086-1088`) — inclusive both ends.
#[no_panic]
pub(super) fn r_rng(game: &mut BloodMoonGame, b: i32, t: i32) -> i32 {
    game.rng.range_inclusive(b, t)
}

/// `face_fire(this)` (`blood_moon.p8:1843-1851`) — spawns a fireball
/// aimed at the player's current position. Also used by [`super::bosses`]
/// (boss_4's own two `face_fire` call sites are the exact same function
/// in the source, not a boss-specific variant).
#[no_panic]
pub(super) fn face_fire(game: &mut BloodMoonGame, e: &mut Entity) {
    let Some(p) = game.pl() else { return };
    let (px, py) = (p.x, p.y);
    let mut proj = projectile(e.x, e.y, 116, 0, e.lv, 0.0, 1, Some(EntityTyp::Player), 0);
    if px > e.x {
        proj.hsp = 1.0;
    }
    if px < e.x {
        proj.hsp = -1.0;
    }
    if py > e.y {
        proj.vsp = 1.0;
    }
    if py < e.y {
        proj.vsp = -1.0;
    }
    e.sp = 155;
    let _ = game.entities.add(proj);
}

/// `es_table`'s 13 real behaviors (`blood_moon.p8:948-1058`; indices
/// 14-16 are `nil` in the source — verified no real enemy type's stat
/// block ever references them — and 17 is `d_st()`, ported as
/// [`super::player::update_hitstun`] and dispatched separately in
/// [`update_enemy`], not through this function). `es_idx` is 1-based,
/// matching the source's own `es_table[n]` indexing.
#[no_panic]
fn es_update(game: &mut BloodMoonGame, e: &mut Entity, es_idx: i32, pj: i32) {
    match es_idx {
        1 => {
            e.typ = EntityTyp::Enemy;
            e.hsp = data::dir_offset_x(e.dir) as f32;
            e.vsp = data::dir_offset_y(e.dir) as f32;
            base_move(game, e);
        }
        2 => {
            e.typ = EntityTyp::Enemy;
            e.s_time -= 1.0;
            if e.s_time <= 0.0 {
                e.state = 1;
            }
        }
        3 => {
            es_update(game, e, 1, pj);
            if game.rng.float01() * 100.0 < 2.0 {
                e.state = 2;
                let (offx, offy) = calc_off_e(e.dir);
                let p = projectile(
                    e.x + offx,
                    e.y + offy,
                    pj,
                    0,
                    e.lv,
                    0.0,
                    2,
                    Some(EntityTyp::Player),
                    0,
                );
                let _ = game.entities.add(p);
            }
        }
        4 => {
            es_update(game, e, 1, pj);
            shield(game, e);
        }
        5 => {
            es_update(game, e, 2, pj);
            shield(game, e);
        }
        6 => {
            e.typ = EntityTyp::Enemy;
            if game.rng.float01() * 100.0 < 5.0 {
                e.hsp = r_rng(game, -1, 1) as f32;
                e.vsp = r_rng(game, -1, 1) as f32;
            }
            base_move(game, e);
        }
        7 => {
            e.x = 1000.0;
            e.y = 1000.0;
            es_update(game, e, 2, pj);
            e.sp = 0;
        }
        8 => {
            e.typ = EntityTyp::Enemy;
            e.dir = 0;
            if e.x == 1000.0 {
                // `while mget(this.x,this.y) != 7 do ... end` — the
                // source passes raw pixel coords straight to `mget`
                // (implicitly floored); this loop picks a random *tile*
                // coordinate directly, matching the r_rng(0,15)/(0,13)
                // bounds used once the loop condition is satisfied.
                loop {
                    let tx = r_rng(game, 0, 15);
                    let ty = r_rng(game, 0, 13);
                    if game.mget(tx, ty) == 7 {
                        e.x = (tx * 8) as f32;
                        e.y = (ty * 8) as f32;
                        break;
                    }
                }
                e.sp = 154;
            }
            if (e.s_time as i32) == 60 {
                face_fire(game, e);
            }
            e.s_time -= 1.0;
            if e.s_time <= 0.0 {
                e.state = 2;
            }
        }
        9 => {
            e.sp = [158, 159, 174, 175][game.rng.range_inclusive(0, 3) as usize];
            e.a_time = 0;
            e.s_time = 300.0;
            e.lv = 0;
            es_update(game, e, 6, pj);
            e.typ = EntityTyp::Flame;
        }
        10 => {
            e.typ = EntityTyp::Enemy;
            if let Some(p) = game.pl()
                && dist(e.x, e.y, p.x, p.y) < 25.0
            {
                e.state = 2;
            }
        }
        11 => {
            // `--wait for player in line` (`blood_moon.p8:1030-1033`) —
            // an empty function in the source itself (no enemy type's
            // stat block references index 11 either, per the verified
            // dump, but it's real source content, not a gap this port
            // invented).
        }
        12 => {
            e.typ = EntityTyp::Enemy;
            if let Some(p) = game.pl() {
                if e.x != p.x {
                    e.hsp = if e.x > p.x { -1.0 } else { 1.0 };
                } else {
                    e.vsp = if e.y > p.y { -1.0 } else { 1.0 };
                }
            }
            base_move(game, e);
        }
        13 => {
            e.typ = EntityTyp::Enemy;
            if let Some(p) = game.pl() {
                e.hsp = -p.hsp;
                e.vsp = -p.vsp;
            }
            super::player::set_d(e);
            apply_col(game, e, e.spd());
        }
        _ => {}
    }
}

/// `rnd_dir()` (`blood_moon.p8:1070-1072`).
#[no_panic]
fn rnd_dir(game: &mut BloodMoonGame) -> i32 {
    (game.rng.float01() * 4.0) as i32
}

/// `c_table` shared by every real `enemy(...)` (`blood_moon.p8:1113-
/// 1120`) — state-change entry actions, keyed by the *new* state
/// (1=idle/move, 2=wait, 3=hitstun via `d_ch`). `n` is the enemy type id
/// (1-based), used to re-read its verified timer-range fields
/// (`data::enemy_stats(n).timer_ranges`) rather than caching them.
#[no_panic]
fn enemy_ch(game: &mut BloodMoonGame, e: &mut Entity, n: i32, new_state: i32) {
    let timers = data::enemy_stats(n).timer_ranges;
    match new_state {
        1 => {
            e.s_time = r_rng(game, timers[0], timers[1]) as f32;
            e.dir = rnd_dir(game);
        }
        2 => {
            e.s_time = r_rng(game, timers[2], timers[3]) as f32;
        }
        3 => e.s_time = 60.0,
        _ => {}
    }
}

/// The base `object.update` (`blood_moon.p8:182-199`) specialized for
/// enemies — same shape as [`super::player::update_player`] (extract the
/// entity out of the pool, mutate the standalone copy, write it back),
/// see that function's own doc comment for why. `idx` is the entity
/// pool slot. Returns `false` if the entity should be removed (died,
/// `this.hp <= 0`); the caller ([`super::world`]/Phase 9) is
/// responsible for actually calling `df()`'s effect (`spawn_pickup` +
/// a poof, `blood_moon.p8:1107-1111`) before removing it.
#[no_panic]
pub fn update_enemy(game: &mut BloodMoonGame, idx: usize) -> bool {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return true;
    };
    let EntityKind::Enemy { n, s_idx, ind: _ } = e.kind else {
        return true;
    };
    let stats = data::enemy_stats(n);
    let starting_state = e.state;

    // `this.s_table = {es_table[s_idx[0]], es_table[s_idx[1]],
    // es_table[17]}` — `this.state` (always 1/2/3 for an enemy) selects
    // *which slot*, not an `es_table` index directly; only slots 1/2 map
    // through `s_idx`, slot 3 is always the shared hitstun handler
    // (`d_st()`, `es_table[17]`).
    match e.state {
        1 => es_update(game, &mut e, s_idx[0], stats.pj),
        2 => es_update(game, &mut e, s_idx[1], stats.pj),
        3 => enemy_hitstun(game, &mut e, s_idx[0], stats.pj),
        _ => {}
    }

    if e.state != 3 {
        let mut hit: Option<(f32, f32, i32)> = None;
        for (_, t) in game.entities.iter() {
            if t.look == Some(e.typ) && box_col(&e, t) {
                let (hx, hy, hlv) = if is_sword(t.typ) {
                    match game.pl() {
                        Some(p) => (p.x, p.y, p.lv),
                        None => (t.x, t.y, t.lv),
                    }
                } else {
                    (t.x, t.y, t.lv)
                };
                hit = Some((hx, hy, hlv));
                break;
            }
        }
        if let Some((hx, hy, hlv)) = hit {
            damage(&mut e, hx, hy, hlv);
            game.pending_sfx = Some(e.hsf.max(0) as u8);
        }
    }

    if e.state != starting_state {
        let new_state = e.state;
        enemy_ch(game, &mut e, n, new_state);
    }

    let alive = e.hp > 0;
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    alive
}

/// `d_st()` (`blood_moon.p8:377-392`) applied to an enemy — same shape
/// as [`super::player::d_st`] (forced knockback while `s_time > 45`,
/// then hand control back to the entity's own "state 1" behavior), but
/// "state 1" for an enemy is `es_table[s_idx_1]`, not the player's
/// movement, so this can't share that function directly.
#[no_panic]
fn enemy_hitstun(game: &mut BloodMoonGame, e: &mut Entity, s_idx_1: i32, pj: i32) {
    e.bpl = 4 + (e.s_time as i32).rem_euclid(2);
    if e.s_time > 45.0 {
        apply_col(game, e, 1.0);
        super::player::r_to_id(e);
    } else {
        es_update(game, e, s_idx_1, pj);
        super::player::r_to_id(e);
    }
    e.typ = EntityTyp::Shield;
}

// ── Pickups ──────────────────────────────────────────────────────────────

/// `pup`/`spawn_pickup(this)` (`blood_moon.p8:1462-1467`) — an enemy has
/// a 20% chance to drop one of these 5 pickup types on death (weighted:
/// `11` appears 3x, matching the source's literal `{11,11,11,13,14}`
/// table verbatim rather than "roughly the same odds").
const PUP: [i32; 5] = [11, 11, 11, 13, 14];

#[no_panic]
pub fn spawn_pickup(game: &mut BloodMoonGame, x: f32, y: f32) {
    if game.rng.float01() > 0.2 {
        return;
    }
    let n = PUP[game.rng.range_inclusive(0, PUP.len() as i32 - 1) as usize];
    let _ = game.entities.add(pickup(x, y, n));
}

/// `pickup(x,y,n)` (`blood_moon.p8:1468-1510`).
#[no_panic]
pub fn pickup(x: f32, y: f32, n: i32) -> Entity {
    let mut e = Entity::base(x, y, EntityKind::Pickup { n });
    e.sp = 80 + n;
    e
}

/// What touching a [`pickup`] should make the caller do — the source's
/// own `this.n` branches mix immediate stat mutation (done here) with
/// effects this function can't perform itself (`item_cut`'s blocking
/// fanfare wait, `outro()`'s win cutscene, `save_exit`'s deferred
/// autosave) — reported the same "defer, don't perform" way as
/// [`super::player::TileEffect`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PickupResult {
    /// `item_cut(this)` — every branch except the plain stat pickups
    /// (11/12/13/14) freezes the player for a fanfare
    /// (`GameState::ItemFanfare`, `state.rs`'s `item_fanfare_update`).
    pub item_fanfare: bool,
    /// `n==10` — `outro()`, the win cutscene, run once the fanfare above
    /// ends (`ItemFanfareResume::Outro`).
    pub win: bool,
    /// `n==15` (blood) — `flag_tab[2](pl())`, a door teleport run once
    /// the fanfare above ends (`ItemFanfareResume::DoorTeleportAndSave`),
    /// not immediately on collection (the manual's "blood clears a
    /// dark path" hint) — the caller must run the same door-teleport
    /// orchestration `flag_effect`'s `DoorTeleport` triggers.
    pub door_teleport: bool,
    /// `save_exit = true` — an autosave request, drained by
    /// `_update60`'s own `if save_exit then save(aty) end` (ported at
    /// the `BloodMoonLive`/Phase 9 level, alongside the interactable's
    /// own save trigger).
    pub request_save: bool,
}

/// `pickup(x,y,n).s_table[1]` (`blood_moon.p8:1472-1508`) — the
/// collision-triggered collect action. Returns `(alive, result)`:
/// `alive=false` once collected (source's own `del(earr,this)`), and the
/// bob animation (`z`/`s_time`) still runs every frame regardless of
/// collection this call, matching the source's own un-conditional
/// trailing two lines.
#[no_panic]
pub fn update_pickup(game: &mut BloodMoonGame, idx: usize) -> (bool, PickupResult) {
    let mut result = PickupResult::default();
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return (false, result);
    };
    let EntityKind::Pickup { n } = e.kind else {
        return (true, result);
    };
    let mut collected = false;
    if let Some(p) = game.pl()
        && box_col(&e, p)
    {
        collected = true;
        game.pending_sfx = Some(10);
        if n == 1 {
            game.mhp += 1;
            let mhp = game.mhp;
            if let Some(p) = game.pl_mut() {
                p.hp = mhp;
            }
            game.sv_loc();
            result.item_fanfare = true;
        } else if n == 10 {
            result.item_fanfare = true;
            result.win = true;
        } else if (2..11).contains(&n) {
            game.sv_loc();
            game.items[(n - 2) as usize] += 1;
            result.item_fanfare = true;
        } else if n < 11 {
            // n == 0 (or any other value outside 1..=10): not a valid
            // pickup id. `(n - 2) as usize` would otherwise wrap to a huge
            // index here — out-of-bounds write into `game.items`, panicking
            // under panic = "immediate-abort" and crashing the whole
            // device. Treat an invalid pickup as inert rather than fatal.
        } else {
            if n == 11
                && let Some(p) = game.pl_mut()
            {
                p.hp += 1;
            }
            if n == 13 {
                game.bombs += 1;
            }
            if n == 14 {
                game.arrows += 2;
            }
            if n == 12 {
                game.money += 1;
                game.sv_loc();
            }
            if n == 15 {
                result.item_fanfare = true;
                game.blood += 1;
                game.sv_loc();
                result.door_teleport = true;
                result.request_save = true;
                if let Some(p) = game.pl_mut() {
                    p.y -= 2.0;
                }
            }
        }
    }
    e.z = 2.0 + supren_math::sin(e.s_time) * 2.0;
    e.s_time += 0.01;
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    (!collected, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projectile_velocity_matches_direction() {
        let p = projectile(10.0, 10.0, 114, 0, 2, 0.0, 1, Some(EntityTyp::Enemy), 0);
        assert_eq!((p.hsp, p.vsp), (1.0, 0.0), "dir=0 (right) moves +x");
        let p = projectile(10.0, 10.0, 114, 2, 2, 0.0, 1, Some(EntityTyp::Enemy), 0);
        assert_eq!((p.hsp, p.vsp), (-1.0, 0.0), "dir=2 (left) moves -x");
    }

    #[test]
    fn sword_has_the_wide_hit_bbox() {
        let s = sword(10.0, 10.0, 112, 0, 2, 10.0, 0);
        assert_eq!((s.b_top, s.b_bot, s.b_lef, s.b_rig), (-1, 8, -1, 8));
        assert_eq!(s.typ, EntityTyp::Sword);
        assert_eq!(s.look, Some(EntityTyp::Enemy));
        assert_eq!(
            s.s_time, 10.0,
            "must inherit the owner's s_time, not start at 0"
        );
    }

    #[test]
    fn bomb_uses_an_unmatchable_look_sentinel() {
        let b = bomb(10.0, 10.0, 0, 0);
        assert_eq!(b.typ, EntityTyp::Bomb);
        assert_eq!(b.s_time, 120.0);
    }

    fn game_with_player(x: f32, y: f32) -> BloodMoonGame {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let _ = game.entities.add(player(x, y));
        game
    }

    #[test]
    fn update_damage_expires_a_projectile_when_its_timer_runs_out() {
        let mut game = game_with_player(0.0, 0.0);
        let idx = game
            .entities
            .add(projectile(
                50.0,
                50.0,
                114,
                0,
                2,
                0.0,
                1,
                Some(EntityTyp::Enemy),
                0,
            ))
            .unwrap();
        game.entities.get_mut(idx).unwrap().s_time = 0.0;
        assert!(!update_damage(&mut game, idx), "s_time<1 must expire it");
    }

    #[test]
    fn update_damage_moves_a_live_projectile_on_its_own_velocity() {
        let mut game = game_with_player(0.0, 0.0);
        let idx = game
            .entities
            .add(projectile(
                50.0,
                50.0,
                114,
                0,
                2,
                0.0,
                1,
                Some(EntityTyp::Enemy),
                0,
            ))
            .unwrap();
        let alive = update_damage(&mut game, idx);
        assert!(alive);
        // dir=0 -> hsp=1, bspd=1.2 -> x += 1.2.
        assert_eq!(game.entities.get(idx).unwrap().x, 51.2);
    }

    #[test]
    fn update_damage_retracts_a_sword_once_its_owner_returns_to_normal_state() {
        let mut game = game_with_player(50.0, 50.0);
        game.entities.get_mut(0).unwrap().state = 1; // owner (player) back to normal
        let idx = game
            .entities
            .add(sword(50.0, 50.0, 112, 0, 2, 10.0, 0))
            .unwrap();
        assert!(
            !update_damage(&mut game, idx),
            "owner in state 1 must retract the sword early"
        );
    }

    #[test]
    fn update_damage_keeps_a_sword_alive_while_its_owner_is_still_swinging() {
        let mut game = game_with_player(50.0, 50.0);
        game.entities.get_mut(0).unwrap().state = 2; // owner mid-swing
        let idx = game
            .entities
            .add(sword(50.0, 50.0, 112, 0, 2, 10.0, 0))
            .unwrap();
        game.entities.get_mut(idx).unwrap().s_time = 5.0;
        assert!(update_damage(&mut game, idx));
    }

    #[test]
    fn du_tab_breaks_a_destructible_wall_it_touches() {
        // Find a real destructible (flag 4) sprite id in the verified
        // cart's tile-flag table.
        let Some(destructible_id) = (0..256).find(|&id| data::fget(id, 4)) else {
            // No such tile exists in this cart -- nothing to pin.
            return;
        };
        let mut game = game_with_player(50.0, 50.0);
        game.entities.get_mut(0).unwrap().state = 2;
        let idx = game
            .entities
            .add(sword(50.0, 50.0, 112, 0, 2, 10.0, 0))
            .unwrap();
        game.entities.get_mut(idx).unwrap().s_time = 5.0;
        let (tx, ty) = (5, 5);
        game.mset(tx, ty, destructible_id);
        let e = game.entities.get_mut(idx).unwrap();
        e.x = (tx * 8) as f32 - e.b_lef as f32;
        e.y = (ty * 8) as f32 - e.b_top as f32;
        update_damage(&mut game, idx);
        assert_eq!(game.mget(tx, ty), 1, "destructible tile must break to id 1");
    }

    #[test]
    fn update_anim_expires_after_its_fixed_lifetime() {
        let mut game = game_with_player(0.0, 0.0);
        let idx = game.entities.add(a_obj(10.0, 10.0, 160)).unwrap();
        let mut alive = true;
        for _ in 0..10 {
            alive = update_anim(&mut game, idx);
        }
        assert!(!alive, "a_obj's s_time=10 must expire after 10 ticks");
    }

    #[test]
    fn update_explosion_expires_after_its_fixed_lifetime() {
        let mut game = game_with_player(0.0, 0.0);
        let idx = game.entities.add(explosion(10.0, 10.0)).unwrap();
        let mut alive = true;
        for _ in 0..10 {
            alive = update_explosion(&mut game, idx);
        }
        assert!(!alive);
    }

    #[test]
    fn update_bomb_expires_and_spawns_six_explosions_skipping_the_diagonal() {
        let mut game = game_with_player(0.0, 0.0);
        let idx = game.entities.add(bomb(50.0, 50.0, 0, 0)).unwrap();
        game.entities.get_mut(idx).unwrap().s_time = 1.0;
        let alive = update_bomb(&mut game, idx);
        assert!(!alive);
        let explosions: heapless::Vec<(f32, f32), 8> = game
            .entities
            .iter()
            .filter(|(_, e)| e.typ == EntityTyp::Explos)
            .map(|(_, e)| (e.x, e.y))
            .collect();
        assert_eq!(explosions.len(), 6, "3x3 grid minus the i==j diagonal");
        // The diagonal cells (i==j: top-left, center, bottom-right) must
        // be absent -- pinned explicitly since "skip the center" is the
        // more obvious (but wrong) reading of the source's `i!=j` guard.
        assert!(!explosions.contains(&(42.0, 42.0)), "top-left excluded");
        assert!(!explosions.contains(&(50.0, 50.0)), "center excluded");
        assert!(!explosions.contains(&(58.0, 58.0)), "bottom-right excluded");
        assert!(explosions.contains(&(50.0, 42.0)), "top-mid included");
        let poof_count = game
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Anim { .. }))
            .count();
        assert_eq!(poof_count, 1, "one poof at the bomb's own position");
    }

    #[test]
    fn enemy_constructor_matches_verified_stat_dump() {
        // Enemy type 1: sp=136, hp_mult=2, af=0, bspd_x2=1, solid=true
        // (BLOODMOON_PORT_PLAN.md's verified dump).
        let e = enemy(10.0, 10.0, 1, 0);
        assert_eq!(e.sp, 136);
        assert_eq!(e.lv, 1);
        assert_eq!(e.hp, 2);
        assert_eq!(e.af, 0);
        assert_eq!(e.bspd, 0.5);
        assert!(e.solid);
        assert_eq!(e.look, Some(EntityTyp::Player));
    }

    #[test]
    fn update_enemy_state1_moves_using_the_direction_lut() {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let idx = game.entities.add(enemy(50.0, 50.0, 1, 0)).unwrap();
        // Default `dir` is 0 (right) -> dir_offset gives (1,0).
        let alive = update_enemy(&mut game, idx);
        assert!(alive);
        let e = game.entities.get(idx).unwrap();
        assert_eq!(e.typ, EntityTyp::Enemy);
        // hsp=dir_offset_x(0)=1, spd=bspd=0.5 (bspd_x2=1 per the
        // verified dump) -> x += 1*0.5.
        assert_eq!(e.x, 50.5);
    }

    /// Regression guard for a reported playtesting bug ("the slug enemies
    /// only run left/right, never up/down"): `c_table[1]`
    /// (`blood_moon.p8:1113-1116`) re-randomizes `this.dir` via
    /// `rnd_dir()` every time an enemy re-enters state 1 (wander), and
    /// `es_table[1]` (`blood_moon.p8:950-955`) drives `hsp`/`vsp` off
    /// that `dir` via the verified `dir_offset_x`/`dir_offset_y` LUTs —
    /// so over many wander/wait cycles a plain-wander enemy (type 1,
    /// `s_idx=[1,2]`) must visit all 4 directions and move on both axes,
    /// not just left/right. Investigated end-to-end (dir LUT, `rnd_dir`'s
    /// RNG distribution, `apply_col`'s axis-separated collision) and
    /// found no bug — this pins the correct behavior so a future
    /// regression here is caught immediately instead of only being
    /// noticed by ear during playtesting.
    #[test]
    fn enemy_wander_behavior_visits_all_four_directions_over_time() {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let idx = game.entities.add(enemy(50.0, 50.0, 1, 0)).unwrap();
        let mut dirs_seen: [bool; 4] = [false; 4];
        let (mut min_y, mut max_y) = (50.0f32, 50.0f32);
        for _ in 0..3000 {
            update_enemy(&mut game, idx);
            let e = game.entities.get(idx).unwrap();
            dirs_seen[e.dir.rem_euclid(4) as usize] = true;
            min_y = min_y.min(e.y);
            max_y = max_y.max(e.y);
        }
        assert_eq!(
            dirs_seen,
            [true, true, true, true],
            "wander AI never visited all 4 directions: {dirs_seen:?}"
        );
        assert!(
            max_y - min_y > 8.0,
            "wander AI never made meaningful vertical progress: y in [{min_y},{max_y}]"
        );
    }

    #[test]
    fn update_enemy_dies_when_hp_drops_to_zero() {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let idx = game.entities.add(enemy(50.0, 50.0, 1, 0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 0;
        let alive = update_enemy(&mut game, idx);
        assert!(!alive, "hp<=0 must report dead");
    }

    #[test]
    fn update_enemy_wait_state_transitions_back_to_move_after_timer() {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let idx = game.entities.add(enemy(50.0, 50.0, 1, 0)).unwrap();
        game.entities.get_mut(idx).unwrap().state = 2;
        game.entities.get_mut(idx).unwrap().s_time = 1.0;
        update_enemy(&mut game, idx); // s_time 1 -> 0, state flips to 1
        let e = game.entities.get(idx).unwrap();
        assert_eq!(e.state, 1);
    }

    fn game_with_player_for_pickup(x: f32, y: f32) -> BloodMoonGame {
        let mut game = BloodMoonGame::new(crate::blood_moon::game::BloodMoonSaveSlots::default());
        let _ = game.entities.add(player(x, y));
        game
    }

    #[test]
    fn pickup_sword_item_increments_the_right_slot_and_fanfares() {
        // n=3 -> item[n-2]=item[1] (0-based), matching item[2] 1-based.
        let mut game = game_with_player_for_pickup(50.0, 50.0);
        let idx = game.entities.add(pickup(50.0, 50.0, 3)).unwrap();
        let (alive, result) = update_pickup(&mut game, idx);
        assert!(!alive, "collected -> removed");
        assert!(result.item_fanfare);
        assert_eq!(game.items[1], 1);
    }

    #[test]
    fn pickup_heart_container_increases_max_hp_and_heals() {
        let mut game = game_with_player_for_pickup(50.0, 50.0);
        game.mhp = 3;
        let idx = game.entities.add(pickup(50.0, 50.0, 1)).unwrap();
        let (alive, result) = update_pickup(&mut game, idx);
        assert!(!alive);
        assert!(result.item_fanfare);
        assert_eq!(game.mhp, 4);
        assert_eq!(game.pl().unwrap().hp, 4);
    }

    #[test]
    fn pickup_plain_stat_items_do_not_fanfare() {
        let mut game = game_with_player_for_pickup(50.0, 50.0);
        game.bombs = 0;
        let idx = game.entities.add(pickup(50.0, 50.0, 13)).unwrap();
        let (alive, result) = update_pickup(&mut game, idx);
        assert!(!alive);
        assert!(!result.item_fanfare, "plain stat refills don't fanfare");
        assert_eq!(game.bombs, 1);
    }

    #[test]
    fn pickup_blood_triggers_door_teleport_and_save() {
        let mut game = game_with_player_for_pickup(50.0, 50.0);
        let idx = game.entities.add(pickup(50.0, 50.0, 15)).unwrap();
        let (_, result) = update_pickup(&mut game, idx);
        assert!(result.door_teleport);
        assert!(result.request_save);
        assert_eq!(game.blood, 1);
    }

    #[test]
    fn pickup_win_trigger_reports_win() {
        let mut game = game_with_player_for_pickup(50.0, 50.0);
        let idx = game.entities.add(pickup(50.0, 50.0, 10)).unwrap();
        let (_, result) = update_pickup(&mut game, idx);
        assert!(result.win);
        assert!(result.item_fanfare);
    }

    #[test]
    fn pickup_not_touched_stays_alive_and_bobs() {
        let mut game = game_with_player_for_pickup(0.0, 0.0);
        let idx = game.entities.add(pickup(80.0, 80.0, 13)).unwrap();
        let (alive, result) = update_pickup(&mut game, idx);
        assert!(alive, "far from the player -- not collected");
        assert_eq!(result, PickupResult::default());
        assert_eq!(game.entities.get(idx).unwrap().s_time, 0.01);
    }
}
