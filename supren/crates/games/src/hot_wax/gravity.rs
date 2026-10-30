/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Connected-group gravity — `update_gravity` (`hot_wax.p8:804-1021`).
//!
//! Three flood fills, each a `local function ... local function
//! recurs(x,y) ... end` pair in the source, recursing over a connected
//! group (cells sharing a group id from `gset`/`gget`, map columns
//! 16-24): `count_group` (re-derives a group's true size), `check_group`
//! (is this group resting on something, anywhere along its connected
//! shape?), `drop_group` (actually shifts a falling group down one row).
//!
//! Ported as explicit stacks (max board size is 180 cells, so recursion
//! depth was never actually unbounded, just inconvenient on a `no_std`
//! target with a small stack). Each stack marks a cell as "queued" the
//! moment it's pushed, not when popped — unlike the source's recursion,
//! which can call itself on the same cell multiple times before any of
//! those calls returns (Lua's `checked[i]=true` happens *inside* each
//! call, so several already-launched sibling calls can still be
//! in-flight for the same cell). This changes traversal order but not
//! any of the three functions' final results: `count_group`'s visited
//! set, `check_group`'s safe/unsafe verdict, and `drop_group`'s
//! collected cell/drop-edge sets are all "what's reachable from here"
//! queries over a static (mid-call) board — invariant to which order a
//! flood fill visits a fixed connected component in, not accumulations
//! where order would matter.

use super::game::{BOARD_CELLS, BOARD_H, BOARD_W, DIRS, HotWaxGame, irnd};
use super::screen::MapRam;
use super::{fire, particles};
use supren_no_panic::no_panic;

/// Board rows the flood fills need to represent, one wider than
/// `BOARD_H` (20) so `count_group`'s `y>=20` off-board check has a real
/// row to land on rather than needing a separate out-of-array special
/// case.
const GRAV_ROWS: i32 = BOARD_H + 1;
const GRAV_CELLS: usize = (BOARD_W * GRAV_ROWS) as usize;

/// Reusable gravity workspace.
///
/// Keep board-sized buffers out of `update_gravity`'s task stack. Explosions
/// commonly enter gravity with renderer locals still live; putting this
/// workspace in `HotWaxGame` prevents that combination from exhausting the
/// 16 KB display-task stack.
pub struct GravityScratch {
    queued: [bool; GRAV_CELLS],
    stack: [u8; GRAV_CELLS],
    visited: [bool; BOARD_CELLS],
    drop_edge: [bool; BOARD_CELLS],
}

impl GravityScratch {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            queued: [false; GRAV_CELLS],
            stack: [0; GRAV_CELLS],
            visited: [false; BOARD_CELLS],
            drop_edge: [false; BOARD_CELLS],
        }
    }
}

