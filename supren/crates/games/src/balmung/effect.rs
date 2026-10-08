/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `Effect` — verbatim port of `balmung.lua`'s `Effect()` base
//! constructor (balmung.lua:476-482). Its own type + list (mirroring
//! the source's separate `effects` table, balmung.lua:538), not folded
//! into `Mob`/`mobs` — see the port plan's Architecture Mapping.
//!
//! **Scope note** (same as `mob.rs`/`projectile.rs`): every effect
//! constructor in the source adds its own `Draw` override (the base
//! `Effect`'s is a no-op, balmung.lua:478-479) and sometimes extra
//! fields (e.g. `FogCloud`'s `z`/`dx`, balmung.lua:513,515). Only the
//! four effect kinds actually read so far are represented
//! (`HitEffect`/`CurseEffect`/`Wither`/`FogCloud`); the rest
//! (`WhiteEmber`, `Shine`, `Leaf`, `Crosshair`, ...) land in phase 5
//! alongside whichever mob/boss spawns them, along with any extra
//! fields their kind needs — not speculated here.

/// Which behavior an `Effect` has.
use supren_no_panic::no_panic;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    /// balmung.lua:483-490 HitEffect — a brief impact flash.
    Hit,
    /// balmung.lua:491-499 CurseEffect — drifts upward each frame.
    Curse,
    /// balmung.lua:501-508 Wither.
    Wither,
    /// balmung.lua:510-534 FogCloud.
    FogCloud,
    /// balmung.lua:1528-1547 LineBlast — `Sentinel`'s non-`dire`
    /// windup-then-repeated-blast line attack. Constructor/draw logic
    /// lives in `enemies.rs` (the only current spawner), not here.
    LineBlast,
    /// balmung.lua:1549-1569 LineBlast2 — `Sentinel`'s `dire`-variant
    /// windup-then-single-volley line attack.
    LineBlast2,
    /// balmung.lua:1841-1850 Leaf — `ArcherBoss`'s grass-rustle
    /// particle. Constructor/draw logic lives in `bosses.rs` (the only
    /// current spawner), not here — same for every kind below.
    Leaf,
    /// balmung.lua:1852-1860 Crosshair (unused by any ported boss yet,
    /// but `PlayerCrosshair` right below it shares the same draw shape).
    Crosshair,
    /// balmung.lua:1862-1870 PlayerCrosshair — `ArcherBoss`'s
    /// attack-id-0 warning marker, drawn at the *player's* position
    /// (not this effect's own `x`/`y`, which stay `0,0`).
    PlayerCrosshair,
    /// balmung.lua:1872-1879 RisingArrow — `ArcherBoss`'s attack-id-1
    /// volley member.
    RisingArrow,
    /// balmung.lua:1881-1897 FallingArrow — spawns a `Blast` on its
    /// last frame.
    FallingArrow,
    /// balmung.lua:1899-1912 ArrowBarrage — spawns `FallingArrow`s at
    /// the player's position periodically.
    ArrowBarrage,
    /// balmung.lua:2037-2049 LerpProj — `ArcaneBoss`'s telegraphed-shot
    /// visual. Reuses `dx`/`dy` to hold the *absolute* second point
    /// (`x2,y2`), not a delta like every other kind's `dx`/`dy` — this
    /// one never moves, so there's no meaningful "delta from a moving
    /// origin" to store instead.
    LerpProj,
    /// balmung.lua:752-761 Heart — a `Drop` that heals 5 on pickup.
    /// Constructor/draw logic lives in `player.rs` (the only current
    /// spawner), same as every kind below.
    HeartDrop,
    /// balmung.lua:763-773 Coin, the `sp=277,val=1` tier (`DropCoins`'
    /// per-remaining-point fallback, balmung.lua:784-786).
    CoinSmall,
    /// Coin, the `sp=278,val=5` tier (balmung.lua:781).
    CoinMedium,
    /// Coin, the `sp=279,val=25` tier (balmung.lua:777).
    CoinLarge,
    /// balmung.lua:977-983 Shine — `Powerup`/`Shop`'s intended idle
    /// sparkle. **Never actually spawned**: the source's own `Shine()`
    /// constructor doesn't `table.insert` itself into `effects` or
    /// `return s` at all, and both call sites (balmung.lua:1008,1078)
    /// discard the call's result — a real dead-code bug in the
    /// original (the sparkle is constructed and immediately garbage
    /// collected, never drawn). Kept as an enum variant for structural
    /// completeness/documentation only; `world_objects.rs` never
    /// constructs one, matching the source's actual observed behavior
    /// rather than what a naive reading of the code would suggest.
    Shine,
}

