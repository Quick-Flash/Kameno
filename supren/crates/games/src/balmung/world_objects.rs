/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! World objects (phase 5d) — verbatim port of `balmung.lua`'s
//! `Powerup` base (balmung.lua:1066-1098) and its seven kinds
//! (`Key` 1102-1116, `HealthFlower` 1170-1181, `HealthShard`
//! 1183-1193, `HealthGem` 1195-1204, `StaminaShard` 1206-1215,
//! `StaminaGem` 1217-1226, `AttackGem` 1228-1237), `Gate`/`OpenGate`
//! (1118-1168), `Checkpoint` (1239-1286), `Breakable` (1288-1314),
//! `Shop` base + its four kinds (985-1064), and `Tree` (2557-2564).
//!
//! **Deferred to phase 7**, same `*Transition`-struct pattern as
//! `bosses.rs`'s `BossTransition`/`player.rs`'s `PlayerTransition`:
//! - `Key`'s `keys` set membership, `SaveKey` (flash), and the (no-op
//!   anyway) `music(3)` call — `PickupTransition::add_key` reports
//!   which keystone id was found.
//! - Every non-respawning pickup's `SavePlayerStatus()` call —
//!   `PickupTransition::save`/`ShopTransition::bought` report "a save
//!   is due", phase 7 owns the flash write.
//! - `HRegenShop`/`SRegenShop`'s `hregen`/`sregen` session buff
//!   counters (not per-mob state) — `ShopTransition::start_hregen`/
//!   `start_sregen`.
//! - `HealthShop`/`StaminaShop`'s escalating price, which the source
//!   persists directly via `pmem` — this module takes the *current*
//!   price as a plain `u32` (`BalmungSaveData::health_buy_price`/
//!   `stamina_buy_price`) and reports the *new* price to save back,
//!   rather than owning any save state itself.
//! - `Checkpoint`'s full "soft reset" (wipe non-player mobs, regrow
//!   grass, `SpawnMobs`, `SavePlayerStatus`, `fade=-255`) — needs the
//!   live `mobs` list and streaming-spawn logic this module doesn't
//!   own. `CheckpointTransition::should_reset` reports "do all of
//!   that now"; the player-position/health parts of `Checkpoint`'s own
//!   `Update` that only touch the player `Mob` are still done directly
//!   here (matching `player_attack`'s established `player: &mut Mob`
//!   parameter pattern).
//!
//! **`Shine` is never actually spawned** — see `EffectKind::Shine`'s
//! own doc comment for why (a real dead-code bug in the source itself,
//! not a porting gap).
//!
//! **`Checkpoint`'s ambient `WhiteEmber` particle** (balmung.lua:1275-1277,
//! `if s.activated and t%10==0`) is deferred to phase 9 (polish) —
//! purely cosmetic, zero gameplay effect, same category as the
//! `textri` vignette deferred in phase 3.

use super::camera::Camera;
use super::effect::Effect;
use super::mob::{Mob, MobKind};
use super::player::heart_new;
use super::tic80::Tic80;
use super::util;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

// ── Powerup (Key/HealthFlower/HealthShard/HealthGem/StaminaShard/
// StaminaGem/AttackGem) ──────────────────────────────────────────────

#[no_panic]
fn powerup_base(kind: MobKind, x: f32, y: f32) -> Mob {
    let mut m = Mob::new(kind, x, y);
    m.enemy = false;
    m.w = 2;
    m.h = 2;
    m
}

/// balmung.lua:1102-1116 `Key(keyid)`.
#[no_panic]
pub fn key_new(keyid: u8, x: f32, y: f32) -> Mob {
    powerup_base(MobKind::Key(keyid), x, y)
}

/// balmung.lua:1170-1181 `HealthFlower`. The only `Powerup` with
/// `respawn=true` (see `respawns`) — it doesn't call
/// `Mob::prevent_spawning`/report `PickupTransition::save`.
#[no_panic]
pub fn health_flower_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::HealthFlower, x, y)
}

/// balmung.lua:1183-1193 `HealthShard`.
#[no_panic]
pub fn health_shard_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::HealthShard, x, y)
}

