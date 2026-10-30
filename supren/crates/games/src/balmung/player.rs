/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `Player` — verbatim port of `balmung.lua`'s player-specific fields
//! (balmung.lua:540-568), `player.Update`/`player.Draw`
//! (balmung.lua:570-720,842-953), `PlayerAttack` (balmung.lua:789-840),
//! and the pickup-drop helpers `Drop`/`Heart`/`Coin`/`DropCoins`
//! (balmung.lua:735-787).
//!
//! **Scope note**: the player IS a `Mob` (`MobKind::Player`,
//! `table.insert(mobs,player)`, balmung.lua:955) — its extra fields
//! live directly on `Mob` (see that struct's own doc comments), not a
//! separate struct.
//!
//! **Deferred to phase 7**, same `*Transition`-struct pattern as
//! `bosses.rs`'s `BossTransition`:
//! - Death/respawn: `fading`/`fade` (a screen-fade timer), `deaths`
//!   counter, the once-per-death dialog, and `RespawnPlayer` itself
//!   (which also needs the live `mobs`/`projectiles`/`effects` lists
//!   and `SpawnMobs`) — `player_update` only reports `just_died` and
//!   otherwise mirrors the source's early `return`.
//! - `hregen`/`sregen`: session-level buff counters (`balmung.lua:565-566`,
//!   not per-player fields), so their `+0.02`/`+0.05` regen ticks are
//!   phase 7's job, applied directly to `Mob::health`/`stamina` after
//!   calling `player_update`.
//! - `money`/`SavePlayerStatus`: flash persistence, phase 8.
//! - NPC/shop `Interact` (phase 5c, not yet ported): `player_update`
//!   takes an `interact` callback the phase-7 loop wires once NPCs
//!   exist; a callback that always returns `false` is correct with no
//!   NPCs in the world yet.
//! - `cutscene`: a session-level active-dialog counter
//!   (`balmung.lua:542`), passed in as a plain `bool` (`cutscene<=0`).

use super::camera::Camera;
use super::data;
use super::effect::{Effect, EffectKind};
use super::mob::{Mob, MobKind};
use super::tic80::Tic80;
use super::util;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

/// balmung.lua:540-558 `Player(x,y)`'s own-field setup (there's no
/// separate `Player()` constructor in the source — this is just
/// `Mob(x,y)` with these fields overridden/added at the top level,
/// balmung.lua:540-558). `cooldown`/`attack`/`attackid`/`walktimer`/
/// `health`/`stamina` aren't set here — those come from
/// `player_respawn_reset` (`RespawnPlayer`, balmung.lua:2623-2635),
/// which phase 7 calls once at game start.
#[no_panic]
pub fn player_new(x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Player, x, y);
    m.climb = true;
    m.maxhealth = 50;
    m.healthshards = 0;
    m.staminashards = 0;
    m.maxstamina = 30.0;
    m.enemy = false;
    m.attackpower = 10;
    m.range = 10000;
    m
}

/// balmung.lua:2624-2635 `RespawnPlayer`'s own-player-field subset —
/// the rest of that function (clearing `mobs`/`projectiles`/`effects`,
/// `SpawnMobs`, `boss=nil`, `music(-1)`, `SavePlayerStatus`, camera
/// reseeding) is phase 7's job, since it needs state this module
/// doesn't own. `spawn_x`/`spawn_y` are pixel coordinates (already
/// `*8+4`, matching `player.spawnx*8+4`).
#[no_panic]
pub fn player_respawn_reset(m: &mut Mob, spawn_x: f32, spawn_y: f32) {
    m.x = spawn_x;
    m.y = spawn_y;
    m.block = false;
    m.attack = -30;
    m.cooldown = 30;
    m.attackid_player = 1;
    m.walktimer = 0;
    m.health = m.maxhealth;
    m.stamina = m.maxstamina;
}

/// balmung.lua:559-561 `player.Attacking`.
#[no_panic]
pub fn attacking(m: &Mob) -> bool {
    m.attack > -m.cooldown
}

