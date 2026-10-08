/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Board/piece/UI rendering and the top-level `draw_game` orchestration
//! — `draw_board`/`draw_fpiece`/`draw_stub` (`hot_wax.p8:1081-1225`),
//! `draw_ui` (`hot_wax.p8:1236-1523`), and `draw_game` plus `_draw()`'s
//! own screen-palette fade (`hot_wax.p8:44-208`). `add_score` (also
//! originally in the `draw_stub`/`draw_ui` source region) lives in
//! `game.rs` instead — see its own doc comment.
//!
//! # `draw_ui`'s three moved side effects
//!
//! `hot_wax.p8:1259-1487`'s `draw_ui` — called from `_draw()`, not
//! `_update()` — does three things a pure render function can't:
//! `add_shake` (mutates the camera + spends RNG), `dset` (writes a new
//! high score to `cartdata`), and `run()` (restarts the cart on a
//! button press). This host's `prepare_draw(&mut self)` has no
//! `GameData`/controls access at all — only `tick(&mut self, now_ms,
//! data)` does — so all three moved there
//! (`HotWaxLive::update_gameover_effects`/`maybe_save_final_score`/
//! `restart`), run once per logic frame right after `update_game`,
//! matching the source's one-`_update`-plus-one-`_draw`-per-real-frame
//! cadence. What stays here is pure: `draw_ui` takes `&HotWaxGame` (not
//! `&mut`) and the two f32 values (`ui_score`, `high_score_display`)
//! those moved functions computed. Unlike the source (which re-runs the
//! `dset` check on every frame `ui_score`'s reveal animation is still
//! climbing), `maybe_save_final_score` persists the final score exactly
//! once, immediately when `game_over` is set, rather than waiting on or
//! repeatedly polling during that purely cosmetic animation — see its
//! own doc comment.
//!
//! # The deferred GAMEOVER portal finale
//!
//! `hot_wax.p8:1444-1483`'s `if v>=1 and ti>2 then ... end` branch (only
//! reachable by a very high score — `v` is `min(qscore*.5+score/20000,
//! 1)`) pokes through a `DARK` lookup table that's providably always
//! empty (`hot_wax.p8:2160`'s `for i=0x8000,0x7fff do` never executes —
//! see the port plan) — indexing it would read `nil` where PICO-8
//! expects a number, crashing on real hardware. Per explicit product
//! decision, this port always takes the branch's `else` (the plain
//! "press to restart" prompt) instead of ever taking the `v>=1 and
//! ti>2` branch — behaviorally identical to the source for every player
//! who never reaches that score (the source also always takes `else`
//! for them), and a permanent simple restart prompt instead of the
//! portal animation for players who would have.

use super::fire::{self, GfxFlames, Wick, flame_at};
use super::game::{self, BOARD_CELLS, BOARD_W, HotWaxGame};
use super::particles;
use super::piece::get_piece_pt;
use super::screen::HotWaxScreen;
use super::screen::IndexedFb;
use crate::pico8::math::{p8_cos, p8_flr, p8_flr_i, p8_mid, p8_min, p8_modulo, p8_sin};
use supren_no_panic::no_panic;

/// `draw_board(x,y)` — `hot_wax.p8:1081-1103`. `spr()` truncates its
/// x/y like PICO-8 does, so the `0.5*cos(t*5)` jitter is resolved with
/// `p8_flr_i` before being handed to it, rather than kept fractional.
///
/// Unlike `draw_map_board`, this does *not* narrow its scan to the
/// camera-visible range — tried and reverted (see
/// `board_flame_registration_reaches_beyond_an_offscreen_tiles_own_pixels`):
/// `draw_stub`'s `flame_at` registrations here feed `draw_fire`'s glow,
/// whose radius reaches up to 32px beyond a flame's own tile, so a
/// board tile that's off-screen itself can still light up pixels that
/// are on-screen. "Off-screen" isn't a safe signal to skip a tile on
/// here, unlike the purely-decorative, no-side-effects `draw_map_board`.
#[no_panic]
pub fn draw_board(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    x: i32,
    y: i32,
) {
    let y = y - 2;
    for yy in 0..20i32 {
        for xx in 0..BOARD_W {
            let tl = game.map_ram.bget(xx, yy);
            if tl == 0 {
                continue;
            }
            let bx = x + xx * 8;
            let by = y + yy * 6;
            if tl < 0x10 && game.burnin[(yy * BOARD_W + xx) as usize].is_some() {
                if crate::pico8::math::p8_modulo(game.t, 1.0) < 0.5 {
                    for i in 0..16i32 {
                        screen.pal(i, game.colors.lit[i as usize] as i32);
                    }
                }
                let jx = crate::pico8::math::p8_flr_i(bx as f32 + 0.5 * p8_cos(game.t * 5.0));
                screen.spr(tl, jx, by, 1, 1, false, false);
                draw_stub(game, screen, flames, jx, by, xx, yy + 12, tl, true);
                for i in 0..16i32 {
                    screen.pal(i, i);
                }
            } else {
                screen.spr(tl, bx, by, 1, 1, false, false);
                draw_stub(game, screen, flames, bx, by, xx, yy + 12, tl, true);
            }
        }
    }
}

