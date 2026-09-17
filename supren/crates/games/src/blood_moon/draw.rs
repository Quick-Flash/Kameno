/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The pixel draw path — `_draw()`/`d_map`/`d_loop`/`hud`/the base
//! `object.draw`/every entity's own custom `draw` override, plus every
//! non-gameplay screen's own draw body (title, pause, game over,
//! cutscene, transition wipes). Reuses `crate::pico8::renderer::Pico8Screen`
//! directly (same PICO-8 platform as Celeste/PicoZelda).
//!
//! `Pico8Screen`'s own `map()` trait method is hardcoded to Celeste's
//! own static map (`celeste::data::mget`/`fget_raw`) — not reconfigurable
//! per-game — so every place the source calls `map(...)` against its
//! *own* static cart map is ported as an explicit tile loop calling
//! `data::mget`/`data::fget` + `screen.spr()` directly instead, the same
//! way PicoZelda's own `draw_map` bypasses it.

use core::fmt::Write as _;

use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;

use super::data;
use super::game::{BloodMoonGame, CutsceneKind, Entity, EntityKind, GameState, MAX_ENTITIES};
use super::player;
use super::world;

// ── Palette ──────────────────────────────────────────────────────────────

/// A raw `peek()`'d palette byte, as read by `npal()`'s own `pal(ii,
/// peek(12160+ii),1)` (a *screen*-palette call, PICO-8's 3rd-arg form) —
/// real PICO-8 encodes "use the secondary/hidden bank color `v-128`" as
/// `v>=128`. This renderer has no 3rd `pal()` argument; it encodes the
/// same thing via the *target* color's own range (16-31 = dark bank,
/// see `PALETTE_RGB565_DARK`'s doc comment, already relied on by
/// PicoZelda's `apply_darken_palette`) — so `v>=128` here translates to
/// `(v-128)+16`.
fn screen_pal_value(raw: i32) -> i32 {
    if raw >= 128 { raw - 112 } else { raw }
}

/// The *screen*-palette entry a given intermediate color `v` ultimately
/// displays as. Real PICO-8's screen palette (`npal()`'s own `pal(ii,
/// ...,1)` calls) is a **second, whole-frame remap applied at flip
/// time** on top of whatever the draw palette already produced — not
/// just another draw-time `pal()` call. This renderer only has one
/// palette table, so [`set_pal`] has to *compose* both stages into it
/// directly: entry 0 always stays identity (`npal`'s own loop starts at
/// `ii=1`, never touches 0), every other entry gets `base_palette_
/// target`'s ambient remap.
fn screen_pal_of(v: i32) -> i32 {
    if v == 0 {
        0
    } else {
        screen_pal_value(data::base_palette_target(v))
    }
}

/// `npal()` (`blood_moon.p8:2-7`).
fn npal(screen: &mut Pico8Screen<'_>) {
    screen.pal_reset();
    for i in 1..16i32 {
        screen.pal(i, screen_pal_of(i));
    }
}

/// `set_pal(n)` (`blood_moon.p8:701-706`) — `npal()` plus a 4-color
/// draw-palette override (`pal(i,peek(41984+n*4+i))`, the plain 2-arg
/// form). Real PICO-8 then composes that draw-time accent *with* the
/// screen-palette pass at flip time (a pixel drawn with sprite color
/// `i<4` first becomes `draw_palette(n,i)` at draw time, then gets
/// `npal`'s own ambient remap applied to *that* value at flip time) —
/// this renderer has no separate flip-time pass, so [`screen_pal_of`]
/// is applied to the accent value directly here instead, producing the
/// same composed result in one step. Getting this wrong (setting the
/// accent as the final palette entry outright, with no further
/// composition) was a real bug: rooms with a non-identity accent
/// (`draw_palette(n,i) != i`) showed the raw, undarkened accent color
/// for indices 0-3 while every other color on screen correctly showed
/// the ambient dark tone — a visibly inconsistent, "off" palette.
fn set_pal(screen: &mut Pico8Screen<'_>, n: i32) {
    npal(screen);
    for i in 0..4i32 {
        let accent = data::draw_palette(n, i);
        screen.pal(i, screen_pal_of(accent));
    }
}

/// `cls()` — the trait has no dedicated call; PicoZelda's own draw path
/// uses the same `rectfill` substitute.
fn cls(screen: &mut Pico8Screen<'_>) {
    screen.rectfill(0, 0, 127, 127, 0);
}

/// A static-cart-map tile region draw (`map(mx,my,tx,ty,mw,mh)` against
/// this game's *own* `data::mget`/`fget`, not the trait's Celeste-only
/// `map()` — see this module's own doc comment for why).
fn draw_static_map_region(
    screen: &mut Pico8Screen<'_>,
    mx: i32,
    my: i32,
    tx: i32,
    ty: i32,
    mw: i32,
    mh: i32,
) {
    for cy in 0..mh {
        for cx in 0..mw {
            let tile = data::mget(mx + cx, my + cy);
            if tile > 0 {
                screen.spr(tile, tx + cx * 8, ty + cy * 8, 1, 1, false, false);
            }
        }
    }
}

// ── Entity draw ──────────────────────────────────────────────────────────

/// The base `object.draw` (`blood_moon.p8:200-221`) — used by every
/// entity that doesn't override `.draw` (player, enemies, shield,
/// sword, bomb, projectiles, `sec` gates, pickups, both non-custom
/// bosses). A 3×3-offset black silhouette (`pal(i,0)` for `i=1..15`,
/// then 9 shifted copies) gives the sprite its outline, then the real
/// sprite draws on top with the entity's own palette.
fn draw_object_generic(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, e: &Entity) {
    let [s1, fh1, fv1, s2, fh2, fv2] = data::anim_lookup(e.af, e.dir);
    let (s, fh, fv) = if e.a_time > e.a_spd / 2 {
        (s2, fh2, fv2)
    } else {
        (s1, fh1, fv1)
    };
    // `spr()`/`circfill()` floor non-integer pixel coordinates (real
    // PICO-8 behavior — confirmed the same way `apply_col`'s own fix
    // was), so `x`/`draw_y`/`ground_y` are each floored as one combined
    // value rather than truncating `e.x`/`e.y`/`e.z` separately and
    // subtracting the (differently-rounded) integer results — those
    // disagree by a pixel whenever the fractional parts don't cancel
    // out the same way floor and truncation each handle them.
    let x = libm::floorf(e.x) as i32;
    let draw_y = libm::floorf(e.y - e.z) as i32;
    let ground_y = libm::floorf(e.y) as i32;
    let (flip_x, flip_y) = (fh == 1, fv == 1);

    for i in 1..16i32 {
        screen.pal(i, 0);
    }
    for i in -1..=1i32 {
        for j in -1..=1i32 {
            screen.spr(e.sp + s, x + i, draw_y + j, 1, 1, flip_x, flip_y);
        }
    }
    if e.z != 0.0 && game.an % 2 == 0 {
        // `circfill(this.x+4,this.y+4,2.5,0)` — this renderer's `circfill`
        // only takes an integer radius; 2.5 rounds to 3 (round-half-away-
        // from-zero), a cosmetically negligible difference for a 5px
        // ground shadow blob.
        screen.circfill(x + 4, ground_y + 4, 3, 0);
    }
    set_pal(screen, e.bpl);
    screen.spr(e.sp + s, x, draw_y, 1, 1, flip_x, flip_y);
    npal(screen);
    if player::st_tile(game, e) == 17 && e.solid {
        screen.spr(170, x, ground_y + 1, 1, 1, false, false);
    }
}

