/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Bosses (`blood_moon.p8:1516-1859`): `lock_boss`/`boss`/`boss_cut`/
//! `b_dm`/`b_ch_dm`/`dec_st`/`boss_1`..`boss_4`/`calc_jump`/`face_fire`/
//! `poof`. `boss_cut()` itself (the entry camera-pan cutscene) is not
//! ported here — it's a genuine blocking loop (`while not silent()`-style
//! per-frame `_draw()`/`flip()`), a Phase 5 concern like `item_cut`/
//! `cutscene`. Everything else — the 4 bosses' own per-frame `s_table`/
//! `c_table` state machines, shared damage/defeat plumbing — doesn't
//! block, and is ported here in full.

use super::data;
use super::entities::{a_obj, base_move, face_fire, r_rng};
use super::game::{BloodMoonGame, Entity, EntityKind, EntityTyp};
use super::player::{apply_col, box_col, damage, is_sword};
use super::world::{f_clr_spot, load_map};
use supren_no_panic::no_panic;

/// `lock_boss()` (`blood_moon.p8:1516-1519`) — reseals the boss-room
/// door tiles.
#[no_panic]
pub(super) fn lock_boss(game: &mut BloodMoonGame) {
    game.mset(7, 13, 73);
    game.mset(8, 13, 73);
}

/// `dec_st(this,st)` (`blood_moon.p8:1578-1581`).
#[no_panic]
fn dec_st(e: &mut Entity, st: i32) {
    e.s_time -= 1.0;
    if e.s_time <= 0.0 {
        e.state = st;
    }
}

/// `b_dm(this)` (`blood_moon.p8:1568-1571`) — the shared "just got hit"
/// entry action every boss's state-3 (or, for boss_4, its c_table[3])
/// runs. `flash` is the source's own global screen-flash flag
/// (`blood_moon.p8:85,118`), a draw-time concern reported back rather
/// than performed here.
#[no_panic]
fn b_dm(e: &mut Entity, flash: &mut bool) {
    *flash = true;
    e.state = 2;
}

/// `b_ch_dm(this)` (`blood_moon.p8:1573-1576`).
#[no_panic]
fn b_ch_dm(game: &mut BloodMoonGame, e: &mut Entity) {
    e.typ = EntityTyp::Shield;
    game.pending_sfx = Some(0);
}

/// `poof(xx,yy)` (`blood_moon.p8:1853-1859`) — a 2×2 grid of poof
/// particles, used by boss_4's teleport-in.
#[no_panic]
fn poof(game: &mut BloodMoonGame, xx: f32, yy: f32) {
    for j in [-3.0, 3.0] {
        for k in [-3.0, 3.0] {
            let _ = game.entities.add(a_obj(xx + j, yy + k, 160));
        }
    }
}

/// `boss(x,y)` (`blood_moon.p8:1532-1554`)'s shared constructor
/// defaults — `typ="enemy"`, everything else is the boss-specific
/// constructor's job.
#[no_panic]
fn boss_base(x: f32, y: f32, kind: EntityKind) -> Entity {
    let mut e = Entity::base(x, y, kind);
    e.typ = EntityTyp::Enemy;
    e
}

/// `boss_1()` (`blood_moon.p8:1583-1651`).
#[no_panic]
pub fn boss1() -> Entity {
    let mut e = boss_base(56.0, 60.0, EntityKind::Boss1);
    e.b_rig = 16;
    e.sp = 180;
    e.hp = 10;
    e.s_time = 120.0;
    e
}

/// `boss_2(xx,yy)` (`blood_moon.p8:1652-1695`).
#[no_panic]
pub fn boss2(xx: f32, yy: f32) -> Entity {
    let mut e = boss_base(
        xx,
        yy,
        EntityKind::Boss2 {
            sx: xx,
            sy: yy,
            jsp: 0.0,
            inv: 0,
        },
    );
    e.bspd = 0.25;
    e.sp = 171;
    e.hp = 10;
    e.state = 2;
    e.s_time = 120.0;
    e.look = Some(EntityTyp::Player);
    e
}