/// `draw_fpiece(n,x,y,a)` — `hot_wax.p8:1106-1134`.
#[no_panic]
pub fn draw_fpiece(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    n: i32,
    x: i32,
    y: i32,
    a: i32,
) {
    if n == 0 {
        if screen.nopal() {
            return; // "ignore outline draw" — hot_wax.p8:1109
        }
        flame_at(flames, x + 4, y + 3 - 2, 0.0, None);
        return;
    }

    let y = y - 2;
    let (xa, ya, xb, yb) = super::piece::get_piece_bounds(&game.pieces, n, a);
    let dx = crate::pico8::math::p8_flr_i(-((xa + xb) as f32) * 0.5);
    let dy = crate::pico8::math::p8_flr_i(-((ya + yb) as f32) * 0.5);

    for yy in 0..4i32 {
        for xx in 0..4i32 {
            let til = get_piece_pt(&game.pieces, &game.map_ram, n, a, xx, yy);
            if til == 0 {
                continue;
            }
            let xxx = x + (xx + dx) * 8;
            let yyy = y + (yy + dy) * 6;
            screen.spr(til, xxx, yyy, 1, 1, false, false);
            draw_stub(game, screen, flames, xxx, yyy, n * 4 + xx, yy, til, false);
        }
    }
}

/// `draw_stub(x,y,mx,my,til,burnin)` — `hot_wax.p8:1136-1220`. `mx,my`
/// are *map-space* coordinates: for a board tile (`burnin_flag=true`)
/// that's `(board_x, board_y+12)`, matching `draw_board`'s own call;
/// for a piece-preview tile it's `(piece_id*4+xx, yy)`, the raw 4×4
/// definition-block coordinates `get_piece_pt` itself reads.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn draw_stub(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    x: i32,
    y: i32,
    mx: i32,
    my: i32,
    til: i32,
    burnin_flag: bool,
) {
    let msk = game.flags_ram.fget_raw(til);
    // `--if not p then return end` is commented out in the source —
    // reaching here with no TILES entry would index `p.ca` on `nil` and
    // crash real PICO-8 too. Debug builds panic; firmware skips the tile.
    let Some(p) = game.pieces.tiles.get(til as usize).copied().flatten() else {
        debug_assert!(false, "draw_stub: tile {til} has no TILES entry");
        return;
    };
    let ca = p.ca as i32;
    if !screen.nopal() {
        screen.pal(6, ca);
        screen.pal(13, p.cb as i32);
        screen.pal(7, p.cc as i32);
    }
    let stb = p.stubs;
    let n = p.n as i32;
    let fp = p.flip_y;

    let burnin = if burnin_flag {
        let idx = (my - 12) * BOARD_W + mx;
        if (0..BOARD_CELLS as i32).contains(&idx) {
            game.burnin[idx as usize]
        } else {
            None
        }
    } else {
        None
    };

    let g = if my < 12 {
        0
    } else {
        game.map_ram.gget(mx, my - 12)
    };
    let pxx = mx % 4;
    let pyy = my;
    let pn = mx / 4;
    let pa = til % 4;

    // LEFT
    if msk & 0x1 != 0 {
        let empty = if my >= 12 {
            game.map_ram.mget(mx - 1, my) == 0
        } else {
            get_piece_pt(&game.pieces, &game.map_ram, pn, pa, pxx - 1, pyy) == 0
        };
        if empty {
            screen.spr(0x30, x - 5, y + stb[0] as i32, 1, 1, false, false);
            let wick = Wick {
                sprite: 0x38 + n,
                x: x - 7,
                y: y + stb[0] as i32 + 1,
                flip_x: false,
                flip_y: fp,
            };
            wick.draw(screen);
            if let Some(b) = burnin
                && let Some(v) = b.dirs.get(0)
            {
                flame_at(flames, x - 3, y + stb[0] as i32 + 4, v, Some(wick));
            }
        } else if g > 0 && game.map_ram.gget(mx - 1, my - 12) != g {
            screen.spr(0x3e, x - 5, y + stb[0] as i32, 1, 1, false, false);
        }
    }

    // RIGHT
    if msk & 0x2 != 0 {
        let empty = if my >= 12 {
            game.map_ram.mget(mx + 1, my) == 0
        } else {
            get_piece_pt(&game.pieces, &game.map_ram, pn, pa, pxx + 1, pyy) == 0
        };
        if empty {
            screen.spr(0x31, x + 5, y + stb[1] as i32, 1, 1, false, false);
            let wick = Wick {
                sprite: 0x38 + n,
                x: x + 7,
                y: y + stb[1] as i32 + 1,
                flip_x: true,
                flip_y: fp,
            };
            wick.draw(screen);
            if let Some(b) = burnin
                && let Some(v) = b.dirs.get(1)
            {
                flame_at(flames, x + 11, y + stb[1] as i32 + 4, v, Some(wick));
            }
        } else if g > 0 && game.map_ram.gget(mx + 1, my - 12) != g {
            screen.spr(0x3f, x + 5, y + stb[1] as i32, 1, 1, false, false);
        }
    }

    // UP — no group-boundary alternative sprite, unlike left/right.
    if msk & 0x4 != 0 {
        let empty = if my >= 12 {
            game.map_ram.mget(mx, my - 1) == 0
        } else {
            get_piece_pt(&game.pieces, &game.map_ram, pn, pa, pxx, pyy - 1) == 0
        };
        if empty {
            screen.spr(0x32, x + stb[2] as i32, y - 4, 1, 1, false, false);
            let wick = Wick {
                sprite: 0x34 + n,
                x: x + stb[2] as i32,
                y: y - 6,
                flip_x: fp,
                flip_y: false,
            };
            wick.draw(screen);
            if let Some(b) = burnin
                && let Some(v) = b.dirs.get(2)
            {
                flame_at(flames, x + stb[2] as i32 + 4, y - 3, v, Some(wick));
            }
        }
    }

    // DOWN — gated on `burnin` being present at all, unlike the other
    // three directions (hot_wax.p8:1216: `if burnin and msk&0x8~=0 and
    // ...`) — a real asymmetry in the source, not a typo to "fix".
    if burnin.is_some() && msk & 0x8 != 0 {
        let empty = if my >= 12 {
            game.map_ram.mget(mx, my + 1) == 0
        } else {
            get_piece_pt(&game.pieces, &game.map_ram, pn, pa, pxx, pyy + 1) == 0
        };
        if empty {
            screen.spr(0x33, x + stb[3] as i32, y + 5, 1, 1, false, false);
            let wick = Wick {
                sprite: 0x3c + (n % 2),
                x: x + stb[3] as i32,
                y: y + 7,
                flip_x: fp,
                flip_y: false,
            };
            wick.draw(screen);
            if let Some(b) = burnin
                && let Some(v) = b.dirs.get(3)
            {
                flame_at(flames, x + stb[3] as i32 + 4, y + 10, v, Some(wick));
            }
        }
    }

    if !screen.nopal() {
        screen.pal(7, 7);
        screen.pal(6, 6);
        screen.pal(13, 13);
    }
}