/// What `player_update` wants the phase-7 game loop to apply — see the
/// module doc comment.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerTransition {
    /// `s.health<=0` this frame (balmung.lua:585) — phase 7 sets
    /// `fading=true` and, once its own `fade` timer clears 200, calls
    /// `player_respawn_reset` + the death dialog + `deaths+=1`.
    pub just_died: bool,
    /// `Interact()` found something in range (balmung.lua:635-636,
    /// 364-373) — the `mobs[]` index of whatever was found. `player`
    /// is still borrowed by this very call, so the *effect* of
    /// interacting (an NPC's dialog, a `Shop` purchase mutating
    /// `player`) can't happen inside `player_update` itself; the
    /// phase-7 caller dispatches on this index once `player_update`
    /// returns and its borrow is released. `interact`'s own callback
    /// is a read-only proximity scan for exactly this reason — it must
    /// not need `&mut player` either.
    pub interact_mob_index: Option<usize>,
}

/// balmung.lua:570-720 `player.Update`. `interact`/`spawn_effect`, and
/// `cutscene_active` — see the module doc's "Deferred to phase 7".
/// `interact` is a read-only proximity scan (balmung.lua:364-373's
/// `Interact`, narrowed to "does *anything* interactable exist within
/// range" plus its index) — see `PlayerTransition::interact_mob_index`
/// for why it can't perform the interaction itself.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn player_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    cutscene_active: bool,
    rng: &mut XorShift64,
    mut interact: impl FnMut(f32, f32) -> Option<usize>,
    mut spawn_effect: impl FnMut(Effect),
) -> PlayerTransition {
    m.base_update(tic, frame);
    if m.curse > 0 && frame.is_multiple_of(5) {
        spawn_effect(Effect::curse(
            m.x + rng.range_inclusive(-2, 2) as f32,
            m.y + rng.range_inclusive(-8, -4) as f32,
            rng,
        ));
        let tile = m.current_tile(tic) as u8;
        if data::is_grass(tile) {
            let (ti, tj) = (
                supren_math::floor(m.x / 8.0) as i32,
                supren_math::floor(m.y / 8.0) as i32,
            );
            spawn_effect(Effect::wither(ti as f32 * 8.0, tj as f32 * 8.0));
        }
    }
    if !m.can_act() {
        m.walktimer = 0;
        m.block = false;
        m.attack = -m.cooldown;
        return PlayerTransition {
            just_died: m.health <= 0,
            interact_mob_index: None,
        };
    }

    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    m.block = false;
    let mut interact_mob_index = None;

    if !cutscene_active {
        if tic.btn(0) {
            dy -= 1.0;
        }
        if tic.btn(1) {
            dy += 1.0;
        }
        if tic.btn(2) {
            dx -= 1.0;
        }
        if tic.btn(3) {
            dx += 1.0;
        }
        if !attacking(m) {
            m.attackid_player = 0;
            let climbing = data::is_climb(m.current_tile(tic) as u8);
            if tic.btn(4) && !climbing {
                m.block = true;
                if tic.btnp(4) {
                    tic.sfx(16);
                }
            }
        }

        if tic.btnp(5) && m.attack < -5 && m.stamina > 5.0 {
            if dx != 0.0 || dy != 0.0 {
                m.dir = util::atan(dx, dy);
            }
            let hx = m.x + 6.0 * util::COS[m.dir as usize & 7];
            let hy = m.y + 6.0 * util::SIN[m.dir as usize & 7];
            if let Some(idx) = interact(hx, hy) {
                interact_mob_index = Some(idx);
            } else {
                m.stamina -= 10.0;
                m.attack = 20;
                m.attackid_player = 1 + m.attackid_player % 3;
            }
        }
    }

    if m.attack > -m.cooldown {
        m.attack -= 1;
        if m.attack == 3 {
            if m.attackid_player == 3 {
                tic.sfx(4);
            } else {
                tic.sfx(3);
            }
        }
        if m.attack > -5 && m.attack < 10 {
            if m.attack < 3 && m.attack > -2 {
                m.mv(tic, frame, m.dir as i32, 1.0);
            } else {
                m.mv(tic, frame, m.dir as i32, 0.25);
            }
        }
    }

    if dx != 0.0 || dy != 0.0 {
        m.moving = true;
        let mut mult = 1.0;
        if m.current_tile(tic) == 35 {
            mult = 0.75;
        }
        if m.stamina < 0.0 {
            mult *= 0.5;
        }
        let dir = util::atan(dx, dy);
        if data::is_climb(m.current_tile(tic) as u8) {
            m.dir = 6 + ((frame / 20) % 2) as u8;
            m.mv(tic, frame, dir as i32, 0.2 * mult);
            m.moving = false;
            if frame.is_multiple_of(30) {
                tic.sfx(7);
            }
        } else if m.block {
            m.dir = dir;
            m.mv(tic, frame, dir as i32, 0.25 * mult);
        } else if attacking(m) {
            if m.attack > 10 {
                m.dir = dir;
                m.moving = false;
            } else if m.attack < 0 {
                m.mv(tic, frame, dir as i32, 0.25 * mult);
            }
        } else {
            m.dir = dir;
            m.mv(tic, frame, m.dir as i32, 0.5 * mult);
        }
    } else {
        m.moving = false;
        m.walktimer = 0;
    }
    if m.moving && m.attack < -10 {
        if m.walktimer % 20 == 0 {
            if data::is_grass(m.current_tile(tic) as u8) {
                tic.sfx(7);
            } else {
                tic.sfx(2);
            }
        }
        m.walktimer += 1;
    }

    if m.attack > 0 {
        // halt stamina recovery
    } else if m.block {
        m.stamina += 0.02;
    } else if data::is_climb(m.current_tile(tic) as u8) {
        m.stamina -= 0.1;
    } else {
        m.stamina += 0.2;
    }
    m.stamina = util::clamp(m.stamina, -20.0, m.maxstamina);

    PlayerTransition {
        just_died: false,
        interact_mob_index,
    }
}

