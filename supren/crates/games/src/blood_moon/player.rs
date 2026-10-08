/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared physics/collision helpers (`blood_moon.p8`'s "base object"
//! section, `apply_move`/`apply_col`/`box_col`/`damage`/etc.) — used by
//! the player *and* every enemy/boss, not player-specific despite the
//! module name (mirrors the source's own file layout: these live
//! directly above the player section, immediately after `object()`).

use super::data;
use super::game::{BloodMoonGame, Entity, EntityTyp};
use supren_no_panic::no_panic;

/// `clamp(l,r,i)` (`blood_moon.p8:260-264`).
#[no_panic]
pub fn clamp(l: f32, r: f32, i: f32) -> f32 {
    if i < l {
        l
    } else if i > r {
        r
    } else {
        i
    }
}

/// `anim(this)` (`blood_moon.p8:279-282`).
#[no_panic]
pub fn anim(e: &mut Entity) {
    e.a_time += 1;
    if e.a_time > e.a_spd {
        e.a_time = 0;
    }
}

/// `oxt`/`oyt`/`calc_off_e(this)` (`blood_moon.p8:284-288`) — the 8px
/// facing-direction offset (where an item spawns "in front of" this
/// entity), keyed the same way as the verified direction LUTs
/// (0=right,1=down,2=left,3=up).
#[no_panic]
pub fn calc_off_e(dir: i32) -> (f32, f32) {
    const OXT: [f32; 4] = [8.0, 0.0, -8.0, 0.0];
    const OYT: [f32; 4] = [0.0, 8.0, 0.0, -8.0];
    let i = (dir.rem_euclid(4)) as usize;
    (OXT[i], OYT[i])
}

/// `apply_move(this)` (`blood_moon.p8:226-229`).
#[no_panic]
pub fn apply_move(e: &mut Entity, spd: f32) {
    e.x += e.hsp * spd;
    e.y += e.vsp * spd;
}

/// `apply_col(this)` (`blood_moon.p8:230-259`) — axis-separated tile
/// collision (resolve X, then Y, independently, each zeroing the
/// corresponding speed on a solid-tile hit), then clamp to the room's
/// usable bounds. `spd` is the caller's already-computed `this.spd`
/// (`this.bspd` refreshed once per `update()`, per the base
/// `object.update`, not recomputed here).
#[no_panic]
pub fn apply_col(game: &BloodMoonGame, e: &mut Entity, spd: f32) {
    if e.hsp != 0.0 || e.vsp != 0.0 {
        anim(e);
    } else {
        e.a_time = 0;
    }
    if !e.solid {
        apply_move(e, spd);
    } else {
        // `mget`/`fget`'s coordinate args floor non-integer values (real
        // PICO-8 behavior, confirmed against the manual/community docs —
        // not a rounding or truncation), so every pixel-to-tile
        // conversion here uses `supren_math::floor`, not a plain `as i32`
        // truncation. Near a room's negative-coordinate edges (`x`/`y`
        // clamped no tighter than `-5`, so a moving entity's *pre*-
        // collision-check position can still be several pixels further
        // negative than that) the two disagree: e.g. a raw offset of
        // `-2.5` floors to tile `-1` (correctly out of bounds → no
        // tile), but truncates to `0` (incorrectly reads column/row 0's
        // *real* tile) — a real, reachable discrepancy this had before,
        // not just a theoretical one.
        let bb = if e.hsp < 0.0 { e.b_lef } else { e.b_rig };
        let side = supren_math::floor((e.x + bb as f32 + e.hsp * spd) / 8.0) as i32;
        if game.fget_at(
            side,
            supren_math::floor((e.y + e.b_bot as f32) / 8.0) as i32,
            0,
        ) || game.fget_at(
            side,
            supren_math::floor((e.y + e.b_top as f32) / 8.0) as i32,
            0,
        ) {
            e.hsp = 0.0;
        }
        e.x += e.hsp * spd;

        let bb = if e.vsp < 0.0 { e.b_top } else { e.b_bot };
        let side = supren_math::floor((e.y + bb as f32 + e.vsp * spd) / 8.0) as i32;
        if game.fget_at(
            supren_math::floor((e.x + e.b_lef as f32) / 8.0) as i32,
            side,
            0,
        ) || game.fget_at(
            supren_math::floor((e.x + e.b_rig as f32) / 8.0) as i32,
            side,
            0,
        ) {
            e.vsp = 0.0;
        }
        e.y += e.vsp * spd;
    }
    e.x = clamp(-5.0, 125.0, e.x);
    e.y = clamp(-5.0, 109.0, e.y);
}

/// `move(this)` (`blood_moon.p8:549-569`) — reads raw dpad state into
/// `hsp`/`vsp` and flags a room-edge crossing via `mx2`/`my2`. Matches
/// the source's own button bit layout (0=left,1=right,2=up,3=down).
#[no_panic]
pub fn move_from_input(game: &mut BloodMoonGame, e: &mut Entity, btn_held: u8) {
    e.hsp = 0.0;
    e.vsp = 0.0;
    if btn_held & (1 << 1) != 0 {
        e.hsp += 1.0;
    }
    if btn_held & (1 << 0) != 0 {
        e.hsp -= 1.0;
    }
    if btn_held & (1 << 3) != 0 {
        e.vsp += 1.0;
    }
    if btn_held & (1 << 2) != 0 {
        e.vsp -= 1.0;
    }
    if e.x > 124.0 {
        game.mx2 += 1;
    }
    if e.x < -4.0 {
        game.mx2 -= 1;
    }
    if e.y > 108.0 {
        game.my2 += 1;
    }
    if e.y < -4.0 {
        game.my2 -= 1;
    }
}

/// `set_d(this)` (`blood_moon.p8:533-548`).
#[no_panic]
pub fn set_d(e: &mut Entity) {
    if e.hsp != 0.0 {
        e.dir = if e.hsp > 0.0 { 0 } else { 2 };
    }
    if e.vsp != 0.0 {
        e.dir = if e.vsp > 0.0 { 1 } else { 3 };
    }
}

/// `e_bbox(obj)` (`blood_moon.p8:889-894`) — `(left, right, top, bottom)`.
#[no_panic]
pub fn e_bbox(e: &Entity) -> (f32, f32, f32, f32) {
    (
        e.x + e.b_lef as f32,
        e.x + e.b_rig as f32,
        e.y + e.b_top as f32,
        e.y + e.b_bot as f32,
    )
}

/// `box_col(this,hit)` (`blood_moon.p8:915-919`).
#[no_panic]
pub fn box_col(a: &Entity, b: &Entity) -> bool {
    let (al, ar, at, ab) = e_bbox(a);
    let (bl, br, bt, bb) = e_bbox(b);
    !(al > br || ar < bl || at > bb || ab < bt)
}

/// `damage(this,hit)` (`blood_moon.p8:921-930`) — knock `this` away from
/// `hit`, enter hitstun (`state = 3`), and apply `hit.lv`-scaled damage
/// clamped to 1..6. `hit_lv` is the attacker's `lv` (sword hits pass the
/// *player's* `lv`, not the sword prop's own — `if hit.typ=="sword" then
/// hit = pl() end` in the source; the caller is expected to have already
/// resolved that substitution, since it needs pool access this free
/// function doesn't have).
#[no_panic]
pub fn damage(this: &mut Entity, hit_x: f32, hit_y: f32, hit_lv: i32) {
    if this.x > hit_x {
        this.hsp = 1.0;
    }
    if this.x < hit_x {
        this.hsp = -1.0;
    }
    if this.y > hit_y {
        this.vsp = 1.0;
    }
    if this.y < hit_y {
        this.vsp = -1.0;
    }
    this.state = 3;
    this.hp -= clamp(1.0, 6.0, (hit_lv * 2 - (this.lv + 1)) as f32) as i32;
}

/// `dist(x1,y1,x2,y2)` (`blood_moon.p8:290-294`).
#[no_panic]
pub fn dist(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    supren_math::sqrt((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1))
}

/// `EntityTyp` values that can be damage sources — used by callers
/// resolving `damage()`'s sword→player substitution.
#[no_panic]
pub fn is_sword(typ: EntityTyp) -> bool {
    typ == EntityTyp::Sword
}

/// `st_tile(this)` (`blood_moon.p8:223-225`) — the tile the entity is
/// currently standing on. The source passes `this.x/8+0.5` straight to
/// `mget` with no explicit `flr()`; PICO-8's `mget` floors its
/// coordinates internally, so this ports that flooring explicitly
/// (same convention already established for PicoZelda's `spcheck`).
#[no_panic]
pub fn st_tile(game: &BloodMoonGame, e: &Entity) -> i32 {
    let tx = supren_math::floor(e.x / 8.0 + 0.5) as i32;
    let ty = supren_math::floor(e.y / 8.0 + 0.5) as i32;
    game.mget(tx, ty)
}

/// What `ch_act`'s tile-flag reaction (`flag_tab`, `blood_moon.p8:334-
/// 369`) wants the caller to do — the door-teleport/hazard branches need
/// entity-pool + room-load orchestration (`dump`/`spawn`/`load_secret`/
/// `transition_out`/`transition_in`) this pure function can't perform
/// itself, so it reports *what* happened instead (same "defer the
/// actual transition" shape as PicoZelda's `Wipe`/`WipeAction`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TileEffect {
    None,
    /// Flag bit 1 (door): `flag_tab[2]`, teleport to
    /// `data::door_destination(mx+my*16)`.
    DoorTeleport,
    /// Flag bit 2 (hazard): `flag_tab[3]` — damage, return to the last
    /// safe position, enter hitstun. Ignored while `typ == Jump`
    /// (`if (this.typ == "jump") return`).
    Hazard,
}

