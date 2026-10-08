/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The top-level game state machine — `_init()`'s title/slot-select
//! loop, `_update60()`'s room-transition/normal-play dispatch,
//! `pause()`, `game_over()`, `cutscene()`, `transition_out`/`_in()`,
//! `scroll()`, `boss_cut()`, and `flag_tab[2]`'s door teleport. See
//! [`super::game::GameState`]'s doc comment for the general "blocking
//! loop → multi-tick state" adaptation this module implements.
//!
//! Non-draw logic only (state transitions, timers, spawns, stat
//! changes) — pixel drawing for every one of these screens is a
//! separate, not-yet-built Phase 9 draw path, same as every other
//! phase of this port so far.

use super::bosses;
use super::data;
use super::draw;
use super::entities;
use super::game::{
    BloodMoonGame, BossCutResume, CutsceneKind, GameState, ItemFanfareResume, TransitionInNext,
    TransitionOutNext,
};
use super::game::{EntityKind, EntityTyp};
use super::player::{self, TileEffect};
use super::world::{self, SecretEffect};
use supren_no_panic::no_panic;

// SFX 15 has 32 notes at 13 PICO-8 ticks each. The source keeps attempting
// SFX 0 until this sound ends; at the game's 60 Hz update rate that is 208 frames.
const BOSS_DEATH_SFX_TICKS: u8 = 208;

const TRANSITION_STEPS: i32 = 16;
/// `boss_cut()`'s `for i=0,12 do` (`blood_moon.p8:1559`) — 13 iterations.
const BOSS_CUT_STEPS: i32 = 13;
/// [`GameState::ItemFanfare`]'s own doc comment explains why this is a
/// fixed substitute rather than derived from anything — chosen to read
/// as a deliberate "hold the item up" beat (about 3/4 of a second at
/// this port's 60Hz tick), not measured from any real audio length.
const ITEM_FANFARE_FRAMES: i32 = 45;

/// `_update60()` (`blood_moon.p8:84-126`), generalized to dispatch on
/// [`GameState`] first — the source's own `_update60` body *is*
/// [`playing_update`]/[`scrolling_update`] (the only two states PICO-8
/// itself ever calls every real frame); every other state here
/// corresponds to a *different* top-level function the source calls
/// instead of `_update60` while a blocking loop is in progress.
#[no_panic]
pub fn game_update(game: &mut BloodMoonGame) {
    if game.boss_death_sfx_ticks > 0 && game.pending_sfx.is_none() {
        game.pending_sfx = Some(0);
        game.boss_death_sfx_ticks -= 1;
    }
    game.an += 1;
    if game.an > 20 {
        game.an = 0;
    }
    game.flash = false;

    match game.game_state {
        GameState::Title { aty, x_hold } => title_update(game, aty, x_hold),
        GameState::Cutscene { kind, word_idx } => cutscene_update(game, kind, word_idx),
        GameState::TransitionOut { step, next } => transition_out_update(game, step, next),
        GameState::TransitionIn { step, next } => transition_in_update(game, step, next),
        GameState::Playing => playing_update(game),
        GameState::Scrolling { ox, oy, ox2, oy2 } => scrolling_update(game, ox, oy, ox2, oy2),
        GameState::Pause => pause_update(game),
        GameState::GameOver => game_over_update(game),
        GameState::BossCut {
            step,
            boss,
            pickup_n,
            resume,
        } => boss_cut_update(game, step, boss, pickup_n, resume),
        GameState::DungeonBanner { text_idx, resume } => {
            dungeon_banner_update(game, text_idx, resume)
        }
        GameState::ItemFanfare {
            step,
            pickup_idx,
            resume,
        } => item_fanfare_update(game, step, pickup_idx, resume),
    }

    if game.save_exit {
        save_active_slot(game);
        game.save_exit = false;
    }
}

/// `save(slot)` (`blood_moon.p8:1172-1200`) as actually invoked from
/// `_update60`'s `save_exit` drain. The source's own `save()` *always*
/// fully heals the player as its first two lines (`hp = mhp; pl().hp =
/// hp`) before persisting anything — not a side effect specific to any
/// one save trigger, so every path that sets `save_exit` (the `int()`
/// save-statue touch, the blood pickup) gets it for free here, matching
/// the source's single shared `save()` entry point. Missing this
/// entirely was a real bug: statues correctly triggered a save, but
/// never actually restored the player's health the way touching one is
/// supposed to.
// Only called when `game.save_exit` is set, but without a real call
// boundary inlines unconditionally into `game_update`. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn save_active_slot(game: &mut BloodMoonGame) {
    let mhp = game.mhp;
    if let Some(p) = game.pl_mut() {
        p.hp = mhp;
    }
    if let Some(slot) = game.active_slot {
        let save = game.to_save_data();
        if let Some(saved) = game.slots.slots.get_mut(slot) {
            *saved = Some(save);
        }
    }
}

/// `run()` — PICO-8's own "restart the cart" builtin, called by both
/// `outro()` and `game_over()`. Regular `peek`/`poke`'d memory (which is
/// how `save`/`load_bin` persist slots, *not* PICO-8's separate
/// `cartdata()` API) survives `run()` within the same cart session, so
/// this preserves `slots` and resets everything else — exactly matching
/// what a fresh `_init()` would see.
#[no_panic]
fn full_reset(game: &mut BloodMoonGame) {
    let slots = game.slots;
    *game = BloodMoonGame::new(slots);
}

// ── Title (`_init`'s slot-select loop, `blood_moon.p8:30-61`) ──────────

// `game_update`'s `match game.game_state` runs exactly one of these eleven
// handlers per call, but without real call boundaries they all inline
// together into `game_update` regardless. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn title_update(game: &mut BloodMoonGame, aty: i32, x_hold: i32) {
    let x_hold = if game.btn(4) { x_hold + 1 } else { 0 };
    let previous_aty = aty;
    let mut aty = aty;
    if game.btnp(3) {
        aty += 1;
    }
    if game.btnp(2) {
        aty -= 1;
    }
    aty = aty.clamp(0, 2);
    if aty != previous_aty {
        game.pending_sfx = Some(8);
    }

    if x_hold == 60 || game.btnp(5) {
        game.pending_sfx = Some(1);
        let empty = !game.slots.slots[aty as usize]
            .map(|s| s.has_save())
            .unwrap_or(false);
        game.active_slot = Some(aty as usize);
        if x_hold == 60 || empty {
            // `new_game(aty)` (`blood_moon.p8:1159-1170`): reset the
            // slot's stats and location, persist it immediately (`save
            // (slot)`), then play the intro cutscene — the boot sequence
            // (`transition_out`/`load_bin`/...) resumes once that exits.
            game.slots.slots[aty as usize] = Some(super::game::BloodMoonSaveData::new_game());
            game.game_state = GameState::Cutscene {
                kind: CutsceneKind::Intro,
                word_idx: 0,
            };
        } else {
            game.game_state = GameState::TransitionOut {
                step: 0,
                next: TransitionOutNext::BootRoom,
            };
        }
        return;
    }
    game.game_state = GameState::Title { aty, x_hold };
}