/// `boss_3(xx,yy)` (`blood_moon.p8:1714-1767`) — needs RNG at
/// construction (`this.hsp = r_rng(-1,1)`), unlike every other boss.
#[no_panic]
pub fn boss3(game: &mut BloodMoonGame, xx: f32, yy: f32) -> Entity {
    let mut e = boss_base(xx, yy, EntityKind::Boss3);
    e.hp = 10;
    e.s_time = 0.0;
    e.bspd = 1.0;
    e.pl = 8;
    e.lv = 1;
    e.hsp = r_rng(game, -1, 1) as f32;
    e.vsp = -1.0;
    e.look = Some(EntityTyp::Player);
    e
}

/// `boss_4()` (`blood_moon.p8:1769-1841`).
#[no_panic]
pub fn boss4() -> Entity {
    let mut e = boss_base(56.0, 56.0, EntityKind::Boss4);
    e.hp = 16;
    e.s_time = 360.0;
    e.lv = 3;
    e
}

/// `calc_jump(this)` (`blood_moon.p8:1696-1712`) — boss_2's
/// jump/invulnerability-window animation. Operates on the two fields
/// [`EntityKind::Boss2`] carries beyond the common `Entity` fields.
#[no_panic]
fn calc_jump(game: &mut BloodMoonGame, e: &mut Entity, jsp: &mut f32, inv: &mut i32) {
    e.a_time = 0;
    *inv -= 1;
    if e.z <= 0.0 {
        e.z = 0.0;
        *jsp = 2.0;
    }
    e.z += *jsp;
    *jsp -= 0.25;
    if *inv <= 0 {
        e.pl = 6;
        e.typ = EntityTyp::Enemy;
    } else {
        e.pl = r_rng(game, 4, 5);
        e.typ = EntityTyp::Shield;
    }
}

/// `boss_1`'s `s_table`, dispatched by `this.state` (`blood_moon.p8:
/// 1589-1616`). States 4/5 write the boss-room's exit corridor open,
/// tile-by-tile, as `s_time` counts down — a real per-frame effect, not
/// a blocking loop (no `flip()` inside it).
#[no_panic]
fn boss1_s_table(game: &mut BloodMoonGame, e: &mut Entity, flash: &mut bool) {
    match e.state {
        1 => {
            e.s_time -= 1.0;
            dec_st(e, 2);
        }
        2 => {
            let target = r_rng(game, 4, 5);
            dec_st(e, target);
        }
        3 => b_dm(e, flash),
        4 => {
            dec_st(e, 1);
            for i in 2..=11i32 {
                game.mset(2 + (e.s_time / 10.0) as i32, i, 24);
            }
            // Boss states assign whole ticks and decrement by exactly one.
            if (e.s_time as i32) % 20 == 0 {
                load_map(game, game.mx, game.my, 0, 0);
            }
            lock_boss(game);
        }
        5 => {
            dec_st(e, 1);
            for i in 2..=11i32 {
                game.mset(13 - (e.s_time / 10.0) as i32, i, 24);
            }
            if (e.s_time as i32) % 20 == 0 {
                load_map(game, game.mx, game.my, 0, 0);
            }
            lock_boss(game);
        }
        _ => {}
    }
}

/// `boss_1`'s `c_table` (`blood_moon.p8:1618-1638`).
#[no_panic]
fn boss1_c_table(game: &mut BloodMoonGame, e: &mut Entity) {
    match e.state {
        1 => {
            e.typ = EntityTyp::Enemy;
            e.s_time = 240.0;
            let (x, y) = f_clr_spot(game);
            e.x = x;
            e.y = y;
        }
        2 => {
            e.s_time = 120.0;
            e.x = 128.0;
            e.y = 128.0;
        }
        3 => b_ch_dm(game, e),
        4 | 5 => e.s_time = 120.0,
        _ => {}
    }
}

/// `boss_2`'s `s_table` (`blood_moon.p8:1664-1682`). `sx`/`sy`/`jsp`/
/// `inv` are [`EntityKind::Boss2`]'s extra fields, threaded through
/// explicitly (extract/mutate/write-back, same shape [`update_secret`]
/// uses for its own extra `EntityKind` fields).
#[no_panic]
fn boss2_s_table(
    game: &mut BloodMoonGame,
    e: &mut Entity,
    sx: f32,
    sy: f32,
    jsp: &mut f32,
    inv: &mut i32,
    flash: &mut bool,
) {
    match e.state {
        1 => {
            let Some(p) = game.pl() else { return };
            e.hsp = if e.x > p.x { -1.0 } else { 1.0 };
            e.vsp = if e.y > p.y { -1.0 } else { 1.0 };
            dec_st(e, 2);
            calc_jump(game, e, jsp, inv);
            base_move(game, e);
        }
        2 => {
            e.hsp = if e.x > sx { -1.0 } else { 1.0 };
            e.vsp = if e.y > sy { -1.0 } else { 1.0 };
            calc_jump(game, e, jsp, inv);
            base_move(game, e);
            dec_st(e, 1);
        }
        3 => {
            *inv = 120;
            b_dm(e, flash);
        }
        _ => {}
    }
}