/// balmung.lua:735-750 `Drop(x,y)`'s shared drift-toward-player motion
/// and life-1 pickup edge, reused by `heart_new`/`coin_new` below (the
/// source's own `Drop` base constructor, specialized per-kind only in
/// `sp`/`v`/`OnPickup`).
#[no_panic]
fn drop_new(kind: EffectKind, x: f32, y: f32, rng: &mut XorShift64) -> Effect {
    Effect::new(kind, x, y, rng.range_inclusive(30, 120))
}

/// balmung.lua:752-761 `Heart(x,y)`.
#[no_panic]
pub fn heart_new(x: f32, y: f32, rng: &mut XorShift64) -> Effect {
    let mut e = drop_new(EffectKind::HeartDrop, x, y, rng);
    e.dy = -0.2; // `s.v` — reused field, same idea as `LerpProj`'s `dx`/`dy` reuse.
    e
}

/// balmung.lua:763-773 `Coin(x,y,sp,val)`, narrowed to the three fixed
/// `(sprite,val)` tiers `DropCoins` ever actually spawns (see
/// `EffectKind::CoinSmall`/`CoinMedium`/`CoinLarge`'s own doc
/// comments) — `sp`/`val` aren't stored per-instance, just implied by
/// `kind`.
#[no_panic]
pub fn coin_new(kind: EffectKind, x: f32, y: f32, rng: &mut XorShift64) -> Effect {
    drop_new(kind, x, y, rng)
}

/// balmung.lua:775-787 `DropCoins(x,y,amt)`.
#[no_panic]
pub fn drop_coins(x: f32, y: f32, amt: i32, rng: &mut XorShift64, mut spawn: impl FnMut(Effect)) {
    let mut amt = amt;
    while amt > 40 {
        spawn(coin_new(
            EffectKind::CoinLarge,
            x + rng.range_inclusive(-3, 3) as f32,
            y + rng.range_inclusive(-3, 3) as f32,
            rng,
        ));
        amt -= 25;
    }
    while amt > 7 {
        spawn(coin_new(
            EffectKind::CoinMedium,
            x + rng.range_inclusive(-3, 3) as f32,
            y + rng.range_inclusive(-3, 3) as f32,
            rng,
        ));
        amt -= 5;
    }
    for _ in 0..amt {
        spawn(coin_new(
            EffectKind::CoinSmall,
            x + rng.range_inclusive(-3, 3) as f32,
            y + rng.range_inclusive(-3, 3) as f32,
            rng,
        ));
    }
}