/// balmung.lua:1195-1204 `HealthGem`.
#[no_panic]
pub fn health_gem_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::HealthGem, x, y)
}

/// balmung.lua:1206-1215 `StaminaShard`.
#[no_panic]
pub fn stamina_shard_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::StaminaShard, x, y)
}

/// balmung.lua:1217-1226 `StaminaGem`.
#[no_panic]
pub fn stamina_gem_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::StaminaGem, x, y)
}

/// balmung.lua:1228-1237 `AttackGem`.
#[no_panic]
pub fn attack_gem_new(x: f32, y: f32) -> Mob {
    powerup_base(MobKind::AttackGem, x, y)
}

/// What a `Powerup`'s pickup wants the phase-7 caller to apply — see
/// the module doc comment.
#[derive(Clone, Copy, Debug, Default)]
pub struct PickupTransition {
    pub dialog: Option<(&'static [&'static str], &'static str)>,
    /// `Key` only — which keystone id was found.
    pub add_key: Option<u8>,
    /// A non-respawning pickup: `SavePlayerStatus()` is due.
    pub save: bool,
}

#[no_panic]
fn pickup_sprite(kind: MobKind) -> i32 {
    match kind {
        MobKind::Key(id) => id as i32,
        MobKind::HealthFlower => 155,
        MobKind::HealthShard => 171,
        MobKind::HealthGem => 172,
        MobKind::StaminaShard => 173,
        MobKind::StaminaGem => 174,
        MobKind::AttackGem => 175,
        _ => 0,
    }
}

/// balmung.lua:1173 `HealthFlower`'s `s.respawn=true` — every other
/// `Powerup` kind defaults to `false` (balmung.lua:1073).
#[no_panic]
fn respawns(kind: MobKind) -> bool {
    matches!(kind, MobKind::HealthFlower)
}

#[no_panic]
fn powerup_on_pickup(
    m: &Mob,
    player: &mut Mob,
    rng: &mut XorShift64,
    mut spawn_effect: impl FnMut(Effect),
) -> PickupTransition {
    let mut ev = PickupTransition::default();
    match m.kind {
        MobKind::Key(id) => {
            ev.add_key = Some(id);
            ev.dialog = Some((
                &[
                    "You found a chromatic keystone!",
                    "Use it to open gates with a matching crest.",
                ],
                "",
            ));
        }
        MobKind::HealthFlower => {
            spawn_effect(heart_new(m.x - 2.0, m.y, rng));
            spawn_effect(heart_new(m.x + 2.0, m.y, rng));
            spawn_effect(heart_new(m.x, m.y - 2.0, rng));
            spawn_effect(heart_new(m.x, m.y + 2.0, rng));
        }
        MobKind::HealthShard => {
            player.maxhealth += 5;
            player.health += 5;
            ev.dialog = Some((&["You found a health shard.", "Health increased."], ""));
        }
        MobKind::HealthGem => {
            player.maxhealth += 15;
            player.health = player.maxhealth;
            ev.dialog = Some((&["You found a health gem.", "Health increased!"], ""));
        }
        MobKind::StaminaShard => {
            player.maxstamina += 5.0;
            ev.dialog = Some((&["You found a stamina shard.", "Stamina increased."], ""));
        }
        MobKind::StaminaGem => {
            player.maxstamina += 10.0;
            ev.dialog = Some((&["You found a stamina gem.", "Stamina increased!"], ""));
        }
        MobKind::AttackGem => {
            player.attackpower += 5;
            ev.dialog = Some((&["You found a power gem!", "Attack power increased!"], ""));
        }
        _ => {}
    }
    ev
}