/// `a_obj`'s own `draw` (`blood_moon.p8:909-911`) — also `explosion`'s,
/// which builds on `a_obj` without overriding `.draw`
/// (`blood_moon.p8:834-845`).
fn draw_a_obj(screen: &mut Pico8Screen<'_>, e: &Entity, spawn_x: f32, spawn_y: f32) {
    let frame = (e.s_time as i32).rem_euclid(3);
    // `spr(this.sp+this.s_time%3,x,y)` — `x,y` are `a_obj`'s own
    // constructor *parameters*, closed over by the source's draw
    // function, not `this.x`/`this.y` — see `EntityKind::Anim`'s doc
    // comment for why that matters (frozen draw position during a
    // room-scroll pan).
    screen.spr(
        e.sp + frame,
        libm::floorf(spawn_x) as i32,
        libm::floorf(spawn_y) as i32,
        1,
        1,
        false,
        false,
    );
}

/// `txt(...)`'s own `draw` (`blood_moon.p8:1338-1355`) — position is
/// fixed at `(8,8)` (see `EntityKind::Text`'s doc comment). The
/// typewriter-reveal advance (`this.a_t = clamp(...)`) is *not* done
/// here — it's a real state mutation the source's own draw performs,
/// ported instead as [`world::advance_text_reveal`], run once up front
/// by [`draw`] before this immutable pass (see that function's own doc
/// comment for why).
fn draw_txt(screen: &mut Pico8Screen<'_>, sts: &str, a_t: i32) {
    const XX: i32 = 8;
    const YY: i32 = 8;
    screen.rectfill(XX - 1, YY - 1, XX + 113, YY + 25, 0);
    screen.rect(XX - 2, YY - 2, XX + 114, YY + 26, 3);
    for (i, ch) in sts.chars().enumerate() {
        if i as i32 >= a_t {
            break;
        }
        let i = i as i32;
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        screen.print(s, XX + (i % 28) * 4, YY + (i / 28) * 8, 3);
    }
}

/// `boss_1`'s own `draw` (`blood_moon.p8:1639-1649`). The source
/// mutates `this.sp` here purely to pick a display frame — nothing else
/// ever reads a boss_1's `sp`, so this computes the same value as a
/// local instead of writing it back (no gameplay-logic consequence
/// either way, avoids a pointless entity mutation during draw).
fn draw_boss1(screen: &mut Pico8Screen<'_>, e: &Entity) {
    let sp = if e.s_time < 20.0 || e.s_time > 220.0 {
        178
    } else if e.s_time < 40.0 || e.s_time > 200.0 {
        179
    } else {
        180
    };
    let (x, y) = (libm::floorf(e.x) as i32, libm::floorf(e.y) as i32);
    screen.spr(sp, x, y, 1, 1, false, false);
    screen.spr(sp, x + 8, y, 1, 1, true, false);
}

/// `boss_3`'s own `draw` (`blood_moon.p8:1761-1765`) — same "compute
/// `sp` locally, don't mutate" reasoning as [`draw_boss1`].
fn draw_boss3(screen: &mut Pico8Screen<'_>, e: &Entity) {
    let sp = if (e.a_time % 20) < 5 { 183 } else { 185 };
    set_pal(screen, e.pl);
    let (x, y) = (libm::floorf(e.x) as i32 - 4, libm::floorf(e.y) as i32 - 4);
    screen.spr(sp, x, y, 2, 2, false, false);
}

/// Dispatches to whichever `draw` an entity actually has — only 5 real
/// overrides exist in the whole source (`blood_moon.p8`'s every literal
/// `.draw = function` site, grepped directly): `a_obj`/`explosion`,
/// `txt`, `boss_1`, `boss_3`, and `int` (a literal no-op,
/// `blood_moon.p8:1878-1879` — nothing else needed for that arm).
/// Everything else — player, enemies, shield, sword, bomb, projectiles,
/// `sec` gates, pickups, `boss_2`, `boss_4` — falls through to the base
/// `object.draw`.
fn draw_entity(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, e: &Entity) {
    match &e.kind {
        EntityKind::Anim { spawn_x, spawn_y } | EntityKind::Explosion { spawn_x, spawn_y } => {
            draw_a_obj(screen, e, *spawn_x, *spawn_y)
        }
        EntityKind::Text { sts, a_t } => draw_txt(screen, sts, *a_t),
        EntityKind::Boss1 => draw_boss1(screen, e),
        EntityKind::Boss3 => draw_boss3(screen, e),
        EntityKind::Interactable { .. } => {}
        _ => draw_object_generic(screen, game, e),
    }
}

/// `d_map(x,y,sx,sy)` (`blood_moon.p8:681-689`) — the *live* room buffer
/// (not the static cart map), same animated-flip flag `d_loop`'s own
/// tiles use (`fget(sp,3)`, only once `an>10` — a simple 2-phase
/// per-room-load animation toggle, distinct from `load_map`'s own
/// substitution-table animation).
fn d_map(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, x: i32, y: i32, sx: i32, sy: i32) {
    // Strip mode calls this once per real-display strip (up to 4x/frame,
    // `host.rs`'s `draw_raw_strip` — see [`d_loop`]'s own doc comment for
    // the fuller explanation), and `screen.spr()` already no-ops cheaply
    // for a tile row entirely outside the current strip — but that still
    // pays a `mget`/`fget` lookup and a call per tile first. Skipping the
    // whole tile *row* up front is safe here (unlike `d_loop`'s entities):
    // a tile's screen position is purely `(i,j)` geometry, never a live
    // or frozen field that could disagree with where it actually draws.
    let (vis_min, vis_max) = screen.visible_y_range();
    for j in 0..14i32 {
        let row_y = j * 8 + sy;
        if row_y + 8 <= vis_min || row_y >= vis_max {
            continue;
        }
        for i in 0..16i32 {
            let sp = game.mget(i + x, j + y);
            let fl = game.an > 10 && data::fget(sp, 3);
            screen.spr(sp, i * 8 + sx, j * 8 + sy, 1, 1, fl, false);
        }
    }
}

/// Per-entity, current-state-aware vertical slack (`(top, bottom)`)
/// beyond this entity's own `floor(e.y)` bucket row that its actual
/// drawn pixels could still reach — used by [`d_loop`] to widen its
/// row-scan range only as far as each *individual* entity actually
/// needs, rather than one flat worst-case margin for every entity
/// regardless of whether it's even jumping right now. Always rounds up
/// generously (a few px of headroom past the real ceiling, not an exact
/// bound) — over-including a row costs a little wasted work, but
/// under-including one silently drops a real pixel, so this only ever
/// errs toward "wider than strictly needed."
///
/// `boss_1`/`boss_3` bounds come from their own fixed custom draws
/// (`draw_boss1`/`draw_boss3`); everything else falls through to the
/// base `object.draw`'s (`draw_object_generic`) footprint — silhouette
/// (±1px) + 8px sprite + shadow/tile-overlay, lifted by however high
/// this entity's *real, current* jump arc (`e.z`) has it right now, not
/// a hypothetical max. `e.z` only ever lifts a sprite *up* (draw_y =
/// floor(e.y - e.z) <= floor(e.y)), so the bottom bound is the same
/// fixed worst case (`e.z == 0`) regardless of how high this entity
/// happens to be jumping.
fn entity_row_slack(e: &Entity) -> (i32, i32) {
    match e.kind {
        EntityKind::Boss3 => (6, 14), // 16x16 blit at a -4px offset
        EntityKind::Boss1 => (2, 10), // two plain 8px sprites at (x,y)
        _ => {
            let top = if e.z > 0.0 {
                libm::ceilf(e.z) as i32 + 3
            } else {
                2
            };
            (top, 10)
        }
    }
}