impl Default for GravityScratch {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
#[no_panic]
fn grav_idx(x: i32, y: i32) -> Option<usize> {
    if (0..BOARD_W).contains(&x) && (0..GRAV_ROWS).contains(&y) {
        Some((y * BOARD_W + x) as usize)
    } else {
        None
    }
}

/// `count(x,y,g)` — `hot_wax.p8:815-841`. Flood-fills group `g` from
/// `(x0,y0)`, returning how many cells actually belong to it and which
/// ones (as a per-board-index membership map — `hot_wax.p8:817`'s `lst`).
#[no_panic]
fn count_group(
    map: &MapRam,
    scratch: &mut GravityScratch,
    x0: i32,
    y0: i32,
    g: i32,
) -> (i32, [bool; BOARD_CELLS]) {
    scratch.queued.fill(false);
    scratch.visited.fill(false);
    let mut sp = 0usize;

    if let Some(i0) = grav_idx(x0, y0) {
        scratch.queued[i0] = true;
        scratch.stack[0] = i0 as u8;
        sp = 1;
    }

    let mut n = 0i32;
    while sp > 0 {
        sp -= 1;
        let Some(&cell) = scratch.stack.get(sp) else {
            break;
        };
        let cell = cell as usize;
        let x = (cell % BOARD_W as usize) as i32;
        let y = (cell / BOARD_W as usize) as i32;
        if map.gget(x, y) != g {
            continue;
        }
        if y >= BOARD_H {
            continue;
        }
        n += 1;
        scratch.visited[(y * BOARD_W + x) as usize] = true;

        for &(dx, dy) in &DIRS {
            if let Some(ni) = grav_idx(x - dx, y - dy)
                && !scratch.queued[ni]
            {
                scratch.queued[ni] = true;
                if let Some(slot) = scratch.stack.get_mut(sp) {
                    *slot = ni as u8;
                    sp += 1;
                }
            }
        }
    }
    (n, scratch.visited)
}

/// `check(x,y,g)` — `hot_wax.p8:868-895`. Is any cell of group `g`
/// reachable from `(x0,y0)` resting on the floor (`y>=19`) or on top of
/// a different, occupied group?
#[no_panic]
fn check_group(map: &MapRam, scratch: &mut GravityScratch, x0: i32, y0: i32, g: i32) -> bool {
    scratch.queued.fill(false);
    let mut sp = 0usize;

    if let Some(i0) = grav_idx(x0, y0) {
        scratch.queued[i0] = true;
        scratch.stack[0] = i0 as u8;
        sp = 1;
    }

    while sp > 0 {
        sp -= 1;
        let Some(&cell) = scratch.stack.get(sp) else {
            break;
        };
        let cell = cell as usize;
        let x = (cell % BOARD_W as usize) as i32;
        let y = (cell / BOARD_W as usize) as i32;
        if map.gget(x, y) != g {
            continue;
        }
        if y >= BOARD_H - 1 {
            return true;
        }
        let below = map.gget(x, y + 1);
        if below != 0 && below != g {
            return true;
        }
        for &(dx, dy) in &DIRS {
            if let Some(ni) = grav_idx(x - dx, y - dy)
                && !scratch.queued[ni]
            {
                scratch.queued[ni] = true;
                if let Some(slot) = scratch.stack.get_mut(sp) {
                    *slot = ni as u8;
                    sp += 1;
                }
            }
        }
    }
    false
}

/// `drop(x,y,g)` — `hot_wax.p8:897-964`. Shifts every cell of group `g`
/// down exactly one row, restoring each cell's `BURNIN` entry at its new
/// position. `check_group` only ever calls this for a group with no cell
/// at row 19 (row 19 alone is always "safe"), so the shifted rows never
/// exceed row 19 — the `grav_idx` bounds checks below are a defensive
/// net for that invariant, not something expected to ever trigger.
#[no_panic]
fn drop_group(game: &mut HotWaxGame, x0: i32, y0: i32, g: i32) {
    game.gravity.queued.fill(false);
    game.gravity.drop_edge.fill(false);
    // Reuse existing per-board buffers. No fire snapshot is active during
    // gravity, and gravdrop is consumed immediately after final landing.
    game.gravdrop.fill(None);
    game.fire_snapshot.fill(None);
    let mut sp = 0usize;
    if let Some(i0) = grav_idx(x0, y0) {
        game.gravity.queued[i0] = true;
        game.gravity.stack[0] = i0 as u8;
        sp = 1;
    }

    while sp > 0 {
        sp -= 1;
        let Some(&cell) = game.gravity.stack.get(sp) else {
            break;
        };
        let cell = cell as usize;
        let x = (cell % BOARD_W as usize) as i32;
        let y = (cell / BOARD_W as usize) as i32;
        if game.map_ram.gget(x, y) != g {
            continue;
        }
        let idx = (y * BOARD_W + x) as usize;
        if let Some(drop) = game.gravdrop.get_mut(idx) {
            *drop = Some(game.map_ram.bget(x, y));
        }
        if game.map_ram.gget(x, y + 1) == 0
            && let Some(edge) = game.gravity.drop_edge.get_mut(idx)
        {
            *edge = true;
        }
        for &(dx, dy) in &DIRS {
            if let Some(ni) = grav_idx(x - dx, y - dy)
                && !game.gravity.queued[ni]
            {
                game.gravity.queued[ni] = true;
                if let Some(slot) = game.gravity.stack.get_mut(sp) {
                    *slot = ni as u8;
                    sp += 1;
                }
            }
        }
    }

    // `far` measures how many empty rows sit below each drop-edge cell,
    // but is only ever used to derive `final` — the actual movement is
    // always exactly one row (`hot_wax.p8:923-924`: `far=1` immediately
    // overwrites the computed value). This animates a multi-row fall as
    // one row per `update_gravity()` call; `final` is true only once the
    // group is about to come to rest this step.
    let mut far = 99i32;
    for (i, &is_drop_edge) in game.gravity.drop_edge.iter().enumerate() {
        if !is_drop_edge {
            continue;
        }
        let x = (i % BOARD_W as usize) as i32;
        let mut y = (i / BOARD_W as usize) as i32 + 1;
        let mut f = 1i32;
        while y < BOARD_H - 1 {
            let below = game.map_ram.gget(x, y + 1);
            if below != 0 && below != g {
                break;
            }
            f += 1;
            y += 1;
        }
        far = far.min(f);
    }
    let final_drop = far == 1;
    let far = 1i32;

    for (i, tl) in game.gravdrop.iter().enumerate() {
        if tl.is_none() {
            continue;
        }
        let x = (i % BOARD_W as usize) as i32;
        let y = (i / BOARD_W as usize) as i32;
        game.fire_snapshot[i] = game.burnin[i];
        game.burnin[i] = None;
        game.map_ram.bset(x, y, 0);
        game.map_ram.gset(x, y, 0);
    }

    // Move bottom-to-top because gravdrop doubles as source and destination.
    // Every destination index is already processed before it is overwritten.
    for i in (0..BOARD_CELLS).rev() {
        let Some(tl) = game.gravdrop[i].take() else {
            continue;
        };
        let x = (i % BOARD_W as usize) as i32;
        let y = (i / BOARD_W as usize) as i32 + far;
        game.map_ram.bset(x, y, tl);
        game.map_ram.gset(x, y, g);
        let Some(ni) = grav_idx(x, y).filter(|&n| n < BOARD_CELLS) else {
            continue;
        };
        game.burnin[ni] = game.fire_snapshot[i];

        if final_drop {
            game.gravdrop[ni] = Some(tl);
            if game.gravity.drop_edge[i] {
                let cloud_n = 2 + irnd(&mut game.rng, 2.0);
                particles::dust_clouds(
                    game,
                    (8 + x * 8) as f32,
                    (y * 6 + 5) as f32,
                    8.0,
                    0.0,
                    cloud_n,
                );
            }
        }
    }

    if final_drop {
        game.camera.add_shake(1.5, &mut game.rng);
        fire::check_snuf(game);
        fire::check_catch(game);
    }
}

/// `update_gravity()` — `hot_wax.p8:804-1021`. Re-verifies group
/// integrity (a burn can split a group into disconnected pieces), then
/// scans bottom-to-top for the first group resting on nothing, drops it
/// one row, and returns `true` — or returns `false` once nothing needs
/// to move.
#[no_panic]
pub fn update_gravity(game: &mut HotWaxGame) -> bool {
    // "verify g integrity" (hot_wax.p8:806-864). `verify_done` is
    // indexed by *group id*, not board position — `done[0]=true` so
    // empty cells are always skipped.
    let mut verify_done = [false; BOARD_CELLS + 1];
    verify_done[0] = true;

    for y in (0..BOARD_H).rev() {
        for x in 0..BOARD_W {
            let mut g = game.map_ram.gget(x, y);
            if verify_done.get(g as usize).is_none_or(|&done| done) {
                continue;
            }
            let (n, visited) = count_group(&game.map_ram, &mut game.gravity, x, y, g);
            if game.gpn.get(g as usize).is_some_and(|&count| n < count) {
                let ng = game.get_gn();
                if let Some(count) = game.gpn.get_mut(ng as usize) {
                    *count = n;
                }
                if let Some(count) = game.gpn.get_mut(g as usize) {
                    *count -= n;
                }
                for (i, &was_visited) in visited.iter().enumerate() {
                    if was_visited {
                        let vx = (i % BOARD_W as usize) as i32;
                        let vy = (i / BOARD_W as usize) as i32;
                        game.map_ram.gset(vx, vy, ng);
                    }
                }
                g = ng;
            }
            if let Some(done) = verify_done.get_mut(g as usize) {
                *done = true;
            }
        }
    }

    // Main scan (hot_wax.p8:992-1021). Also indexed by group id.
    let mut done = [false; BOARD_CELLS + 1];
    done[0] = true;
    for x in 0..BOARD_W {
        let tl = game.map_ram.gget(x, BOARD_H - 1);
        if tl != 0
            && let Some(done) = done.get_mut(tl as usize)
        {
            *done = true;
        }
    }

    for y in (0..BOARD_H - 1).rev() {
        for x in 0..BOARD_W {
            let tl = game.map_ram.gget(x, y);
            if done.get(tl as usize).is_none_or(|&done| done) {
                continue;
            }
            if game.map_ram.gget(x, y + 1) == 0 {
                if !check_group(&game.map_ram, &mut game.gravity, x, y, tl) {
                    drop_group(game, x, y, tl);
                    return true;
                }
            } else {
                done[tl as usize] = true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hot_wax::data;
    use crate::hot_wax::game::BurnCell;
    use crate::hot_wax::screen::{MapRam, SpriteFlagsRam};
    use crate::hot_wax::tables::{CircleTables, ColorTables, init_pieces};

    fn fresh_game() -> HotWaxGame {
        let map = MapRam::from_rom(data::MAP_ROM);
        let flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let circles =
            CircleTables::build(&colors.lit, &mut crate::hot_wax::screen::IndexedFb::new());
        let mut flags_for_pieces = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let pieces = init_pieces(&map, &mut flags_for_pieces, data::GFX_DATA, &colors);
        let mut game = HotWaxGame::new(map, flags, colors, circles, pieces, 1);
        // Start every test from an empty board and no groups — the real
        // cart ROM's leftover debris (see the port plan's board-clear
        // note) and the two preset BURNIN entries are irrelevant noise
        // for these tests and would otherwise interact unpredictably.
        for y in 0..BOARD_H {
            for x in 0..BOARD_W {
                game.map_ram.bset(x, y, 0);
                game.map_ram.gset(x, y, 0);
            }
        }
        game.burnin = [None; BOARD_CELLS];
        game.gpn = [0; BOARD_CELLS + 1];
        game
    }

    fn place_group(game: &mut HotWaxGame, cells: &[(i32, i32)], g: i32, tile: i32) {
        for &(x, y) in cells {
            game.map_ram.bset(x, y, tile);
            game.map_ram.gset(x, y, g);
        }
        game.gpn[g as usize] = cells.len() as i32;
    }

    #[test]
    fn count_group_finds_every_connected_cell() {
        let mut game = fresh_game();
        place_group(&mut game, &[(2, 5), (3, 5), (2, 6)], 3, 9);
        let (n, visited) = count_group(&game.map_ram, &mut game.gravity, 2, 5, 3);
        assert_eq!(n, 3);
        assert!(visited[5 * 9 + 2]);
        assert!(visited[5 * 9 + 3]);
        assert!(visited[6 * 9 + 2]);
    }

    #[test]
    fn count_group_does_not_cross_into_a_different_group() {
        let mut game = fresh_game();
        place_group(&mut game, &[(2, 5)], 3, 9);
        place_group(&mut game, &[(3, 5)], 4, 9);
        let (n, _) = count_group(&game.map_ram, &mut game.gravity, 2, 5, 3);
        assert_eq!(n, 1);
    }

    #[test]
    fn check_group_is_safe_on_the_floor() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 19)], 3, 9);
        assert!(check_group(&game.map_ram, &mut game.gravity, 4, 19, 3));
    }