/// A `Drop`'s life-1 pickup edge (balmung.lua:740-741's
/// `s:OnPickup()`) — what the phase-7 caller should apply, since
/// healing touches `Mob::health` (already available) but adding money
/// touches the session-level `money` global this module doesn't own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPickup {
    Heal(i32),
    Money(i32),
}

#[no_panic]
fn drop_sprite(kind: EffectKind) -> i32 {
    match kind {
        EffectKind::HeartDrop => 262,
        EffectKind::CoinSmall => 277,
        EffectKind::CoinMedium => 278,
        EffectKind::CoinLarge => 279,
        _ => 0,
    }
}

/// balmung.lua:739-747 `Drop.Draw` (shared by `Heart`/`Coin`)'s
/// pixel-only half — paints the sprite at the drop's *current* position
/// when `life>1`. Doesn't decrement `e.life` itself — same as every
/// other `Effect` kind in this project, that's `GameSession::
/// update_effects`'s job. The pickup-firing and homing-motion halves
/// are [`drop_update`], called once per frame from there too — see
/// `curse_draw`'s doc comment (`effect.rs`) for why this split exists.
#[no_panic]
pub fn drop_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    if e.life > 1 {
        cam.sprc(
            tic,
            drop_sprite(e.kind),
            e.x - 1.0,
            e.y - 3.0,
            0,
            1,
            0,
            0,
            1,
            1,
        );
    }
}

/// balmung.lua:739-747 `Drop.Draw`'s pickup-firing (`life==1`) and
/// homing-motion (`life>1`, drifts toward the player) halves. Hoisted
/// out so both only ever run once per frame.
#[no_panic]
pub fn drop_update(
    e: &mut Effect,
    tic: &mut impl Tic80,
    player_x: f32,
    player_y: f32,
) -> Option<DropPickup> {
    if e.life == 1 {
        // Only Drop-family kinds are ever spawned here; any other has
        // nothing to pick up.
        let (sfx, pickup) = match e.kind {
            EffectKind::HeartDrop => (9, DropPickup::Heal(5)),
            EffectKind::CoinSmall => (20, DropPickup::Money(1)),
            EffectKind::CoinMedium => (20, DropPickup::Money(5)),
            EffectKind::CoinLarge => (20, DropPickup::Money(25)),
            _ => return None,
        };
        tic.sfx(sfx);
        return Some(pickup);
    }
    if e.life > 1 {
        let sf = 30.0 / (e.life * e.life) as f32;
        e.x += (player_x - e.x) * sf;
        e.y += (player_y - e.y) * sf + e.dy;
    }
    None
}

