/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Piece geometry and movement — `get_piece_bounds`/`get_piece_pt`
//! (`hot_wax.p8:1024-1081`), `attempt_move`/`check_move`/`place`/
//! `new_piece`/`timer`/`check_lock` (`hot_wax.p8:236-550`).

use super::game::{HotWaxGame, irnd};
use super::screen::MapRam;
use super::tables::PieceTables;
use super::{fire, particles};
use crate::pico8::math::p8_flr_i;
use supren_no_panic::no_panic;

/// `get_piece_bounds(p, a)` — `hot_wax.p8:1024-1042`.
#[no_panic]
pub fn get_piece_bounds(pieces: &PieceTables, p: i32, a: i32) -> (i32, i32, i32, i32) {
    let Some(d) = pieces.pieces.get(p as usize).copied().flatten() else {
        debug_assert!(false, "get_piece_bounds: undefined piece id {p}");
        return (0, 0, 0, 0);
    };
    let a = a.rem_euclid(4);
    let (xa, ya, xb, yb) = (
        i32::from(d.xa),
        i32::from(d.ya),
        i32::from(d.xb),
        i32::from(d.yb),
    );
    match a {
        1 => (3 - yb, xa, 3 - ya, xb),
        2 => (3 - xb, 3 - yb, 3 - xa, 3 - ya),
        3 => (ya, 3 - xb, yb, 3 - xa),
        // `a.rem_euclid(4)` is 0..=3, so this is rotation 0.
        _ => (xa, ya, xb, yb),
    }
}

/// `get_piece_pt(p, a, xx, yy)` — `hot_wax.p8:1044-1073`. Reads the
/// piece's raw 4×4 definition block from map rows 0-3 (`mget`, not
/// `bget` — this is cart-authored piece data, not the live board), and
/// returns the tile id offset by rotation `a` (`tl+a`), matching the 4
/// rotation variants `init_pieces` built into `TILES`.
#[no_panic]
pub fn get_piece_pt(pieces: &PieceTables, map: &MapRam, p: i32, a: i32, xx: i32, yy: i32) -> i32 {
    let _ = pieces; // bounds not needed here; kept as a parameter to mirror the source's `local d=PIECES[p]` (unused in get_piece_pt itself, present for signature symmetry with get_piece_bounds)
    let a = a.rem_euclid(4);
    let (mx, my) = match a {
        1 => (yy, 3 - xx),
        2 => (3 - xx, 3 - yy),
        3 => (3 - yy, xx),
        // `a.rem_euclid(4)` is 0..=3, so this is rotation 0.
        _ => (xx, yy),
    };
    if !(0..=3).contains(&mx) || !(0..=3).contains(&my) {
        return 0;
    }
    let tl = map.mget(p * 4 + mx, my);
    if tl == 0 {
        return 0;
    }
    tl + a
}

/// `timer()` — `hot_wax.p8:428-431`.
#[no_panic]
pub fn timer(game: &mut HotWaxGame) {
    game.player.tim = 32.0 / (1.0 + game.player.lvl as f32 * 0.25);
}

/// `check_move(dx,dy,da,rec)` — `hot_wax.p8:275-311`. Returns `(ok,
/// ddx)`: `ddx` is the wall-kick shift the caller should also apply to
/// `player.x` (0 when no kick applies), replacing Lua's `res,ddx` /
/// `ddx or 0` pair.
///
/// `local d = PIECES[pce]` in the source (`hot_wax.p8:278`) is computed
/// but never read — `get_piece_bounds` re-fetches it internally — so
/// it's not ported; a dead local, not an omission.
#[no_panic]
pub fn check_move(game: &HotWaxGame, dx: i32, dy: i32, da: i32, rec: bool) -> (bool, i32) {
    let pce = game.player.cur;
    let a = (game.player.a + da).rem_euclid(4);
    let x0 = game.player.x + dx;
    let y0 = game.player.y + dy;

    let (xa, ya, xb, yb) = get_piece_bounds(&game.pieces, pce, a);
    let cx = p8_flr_i(-((xa + xb) as f32) * 0.5);
    let cy = p8_flr_i(-((ya + yb) as f32) * 0.5);
    let x = x0 + cx;
    let y = y0 + cy;

    for yy in 0..4i32 {
        let my = y + yy;
        for xx in 0..4i32 {
            let tl = get_piece_pt(&game.pieces, &game.map_ram, pce, a, xx, yy);
            if tl != 0 {
                let mx = x + xx;
                // Written to match `my>=20 or mx<0 or mx>=9`
                // (hot_wax.p8:299) term-for-term rather than as
                // `!(0..9).contains(&mx)` — this whole function is
                // meant to be diffed against the source line-for-line.
                #[allow(clippy::manual_range_contains)]
                let off_board = my >= 20 || mx < 0 || mx >= 9;
                if off_board || game.map_ram.bget(mx, my) != 0 {
                    // nope() — hot_wax.p8:257-265: on rotation failure
                    // (not already a wall-kick attempt itself), try
                    // shifting one cell left, then right.
                    if da != 0 && !rec {
                        if check_move(game, -1, 0, da, true).0 {
                            return (true, -1);
                        }
                        if check_move(game, 1, 0, da, true).0 {
                            return (true, 1);
                        }
                        return (false, 0);
                    }
                    return (false, 0);
                }
            }
        }
    }
    (true, 0)
}