/// `flag_tab`'s tile-flag reaction dispatch, ported as a pure query
/// instead of the source's direct-mutation closures — flags 5-7 (index
/// 6-8 in the 1-based `flag_tab`) have **no** corresponding entry in the
/// source's 5-element table at all; verified (`BLOODMOON_PORT_PLAN.md`)
/// that no tile in the real cart ever sets those bits, so this is
/// confirmed dead code in the source, not a gap — ported as a safe
/// no-op rather than a panic regardless, since Rust doesn't get to rely
/// on "this line never runs" the way Lua's nil-table-index crash would
/// only matter if it were ever actually reached.
#[no_panic]
pub fn flag_effect(m: i32) -> TileEffect {
    if data::fget(m, 1) {
        return TileEffect::DoorTeleport;
    }
    if data::fget(m, 2) {
        return TileEffect::Hazard;
    }
    TileEffect::None
}

/// `ch_act(this)` (`blood_moon.p8:517-526`)'s item-select half — the
/// tile-flag half is [`flag_effect`]. Returns the new player state if a
/// button press should change it. `item`/`i_ch` are the source's global
/// inventory state (`item[]`, 1-based in Lua — indexed here 0-based, so
/// `item[i]` in a doc comment means `item[i-1]` in this slice).
#[no_panic]
pub fn ch_act_item_select(
    is_jump: bool,
    btnp_x: bool,
    btnp_o: bool,
    item: &[u8; 8],
    i_ch: i32,
) -> Option<i32> {
    if is_jump {
        return None;
    }
    if btnp_x && item[0] > 0 {
        return Some(2);
    }
    if btnp_o && i_ch != 0 && item.get(i_ch as usize).is_some_and(|&held| held != 0) {
        return Some(3 + i_ch);
    }
    None
}