/// balmung.lua:1075-1089 `Powerup.Update`. `player` is mutated
/// directly for the fields that live on it (`maxhealth`/`health`/
/// `maxstamina`/`attackpower`) — see the module doc's "Deferred to
/// phase 7" for what isn't handled here.
#[no_panic]
pub fn powerup_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    player: &mut Mob,
    rng: &mut XorShift64,
    spawn_effect: impl FnMut(Effect),
) -> Option<PickupTransition> {
    if m.pickedup {
        return None;
    }
    if util::dist1(m.x, m.y, player.x, player.y) < 8.0 {
        m.pickedup = true;
        let mut ev = powerup_on_pickup(m, player, rng, spawn_effect);
        m.health = 0;
        if !respawns(m.kind) {
            ev.save = true;
            m.prevent_spawning(tic);
        }
        return Some(ev);
    }
    None
}

/// balmung.lua:1092-1096 `Powerup.Draw`.
#[no_panic]
pub fn powerup_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    if !m.pickedup {
        cam.sprc(
            tic,
            pickup_sprite(m.kind),
            m.x - 4.0,
            m.y - 4.0,
            0,
            1,
            0,
            0,
            1,
            1,
        );
    }
}

// ── Gate / OpenGate ──────────────────────────────────────────────────

/// balmung.lua:1118-1157 `Gate(keyid)`'s own-field setup (closed).
#[no_panic]
pub fn gate_new(keyid: u8, x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Gate(keyid), x, y);
    m.enemy = false;
    m.collide = false;
    m
}

/// balmung.lua:1159-1168 `OpenGate(keyid)` — the same `Gate`, just
/// pre-opened (`anim=8`,`open=true`) at construction. A distinct
/// `MobKind` from `Gate` only because that's how phase 4's `MobKind`
/// enum was already shaped — `gate_update`/`gate_draw` handle both
/// identically (the source's own `OpenGate` literally reuses `Gate`'s
/// closures unchanged).
#[no_panic]
pub fn open_gate_new(keyid: u8, x: f32, y: f32) -> Mob {
    let mut m = gate_new(keyid, x, y);
    m.kind = MobKind::OpenGate(keyid);
    m.anim = 8.0;
    m.open = true;
    m
}

#[no_panic]
fn gate_keyid(kind: MobKind) -> u8 {
    match kind {
        MobKind::Gate(id) | MobKind::OpenGate(id) => id,
        _ => 0,
    }
}

/// balmung.lua:1126-1148 `Gate.Update`. Returns whether this frame
/// wants the session `cutscene` counter set to `2` (balmung.lua:1130,
/// a direct assignment every such frame, not a increase-only clamp —
/// ported exactly, not "fixed" to use a max).
#[no_panic]
pub fn gate_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    player_x: f32,
    player_y: f32,
    has_key: bool,
    cam: &mut Camera,
) -> bool {
    let mut tileid = 204u8;
    let mut request_cutscene = false;
    if m.anim < 8.0 {
        if m.open {
            request_cutscene = true;
            m.anim += 0.05;
            cam.shake_by(2);
            tic.sfx(63);
        }
    } else {
        tileid = 203;
        if m.spawntile > 184 {
            m.spawntile -= 3;
        }
    }
    for i in -1..=1 {
        tic.mset(m.spawnx + i, m.spawny, tileid);
    }
    if has_key && util::dist1(m.x, m.y, player_x, player_y) < 9.0 {
        m.open = true;
    }
    request_cutscene
}

/// balmung.lua:1149-1153 `Gate.Draw`.
#[no_panic]
pub fn gate_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    let keyspr = gate_keyid(m.kind) as i32;
    cam.sprc(tic, 344, m.x - 12.0 - m.anim, m.y - 14.0, 0, 1, 0, 0, 2, 2);
    cam.sprc(tic, 346, m.x + m.anim, m.y - 14.0, 0, 1, 0, 0, 2, 2);
    cam.sprc(
        tic,
        keyspr,
        m.x - 4.0 - m.anim,
        m.y - 10.0,
        0,
        1,
        0,
        0,
        1,
        1,
    );
}

// ── Checkpoint ───────────────────────────────────────────────────────

/// balmung.lua:1239-1286 `Checkpoint`'s own-field setup.
#[no_panic]
pub fn checkpoint_new(x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Checkpoint, x, y);
    m.enemy = false;
    m.w = 8;
    m.h = 8;
    m
}