// ── Cutscene (`blood_moon.p8:1914-1948`, played by `intro`/`outro`) ────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn cutscene_update(game: &mut BloodMoonGame, kind: CutsceneKind, word_idx: i32) {
    if game.btnp(4) || game.btnp(5) {
        match kind {
            CutsceneKind::Intro => {
                game.game_state = GameState::TransitionOut {
                    step: 0,
                    next: TransitionOutNext::BootRoom,
                };
            }
            CutsceneKind::Outro => full_reset(game),
        }
        return;
    }
    // `i += 1` (`blood_moon.p8:1940`) — only while words remain; once
    // exhausted the source's own `if i <= #b_st` guard stops advancing
    // it, so clamp the same way rather than counting forever.
    let word_count = crate::text_ext::split_byte(draw::cutscene_text(kind), b' ').count() as i32;
    let advanced = (word_idx + 1).min(word_count);
    game.game_state = GameState::Cutscene {
        kind,
        word_idx: advanced,
    };
}

// ── Transition wipes (`blood_moon.p8:759-782`) ──────────────────────────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn transition_out_update(game: &mut BloodMoonGame, step: i32, next: TransitionOutNext) {
    if step == 0 {
        game.pending_music = Some(-1);
    }
    let advanced = step + 1;
    if advanced < TRANSITION_STEPS {
        game.game_state = GameState::TransitionOut {
            step: advanced,
            next,
        };
        return;
    }
    match next {
        TransitionOutNext::BootRoom => boot_active_slot(game),
        TransitionOutNext::DoorTeleport => {
            door_teleport_instant(game);
            game.game_state = GameState::TransitionIn {
                step: 0,
                next: TransitionInNext::DoorArrival,
            };
        }
        TransitionOutNext::GameOver => {
            game.game_state = GameState::GameOver;
        }
    }
}

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn transition_in_update(game: &mut BloodMoonGame, step: i32, next: TransitionInNext) {
    let advanced = step + 1;
    if advanced < TRANSITION_STEPS {
        game.game_state = GameState::TransitionIn {
            step: advanced,
            next,
        };
        return;
    }
    match next {
        TransitionInNext::Playing => game.game_state = GameState::Playing,
        TransitionInNext::DoorArrival => {
            let effect = world::load_secret(game, game.mx + game.my * 16);
            match effect {
                SecretEffect::None => finish_door_arrival(game),
                SecretEffect::SpawnBoss { boss, pickup_n } => {
                    game.game_state = GameState::BossCut {
                        step: 0,
                        boss,
                        pickup_n,
                        resume: BossCutResume::DoorArrivalRemainder,
                    };
                }
                SecretEffect::ShowDungeonBanner { text_idx } => {
                    game.game_state = GameState::DungeonBanner {
                        text_idx,
                        resume: BossCutResume::DoorArrivalRemainder,
                    };
                }
            }
        }
    }
}

/// `_init()`'s boot sequence, the part between `transition_out()` and
/// `transition_in()` (`blood_moon.p8:65-73`): `load_bin`/`load_mem` are
/// one-time-at-boot only in the source (`load_mem()` re-decodes the
/// embedded hex blob into extended memory every boot, but this port's
/// `data::EXT_MEM` is already the decoded, verified result baked in at
/// build time — no per-boot re-decode needed). Sets its own next
/// [`GameState`] (either straight to [`GameState::TransitionIn`], or via
/// [`GameState::BossCut`] first if this room's secret is a boss
/// trigger — see [`super::game::BossCutResume`]'s doc comment for why).
#[no_panic]
fn boot_active_slot(game: &mut BloodMoonGame) {
    let Some(slot) = game.active_slot else { return };
    let save = game
        .slots
        .slots
        .get(slot)
        .copied()
        .flatten()
        .unwrap_or_default();
    game.load_save_fields(&save);
    game.pending_music = Some(game.room_music());
    // `an = 0` (`blood_moon.p8:66`) -- the water-tile-flip/shadow-blink
    // animation counter, explicitly reset as part of the boot sequence
    // (it may already be nonzero from having incremented all through
    // the title screen).
    game.an = 0;
    game.entities.clear();
    let idx = game
        .entities
        .add(entities::player(game.safe_x, game.safe_y));
    // `load_bin(slot)`'s `hp = peek(24097+sl)` feeds `object()`'s own
    // `hp = hp` default -- and `save(slot)` always writes `hp=mhp`
    // before persisting (a full heal on every save), so the loaded
    // value is always exactly `mhp` for any real save. Set explicitly
    // here since this port's `player()` constructor (unlike the
    // source's implicit-global default) takes no such ambient value.
    let mhp = game.mhp;
    if let Some(idx) = idx
        && let Some(p) = game.entities.get_mut(idx)
    {
        p.hp = mhp;
    }
    game.p1 = world::load_map(game, game.mx, game.my, 0, 0);
    let effect = world::load_secret(game, game.mx + game.my * 16);
    match effect {
        SecretEffect::None => finish_boot_after_secret(game),
        SecretEffect::SpawnBoss { boss, pickup_n } => {
            game.game_state = GameState::BossCut {
                step: 0,
                boss,
                pickup_n,
                resume: BossCutResume::BootRemainder,
            };
        }
        SecretEffect::ShowDungeonBanner { text_idx } => {
            game.game_state = GameState::DungeonBanner {
                text_idx,
                resume: BossCutResume::BootRemainder,
            };
        }
    }
}

/// `_init()`'s own remaining statements after `load_secret()` returns
/// (`blood_moon.p8:72-76`), run either directly from
/// [`boot_active_slot`] or, if a boss triggered, once
/// [`GameState::BossCut`] finishes.
#[no_panic]
fn finish_boot_after_secret(game: &mut BloodMoonGame) {
    world::spawn(game);
    world::load_objs(game);
    game.bombs = game.bombs.clamp(0, 99);
    game.arrows = game.arrows.clamp(0, 99);
    game.game_state = GameState::TransitionIn {
        step: 0,
        next: TransitionInNext::Playing,
    };
}