/// `boss_2`'s `c_table` (`blood_moon.p8:1683-1693`).
#[no_panic]
fn boss2_c_table(game: &mut BloodMoonGame, e: &mut Entity) {
    match e.state {
        1 => e.s_time = 1200.0,
        2 => e.s_time = 240.0,
        3 => b_ch_dm(game, e),
        _ => {}
    }
}

/// `boss_3`'s `s_table[1]` (`blood_moon.p8:1725-1737`) — collides
/// against other live enemy/shield entities (its own segments) and
/// bounces off them, rather than off tiles. `idx` excludes this boss's
/// own pool slot from that scan (`e != this` in the source; `e` here is
/// a local extracted copy so pointer identity can't be used, unlike the
/// source's live table membership check). Factored out of
/// [`boss3_s_table`] because state 2 also calls it unconditionally every
/// frame (`this.s_table[1](this)`, `blood_moon.p8:1743`) — literally the
/// state-1 body, not "whatever `this.state` now is" (which `dec_st`
/// above it may or may not have just changed).
#[no_panic]
fn boss3_state1_move(game: &mut BloodMoonGame, e: &mut Entity, idx: usize) {
    let (l_hsp, l_vsp) = (e.hsp, e.vsp);
    apply_col(game, e, e.spd());
    let bumped = game.entities.iter().any(|(i, t)| {
        i != idx && matches!(t.typ, EntityTyp::Enemy | EntityTyp::Shield) && box_col(e, t)
    });
    if bumped {
        e.hsp = 0.0;
        e.vsp = 0.0;
    }
    if e.hsp != l_hsp {
        e.hsp = -l_hsp;
    }
    if e.vsp != l_vsp {
        e.vsp = -l_vsp;
    }
}

/// `boss_3`'s `s_table` (`blood_moon.p8:1724-1747`).
#[no_panic]
fn boss3_s_table(game: &mut BloodMoonGame, e: &mut Entity, idx: usize) {
    match e.state {
        1 => boss3_state1_move(game, e, idx),
        2 => {
            e.typ = EntityTyp::Shield;
            dec_st(e, 1);
            e.pl = r_rng(game, 3, 5);
            e.bspd = 2.0;
            boss3_state1_move(game, e, idx);
        }
        3 => {}
        _ => {}
    }
}

/// `boss_3`'s `c_table` (`blood_moon.p8:1748-1760`).
#[no_panic]
fn boss3_c_table(e: &mut Entity, flash: &mut bool) {
    match e.state {
        1 => {
            e.pl = 8;
            e.bspd = 1.0;
            e.typ = EntityTyp::Enemy;
        }
        2 => {}
        3 => {
            b_dm(e, flash);
            e.s_time = 120.0;
        }
        _ => {}
    }
}

/// `boss_4`'s `s_table` (`blood_moon.p8:1774-1813`).
#[no_panic]
fn boss4_s_table(game: &mut BloodMoonGame, e: &mut Entity, flash: &mut bool) {
    match e.state {
        1 => {
            e.x = 56.0;
            e.y = 56.0;
            let mm = (e.s_time as i32 % 20) / 5;
            e.sp = 187 + mm;
            dec_st(e, 2);
        }
        2 => {
            e.x = -300.0;
            e.y = -300.0;
            let cnt = game
                .entities
                .iter()
                .filter(|(_, t)| matches!(t.typ, EntityTyp::Enemy | EntityTyp::Shield))
                .count();
            if cnt == 1 {
                e.state = 4;
            }
        }
        3 => {
            e.state = [1, 4, 5][game.rng.range_inclusive(0, 2) as usize];
            b_dm(e, flash);
        }
        4 => {
            e.sp = 187;
            // Boss timers are integer ticks; pickup animation uses a separate entity.
            if (e.s_time as i32) % 45 == 0 {
                let (x, y) = f_clr_spot(game);
                e.x = x;
                e.y = y;
                poof(game, e.x, e.y);
                face_fire(game, e);
            }
            let target = [1, 4, 5][game.rng.range_inclusive(0, 2) as usize];
            dec_st(e, target);
        }
        5 => {
            e.sp = 190;
            if (e.s_time as i32) % 45 == 0 {
                let (x, _) = f_clr_spot(game);
                e.x = x;
                e.y = 16.0;
                poof(game, e.x, e.y);
                face_fire(game, e);
            }
            let target = [1, 4, 5][game.rng.range_inclusive(0, 2) as usize];
            dec_st(e, target);
        }
        _ => {}
    }
}