// ── Player state machine (ps_tab/ch_tab) ────────────────────────────────
//
// `e` throughout this section is always a *standalone* copy of the
// player entity, taken out of `game.entities` by the caller
// ([`update_player`]) before any of these run and written back
// afterward — never a live borrow of `game.entities`'s slot 0. That's
// what lets every function here freely take both `&mut BloodMoonGame`
// (to spawn items into the pool, decrement `bombs`/`arrows`, etc.) *and*
// `&mut Entity` at once without the two aliasing.

use super::entities;
use super::game::EntityKind;

/// `r_to_id(this)` (`blood_moon.p8:528-531`) — every "doing an item"
/// state (sword/bomb/arrow/candle/fireball/dash) just counts down and
/// reverts to normal movement (state 1) once its timer expires.
#[no_panic]
pub fn r_to_id(e: &mut Entity) {
    if e.s_time <= 0.0 {
        e.state = 1;
    }
    e.s_time -= 1.0;
}

/// `base_it_st(this)` (`blood_moon.p8:438-443`) — common setup every
/// item-use `ch_tab` entry does before spawning its object. Returns the
/// facing offset the source stashes in the globals `offx,offy` (ported
/// as a return value instead of globals, since nothing else needs them
/// after the same `ch_tab` call reads them back).
#[no_panic]
fn base_it_st(e: &mut Entity) -> (f32, f32) {
    e.sp = 132;
    e.a_time = 0;
    e.s_time = 10.0;
    calc_off_e(e.dir)
}

/// `ps_tab[1]` (`blood_moon.p8:395-401`) — normal movement/attack-select.
/// Factored out of [`ps_update`] because [`d_st`] (state 3) also calls
/// it directly once hitstun's forced-knockback window ends
/// (`this.s_table[1](this)`).
#[no_panic]
fn ps_state1(game: &mut BloodMoonGame, e: &mut Entity, btn_held: u8) {
    e.typ = EntityTyp::Player;
    move_from_input(game, e, btn_held);
    set_d(e);
    apply_col(game, e, e.spd());
}