/// `flag_tab[2]`'s own remaining statement after `load_secret()`
/// returns (`blood_moon.p8:355`).
#[no_panic]
fn finish_door_arrival(game: &mut BloodMoonGame) {
    world::load_objs(game);
    game.pending_music = Some(game.room_music());
    game.game_state = GameState::Playing;
    game.pending_music = Some(game.room_music());
}

/// `_update60`'s room-transition branch's own remaining statements
/// after `load_secret()` returns (`blood_moon.p8:103-105`).
#[no_panic]
fn finish_scroll_arrival(game: &mut BloodMoonGame) {
    world::load_objs(game);
    if let Some((x, y)) = game.pl().map(|p| (p.x, p.y)) {
        game.safe_x = x;
        game.safe_y = y;
    }
    game.game_state = GameState::Playing;
}

// ── Playing (`_update60`'s normal per-entity branch) ────────────────────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn playing_update(game: &mut BloodMoonGame) {
    if game.mx != game.mx2 || game.my != game.my2 {
        begin_room_transition(game);
        return;
    }
    if game.btnp(6) {
        game.game_state = GameState::Pause;
        return;
    }
    if !update_all_entities(game) {
        return; // player died or won this frame -- state already changed
    }
    // `pl().pl = item[8]+2; pl().lv = item[8]+1` (`blood_moon.p8:115-116`)
    // -- armor level (`item[8]`, 1-based; `items[7]` 0-based here) drives
    // both the player's draw palette and effective combat level.
    let armor = game.items[7] as i32;
    let mhp = game.mhp;
    if let Some(p) = game.pl_mut() {
        p.pl = armor + 2;
        p.lv = armor + 1;
        // `_draw()`'s own `hp = clamp(0,mhp,pl().hp); pl().hp = hp`
        // (`blood_moon.p8:129-130`) — ported here instead of in the draw
        // path itself: `_draw()` only ever runs once per real frame in
        // the source (strict `_update`/`_draw` alternation), so doing
        // this clamp as the last step of the frame's *update* has the
        // same once-per-frame effect without making draw (which this
        // port may call independently of a new tick, e.g. a plain
        // repaint) a place that mutates game state.
        p.hp = p.hp.max(0).min(mhp);
    }
}

/// `mx != mx2 or my != my2` (`blood_moon.p8:88-98`), up to the
/// `scroll(offx,offy)` call — the instant part (loading both map
/// halves, computing the pan offset) runs immediately; the pan itself
/// becomes [`GameState::Scrolling`].
#[no_panic]
fn begin_room_transition(game: &mut BloodMoonGame) {
    game.p2 = world::load_map(game, game.mx, game.my, 16, 0);
    let mut offx = 0;
    let mut offy = 0;
    if game.mx2 > game.mx {
        offx = 128;
    }
    if game.mx2 < game.mx {
        offx = -128;
    }
    if game.my2 > game.my {
        offy = 112;
    }
    if game.my2 < game.my {
        offy = -112;
    }
    game.mx = game.mx2;
    game.my = game.my2;
    game.p1 = world::load_map(game, game.mx, game.my, 0, 0);
    game.game_state = GameState::Scrolling {
        ox: offx,
        oy: offy,
        ox2: offx,
        oy2: offy,
    };
}

/// `scroll(ox,oy)` (`blood_moon.p8:709-740`)'s per-frame body, plus the
/// trailing cleanup + `dump/spawn/load_secret/load_objs` once it
/// reaches `(0,0)` (`blood_moon.p8:99-105`).
// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn scrolling_update(game: &mut BloodMoonGame, ox: i32, oy: i32, ox2: i32, oy2: i32) {
    let oxs = if ox < 0 {
        4
    } else if ox > 0 {
        -4
    } else {
        0
    };
    let oys = if oy < 0 {
        4
    } else if oy > 0 {
        -4
    } else {
        0
    };
    let (next_ox, next_oy) = (ox + oxs, oy + oys);
    for (_, e) in game.entities.iter_mut() {
        e.x += oxs as f32;
        e.y += oys as f32;
    }
    if next_ox != 0 || next_oy != 0 {
        game.game_state = GameState::Scrolling {
            ox: next_ox,
            oy: next_oy,
            ox2,
            oy2,
        };
        return;
    }
    for i in 16..32i32 {
        for j in 0..14i32 {
            game.mset(i, j, 0);
        }
    }
    game.entities.dumploop();
    world::spawn(game);
    let effect = world::load_secret(game, game.mx + game.my * 16);
    match effect {
        SecretEffect::None => finish_scroll_arrival(game),
        SecretEffect::SpawnBoss { boss, pickup_n } => {
            game.game_state = GameState::BossCut {
                step: 0,
                boss,
                pickup_n,
                resume: BossCutResume::ScrollArrivalRemainder,
            };
        }
        SecretEffect::ShowDungeonBanner { text_idx } => {
            game.game_state = GameState::DungeonBanner {
                text_idx,
                resume: BossCutResume::ScrollArrivalRemainder,
            };
        }
    }
}

// ── Pause (`blood_moon.p8:1218-1247`) ───────────────────────────────────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn pause_update(game: &mut BloodMoonGame) {
    let previous_item = game.i_ch;
    if game.btnp(1) {
        game.i_ch += 1;
    }
    if game.btnp(0) {
        game.i_ch -= 1;
    }
    game.i_ch = game.i_ch.clamp(1, 6);
    if game.i_ch != previous_item {
        game.pending_sfx = Some(8);
    }
    if game.btnp(6) {
        game.game_state = GameState::Playing;
    }
}

// ── Game over (`blood_moon.p8:1202-1215`) ───────────────────────────────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn game_over_update(game: &mut BloodMoonGame) {
    if game.pending_music.is_none() {
        game.pending_music = Some(63);
    }
    if game.btn(5) {
        full_reset(game);
    }
}

// ── Boss cut (`blood_moon.p8:1556-1566`) ────────────────────────────────

// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn boss_cut_update(
    game: &mut BloodMoonGame,
    step: i32,
    boss: u8,
    pickup_n: i32,
    resume: BossCutResume,
) {
    if step == 0 {
        bosses::lock_boss(game);
        game.pending_music = Some(-1);
    }
    if let Some(p) = game.pl_mut() {
        p.y -= 1.0;
    }
    let advanced = step + 1;
    if advanced < BOSS_CUT_STEPS {
        game.game_state = GameState::BossCut {
            step: advanced,
            boss,
            pickup_n,
            resume,
        };
        return;
    }
    if let Some(p) = game.pl() {
        game.safe_y = p.y;
    }
    game.boss_pickup_n = pickup_n;
    spawn_boss_set(game, boss, pickup_n);
    game.pending_music = Some(52);
    match resume {
        BossCutResume::BootRemainder => finish_boot_after_secret(game),
        BossCutResume::ScrollArrivalRemainder => finish_scroll_arrival(game),
        BossCutResume::DoorArrivalRemainder => finish_door_arrival(game),
    }
}

// ── Dungeon-name banner (`sec_table[10]`, `blood_moon.p8:1289-1305`) ────

/// The banner sits frozen on screen (no entity updates run — same as
/// `Pause`) until dismissed with ❎/🅾️, matching the source's own
/// blocking `repeat...until btnp(🅾️) or btnp(❎)` wait exactly (unlike
/// `game_over()`'s `btn`, this one really is `btnp`/just-pressed).
// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn dungeon_banner_update(game: &mut BloodMoonGame, text_idx: usize, resume: BossCutResume) {
    if !(game.btnp(4) || game.btnp(5)) {
        return;
    }
    game.entities.remove(text_idx);
    game.sv_loc();
    match resume {
        BossCutResume::BootRemainder => finish_boot_after_secret(game),
        BossCutResume::ScrollArrivalRemainder => finish_scroll_arrival(game),
        BossCutResume::DoorArrivalRemainder => finish_door_arrival(game),
    }
}

// ── Item pickup fanfare (`item_cut`, `blood_moon.p8:1896-1912`) ─────────

/// `item_cut(this)`'s own blocking wait — see [`GameState::ItemFanfare`]'s
/// doc comment for why [`ITEM_FANFARE_FRAMES`] substitutes for the
/// source's real "wait for the jingle to finish" condition. No entity
/// updates run while this is active (same as `Pause`/`BossCut`/
/// `DungeonBanner`) — the pickup's own bob animation is correspondingly
/// frozen too, matching the source exactly (its `.update` doesn't run
/// again until `_update60` itself resumes, which only happens once this
/// wait ends).
// See `title_update`'s doc comment.
#[inline(never)]
#[no_panic]
fn item_fanfare_update(
    game: &mut BloodMoonGame,
    step: i32,
    pickup_idx: usize,
    resume: ItemFanfareResume,
) {
    if step == 0 {
        game.pending_music = Some(0);
    }
    let advanced = step + 1;
    if advanced < ITEM_FANFARE_FRAMES {
        game.game_state = GameState::ItemFanfare {
            step: advanced,
            pickup_idx,
            resume,
        };
        return;
    }
    // `pl().sp = 128` (`blood_moon.p8:1910`) + the collision handler's
    // own trailing `del(earr,this)` (`blood_moon.p8:1508`) — the latter
    // only actually runs once `item_cut` returns, matching this timing
    // exactly rather than removing the pickup at collection time.
    if let Some(p) = game.pl_mut() {
        p.sp = 128;
    }
    game.entities.remove(pickup_idx);
    match resume {
        ItemFanfareResume::Playing => {
            game.game_state = GameState::Playing;
            game.pending_music = Some(game.room_music());
        }
        ItemFanfareResume::Outro => {
            game.pending_music = Some(36);
            game.game_state = GameState::Cutscene {
                kind: CutsceneKind::Outro,
                word_idx: 0,
            };
        }
        ItemFanfareResume::DoorTeleportAndSave => {
            // `flag_tab[2](pl())` + `save_exit = true`
            // (`blood_moon.p8:1493-1494`), run *after* `item_cut`
            // returns, not before/during it.
            apply_tile_effect(game, TileEffect::DoorTeleport);
            game.save_exit = true;
        }
    }
}

/// `sec_table[12..15]` (`blood_moon.p8:1306-1335`)'s own boss-spawn
/// bodies, minus the `boss_cut()` call itself (already run by
/// [`boss_cut_update`]'s steps).
#[no_panic]
fn spawn_boss_set(game: &mut BloodMoonGame, boss: u8, pickup_n: i32) {
    let gate = world::sec(game, 0.0, 0.0, 2, pickup_n);
    let _ = game.entities.add(gate);
    match boss {
        1 => {
            let _ = game.entities.add(bosses::boss1());
        }
        2 => {
            for i in 0..7i32 {
                let e = bosses::boss2(24.0 + i as f32 * 12.0, 16.0);
                let _ = game.entities.add(e);
            }
            for i in 1..=2i32 {
                let e = bosses::boss2(24.0, 16.0 + i as f32 * 12.0);
                let _ = game.entities.add(e);
                let e = bosses::boss2(96.0, 16.0 + i as f32 * 12.0);
                let _ = game.entities.add(e);
            }
        }
        3 => {
            for (x, y) in [(36.0, 64.0), (92.0, 64.0), (60.0, 32.0)] {
                let e = bosses::boss3(game, x, y);
                let _ = game.entities.add(e);
            }
        }
        4 => {
            let _ = game.entities.add(bosses::boss4());
        }
        _ => {}
    }
}

// ── Door teleport (`flag_tab[2]`, `blood_moon.p8:336-357`) ──────────────

/// The instant part of a door teleport, between `transition_out()` and
/// `transition_in()`: move to the destination room/tile, reload the
/// map, clear non-player entities, respawn. `load_secret`/`load_objs`
/// are deliberately *not* called here — see [`TransitionOutNext::
/// DoorTeleport`]'s doc comment for why they wait for
/// [`TransitionInNext::DoorArrival`] instead.
#[no_panic]
fn door_teleport_instant(game: &mut BloodMoonGame) {
    let room = game.mx + game.my * 16;
    let (dest_room, dest_tile) = data::door_destination(room);
    game.mx = dest_room % 16;
    game.my = dest_room / 16;
    game.mx2 = game.mx;
    game.my2 = game.my;
    let (x, y) = ((dest_tile % 16) as f32 * 8.0, (dest_tile / 16) as f32 * 8.0);
    if let Some(p) = game.pl_mut() {
        p.x = x;
        p.y = y;
    }
    game.safe_x = x;
    game.safe_y = y;
    game.p1 = world::load_map(game, game.mx, game.my, 0, 0);
    game.entities.dumploop();
    world::spawn(game);
}

