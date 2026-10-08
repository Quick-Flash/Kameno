/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `Mob` — verbatim port of `balmung.lua`'s `Mob()` base constructor
//! (balmung.lua:218-362) and `MobKind` — the Rust replacement for the
//! source's per-spawn-site closures (`spawntiles[id] = Constructor`,
//! balmung.lua:2353-2565). See the port plan's Architecture Mapping:
//! same idea as Ardynia's `EntityKind` enum + match-based dispatch
//! replacing a C++ function-pointer table, just replacing Lua closures
//! here instead.
//!
//! **Scope note**: only the fields the base `Mob()` constructor itself
//! sets are here. Each spawn-site constructor in the source adds its
//! own extra fields dynamically to the returned table (e.g. NPCs get
//! `dpos`/`sp`/`loop`/`name`; `Golem` gets attack-phase timers) — since
//! Lua doesn't have one unified "entity struct" to read those from up
//! front (unlike Ardynia's original C++ `Entity` class), those extra
//! fields are added to this struct incrementally as each `MobKind` is
//! actually ported in phase 5, not speculated here.

use super::physics;
use super::tic80::Tic80;
use super::util;
use supren_no_panic::no_panic;

/// State machine values `Mob.state` uses. balmung.lua:211-216.
pub const STATE_IDLE: u8 = 0;
pub const STATE_WALK: u8 = 1;
pub const STATE_ATTACK: u8 = 2;
pub const STATE_FLEE: u8 = 3;
pub const STATE_DYING: u8 = 4;
pub const STATE_WAIT: u8 = 5;

/// Which behavior a `Mob` has — the Rust stand-in for the source's
/// per-spawn-site closure. Variants carry a parameter only where the
/// source's own constructor call does (`Key(157)`, `Breakable(176)`,
/// ...); everything else is a bare marker the phase-5 dispatch match
/// arms key off.
///
/// Tile ids double as the parameter for `Key`/`Gate`/`OpenGate` (the
/// keystone id: 157/158/159, balmung.lua:2374-2384), `Breakable` (the
/// tile id itself: 176/177/178, balmung.lua:2368-2370, since its
/// broken-vs-whole sprite is a direct function of which tile it was),
/// and `Npc` (the *spawn* tile id — 161/163/165/166/167/168/169/146-152
/// — since each is bound to a distinct dialog table at the source's
/// `spawntiles[id] = NPC(...)` call site; phase 5c's NPC dialog table
/// is keyed the same way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobKind {
    /// The player itself is a `Mob` too (balmung.lua:540,
    /// `table.insert(mobs,player)` at :955) — not spawn-tile driven.
    Player,

    Imp,
    Mino,
    Sentinel,
    DireImp,
    DireMino,
    DireSentinel,

    Golem,
    GolemBoss,
    ArcherBoss,
    ArcaneBoss,
    Siegfried,

    Breakable(u8),
    Checkpoint,
    OpenGate(u8),
    Gate(u8),
    Key(u8),

    HealthFlower,
    HealthShard,
    HealthGem,
    StaminaShard,
    StaminaGem,
    AttackGem,

    HealthShop,
    StaminaShop,
    HRegenShop,
    SRegenShop,

    Npc(u8),

    /// balmung.lua:2556-2564 Tree — spawned from `treetiles`, not
    /// `spawntiles` (a separate table; trees don't despawn/respawn the
    /// same way as everything else, see `SpawnMobs`, balmung.lua:2596-2604).
    Tree,
}

/// Verbatim port of `balmung.lua`'s `Mob()` base fields
/// (balmung.lua:218-248) — every field a fresh mob starts with, before
/// any kind-specific constructor customizes it further.
pub struct Mob {
    pub kind: MobKind,

    /// World-space position, in pixels. `f32` (not `i32`) because
    /// `Move`'s sub-pixel speed accumulation (phase 5's port of
    /// `Mob.Move`, balmung.lua:297-320, `math.modf`) needs the
    /// fractional part to carry over between frames.
    pub x: f32,
    pub y: f32,