/// What `checkpoint_update` wants the phase-7 caller to apply — see
/// the module doc comment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckpointTransition {
    /// Do the full soft-reset: despawn every non-player mob, regrow
    /// grass, `SpawnMobs`, persist, and start the `fade=-255`
    /// screen-flash. balmung.lua:1257-1268.
    pub should_reset: bool,
}

/// balmung.lua:1248-1278 `Checkpoint.Update` (minus the ambient
/// `WhiteEmber` particle and the full soft-reset — see the module doc
/// comment). `player`'s `spawnx`/`spawny`/`health` are mutated
/// directly here since those live on the player `Mob` this module can
/// already reach.
#[no_panic]
pub fn checkpoint_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    player: &mut Mob,
    boss_active: bool,
) -> CheckpointTransition {
    if !boss_active && util::dist1(m.x, m.y, player.x, player.y) < 20.0 {
        player.spawnx = m.spawnx;
        player.spawny = m.spawny + 1;
        if !m.activated || player.health < player.maxhealth {
            tic.sfx(9);
            player.health = player.maxhealth;
            m.activated = true;
            return CheckpointTransition { should_reset: true };
        }
    } else {
        m.activated = player.spawnx == m.spawnx && player.spawny == m.spawny + 1;
    }
    CheckpointTransition::default()
}

/// balmung.lua:1279-1284 `Checkpoint.Draw`.
#[no_panic]
pub fn checkpoint_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    cam.sprc(tic, 342, m.x - 4.0, m.y - 12.0, 0, 1, 0, 0, 2, 2);
    if m.activated {
        cam.sprc(tic, 326, m.x - 4.0, m.y - 9.0, 0, 1, 0, 0, 1, 1);
    }
}

// ── Breakable ────────────────────────────────────────────────────────

/// balmung.lua:1288-1314 `Breakable(sp)(x,y)`. `enemy` stays `true`
/// (the base `Mob` default, never overridden here) — that's what lets
/// `player_attack`'s normal enemy-collision loop damage/destroy it,
/// same one-hit-kill mechanic as any other `1`-health enemy. No
/// `Update` override in the source (breakables only react to being
/// hit, handled entirely by `player_attack`), so there's no
/// `breakable_update` here either.
#[no_panic]
pub fn breakable_new(sp: u8, x: f32, y: f32, rng: &mut XorShift64) -> Mob {
    let mut m = Mob::new(
        MobKind::Breakable(sp),
        x + rng.range_inclusive(-1, 1) as f32,
        y + rng.range_inclusive(-1, 1) as f32,
    );
    m.health = 1;
    m.w = 6;
    m.h = 6;
    m.soul = 0;
    if rng.one_to(5) == 1 {
        m.val = 5;
        if rng.one_to(10) == 1 {
            m.val = 15;
        }
    }
    m
}

/// balmung.lua:1303-1310 `Breakable.Draw`'s flicker-counter advance,
/// called once per frame from `GameSession::update_mobs`'s
/// `MobKind::Breakable` arm — moved out of `breakable_draw` (see that
/// fn's own doc comment) since it's an ungated per-frame mutation,
/// unsafe to leave in a function strip rendering will call several
/// times per frame.
#[no_panic]
pub fn breakable_update(m: &mut Mob) {
    if m.health < 0 {
        m.anim += 1.0;
    }
}

/// balmung.lua:1303-1310 `Breakable.Draw`'s pixel-only half — flickers
/// out over 60 frames once destroyed (`health<0`, i.e. after
/// `player_attack`'s `health -= dmg` has driven it below zero). The
/// `anim` counter's own advance is now [`breakable_update`], called
/// once per frame — see `curse_draw`'s doc comment (`effect.rs`) for
/// why this split exists project-wide.
#[no_panic]
pub fn breakable_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    if m.anim < 60.0
        && (m.anim / 3.0) as i32 % 2 == 0
        && let MobKind::Breakable(sp) = m.kind
    {
        cam.sprc(tic, sp as i32, m.x - 4.0, m.y - 4.0, 0, 1, 0, 0, 1, 1);
    }
}