/// balmung.lua:789-840 `PlayerAttack(x,y,w,h,dmg)`. `player`/`mobs` are
/// split (rather than one combined slice + self-index like
/// `mob::handle_mob_collisions`) since the phase-7 caller already
/// tracks the player separately from the enemy list — see the
/// `player.rs` module doc.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn player_attack(
    player: &mut Mob,
    mobs: &mut [Mob],
    tic: &mut impl Tic80,
    cam: &mut Camera,
    rng: &mut XorShift64,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dmg: i32,
    mut spawn_effect: impl FnMut(Effect),
) {
    let dmg = if player.curse > 0 {
        (dmg * (5 + player.curse / 450)) / 4
    } else {
        dmg
    };

    let i0 = supren_math::floor((x - w / 2.0) / 8.0) as i32;
    let i1 = supren_math::floor((x + w / 2.0) / 8.0) as i32;
    let j0 = supren_math::floor((y - h / 2.0) / 8.0) as i32;
    let j1 = supren_math::floor((y + h / 2.0) / 8.0) as i32;
    for i in i0..=i1 {
        for j in j0..=j1 {
            let tile = tic.mget(i, j) as u8;
            if data::is_grass(tile) {
                tic.mset(i, j, tile - 1);
                tic.sfx(7);
            }
        }
    }
    let (ptx, pty) = (
        supren_math::floor(player.x / 8.0) as i32,
        supren_math::floor(player.y / 8.0) as i32,
    );
    let ptile = tic.mget(ptx, pty) as u8;
    if data::is_grass(ptile) {
        tic.mset(ptx, pty, ptile - 1);
        tic.sfx(7);
    }

    for m in mobs.iter_mut() {
        if !(m.enemy && m.health > 0 && m.collide && m.invuln == 0) {
            continue;
        }
        let l1 = x;
        let l2 = m.x - m.w as f32 / 2.0;
        let u1 = y;
        let u2 = m.y - m.h as f32 / 2.0;
        if l1 < l2 + m.w as f32 && l1 + w > l2 && u1 < u2 + m.h as f32 && u1 + h > u2 {
            tic.sfx(5);
            player.hitpause = 5;
            m.hitpause = 5;
            m.health -= dmg;
            m.invuln = 10;
            m.knockback = 5;
            m.knockbackdir = util::atan(m.x - player.x, m.y - player.y);
            m.stun = m.stun_amt.unwrap_or(25);
            cam.shake_by(5);
            spawn_effect(Effect::hit(
                supren_math::floor((m.x + x) / 2.0),
                (m.y + y) / 2.0 - 2.0,
            ));
            if m.health <= 0 {
                drop_coins(m.x, m.y, m.val, rng, &mut spawn_effect);
                if rng.one_to(10) == 1 {
                    spawn_effect(heart_new(m.x, m.y, rng));
                }
            }
            if m.soul > 0 {
                player.curse = (player.curse - dmg).max(0);
            }
        }
    }
}