/// `bspr(dy,scl,dx,sx,sy,w,h)` — `hot_wax.p8:1877-1879`: a scaled,
/// center-anchored `sspr`. `flip_x`/`flip_y` aren't part of the source
/// signature (never passed at either of its two call sites) but
/// `sspr` needs them, so both are plain params here rather than always
/// `false`, for whichever future call site might need them.
#[allow(clippy::too_many_arguments)]
#[no_panic]
fn bspr(
    screen: &mut HotWaxScreen,
    dy: f32,
    scl: f32,
    dx: f32,
    sx: i32,
    sy: i32,
    w: i32,
    h: i32,
    flip_x: bool,
    flip_y: bool,
) {
    let dw = w as f32 * scl;
    let dh = h as f32 * scl;
    screen.sspr(
        sx,
        sy,
        w,
        h,
        p8_flr_i(dx - dw * 0.5),
        p8_flr_i(dy - dh * 0.5),
        p8_flr_i(dw),
        p8_flr_i(dh),
        flip_x,
        flip_y,
    );
}

/// `sprr(sp,x)` — `draw_ui`'s NEXT FIRE/BOMB local helper
/// (`hot_wax.p8:1251-1260`).
#[no_panic]
fn sprr(screen: &mut HotWaxScreen, sp: i32, x: i32) {
    screen.palt(1, true);
    screen.pal(7, 1);
    screen.spr(sp, x + 1, 49, 1, 1, false, false);
    screen.pal(7, 12);
    screen.spr(sp, x, 48, 1, 1, false, false);
    screen.palt(1, false);
    screen.pal(1, 1);
    screen.pal(7, 7);
}

/// `draw_ui`'s "MAP BOARD" section (`hot_wax.p8:1382-1393`) — a
/// decorative parallax background, unconditionally drawn every frame
/// regardless of game state. ROM data at these map coordinates is dense
/// (~400 of the full 26x24=624 cells are non-zero, measured against the
/// real cart), and most of those 624 cells land off the 128x128 canvas
/// after the active camera shift and would just get discarded
/// pixel-by-pixel inside `spr` — a real, always-on cost large enough to
/// starve other cooperatively-scheduled tasks (the mcp23017 poller) of
/// CPU time. Narrowing the loop bounds to the cells that can actually
/// land on screen *this frame*, given the current camera position,
/// skips that wasted work without changing a single visible pixel: it's
/// the same clip `spr`/`set_pixel` would have applied per-pixel, just
/// computed once up front instead of 8x8 times per skipped cell —
/// proven equivalent by `map_board_narrowed_bounds_match_full_range_scan`
/// rather than assumed from the arithmetic alone.
#[no_panic]
fn draw_map_board(game: &HotWaxGame, screen: &mut HotWaxScreen) {
    screen.palt(0, false);
    screen.palt(14, true);
    let (camx, camy) = game.camera.get();
    // Tile (xx,yy) draws at world position (xx*8, yy*8), which
    // `set_pixel` then maps to screen position (world - cam_x_field) =
    // (xx*8 + camx) since `draw_game` sets `cam_x_field = -camx` via
    // `camera(-camx,-camy)`. An 8px-wide tile is on screen when that
    // screen position falls in (-8, 128).
    let xx_lo = i32::max(-4, (-8 - camx).div_euclid(8));
    let xx_hi = i32::min(21, (127 - camx).div_euclid(8));
    let yy_lo = i32::max(-4, (-8 - camy).div_euclid(8));
    let yy_hi = i32::min(19, (127 - camy).div_euclid(8));
    for yy in yy_lo..=yy_hi {
        for xx in xx_lo..=xx_hi {
            let tl = game.map_ram.mget(100 + xx, 12 + yy);
            if tl != 0 {
                screen.spr(tl, xx * 8, yy * 8, 1, 1, false, false);
            }
        }
    }
}