/// `ps_tab`'s per-state update (`blood_moon.p8:394-436`) — dispatched
/// once per frame by [`update_player`]. States 2,4-7,9 (sword/bomb/
/// arrow/candle/fireball/dash) all just call `r_to_id`; only states 1
/// (normal), 3 (hitstun), and 8 (jump) do anything else.
#[no_panic]
fn ps_update(game: &mut BloodMoonGame, e: &mut Entity, btn_held: u8) {
    match e.state {
        1 => ps_state1(game, e, btn_held),
        3 => d_st(game, e, btn_held),
        8 => {
            move_from_input(game, e, btn_held);
            set_d(e);
            apply_col(game, e, e.spd());
            let jsp = e.jsp() - 0.25;
            e.set_jsp(jsp);
            e.z += jsp;
            if e.z <= 0.0 {
                e.state = 1;
                game.pending_sfx = Some(9);
            }
        }
        _ => r_to_id(e),
    }
}

/// `d_st()` (`blood_moon.p8:377-392`) — hitstun/invulnerability state.
/// While `s_time > 45`, the player is pure forced knockback (`spd`
/// forced to 1, no input read); once it drops to 45 or below, movement
/// control returns (runs the *full* state-1 body) while still counting
/// down to state 1.
#[no_panic]
fn d_st(game: &mut BloodMoonGame, e: &mut Entity, btn_held: u8) {
    e.bpl = 4 + (e.s_time as i32).rem_euclid(2);
    if e.s_time > 45.0 {
        apply_col(game, e, 1.0);
        r_to_id(e);
    } else {
        ps_state1(game, e, btn_held);
        r_to_id(e);
    }
    e.typ = EntityTyp::Shield;
}

/// `d_ch()` (`blood_moon.p8:371-375`) — entering hitstun (state 3).
#[no_panic]
fn d_ch(e: &mut Entity) {
    e.s_time = 60.0;
}

/// `ch_tab`'s per-state entry action (`blood_moon.p8:445-516`), run once
/// when `this.state != ms` (the base `object.update`'s own change
/// check — see [`update_player`]). Spawns whatever item/effect entity
/// the newly-entered state represents into `game.entities`.
#[no_panic]
fn ch_tab(game: &mut BloodMoonGame, e: &mut Entity, new_state: i32) {
    match new_state {
        1 => {
            e.sp = 128;
            e.z = 0.0;
            e.typ = EntityTyp::Player;
        }
        2 => {
            game.pending_sfx = Some(2);
            let (offx, offy) = base_it_st(e);
            let s = entities::sword(e.x + offx, e.y + offy, 112, e.dir, e.lv, e.s_time, 0);
            let _ = game.entities.add(s);
        }
        3 => d_ch(e),
        4 if game.bombs > 0 => {
            let (offx, offy) = base_it_st(e);
            let b = entities::bomb(e.x + offx, e.y + offy, e.dir, 0);
            let _ = game.entities.add(b);
            game.bombs -= 1;
        }
        5 if game.arrows > 0 => {
            let (offx, offy) = base_it_st(e);
            let mut p = entities::projectile(
                e.x + offx,
                e.y + offy,
                114,
                e.dir,
                e.lv,
                0.0,
                1,
                Some(EntityTyp::Enemy),
                0,
            );
            p.typ = EntityTyp::Arrow;
            let _ = game.entities.add(p);
            game.arrows -= 1;
        }
        6 if !game.flame => {
            game.pending_sfx = Some(29);
            let (offx, offy) = base_it_st(e);
            let mut p =
                entities::projectile(e.x + offx, e.y + offy, 0, e.dir, e.lv, 10.0, 1, None, 0);
            p.dir = 0;
            p.hsp = 0.0;
            p.vsp = 0.0;
            // `projectile(...)` always overwrites `s_time = 128`
            // internally (`blood_moon.p8:882`); the source re-sets it to
            // `10` right after construction specifically for candle-fire
            // (`blood_moon.p8:483`) — a *much* shorter lifetime than a
            // normal projectile. Passing `10.0` as this call's own
            // `ref_s_time` argument above does nothing (it's discarded
            // by that internal overwrite), so it has to be reapplied
            // here too, or candle-fire lives for 128 frames (~2.1s)
            // instead of the intended 10 (~0.17s).
            p.s_time = 10.0;
            p.typ = EntityTyp::Fire;
            let _ = game.entities.add(p);
            let _ = game
                .entities
                .add(entities::a_obj(e.x + offx, e.y + offy, 212));
            game.flame = true;
        }
        7 => {
            game.pending_sfx = Some(29);
            let (offx, offy) = base_it_st(e);
            let p = entities::projectile(
                e.x + offx,
                e.y + offy,
                116,
                e.dir,
                e.lv,
                0.0,
                1,
                Some(EntityTyp::Enemy),
                0,
            );
            let _ = game.entities.add(p);
        }
        8 => {
            game.pending_sfx = Some(7);
            e.set_jsp(3.0);
            e.typ = EntityTyp::Jump;
        }
        9 => {
            game.pending_sfx = Some(12);
            let (offx, offy) = base_it_st(e);
            e.hsp = offx / 8.0;
            e.vsp = offy / 8.0;
            // `for i=0,32 do apply_col(this) ... end` (`blood_moon.p8:
            // 510-515`) — 33 immediate physics substeps within this
            // single state-entry call, *not* a `flip()`-bearing
            // blocking loop (no rendering happens inside it), so this
            // needs no async/deferred adaptation: it just fast-forwards
            // the dash to its full distance in one game-update frame.
            for _ in 0..33 {
                apply_col(game, e, e.spd());
                if game.rng.float01() < 0.2 {
                    let _ = game.entities.add(entities::a_obj(e.x, e.y, 228));
                }
                e.x = clamp(0.0, 120.0, e.x);
                e.y = clamp(0.0, 104.0, e.y);
            }
        }
        _ => {}
    }
}