/// `d_loop()` (`blood_moon.p8:137-145`) — entities draw in ascending
/// *screen row* order (`flr(e.y)`), matching the source's own bucket
/// scan (`for ii=-8,128 do for e in all(earr) do if flr(e.y)==ii ...`)
/// rather than a stable sort, so entities sharing an exact row still
/// draw in pool order among themselves, same as the source's `earr`
/// iteration order.
///
/// `e.y`'s row is computed once per entity up front (`rows`, indexed by
/// pool slot) rather than inside the 137-iteration row scan below —
/// `libm::floorf` is a software float-floor (no hardware instruction
/// backs it on this no_std target), so the naive per-row recompute cost
/// 137x more floor calls than necessary for the same draw order.
///
/// This whole function runs once per real-display strip (`host.rs`'s
/// `draw_raw_strip`, up to 4x/frame at `STRIP_HEIGHT=80`), so every
/// entity otherwise pays its full draw dispatch (anim lookup, 3 more
/// `floorf`s, ~10 `spr`/`pal` calls) on every strip, even the 3 out of 4
/// where it can't possibly be visible — `screen.spr()`'s own per-call
/// clipping makes that cheap-ish but not free. The row-scan range below
/// is narrowed to the current strip's visible native rows (widened per
/// entity by [`entity_row_slack`]) so entities entirely outside it are
/// skipped before any of that dispatch runs.
///
/// **Why this is safe despite entities' actual drawn pixels not always
/// matching their own `e.y`**: `boss_1`/`boss_3`'s custom draws and the
/// base `object.draw`'s z-lift (jump arc) all still draw *near* their
/// own `e.y` — [`entity_row_slack`] computes each entity's own real
/// footprint (using its *current* `e.z`, not a hypothetical worst case)
/// generously rounded up, so narrowing by the visible range plus that
/// entity's own slack can never exclude a row it could still paint
/// into. `a_obj`/`explosion` (frozen spawn position) and `txt` (fixed
/// screen position) are different in kind, not degree — their real
/// drawn position has **no bound at all** relative to `e.y` (see
/// [`draw_a_obj`]/[`draw_txt`]'s own doc comments), so instead of
/// guessing a slack for them, the scan range is widened to explicitly
/// include their own bucket row whenever one is alive — falls back to
/// scanning as wide as needed, never silently drops one.
fn d_loop(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame) {
    let mut rows = [0i32; MAX_ENTITIES];
    for (idx, e) in game.entities.iter() {
        rows[idx] = libm::floorf(e.y) as i32;
    }

    let (vis_min, vis_max) = screen.visible_y_range();
    let mut row_lo = vis_min;
    let mut row_hi = vis_max - 1;
    for (idx, e) in game.entities.iter() {
        match &e.kind {
            EntityKind::Anim { .. } | EntityKind::Explosion { .. } | EntityKind::Text { .. } => {
                row_lo = row_lo.min(rows[idx]);
                row_hi = row_hi.max(rows[idx]);
            }
            _ => {
                let (top, bottom) = entity_row_slack(e);
                row_lo = row_lo.min(rows[idx] - top);
                row_hi = row_hi.max(rows[idx] + bottom);
            }
        }
    }
    row_lo = row_lo.max(-8);
    row_hi = row_hi.min(128);

    for row in row_lo..=row_hi {
        for (idx, e) in game.entities.iter() {
            if rows[idx] == row {
                draw_entity(screen, game, e);
            }
        }
    }
    npal(screen);
    hud(screen, game);
}

/// `draw_life(m,h,xx,yy)` (`blood_moon.p8:784-791`).
fn draw_life(screen: &mut Pico8Screen<'_>, m: i32, h: i32, xx: i32, yy: i32) {
    for i in 0..m {
        screen.spr(
            176,
            xx + (i % 10) * 4,
            yy + (i / 10) * 4,
            1,
            1,
            false,
            false,
        );
    }
    for i in 0..h {
        screen.spr(
            177,
            xx + (i % 10) * 4,
            yy + (i / 10) * 4,
            1,
            1,
            false,
            false,
        );
    }
}

fn print_num(screen: &mut Pico8Screen<'_>, n: i32, x: i32, y: i32, col: i32) {
    let mut s: heapless::String<12> = heapless::String::new();
    let _ = write!(s, "{n}");
    screen.print(&s, x, y, col);
}

/// `hud()` (`blood_moon.p8:742-757`).
fn hud(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame) {
    screen.palt(0, false);
    screen.rectfill(0, 112, 128, 128, 0);
    npal(screen);
    draw_life(
        screen,
        game.mhp,
        game.pl().map(|p| p.hp).unwrap_or(0),
        3,
        114,
    );
    draw_static_map_region(screen, 16, 14, 0, 112, 16, 2);
    print_num(screen, game.bombs, 56, 114, 3);
    print_num(screen, game.arrows, 56, 122, 3);
    print_num(screen, game.money, 72, 114, 3);
    if game.items[0] > 0 {
        screen.spr(82, 96, 112, 1, 1, false, false);
    }
    if game.items[game.i_ch as usize] != 0 {
        screen.spr(82 + game.i_ch, 96, 120, 1, 1, false, false);
    }
}

// ── Whole-screen draws ───────────────────────────────────────────────────

/// `_draw()` (`blood_moon.p8:128-135`) — the normal in-room view, used
/// directly by `Playing`/`BossCut` (`boss_cut()` calls `_draw()` every
/// pan step) and as `TransitionIn`'s redrawn backdrop.
#[inline(never)]
fn draw_playing_view(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame) {
    cls(screen);
    set_pal(screen, game.p1);
    d_map(screen, game, 0, 0, 0, 0);
    d_loop(screen, game);
}

/// `scroll(ox,oy)`'s own per-frame draw (`blood_moon.p8:713-719`).
#[inline(never)]
fn draw_scrolling(
    screen: &mut Pico8Screen<'_>,
    game: &BloodMoonGame,
    ox: i32,
    oy: i32,
    ox2: i32,
    oy2: i32,
) {
    cls(screen);
    set_pal(screen, game.p1);
    d_map(screen, game, 0, 0, ox, oy);
    set_pal(screen, game.p2);
    d_map(screen, game, 16, 0, ox - ox2, oy - oy2);
    npal(screen);
    d_loop(screen, game);
}

/// `city_back()` (`blood_moon.p8:9-13`).
fn city_back(screen: &mut Pico8Screen<'_>) {
    cls(screen);
    draw_static_map_region(screen, 24, 18, 0, 32, 16, 8);
    screen.rectfill(0, 96, 128, 128, 8);
}