// ── Tile-effect / pickup-effect consumers ───────────────────────────────

/// [`TileEffect::DoorTeleport`]/[`TileEffect::Hazard`]'s actual effects —
/// see those variants' own doc comments in `player.rs` for the source
/// references. Hazard is a no-op while the player is mid-jump (`this.typ
/// == "jump"`, `blood_moon.p8:359`).
#[no_panic]
fn apply_tile_effect(game: &mut BloodMoonGame, effect: TileEffect) {
    match effect {
        TileEffect::None => {}
        TileEffect::DoorTeleport => {
            game.pending_sfx = Some(6);
            game.game_state = GameState::TransitionOut {
                step: 0,
                next: TransitionOutNext::DoorTeleport,
            };
        }
        TileEffect::Hazard => {
            let is_jump = game.pl().map(|p| p.typ == EntityTyp::Jump).unwrap_or(false);
            if is_jump {
                return;
            }
            let (safe_x, safe_y) = (game.safe_x, game.safe_y);
            if let Some(p) = game.pl_mut() {
                p.hp -= 1;
                p.x = safe_x;
                p.y = safe_y;
                p.state = 3;
                p.hsp = 0.0;
                p.vsp = 0.0;
            }
            game.pending_sfx = Some(3);
        }
    }
}

// ── The per-entity dispatch loop (`for e in all(earr) do e:update() end`,
// base `object.update`'s own `this.s_table[this.state](this)` +
// `delete()` wiring per-subtype) ────────────────────────────────────────