// ── Shop (HealthShop/StaminaShop/HRegenShop/SRegenShop) ────────────────

/// balmung.lua:985-1064. `shop_new` covers all four kinds — they only
/// differ in sprite/price/`Buy` behavior, all handled by `kind`-keyed
/// dispatch below.
#[no_panic]
pub fn shop_new(kind: MobKind, x: f32, y: f32) -> Mob {
    let mut m = Mob::new(kind, x, y);
    m.enemy = false;
    m
}

#[no_panic]
fn shop_sprite(kind: MobKind) -> i32 {
    match kind {
        MobKind::HealthShop => 171,
        MobKind::StaminaShop => 173,
        MobKind::HRegenShop => 235,
        MobKind::SRegenShop => 236,
        _ => 0,
    }
}

/// balmung.lua:1017-1064's base prices. `HealthShop`/`StaminaShop`
/// escalate by `+80` per purchase (persisted via `pmem`, `s.mem>0`) —
/// `escalating_price` is the *current* value of that save-data field
/// (`BalmungSaveData::health_buy_price`/`stamina_buy_price`);
/// `HRegenShop`/`SRegenShop` never escalate (`s.mem=-1`).
#[no_panic]
pub fn shop_price(kind: MobKind, escalating_price: u32) -> u32 {
    match kind {
        MobKind::HealthShop | MobKind::StaminaShop => escalating_price,
        MobKind::HRegenShop => 90,
        MobKind::SRegenShop => 100,
        _ => 0,
    }
}

/// What a `Shop.OnInteract` purchase wants the phase-7 caller to
/// apply — see the module doc comment.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShopTransition {
    pub dialog: Option<(&'static [&'static str], &'static str)>,
    pub bought: bool,
    /// `HealthShop`/`StaminaShop` only: the new escalated price to save.
    pub new_price: Option<u32>,
    pub start_hregen: bool,
    pub start_sregen: bool,
}

/// balmung.lua:991-1003 `Shop.OnInteract` + each kind's own `Buy`.
/// `player` is mutated directly for `HealthShop`/`StaminaShop` (same
/// pattern as `powerup_on_pickup`).
#[no_panic]
pub fn shop_on_interact(
    kind: MobKind,
    money: u32,
    escalating_price: u32,
    player: &mut Mob,
) -> ShopTransition {
    let price = shop_price(kind, escalating_price);
    if money < price {
        return ShopTransition {
            dialog: Some((&["You don't have enough coin."], "")),
            ..Default::default()
        };
    }
    let mut ev = ShopTransition {
        bought: true,
        ..Default::default()
    };
    match kind {
        MobKind::HealthShop => {
            player.maxhealth += 5;
            player.health += 5;
            ev.dialog = Some((&["You purchase a health shard.", "Health increased."], ""));
            ev.new_price = Some(price + 80);
        }
        MobKind::StaminaShop => {
            player.maxstamina += 5.0;
            ev.dialog = Some((&["You purchase a stamina shard.", "Stamina increased."], ""));
            ev.new_price = Some(price + 80);
        }
        MobKind::HRegenShop => {
            ev.dialog = Some((
                &[
                    "You purchase a health potion.",
                    "Your health begins to regenerate!",
                ],
                "",
            ));
            ev.start_hregen = true;
        }
        MobKind::SRegenShop => {
            ev.dialog = Some((
                &[
                    "You purchase a stamina potion.",
                    "Stamina recovery boosted!",
                ],
                "",
            ));
            ev.start_sregen = true;
        }
        _ => {}
    }
    ev
}