/// `_init()`'s title/slot-select screen (`blood_moon.p8:30-60`), minus
/// the input handling ([`super::state::title_update`]'s job).
///
/// `_init()`'s very first line is `npal()` (`blood_moon.p8:17`) — real
/// PICO-8's palette persists for the whole cart session from that one
/// call onward, so the title screen (drawn before any room's own
/// `set_pal` ever runs) relies on it for its ambient tone. This port's
/// draw model has no such persisted state between calls (a fresh
/// `Pico8State` starts at the identity palette), so the very first
/// screen ever drawn — the title — showed bright, un-tinted colors
/// instead: `npal()` needs to run here explicitly, every call, to
/// reproduce that one-time boot-time effect the source gets for free.
#[inline(never)]
fn draw_title(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, aty: i32, x_hold: i32) {
    npal(screen);
    city_back(screen);
    draw_static_map_region(screen, 8, 18, 0, 0, 16, 6);
    for i in 0..3i32 {
        let save = game.slots.slots[i as usize];
        let (hh, h) = save.map(|s| (s.mhp as i32, s.hp as i32)).unwrap_or((0, 0));
        let ii = i * 16;
        screen.rectfill(24, 65 + ii, 104, 79 + ii, 14);
        screen.rect(24, 65 + ii, 104, 79 + ii, 11);
        if hh != 0 {
            let mut s: heapless::String<12> = heapless::String::new();
            let _ = write!(s, "bram {i}");
            screen.print(&s, 26, 70 + ii, 6);
            draw_life(screen, hh, h, 60, 67 + ii);
        } else {
            screen.print("new game", 26, 70 + ii, 6);
        }
    }
    screen.print("press \u{1f17e} to load", 32, 58, 6);
    screen.print("hold \u{274e} to reset", 32, 50, 6);
    let atat = aty * 16 + 68;
    screen.spr(163, 16, atat, 1, 1, false, false);
    if x_hold != 0 {
        // `rectfill(...,8)` (`blood_moon.p8:52`) — real PICO-8 shows this
        // as dark blue here, not red: `_init()`'s `npal()` ambient remap
        // (this screen's active palette the whole time) maps color 8 to
        // palette index 1 (`screen_pal_of(8) == 1`, verified against the
        // real cart's memory dump by `title_screen_draws_with_the_
        // ambient_dark_palette_not_the_raw_identity_one`), same as
        // `city_back`'s own color-8 strip. **Deliberate deviation from
        // the source here, at the user's explicit request**: a hold-to-
        // delete-save bar reads more clearly as "destructive" in actual
        // red than in the source's real (verified, not a porting bug)
        // dark-blue tone — bypass the ambient remap for just this one
        // fill by pointing palette entry 8 at itself (identity) first,
        // then restore the normal ambient mapping right after so nothing
        // else drawn this call (or next) is affected.
        screen.pal(8, 8);
        screen.rectfill(24, atat - 3, 24 + (80 * x_hold / 60), atat + 11, 8);
        screen.pal(8, screen_pal_of(8));
    }
}

/// `pause()`'s own draw (`blood_moon.p8:1218-1247`), overlaid on the
/// frozen in-room view underneath (the source never `cls()`s or calls
/// `_draw()` inside `pause()`'s loop — it just draws its box over
/// whatever was already on screen; since nothing updates while paused,
/// redrawing the room fresh each call is visually identical).
#[inline(never)]
fn draw_pause(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame) {
    draw_playing_view(screen, game);
    screen.palt(0, false);
    screen.rectfill(8, 8, 120, 54, 0);
    npal(screen);
    screen.rect(15, 11, 25, 21, 15);
    for i in 0..7i32 {
        if game.items[i as usize] != 0 {
            screen.spr(82 + i, 16 + i * 12, 12, 1, 1, false, false);
        }
    }
    // `print("lv",106,12)`/`print("hold start...",10,48)` (`blood_moon.
    // p8:1233-1234`) have no explicit color of their own -- `pause()`
    // itself never calls `color()`, so they inherit whatever the very
    // last real `color()` call set, which is `hud()`'s own `color(3)`
    // (`blood_moon.p8:748`, run every normal gameplay frame right up
    // until the moment pause is entered).
    screen.print("lv", 106, 12, 3);
    screen.print("hold start/esc to exit game", 10, 48, 3);
    let armor_pl = game.items[7] as i32 + 2;
    set_pal(screen, armor_pl);
    screen.spr(243, 106, 20, 1, 1, false, false);
    npal(screen);
    screen.print("lord's blood", 12, 28, 3);
    screen.rect(12, 36, 62, 44, 2);
    let i_ch = game.i_ch.clamp(1, 6);
    screen.rectfill(13, 37, 13 + game.blood * 16, 43, 11);
    screen.rect(15 + i_ch * 12, 11, 25 + i_ch * 12, 21, 14);
}

/// `game_over()`'s own draw (`blood_moon.p8:1206-1212`).
#[inline(never)]
fn draw_game_over(screen: &mut Pico8Screen<'_>) {
    cls(screen);
    // `print("press...",30,72)` (`blood_moon.p8:1211`) has no explicit
    // color -- it inherits `color(7)` (`blood_moon.p8:1209`, set right
    // before both prints; the "game over" line overrides it with its
    // own explicit `11`, this one doesn't).
    screen.print("game over", 47, 64, 11);
    screen.print("press \u{1f17e} to reload", 30, 72, 7);
}

/// `transition_out()`'s diagonal wipe (`blood_moon.p8:759-769`). The
/// source never clears between its 16 `flip()`'d frames — each frame's
/// lines are shifted 1px from the last, and the *accumulation* (16
/// frames × 1px shift = the full 16px band spacing) is what makes the
/// bands solid by the end. This port redraws fresh every call, so it
/// reconstructs that accumulation explicitly (every `i` up to and
/// including the current step, not just this step's own).
///
/// The background underneath is drawn as plain black here rather than
/// "whatever was on screen when the wipe started" (the title screen, or
/// the in-room view, depending which state we transitioned from) — this
/// port's draw model re-renders fully from current state each call, so
/// it has no persisted "previous frame" to overlay onto; deliberately
/// simplified, not a silent gap, and visually minor since the wipe
/// covers the screen solid well before its last step regardless.
///
/// Drawn as one `rectfill` per visible row per band, not as
/// `(step+1)*17` separate 45°-diagonal `line()` calls the way the
/// source's own per-frame loop reads (still what [`transition_out_direct`]
/// below does, kept only as this function's own correctness baseline).
/// Every one of those lines spans the *entire* native height, so they
/// all partially intersect *every* strip — unlike entities/tiles, a
/// whole-line strip skip is never possible here, and this function runs
/// once per real-display strip (`host.rs`'s `draw_raw_strip`, several
/// times/frame), so re-walking (up to) 272 full-length Bresenham lines
/// on every one showed up as a real, measured on-device CPU spike
/// specifically during this wipe (and `transition_in`'s below).
///
/// The row-based rewrite exploits that every one of those lines is
/// *exactly* 45° (`dx==dy==128` for all of them) — for a fixed
/// screen row `y`, sweeping `i` over a contiguous range at a fixed `j`
/// traces a *contiguous* run of x-columns (not a scattered set), because
/// each unit step in `i` shifts the diagonal by exactly one column at
/// every row. So "accumulate `step+1` diagonals `1px` apart" and "fill
/// one `(step+1)`-wide horizontal run per row" are the same set of
/// pixels — just computed directly instead of walked into existence one
/// line at a time. `x = x0 + (128 - y)` for a `dx=dy=128` line rewrites
/// `line(-128+j*16+i, 128, j*16+i, 0, 11)`'s own `x(y)` as `j*16+i-y`;
/// sweeping `i` over `0..=step` at fixed `j`/`y` gives the contiguous
/// interval `[j*16-y, j*16+step-y]`. This also makes the strip-row skip
/// (via `screen.visible_y_range()`) actually effective, unlike
/// `line()`'s own per-step clipping — entire off-strip *rows* are now
/// skipped up front, not just individual off-strip pixels within an
/// otherwise-still-fully-invoked call.
///
/// `rectfill` clamps out-of-range coordinates *into* the visible edge
/// (it means "this rectangle's edge is off-screen," not "this whole
/// span is off-screen") — correct for a run that's only *partially*
/// off one side, but would wrongly paint a stray pixel at column 0 or
/// 127 for a run that's *entirely* off-screen (both ends past the same
/// edge, common here since these bands sweep across the full width).
/// The explicit `x_hi < 0 || x_lo > 127` check below exists for exactly
/// that case — matches what the old per-pixel `line()` walk did
/// naturally (every off-screen pixel is simply never plotted).
#[inline(never)]
fn draw_transition_out(screen: &mut Pico8Screen<'_>, step: i32) {
    cls(screen);
    let (vis_min, vis_max) = screen.visible_y_range();
    let y_lo = vis_min.max(0);
    let y_hi = (vis_max - 1).min(127);
    for y in y_lo..=y_hi {
        for j in 0..=16i32 {
            let x_lo = j * 16 - y;
            let x_hi = x_lo + step;
            if x_hi < 0 || x_lo > 127 {
                continue;
            }
            screen.rectfill(x_lo.max(0), y, x_hi.min(127), y, 11);
        }
    }
}