    #[test]
    fn check_group_is_safe_resting_on_another_group() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 10)], 3, 9);
        place_group(&mut game, &[(4, 11)], 7, 9); // different group directly below
        assert!(check_group(&game.map_ram, &mut game.gravity, 4, 10, 3));
    }

    #[test]
    fn check_group_is_unsafe_floating_over_empty_space() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 10)], 3, 9);
        assert!(!check_group(&game.map_ram, &mut game.gravity, 4, 10, 3));
    }

    #[test]
    fn check_group_is_safe_via_a_connected_neighbor_touching_ground() {
        let mut game = fresh_game();
        // A vertical strip: (4,10) floats, but its connected neighbor
        // (4,19) touches the floor.
        let cells: [(i32, i32); 10] = core::array::from_fn(|i| (4, 10 + i as i32));
        place_group(&mut game, &cells, 3, 9);
        assert!(check_group(&game.map_ram, &mut game.gravity, 4, 10, 3));
    }

    #[test]
    fn update_gravity_drops_an_unsupported_group_by_one_row() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 10)], 3, 9);
        let more = update_gravity(&mut game);
        assert!(more, "an unsupported group must report more work pending");
        assert_eq!(game.map_ram.bget(4, 10), 0);
        assert_eq!(game.map_ram.bget(4, 11), 9);
        assert_eq!(game.map_ram.gget(4, 11), 3);
    }

    #[test]
    fn update_gravity_settles_once_everything_rests() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 19)], 3, 9); // already on the floor
        let more = update_gravity(&mut game);
        assert!(!more, "nothing to drop -> settled");
    }

    #[test]
    fn update_gravity_moves_a_connected_shape_as_one_rigid_body() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 10), (5, 10)], 3, 9);
        update_gravity(&mut game);
        assert_eq!(game.map_ram.bget(4, 10), 0);
        assert_eq!(game.map_ram.bget(5, 10), 0);
        assert_eq!(game.map_ram.bget(4, 11), 9);
        assert_eq!(game.map_ram.bget(5, 11), 9);
    }

    #[test]
    fn update_gravity_stops_a_group_on_top_of_another() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 19)], 5, 9);
        place_group(&mut game, &[(4, 18)], 3, 9); // resting on group 5
        let more = update_gravity(&mut game);
        assert!(!more);
        assert_eq!(game.map_ram.bget(4, 18), 9, "must not have moved");
    }

    #[test]
    fn update_gravity_preserves_burnin_at_the_new_position() {
        let mut game = fresh_game();
        place_group(&mut game, &[(4, 10)], 3, 9);
        game.burnin[10 * 9 + 4] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(2.0), None, None, None]),
            new: false,
            caught: false,
        });
        update_gravity(&mut game);
        assert!(game.burnin[10 * 9 + 4].is_none());
        let moved = game.burnin[11 * 9 + 4].expect("BURNIN must follow the tile down");
        assert_eq!(moved.dirs.get(0), Some(2.0));
    }

    #[test]
    fn update_gravity_calls_catch_fire_via_gravdrop_only_on_final_landing() {
        // `gravdrop` is populated AND drained within the very same
        // `drop_group` call — `hot_wax.p8:960`'s `check_catch()` runs at
        // the end of `drop()` itself, and `check_catch` takes every
        // gravdrop entry immediately. So "was gravdrop populated on
        // final landing" isn't observable as leftover state after
        // `update_gravity()` returns — only through catch_fire's own
        // effect, which this test checks for instead (via a tile with a
        // real opening pointing at a pre-existing threat, the same setup
        // `fire::tests::catch_fire_adopts_an_existing_adjacent_threat`
        // uses directly).
        let mut game = fresh_game();
        game.flags_ram.fset(9, 0b0010); // opening facing DIRS[1]=(1,0)
        // Floating 2 rows above the floor: falls once (not final), then
        // again (final, lands on row 19).
        place_group(&mut game, &[(4, 17)], 3, 9);
        // Once landed at (4,19), tile 9's DIRS[1] opening puts the empty
        // space at (5,19). Checking j=3 (DIRS[3]=(0,1)) from there looks
        // at (5-0, 19-1) = (5,18) — a real cell (j=2 would go to
        // (5,20), off the bottom edge, since the tile lands on the last
        // row) — matching `catch_fire`'s own `xx,yy = ox-DIRS[j]` scan.
        game.burnin[18 * 9 + 5] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, None, None, Some(7.0)]),
            new: false,
            caught: false,
        });

        let r1 = update_gravity(&mut game); // 17 -> 18, not final
        assert_eq!(
            (r1, game.map_ram.bget(4, 17), game.map_ram.bget(4, 18)),
            (true, 0, 9),
            "after call 1"
        );
        assert!(
            game.burnin[19 * 9 + 4].is_none(),
            "catch_fire must not have run yet before final landing"
        );

        let r2 = update_gravity(&mut game); // 18 -> 19, final
        assert_eq!(
            (
                r2,
                game.map_ram.bget(4, 18),
                game.map_ram.bget(4, 19),
                game.map_ram.gget(4, 19)
            ),
            (true, 0, 9, 3),
            "after call 2"
        );
        let landed = game.burnin[19 * 9 + 4]
            .expect("check_catch must have run catch_fire on the landed tile");
        assert!(landed.caught);
        assert_eq!(
            landed.dirs.get(1),
            Some(7.0),
            "adopted from the threat at (5,18) via j=3"
        );
    }

    #[test]
    fn update_gravity_splits_a_group_a_burn_disconnected() {
        let mut game = fresh_game();
        // Two separate 1-cell "islands" both tagged group 3, as if a
        // burn carved out the connection between them — GPN[3] still
        // says 2, but each island is only size 1.
        game.map_ram.bset(2, 19, 9);
        game.map_ram.gset(2, 19, 3);
        game.map_ram.bset(6, 19, 9);
        game.map_ram.gset(6, 19, 3);
        game.gpn[3] = 2;

        update_gravity(&mut game);

        // One of the two islands must have been relabeled to a new
        // group id, each now tracked with count 1.
        let g_left = game.map_ram.gget(2, 19);
        let g_right = game.map_ram.gget(6, 19);
        assert_ne!(
            g_left, g_right,
            "the two disconnected islands must end up in different groups"
        );
        assert_eq!(game.gpn[g_left as usize], 1);
        assert_eq!(game.gpn[g_right as usize], 1);
    }

    #[test]
    fn update_gravity_survives_dense_board_after_explosion() {
        let mut game = fresh_game();
        for y in 0..BOARD_H {
            for x in 0..BOARD_W {
                game.map_ram.bset(x, y, 1);
                game.map_ram.gset(x, y, 1);
            }
        }
        game.gpn[1] = BOARD_CELLS as i32;

        fire::boom(&mut game, 4, 10);
        while update_gravity(&mut game) {}

        assert!((0..BOARD_H).all(|y| {
            (0..BOARD_W).all(|x| game.map_ram.bget(x, y) == 0 || game.map_ram.gget(x, y) != 0)
        }));
    }

    #[test]
    fn falling_settles_roughly_twice_as_fast_after_halving_the_wait_pacing() {
        // Drives the real `update_game` dispatcher (not a hand-rolled
        // loop) through a single tile's full fall from the top row to
        // the floor, counting logic ticks to settle. Before halving
        // `wait` (hot_wax.p8:174's `0.05`, approved as a deliberate
        // deviation in `update_game`'s FALLING branch), this measured
        // 58 ticks for a 19-row fall -- only ~20 of which did any real
        // gravity computation, the rest pure `wait` countdown. Locks in
        // that the speedup is real, not just a comment.
        let mut game = fresh_game();
        game.map_ram.bset(4, 0, 9);
        game.map_ram.gset(4, 0, 3);
        game.gpn[3] = 1;
        game.title = false;
        // `fresh_game()` builds on `HotWaxGame::new()`, whose own
        // `init_game()` already set `playing=true` via `new_turn()` —
        // clear it (and the other dispatch flags `update_game` checks
        // ahead of `falling`) so the real dispatcher actually reaches
        // the FALLING branch instead of the PLAYING one.
        game.playing = false;
        game.dropping = false;
        game.bombing = false;
        game.burning = false;
        game.falling = true;

        let controls = crate::input::GameControls::default();
        let mut ticks = 0u32;
        while game.falling && ticks < 200 {
            ticks += 1;
            crate::hot_wax::game::update_game(&mut game, &controls);
        }
        assert!(!game.falling, "must settle within 200 ticks");
        assert!(
            ticks < 45,
            "expected roughly half of the previously-measured 58 ticks, got {ticks}"
        );
    }
}