/// `boss_4`'s `c_table` (`blood_moon.p8:1815-1839`).
#[no_panic]
fn boss4_c_table(game: &mut BloodMoonGame, e: &mut Entity) {
    match e.state {
        1 => {
            e.typ = EntityTyp::Enemy;
            e.s_time = 240.0;
        }
        2 => {
            let dungeon_lv = data::dungeon_lv(game.mx, game.my);
            for _ in 1..=4 {
                let (x1, y1) = f_clr_spot(game);
                let _ = game
                    .entities
                    .add(super::entities::enemy(x1, y1, 1, dungeon_lv));
                poof(game, x1, y1);
            }
        }
        3 => b_ch_dm(game, e),
        4 | 5 => {
            e.typ = EntityTyp::Enemy;
            e.s_time = 360.0;
        }
        _ => {}
    }
}

/// The base `object.update` (`blood_moon.p8:182-199`) specialized for
/// bosses — same extract/mutate/write-back shape as
/// [`super::entities::update_enemy`], with the shared `boss(x,y)` defeat
/// check (`df`, `blood_moon.p8:1535-1552`) folded in: `hp<=0` always
/// removes the entity (matching `delete()`'s unconditional `del(earr,
/// this)`), but the "real" defeat sequence (defeat fanfare, `pickup(64,
/// 56,n2)`, music swap — all blocking-loop/audio concerns, Phase 5) only
/// fires once fewer than 2 shield/enemy entities remain in the pool
/// (matching `df`'s own `sp<2` count, taken *before* this entity is
/// removed, so it still counts itself) — until then, other segments of
/// the same boss (e.g. boss_2's up-to-11 simultaneous parts) are still
/// alive and the defeat sequence is correctly skipped.
pub struct BossUpdate {
    pub alive: bool,
    pub flash: bool,
    /// `Some(n2)` — the pickup type this boss's `df` handler would drop
    /// (`blood_moon.p8:1549`); `n2` is `pickup_n` from the
    /// [`super::world::SecretEffect::SpawnBoss`] that spawned it.
    pub defeated: Option<i32>,
}