    /// Facing/movement angle, 0-7 (index into the source's 8-direction
    /// `cos`/`sin` tables, balmung.lua:52-55).
    pub dir: u8,
    /// balmung.lua:223 `s.err=0` — set but never read anywhere else in
    /// the source; kept for fidelity (a real, if unused, field).
    pub err: f32,
    pub moving: bool,
    pub hitpause: i32,
    /// Collision bounding-box size, pixels. Defaults 4×4.
    pub w: u8,
    pub h: u8,
    pub climb: bool,
    pub health: i32,
    pub invuln: i32,
    pub knockback: i32,
    pub knockbackdir: u8,
    pub lightness: f32,
    pub stun: i32,
    /// Tile coordinates (not pixels) this mob was spawned at — used to
    /// restore the map tile on despawn (`Despawn`/`PreventSpawning`,
    /// balmung.lua:353-360).
    pub spawnx: i32,
    pub spawny: i32,
    pub spawntile: u8,
    pub delete: bool,
    pub enemy: bool,
    pub collide: bool,
    pub boss: bool,
    pub soul: i32,
    /// Last frame's movement delta — set by the caller after `Update`
    /// (`m.dx=m.x-prevx` etc, balmung.lua:2969-2973), not by `Mob`
    /// itself despite living on the same struct in the source.
    pub dx: f32,
    pub dy: f32,
    pub state: u8,
    pub state_timer: i32,
    pub range: i32,
    pub val: i32,

    // ── Kind-specific fields, added incrementally per the module doc's
    // scope note — currently just what `Imp`/`Mino`/`Sentinel` (and
    // their `Dire*` stat-variants) need. ──────────────────────────────
    /// Where a `Walk`-state mob is currently headed.
    /// `Imp`/`Mino`: balmung.lua:1320-1321,1422-1423.
    pub target_x: f32,
    pub target_y: f32,
    /// `Imp`/`Mino`'s per-instance movement speed (`Dire*` variants use
    /// a higher value). balmung.lua:1323,1414 (`Imp`/`DireImp`'s `spd`;
    /// `Mino` has no `spd` field of its own — always calls
    /// `MoveAroundObstacles` with a literal `0.5`/`0.25`).
    pub spd: f32,
    /// Attack damage. `Imp`/`Mino`/`Golem`/... each set their own.
    /// balmung.lua:1327,1425.
    pub dmg: i32,
    /// Base sprite id for this mob's walk/attack frames.
    /// balmung.lua:1328,1426.
    pub sp: i32,
    /// `Mino`'s thrown-weapon sprite id (drawn separately from `sp`
    /// during its attack animation). balmung.lua:1427.
    pub asp: i32,
    /// `true` for the buffed `Dire*` stat-variant of a kind.
    /// `DireImp`/`DireMino`: balmung.lua:1409,1508 (set but never read
    /// — the source doesn't actually branch on it for these two,
    /// unlike `Sentinel`, which does — kept anyway since it's a real
    /// field the source sets). `Sentinel`/`DireSentinel`:
    /// balmung.lua:1580,1660 (read, changes attack behavior).
    pub dire: bool,
    /// How long the player's melee attack stuns this mob for —
    /// `PlayerAttack`'s `m.stun=m.stunamt or 25` (balmung.lua:825,
    /// phase 6). `None` until a kind sets it (`Imp`/`Mino`: 30,
    /// balmung.lua:1322,1424) — the source's `or 25` fallback becomes
    /// `unwrap_or(25)` at the phase-6 read site rather than baking a
    /// default in here, so "this kind never set it" stays
    /// distinguishable from "this kind explicitly wants 25".
    pub stun_amt: Option<i32>,
    /// `Sentinel`'s pending line-attack endpoints (`tx1,ty1` the fixed
    /// start point, `tx2,ty2` the delta to the other end — the source
    /// reuses these both to build the `LineBlast`/`LineBlast2` effect
    /// and, separately, to redraw its own aim-line preview during the
    /// windup). balmung.lua:1575-1578,1604-1607.
    pub tx1: f32,
    pub ty1: f32,
    pub tx2: f32,
    pub ty2: f32,
    /// `Sentinel`'s dire-variant "fire twice in a row" flag; every boss
    /// (`Golem`/`ArcherBoss`/`ArcaneBoss`/`Siegfried`) reuses this same
    /// field for which of its several attack patterns is active.
    /// balmung.lua:1579,1617-1624 (Sentinel); 1675 etc (bosses).
    pub attackid: i32,
    /// Boss health-bar denominator + HUD name — `0`/`""` for every
    /// non-boss kind. balmung.lua:1668-1669,1678 etc.
    pub maxhealth: i32,
    pub name: &'static str,
    /// `Siegfried`'s "already used the phase-2 attack-id-0 volley since
    /// dropping below half health" flag — his own boss-specific
    /// two-phase gate, not shared with any other boss.
    /// balmung.lua:2204,2276-2286.
    pub two: bool,