/// `check_lock()` — `hot_wax.p8:435-441`. `pip"0,1,0,true"` unpacks to
/// `check_move(0,1,0,true)` — `rec=true` here doesn't change behavior
/// (the wall-kick retry only ever triggers for `da~=0`, and this checks
/// `da=0`), but is ported literally rather than dropped.
#[no_panic]
pub fn check_lock(game: &mut HotWaxGame) {
    let (ok, _) = check_move(game, 0, 1, 0, true);
    game.locking = !ok;
    if game.locking {
        game.player.tim = game.player.tim.max(15.0);
    }
}

/// `attempt_move(dx,dy,da)` — `hot_wax.p8:236-269`.
#[no_panic]
pub fn attempt_move(game: &mut HotWaxGame, dx: i32, dy: i32, da: i32) {
    if dx + dy * 2 + da * 8 == 0 {
        return;
    }

    // Kept as nested `if`s (not `dx != 0 && check_move(...)`) matching
    // `hot_wax.p8:240-245`'s own nesting — each `if` here corresponds to
    // exactly one source line, including the `else` branches below.
    #[allow(clippy::collapsible_if)]
    if dx != 0 {
        if check_move(game, dx, 0, 0, false).0 {
            game.player.x += dx;
            game.pending_sfx = Some(8);
        } else {
            game.pending_sfx = Some(9);
        }
    }

    if da != 0 {
        let (ok, ddx) = check_move(game, 0, 0, da, false);
        if ok {
            game.player.a += da;
            game.player.x += ddx;
            game.pending_sfx = Some(if game.player.cur != 0 { 6 } else { 0 });
        } else {
            game.pending_sfx = Some(9);
        }
    }

    if dy != 0 {
        if check_move(game, 0, 1, 0, false).0 {
            let can_full_move = check_move(game, 0, dy, 0, false).0;
            game.player.y += if can_full_move { dy } else { 1 };
            timer(game);
        } else {
            let pow = if game.dropping { 4.0 } else { 0.0 };
            game.camera.push(-0.25, pow);
            super::game::end_turn(game);
        }
    }

    check_lock(game);
}

/// `place(p)` — `hot_wax.p8:313-364`. Always called on `player` — the
/// source never calls it with anything else.
///
/// Returns `!over`. `over` is only ever set by `if (yy<0) then
/// over=true end` (`hot_wax.p8:337`) inside a `for yy=0,3` loop — `yy`
/// never goes negative, so that condition is provably unreachable and
/// `over` is always `false`. Hardcoded rather than literally translated:
/// reproducing an unreachable check as unreachable code in the port too
/// would just be confusing dead code, not added fidelity.
#[no_panic]
pub fn place(game: &mut HotWaxGame) -> bool {
    let pce = game.player.cur;
    let a = game.player.a;
    let mut x = game.player.x;
    let mut y = game.player.y;

    if pce == 0 {
        let n = fire::spread_fire(game, game.player.x, game.player.y, 0.0, false);
        game.pending_sfx = Some(if n > 0 { 12 } else { 15 });
        return true;
    }

    game.pending_sfx = Some(if game.dropping { 7 } else { 11 });

    let (xa, ya, xb, yb) = get_piece_bounds(&game.pieces, pce, a);
    x += p8_flr_i(-((xa + xb) as f32) * 0.5);
    y += p8_flr_i(-((ya + yb) as f32) * 0.5);

    let over = false; // see this function's own doc comment

    let g = game.get_gn();
    let mut n = 0i32;
    // Stands in for `hot_wax.p8:326`'s `lst[my*9+mx]=tl` Lua table,
    // iterated afterward for `catch_fire` — fixed capacity since a piece
    // occupies at most a 4x4 = 16-cell block.
    let mut lst: [(i32, i32, i32); 16] = [(0, 0, 0); 16];
    let mut lst_len = 0usize;

    for yy in 0..4i32 {
        let my = y + yy;
        for xx in 0..4i32 {
            let tl = get_piece_pt(&game.pieces, &game.map_ram, pce, a, xx, yy);
            if tl != 0 {
                let mx = x + xx;
                game.map_ram.bset(mx, my, tl);
                game.map_ram.gset(mx, my, g);
                if let Some(slot) = lst.get_mut(lst_len) {
                    *slot = (mx, my, tl);
                    lst_len += 1;
                }
                n += 1;

                let bl = game.map_ram.gget(mx, my + 1);
                if my == 19 || (bl != 0 && bl != g) {
                    // Compute the rng-derived count before calling
                    // dust_clouds, which needs `&mut game` as a whole —
                    // can't interleave a `&mut game.rng` borrow inside
                    // that call's argument list.
                    let cloud_n = 2 + irnd(&mut game.rng, 2.0);
                    particles::dust_clouds(
                        game,
                        (8 + mx * 8) as f32,
                        (my * 6 + 5) as f32,
                        8.0,
                        0.0,
                        cloud_n,
                    );
                }
            }
        }
    }

    for &(mx, my, tl) in lst.iter().take(lst_len) {
        fire::catch_fire(game, mx, my, tl);
    }

    if let Some(count) = game.gpn.get_mut(g as usize) {
        *count = n;
    }

    fire::check_snuf(game);

    !over
}