pub struct MapBoardCache {
    fb: IndexedFb,
    camera: Option<(i32, i32)>,
}

impl MapBoardCache {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            fb: IndexedFb::new(),
            camera: None,
        }
    }

    /// Caller supplies aligned, writable, exclusively owned storage.
    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: initialize both fields without a full cached-frame temporary.
        unsafe {
            IndexedFb::init(core::ptr::addr_of_mut!((*destination).fb));
            core::ptr::addr_of_mut!((*destination).camera).write(None);
        }
    }

    #[no_panic]
    fn draw(&mut self, game: &HotWaxGame, screen: &mut HotWaxScreen) {
        let camera = game.camera.get();
        if self.camera != Some(camera) {
            self.fb.cls(14);
            let mut state = super::screen::HotWaxState::new();
            state.camera(-camera.0, -camera.1);
            let mut cached_screen =
                HotWaxScreen::new(&mut self.fb, &mut state, super::data::GFX_DATA);
            draw_map_board(game, &mut cached_screen);
            self.camera = Some(camera);
        }
        screen.palt(0, false);
        screen.palt(14, true);
        screen.fb.overlay_transparent(&self.fb, 14);
    }
}

impl Default for MapBoardCache {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `draw_ui()` — `hot_wax.p8:1236-1523`. See this module's doc comment
/// for `ui_score`/`high_score_display` (computed by `HotWaxLive::tick`,
/// not here) and the deferred GAMEOVER portal finale.
#[no_panic]
pub fn draw_ui(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    ui_score: f32,
    high_score_display: f32,
) {
    draw_ui_impl(game, screen, flames, ui_score, high_score_display, None);
}

#[no_panic]
fn draw_ui_impl(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    ui_score: f32,
    high_score_display: f32,
    mut map_cache: Option<&mut MapBoardCache>,
) {
    // SHADOW
    screen.fillp(Some(0xaaaa), false);
    screen.circfill(104, 40, 12, 1);
    screen.circfill(103, 40, 12, 1);
    screen.fillp(None, false);
    screen.circfill(104, 40, 8, 1);
    screen.circfill(103, 40, 8, 1);

    // NEXT FIRE / NEXT BOMB
    debug_assert!(
        game.player.nxtfire.is_some(),
        "nxtfire always set after init_game"
    );
    if let Some(nxtfire) = game.player.nxtfire
        && nxtfire <= 3
    {
        sprr(screen, 45, 112);
        sprr(screen, 0x20 + nxtfire, 106);
    }
    debug_assert!(
        game.player.nxtbomb.is_some(),
        "nxtbomb always set after init_game"
    );
    if let Some(nxtbomb) = game.player.nxtbomb
        && nxtbomb <= 3
    {
        sprr(screen, 46, 88);
        sprr(screen, 0x20 + nxtbomb, 95);
    }

    // DEMON
    let p = game.player.qscore as f32 * 5.0 + game.player.score as f32 / 2000.0;
    let n = p * 0.65 - 1.0 + 0.5 * p8_cos(game.t * 0.35);
    for i in 7..=15i32 {
        let v = p8_mid(n + (i - 7) as f32 * 0.125, 5.0, 0.0);
        let sv = screen.sget(p8_flr_i(v), 1);
        screen.pal(i, sv as i32);
    }
    screen.spr(0xc4, 88, 76, 2, 2, false, false);
    screen.spr(0xc4, 104, 76, 2, 2, true, false);
    screen.pal_reset();

    let v = p8_min(p * 0.4, 4.0) - 1.0;
    if v >= 0.0 {
        let vv = p8_flr_i(v * 2.0 / 3.0);
        let nv = vv.max(1);
        let sp = 0xc6 + p8_flr_i(v) * 16;
        let co = p8_cos(game.t * 0.5);
        let si = p8_sin(game.t * 0.5);
        screen.spr(
            0xc0 + vv * 16,
            88,
            p8_flr_i(78.5 + si - nv as f32 * 4.0),
            4,
            nv,
            false,
            false,
        );

        let x = 96.5 + co - 4.0;
        let y = 77.0 + 1.5 * si - 4.0;

        screen.pal(8, 0);
        screen.spr(sp, p8_flr_i(x - 1.0), p8_flr_i(y), 1, 1, false, false);
        screen.spr(sp, p8_flr_i(x + 1.0), p8_flr_i(y), 1, 1, false, false);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y - 1.0), 1, 1, false, false);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y + 1.0), 1, 1, false, false);
        screen.pal(8, 8);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y), 1, 1, false, false);

        let x = 96.5 + 16.0 - co - 4.0;
        screen.pal(8, 0);
        screen.spr(sp, p8_flr_i(x - 1.0), p8_flr_i(y), 1, 1, true, false);
        screen.spr(sp, p8_flr_i(x + 1.0), p8_flr_i(y), 1, 1, true, false);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y - 1.0), 1, 1, true, false);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y + 1.0), 1, 1, true, false);
        screen.pal(8, 8);
        screen.spr(sp, p8_flr_i(x), p8_flr_i(y), 1, 1, true, false);
    }

    // SCORE & LVL
    screen.pal(1, 0);
    let disp = if game.title || (game.game_over.is_some() && p8_modulo(game.t, 1.0) < 0.5) {
        screen.spr(0x10, 85, 100, 4, 1, false, false);
        high_score_display
    } else if game.game_over.is_some() && ui_score > high_score_display {
        // `dset(DIFF,ui_score)` -- moved to `HotWaxLive::tick`'s
        // `maybe_save_final_score` (see this module's doc comment,
        // which also covers why this port persists the final score
        // once up front rather than the source's every-frame-during-
        // the-climb check this branch otherwise mirrors); no draw call
        // in this branch in the source either.
        ui_score
    } else {
        screen.spr(0x12, 88, 100, 4, 1, false, false);
        ui_score
    };

    let vq = p8_flr_i(disp).clamp(0, 9);
    let frac = (disp - p8_flr(disp)).clamp(0.0, 0.9999);
    let mut vbits = p8_flr_i(frac * 10_000.0 + 0.5).min(9_999);
    let (mut x, y) = (114, 106);
    for _ in 0..4 {
        screen.spr(0x20 + vbits % 10, x, y, 1, 1, false, false);
        vbits /= 10;
        x -= 6;
    }
    screen.spr(0x20 + vq, x, y, 1, 1, false, false);

    // LEVEL
    let ti = game.t - game.lvlup.unwrap_or(-5.0);
    if ti < 0.5 && p8_modulo(ti, 0.1) < 0.05 {
        screen.pal(7, 12);
    }
    screen.spr(0x02, 89, 112, 2, 1, false, false);
    let mut n = game.player.lvl.min(99);
    let (mut x, y) = (112, 112);
    for _ in 0..2 {
        screen.spr(0x20 + n % 10, x, y, 1, 1, false, false);
        n /= 10;
        x -= 6;
    }
    screen.pal(7, 7);
    screen.pal(1, 1);

    if let Some(cache) = map_cache.as_deref_mut() {
        cache.draw(game, screen);
    } else {
        draw_map_board(game, screen);
    }

    // TITLE // GAMEOVER // NEXT PIECE
    if game.title {
        screen.palt_reset();
        let ti = -game.t * 0.25;
        let dx = 22.0 + 4.5 * p8_cos(ti);
        let y = 40 + p8_flr_i(3.0 * p8_sin(ti));

        bspr(
            screen,
            y as f32,
            1.0,
            104.0 - dx,
            96,
            64,
            32,
            16,
            false,
            false,
        );
        bspr(
            screen,
            y as f32,
            1.0,
            104.0 + dx,
            96,
            80,
            32,
            16,
            false,
            false,
        );
        flame_at(flames, 104 + p8_flr_i(dx) - 8, y - 5, 3.0, None);

        const MOVE_LABELS: [&str; 3] = ["mOVE:", "dROP:", "rOTA:"];
        // P8SCII icon bytes (up/left/O/right/down/X) -- see
        // `HotWaxScreen::print_bytes`'s doc comment.
        const MOVE_ICONS: [[u8; 2]; 3] = [[0x8B, 0x91], [0x83, 0x94], [0x8E, 0x97]];
        for i in 0..3i32 {
            screen.print(MOVE_LABELS[i as usize], 129, 50 + (i + 1) * 6, 13);
            screen.print_bytes(&MOVE_ICONS[i as usize], 152, 50 + (i + 1) * 6, 13);
        }

        screen.print("<        >", 128, 92, 7);
        const DIFF_NAME: [&str; 3] = ["nORMAL", " hARD", "  wAX"];
        let diff = (game.diff - 1) as usize;
        screen.print(DIFF_NAME.get(diff).copied().unwrap_or_default(), 136, 92, 7);
        const DIFF_SUB: [&str; 3] = ["", "", "wHISPERER"];
        screen.print(DIFF_SUB.get(diff).copied().unwrap_or_default(), 130, 98, 7);

        if p8_modulo(game.t, 1.0) >= 0.5 {
            screen.print_bytes(&[0x8E, b'/', b'z'], 96, 80, 7);
        }
    } else if let Some(go) = game.game_over {
        let ti = game.t - go - 1.0;
        let v = p8_min(
            game.player.qscore as f32 * 0.5 + game.player.score as f32 / 20000.0,
            1.0,
        );

        if ti > 0.5 + v * 0.7 {
            let vi = p8_flr_i(p8_min(v * 4.0, 4.0)) + 1;
            const LINE1: [&str; 5] = ["yOU CAN DO", "kEEP GOING", "wE ARE", "aLMOST", "mY SLUMBER"];
            const LINE2: [&str; 5] = [" BETTER", "   ...", "  CLOSE...", "  THERE...", "IS ENDED!"];
            let line = (vi - 1) as usize;
            screen.print(LINE1.get(line).copied().unwrap_or_default(), 129, 58, 7);
            screen.print(LINE2.get(line).copied().unwrap_or_default(), 131, 66, 7);
        }

        // DEFERRED (see this module's doc comment): always take the
        // source's plain-prompt `else`, never the `v>=1 and ti>2`
        // portal branch.
        let c = p8_mid(0.0, v * 5.0, ti * 4.0);
        let sv8 = screen.sget(8 + p8_flr_i(c), 5);
        let sv15 = screen.sget(8 + p8_flr_i(c), 6);
        screen.pal(8, sv8 as i32);
        screen.pal(15, sv15 as i32);
        screen.spr(0xcc, 88, 0, 4, 1, false, false);
        // `if ti>0.6 and btnp(4) then run() end` -- moved to
        // `HotWaxLive::tick`'s `update_gameover_effects`.
    } else {
        // NEXT PIECE preview
        screen.palt_reset();
        debug_assert!(game.player.nxt.is_some(), "nxt always set after init_game");
        let pce = game.player.nxt.unwrap_or(0);
        let a = game.player.nxta.unwrap_or(0);
        let (xa, ya, xb, yb) = super::piece::get_piece_bounds(&game.pieces, pce, a);
        let x = 104 - ((xb - xa + 1) % 2) * 4;
        let y = 41 - ((yb - ya + 1) % 2) * 3;

        for i in 0..16i32 {
            screen.pal(i, 0);
        }
        screen.set_nopal(true);
        draw_fpiece(game, screen, flames, pce, x - 1, y, a);
        draw_fpiece(game, screen, flames, pce, x + 1, y, a);
        draw_fpiece(game, screen, flames, pce, x, y - 1, a);
        draw_fpiece(game, screen, flames, pce, x, y + 1, a);
        for i in 0..16i32 {
            screen.pal(i, i);
        }
        screen.set_nopal(false);
        draw_fpiece(game, screen, flames, pce, x, y, a);
    }

    screen.palt_reset();
    screen.pal_reset();
}