    // ── Player-only fields (phase 6) ──────────────────────────────────
    // The player is a `Mob` too (`MobKind::Player`,
    // `table.insert(mobs,player)`, balmung.lua:955) — its extra fields
    // live directly here rather than a separate struct, same "grow
    // incrementally" approach as every other kind. Every other
    // `MobKind` just leaves these at their zero/false default.
    /// balmung.lua:2621 `player.curse=0` — ticks a `CurseEffect` +
    /// grass-wither every 5 frames while positive (phase 6's
    /// `player_update`), and scales melee damage down / decays on hit
    /// (phase 6's `player_attack`).
    pub curse: i32,
    /// balmung.lua:550 — set once at construction and never read or
    /// incremented anywhere else in the whole source (verified by
    /// grepping the full script); a genuinely dead field, same
    /// category as `Mob::err`. Kept for fidelity.
    pub healthshards: i32,
    pub staminashards: i32,
    /// balmung.lua:553 `player.maxstamina=30`.
    pub maxstamina: f32,
    pub stamina: f32,
    /// balmung.lua:556 `player.attackpower=10`.
    pub attackpower: i32,
    /// balmung.lua:2631 `player.cooldown=30` — set by `RespawnPlayer`,
    /// not the base constructor (phase 7 wires that reset); read by
    /// `Attacking`/`player_update`/`player_draw` as `-s.cooldown`, the
    /// most-negative `attack` value between swings.
    pub cooldown: i32,
    /// balmung.lua:2630 `player.attack=-30` — counts down from a swing
    /// (positive = mid-swing) toward `-cooldown` (ready again).
    pub attack: i32,
    /// balmung.lua:621,639 `s.attackid` — the player's own 1-3 swing-
    /// shape cycle (`s.attackid=1+(s.attackid%3)` each new swing), reset
    /// to `0` between swings. Named `attackid_player` (not `attackid`)
    /// since that field's already used by every boss/`Sentinel` for
    /// their own, unrelated attack-pattern selector.
    pub attackid_player: i32,
    /// balmung.lua:613 `s.block=0` — Lua's numeric 0/1 flag, kept as a
    /// `bool` here (nothing ever does arithmetic on it).
    pub block: bool,
    /// balmung.lua:582,690-700,919 walk-cycle frame counter.
    pub walktimer: i32,

    // ── World-object fields (phase 5d) ────────────────────────────────
    /// `Powerup`'s "already collected" flag (`Key`/`HealthFlower`/
    /// `HealthShard`/`HealthGem`/`StaminaShard`/`StaminaGem`/
    /// `AttackGem`) — balmung.lua:1071,1081. Distinct from `health<=0`:
    /// the source sets both independently on pickup.
    pub pickedup: bool,
    /// Reused by two unrelated kinds, same field for both (never both
    /// at once, since a `Mob` is only ever one `MobKind`): `Gate`'s
    /// door-swing progress, `0.0..=8.0` in `0.05` steps
    /// (balmung.lua:1122,1131); `Breakable`'s post-death animation
    /// frame counter (balmung.lua:1295,1305 — an integer count stored
    /// as a plain Lua number, `f32` here for the same reason as
    /// `Gate`'s use).
    pub anim: f32,
    /// `Gate`'s "currently swinging open" flag. balmung.lua:1123.
    pub open: bool,
    /// `Checkpoint`'s "this is the player's current respawn point"
    /// flag. balmung.lua:1244.
    pub activated: bool,