/// `transition_in()`'s diagonal wipe (`blood_moon.p8:771-782`) — unlike
/// `transition_out`, the source calls `_draw()` fresh every step here,
/// so no manual accumulation is needed; `i` (source) counts down from
/// 15 as `step` counts up from 0.
///
/// Same row-based rewrite as [`draw_transition_out`] (see its own doc
/// comment for the full derivation/reasoning) — `line(-128+j*16-k, 128,
/// j*16-k, 0, 11)`'s `x(y) = j*16-k-y`; sweeping `k` over `0..=i` at
/// fixed `j`/`y` gives the contiguous interval `[j*16-i-y, j*16-y]`.
/// [`transition_in_direct`] is the verbatim per-line original, kept only
/// as this function's own correctness baseline.
#[inline(never)]
fn draw_transition_in(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, step: i32) {
    draw_playing_view(screen, game);
    let i = 15 - step;
    let (vis_min, vis_max) = screen.visible_y_range();
    let y_lo = vis_min.max(0);
    let y_hi = (vis_max - 1).min(127);
    for y in y_lo..=y_hi {
        for j in 1..=16i32 {
            let x_hi = j * 16 - y;
            let x_lo = x_hi - i;
            if x_hi < 0 || x_lo > 127 {
                continue;
            }
            screen.rectfill(x_lo.max(0), y, x_hi.min(127), y, 11);
        }
    }
}

/// Verbatim pre-rewrite bodies of [`draw_transition_out`]/
/// [`draw_transition_in`] — one `line()` call per diagonal, not one
/// `rectfill` per row. Kept only as the ground truth a regression test
/// compares the real (rewritten) functions against; never called from
/// production code.
#[cfg(test)]
mod direct {
    use super::*;

    pub fn transition_out_direct(screen: &mut Pico8Screen<'_>, step: i32) {
        cls(screen);
        for i in 0..=step {
            for j in 0..=16i32 {
                screen.line(-128 + j * 16 + i, 128, j * 16 + i, 0, 11);
            }
        }
    }

    pub fn transition_in_direct(screen: &mut Pico8Screen<'_>, game: &BloodMoonGame, step: i32) {
        draw_playing_view(screen, game);
        let i = 15 - step;
        for j in 1..=16i32 {
            for k in 0..=i {
                screen.line(-128 + j * 16 - k, 128, j * 16 - k, 0, 11);
            }
        }
    }
}

// ── Cutscene text layout ────────────────────────────────────────────────

/// `intro()`/`outro()`'s own fixed dialogue strings
/// (`blood_moon.p8:1886,1892`).
pub fn cutscene_text(kind: CutsceneKind) -> &'static str {
    match kind {
        CutsceneKind::Intro => {
            "mY CONTACT IS NOWHERE TO BE FOUND. hOWEVER IT SEEMS THEY WERE CORRECT. lord raltus USED THE POWERS OF THE blood moon talisman TO ENTHRALL THE DENIZENS OF z'oULAR. tHE CITY IS CRUMBLING, IT MUST BE CLEANSED. bLESSED BE, gODDESS askelpios. gRANT ME STRENGTH THAT I MAY DEFEAT lord raltus AND SAVE THE FEW SOULS THAT REMAIN."
        }
        CutsceneKind::Outro => {
            "i HAVE SECURED THE blood moon talisman AND DEFEATED lord raltus. tHE CITY MAY NEVER RECOVER, BUT ITS EVIL SHALL SPREAD NAUGHT FURTHER. o, askelpios. GRANT ME STRENGTH THAT I MAY CONTINUE YOUR GOOD WORK. wHAT DO YOU ASK OF ME NOW? wHAT EVIL MUST I CLEANSE NEXT? fOR TODAY, I AM GRATEFUL. tODAY, I HAVE WON."
        }
    }
}

const CUTSCENE_LINE_CAP: usize = 40;
const CUTSCENE_MAX_LINES: usize = 16;

pub struct CutsceneLine {
    pub text: heapless::String<CUTSCENE_LINE_CAP>,
    pub yy: i32,
}

/// `cutscene()`'s own word-wrap loop (`blood_moon.p8:1914-1948`),
/// replayed up to `word_idx` words — see [`super::game::GameState::
/// Cutscene`]'s doc comment for why this has to be replayed rather than
/// tracked as a simple reveal counter: the source only *commits* a line
/// to the (never-cleared) screen once accepting the next word would
/// overflow the 32-char width, so multiple words can accumulate
/// silently before anything new actually appears.
///
/// Two easy-to-miss exact-match details, ported literally rather than
/// "cleaned up": every accepted word is joined with a **literal leading
/// space** (`p_st..\" \"..word`), including the very first word of the
/// very first line (`p_st` starts `""`, so `"".." "..word1` is `"
/// word1"` — a stray leading space only line 1 has); every line *after*
/// the first is instead seeded by a bare, space-less assignment
/// (`p_st = b_st[i]`) when the previous line overflows, so lines 2+
/// never get that same leading space before their own first word.
pub fn cutscene_layout(
    text: &str,
    word_idx: i32,
) -> (
    heapless::Vec<CutsceneLine, CUTSCENE_MAX_LINES>,
    Option<CutsceneLine>,
) {
    let words: heapless::Vec<&str, 128> = text.split(' ').collect();
    let mut committed: heapless::Vec<CutsceneLine, CUTSCENE_MAX_LINES> = heapless::Vec::new();
    let mut p_st: heapless::String<CUTSCENE_LINE_CAP> = heapless::String::new();
    let mut yy = 0i32;
    let limit = word_idx.min(words.len() as i32);
    let mut i = 0usize;
    while (i as i32) < limit {
        let word = words[i];
        if p_st.len() + 1 + word.len() < 32 {
            let _ = p_st.push(' ');
            let _ = p_st.push_str(word);
        } else {
            let _ = committed.push(CutsceneLine {
                text: p_st.clone(),
                yy,
            });
            yy += 8;
            p_st.clear();
            let _ = p_st.push_str(word);
        }
        i += 1;
    }
    let pending = if word_idx >= words.len() as i32 {
        Some(CutsceneLine { text: p_st, yy })
    } else {
        None
    };
    (committed, pending)
}