/// `_draw()`'s screen-palette fade-in (`hot_wax.p8:44-48`) plus
/// `draw_game()` itself (`hot_wax.p8:183-208`).
#[no_panic]
pub fn draw_game(
    game: &mut HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    ui_score: f32,
    high_score_display: f32,
) {
    draw_game_impl(game, screen, flames, ui_score, high_score_display, None);
}

#[no_panic]
pub fn draw_game_cached(
    game: &mut HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    ui_score: f32,
    high_score_display: f32,
    map_cache: &mut MapBoardCache,
) {
    draw_game_impl(
        game,
        screen,
        flames,
        ui_score,
        high_score_display,
        Some(map_cache),
    );
}

#[no_panic]
fn draw_game_impl(
    game: &mut HotWaxGame,
    screen: &mut HotWaxScreen,
    flames: &mut GfxFlames,
    ui_score: f32,
    high_score_display: f32,
    map_cache: Option<&mut MapBoardCache>,
) {
    let n = p8_flr_i(game.t / 0.12).clamp(0, 3);
    let row = &game.colors.ddrk[(3 - n) as usize];
    for (j, &c) in (0..16i32).zip(row) {
        screen.pal_screen(j, game::PLT.get(c as usize).copied().unwrap_or_default());
    }

    screen.cls(0);
    flames.clear();

    let (camx, camy) = game.camera.get();
    screen.camera(-camx, -camy);

    particles::draw_particles(game, screen, -99, 3);

    draw_board(game, screen, flames, 8, -1);
    if (game.playing || game.dropping) && !game.title {
        let (px, py, pa, pcur) = (game.player.x, game.player.y, game.player.a, game.player.cur);
        draw_fpiece(game, screen, flames, pcur, 8 + px * 8, py * 6 - 1, pa);
    }

    draw_ui_impl(
        game,
        screen,
        flames,
        ui_score,
        high_score_display,
        map_cache,
    );

    particles::draw_particles(game, screen, 4, 9);

    fire::draw_fire(game, screen, flames);

    particles::draw_particles(game, screen, 10, 99);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hot_wax::data;
    use crate::hot_wax::fire::GfxFlames;
    use crate::hot_wax::screen::{HotWaxState, IndexedFb, MapRam, SpriteFlagsRam};
    use crate::hot_wax::tables::{CircleTables, ColorTables, init_pieces};

    fn fresh_game() -> HotWaxGame {
        let map = MapRam::from_rom(data::MAP_ROM);
        let flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let circles =
            CircleTables::build(&colors.lit, &mut crate::hot_wax::screen::IndexedFb::new());
        let mut flags_for_pieces = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let pieces = init_pieces(&map, &mut flags_for_pieces, data::GFX_DATA, &colors);
        HotWaxGame::new(map, flags, colors, circles, pieces, 1)
    }

    #[test]
    fn draw_board_does_not_panic_over_the_full_rom_layout() {
        let game = fresh_game();
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_board(&game, &mut screen, &mut flames, 0, 0);
    }

    #[test]
    fn draw_fpiece_zero_registers_an_outline_flame_and_returns() {
        let game = fresh_game();
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_fpiece(&game, &mut screen, &mut flames, 0, 40, 40, 0);
        assert_eq!(flames.count(), 1);
    }

    #[test]
    fn draw_fpiece_draws_every_real_piece_without_panicking() {
        let game = fresh_game();
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        for n in 1..=8i32 {
            for a in 0..4i32 {
                draw_fpiece(&game, &mut screen, &mut flames, n, 40, 40, a);
            }
        }
    }

    #[test]
    fn draw_stub_down_direction_needs_burnin_even_if_the_mask_bit_is_set() {
        // hot_wax.p8:1216 gates DOWN on `burnin` truthy *before* even
        // checking the mask bit -- unlike LEFT/RIGHT/UP, which check
        // `burnin` only when deciding whether to register a flame, not
        // whether to draw the stub sprite at all. Force every mask bit
        // on and every neighbor non-empty (a fully solid 3x3 block) so
        // LEFT/RIGHT/UP take their "boundary sprite" branches instead
        // of registering flames, isolating DOWN as the only direction
        // that could possibly add one -- then confirm it doesn't.
        let mut game = fresh_game();
        let tl = game
            .pieces
            .tiles
            .iter()
            .position(|t| t.is_some())
            .expect("at least one tile has a TILES entry") as i32;
        for yy in 0..3i32 {
            for xx in 0..3i32 {
                game.map_ram.mset(4 + xx, 12 + yy, tl);
            }
        }
        game.flags_ram.fset(tl, 0x0f);
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        game.burnin[BOARD_W as usize + 4] = None; // cell (4,1) on the board, i.e. map (4,13)
        draw_stub(&game, &mut screen, &mut flames, 40, 40, 4, 13, tl, true);
        assert_eq!(flames.count(), 0);
    }

    #[test]
    fn draw_ui_does_not_panic_on_title_screen() {
        let game = fresh_game(); // title=true, no game_over
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_ui(&game, &mut screen, &mut flames, 0.0, 0.0);
    }

    #[test]
    fn draw_ui_does_not_panic_during_normal_play_next_piece_preview() {
        let mut game = fresh_game();
        game.title = false;
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_ui(&game, &mut screen, &mut flames, 42.0, 10.0);
    }

    #[test]
    fn draw_ui_does_not_panic_on_gameover_at_various_ti() {
        let mut game = fresh_game();
        game.title = false;
        for go in [0.0f32, -1.0, -3.0] {
            game.game_over = Some(go);
            game.t = 5.0;
            let mut fb = IndexedFb::new();
            let mut state = HotWaxState::new();
            let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
            let mut flames = GfxFlames::new();
            draw_ui(&game, &mut screen, &mut flames, 9999.0, 500.0);
        }
    }

    #[test]
    fn draw_ui_resets_transparency_and_palette_before_returning() {
        // The unconditional `palt(); pal(NORM)` at the very end of
        // `draw_ui` (hot_wax.p8:1519-1520) must undo the MAP BOARD
        // section's `palt(0,false)`/`palt(14,true)`, regardless of
        // which of TITLE/GAMEOVER/NEXT-PIECE ran.
        let game = fresh_game();
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_ui(&game, &mut screen, &mut flames, 0.0, 0.0);
        assert!(screen.transparent_for_test(0));
        assert!(!screen.transparent_for_test(14));
    }

    #[test]
    fn draw_game_does_not_panic_across_title_playing_and_gameover() {
        let mut game = fresh_game();
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        draw_game(&mut game, &mut screen, &mut flames, 0.0, 0.0);

        game.title = false;
        game.playing = true;
        draw_game(&mut game, &mut screen, &mut flames, 12.0, 5.0);

        game.playing = false;
        game.game_over = Some(game.t);
        draw_game(&mut game, &mut screen, &mut flames, 12.0, 5.0);
    }

    #[test]
    fn cached_map_board_matches_direct_render() {
        let mut direct_game = fresh_game();
        let mut cached_game = fresh_game();

        let mut direct_fb = IndexedFb::new();
        let mut direct_state = HotWaxState::new();
        let mut direct_screen =
            HotWaxScreen::new(&mut direct_fb, &mut direct_state, data::GFX_DATA);
        let mut direct_flames = GfxFlames::new();
        draw_game(
            &mut direct_game,
            &mut direct_screen,
            &mut direct_flames,
            0.0,
            0.0,
        );

        let mut cached_fb = IndexedFb::new();
        let mut cached_state = HotWaxState::new();
        let mut cached_screen =
            HotWaxScreen::new(&mut cached_fb, &mut cached_state, data::GFX_DATA);
        let mut cached_flames = GfxFlames::new();
        let mut cache = MapBoardCache::new();
        draw_game_cached(
            &mut cached_game,
            &mut cached_screen,
            &mut cached_flames,
            0.0,
            0.0,
            &mut cache,
        );

        for y in 0..128 {
            for x in 0..128 {
                assert_eq!(
                    direct_fb.get(x, y),
                    cached_fb.get(x, y),
                    "cached map differs at ({x},{y})"
                );
            }
        }
    }

    /// Reference implementation of `draw_map_board` that always scans
    /// the full 26x24 range, letting `spr`'s own per-pixel clip do all
    /// the work -- the behavior `draw_map_board`'s narrowed bounds must
    /// reproduce exactly, not just plausibly approximate.
    fn draw_map_board_full_range(game: &HotWaxGame, screen: &mut HotWaxScreen) {
        screen.palt(0, false);
        screen.palt(14, true);
        for yy in -4..=19i32 {
            for xx in -4..=21i32 {
                let tl = game.map_ram.mget(100 + xx, 12 + yy);
                if tl != 0 {
                    screen.spr(tl, xx * 8, yy * 8, 1, 1, false, false);
                }
            }
        }
    }

    #[test]
    fn map_board_narrowed_bounds_match_full_range_scan() {
        let base = fresh_game();

        let mut title_parked = fresh_game();
        for _ in 0..200 {
            title_parked.camera.update(true, &mut title_parked.rng);
        }

        let mut play_settled = fresh_game();
        for _ in 0..200 {
            play_settled.camera.update(false, &mut play_settled.rng);
        }

        let mut mid_shake = fresh_game();
        mid_shake.camera.push(0.3, 15.0);
        for _ in 0..10 {
            mid_shake.camera.update(false, &mut mid_shake.rng);
        }

        for game in [&base, &title_parked, &play_settled, &mid_shake] {
            let (camx, camy) = game.camera.get();

            let mut fb_fast = IndexedFb::new();
            let mut state_fast = HotWaxState::new();
            let mut screen_fast = HotWaxScreen::new(&mut fb_fast, &mut state_fast, data::GFX_DATA);
            screen_fast.camera(-camx, -camy);
            draw_map_board(game, &mut screen_fast);

            let mut fb_full = IndexedFb::new();
            let mut state_full = HotWaxState::new();
            let mut screen_full = HotWaxScreen::new(&mut fb_full, &mut state_full, data::GFX_DATA);
            screen_full.camera(-camx, -camy);
            draw_map_board_full_range(game, &mut screen_full);

            for y in 0..128i32 {
                for x in 0..128i32 {
                    assert_eq!(
                        fb_fast.get(x, y),
                        fb_full.get(x, y),
                        "pixel ({x},{y}) differs at camera ({camx},{camy})"
                    );
                }
            }
        }
    }

    #[test]
    fn board_flame_registration_reaches_beyond_an_offscreen_tiles_own_pixels() {
        // Regression guard for a real hazard found while investigating
        // (and reverting) an attempt to skip off-camera board tiles in
        // `draw_board` for performance: `draw_stub`'s `flame_at`
        // registrations feed `draw_fire`'s glow, whose radius reaches
        // up to 32px beyond the flame's own tile -- so a tile fully
        // off-screen can still need to register a flame that ends up
        // lighting on-screen pixels. Confirms `draw_board` still calls
        // through to `flame_at` for a burning tile placed at a column
        // that's off the 128px canvas once the title screen's camera
        // parks at its rest position (`trans_x=-40`).
        let mut game = fresh_game();
        let tl = game
            .pieces
            .tiles
            .iter()
            .position(|t| t.is_some())
            .expect("at least one tile has a TILES entry") as i32;
        game.map_ram.bset(0, 5, tl);
        game.flags_ram.fset(tl, 0x0f);
        game.burnin[5 * BOARD_W as usize] = Some(game::BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), None, None, None]),
            new: false,
            caught: false,
        });

        for _ in 0..200 {
            game.camera.update(true, &mut game.rng); // settle at TITLE's rest position
        }
        let (camx, camy) = game.camera.get();
        assert_eq!(camx, -40, "sanity: camera parked off-screen as expected");

        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        screen.camera(-camx, -camy);
        let mut flames = GfxFlames::new();
        draw_board(&game, &mut screen, &mut flames, 8, -1);

        assert!(
            flames.count() > 0,
            "an off-screen burning tile must still register its flame -- its glow can reach on-screen pixels"
        );
    }
}