    // ── NPC fields (phase 5c) ──────────────────────────────────────────
    /// `NPC`'s current dialog-page index (balmung.lua:2403,2411,2413) —
    /// `sp`/`name` (both already generic `Mob` fields, reused here) and
    /// `loop_dialog` are set once at construction; the actual dialog
    /// *text* for a given page is looked up from the static per-tile
    /// table in `npc.rs`, not stored here.
    pub dpos: i32,
    /// `NPC`'s "no more new dialog to show" flag — gates the "!"
    /// indicator sprite. balmung.lua:2408,2416.
    pub over: bool,
    /// `NPC`'s "`OnInteract` cycles pages instead of advancing once and
    /// stopping" flag. balmung.lua:2405,2410-2414.
    pub loop_dialog: bool,
    /// `NPC`'s sprite-flip toward the player, re-checked every 30
    /// frames. balmung.lua:2406,2421-2424. `i32` (not `bool`) since it's
    /// passed straight through to `spr`'s `flip` parameter.
    pub npc_flip: i32,
    /// `NPC`'s dialog pages, resolved once at construction (`npc.rs`'s
    /// per-spawn-site constructors — some, like tile 161's `Andrea`,
    /// pick one of several static tables based on save-data key
    /// possession *at spawn time*, balmung.lua:2436-2463; the choice
    /// itself isn't re-evaluated afterward, so storing the already-
    /// resolved table here rather than the raw tile id is faithful).
    /// `None` for every non-`Npc` kind.
    pub npc_dialog: Option<&'static [&'static [&'static str]]>,
}

impl Mob {
    /// balmung.lua:218-248 `Mob(x,y)`.
    #[no_panic]
    pub fn new(kind: MobKind, x: f32, y: f32) -> Self {
        Self {
            kind,
            x,
            y,
            dir: 0,
            err: 0.0,
            moving: false,
            hitpause: 0,
            w: 4,
            h: 4,
            climb: false,
            health: 50,
            invuln: 0,
            knockback: 0,
            knockbackdir: 0,
            lightness: 0.5,
            stun: 0,
            spawnx: supren_math::floor(x / 8.0) as i32,
            spawny: supren_math::floor(y / 8.0) as i32,
            spawntile: 1,
            delete: false,
            enemy: true,
            collide: true,
            boss: false,
            soul: 1,
            dx: 0.0,
            dy: 0.0,
            state: STATE_IDLE,
            state_timer: 0,
            range: 0,
            val: 0,
            target_x: x,
            target_y: y,
            spd: 0.0,
            dmg: 0,
            sp: 0,
            asp: 0,
            dire: false,
            stun_amt: None,
            tx1: x,
            ty1: y,
            tx2: x,
            ty2: y,
            attackid: 0,
            maxhealth: 0,
            name: "",
            two: false,
            curse: 0,
            healthshards: 0,
            staminashards: 0,
            maxstamina: 0.0,
            stamina: 0.0,
            attackpower: 0,
            cooldown: 0,
            attack: 0,
            attackid_player: 0,
            block: false,
            walktimer: 0,
            pickedup: false,
            anim: 0.0,
            open: false,
            activated: false,
            dpos: 0,
            over: false,
            loop_dialog: false,
            npc_flip: 0,
            npc_dialog: None,
        }
    }

    /// balmung.lua:258-262 `Mob.CanAct`.
    #[no_panic]
    pub fn can_act(&self) -> bool {
        self.knockback <= 0 && self.stun <= 0 && self.health > 0
    }

    /// balmung.lua:281-294 `Mob.Update` — the base update every kind's
    /// own `Update` calls first via `supUpdate` (balmung.lua:1319,1421,
    /// ...): invuln/knockback/stun countdown, and (for a defeated boss)
    /// capturing its spawn tile so it doesn't respawn on revisit. Named
    /// `base_update` rather than `update` since `MobKind`-specific
    /// dispatch (phase 5's per-kind `update` functions) calls this
    /// explicitly first, mirroring the source's explicit `supUpdate`
    /// call rather than Rust trait-style method overriding.
    #[no_panic]
    pub fn base_update(&mut self, tic: &impl Tic80, frame: u64) {
        if self.invuln > 0 {
            self.invuln -= 1;
        }
        if self.knockback > 0 {
            self.knockback -= 1;
            let mag = self.knockback as f32 * self.lightness;
            self.mv(tic, frame, self.knockbackdir as i32, mag);
        }
        if self.stun > 0 {
            self.stun -= 1;
        }
        if self.boss && self.health <= 0 {
            self.prevent_spawning(tic);
        }
    }

    /// balmung.lua:249-251 `Mob.FacePoint`.
    #[no_panic]
    pub fn face_point(&mut self, tx: f32, ty: f32) {
        self.dir = util::atan(tx - self.x, ty - self.y);
    }

    /// balmung.lua:252-254 `Mob.UpdateTimer`.
    #[no_panic]
    pub fn update_timer(&mut self) {
        self.state_timer = (self.state_timer - 1).max(0);
    }

    /// balmung.lua:255-257 `Mob.CurrentTile`.
    #[no_panic]
    pub fn current_tile(&self, tic: &impl Tic80) -> i32 {
        tic.mget(
            supren_math::floor(self.x / 8.0) as i32,
            supren_math::floor(self.y / 8.0) as i32,
        )
    }

    /// balmung.lua:263-268 `Mob.PlaceFree`. `x1`/`y1` default to this
    /// mob's own current position when `None` (the source's `x1=x1 or
    /// s.x`).
    #[no_panic]
    pub fn place_free(&self, tic: &impl Tic80, x1: Option<f32>, y1: Option<f32>) -> bool {
        let x1 = x1.unwrap_or(self.x);
        let y1 = y1.unwrap_or(self.y);
        let mget = |x: i32, y: i32| tic.mget(x, y) as u8;
        !physics::box_solid(
            &mget,
            x1 - self.w as f32 / 2.0,
            y1 - self.h as f32 / 2.0,
            self.w as f32,
            self.h as f32,
            self.climb,
        )
    }