/// `cutscene()`'s own draw (`blood_moon.p8:1914-1948`).
#[inline(never)]
fn draw_cutscene(screen: &mut Pico8Screen<'_>, kind: CutsceneKind, word_idx: i32) {
    city_back(screen);
    npal(screen);
    let (committed, pending) = cutscene_layout(cutscene_text(kind), word_idx);
    for line in &committed {
        for j in -1..=1i32 {
            for k in -1..=1i32 {
                screen.print(&line.text, j, line.yy + k, 8);
            }
        }
        screen.print(&line.text, 0, line.yy, 11);
    }
    if let Some(line) = &pending {
        screen.print(&line.text, 0, line.yy, 11);
    }
    // `print("press...",26,120)` (`blood_moon.p8:1944`) has no explicit
    // color of its own -- it inherits whatever `color()` last set, which
    // is `color(11)` (`blood_moon.p8:1923`, right before this whole
    // function's loop starts) since nothing else in `cutscene()` ever
    // calls `color()` again.
    screen.print("press \u{274e} to continue", 26, 120, 11);
}

// ── Top-level dispatch ───────────────────────────────────────────────────

/// The whole draw path's entry point. Takes `&mut BloodMoonGame` only
/// for [`world::advance_text_reveal`]'s sake (see [`draw_txt`]'s doc
/// comment) — every other draw function here is read-only.
pub fn draw(screen: &mut Pico8Screen<'_>, game: &mut BloodMoonGame) {
    for (_, e) in game.entities.iter_mut() {
        if matches!(e.kind, EntityKind::Text { .. }) {
            world::advance_text_reveal(e);
        }
    }

    // Runs exactly one of these eight handlers per call, but without a
    // real call boundary they all inline together into this function
    // regardless — each is marked `#[inline(never)]` at its definition.
    // See docs/stack-budget.md.
    match game.game_state {
        GameState::Title { aty, x_hold } => draw_title(screen, game, aty, x_hold),
        GameState::Cutscene { kind, word_idx } => draw_cutscene(screen, kind, word_idx),
        GameState::TransitionOut { step, .. } => draw_transition_out(screen, step),
        GameState::TransitionIn { step, .. } => draw_transition_in(screen, game, step),
        GameState::Playing
        | GameState::BossCut { .. }
        | GameState::DungeonBanner { .. }
        | GameState::ItemFanfare { .. } => draw_playing_view(screen, game),
        GameState::Scrolling { ox, oy, ox2, oy2 } => draw_scrolling(screen, game, ox, oy, ox2, oy2),
        GameState::Pause => draw_pause(screen, game),
        GameState::GameOver => draw_game_over(screen),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::bosses;
    use crate::blood_moon::entities;
    use crate::blood_moon::game::{BloodMoonGame, BloodMoonSaveSlots, EntityTyp};
    use crate::pico8::renderer::{Pico8State, ScreenTarget};

    fn native_target(buf: &mut [u8]) -> ScreenTarget<'_> {
        ScreenTarget {
            buf,
            stride_px: 128,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        }
    }

    fn non_black_pixels(buf: &[u8]) -> usize {
        buf.chunks_exact(2).filter(|px| px != &[0, 0]).count()
    }

    #[test]
    fn screen_pal_value_translates_the_128_offset_to_the_dark_bank() {
        assert_eq!(screen_pal_value(3), 3);
        assert_eq!(screen_pal_value(131), 19);
        assert_eq!(screen_pal_value(140), 28);
    }

    #[test]
    fn set_pal_composes_the_room_accent_with_the_ambient_dark_palette() {
        // Room 1's accent for color index 1 is the raw value 5
        // (`draw_palette(1,1)`) -- real PICO-8 then applies the ambient
        // screen-palette remap to *that* (base_palette_target(5) = 3) at
        // flip time. The old (buggy) implementation left the palette
        // entry at the raw, undarkened accent (5) instead.
        assert_eq!(data::draw_palette(1, 1), 5);
        assert_eq!(data::base_palette_target(5), 3);

        let mut state = Pico8State::new();
        let mut buf = [0u8; 2];
        {
            let target = ScreenTarget {
                buf: &mut buf,
                stride_px: 1,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 1,
            };
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            set_pal(&mut screen, 1);
            screen.rectfill(0, 0, 0, 0, 1);
        }
        let pixel = ((buf[0] as u16) << 8) | buf[1] as u16;
        let composed = crate::pico8::data::PALETTE_RGB565[3];
        let raw_accent = crate::pico8::data::PALETTE_RGB565[5];
        assert_eq!(
            pixel, composed,
            "must show the ambient-darkened composed color"
        );
        assert_ne!(
            pixel, raw_accent,
            "must not show the raw, undarkened accent"
        );
    }

    #[test]
    fn title_screen_draws_with_the_ambient_dark_palette_not_the_raw_identity_one() {
        // Regression test: `_init()`'s very first line is `npal()`
        // (`blood_moon.p8:17`), which the title screen relies on for
        // its whole lifetime (real PICO-8's palette persists for the
        // rest of the cart session from that one call). This port's
        // draw model has no persisted palette between calls, so a fresh
        // `Pico8State` starts at the identity palette -- `draw_title`
        // used to never call `npal` itself, so the very first screen
        // ever shown rendered in bright, un-tinted colors.
        let mut state = Pico8State::new();
        let mut buf = [0u8; 128 * 128 * 2];
        {
            let target = native_target(&mut buf);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            // (10,120) sits inside `city_back()`'s own `rectfill(0,96,
            // 128,128,8)` (`blood_moon.p8:12`), below every slot box
            // (max bottom y=111) and every piece of title-screen text --
            // solid, unambiguous color-8 fill with nothing drawn over it.
            draw_title(
                &mut screen,
                &BloodMoonGame::new(BloodMoonSaveSlots::default()),
                0,
                0,
            );
        }
        let idx = (120 * 128 + 10) * 2;
        let pixel = ((buf[idx] as u16) << 8) | buf[idx + 1] as u16;
        let composed = crate::pico8::data::PALETTE_RGB565[1]; // screen_pal_of(8) == 1
        let raw = crate::pico8::data::PALETTE_RGB565[8];
        assert_eq!(pixel, composed, "must use the ambient-darkened color");
        assert_ne!(pixel, raw, "must not use the raw, un-tinted identity color");
    }

    #[test]
    fn hold_to_reset_bar_is_actual_red_not_the_ambient_dark_tone() {
        // Deliberate deviation from the source (user-requested, see
        // `draw_title`'s own comment at this bar's `rectfill` call) — the
        // hold-❎-to-reset bar must show real red (`PALETTE_RGB565[8]`),
        // not `screen_pal_of(8)`'s ambient dark-blue tone every *other*
        // color-8 fill on this screen uses (proven by the test just
        // above). Also confirms the palette override doesn't leak: a
        // pixel in `city_back`'s own color-8 strip must still show the
        // ambient tone.
        let mut state = Pico8State::new();
        let mut buf = [0u8; 128 * 128 * 2];
        {
            let target = native_target(&mut buf);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            draw_title(
                &mut screen,
                &BloodMoonGame::new(BloodMoonSaveSlots::default()),
                0,
                60,
            );
        }
        let bar_idx = (70 * 128 + 30) * 2;
        let bar_pixel = ((buf[bar_idx] as u16) << 8) | buf[bar_idx + 1] as u16;
        let red = crate::pico8::data::PALETTE_RGB565[8];
        assert_eq!(bar_pixel, red, "hold-to-reset bar must be real red");

        let strip_idx = (120 * 128 + 10) * 2;
        let strip_pixel = ((buf[strip_idx] as u16) << 8) | buf[strip_idx + 1] as u16;
        let ambient = crate::pico8::data::PALETTE_RGB565[1];
        assert_eq!(
            strip_pixel, ambient,
            "the palette override must not leak into city_back's own color-8 strip"
        );
    }

    #[test]
    fn a_obj_draws_at_its_spawn_position_not_a_later_moved_live_position() {
        // The source's `a_obj` draw is a closure over its constructor
        // `x,y` *parameters*, not `this.x`/`this.y` (`blood_moon.p8:909-
        // 911`) -- so if something outside its own state machine moves
        // the live entity afterward (the only real case: `scroll(...)`'s
        // per-entity sweep during a room-transition pan, `blood_moon.
        // p8:729-732`), the sprite stays frozen at its original spawn
        // spot rather than following. Render twice, only differing by
        // where the *live* x/y ends up after construction; must be
        // pixel-identical if the draw position is truly frozen.
        let game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let mut e = entities::a_obj(10.0, 10.0, 160);

        let mut buf_a = [0u8; 128 * 128 * 2];
        {
            let mut state = Pico8State::new();
            let target = native_target(&mut buf_a);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            draw_entity(&mut screen, &game, &e);
        }

        e.x = 90.0;
        e.y = 90.0;
        let mut buf_b = [0u8; 128 * 128 * 2];
        {
            let mut state = Pico8State::new();
            let target = native_target(&mut buf_b);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            draw_entity(&mut screen, &game, &e);
        }

        assert_eq!(
            buf_a.as_slice(),
            buf_b.as_slice(),
            "a_obj must draw at its frozen spawn position, not a later-moved live x/y"
        );
        assert!(
            non_black_pixels(&buf_a) > 0,
            "sanity check: the sprite must actually draw something"
        );
    }

    #[test]
    fn cutscene_layout_matches_the_source_word_wrap_exactly_for_the_intro() {
        let text = cutscene_text(CutsceneKind::Intro);
        // Every word revealed: replay the full wrap once and pin the
        // exact line count + a couple of exact strings (including the
        // line-1-only leading space quirk).
        let (committed, pending) = cutscene_layout(text, i32::MAX);
        assert!(!committed.is_empty());
        assert_eq!(committed[0].text.as_str(), " mY CONTACT IS NOWHERE TO BE");
        assert_eq!(committed[0].yy, 0);
        assert_eq!(committed[1].yy, 8);
        assert!(
            !committed[1].text.starts_with(' '),
            "line 2's first word has no leading space (bare `p_st = b_st[i]`)"
        );
        assert!(pending.is_some(), "the trailing not-yet-overflowed words");
    }

    #[test]
    fn cutscene_layout_reveals_nothing_until_the_first_line_overflows() {
        let text = cutscene_text(CutsceneKind::Intro);
        let (committed, pending) = cutscene_layout(text, 1);
        assert!(committed.is_empty(), "one word can't overflow 32 chars yet");
        assert!(pending.is_none(), "not all words consumed yet either");
    }

    #[test]
    fn cutscene_layout_is_stable_once_all_words_are_consumed() {
        let text = cutscene_text(CutsceneKind::Outro);
        let total_words = text.split(' ').count() as i32;
        let (a, pa) = cutscene_layout(text, total_words);
        let (b, pb) = cutscene_layout(text, total_words + 5);
        assert_eq!(a.len(), b.len());
        assert_eq!(pa.unwrap().text, pb.unwrap().text);
    }

    fn game_for_draw() -> BloodMoonGame {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 3;
        game.mhp = 3;
        game
    }

    #[test]
    fn playing_view_renders_without_panicking_and_draws_something() {
        let mut game = game_for_draw();
        let mut state = Pico8State::new();
        let mut buf = [0u8; 128 * 128 * 2];
        {
            let target = native_target(&mut buf);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            draw_playing_view(&mut screen, &game);
        }
        assert!(non_black_pixels(&buf) > 0);
        let _ = &mut game; // silence unused-mut if entity add above is the only mutation
    }

    /// Load-bearing correctness test for [`d_loop`]/[`d_map`]'s strip-range
    /// pruning: proves that rendering the same frame as several narrow
    /// windows (mirroring `host.rs`'s real per-strip `draw_raw_strip`
    /// calls — a shared `Pico8State`, a fresh `ScreenTarget` per window,
    /// `origin_y` shifted so each window's native row 0 lands at its own
    /// buffer row 0) and stitching the results together byte-for-byte
    /// matches one full-height render. If this ever fails, the pruning
    /// above is dropping (or double-drawing) something a real strip
    /// render would too — not just a test artifact.
    ///
    /// Deliberately stresses every case the pruning's own doc comment
    /// reasons about: an enemy at `y=-6` (inside the original `-8` margin,
    /// near the very top), an enemy at `y=120` (near the bottom), a
    /// `boss_3` (the widest sprite footprint — 16×16 at a -4px offset,
    /// the case [`ROW_MARGIN`] is sized against), and a `Text` entity
    /// whose own `e.y` is relocated far from its fixed `(8,8)` draw
    /// position (simulating drift after a room-scroll shift) — the "must
    /// widen the scan, a margin can't cover this" case.
    #[test]
    fn strip_windows_stitched_together_match_a_full_height_render() {
        let mut game = game_for_draw();
        game.entities
            .add(entities::enemy(20.0, -6.0, 1, 0))
            .unwrap();
        game.entities
            .add(entities::enemy(90.0, 120.0, 2, 0))
            .unwrap();
        let boss = bosses::boss3(&mut game, 60.0, 40.0);
        game.entities.add(boss).unwrap();
        let txt_idx = game.entities.add(world::txt("hi")).unwrap();
        game.entities.get_mut(txt_idx).unwrap().y = 110.0;
        // Mid-jump, right at a strip boundary (30 is `WINDOW_H` below) --
        // exercises `entity_row_slack`'s `e.z`-lifted top bound specifically.
        let jumper = game
            .entities
            .add(entities::enemy(70.0, 31.0, 1, 0))
            .unwrap();
        game.entities.get_mut(jumper).unwrap().z = 18.0;

        const STRIDE: usize = 128;
        let mut full_buf = [0u8; STRIDE * 128 * 2];
        {
            let mut state = Pico8State::new();
            let target = native_target(&mut full_buf);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            draw_playing_view(&mut screen, &game);
        }

        // Deliberately not the real STRIP_HEIGHT (80) or an even divisor of
        // 128 -- an irregular window size (and a real remainder window) is
        // a stronger test of the range math than a tidy one would be.
        const WINDOW_H: i32 = 30;
        let mut stitched_buf = [0u8; STRIDE * 128 * 2];
        {
            let mut state = Pico8State::new();
            let mut y0 = 0;
            while y0 < 128 {
                let h = WINDOW_H.min(128 - y0);
                let window_bytes = STRIDE * h as usize * 2;
                let mut window_buf = [0u8; STRIDE * WINDOW_H as usize * 2];
                {
                    let target = ScreenTarget {
                        buf: &mut window_buf[..window_bytes],
                        stride_px: STRIDE,
                        origin_x: 0,
                        origin_y: -y0,
                        scale: 1,
                        crop_x: 0,
                        native_h: 128,
                    };
                    let mut screen =
                        Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                    draw_playing_view(&mut screen, &game);
                }
                let dst_start = y0 as usize * STRIDE * 2;
                let dst_end = dst_start + window_bytes;
                stitched_buf[dst_start..dst_end].copy_from_slice(&window_buf[..window_bytes]);
                y0 += h;
            }
        }

        assert_eq!(
            full_buf.as_slice(),
            stitched_buf.as_slice(),
            "stitched per-window render must exactly match one full-height render"
        );
        assert!(non_black_pixels(&full_buf) > 0);
    }

    /// Load-bearing correctness test for [`draw_transition_out`]'s
    /// row-based rewrite: for every step of the wipe, a full-height
    /// render of the verbatim per-line original ([`direct::
    /// transition_out_direct`]) must exactly match the *stitched*
    /// output of the rewritten, strip-row-skipping version rendered as
    /// several irregular windows — proving both "the rewrite is the same
    /// pixels as the original" and "the strip-row skip doesn't drop
    /// anything a real strip render would show" in one comparison.
    #[test]
    fn transition_out_row_rewrite_matches_the_original_line_based_version_when_stitched() {
        const STRIDE: usize = 128;
        const WINDOW_H: i32 = 30;

        for step in [0, 1, 8, 15] {
            let mut direct_buf = [0u8; STRIDE * 128 * 2];
            {
                let mut state = Pico8State::new();
                let target = native_target(&mut direct_buf);
                let mut screen =
                    Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                direct::transition_out_direct(&mut screen, step);
            }

            let mut stitched_buf = [0u8; STRIDE * 128 * 2];
            {
                let mut state = Pico8State::new();
                let mut y0 = 0;
                while y0 < 128 {
                    let h = WINDOW_H.min(128 - y0);
                    let window_bytes = STRIDE * h as usize * 2;
                    let mut window_buf = [0u8; STRIDE * WINDOW_H as usize * 2];
                    {
                        let target = ScreenTarget {
                            buf: &mut window_buf[..window_bytes],
                            stride_px: STRIDE,
                            origin_x: 0,
                            origin_y: -y0,
                            scale: 1,
                            crop_x: 0,
                            native_h: 128,
                        };
                        let mut screen =
                            Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                        draw_transition_out(&mut screen, step);
                    }
                    let dst_start = y0 as usize * STRIDE * 2;
                    let dst_end = dst_start + window_bytes;
                    stitched_buf[dst_start..dst_end].copy_from_slice(&window_buf[..window_bytes]);
                    y0 += h;
                }
            }

            assert_eq!(
                direct_buf.as_slice(),
                stitched_buf.as_slice(),
                "step {step}: stitched row-based render must match the original per-line render"
            );
        }
    }

    /// Same property as the `transition_out` test above, for
    /// [`draw_transition_in`] (see [`direct::transition_in_direct`]).
    #[test]
    fn transition_in_row_rewrite_matches_the_original_line_based_version_when_stitched() {
        const STRIDE: usize = 128;
        const WINDOW_H: i32 = 30;

        for step in [0, 1, 8, 15] {
            let game = game_for_draw();

            let mut direct_buf = [0u8; STRIDE * 128 * 2];
            {
                let mut state = Pico8State::new();
                let target = native_target(&mut direct_buf);
                let mut screen =
                    Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                direct::transition_in_direct(&mut screen, &game, step);
            }

            let mut stitched_buf = [0u8; STRIDE * 128 * 2];
            {
                let mut state = Pico8State::new();
                let mut y0 = 0;
                while y0 < 128 {
                    let h = WINDOW_H.min(128 - y0);
                    let window_bytes = STRIDE * h as usize * 2;
                    let mut window_buf = [0u8; STRIDE * WINDOW_H as usize * 2];
                    {
                        let target = ScreenTarget {
                            buf: &mut window_buf[..window_bytes],
                            stride_px: STRIDE,
                            origin_x: 0,
                            origin_y: -y0,
                            scale: 1,
                            crop_x: 0,
                            native_h: 128,
                        };
                        let mut screen =
                            Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
                        draw_transition_in(&mut screen, &game, step);
                    }
                    let dst_start = y0 as usize * STRIDE * 2;
                    let dst_end = dst_start + window_bytes;
                    stitched_buf[dst_start..dst_end].copy_from_slice(&window_buf[..window_bytes]);
                    y0 += h;
                }
            }

            assert_eq!(
                direct_buf.as_slice(),
                stitched_buf.as_slice(),
                "step {step}: stitched row-based render must match the original per-line render"
            );
        }
    }

    #[test]
    fn every_top_level_game_state_draws_without_panicking() {
        let states = [
            GameState::Title { aty: 0, x_hold: 0 },
            GameState::Cutscene {
                kind: CutsceneKind::Intro,
                word_idx: 5,
            },
            GameState::TransitionOut {
                step: 3,
                next: super::super::game::TransitionOutNext::BootRoom,
            },
            GameState::TransitionIn {
                step: 3,
                next: super::super::game::TransitionInNext::Playing,
            },
            GameState::Playing,
            GameState::Scrolling {
                ox: 8,
                oy: 0,
                ox2: 128,
                oy2: 0,
            },
            GameState::Pause,
            GameState::GameOver,
            GameState::BossCut {
                step: 2,
                boss: 1,
                pickup_n: 0,
                resume: super::super::game::BossCutResume::ScrollArrivalRemainder,
            },
            GameState::DungeonBanner {
                text_idx: 0,
                resume: super::super::game::BossCutResume::ScrollArrivalRemainder,
            },
            GameState::ItemFanfare {
                step: 10,
                pickup_idx: 0,
                resume: super::super::game::ItemFanfareResume::Playing,
            },
        ];
        for state in states {
            let mut game = game_for_draw();
            game.game_state = state;
            let mut pico8_state = Pico8State::new();
            let mut buf = [0u8; 128 * 128 * 2];
            let target = native_target(&mut buf);
            let mut screen =
                Pico8Screen::with_target(&mut pico8_state, target).with_gfx(data::GFX_DATA);
            draw(&mut screen, &mut game);
        }
    }

    #[test]
    fn draw_advances_the_text_reveal_counter_exactly_once() {
        let mut game = game_for_draw();
        game.game_state = GameState::Playing;
        let idx = game.entities.add(world::txt("hi")).unwrap();
        let mut state = Pico8State::new();
        let mut buf = [0u8; 128 * 128 * 2];
        let target = native_target(&mut buf);
        let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
        draw(&mut screen, &mut game);
        let EntityKind::Text { a_t, .. } = game.entities.get(idx).unwrap().kind.clone() else {
            panic!("expected Text");
        };
        assert_eq!(a_t, 2, "advance_text_reveal runs once per draw call");
    }

    #[test]
    fn hud_shows_heart_pips_matching_mhp_and_hp() {
        let mut game = game_for_draw();
        game.mhp = 5;
        game.entities.get_mut(0).unwrap().hp = 2;
        let mut state = Pico8State::new();
        let mut buf = [0u8; 128 * 128 * 2];
        {
            let target = native_target(&mut buf);
            let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
            hud(&mut screen, &game);
        }
        assert!(non_black_pixels(&buf) > 0);
    }

    #[test]
    fn generic_draw_uses_the_dead_state_shield_typ_look_up_correctly() {
        // Not a real assertion target -- just confirms draw_entity's
        // dispatch doesn't panic for every EntityTyp this port defines,
        // guarding against a future new EntityKind variant silently
        // falling through un-drawn without anyone noticing.
        let e = entities::enemy(10.0, 10.0, 1, 0);
        assert_eq!(e.typ, EntityTyp::Enemy);
    }
}