/// The base `object.update` (`blood_moon.p8:182-199`) specialized for
/// the player: refresh `spd`/`bpl`, dispatch the current state's update,
/// apply damage from any touching hazard whose `look` matches
/// `EntityTyp::Player` (skipped during hitstun, `this.state != 3`), then
/// — if the state actually changed this frame — run the new state's
/// `ch_tab` entry action. Also runs [`ch_act`]'s tile-flag reaction and
/// item-select (the source's own `ps_tab[1]`/`ps_tab[8]` both end by
/// calling `ch_act(this)`).
#[no_panic]
pub fn update_player(
    game: &mut BloodMoonGame,
    btn_held: u8,
    btnp_x: bool,
    btnp_o: bool,
) -> Option<TileEffect> {
    let mut e = game.entities.get(0)?.clone();
    let starting_state = e.state;

    ps_update(game, &mut e, btn_held);

    // Only states 1 and 8 (normal/jump) run `ch_act` in the source
    // (both `ps_tab` entries end with it); other states don't react to
    // tiles or item-select input at all while busy.
    let mut tile_effect = None;
    if matches!(e.state, 1 | 8) {
        let is_jump = e.typ == EntityTyp::Jump;
        if let Some(new_state) = ch_act_item_select(is_jump, btnp_x, btnp_o, &game.items, game.i_ch)
        {
            e.state = new_state;
        }
        let m = st_tile(game, &e);
        tile_effect = Some(flag_effect(m));
    }

    // Damage from any touching hazard whose `look` matches our `typ`
    // (`blood_moon.p8:187-194`) — skipped during hitstun.
    if e.state != 3 {
        let mut hit: Option<(f32, f32, i32)> = None;
        for (_, t) in game.entities.iter() {
            if t.look == Some(e.typ) && box_col(&e, t) {
                let (hx, hy, hlv) = if is_sword(t.typ) {
                    // `if (hit.typ == "sword") hit = pl()` — a sword
                    // hits *as* the player, using the player's own
                    // position/level, not the sword prop's.
                    (e.x, e.y, e.lv)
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
        ch_tab(game, &mut e, new_state);
    }

    let died = e.hp <= 0;
    if let Some(slot) = game.entities.get_mut(0) {
        *slot = e;
    }
    if died {
        // `player(x,y).df` (`blood_moon.p8:585-587`) — `game_over()`.
        // Reported to the caller via the tile-effect channel would be a
        // layering violation; `update_player`'s own return already
        // carries `Option<TileEffect>`, so death is instead surfaced by
        // leaving `hp <= 0` on the written-back entity for the game
        // state machine (Phase 9) to notice, matching how PicoZelda's
        // own death trigger works (checked once per frame at the
        // `game_update` level, not inside the player update itself).
    }
    tile_effect
}

impl Entity {
    /// `this.spd` — refreshed from `this.bspd` once per `update()`
    /// (base `object.update`, `blood_moon.p8:183`) before the per-state
    /// dispatch runs; exposed as a method since `Entity` doesn't store
    /// a separate transient `spd` field (nothing reads it across
    /// frames, only within the same `update_player` call).
    #[no_panic]
    pub fn spd(&self) -> f32 {
        self.bspd
    }

    #[no_panic]
    fn jsp(&self) -> f32 {
        match &self.kind {
            EntityKind::Player(p) => p.jsp,
            _ => 0.0,
        }
    }

    #[no_panic]
    fn set_jsp(&mut self, v: f32) {
        if let EntityKind::Player(p) = &mut self.kind {
            p.jsp = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::game::BloodMoonSaveSlots;

    fn test_game() -> BloodMoonGame {
        BloodMoonGame::new(BloodMoonSaveSlots::default())
    }

    fn test_player(x: f32, y: f32) -> Entity {
        entities::player(x, y)
    }

    #[test]
    fn flag_effect_matches_real_cart_tile_flags() {
        // Verified in the real cart (tile_flags.bin): tile 14 has the
        // door flag (bit 1), tile 24 has the hazard flag (bit 2).
        assert_eq!(flag_effect(14), TileEffect::DoorTeleport);
        assert_eq!(flag_effect(24), TileEffect::Hazard);
        assert_eq!(flag_effect(0), TileEffect::None);
    }

    #[test]
    fn st_tile_floors_the_half_pixel_offset_lookup() {
        let mut game = test_game();
        game.mset(5, 6, 42);
        // x/8+0.5 landing exactly on tile (5,6): x in [36,44), y in
        // [44,52) after the +0.5 offset and floor.
        let e = test_player(40.0, 48.0);
        assert_eq!(st_tile(&game, &e), 42);
    }

    #[test]
    fn ch_act_item_select_reads_sword_and_item_use() {
        let item = [1, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            ch_act_item_select(false, true, false, &item, 0),
            Some(2),
            "X press with a sword equipped enters the sword state"
        );
        assert_eq!(
            ch_act_item_select(false, false, false, &item, 0),
            None,
            "no button press must not change state"
        );
        assert_eq!(
            ch_act_item_select(true, true, false, &item, 0),
            None,
            "jumping suppresses both button checks"
        );
        let mut item2 = [1, 0, 0, 0, 0, 0, 0, 0];
        item2[1] = 5; // i_ch=1 -> item[2] (1-based) -> item2[1] (0-based)
        assert_eq!(
            ch_act_item_select(false, false, true, &item2, 1),
            Some(4),
            "O press with i_ch=1 and a nonzero item enters state 3+i_ch"
        );
    }

    #[test]
    fn apply_col_moves_freely_over_open_tiles() {
        let game = test_game();
        let mut e = test_player(50.0, 50.0);
        e.hsp = 1.0;
        apply_col(&game, &mut e, 1.0);
        assert_eq!(e.x, 51.0);
    }

    #[test]
    fn apply_col_stops_at_a_solid_tile() {
        let mut game = test_game();
        let mut e = test_player(50.0, 50.0);
        // Tile flag 0 = solid (matches every real call site's `fget(_,0)`
        // use as the collision flag). Place a solid tile directly to the
        // right of the player's collision box.
        let side_tile_x = ((e.x + e.b_rig as f32 + 1.0) / 8.0) as i32;
        let tile_y = ((e.y + e.b_bot as f32) / 8.0) as i32;
        game.mset(side_tile_x, tile_y, 1); // any nonzero sprite id
        // Tile id 1's real flag byte depends on the cart; force a known
        // solid flag by finding a sprite id that actually has flag 0 set,
        // matching `apply_col`'s own `fget(mget(...),0)` check.
        let solid_tile = (0..256).find(|&t| super::super::data::fget(t, 0)).expect(
            "cart must have at least one solid-flagged tile for this test to be meaningful",
        );
        game.mset(side_tile_x, tile_y, solid_tile);
        e.hsp = 1.0;
        apply_col(&game, &mut e, 1.0);
        assert_eq!(e.hsp, 0.0, "hsp must zero out against a solid tile");
        assert_eq!(e.x, 50.0, "must not have moved into the solid tile");
    }

    #[test]
    fn apply_col_treats_a_negative_sub_tile_offset_as_out_of_bounds_not_column_zero() {
        // Regression test: `mget`/`fget` floor non-integer coordinates in
        // real PICO-8 (confirmed against the manual/community docs), but
        // this used a plain `as i32` truncation -- for a small negative
        // offset (e.g. -0.5), floor gives -1 (correctly out of bounds, no
        // tile) while truncation gives 0 (incorrectly reads column 0's
        // *real* tile). Reachable near a room's negative-x edge, since
        // entities are only clamped to `x >= -5`, not `x >= 0`.
        let mut game = test_game();
        // x=-4, b_lef=1, hsp=-1, spd=1 -> side = (-4+1-1)/8 = -0.5:
        // floors to tile -1 (out of bounds), truncates to tile 0.
        let mut e = test_player(-4.0, 50.0);
        let tile_y = ((e.y + e.b_bot as f32) / 8.0) as i32;
        let solid_tile = (0..256)
            .find(|&t| super::super::data::fget(t, 0))
            .expect("cart must have at least one solid-flagged tile");
        game.mset(0, tile_y, solid_tile); // column 0 -- must NOT be consulted
        e.hsp = -1.0;
        apply_col(&game, &mut e, 1.0);
        assert_eq!(
            e.hsp, -1.0,
            "must not collide with column 0's tile -- the true (floored) \
             tile index is -1, off the left edge"
        );
        assert_eq!(e.x, -5.0, "moved freely, then clamped at the room edge");
    }

    #[test]
    fn move_from_input_reads_dpad_bits() {
        let mut game = test_game();
        let mut e = test_player(50.0, 50.0);
        move_from_input(&mut game, &mut e, 1 << 1); // right
        assert_eq!((e.hsp, e.vsp), (1.0, 0.0));
        move_from_input(&mut game, &mut e, 1 << 3); // down
        assert_eq!((e.hsp, e.vsp), (0.0, 1.0));
    }

    #[test]
    fn move_from_input_flags_room_edge_crossing() {
        let mut game = test_game();
        let mut e = test_player(125.0, 50.0);
        move_from_input(&mut game, &mut e, 0);
        assert_eq!(
            game.mx2, 1,
            "crossing x>124 must request the next room right"
        );
    }

    #[test]
    fn set_d_prioritizes_vertical_when_both_axes_are_held() {
        let mut e = test_player(0.0, 0.0);
        e.hsp = 1.0;
        e.vsp = 1.0;
        set_d(&mut e);
        // Source checks hsp first then vsp unconditionally overwrites —
        // matching that exact order, not "whichever axis is nonzero".
        assert_eq!(e.dir, 1, "vsp check runs after hsp and overwrites dir");
    }

    #[test]
    fn box_col_detects_overlap() {
        let a = test_player(10.0, 10.0);
        let b = test_player(12.0, 10.0);
        assert!(box_col(&a, &b));
        let c = test_player(100.0, 100.0);
        assert!(!box_col(&a, &c));
    }

    #[test]
    fn damage_knocks_back_and_applies_clamped_damage() {
        let mut e = test_player(50.0, 50.0);
        e.hp = 10;
        e.lv = 1;
        damage(&mut e, 40.0, 50.0, 2); // hit is to the left
        assert_eq!(e.hsp, 1.0, "knocked away from the hit, to the right");
        assert_eq!(e.state, 3);
        // clamp(1,6, hit.lv*2-(this.lv+1)) = clamp(1,6, 4-2) = 2
        assert_eq!(e.hp, 8);
    }

    #[test]
    fn calc_off_e_matches_verified_direction_convention() {
        assert_eq!(calc_off_e(0), (8.0, 0.0));
        assert_eq!(calc_off_e(1), (0.0, 8.0));
        assert_eq!(calc_off_e(2), (-8.0, 0.0));
        assert_eq!(calc_off_e(3), (0.0, -8.0));
    }

    fn game_with_player(x: f32, y: f32) -> BloodMoonGame {
        let mut game = test_game();
        let _ = game.entities.add(test_player(x, y));
        game
    }

    #[test]
    fn update_player_moves_in_state_1_on_dpad_input() {
        let mut game = game_with_player(50.0, 50.0);
        update_player(&mut game, 1 << 1, false, false); // hold right
        assert_eq!(game.entities.get(0).unwrap().x, 51.0);
        assert_eq!(game.entities.get(0).unwrap().dir, 0);
    }

    #[test]
    fn update_player_sword_swing_spawns_a_sword_and_returns_to_normal() {
        let mut game = game_with_player(50.0, 50.0);
        game.items[0] = 1; // has the sword
        let before = game.entities.count;
        update_player(&mut game, 0, true, false); // X press
        assert_eq!(
            game.entities.get(0).unwrap().state,
            2,
            "entered sword state"
        );
        assert_eq!(game.entities.count, before + 1, "sword entity spawned");
        assert!(game.entities.iter().any(|(_, e)| e.typ == EntityTyp::Sword));
        // s_time was set to 10 by base_it_st; drive updates until it
        // reverts to state 1 (r_to_id decrements once per call).
        for _ in 0..11 {
            update_player(&mut game, 0, false, false);
        }
        assert_eq!(game.entities.get(0).unwrap().state, 1, "reverted to normal");
    }

    #[test]
    fn sword_entity_survives_the_whole_swing_not_just_one_frame() {
        // Regression test: `entities::sword` used to hardcode its own
        // `s_time` to 0 instead of inheriting the player's (set to 10 by
        // `base_it_st` right before spawning it) -- `du_tab_1`'s
        // `s_time<1` expiry check ran true on the very first update,
        // deleting the sword after exactly one frame regardless of how
        // long the swing animation itself lasts.
        let mut game = game_with_player(50.0, 50.0);
        game.items[0] = 1;
        update_player(&mut game, 0, true, false);
        let sword_idx = game
            .entities
            .iter()
            .find(|(_, e)| e.typ == EntityTyp::Sword)
            .map(|(i, _)| i)
            .expect("sword just spawned");
        assert_eq!(game.entities.get(sword_idx).unwrap().s_time, 10.0);
        assert!(
            super::super::entities::update_damage(&mut game, sword_idx),
            "must still be alive after its very first update"
        );
        assert!(
            game.entities.get(sword_idx).is_some(),
            "sword must still exist one frame into the swing"
        );
    }

    #[test]
    fn update_player_without_the_sword_item_does_not_enter_sword_state() {
        let mut game = game_with_player(50.0, 50.0);
        // item[0] left at 0 (no sword owned yet).
        update_player(&mut game, 0, true, false);
        assert_eq!(game.entities.get(0).unwrap().state, 1);
    }

    #[test]
    fn update_player_bomb_use_consumes_inventory_and_spawns_a_bomb() {
        let mut game = game_with_player(50.0, 50.0);
        // `ch_act_item_select` checks `item[i_ch]` (0-based, matching the
        // source's `item[i_ch+1]` 1-based) and returns state `3+i_ch` —
        // i_ch=1 -> state 4 (bomb), so `items[1]` must be nonzero.
        game.items[1] = 1;
        game.i_ch = 1;
        game.bombs = 5;
        update_player(&mut game, 0, false, true); // O press
        assert_eq!(game.entities.get(0).unwrap().state, 4);
        assert_eq!(game.bombs, 4, "one bomb consumed");
        assert!(game.entities.iter().any(|(_, e)| e.typ == EntityTyp::Bomb));
    }

    #[test]
    fn update_player_dash_fast_forwards_all_33_substeps_in_one_call() {
        let mut game = game_with_player(50.0, 50.0);
        game.items[6] = 1; // dash slot (i_ch=6 -> state 3+6=9)
        game.i_ch = 6;
        let e = game.entities.get_mut(0).unwrap();
        e.dir = 0; // facing right
        update_player(&mut game, 0, false, true);
        let p = game.entities.get(0).unwrap();
        assert_eq!(p.state, 9);
        // Dash applies hsp=offx/8=1.0 for up to 33 substeps of apply_col
        // at bspd — starting x=50 moving right at 1px/step (clamped to
        // the room bound 120), all within this single call.
        assert!(p.x > 50.0, "dash must have moved the player immediately");
    }

    #[test]
    fn update_player_hitstun_forces_knockback_then_returns_control() {
        let mut game = game_with_player(50.0, 50.0);
        {
            let e = game.entities.get_mut(0).unwrap();
            e.state = 3;
            e.s_time = 50.0; // > 45: forced knockback phase
            e.hsp = 1.0;
        }
        update_player(&mut game, 1 << 0, false, false); // held left, ignored during forced knockback
        let p = game.entities.get(0).unwrap();
        assert_eq!(p.typ, EntityTyp::Shield, "invulnerable during hitstun");
        assert!(p.x > 50.0, "forced knockback still moved the player right");
    }

    #[test]
    fn update_player_tile_effect_reports_door_and_hazard_tiles() {
        let mut game = game_with_player(40.0, 48.0); // lands on tile (5,6)
        let door_tile = (0..256).find(|&t| super::data::fget(t, 1)).unwrap();
        game.mset(5, 6, door_tile);
        let effect = update_player(&mut game, 0, false, false);
        assert_eq!(effect, Some(TileEffect::DoorTeleport));
    }
}