    /// balmung.lua:272-280 `Mob.SeesPoint`.
    #[no_panic]
    pub fn sees_point(&self, tic: &impl Tic80, x1: f32, y1: f32) -> bool {
        let d = util::dist1(self.x, self.y, x1, y1);
        if d > 160.0 {
            return false;
        }
        let mget = |x: i32, y: i32| tic.mget(x, y) as u8;
        match util::cast_ray(mget, self.x, self.y, x1 - self.x, y1 - self.y) {
            None => true,
            Some(hit) => util::dist1(self.x, self.y, hit.x, hit.y) > d,
        }
    }

    /// balmung.lua:269-271 `Mob.SeesPlayer`.
    #[no_panic]
    pub fn sees_player(&self, tic: &impl Tic80, player_x: f32, player_y: f32) -> bool {
        self.sees_point(tic, player_x, player_y)
    }

    /// balmung.lua:297-320 `Mob.Move`. `frame` is the global frame
    /// counter (`t`) the source's sub-pixel-speed trick reads.
    #[no_panic]
    pub fn mv(&mut self, tic: &impl Tic80, frame: u64, dir: i32, mag: f32) -> bool {
        if mag == 0.0 {
            return false;
        }
        let (dir, mag) = if mag < 0.0 {
            (util::add_angles(dir, 4), -mag)
        } else {
            (dir.rem_euclid(8), mag)
        };
        let int_mag = supren_math::trunc(mag);
        let fr = mag - int_mag;
        let mut mag = int_mag;
        if fr != 0.0 {
            let period = 1.0 / fr;
            let frame = frame as f32;
            // Fused subtraction preserves the fractional tick near a multiple.
            // Rounded division may choose the next quotient; correct that case.
            let mut phase =
                supren_math::mul_add(-supren_math::floor(frame / period), period, frame);
            // At long uptimes the quotient can exceed f32's exact integer
            // range. Reduce its residual again instead of losing whole ticks.
            while phase >= period || phase <= -period {
                phase = supren_math::mul_add(-supren_math::floor(phase / period), period, phase);
            }
            let phase = if phase < 0.0 { phase + period } else { phase };
            if phase < 1.0 {
                mag += 1.0;
            }
        }
        let dir = dir as usize & 7;
        let mut moved = false;
        self.dx = mag * util::COS[dir];
        if self.place_free(tic, Some(self.x + self.dx), Some(self.y)) {
            self.x += self.dx;
            moved = true;
        }
        self.dy = mag * util::SIN[dir];
        if self.place_free(tic, Some(self.x), Some(self.y + self.dy)) {
            self.y += self.dy;
            moved = true;
        }
        moved
    }

    /// balmung.lua:322-335 `Mob.MoveAroundObstacles` — tries the
    /// current heading first, then increasingly wide side-steps
    /// (`0,+1,-1,+2,-2` around `self.dir`) until it finds a clear
    /// direction to actually move in, committing to that as the new
    /// facing.
    #[no_panic]
    pub fn move_around_obstacles(&mut self, tic: &impl Tic80, frame: u64, amt: f32) {
        const LOOK: f32 = 2.0;
        for d in [0, 1, -1, 2, -2] {
            let dd = util::add_angles(self.dir as i32, d);
            let ddu = dd as usize & 7;
            if self.place_free(
                tic,
                Some(self.x + util::COS[ddu] * LOOK),
                Some(self.y + util::SIN[ddu] * LOOK),
            ) {
                self.dir = dd as u8;
                self.mv(tic, frame, dd, amt);
                return;
            }
        }
    }

    /// balmung.lua:353-356 `Mob.Despawn`.
    #[no_panic]
    pub fn despawn(&mut self, tic: &mut impl Tic80) {
        self.delete = true;
        tic.mset(self.spawnx, self.spawny, self.spawntile);
    }