/// `new_piece(p)` — `hot_wax.p8:371-427`.
#[no_panic]
pub fn new_piece(game: &mut HotWaxGame) {
    let piece_max = game.pieces.lua_len(); // #PIECES (8 for the current cart)

    game.player.cur = match game.player.nxt {
        Some(v) => v,
        None => irnd(&mut game.rng, (piece_max - 1) as f32) + 1,
    };
    game.player.a = match game.player.nxta {
        Some(v) => v,
        None => irnd(&mut game.rng, 4.0),
    };

    game.player.nxtfire = Some(game.player.nxtfire.unwrap_or(6) - 1);
    game.player.nxtbomb = Some(game.player.nxtbomb.unwrap_or(20) - 1);

    if game.player.nxtfire == Some(1) {
        game.player.nxt = Some(0);
    } else if game.player.nxtbomb == Some(1) {
        game.player.nxt = Some(piece_max);
        game.player.nxta = Some(0);
    } else {
        let mut nxt = irnd(&mut game.rng, (piece_max - 1) as f32) + 1;
        if nxt == game.player.cur {
            // NES Tetris style baby (hot_wax.p8:414) — reroll once if
            // the next piece would repeat the current one.
            nxt = irnd(&mut game.rng, (piece_max - 1) as f32) + 1;
        }
        game.player.nxt = Some(nxt);
        game.player.nxta = Some(irnd(&mut game.rng, 4.0));
    }

    if game.player.cur == 0 {
        game.player.nxtfire = Some(5 + game.player.lvl / 2);
    } else if game.player.cur == piece_max {
        game.player.nxtbomb = Some(20);
    }
    if game.player.nxtbomb == game.player.nxtfire {
        game.player.nxtfire = game.player.nxtfire.map(|v| v + 1);
    }

    let (xa, ya, xb, yb) = get_piece_bounds(&game.pieces, game.player.cur, game.player.a);
    // `dx` (hot_wax.p8:409's `local dx,dy=...`) is computed but never
    // used — `p.x,p.y = 4,-yy-dy` (hot_wax.p8:417) only consumes `dy`.
    // Dead in the source too; ported for structural fidelity anyway.
    let _dx = p8_flr_i(-((xa + xb) as f32) * 0.5);
    let dy = p8_flr_i(-((ya + yb) as f32) * 0.5);

    let mut yy_found: Option<i32> = None;
    'outer: for y in 0..4i32 {
        for x in 0..4i32 {
            if get_piece_pt(
                &game.pieces,
                &game.map_ram,
                game.player.cur,
                game.player.a,
                x,
                y,
            ) != 0
            {
                yy_found = Some(y);
                break 'outer;
            }
        }
    }
    // Real Lua would error indexing `yy` (nil) below if no cell were
    // ever found — can't happen for a piece with a real `PieceDef`
    // (see tables.rs's init_pieces: a def only exists when at least one
    // nonzero cell was scanned, and rotation is a bijection over the
    // same 4x4 grid). Falling back to 0 instead of panicking is a
    // harmless safety net for a case that provably can't occur with
    // valid piece data, not an intentional behavior change.
    let yy = yy_found.unwrap_or(0);
    game.player.x = 4;
    game.player.y = -yy - dy;

    timer(game);

    while !check_move(game, 0, 0, 0, false).0 {
        game.player.y -= 1;
        if game.game_over.is_none() {
            game.game_over = Some(game.t);
            game.pending_music = Some(3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hot_wax::data;
    use crate::hot_wax::screen::SpriteFlagsRam;
    use crate::hot_wax::tables::ColorTables;

    fn fresh_game() -> HotWaxGame {
        let map = MapRam::from_rom(data::MAP_ROM);
        let flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let circles = super::super::tables::CircleTables::build(
            &colors.lit,
            &mut crate::hot_wax::screen::IndexedFb::new(),
        );
        let mut flags_for_pieces = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let pieces =
            super::super::tables::init_pieces(&map, &mut flags_for_pieces, data::GFX_DATA, &colors);
        HotWaxGame::new(map, flags, colors, circles, pieces, 1)
    }

    #[test]
    fn new_game_spawns_a_valid_playable_piece() {
        let game = fresh_game();
        // new_piece runs once during HotWaxGame::new (via init_game ->
        // new_turn) — cur must be a normal piece (1..=lua_len-1), not the
        // fire piece (0) or the bomb (lua_len), since p.nxt starts nil.
        let max = game.pieces.lua_len();
        assert!(game.player.cur >= 1 && game.player.cur < max);
        assert!(
            game.game_over.is_none(),
            "fresh board must not game-over on first spawn"
        );
    }

    #[test]
    fn get_piece_bounds_rotation_0_is_identity() {
        let game = fresh_game();
        let p = game.player.cur;
        let d = game.pieces.pieces[p as usize].unwrap();
        assert_eq!(
            get_piece_bounds(&game.pieces, p, 0),
            (
                i32::from(d.xa),
                i32::from(d.ya),
                i32::from(d.xb),
                i32::from(d.yb)
            )
        );
    }

    #[test]
    fn get_piece_bounds_is_periodic_mod_4() {
        let game = fresh_game();
        let p = game.player.cur;
        assert_eq!(
            get_piece_bounds(&game.pieces, p, 0),
            get_piece_bounds(&game.pieces, p, 4)
        );
        assert_eq!(
            get_piece_bounds(&game.pieces, p, 1),
            get_piece_bounds(&game.pieces, p, -3)
        );
    }

    #[test]
    fn check_move_rejects_moving_off_the_left_edge() {
        let mut game = fresh_game();
        game.player.x = -10;
        // Far off-board must fail outright (no wall kick can reach
        // anywhere legal from here).
        assert!(!check_move(&game, 0, 0, 0, false).0);
    }

    #[test]
    fn attempt_move_left_right_moves_player_when_legal() {
        let mut game = fresh_game();
        let x0 = game.player.x;
        attempt_move(&mut game, 1, 0, 0);
        assert_eq!(game.player.x, x0 + 1);
        attempt_move(&mut game, -1, 0, 0);
        assert_eq!(game.player.x, x0);
    }

    #[test]
    fn attempt_move_down_past_the_floor_ends_the_turn() {
        let mut game = fresh_game();
        game.playing = true;
        // Drive the piece all the way to the floor.
        for _ in 0..25 {
            if !game.playing {
                break;
            }
            attempt_move(&mut game, 0, 1, 0);
        }
        // end_turn() must have fired: bombing=true, playing/burning/
        // dropping cleared (see game.rs's end_turn doc comment).
        assert!(game.bombing);
        assert!(!game.playing);
    }

    #[test]
    fn place_writes_the_piece_into_the_board_and_registers_a_group() {
        let mut game = fresh_game();
        // Force a known, empty-board placement at a fixed cell.
        game.player.x = 0;
        game.player.y = 0;
        let before_group = game.gpn.iter().filter(|&&n| n != 0).count();
        place(&mut game);
        let after_group = game.gpn.iter().filter(|&&n| n != 0).count();
        assert_eq!(
            after_group,
            before_group + 1,
            "place() must register exactly one new group"
        );
        // At least one board cell in the piece's footprint must now be set.
        let any_set = (0..4).any(|yy| (0..4).any(|xx| game.map_ram.bget(xx, yy) != 0));
        assert!(any_set, "place() must have written at least one board tile");
    }

    #[test]
    fn new_piece_never_repeats_current_as_next_when_avoidable() {
        let mut game = fresh_game();
        // With more than one normal piece available, nxt must differ
        // from cur (the "NES Tetris style" reroll, hot_wax.p8:414) —
        // run several spawns to make a false pass by luck unlikely.
        for _ in 0..50 {
            new_piece(&mut game);
            if let Some(nxt) = game.player.nxt {
                // nxt can legitimately equal cur only via the fire/bomb
                // special-case branches, which don't reroll — skip those.
                let is_special = game.player.nxtfire == Some(0) || game.player.nxtbomb == Some(0);
                if !is_special {
                    assert_ne!(nxt, game.player.cur);
                }
            }
        }
    }
}