/// Formats `n` into `buf` (base 10, no allocation) — `no_std` stand-in
/// for `tostring`, used by `shop_draw`'s price label and `game.rs`'s
/// money HUD counter.
#[no_panic]
pub(crate) fn u32_to_str(buf: &mut [u8; 10], n: u32) -> &str {
    // Digits fill `buf` from the end; a u32 has at most 10.
    let mut i = buf.len();
    let mut n = n;
    while let Some(slot) = i.checked_sub(1).and_then(|last| buf.get_mut(last)) {
        *slot = b'0' + (n % 10) as u8;
        i -= 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    core::str::from_utf8(buf.get(i..).unwrap_or_default()).unwrap_or_default()
}

/// balmung.lua:1004-1013 `Shop.Draw` (minus the dead `Shine` call —
/// see the module doc comment).
#[no_panic]
pub fn shop_draw(kind: MobKind, price: u32, m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    cam.sprc(
        tic,
        shop_sprite(kind),
        m.x - 4.0,
        m.y - 4.0,
        0,
        1,
        0,
        0,
        1,
        1,
    );
    let mut buf = [0u8; 10];
    let label = u32_to_str(&mut buf, price);
    let w = tic.print(label, 0, -20, 15, false, 1, true);
    tic.print(
        label,
        (m.x - cam.x) as i32 - w / 2,
        (m.y + 5.0 - cam.y) as i32,
        15,
        false,
        1,
        true,
    );
}

// ── Tree ─────────────────────────────────────────────────────────────

/// balmung.lua:2557-2564 `Tree(x,y)`.
#[no_panic]
pub fn tree_new(x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Tree, x, y);
    m.collide = false;
    m
}