    /// balmung.lua:357-360 `Mob.PreventSpawning`. Only the tile-capture
    /// half — the source's `SaveDespawn(s.spawnx,s.spawny)` call
    /// updates the save data's persistence bitset, which needs the
    /// live `BalmungSaveData` + `data::SAVELOCS` lookup; the phase-7
    /// game loop does that itself right after calling this (it already
    /// has both in scope, and `Mob` has no business owning save state).
    #[no_panic]
    pub fn prevent_spawning(&mut self, tic: &impl Tic80) {
        self.spawntile = tic.mget(self.spawnx, self.spawny) as u8;
    }
}

/// balmung.lua:336-352 `Mob.HandleMobCollisions` — free function since
/// it needs simultaneous access to `mobs[self_index]` and every other
/// entry, which a `&mut self` method can't express in Rust; the
/// source's `m~=s` identity check becomes an index comparison instead.
#[no_panic]
pub fn handle_mob_collisions(mobs: &mut [Mob], self_index: usize, tic: &impl Tic80, frame: u64) {
    match mobs.get(self_index) {
        Some(me) if me.health > 0 && me.collide => {}
        _ => return,
    }
    for i in 0..mobs.len() {
        if i == self_index {
            continue;
        }
        let Some((ox, oy, ow, oh, ohealth, ocollide)) = mobs
            .get(i)
            .map(|m| (m.x, m.y, m.w, m.h, m.health, m.collide))
        else {
            continue;
        };
        if ohealth <= 0 || !ocollide {
            continue;
        }
        // Read again each time: a push below moves this mob.
        let Some(s) = mobs.get(self_index) else {
            return;
        };
        let l1 = s.x - s.w as f32 / 2.0;
        let l2 = ox - ow as f32 / 2.0;
        let u1 = s.y - s.h as f32 / 2.0;
        let u2 = oy - oh as f32 / 2.0;
        if l1 < l2 + ow as f32
            && l1 + s.w as f32 > l2
            && u1 < u2 + oh as f32
            && u1 + s.h as f32 > u2
        {
            let dir = util::atan(s.x - ox, s.y - oy);
            if let Some(me) = mobs.get_mut(self_index) {
                me.mv(tic, frame, dir as i32, 1.0);
            }
        }
    }
}

/// balmung.lua:336-352 `Mob.HandleMobCollisions`, as it applies when
/// `self` is the player — the source's `player` is itself an entry in
/// the shared `mobs` table, so it already ran this same check against
/// every other mob. Since this port keeps the player in its own
/// `GameSession::player` field instead (phase 6's decision — see
/// `game.rs`'s module doc), that push never happened here until now:
/// mobs the source marks `collide=true` (checkpoints/tombstones,
/// breakables, NPCs, shops, gates — every mob defaults to it, only a
/// handful of kinds like `Tree`/pickups opt out) could be walked
/// straight through.
///
/// Only pushes the *player* — deliberately does **not** push the mob
/// back in return, unlike the mob-vs-mob case `handle_mob_collisions`
/// already handles. A tombstone/NPC/shop visibly sliding away from a
/// light touch reads as wrong (they're fixtures, not physics objects);
/// mobs act as immovable obstacles from the player's perspective here,
/// the same way solid terrain tiles already do (the player bounces off
/// a wall, the wall doesn't move). Any *deliberate* displacement
/// (knockback) is already its own separate, attack-triggered mechanic
/// (`knockback`/`knockbackdir`), unaffected by this.
#[no_panic]
pub fn handle_player_mob_collisions(player: &mut Mob, mobs: &[Mob], tic: &impl Tic80, frame: u64) {
    if player.health <= 0 {
        return;
    }
    for m in mobs.iter() {
        if m.delete || m.health <= 0 || !m.collide {
            continue;
        }
        let l1 = player.x - player.w as f32 / 2.0;
        let l2 = m.x - m.w as f32 / 2.0;
        let u1 = player.y - player.h as f32 / 2.0;
        let u2 = m.y - m.h as f32 / 2.0;
        if l1 < l2 + m.w as f32
            && l1 + player.w as f32 > l2
            && u1 < u2 + m.h as f32
            && u1 + player.h as f32 > u2
        {
            let dir_player = util::atan(player.x - m.x, player.y - m.y);
            player.mv(tic, frame, dir_player as i32, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::renderer::{Tic80Screen, Tic80State};

    /// `Tic80State::new()` loads the *real* map, which has real terrain
    /// at arbitrary tile coordinates — tests that need guaranteed-clear
    /// ground must blank the tiles they use rather than assume any
    /// given coordinate happens to be open.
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
        let m = Mob::new(MobKind::Imp, 100.0, 200.0);
        assert_eq!(m.w, 4);
        assert_eq!(m.h, 4);
        assert_eq!(m.health, 50);
        assert_eq!(m.lightness, 0.5);
        assert!(m.enemy);
        assert!(m.collide);
        assert!(!m.boss);
        assert_eq!(m.soul, 1);
        assert_eq!(m.state, STATE_IDLE);
        assert_eq!(m.spawntile, 1);
    }

    #[test]
    fn new_computes_spawn_tile_coords() {
        let m = Mob::new(MobKind::Imp, 100.0, 207.0);
        assert_eq!(m.spawnx, 12); // 100 // 8
        assert_eq!(m.spawny, 25); // 207 // 8
    }

    #[test]
    fn can_act_gates_on_knockback_stun_health() {
        let mut m = Mob::new(MobKind::Imp, 0.0, 0.0);
        assert!(m.can_act());
        m.knockback = 1;
        assert!(!m.can_act());
        m.knockback = 0;
        m.stun = 1;
        assert!(!m.can_act());
        m.stun = 0;
        m.health = 0;
        assert!(!m.can_act());
    }

    #[test]
    fn face_point_sets_dir() {
        let mut m = Mob::new(MobKind::Imp, 0.0, 0.0);
        m.face_point(10.0, 0.0); // due east
        assert_eq!(m.dir, 0);
        m.face_point(-10.0, 0.0); // due west
        assert_eq!(m.dir, 4);
    }

    #[test]
    fn update_timer_decrements_floors_at_zero() {
        let mut m = Mob::new(MobKind::Imp, 0.0, 0.0);
        m.state_timer = 1;
        m.update_timer();
        assert_eq!(m.state_timer, 0);
        m.update_timer();
        assert_eq!(m.state_timer, 0);
    }

    #[test]
    fn place_free_blocked_by_solid_tile() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        // Tile 14 (SOLID+WATER) directly under the mob's box.
        Tic80Screen::state_only(&mut state).mset(2, 2, 14);
        let tic = Tic80Screen::state_only(&mut state);
        let m = Mob::new(MobKind::Imp, 16.0, 16.0);
        assert!(!m.place_free(&tic, None, None));
        assert!(m.place_free(&tic, Some(100.0), Some(100.0)));
    }

    #[test]
    fn mv_blocked_by_wall_does_not_move() {
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            for i in -2..3 {
                w.mset(10 + i, 10, 14); // wall of SOLID tiles to the east
            }
        }
        let tic = Tic80Screen::state_only(&mut state);
        let mut m = Mob::new(MobKind::Imp, 8.0 * 9.0 + 4.0, 8.0 * 10.0 + 4.0);
        let before = (m.x, m.y);
        m.mv(&tic, 0, 0, 2.0); // dir 0 = east, straight into the wall
        assert_eq!(
            (m.x, m.y),
            before,
            "blocked movement must not update position"
        );
    }

    #[test]
    fn mv_moves_when_clear() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut m = Mob::new(MobKind::Imp, 100.0, 100.0);
        assert!(m.mv(&tic, 0, 0, 2.0)); // dir 0 = east
        assert_eq!(m.x, 102.0);
        assert_eq!(m.y, 100.0);
    }