/// Returns `false` if this frame's state was already changed out from
/// under [`playing_update`] (player died or won) — the caller must stop
/// processing this frame immediately, matching the source's own control
/// flow never returning to `_update60`'s remaining lines once
/// `game_over()`/`outro()` are entered.
#[no_panic]
fn update_all_entities(game: &mut BloodMoonGame) -> bool {
    let mut indices: heapless::Vec<usize, { super::game::MAX_ENTITIES }> = heapless::Vec::new();
    for (i, _) in game.entities.iter() {
        let _ = indices.push(i);
    }
    for &idx in indices.iter() {
        // Base `object.update`'s own `this.bpl = this.pl` (`blood_moon.
        // p8:184`) — refreshed unconditionally for *every* entity, every
        // frame, before its own `s_table` dispatch runs (so a hitstun
        // flash's own `bpl` override, set *during* that dispatch, isn't
        // immediately clobbered back to `pl` until the flash itself ends
        // and stops touching `bpl`). This was previously never applied
        // at all outside the hitstun flash's own direct writes, so every
        // entity's `pl` (sword=14, armor-tinted player, per-enemy/boss
        // palettes, ...) never reached `bpl` — the field `draw_object_
        // generic`'s `set_pal(this.bpl)` actually reads — leaving
        // everything drawn with palette 0 instead of its real one.
        let Some(slot) = game.entities.get_mut(idx) else {
            continue; // removed earlier this frame by another entity's update
        };
        slot.bpl = slot.pl;
        let Some(e) = game.entities.get(idx) else {
            continue;
        };
        match e.kind.clone() {
            EntityKind::Player(_) => {
                let btn_held = game.btn_held;
                let btnp_x = game.btnp(4);
                let btnp_o = game.btnp(5);
                if let Some(effect) = player::update_player(game, btn_held, btnp_x, btnp_o) {
                    apply_tile_effect(game, effect);
                }
                if !matches!(game.game_state, GameState::Playing) {
                    return false; // a door teleport started this frame
                }
                if let Some(p) = game.pl()
                    && p.hp <= 0
                {
                    game.game_state = GameState::TransitionOut {
                        step: 0,
                        next: TransitionOutNext::GameOver,
                    };
                    return false;
                }
            }
            EntityKind::Enemy { .. } => {
                if !entities::update_enemy(game, idx) {
                    // `enemy(x,y,n).df` (`blood_moon.p8:1107-1111`) — a
                    // poof particle *and* a pickup drop, not just the
                    // drop alone (the poof was missing entirely: the
                    // only visible sign an enemy died was that a pickup
                    // sometimes appeared, with no death animation at all).
                    if let Some(e) = game.entities.get(idx) {
                        let (x, y) = (e.x, e.y);
                        let _ = game.entities.add(entities::a_obj(x, y, 160));
                        entities::spawn_pickup(game, x, y);
                    }
                    game.entities.remove(idx);
                }
            }
            EntityKind::Boss1
            | EntityKind::Boss2 { .. }
            | EntityKind::Boss3
            | EntityKind::Boss4 => {
                let result = bosses::update_boss(game, idx, game.boss_pickup_n);
                if result.flash {
                    game.flash = true;
                }
                if !result.alive {
                    game.entities.remove(idx);
                    if let Some(pickup_n) = result.defeated {
                        game.pending_sfx = Some(15);
                        game.pending_music = Some(-1);
                        game.boss_death_sfx_ticks = BOSS_DEATH_SFX_TICKS;
                        let _ = game.entities.add(entities::pickup(64.0, 56.0, pickup_n));
                    }
                }
            }
            EntityKind::Sword { .. } | EntityKind::Projectile { .. } => {
                if !entities::update_damage(game, idx) {
                    game.entities.remove(idx);
                }
            }
            EntityKind::Bomb { .. } => {
                if !entities::update_bomb(game, idx) {
                    game.entities.remove(idx);
                }
            }
            EntityKind::Explosion { .. } => {
                if !entities::update_explosion(game, idx) {
                    game.entities.remove(idx);
                }
            }
            EntityKind::Anim { .. } => {
                if !entities::update_anim(game, idx) {
                    game.entities.remove(idx);
                }
            }
            EntityKind::Pickup { .. } => {
                let (alive, result) = entities::update_pickup(game, idx);
                if result.item_fanfare {
                    // `item_cut(this)`: reposition the collected pickup
                    // over the player's head and freeze -- see
                    // `GameState::ItemFanfare`'s own doc comment for why
                    // it must stay alive (not removed) through the whole
                    // wait. `door_teleport`/`request_save`/`win` are
                    // deferred to the fanfare's own resume (matching the
                    // source's real order: `item_cut(this)` blocks
                    // *before* `flag_tab[2](pl())`/`outro()` ever runs),
                    // not applied immediately here.
                    if let Some(p) = game.pl() {
                        let (px, py, pz) = (p.x, p.y, p.z);
                        if let Some(pickup_e) = game.entities.get_mut(idx) {
                            pickup_e.x = px;
                            pickup_e.y = py - 8.0;
                            pickup_e.z = pz;
                        }
                    }
                    if let Some(p) = game.pl_mut() {
                        p.sp = 133;
                        p.a_time = 0;
                        p.hsp = 0.0;
                        p.vsp = 0.0;
                        p.dir = 0;
                    }
                    let resume = if result.win {
                        ItemFanfareResume::Outro
                    } else if result.door_teleport {
                        ItemFanfareResume::DoorTeleportAndSave
                    } else {
                        ItemFanfareResume::Playing
                    };
                    game.game_state = GameState::ItemFanfare {
                        step: 0,
                        pickup_idx: idx,
                        resume,
                    };
                    return false;
                }
                if !alive {
                    game.entities.remove(idx);
                }
                if !matches!(game.game_state, GameState::Playing) {
                    return false;
                }
            }
            EntityKind::Interactable { .. } => {
                if world::update_interactable(game, idx) {
                    game.pending_sfx = Some(11);
                    game.save_exit = true;
                }
            }
            EntityKind::Secret { .. } => world::update_secret(game, idx),
            // `txt(...)`'s own `o.update = function(this) end` — a
            // literal no-op, see `EntityKind::Text`'s doc comment.
            EntityKind::Text { .. } => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood_moon::game::{BloodMoonGame, BloodMoonSaveData, BloodMoonSaveSlots};

    fn holding_down(game: &mut BloodMoonGame) {
        game.btn_prev = game.btn_held;
        game.btn_held = 1 << 4; // ❎
    }

    fn releasing(game: &mut BloodMoonGame) {
        game.btn_prev = game.btn_held;
        game.btn_held = 0;
    }

    #[test]
    fn title_x_hold_resets_when_button_released() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        holding_down(&mut game);
        game_update(&mut game);
        let GameState::Title { x_hold, .. } = game.game_state else {
            panic!("expected Title")
        };
        assert_eq!(x_hold, 1);
        releasing(&mut game);
        game_update(&mut game);
        let GameState::Title { x_hold, .. } = game.game_state else {
            panic!("expected Title")
        };
        assert_eq!(x_hold, 0);
    }

    #[test]
    fn title_x_hold_60_frames_forces_a_new_game_even_on_a_used_slot() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.slots.slots[0] = Some(BloodMoonSaveData {
            mhp: 5,
            ..BloodMoonSaveData::empty()
        });
        for _ in 0..60 {
            holding_down(&mut game);
            game_update(&mut game);
        }
        assert!(matches!(
            game.game_state,
            GameState::Cutscene {
                kind: CutsceneKind::Intro,
                ..
            }
        ));
        assert_eq!(game.active_slot, Some(0));
        // The held-reset must have overwritten the slot with a fresh
        // save, not kept the old mhp=5.
        assert_eq!(game.slots.slots[0].unwrap().mhp, 3);
    }

    #[test]
    fn title_o_press_on_an_existing_save_skips_the_intro_cutscene() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.slots.slots[0] = Some(BloodMoonSaveData::new_game());
        game.btn_prev = 0;
        game.btn_held = 1 << 5; // 🅾️
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::TransitionOut {
                step: 0,
                next: TransitionOutNext::BootRoom
            }
        ));
    }

    #[test]
    fn title_o_press_on_an_empty_slot_plays_the_intro_cutscene() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.btn_prev = 0;
        game.btn_held = 1 << 5;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::Cutscene {
                kind: CutsceneKind::Intro,
                ..
            }
        ));
    }

    #[test]
    fn cutscene_intro_exit_leads_into_the_boot_transition() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.game_state = GameState::Cutscene {
            kind: CutsceneKind::Intro,
            word_idx: 0,
        };
        game.btn_prev = 0;
        game.btn_held = 1 << 4;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::TransitionOut {
                step: 0,
                next: TransitionOutNext::BootRoom
            }
        ));
    }

    #[test]
    fn cutscene_outro_exit_fully_resets_the_game_but_keeps_slots() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.slots.slots[0] = Some(BloodMoonSaveData::new_game());
        game.mhp = 99; // live session state that must NOT survive the reset
        game.game_state = GameState::Cutscene {
            kind: CutsceneKind::Outro,
            word_idx: 0,
        };
        game.btn_prev = 0;
        game.btn_held = 1 << 4;
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::Title { .. }));
        assert_eq!(game.mhp, 0);
        assert!(game.slots.slots[0].is_some());
    }

    #[test]
    fn transition_out_takes_exactly_16_frames_then_boots_the_room() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.slots.slots[0] = Some(BloodMoonSaveData::new_game());
        game.game_state = GameState::TransitionOut {
            step: 0,
            next: TransitionOutNext::BootRoom,
        };
        for _ in 0..15 {
            game_update(&mut game);
            assert!(
                matches!(game.game_state, GameState::TransitionOut { .. }),
                "must still be transitioning"
            );
        }
        game_update(&mut game); // 16th frame
        assert!(matches!(
            game.game_state,
            GameState::TransitionIn {
                step: 0,
                next: TransitionInNext::Playing
            }
        ));
        assert!(game.pl().is_some(), "boot must have spawned the player");
        assert_eq!(game.mx, 7, "new_game's own spawn room");
        assert_eq!(
            game.an, 0,
            "boot must reset the animation counter (blood_moon.p8:66), \
             not leave whatever it drifted to during the title screen"
        );
    }

    #[test]
    fn transition_in_takes_exactly_16_frames_then_plays() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.game_state = GameState::TransitionIn {
            step: 0,
            next: TransitionInNext::Playing,
        };
        for _ in 0..15 {
            game_update(&mut game);
            assert!(matches!(game.game_state, GameState::TransitionIn { .. }));
        }
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::Playing));
    }

    #[test]
    fn pause_cycles_item_selection_and_exits_on_start() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.game_state = GameState::Pause;
        game.i_ch = 1;
        game.btn_prev = 0;
        game.btn_held = 1 << 1; // right
        game_update(&mut game);
        assert_eq!(game.i_ch, 2);
        game.btn_prev = game.btn_held;
        game.btn_held = 1 << 6; // start
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::Playing));
    }

    #[test]
    fn pressing_start_during_play_opens_the_pause_menu() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let _ = game.entities.add(entities::player(50.0, 50.0));
        game.mx2 = game.mx;
        game.my2 = game.my;
        game.btn_prev = 0;
        game.btn_held = 1 << 6;
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::Pause));
    }

    #[test]
    fn game_over_waits_for_o_held_then_fully_resets() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.slots.slots[0] = Some(BloodMoonSaveData::new_game());
        game.game_state = GameState::GameOver;
        game_update(&mut game); // O not held -- stays
        assert!(matches!(game.game_state, GameState::GameOver));
        game.btn_held = 1 << 5;
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::Title { .. }));
        assert!(game.slots.slots[0].is_some());
    }

    #[test]
    fn player_death_transitions_to_the_game_over_wipe() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 0;
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::TransitionOut {
                step: 0,
                next: TransitionOutNext::GameOver
            }
        ));
    }

    #[test]
    fn scrolling_moves_entities_and_finishes_after_the_exact_step_count() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.game_state = GameState::Scrolling {
            ox: 8,
            oy: 0,
            ox2: 8,
            oy2: 0,
        };
        game_update(&mut game); // ox: 8 -> 4
        assert_eq!(game.entities.get(idx).unwrap().x, 46.0);
        game_update(&mut game); // ox: 4 -> 0, finishes
        assert!(matches!(game.game_state, GameState::Playing));
        assert_eq!(game.entities.get(idx).unwrap().x, 42.0);
    }

    #[test]
    fn boss_cut_pans_the_camera_for_exactly_13_frames_then_spawns_boss4() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.game_state = GameState::BossCut {
            step: 0,
            boss: 4,
            pickup_n: 3,
            resume: BossCutResume::ScrollArrivalRemainder,
        };
        for _ in 0..12 {
            game_update(&mut game);
            assert!(matches!(game.game_state, GameState::BossCut { .. }));
        }
        let y_before_last = game.entities.get(idx).unwrap().y;
        game_update(&mut game); // 13th frame
        assert!(matches!(game.game_state, GameState::Playing));
        assert_eq!(game.entities.get(idx).unwrap().y, y_before_last - 1.0);
        assert_eq!(game.safe_y, game.entities.get(idx).unwrap().y);
        let boss_count = game
            .entities
            .iter()
            .filter(|(_, e)| e.typ == EntityTyp::Enemy && matches!(e.kind, EntityKind::Boss4))
            .count();
        assert_eq!(boss_count, 1);
        let gate_count = game
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Secret { be: 2, .. }))
            .count();
        assert_eq!(gate_count, 1);
        assert_eq!(game.boss_pickup_n, 3);
    }

    #[test]
    fn boss2_trigger_spawns_all_11_segments() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        spawn_boss_set(&mut game, 2, 0);
        let count = game
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Boss2 { .. }))
            .count();
        assert_eq!(count, 11);
    }

    #[test]
    fn door_teleport_moves_the_player_and_updates_safe_position() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        let _ = game.entities.add(entities::player(10.0, 10.0));
        // Room 15 -> (87, 150) per the verified dump (leads back to spawn).
        game.mx = 15 % 16;
        game.my = 15 / 16;
        game.game_state = GameState::TransitionOut {
            step: 0,
            next: TransitionOutNext::DoorTeleport,
        };
        for _ in 0..16 {
            game_update(&mut game);
        }
        assert!(matches!(
            game.game_state,
            GameState::TransitionIn {
                next: TransitionInNext::DoorArrival,
                ..
            }
        ));
        assert_eq!((game.mx, game.my), (87 % 16, 87 / 16));
        assert_eq!((game.safe_x, game.safe_y), (48.0, 72.0)); // tile 150 = (6,9)*8
        for _ in 0..16 {
            game_update(&mut game);
        }
        assert!(matches!(game.game_state, GameState::Playing));
    }

    #[test]
    fn hazard_tile_effect_knocks_back_to_safe_position_and_damages() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.safe_x = 40.0;
        game.safe_y = 40.0;
        let idx = game.entities.add(entities::player(80.0, 80.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 3;
        apply_tile_effect(&mut game, TileEffect::Hazard);
        let p = game.entities.get(idx).unwrap();
        assert_eq!((p.x, p.y), (40.0, 40.0));
        assert_eq!(p.hp, 2);
        assert_eq!(p.state, 3);
    }

    #[test]
    fn hazard_tile_effect_is_ignored_while_jumping() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        let idx = game.entities.add(entities::player(80.0, 80.0)).unwrap();
        game.entities.get_mut(idx).unwrap().typ = EntityTyp::Jump;
        game.entities.get_mut(idx).unwrap().hp = 3;
        apply_tile_effect(&mut game, TileEffect::Hazard);
        assert_eq!(game.entities.get(idx).unwrap().hp, 3, "jump ignores hazard");
    }

    #[test]
    fn winning_item_pickup_plays_the_fanfare_before_the_outro_cutscene() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 3;
        let pickup_idx = game.entities.add(entities::pickup(50.0, 50.0, 10)).unwrap();
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::ItemFanfare {
                resume: ItemFanfareResume::Outro,
                ..
            }
        ));
        // The collected pickup stays alive (hovering over the player),
        // not removed on collection -- `del(earr,this)` only runs once
        // `item_cut` returns, matching `blood_moon.p8:1508`.
        assert!(game.entities.get(pickup_idx).is_some());
        assert_eq!(game.pl().unwrap().sp, 133, "held-up item pose");

        for _ in 0..ITEM_FANFARE_FRAMES {
            game_update(&mut game);
        }
        assert!(matches!(
            game.game_state,
            GameState::Cutscene {
                kind: CutsceneKind::Outro,
                ..
            }
        ));
        assert!(
            game.entities.get(pickup_idx).is_none(),
            "the fanfare pickup is removed once it ends"
        );
        assert_eq!(game.pl().unwrap().sp, 128, "restored to the base sprite");
    }

    #[test]
    fn ordinary_item_pickup_plays_the_fanfare_then_resumes_play() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 3;
        // n=2 -- an ordinary key item (sword etc.), not blood/win/stat.
        let _ = game.entities.add(entities::pickup(50.0, 50.0, 2));
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::ItemFanfare {
                resume: ItemFanfareResume::Playing,
                ..
            }
        ));

        for _ in 0..ITEM_FANFARE_FRAMES {
            game_update(&mut game);
        }
        assert!(matches!(game.game_state, GameState::Playing));
        assert_eq!(game.items[0], 1, "n=2 pickup still grants item[0]");
    }

    #[test]
    fn blood_pickup_plays_the_fanfare_then_door_teleports_and_saves() {
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(idx).unwrap().hp = 3;
        game.mhp = 3;
        let _ = game.entities.add(entities::pickup(50.0, 50.0, 15));
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert!(matches!(
            game.game_state,
            GameState::ItemFanfare {
                resume: ItemFanfareResume::DoorTeleportAndSave,
                ..
            }
        ));

        for _ in 0..ITEM_FANFARE_FRAMES {
            game_update(&mut game);
        }
        assert!(matches!(
            game.game_state,
            GameState::TransitionOut {
                next: TransitionOutNext::DoorTeleport,
                ..
            }
        ));
        assert_eq!(game.blood, 1);
    }

    #[test]
    fn every_entitys_bpl_is_refreshed_from_pl_each_frame() {
        // Regression test: `this.bpl = this.pl` (`blood_moon.p8:184`) is
        // the base `object.update`'s own unconditional per-frame refresh
        // -- `draw_object_generic`'s `set_pal(this.bpl)` is what actually
        // picks an entity's palette at draw time, so without this every
        // entity (sword=14, armor-tinted player, per-enemy/boss
        // palettes, ...) silently drew with palette 0 forever, no matter
        // what its own `pl` said.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let player_idx = game.entities.add(entities::player(50.0, 50.0)).unwrap();
        game.entities.get_mut(player_idx).unwrap().hp = 3;
        // Mid-swing (state 2, s_time not yet expired), so neither
        // `r_to_id` (the player's own state-2 behavior) nor `du_tab_2`'s
        // early-retract check (owner back to state 1) remove anything
        // before the sword's `bpl` can be checked this same frame.
        {
            let p = game.entities.get_mut(player_idx).unwrap();
            p.state = 2;
            p.s_time = 10.0;
        }
        let sword_idx = game
            .entities
            .add(entities::sword(50.0, 50.0, 112, 0, 2, 10.0, player_idx))
            .unwrap();
        assert_eq!(
            game.entities.get(sword_idx).unwrap().bpl,
            0,
            "bpl starts unset, only pl=14 is set at construction"
        );
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert_eq!(
            game.entities.get(sword_idx).unwrap().bpl,
            14,
            "bpl must be refreshed from pl every frame"
        );
    }

    #[test]
    fn touching_a_save_statue_heals_the_player_to_full() {
        // Regression test: `save(slot)` (`blood_moon.p8:1172-1174`)
        // always does `hp = mhp; pl().hp = hp` as its first two lines,
        // before persisting anything -- touching an `int()` save
        // trigger is supposed to fully heal, not just save. This was
        // entirely missing: `save_active_slot` used to only copy the
        // player's *current* (possibly damaged) hp into the save data.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        game.mhp = 5;
        let player_idx = game.entities.add(entities::player(24.0, 32.0)).unwrap();
        game.entities.get_mut(player_idx).unwrap().hp = 1; // damaged
        let _ = game.entities.add(world::int(3, 4));
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game); // touch triggers save_exit
        assert_eq!(
            game.entities.get(player_idx).unwrap().hp,
            5,
            "touching the statue must heal to full mhp"
        );
        assert_eq!(
            game.slots.slots[0].unwrap().hp,
            5,
            "and persist the healed hp"
        );
    }

    #[test]
    fn a_dying_enemy_spawns_a_poof_animation_not_just_a_pickup() {
        // Regression test: `enemy(x,y,n).df` (`blood_moon.p8:1107-1111`)
        // spawns `a_obj(this.x,this.y,160)` (a poof particle) *and*
        // `spawn_pickup(this)` on death -- only the pickup half was
        // ported, so a dying enemy had no visible death animation at
        // all, just an occasional item appearing where it stood.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        game.game_state = GameState::Playing;
        let player_idx = game.entities.add(entities::player(0.0, 0.0)).unwrap();
        game.entities.get_mut(player_idx).unwrap().hp = 3;
        let enemy_idx = game
            .entities
            .add(entities::enemy(50.0, 50.0, 1, 0))
            .unwrap();
        game.entities.get_mut(enemy_idx).unwrap().hp = 0;
        game.mx2 = game.mx;
        game.my2 = game.my;
        game_update(&mut game);
        assert!(game.entities.get(enemy_idx).is_none(), "enemy removed");
        let poof = game
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Anim { .. }) && e.sp == 160);
        assert!(
            poof.is_some(),
            "a poof must spawn at the enemy's death spot"
        );
    }

    #[test]
    fn dungeon_banner_freezes_gameplay_until_dismissed_then_sets_the_flag_and_resumes() {
        // Regression test: `sec_table[10]`'s dungeon-name banner used to
        // spawn and then never go away -- no dismiss, no `sv_dat` flag,
        // no resumed "everything after `load_secret()` returns" work.
        let mut game = BloodMoonGame::new(BloodMoonSaveSlots::default());
        game.active_slot = Some(0);
        let text_idx = game.entities.add(world::txt("banner")).unwrap();
        game.game_state = GameState::DungeonBanner {
            text_idx,
            resume: BossCutResume::ScrollArrivalRemainder,
        };
        let _ = game.entities.add(entities::player(50.0, 50.0));
        game.entities.get_mut(0).unwrap().hp = 3;

        // No press yet: stays frozen, entity list untouched, no entity
        // update runs (an enemy placed here must not move).
        let enemy_idx = game
            .entities
            .add(entities::enemy(10.0, 10.0, 1, 0))
            .unwrap();
        let enemy_x_before = game.entities.get(enemy_idx).unwrap().x;
        game_update(&mut game);
        assert!(matches!(game.game_state, GameState::DungeonBanner { .. }));
        assert!(game.entities.get(text_idx).is_some(), "banner still shown");
        assert_eq!(
            game.entities.get(enemy_idx).unwrap().x,
            enemy_x_before,
            "gameplay must stay frozen while the banner is up"
        );

        // Dismiss: banner removed, room flag set, resumes to Playing
        // (`ScrollArrivalRemainder`'s own tail).
        game.btn_prev = 0;
        game.btn_held = 1 << 5; // 🅾️
        game_update(&mut game);
        assert!(game.entities.get(text_idx).is_none(), "banner dismissed");
        assert!(
            game.sv_dat_get(game.mx + game.my * 16 + 1),
            "room flag must be set on dismiss"
        );
        assert!(matches!(game.game_state, GameState::Playing));
    }
}