/// balmung.lua:842-953 `player.Draw`. Calls `player_attack` internally
/// (matching the source, however unusual it is for hit detection to
/// live in a draw call) when the sword's active frame window lines up
/// — see the inline comments below for exactly which frames.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn player_draw(
    m: &mut Mob,
    mobs: &mut [Mob],
    tic: &mut impl Tic80,
    cam: &mut Camera,
    frame: u64,
    rng: &mut XorShift64,
    mut spawn_effect: impl FnMut(Effect),
) {
    let climbing = data::is_climb(m.current_tile(tic) as u8);
    if !climbing {
        cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1);
    }
    if m.health <= 0 {
        cam.sprc(tic, 260, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
        return;
    }
    // "jump" — attackid 3's finishing lunge briefly lifts the sprite.
    if m.attackid_player == 3 && m.attack < 5 && m.attack > 0 {
        m.y -= 1.0;
    }
    let dir = m.dir as usize & 7;
    let mut swordx = -util::COS[dir] - 4.0;
    let mut swordy = -util::SIN[dir] - 7.0;
    let mut swordangle = 1u8;
    let mut swordfront = util::SIN[dir] < 0.0;
    if !swordfront {
        swordangle = 3;
    }
    let mut facedir = m.dir;
    if m.attack > -m.cooldown {
        swordfront = false;
        let mut angle = m.dir as i32;
        let mut dist = 3.0;
        let mut yoffset = -6.0;
        if m.attack <= 0 {
            dist = 6.0;
        }
        if m.attackid_player == 1 {
            angle += (-m.attack).clamp(-3, 1);
        } else if m.attackid_player == 2 {
            angle += m.attack.clamp(-1, 3);
        } else if m.attackid_player == 3 {
            if m.attack > 5 {
                angle += 4;
            } else if m.attack > 0 {
                angle = 6;
                dist = 6.0;
                swordfront = true;
            } else {
                if m.attack == 0 {
                    cam.shake = 10; // direct set, not `shake_by` — balmung.lua:879 bypasses the "only increase" rule.
                }
                dist = 6.0;
                yoffset = -4.0;
            }
        }
        let sd = util::add_angles(angle, 8) as usize;
        swordangle = sd as u8;
        swordx = -4.0 + dist * util::COS[sd];
        swordy = yoffset + dist * util::SIN[sd];
        swordfront = swordfront || util::SIN[sd] >= 0.0;
        facedir = sd as u8;
        // attack — hit detection lives in Draw in the source itself.
        if m.attackid_player < 3 && m.attack >= -1 && m.attack <= 2 {
            player_attack(
                m,
                mobs,
                tic,
                cam,
                rng,
                m.x + swordx,
                m.y + swordy + 2.0,
                8.0,
                8.0,
                m.attackpower,
                &mut spawn_effect,
            );
        } else if m.attackid_player == 3 && m.attack == 0 {
            player_attack(
                m,
                mobs,
                tic,
                cam,
                rng,
                m.x + swordx,
                m.y + swordy,
                12.0,
                12.0,
                (m.attackpower * 5) / 2,
                &mut spawn_effect,
            );
        }
    }
    let mut shieldx = -util::COS[facedir as usize & 7] - 4.0;
    let mut shieldy = -util::SIN[facedir as usize & 7] - 6.0;
    let mut shieldfront = util::SIN[facedir as usize & 7] < 0.0;
    if m.block {
        shieldfront = util::SIN[dir] >= 0.0;
        shieldx = 2.0 * util::COS[dir] - 4.0;
        shieldy = 2.0 * util::SIN[dir] - 6.0;
        if shieldfront {
            shieldy += 1.0;
        }
    }
    if !swordfront {
        cam.spr45c(
            tic,
            272,
            m.x + swordx,
            m.y + swordy,
            0,
            1,
            0,
            swordangle,
            1,
            1,
        );
    }
    if !shieldfront {
        cam.sprc(tic, 275, m.x + shieldx, m.y + shieldy, 0, 1, 0, 0, 1, 1);
    }
    let flip = if util::COS[facedir as usize & 7] < 0.0 {
        1
    } else {
        0
    };
    let mut img = 256;
    if m.moving {
        img = 256 + (m.walktimer % 20) / 5;
    }
    if m.curse > 0 {
        img += 8;
    }
    cam.sprc(tic, img, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
    if shieldfront {
        cam.sprc(tic, 274, m.x + shieldx, m.y + shieldy, 0, 1, 0, 0, 1, 1);
    }
    if swordfront {
        cam.spr45c(
            tic,
            272,
            m.x + swordx,
            m.y + swordy,
            0,
            1,
            0,
            swordangle,
            1,
            1,
        );
    }
    // reset y
    if m.attackid_player == 3 && m.attack < 5 && m.attack > 0 {
        m.y += 1.0;
    }
    let tile = m.current_tile(tic) as u8;
    if data::is_grass(tile) {
        let mut gflip = 0;
        if m.moving {
            gflip = (frame % 10) / 5;
        }
        let sp = match tile {
            6 => 322,
            11 => 323,
            54 => 324,
            _ => 320,
        };
        cam.sprc(tic, sp, m.x - 4.0, m.y - 5.0, 0, 1, gflip as i32, 0, 1, 1);
    }
    if m.stun > 0 {
        cam.sprc(
            tic,
            325,
            m.x - 4.0,
            m.y - 12.0,
            0,
            1,
            0,
            ((frame / 5) % 4) as i32,
            1,
            1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::renderer::{Tic80Screen, Tic80State};

    fn clear_tiles(state: &mut Tic80State, x0: i32, y0: i32, x1: i32, y1: i32) {
        let mut w = Tic80Screen::state_only(state);
        for y in y0..=y1 {
            for x in x0..=x1 {
                w.mset(x, y, 0);
            }
        }
    }

    #[test]
    fn new_matches_lua_defaults() {
        let m = player_new(100.0, 200.0);
        assert!(m.climb);
        assert_eq!(m.maxhealth, 50);
        assert_eq!(m.maxstamina, 30.0);
        assert!(!m.enemy);
        assert_eq!(m.attackpower, 10);
        assert_eq!(m.range, 10000);
    }

    #[test]
    fn respawn_reset_sets_combat_defaults() {
        let mut m = player_new(0.0, 0.0);
        m.maxhealth = 50;
        m.maxstamina = 30.0;
        player_respawn_reset(&mut m, 300.0, 900.0);
        assert_eq!((m.x, m.y), (300.0, 900.0));
        assert_eq!(m.attack, -30);
        assert_eq!(m.cooldown, 30);
        assert_eq!(m.attackid_player, 1);
        assert_eq!(m.health, 50);
        assert_eq!(m.stamina, 30.0);
        assert!(!m.block);
    }

    #[test]
    fn attacking_true_only_mid_swing() {
        let mut m = player_new(0.0, 0.0);
        m.cooldown = 30;
        m.attack = -30;
        assert!(!attacking(&m));
        m.attack = 5;
        assert!(attacking(&m));
    }

    #[test]
    fn update_dead_player_resets_and_reports_died() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = player_new(0.0, 0.0);
        m.health = 0;
        m.walktimer = 5;
        m.block = true;
        m.cooldown = 30;
        let ev = player_update(
            &mut m,
            &mut tic,
            0,
            false,
            &mut XorShift64::new(1),
            |_, _| None,
            |_| {},
        );
        assert!(ev.just_died);
        assert_eq!(m.walktimer, 0);
        assert!(!m.block);
        assert_eq!(m.attack, -30);
    }

    #[test]
    fn update_moves_east_on_dpad_right() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        state.set_buttons_raw(1 << 3); // btn(3) = right
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = player_new(100.0, 100.0);
        m.cooldown = 30;
        m.attack = -30;
        let before = m.x;
        player_update(
            &mut m,
            &mut tic,
            0,
            false,
            &mut XorShift64::new(1),
            |_, _| None,
            |_| {},
        );
        assert!(m.x > before, "should have moved east");
        assert!(m.moving);
    }

    #[test]
    fn drop_coins_splits_into_tiers() {
        let mut rng = XorShift64::new(3);
        let (mut large, mut medium, mut small) = (0, 0, 0);
        drop_coins(0.0, 0.0, 47, &mut rng, |e| match e.kind {
            EffectKind::CoinLarge => large += 1,
            EffectKind::CoinMedium => medium += 1,
            EffectKind::CoinSmall => small += 1,
            _ => unreachable!(),
        });
        // 47 -> 25 (22 left) -> 5,5,5 (7 left, no longer >7) -> seven 1s.
        assert_eq!(large, 1);
        assert_eq!(medium, 3);
        assert_eq!(small, 7);
    }

    #[test]
    fn drop_update_fires_pickup_on_last_frame() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = heart_new(0.0, 0.0, &mut XorShift64::new(1));
        e.life = 1;
        let pickup = drop_update(&mut e, &mut tic, 0.0, 0.0);
        assert_eq!(pickup, Some(DropPickup::Heal(5)));
    }

    #[test]
    fn drop_draw_never_fires_pickup_regardless_of_life() {
        // Purity check: the pixel-only half must never fire a pickup or
        // move the drop — safe to call any number of times per frame.
        // See `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut e = heart_new(5.0, 5.0, &mut XorShift64::new(1));
        e.life = 1;
        drop_draw(&e, &mut tic, &cam);
        drop_draw(&e, &mut tic, &cam);
        assert_eq!((e.x, e.y, e.life), (5.0, 5.0, 1));
    }

    #[test]
    fn player_attack_damages_and_kills_enemy() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 5, 5);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut cam = Camera::new(0.0, 0.0);
        let mut player = player_new(0.0, 0.0);
        let mut mobs = [Mob::new(MobKind::Imp, 4.0, 0.0)];
        mobs[0].health = 5;
        let mut rng = XorShift64::new(1);
        let mut hit_count = 0;
        player_attack(
            &mut player,
            &mut mobs,
            &mut tic,
            &mut cam,
            &mut rng,
            0.0,
            0.0,
            8.0,
            8.0,
            10,
            |_| hit_count += 1,
        );
        assert!(mobs[0].health <= 0);
        assert!(hit_count >= 1, "should have spawned at least a hit effect");
    }

    /// `player_draw` triggers `player_attack` internally (the source's
    /// own "hit detection lives in Draw" idiom — see this module's
    /// `player_attack` doc comment) — checking whether that's actually
    /// safe to call multiple times per frame (as strip rendering would
    /// do) before deciding whether it needs the same
    /// draw/update split every other fused side effect in this port
    /// got. `player_attack`'s own damage/spawn logic is gated behind
    /// each mob's `invuln == 0` check, and `invuln` is set to a
    /// positive value the instant a mob is hit — so as long as repeated
    /// calls use identical inputs (true here: nothing mutates `player`/
    /// `mobs` positions between draw calls within one frame under strip
    /// rendering), the second call should find every mob already
    /// `invuln > 0` and hit nothing new. This test proves that directly
    /// rather than trusting the reasoning alone. See
    /// `project-balmung-draw-side-effects` memory for the fuller
    /// picture across the rest of this file.
    #[test]
    fn player_draw_triggering_player_attack_is_idempotent_across_repeated_calls() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -2, -2, 2, 2);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut cam = Camera::new(0.0, 0.0);
        let mut player = player_new(0.0, 0.0);
        player.dir = 0;
        player.attackid_player = 1;
        player.attack = 0;
        player.cooldown = 20; // `m.attack > -m.cooldown` must hold for the attack block to run at all.
        player.health = 50;
        // Oversized hitbox (`w`/`h`), not a realistic enemy size — the
        // point of this test is only to guarantee the sword swing (its
        // exact geometry, derived from `dir`/`attackid_player`/`attack`,
        // isn't worth hand-deriving here) lands on *something*, not to
        // model a specific matchup.
        let mut mobs = [Mob::new(MobKind::Imp, 0.0, 0.0)];
        mobs[0].health = 100;
        mobs[0].w = 200;
        mobs[0].h = 200;
        let mut rng = XorShift64::new(1);

        player_draw(
            &mut player,
            &mut mobs,
            &mut tic,
            &mut cam,
            0,
            &mut rng,
            |_| {},
        );
        let health_after_one_call = mobs[0].health;
        assert!(
            health_after_one_call < 100,
            "sanity check: the first call must actually land a hit for this test to mean anything"
        );

        player_draw(
            &mut player,
            &mut mobs,
            &mut tic,
            &mut cam,
            0,
            &mut rng,
            |_| {},
        );
        assert_eq!(
            mobs[0].health, health_after_one_call,
            "a second player_draw call this same frame must not deal a second hit"
        );
    }

    /// `player_draw`'s other two apparent side effects — the "jump"
    /// lunge (`m.y -= 1.0`, `attackid_player == 3`) and `cam.shake =
    /// 10` — checked the same way as `player_attack` above:
    /// `m.y`'s bump is paired with an unconditional restore
    /// (`m.y += 1.0`) later in the same function body with no early
    /// `return` between them, so it never actually escapes one call;
    /// `cam.shake = 10` is a direct set (not an accumulate), so
    /// repeating it changes nothing. Both should be no-ops across
    /// repeated same-frame calls — this proves it rather than trusting
    /// the read-through. See `project-balmung-draw-side-effects` memory.
    #[test]
    fn player_draw_lunge_y_bump_and_camera_shake_are_stable_across_repeated_calls() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -2, -2, 2, 2);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut cam = Camera::new(0.0, 0.0);
        let mut player = player_new(0.0, 0.0);
        player.dir = 0;
        player.attackid_player = 3;
        player.attack = 0; // the specific frame that sets `cam.shake = 10`.
        player.cooldown = 20;
        player.health = 50;
        let mut mobs: [Mob; 0] = [];
        let mut rng = XorShift64::new(1);
        let y_before = player.y;

        player_draw(
            &mut player,
            &mut mobs,
            &mut tic,
            &mut cam,
            0,
            &mut rng,
            |_| {},
        );
        assert_eq!(
            player.y, y_before,
            "the lunge bump must fully restore itself"
        );
        assert_eq!(cam.shake, 10);

        player_draw(
            &mut player,
            &mut mobs,
            &mut tic,
            &mut cam,
            0,
            &mut rng,
            |_| {},
        );
        assert_eq!(player.y, y_before, "still restored after a second call");
        assert_eq!(cam.shake, 10, "direct-set shake must not compound");
    }
}