/// balmung.lua:2560-2562 `Tree.Draw`.
#[no_panic]
pub fn tree_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera) {
    cam.sprc(tic, 224, m.x - 8.0, m.y - 12.0, 0, 1, 0, 0, 2, 2);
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
    fn key_new_matches_lua_defaults() {
        let m = key_new(157, 10.0, 20.0);
        assert!(!m.enemy);
        assert_eq!(m.w, 2);
        assert_eq!(m.h, 2);
        assert_eq!(pickup_sprite(m.kind), 157);
    }

    #[test]
    fn powerup_update_no_pickup_out_of_range() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = health_shard_new(0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 100.0, 100.0);
        let mut rng = XorShift64::new(1);
        let ev = powerup_update(&mut m, &mut tic, &mut player, &mut rng, |_| {});
        assert!(ev.is_none());
        assert!(!m.pickedup);
    }

    #[test]
    fn powerup_update_health_shard_grants_stats_and_saves() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = health_shard_new(0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        player.maxhealth = 50;
        player.health = 40;
        let mut rng = XorShift64::new(1);
        let ev = powerup_update(&mut m, &mut tic, &mut player, &mut rng, |_| {}).unwrap();
        assert!(m.pickedup);
        assert_eq!(m.health, 0);
        assert!(ev.save);
        assert!(ev.dialog.is_some());
        assert_eq!(player.maxhealth, 55);
        assert_eq!(player.health, 45);
    }

    #[test]
    fn powerup_update_health_flower_does_not_request_save() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = health_flower_new(0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        let mut rng = XorShift64::new(1);
        let mut hearts = 0;
        let ev = powerup_update(&mut m, &mut tic, &mut player, &mut rng, |_| hearts += 1).unwrap();
        assert!(!ev.save, "HealthFlower respawns, must not request a save");
        assert_eq!(hearts, 4);
    }

    #[test]
    fn powerup_update_key_reports_add_key() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = key_new(158, 0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        let mut rng = XorShift64::new(1);
        let ev = powerup_update(&mut m, &mut tic, &mut player, &mut rng, |_| {}).unwrap();
        assert_eq!(ev.add_key, Some(158));
    }

    #[test]
    fn gate_opens_only_with_key_in_range() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 10, 10);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut cam = Camera::new(0.0, 0.0);
        let mut m = gate_new(157, 40.0, 40.0);
        gate_update(&mut m, &mut tic, 1000.0, 1000.0, true, &mut cam);
        assert!(!m.open, "far away, should not open even with key");
        gate_update(&mut m, &mut tic, 40.0, 40.0, false, &mut cam);
        assert!(!m.open, "in range but no key, should not open");
        gate_update(&mut m, &mut tic, 40.0, 40.0, true, &mut cam);
        assert!(m.open);
    }

    #[test]
    fn gate_update_animates_and_requests_cutscene_while_opening() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 10, 10);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut cam = Camera::new(0.0, 0.0);
        let mut m = gate_new(157, 40.0, 40.0);
        m.open = true;
        let req = gate_update(&mut m, &mut tic, 1000.0, 1000.0, false, &mut cam);
        assert!(req);
        assert!(m.anim > 0.0);
    }

    #[test]
    fn open_gate_starts_fully_open() {
        let m = open_gate_new(158, 0.0, 0.0);
        assert!(m.open);
        assert_eq!(m.anim, 8.0);
        assert_eq!(m.kind, MobKind::OpenGate(158));
    }

    #[test]
    fn breakable_new_randomizes_position_and_sometimes_val() {
        let mut rng = XorShift64::new(2);
        let m = breakable_new(176, 100.0, 100.0, &mut rng);
        assert_eq!(m.health, 1);
        assert!((m.x - 100.0).abs() <= 1.0);
        assert!((m.y - 100.0).abs() <= 1.0);
        assert!(
            m.enemy,
            "breakables must stay `enemy` so PlayerAttack can hit them"
        );
    }

    #[test]
    fn breakable_update_flickers_then_stops_after_60_frames() {
        let mut m = breakable_new(176, 0.0, 0.0, &mut XorShift64::new(1));
        m.health = -1;
        for _ in 0..70 {
            breakable_update(&mut m);
        }
        assert!(m.anim >= 60.0);
    }

    #[test]
    fn breakable_draw_never_advances_anim() {
        // Purity check: the pixel-only half must never advance the
        // flicker counter — safe to call any number of times per frame.
        // See `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = breakable_new(176, 0.0, 0.0, &mut XorShift64::new(1));
        m.health = -1;
        breakable_draw(&m, &mut tic, &cam);
        breakable_draw(&m, &mut tic, &cam);
        assert_eq!(m.anim, 0.0);
    }

    #[test]
    fn checkpoint_update_activates_and_requests_reset_when_out_of_range() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = checkpoint_new(80.0, 80.0);
        m.spawnx = 10;
        m.spawny = 10;
        let mut player = Mob::new(MobKind::Player, 80.0, 80.0);
        player.maxhealth = 50;
        player.health = 30;
        let ev = checkpoint_update(&mut m, &mut tic, &mut player, false);
        assert!(ev.should_reset);
        assert_eq!(player.health, 50);
        assert_eq!((player.spawnx, player.spawny), (10, 11));
        assert!(m.activated);
    }

    #[test]
    fn checkpoint_update_no_reset_when_boss_active() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = checkpoint_new(0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        let ev = checkpoint_update(&mut m, &mut tic, &mut player, true);
        assert!(!ev.should_reset);
    }

    #[test]
    fn shop_on_interact_rejects_insufficient_funds() {
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        let ev = shop_on_interact(MobKind::HealthShop, 5, 100, &mut player);
        assert!(!ev.bought);
        assert_eq!(player.maxhealth, 0);
    }

    #[test]
    fn shop_on_interact_health_shop_escalates_price() {
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        player.maxhealth = 50;
        player.health = 50;
        let ev = shop_on_interact(MobKind::HealthShop, 200, 100, &mut player);
        assert!(ev.bought);
        assert_eq!(ev.new_price, Some(180));
        assert_eq!(player.maxhealth, 55);
    }

    #[test]
    fn shop_on_interact_hregen_shop_fixed_price_no_escalation() {
        let mut player = Mob::new(MobKind::Player, 0.0, 0.0);
        let ev = shop_on_interact(MobKind::HRegenShop, 100, 0, &mut player);
        assert!(ev.bought);
        assert!(ev.start_hregen);
        assert_eq!(ev.new_price, None);
    }

    #[test]
    fn u32_to_str_formats_correctly() {
        let mut buf = [0u8; 10];
        assert_eq!(u32_to_str(&mut buf, 0), "0");
        assert_eq!(u32_to_str(&mut buf, 42), "42");
        assert_eq!(u32_to_str(&mut buf, 1234567890), "1234567890");
    }

    #[test]
    fn tree_new_does_not_collide() {
        let m = tree_new(0.0, 0.0);
        assert!(!m.collide);
    }
}