#[no_panic]
pub fn update_boss(game: &mut BloodMoonGame, idx: usize, pickup_n: i32) -> BossUpdate {
    let Some(mut e) = game.entities.get(idx).cloned() else {
        return BossUpdate {
            alive: false,
            flash: false,
            defeated: None,
        };
    };
    let starting_state = e.state;
    let mut flash = false;

    match e.kind.clone() {
        EntityKind::Boss1 => boss1_s_table(game, &mut e, &mut flash),
        EntityKind::Boss2 {
            sx,
            sy,
            mut jsp,
            mut inv,
        } => {
            boss2_s_table(game, &mut e, sx, sy, &mut jsp, &mut inv, &mut flash);
            e.kind = EntityKind::Boss2 { sx, sy, jsp, inv };
        }
        EntityKind::Boss3 => boss3_s_table(game, &mut e, idx),
        EntityKind::Boss4 => boss4_s_table(game, &mut e, &mut flash),
        _ => {
            return BossUpdate {
                alive: true,
                flash: false,
                defeated: None,
            };
        }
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
        match e.kind.clone() {
            EntityKind::Boss1 => boss1_c_table(game, &mut e),
            EntityKind::Boss2 { .. } => boss2_c_table(game, &mut e),
            EntityKind::Boss3 => boss3_c_table(&mut e, &mut flash),
            EntityKind::Boss4 => boss4_c_table(game, &mut e),
            _ => {}
        }
    }

    let mut defeated = None;
    if e.hp <= 0 {
        let remaining = game
            .entities
            .iter()
            .filter(|(_, t)| matches!(t.typ, EntityTyp::Enemy | EntityTyp::Shield))
            .count();
        if remaining < 2 {
            defeated = Some(pickup_n);
        }
    }
    let alive = e.hp > 0;
    if let Some(slot) = game.entities.get_mut(idx) {
        *slot = e;
    }
    BossUpdate {
        alive,
        flash,
        defeated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::game::BloodMoonSaveSlots;

    #[test]
    fn boss1_constructor_matches_source_fields() {
        let e = boss1();
        assert_eq!((e.x, e.y), (56.0, 60.0));
        assert_eq!(e.b_rig, 16);
        assert_eq!(e.sp, 180);
        assert_eq!(e.hp, 10);
        assert_eq!(e.s_time, 120.0);
        assert_eq!(e.typ, EntityTyp::Enemy);
    }

    #[test]
    fn boss2_constructor_matches_source_fields() {
        let e = boss2(40.0, 44.0);
        assert_eq!((e.x, e.y), (40.0, 44.0));
        assert_eq!(e.bspd, 0.25);
        assert_eq!(e.sp, 171);
        assert_eq!(e.hp, 10);
        assert_eq!(e.state, 2);
        assert_eq!(e.s_time, 120.0);
        assert_eq!(e.look, Some(EntityTyp::Player));
        let EntityKind::Boss2 { sx, sy, jsp, inv } = e.kind else {
            panic!("expected Boss2");
        };
        assert_eq!((sx, sy, jsp, inv), (40.0, 44.0, 0.0, 0));
    }

    #[test]
    fn boss3_constructor_hsp_is_minus1_or_1() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let e = boss3(&mut game, 30.0, 30.0);
        assert!(e.hsp == -1.0 || e.hsp == 1.0);
        assert_eq!(e.vsp, -1.0);
        assert_eq!(e.hp, 10);
        assert_eq!(e.pl, 8);
        assert_eq!(e.lv, 1);
        assert_eq!(e.bspd, 1.0);
    }

    #[test]
    fn boss4_constructor_matches_source_fields() {
        let e = boss4();
        assert_eq!((e.x, e.y), (56.0, 56.0));
        assert_eq!(e.hp, 16);
        assert_eq!(e.s_time, 360.0);
        assert_eq!(e.lv, 3);
    }

    #[test]
    fn lock_boss_locks_both_door_tiles() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        lock_boss(&mut game);
        assert_eq!(game.mget(7, 13), 73);
        assert_eq!(game.mget(8, 13), 73);
    }

    #[test]
    fn dec_st_transitions_state_only_once_s_time_expires() {
        let mut e = boss1();
        e.state = 9;
        e.s_time = 2.0;
        dec_st(&mut e, 5);
        assert_eq!(e.s_time, 1.0);
        assert_eq!(e.state, 9, "not yet expired");
        dec_st(&mut e, 5);
        assert_eq!(e.s_time, 0.0);
        assert_eq!(e.state, 5, "expired -- transitions to the target state");
    }

    #[test]
    fn boss4_teleports_only_on_45_tick_boundaries() {
        for state in [4, 5] {
            for ticks in [1, 44, 45, 46, 89, 90, 91, 120] {
                let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
                game.entities
                    .add(super::super::entities::player(56.0, 60.0))
                    .unwrap();
                let mut boss = boss4();
                boss.state = state;
                boss.s_time = ticks as f32;
                boss4_s_table(&mut game, &mut boss, &mut false);
                assert_eq!(
                    game.entities.iter().count(),
                    if ticks % 45 == 0 { 6 } else { 1 }
                );
                assert_eq!(boss.s_time, (ticks - 1) as f32);
            }
        }
    }

    #[test]
    fn update_boss1_state1_counts_down_towards_state2() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(boss1()).unwrap();
        game.entities.get_mut(idx).unwrap().s_time = 1.0;
        // state1's body decrements s_time twice per call (once directly,
        // once again inside dec_st) -- one call is enough to expire it.
        let result = update_boss(&mut game, idx, 0);
        assert!(result.alive);
        let e = game.entities.get(idx).unwrap();
        assert_eq!(e.state, 2, "s_time expired -- c_table[2] entered");
        assert_eq!(e.s_time, 120.0, "c_table[2] resets s_time");
        assert_eq!((e.x, e.y), (128.0, 128.0));
    }

    #[test]
    fn update_boss1_state4_opens_the_corridor_tile_by_tile() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(boss1()).unwrap();
        let e = game.entities.get_mut(idx).unwrap();
        e.state = 4;
        e.s_time = 15.0; // dec_st -> 14 -> column 2+flr(14/10) = 3
        update_boss(&mut game, idx, 0);
        for i in 2..=11i32 {
            assert_eq!(game.mget(3, i), 24, "row {i} column 3 must open");
        }
        assert_eq!(game.mget(7, 13), 73, "lock_boss reseals the door tiles");
        assert_eq!(game.mget(8, 13), 73);
    }

    #[test]
    fn update_boss_hit_by_a_sword_enters_hitstun_and_takes_damage() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let _ = game
            .entities
            .add(super::super::entities::player(56.0, 60.0));
        let idx = game.entities.add(boss1()).unwrap();
        let _ = game.entities.add(super::super::entities::sword(
            56.0, 60.0, 112, 0, 5, 10.0, 0,
        ));
        let hp_before = game.entities.get(idx).unwrap().hp;
        update_boss(&mut game, idx, 0);
        let e = game.entities.get(idx).unwrap();
        assert_eq!(e.state, 3, "damage() enters hitstun");
        assert!(e.hp < hp_before);
    }

    #[test]
    fn update_boss_defeat_is_gated_on_other_enemies_segments_remaining() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(boss1()).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 0;
        game.entities.get_mut(idx).unwrap().s_time = 999.0; // avoid state transitions this frame
        let other = game
            .entities
            .add(super::super::entities::enemy(10.0, 10.0, 1, 0))
            .unwrap();
        let result = update_boss(&mut game, idx, 7);
        assert!(!result.alive);
        assert_eq!(
            result.defeated, None,
            "another enemy/shield entity still remains"
        );

        game.entities.remove(other);
        game.entities.get_mut(idx).unwrap().hp = 0;
        let result = update_boss(&mut game, idx, 7);
        assert!(!result.alive);
        assert_eq!(
            result.defeated,
            Some(7),
            "boss is now the last enemy/shield entity -- defeat fires, carrying pickup_n through"
        );
    }

    #[test]
    fn calc_jump_toggles_shield_while_invulnerable() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let mut e = boss2(30.0, 30.0);
        let mut jsp = 0.0;
        let mut inv = 5;
        calc_jump(&mut game, &mut e, &mut jsp, &mut inv);
        assert_eq!(inv, 4);
        assert_eq!(e.typ, EntityTyp::Shield, "still invulnerable");
        inv = 1;
        calc_jump(&mut game, &mut e, &mut jsp, &mut inv);
        assert_eq!(inv, 0);
        assert_eq!(e.typ, EntityTyp::Enemy, "invulnerability just expired");
    }

    #[test]
    fn boss3_state1_bounces_off_another_segment_but_not_itself() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let e1 = boss3(&mut game, 30.0, 30.0);
        let idx1 = game.entities.add(e1).unwrap();
        {
            let e = game.entities.get_mut(idx1).unwrap();
            e.state = 1;
            e.hsp = 1.0;
            e.vsp = 0.0;
        }
        // No other segment present yet -- self-exclusion must let it move
        // freely rather than bouncing off its own bounding box.
        update_boss(&mut game, idx1, 0);
        let moved = game.entities.get(idx1).unwrap().x;
        assert_ne!(moved, 30.0, "must move when nothing else to bounce off of");

        // A second, overlapping segment now blocks it and reverses hsp.
        let e2 = boss3(&mut game, moved, 30.0);
        let idx2 = game.entities.add(e2).unwrap();
        game.entities.get_mut(idx2).unwrap().state = 1;
        let hsp_before = game.entities.get(idx1).unwrap().hsp;
        update_boss(&mut game, idx1, 0);
        let hsp_after = game.entities.get(idx1).unwrap().hsp;
        assert_eq!(hsp_after, -hsp_before, "bounced off the other live segment");
    }
}