/// balmung.lua:476-482 `Effect(x,y)`.
pub struct Effect {
    pub kind: EffectKind,
    pub x: f32,
    pub y: f32,
    pub life: i32,
    /// `LineBlast`/`LineBlast2`'s target-relative endpoint (`x+dx,y+dy`
    /// is the line's other end). balmung.lua:1528,1549.
    pub dx: f32,
    pub dy: f32,
    /// `LineBlast`/`LineBlast2`'s spawned-`Blast` damage.
    /// balmung.lua:1529,1550.
    pub dmg: i32,
    /// `LineBlast`-only: how often (in frames) it spawns another
    /// `Blast` along the line during its active window. `LineBlast2`
    /// doesn't have this parameter (its own `Draw` doesn't read it) —
    /// `0` for every other kind. balmung.lua:1530.
    pub freq: i32,
}

impl Effect {
    #[no_panic]
    pub fn new(kind: EffectKind, x: f32, y: f32, life: i32) -> Self {
        Self {
            kind,
            x,
            y,
            life,
            dx: 0.0,
            dy: 0.0,
            dmg: 0,
            freq: 0,
        }
    }

    /// balmung.lua:483-485 HitEffect — base `Effect` with `life=11`.
    #[no_panic]
    pub fn hit(x: f32, y: f32) -> Self {
        Self::new(EffectKind::Hit, x, y, 11)
    }

    /// balmung.lua:501-503 Wither — base `Effect` with `life=79`.
    #[no_panic]
    pub fn wither(x: f32, y: f32) -> Self {
        Self::new(EffectKind::Wither, x, y, 79)
    }

    /// balmung.lua:491-493 CurseEffect — base `Effect` with a randomized
    /// `life` in `[40,100]` (unlike `hit`/`wither`'s fixed lifespans).
    #[no_panic]
    pub fn curse(x: f32, y: f32, rng: &mut crate::rng::XorShift64) -> Self {
        Self::new(EffectKind::Curse, x, y, rng.range_inclusive(40, 100))
    }
}

/// balmung.lua:486-488 `HitEffect.Draw`.
#[no_panic]
pub fn hit_draw(e: &Effect, tic: &mut impl super::tic80::Tic80, cam: &super::camera::Camera) {
    cam.sprc(
        tic,
        291 - e.life / 6,
        e.x - 4.0,
        e.y - 4.0,
        0,
        1,
        0,
        0,
        1,
        1,
    );
}

/// balmung.lua:494-497 `CurseEffect.Draw`'s pixel-only half — the
/// upward drift itself is [`curse_update`], called once per frame from
/// `GameSession::update_effects`, not from here (this fn is called once
/// per strip under strip rendering, so it must stay pure — see
/// `project-balmung-draw-side-effects` memory / the design doc's §19
/// risk #1 discussion for why).
#[no_panic]
pub fn curse_draw(e: &Effect, tic: &mut impl super::tic80::Tic80, cam: &super::camera::Camera) {
    tic.pix((e.x - cam.x) as i32, (e.y - cam.y) as i32, 1);
}

/// balmung.lua:494-497 `CurseEffect.Draw`'s drift, hoisted out so it
/// only ever runs once per frame regardless of how many times
/// [`curse_draw`] is called for the same frame.
#[no_panic]
pub fn curse_update(e: &mut Effect) {
    e.y -= 0.05;
}

/// balmung.lua:504-506 `Wither.Draw`.
#[no_panic]
pub fn wither_draw(e: &Effect, tic: &mut impl super::tic80::Tic80, cam: &super::camera::Camera) {
    cam.sprc(tic, 377 - e.life / 20, e.x, e.y, 0, 1, 0, 0, 1, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_effect_life() {
        let e = Effect::hit(1.0, 2.0);
        assert_eq!(e.life, 11);
        assert_eq!(e.kind, EffectKind::Hit);
    }

    #[test]
    fn wither_effect_life() {
        let e = Effect::wither(1.0, 2.0);
        assert_eq!(e.life, 79);
    }

    #[test]
    fn curse_update_drifts_upward() {
        let mut e = Effect::new(EffectKind::Curse, 1.0, 2.0, 10);
        curse_update(&mut e);
        assert_eq!(e.y, 2.0 - 0.05);
    }

    #[test]
    fn curse_draw_never_mutates() {
        // Purity check: the pixel-only half must never drift the
        // effect — safe to call any number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        use crate::balmung::camera::Camera;
        use crate::balmung::renderer::{Tic80Screen, Tic80State};
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let e = Effect::new(EffectKind::Curse, 1.0, 2.0, 10);
        curse_draw(&e, &mut tic, &cam);
        curse_draw(&e, &mut tic, &cam);
        assert_eq!(e.y, 2.0);
    }
}