    #[test]
    fn mv_negative_magnitude_reverses_direction() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut m = Mob::new(MobKind::Imp, 100.0, 100.0);
        m.mv(&tic, 0, 0, -2.0); // dir 0 (east) negated = west
        assert_eq!(m.x, 98.0);
    }

    #[test]
    fn fractional_movement_matches_source_tick_schedule() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        for magnitude in [0.125_f32, 0.25, 0.5, 0.75, 1.1, 1.25, 1.5] {
            let fraction = magnitude - supren_math::trunc(magnitude);
            let period = 1.0 / fraction;
            for frame in (0..4096).chain([1 << 24, (1 << 24) + 1, 1 << 32, u64::MAX]) {
                let mut mob = Mob::new(MobKind::Imp, 100.0, 100.0);
                mob.mv(&tic, frame, 0, magnitude);
                // The exact IEEE remainder (host `%`) is the reference.
                let step = supren_math::trunc(magnitude)
                    + if (frame as f32) % period < 1.0 {
                        1.0
                    } else {
                        0.0
                    };
                assert_eq!(mob.x, 100.0 + step, "magnitude={magnitude}, frame={frame}");
            }
        }
    }

    #[test]
    fn despawn_restores_spawn_tile_and_marks_delete() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = Mob::new(MobKind::Imp, 100.0, 100.0);
        m.spawntile = 42;
        assert!(!m.delete);
        m.despawn(&mut tic);
        assert!(m.delete);
        assert_eq!(tic.mget(m.spawnx, m.spawny), 42);
    }

    #[test]
    fn prevent_spawning_captures_current_tile() {
        let mut state = Tic80State::new();
        Tic80Screen::state_only(&mut state).mset(12, 12, 77);
        let tic = Tic80Screen::state_only(&mut state);
        let mut m = Mob::new(MobKind::Imp, 8.0 * 12.0 + 4.0, 8.0 * 12.0 + 4.0);
        m.prevent_spawning(&tic);
        assert_eq!(m.spawntile, 77);
    }

    #[test]
    fn sees_point_false_when_out_of_range() {
        let mut state = Tic80State::new();
        let tic = Tic80Screen::state_only(&mut state);
        let m = Mob::new(MobKind::Imp, 0.0, 0.0);
        assert!(!m.sees_point(&tic, 1000.0, 0.0));
    }

    #[test]
    fn sees_point_true_with_clear_line_of_sight() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -1, -1, 7, 1);
        let tic = Tic80Screen::state_only(&mut state);
        let m = Mob::new(MobKind::Imp, 0.0, 0.0);
        assert!(m.sees_point(&tic, 50.0, 0.0));
    }

    #[test]
    fn sees_point_false_when_wall_blocks_line_of_sight() {
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            for j in -2..3 {
                w.mset(3, 8 + j, 14); // wall between (0,64) and (50,64)
            }
        }
        let tic = Tic80Screen::state_only(&mut state);
        let m = Mob::new(MobKind::Imp, 0.0, 64.0);
        assert!(!m.sees_point(&tic, 50.0, 64.0));
    }

    #[test]
    fn handle_mob_collisions_pushes_apart_overlapping_mobs() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut mobs = [
            Mob::new(MobKind::Imp, 100.0, 100.0),
            Mob::new(MobKind::Imp, 101.0, 100.0), // overlapping (4x4 boxes)
        ];
        let before = mobs[0].x;
        handle_mob_collisions(&mut mobs, 0, &tic, 0);
        assert_ne!(mobs[0].x, before, "overlapping mob should be pushed");
    }

    #[test]
    fn handle_mob_collisions_skips_dead_or_noncolliding() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut mobs = [
            Mob::new(MobKind::Imp, 100.0, 100.0),
            Mob::new(MobKind::Imp, 100.0, 100.0),
        ];
        mobs[1].health = 0;
        let before = mobs[0].x;
        handle_mob_collisions(&mut mobs, 0, &tic, 0);
        assert_eq!(mobs[0].x, before, "a dead mob must not push others");
    }

    #[test]
    fn handle_player_mob_collisions_pushes_player_but_not_the_mob() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut player = Mob::new(MobKind::Player, 100.0, 100.0);
        let mobs = [Mob::new(MobKind::Checkpoint, 101.0, 100.0)]; // overlapping
        let player_before = player.x;
        let mob_before = mobs[0].x;
        handle_player_mob_collisions(&mut player, &mobs, &tic, 0);
        assert_ne!(
            player.x, player_before,
            "player should be pushed off an overlapping mob"
        );
        assert_eq!(
            mobs[0].x, mob_before,
            "the mob (a fixture — checkpoint/NPC/shop/...) must not visibly move"
        );
    }

    #[test]
    fn handle_player_mob_collisions_skips_dead_or_noncolliding() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut player = Mob::new(MobKind::Player, 100.0, 100.0);

        // Dead mob: no push.
        let mut dead = [Mob::new(MobKind::Checkpoint, 100.0, 100.0)];
        dead[0].health = 0;
        let before = player.x;
        handle_player_mob_collisions(&mut player, &dead, &tic, 0);
        assert_eq!(player.x, before, "a dead mob must not push the player");

        // Non-colliding mob (e.g. a tree): no push.
        let mut noncolliding = [Mob::new(MobKind::Tree, 100.0, 100.0)];
        noncolliding[0].collide = false;
        let before = player.x;
        handle_player_mob_collisions(&mut player, &noncolliding, &tic, 0);
        assert_eq!(
            player.x, before,
            "a non-colliding mob must not push the player"
        );
    }

    #[test]
    fn handle_player_mob_collisions_no_op_when_player_dead() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 10, 10, 15, 15);
        let tic = Tic80Screen::state_only(&mut state);
        let mut player = Mob::new(MobKind::Player, 100.0, 100.0);
        player.health = 0;
        let mobs = [Mob::new(MobKind::Checkpoint, 101.0, 100.0)];
        let mob_before = mobs[0].x;
        handle_player_mob_collisions(&mut player, &mobs, &tic, 0);
        assert_eq!(
            mobs[0].x, mob_before,
            "a dead player must not push mobs either"
        );
    }
}
