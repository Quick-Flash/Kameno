/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Generic gameobject engine — port of `engine/gameobjects.lua`,
//! `engine/physics.lua`, `engine/collision.lua`, and `engine/animation.lua`.
//!
//! The source's `new_gameobject` lets any per-instance Lua closure
//! override `update`/`draw`/collision callbacks; Rust has no equivalent
//! without heap allocation (not available in this `no_std` build), so —
//! matching this crate's own established precedent for the same problem
//! (`blood_moon::entities`, `just_one_boss::entity`) — this uses a single
//! `Entity` struct with an [`EntityKind`] tag, dispatched by later phases'
//! own `match`es rather than stored closures. [`EntityKind`] only has a
//! `Deco` variant for now (a gameobject with no custom behavior, matching
//! `maps.lua`'s plain decorative tiles) — later phases add real kinds
//! (player, bosses, projectiles, ...) as they're built, not speculatively
//! now.
//!
//! Collision reactions (`col_on_collision`/`_enter`/`_exit` in the
//! source) are likewise not stored as callbacks: [`update_colliders`]
//! returns a fixed-capacity list of [`CollisionEvent`]s for the caller to
//! `match` on `entity.kind` and react to, once those kinds exist.

use crate::pico8::Pico8;
use crate::pico8::math::{p8_cos, p8_flr_i, p8_sin, sign};
use core::mem::MaybeUninit;
use supren_no_panic::no_panic;

/// The source's own pool sizes (`create_enemy_attack_pools`: 20
/// explosions + 20 warnings + 30 projectiles + 10 swords + 10 arena
/// lasers × 9 sub-entities each = 90) give 170 attack-pool slots; plus
/// player, slash obj, boss, body block, sword spawners (4), boss finish
/// line, and a handful of decorations/checkpoints/NPCs adds ~30 more —
/// ~200 entities in the busiest room. The source also held 50 trail
/// objects in its pool, but this port moves those to a separate
/// `TrailPool`, so they don't count here. 240 slots (20% headroom over
/// 200) keeps `EntityPool` at ~15 KB (Entity = ~64 bytes after removing
/// `PlayerData` from `EntityKind`; previously 116 B = 28 KB),
/// fitting comfortably within the PICO-8's 64 KB budget.
pub const MAX_ENTITIES: usize = 240;
pub type EntityIdx = u16;

/// Collision layers this game actually uses (`add_circle_collider`'s
/// second argument across `player.lua`/`bosses.lua`) — centralized here
/// since they're cross-cutting, not owned by any one module.
pub mod layer {
    /// Player's own collider (`create_player`: `add_circle_collider(plr, 3, 1, {4,5})`).
    pub const PLAYER: u8 = 1;
    /// The player's slash hitbox (`create_slash_obj`: `add_circle_collider(slash_obj, 10, 2, "")`).
    pub const SLASH: u8 = 2;
    /// A boss's own collider (`create_boss`: `add_circle_collider(boss, ..., 3, {2})`).
    pub const BOSS: u8 = 3;
    /// Enemy attacks that hurt the player on contact (projectiles,
    /// explosions, sword/laser hitboxes — `player.lua`'s
    /// `plr_collision_enter` reacts to this layer).
    pub const ENEMY_ATTACK: u8 = 4;
    /// A boss's body-block collider, keeping the player from standing
    /// inside it (`create_enemy_bodyblock`; `player.lua`'s continuous
    /// `plr_collision` reacts to this layer).
    pub const BODY_BLOCK: u8 = 5;
}

/// `engine/mathutils.lua`'s `clamp_vec_to_length`: normalizes `(x, y)`
/// then scales to `target_length`. Returns `(0, 0)` for a zero vector
/// (the source would divide by zero / produce NaN here — never actually
/// hit by any real call site, since every caller passes a direction that
/// came from at least one nonzero component).
#[no_panic]
pub fn clamp_vec_to_length(x: f32, y: f32, target_length: f32) -> (f32, f32) {
    let magnitude = supren_math::sqrt(x * x + y * y);
    if magnitude == 0.0 {
        return (0.0, 0.0);
    }
    (x / magnitude * target_length, y / magnitude * target_length)
}

/// `engine/input.lua`'s pressed/held/released edge detection over a
/// button bitmask (bit `n` = button `n`, 0=left,1=right,2=up,3=down,
/// 4=❎(`raw.a`),5=🅾️(`raw.b`) — matches this crate's other PICO-8 ports'
/// own `controls_to_bits` convention).
#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    pub held: u8,
    pub prev: u8,
}

impl Buttons {
    #[inline]
    #[no_panic]
    pub fn is_held(&self, b: u8) -> bool {
        self.held & (1 << b) != 0
    }

    /// `get_btn_pressed`: held now, not held last frame.
    #[inline]
    #[no_panic]
    pub fn pressed(&self, b: u8) -> bool {
        self.is_held(b) && self.prev & (1 << b) == 0
    }

    /// `get_btn_released`: not held now, held last frame.
    #[inline]
    #[no_panic]
    pub fn released(&self, b: u8) -> bool {
        !self.is_held(b) && self.prev & (1 << b) != 0
    }
}

// ── Draw ─────────────────────────────────────────────────────────────

/// `new_gameobject`'s `big` parameter — which of the three sprite-draw
/// branches its default `draw()` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DrawMode {
    /// Plain 8×8 sprite (`gm.big == nil`, `spr(gm.spr,-4,-4,1,1,...)`).
    /// A `spr` of `-1` draws nothing, matching the source's `gm.spr ~= -1` guard.
    #[default]
    Normal,
    /// 16×16 sprite (`gm.big == 1`, `spr(gm.spr,-8,-8,2,2,...)`).
    Big16,
    /// 8×8 source sprite stretched to 16×16 (`gm.big == 2`,
    /// `sspr((spr%16)*8, flr(spr/16)*8, 8,8, -8,-8, 16,16, ...)`).
    Big8Scaled2x,
}

/// Draws one entity at its own world position, offset by camera shake —
/// `new_gameobject`'s default `draw()`, minus its own camera-juggling
/// (`camera(-gm.x+shake,...)` then restore): computed directly as screen
/// coordinates instead, same visual result. `game_time` mirrors the source's
/// global `game_time` counter and is needed for the animated Sword and
/// ArenaLaser shapes.
#[no_panic]
pub fn draw_entity(
    screen: &mut impl Pico8,
    e: &Entity,
    cam_shake_x: f32,
    cam_shake_y: f32,
    game_time: f32,
) {
    if !e.active {
        return;
    }
    let sx = p8_flr_i(e.x - cam_shake_x);
    let sy = p8_flr_i(e.y - cam_shake_y);
    if matches!(
        e.kind,
        EntityKind::Deco
            | EntityKind::Player
            | EntityKind::SlashObj(_)
            | EntityKind::Checkpoint
            | EntityKind::BodyBlock { .. }
            | EntityKind::Npc { .. }
            | EntityKind::Boss(_)
            | EntityKind::FakeBoss { .. }
    ) {
        let sprite_half_height = match e.draw_mode {
            DrawMode::Big16 | DrawMode::Big8Scaled2x => 8,
            DrawMode::Normal => 4,
        };
        let (visible_y0, visible_y1) = screen.visible_y_range();
        if sy + sprite_half_height <= visible_y0 || sy - sprite_half_height >= visible_y1 {
            return;
        }
    }
    match e.draw_mode {
        DrawMode::Big16 => screen.spr(e.spr, sx - 8, sy - 8, 2, 2, e.flip, e.flipy),
        DrawMode::Big8Scaled2x => {
            // Ape/wizard use spr=-1 while underground/hidden. Source
            // treats that state as invisible; never feed negative sheet
            // coordinates into sspr (renderer would sample black).
            if e.spr >= 0 {
                screen.sspr(
                    (e.spr % 16) * 8,
                    (e.spr / 16) * 8,
                    8,
                    8,
                    sx - 8,
                    sy - 8,
                    16,
                    16,
                    e.flip,
                    e.flipy,
                );
            }
        }
        DrawMode::Normal => {
            if e.spr != -1 {
                screen.spr(e.spr, sx - 4, sy - 4, 1, 1, e.flip, e.flipy);
            }
        }
    }
    // Kind-specific shape drawing — entities whose source `draw()` overrides
    // the default sprite path with direct geometry calls (circ, circfill,
    // line, rectfill). All coordinates are in screen space (cam already
    // folded into sx/sy, or -10..138 span values that are screen-relative).
    match &e.kind {
        EntityKind::CircleWarning { r, .. } => {
            // `circ(warning.x, warning.y, warning.r, 8)` — orange ring.
            screen.circ(sx, sy, (*r).max(0.0) as i32, 8);
        }
        EntityKind::Explosion => {
            // `circfill(explosion.x, explosion.y, explosion.r, 8)`.
            // The source sets col_radius == r at spawn, so collider.radius == r.
            let r = e.collider.map_or(0.0, |c| c.radius) as i32;
            screen.circfill(sx, sy, r, 8);
        }
        EntityKind::Projectile(pd) => {
            // `circfill(projectile.x, projectile.y, projectile.r, plr?11:8)`.
            let r = e.collider.map_or(0.0, |c| c.radius) as i32;
            let col = if pd.is_player_owned { 11 } else { 8 };
            screen.circfill(sx, sy, r, col);
        }
        EntityKind::BossFinishLine => {
            // `for k=0,1: line(x-32,y-16+k,x+32,y+16+k,11)` — two diagonal
            // lines forming an X telegraph at a boss death/phase point.
            for k in 0..2i32 {
                screen.line(sx - 32, sy - 16 + k, sx + 32, sy + 16 + k, 11);
            }
        }
        EntityKind::Sword(sd) => {
            // `for k=1,6: circfill(compute_pos(20-(k-3)*5), 4+sin(t/8)*2, 8)`.
            // Six filled circles along the sword's orbit arc.
            let r = (4.0 + p8_sin(game_time / 8.0) * 2.0) as i32;
            for k in 1..=6i32 {
                let radius = (20 - (k - 3) * 5) as f32; // 30,25,20,15,10,5
                let tx = p8_flr_i(sd.cx + p8_cos(sd.time) * radius - cam_shake_x);
                let ty = p8_flr_i(sd.cy + p8_sin(sd.time) * radius - cam_shake_y);
                screen.circfill(tx, ty, r, 8);
            }
        }
        EntityKind::ArenaLaser(_) => {
            // Source checks `hitboxes[1].vy ~= 0` to pick axis; in the port
            // the main laser entity itself has the same vy as its hitboxes
            // (set together in `shoot_arena_laser`), so checking `e.vy` gives
            // the identical result without needing a hitbox pool lookup.
            // `8+sin(game_time/5)*2` is the half-width, oscillating 6..10.
            let half = (8.0 + p8_sin(game_time / 5.0) * 2.0) as i32;
            if e.vy != 0.0 {
                // Horizontal band: laser travels in Y → beam spans full width.
                // Source: `rectfill(-10, gm.y-r, 138, gm.y+r, 8)` with camera
                // at (shake_x, shake_y) → screen rect (-10-sx, sy-r)..(138-sx, sy+r).
                // Shake on x is ≤2 px; use sy (already shake-corrected).
                screen.rectfill(-10, sy - half, 138, sy + half, 8);
            } else {
                // Vertical band: laser travels in X → beam spans full height.
                screen.rectfill(sx - half, -10, sx + half, 138, 8);
            }
        }
        _ => {}
    }
}

/// `animate(fake_boss)`: source animation uses default max_tic 3 and loops
/// `60,60,61,62,61,62,61,60,60,60,61,60,60,60`.
#[no_panic]
pub fn tick_fake_boss(e: &mut Entity) {
    let EntityKind::FakeBoss { frame, tic } = &mut e.kind else {
        return;
    };
    *tic += 1;
    if *tic > 3 {
        *tic = 0;
        *frame = (*frame + 1) % 14;
    }
    e.spr = [60, 60, 61, 62, 61, 62, 61, 60, 60, 60, 61, 60, 60, 60][*frame as usize % 14];
}

// ── Kind ─────────────────────────────────────────────────────────────

/// Per-kind tag — grows as later phases add real gameplay entities.
#[derive(Clone, Copy, Debug, Default)]
pub enum EntityKind {
    /// No custom behavior beyond the generic defaults above — matches
    /// `maps.lua`'s plain decorative tiles (`map_spr > 118`, no
    /// `map_map` entry: `local gm = new_gameobject(gx, gy, map_spr)`).
    #[default]
    Deco,
    /// `create_player` — see `player.rs`. `PlayerData` is held separately
    /// by `FissureBladeGame`, not embedded here, to reduce `Entity` size.
    Player,
    /// `create_slash_obj` — see `player.rs`.
    SlashObj(super::player::SlashObjData),
    /// `checkpoint(x, y)` — see `player.rs`. No extra data: the source's
    /// only per-instance state is its collision-enter closure, which
    /// captures nothing but `x, y` (already the entity's own position).
    Checkpoint,
    /// `create_enemy_bodyblock(enemy, size, offset_y)` — a passive
    /// collider tracking `parent`'s position (+ `offset_y`) every frame.
    /// Used both by decorative obstacle tiles (`maps.lua`'s `read_map`,
    /// `map_spr > 118`) and by real bosses (`bosses.lua`'s
    /// `create_boss`) — shared here since it's genuinely generic.
    BodyBlock { parent: EntityIdx, offset_y: f32 },
    /// `create_npc(x, y)` — see `npcs.rs`. `saw_text` matches the
    /// source's `gm.saw_text`: one-shot per room visit (the whole entity
    /// pool resets on room load, so this never needs to persist further).
    Npc { saw_text: bool },
    /// `create_boss` — see `bosses/mod.rs`.
    Boss(super::bosses::BossData),
    /// `create_circle_warning` — a growing-radius telegraph ring, purely
    /// visual (no collider in the source either).
    CircleWarning { r: f32, r_max: f32, rate: f32 },
    /// `create_circle_explosion` — draw radius doubles as `collider`'s
    /// radius (the source sets both `.r` and `.col_radius` to the same
    /// `r_max` at spawn time, so there's no need for a second field).
    Explosion,
    /// `create_projectile` — see `bosses/mod.rs`.
    Projectile(super::bosses::ProjectileData),
    /// `create_sword` — see `bosses/mod.rs`.
    Sword(super::bosses::SwordData),
    /// `create_arena_laser` — see `bosses/mod.rs`.
    ArenaLaser(super::bosses::ArenaLaserData),
    /// `boss_finish_obj` — a fading double-line X telegraph at a boss's
    /// death/phase-transition point; position is the entity's own `x, y`.
    BossFinishLine,
    /// `create_fake_boss` — animated finale cutscene stand-in.
    FakeBoss { frame: u8, tic: u8 },
}

// ── Collision ────────────────────────────────────────────────────────

/// `add_circle_collider`'s fields. `collide_mask` is a bitmask over
/// layers 0-15 (this game only uses layers 1-5) — the source's
/// `col_layers_to_collide` list, e.g. `{4,5}` becomes bits 4 and 5 set.
/// A `collide_mask` of 0 matches the source's `col_static = (#layers_to_collide==0)`:
/// this entity never *initiates* a scan (only gets scanned by others that
/// include its layer in their own mask).
#[derive(Clone, Copy, Debug)]
pub struct Collider {
    pub radius: f32,
    pub layer: u8,
    pub collide_mask: u16,
}

impl Collider {
    #[no_panic]
    pub const fn new(radius: f32, layer: u8) -> Self {
        Self {
            radius,
            layer,
            collide_mask: 0,
        }
    }

    /// Builder: add layers this collider actively scans for.
    #[no_panic]
    pub const fn colliding_with(mut self, layers: &[u8]) -> Self {
        let mut i = 0;
        while i < layers.len() {
            self.collide_mask |= 1 << layers[i];
            i += 1;
        }
        self
    }

    #[no_panic]
    fn is_static(&self) -> bool {
        self.collide_mask == 0
    }

    #[no_panic]
    fn wants_layer(&self, layer: u8) -> bool {
        self.collide_mask & (1 << layer) != 0
    }
}

#[no_panic]
fn circle_overlap(a: &Entity, b: &Entity) -> bool {
    let (ac, bc) = match (a.collider, b.collider) {
        (Some(ac), Some(bc)) => (ac, bc),
        _ => return false,
    };
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let r = ac.radius + bc.radius;
    dx * dx + dy * dy < r * r
}

/// One collision transition/continuation this frame — `update_colliders`'s
/// `col_on_collision`/`_enter`/`_exit` calls, as data instead of stored
/// closures. `tester` is the entity whose collider actively scanned for
/// `other` (i.e. `other.layer` is in `tester`'s `collide_mask`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollisionEvent {
    pub tester: EntityIdx,
    pub other: EntityIdx,
    pub kind: CollisionEventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionEventKind {
    /// Fires every frame two colliders overlap (`col_on_collision`).
    Overlapping,
    /// Fires once on the frame they start overlapping (`col_on_collision_enter`).
    Enter,
    /// Fires once on the frame they stop overlapping (`col_on_collision_exit`).
    Exit,
}

pub const MAX_COLLISION_EVENTS: usize = 64;
/// Up to this many *currently-overlapping* pairs are tracked across
/// frames to detect enter/exit transitions — a sparse list rather than
/// the source's dense `collision_map[gm.id][gm2.id]` table, since only a
/// handful of pairs are ever actually touching at once in this game
/// (same observable enter/exit behavior, smaller footprint than an
/// N×N matrix over `MAX_ENTITIES`).
pub const MAX_TRACKED_PAIRS: usize = 64;

#[derive(Default)]
pub struct CollisionState {
    /// Pairs that were overlapping as of the *previous* call to
    /// `update_colliders`, as `(tester, other)`.
    prev_pairs: heapless::Vec<(EntityIdx, EntityIdx), MAX_TRACKED_PAIRS>,
}

impl CollisionState {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            prev_pairs: heapless::Vec::new(),
        }
    }
}

/// `update_colliders`: every active, non-static collider scans every
/// other active collider whose layer is in its `collide_mask`, testing
/// circle-circle overlap. Returns this frame's events; `state` carries
/// enter/exit tracking across frames.
#[no_panic]
pub fn update_colliders(
    pool: &EntityPool,
    state: &mut CollisionState,
) -> heapless::Vec<CollisionEvent, MAX_COLLISION_EVENTS> {
    let mut events = heapless::Vec::new();
    let mut curr_pairs: heapless::Vec<(EntityIdx, EntityIdx), MAX_TRACKED_PAIRS> =
        heapless::Vec::new();

    for (tester_idx, tester) in pool.iter_active() {
        let Some(tester_col) = tester.collider else {
            continue;
        };
        if tester_col.is_static() {
            continue;
        }
        for (other_idx, other) in pool.iter_active() {
            if other_idx == tester_idx {
                continue;
            }
            let Some(other_col) = other.collider else {
                continue;
            };
            if !tester_col.wants_layer(other_col.layer) {
                continue;
            }
            let overlapping = circle_overlap(tester, other);
            let was_overlapping = state.prev_pairs.contains(&(tester_idx, other_idx));
            if overlapping {
                let _ = curr_pairs.push((tester_idx, other_idx));
                let _ = events.push(CollisionEvent {
                    tester: tester_idx,
                    other: other_idx,
                    kind: CollisionEventKind::Overlapping,
                });
                if !was_overlapping {
                    let _ = events.push(CollisionEvent {
                        tester: tester_idx,
                        other: other_idx,
                        kind: CollisionEventKind::Enter,
                    });
                }
            } else if was_overlapping {
                let _ = events.push(CollisionEvent {
                    tester: tester_idx,
                    other: other_idx,
                    kind: CollisionEventKind::Exit,
                });
            }
        }
    }

    state.prev_pairs = curr_pairs;
    events
}

// ── Physics ──────────────────────────────────────────────────────────

/// `engine/physics.lua`'s `map_collision(x, y, flag)`, always called with
/// only `(x, y)` in this source (`flag` is never passed at any call
/// site). Ported as: **bit 0 ("flag 1" in the module's own doc comment,
/// "solid for any reason") is the effective default flag** — i.e. the
/// same as if every call site explicitly passed `flag = 0`.
///
/// This is a judgment call, not a verified fact — worth recording in
/// full: `fget(tile, flag)` with `flag = nil` is genuinely ambiguous.
/// PICO-8's *documented* behavior is "omitted flag -> return the whole
/// bitfield" and `picolove` (an open-source PICO-8-API reimplementation)
/// literally checks `f ~= nil` in pure Lua, which can't distinguish "flag
/// omitted" from "flag forwarded as nil through a variable" (this
/// source's exact situation) — so under a literal reading, `fget(tile,
/// nil)` returns the full flag *byte*, and since Lua treats `0` as
/// truthy (only `nil`/`false` are falsy — confirmed empirically: `lua -e
/// 'if 0 then print(1) end'` prints), the collision check as written
/// would treat *every* tile, including flag-less floor, as "hit" and the
/// player could never move at all. That contradicts this being a real,
/// released, playable game. The likely resolution: PICO-8's actual C
/// `fget` distinguishes "argument slot present" (`lua_gettop`) from
/// "argument value is nil" — since `map_collision` always forwards
/// exactly two syntactic arguments to the real `fget(map_ind, flag)`
/// call regardless of whether the local `flag` holds a number or nil,
/// the argument slot *is* present, so PICO-8 likely takes the
/// boolean-flag branch and coerces the nil value to its default (`0`,
/// via the standard `luaL_optinteger`-style idiom) — i.e. behaves as
/// `fget(tile, 0)`. This is also the only reading consistent with: the
/// module's own doc comment ("flag 1 is solid", "flag 1+2 is water");
/// the actual extracted tile-flag data (5 sprites are flag-1-only, 6 are
/// flag-3 "solid water", 117 are flag-0 "walkable" — a real, intentional
/// solid/water/floor distinction, not decoration); and basic
/// playability. If this is ever wrong, it should show up immediately as
/// either "walks through walls" or "frozen, can't move at all" on real
/// hardware — revisit then.
///
/// `live_map` is the *current, mutable* tilemap — `world::World`'s own
/// copy of `data::TILEMAP_DATA` after `precompute_special_tiles` has
/// overwritten special-tile positions with their background fill (`the
/// same way `pre_read_map`'s `mset` calls do), not the static compiled
/// data directly. Row-major, `data::MAP_W` wide, out-of-bounds reads
/// return tile 0 (matching `mget`'s own bounds check).
pub type LiveMap = [u8; super::data::MAP_W * super::data::MAP_H];

#[no_panic]
fn live_mget(live_map: &LiveMap, x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x as usize >= super::data::MAP_W || y as usize >= super::data::MAP_H {
        return 0;
    }
    live_map[y as usize * super::data::MAP_W + x as usize]
}

#[no_panic]
pub fn map_collision(
    live_map: &LiveMap,
    room_tile_x: i32,
    room_tile_y: i32,
    x: f32,
    y: f32,
) -> (bool, u8) {
    let tx = room_tile_x + p8_flr_i(x / 8.0);
    let ty = room_tile_y + p8_flr_i(y / 8.0);
    let tile = live_mget(live_map, tx, ty);
    (super::data::fget_bit(tile, 0), super::data::fget_raw(tile))
}

/// `engine/physics.lua`'s `update_physics(gm)`. `room_tile_x`/`room_tile_y`
/// is the current room's origin in absolute map tiles (`maps.lua`'s
/// global `map_x, map_y`).
#[no_panic]
pub fn update_physics(live_map: &LiveMap, room_tile_x: i32, room_tile_y: i32, e: &mut Entity) {
    if !e.collide_with_map {
        e.x += e.vx;
        e.y += e.vy;
        return;
    }
    let Some(collider) = e.collider else {
        debug_assert!(false, "collide_with_map entity must have a collider");
        return;
    };
    let radius = collider.radius;

    let mut remainder_x = e.vx;
    let mut remainder_y = e.vy;
    let mut dx = sign(remainder_x);
    let mut dy = sign(remainder_y);
    let size = radius + 1.0;

    while remainder_x != 0.0 {
        let (hit_top_side, top_side_flag) =
            map_collision(live_map, room_tile_x, room_tile_y, e.x + size * dx, e.y);
        let (hit_bottom_side, bottom_side_flag) = map_collision(
            live_map,
            room_tile_x,
            room_tile_y,
            e.x + size * dx,
            e.y + size - 1.0,
        );
        let water_pass_through =
            (top_side_flag == 3 || bottom_side_flag == 3) && (e.can_enter_water || e.in_water);
        if (hit_top_side || hit_bottom_side) && !water_pass_through {
            // `remainder_x = 0` in the source is dead by construction —
            // `break` exits before the loop guard re-checks it.
            break;
        }
        if remainder_x.abs() < 1.0 {
            dx = remainder_x;
        }
        e.x += dx;
        remainder_x -= dx;
    }

    let y_size = if dy < 0.0 { size - 2.0 } else { size + 2.0 };
    while remainder_y != 0.0 {
        // `engine/physics.lua`'s own y-axis check probes the *exact same*
        // point twice (`gm.x, gm.y + y_size*dy` for both "hit_left_vert"
        // and "hit_right_vert") — almost certainly a copy-paste bug (the
        // x-axis check above genuinely probes two different points,
        // `gm.y` and `gm.y + size - 1`), but ported verbatim per the 1:1
        // requirement. Net effect: the y-axis check only ever tests one
        // point, not two, unlike the x-axis check. Do not "fix" without
        // being asked — see this project's own established practice of
        // preserving confirmed source quirks rather than silently
        // correcting them.
        let (hit_left_vert, left_vert_flag) =
            map_collision(live_map, room_tile_x, room_tile_y, e.x, e.y + y_size * dy);
        let (hit_right_vert, right_vert_flag) =
            map_collision(live_map, room_tile_x, room_tile_y, e.x, e.y + y_size * dy);
        let water_pass_through =
            (left_vert_flag == 3 || right_vert_flag == 3) && (e.can_enter_water || e.in_water);
        if (hit_left_vert || hit_right_vert) && !water_pass_through {
            // Same dead-store note as the x-axis loop above.
            break;
        }
        if remainder_y.abs() < 1.0 {
            dy = remainder_y;
        }
        e.y += dy;
        remainder_y -= dy;
    }
}

// ── Animation ────────────────────────────────────────────────────────

/// `engine/animation.lua`'s `animate(gm)`, generalized: `frames` is the
/// current state's frame-index list (1-indexed in the source; this takes
/// 0-indexed `curr_frame`/`curr_tic` and returns the sprite for this
/// tick). `max_tic` is the state's speed (ticks per frame). Returns
/// `(sprite, just_completed)` — `just_completed` is true exactly once,
/// the tick the sequence would loop or hand off to a "next" animation
/// (`add_animation`'s optional `next_anim` parameter); the caller decides
/// what that means (wrap in place, or switch to a different state) since
/// PICO-8 keys animations by name/string and this project uses per-kind
/// enums instead (see this module's own doc comment).
#[no_panic]
pub fn animate_tick(
    frames: &[i32],
    max_tic: u8,
    curr_frame: &mut u8,
    curr_tic: &mut u8,
) -> (i32, bool) {
    *curr_tic += 1;
    let mut just_completed = false;
    if *curr_tic > max_tic {
        *curr_tic = 0;
        *curr_frame += 1;
        if *curr_frame as usize > frames.len() {
            just_completed = true;
            *curr_frame = 1;
        }
    }
    let idx = (*curr_frame as usize)
        .saturating_sub(1)
        .min(frames.len().saturating_sub(1));
    (frames.get(idx).copied().unwrap_or_default(), just_completed)
}

// ── Entity ───────────────────────────────────────────────────────────

/// `new_gameobject`'s shared fields.
#[derive(Clone, Copy, Debug)]
pub struct Entity {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub spr: i32,
    pub active: bool,
    pub flip: bool,
    pub flipy: bool,
    pub draw_mode: DrawMode,
    /// `gm.lt` — `None` matches Lua's `lt = nil` (infinite lifetime).
    pub lt: Option<i32>,
    pub collider: Option<Collider>,
    /// `add_rigidbody`'s `collide_with_map` (defaults `false`; only the
    /// player ever sets this `true`).
    pub collide_with_map: bool,
    /// Player-only fields per the source (`plr.can_enter_water`/`in_water`)
    /// — kept on every entity rather than gated by kind, matching the
    /// literal Lua field presence (`physics.lua` reads them unconditionally
    /// off whatever `gm` it's given; only `player.lua` ever sets them to
    /// anything but their default-false).
    pub can_enter_water: bool,
    pub in_water: bool,
    pub kind: EntityKind,
}

impl Entity {
    /// `new_gameobject(x, y, sp)` — no `big`/`lt`.
    #[no_panic]
    pub const fn new(x: f32, y: f32, spr: i32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            spr,
            active: true,
            flip: false,
            flipy: false,
            draw_mode: DrawMode::Normal,
            lt: None,
            collider: None,
            collide_with_map: false,
            can_enter_water: false,
            in_water: false,
            kind: EntityKind::Deco,
        }
    }

    #[no_panic]
    pub const fn with_draw_mode(mut self, mode: DrawMode) -> Self {
        self.draw_mode = mode;
        self
    }

    #[no_panic]
    pub const fn with_lt(mut self, lt: i32) -> Self {
        self.lt = Some(lt);
        self
    }

    #[no_panic]
    pub const fn with_collider(mut self, collider: Collider) -> Self {
        self.collider = Some(collider);
        self
    }
}

pub struct EntityPool {
    /// Invariant: `slots[..len]` are initialized and `len <= MAX_ENTITIES`.
    /// `spawn` is the only writer of `len` besides `reset`, and it appends.
    slots: [MaybeUninit<Entity>; MAX_ENTITIES],
    len: usize,
}

impl EntityPool {
    /// Initializes a pool in place without building it on the stack.
    ///
    /// # Safety
    /// `destination` must be valid for writes and properly aligned.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        // Only `len` needs writing: the slots are uninitialized until `spawn`.
        unsafe { core::ptr::addr_of_mut!((*destination).len).write(0) };
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            slots: [const { MaybeUninit::uninit() }; MAX_ENTITIES],
            len: 0,
        }
    }

    /// The spawned entities, in spawn order.
    #[inline(always)]
    #[no_panic]
    fn live(&self) -> &[Entity] {
        // SAFETY: `slots[..len]` are initialized and `len <= MAX_ENTITIES`
        // (the struct invariant), and `MaybeUninit<Entity>` has `Entity`'s layout.
        unsafe { core::slice::from_raw_parts(self.slots.as_ptr().cast::<Entity>(), self.len) }
    }

    #[inline(always)]
    #[no_panic]
    fn live_mut(&mut self) -> &mut [Entity] {
        // SAFETY: as in `live`.
        unsafe {
            core::slice::from_raw_parts_mut(self.slots.as_mut_ptr().cast::<Entity>(), self.len)
        }
    }

    /// `main.lua`'s `reset()`: `all_game_objects, num_game_objects = {}, 0`.
    #[no_panic]
    pub fn reset(&mut self) {
        self.len = 0;
    }

    /// `new_gameobject`: appends and returns the new entity's index, or
    /// `None` if the pool is full (the source's Lua table grows
    /// unbounded; this is the bounded-embedded-target equivalent).
    #[no_panic]
    pub fn spawn(&mut self, entity: Entity) -> Option<EntityIdx> {
        let slot = self.slots.get_mut(self.len)?;
        slot.write(entity);
        let idx = self.len as EntityIdx;
        self.len += 1;
        Some(idx)
    }

    /// The index the *next* `spawn` call would return — used to record
    /// a contiguous pool's start index right before populating it.
    #[no_panic]
    pub fn next_index(&self) -> EntityIdx {
        self.len as EntityIdx
    }

    #[no_panic]
    pub fn get(&self, idx: EntityIdx) -> Option<&Entity> {
        self.live().get(idx as usize)
    }

    #[no_panic]
    pub fn get_mut(&mut self, idx: EntityIdx) -> Option<&mut Entity> {
        self.live_mut().get_mut(idx as usize)
    }

    /// `update_all_gameobjects`'s `update_lt` half: decrements `lt`,
    /// deactivating on underflow past zero (`gm.lt < 0`).
    #[no_panic]
    pub fn tick_lifetimes(&mut self) {
        for slot in self.live_mut() {
            if slot.active
                && let Some(lt) = slot.lt.as_mut()
            {
                *lt -= 1;
                if *lt < 0 {
                    slot.active = false;
                }
            }
        }
    }

    #[no_panic]
    pub fn iter_active(&self) -> impl Iterator<Item = (EntityIdx, &Entity)> {
        self.live()
            .iter()
            .enumerate()
            .filter(|(_, e)| e.active)
            .map(|(i, e)| (i as EntityIdx, e))
    }

    /// `draw_all_gameobjects`.
    #[no_panic]
    pub fn draw_all(
        &self,
        screen: &mut impl Pico8,
        cam_shake_x: f32,
        cam_shake_y: f32,
        game_time: f32,
    ) {
        for (_, e) in self.iter_active() {
            if !matches!(e.kind, EntityKind::SlashObj(_)) {
                draw_entity(screen, e, cam_shake_x, cam_shake_y, game_time);
            }
        }
    }

    /// Source `plr:post_create()` appends slash object after room objects,
    /// so render active slash objects after normal entity pass.
    #[no_panic]
    pub fn draw_slashes(
        &self,
        screen: &mut impl Pico8,
        cam_shake_x: f32,
        cam_shake_y: f32,
        game_time: f32,
    ) {
        for (_, e) in self.iter_active() {
            if matches!(e.kind, EntityKind::SlashObj(_)) {
                draw_entity(screen, e, cam_shake_x, cam_shake_y, game_time);
            }
        }
    }
}

impl Default for EntityPool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `create_enemy_bodyblock(enemy, size, offset_y)`.
#[no_panic]
pub fn create_enemy_bodyblock(
    pool: &mut EntityPool,
    parent: EntityIdx,
    size: f32,
    offset_y: f32,
) -> Option<EntityIdx> {
    let mut e = Entity::new(0.0, 0.0, -1);
    e.collider = Some(Collider::new(size, layer::BODY_BLOCK));
    e.kind = EntityKind::BodyBlock { parent, offset_y };
    pool.spawn(e)
}

/// `block:update()`: `block.x, block.y = enemy.x, enemy.y + offset_y`.
/// Call once per frame for every active body-block entity.
#[no_panic]
pub fn update_body_block(pool: &mut EntityPool, block_idx: EntityIdx) {
    let Some(block) = pool.get(block_idx) else {
        return;
    };
    let EntityKind::BodyBlock { parent, offset_y } = block.kind else {
        return;
    };
    let Some(parent_e) = pool.get(parent) else {
        return;
    };
    let (px, py) = (parent_e.x, parent_e.y);
    if let Some(block) = pool.get_mut(block_idx) {
        block.x = px;
        block.y = py + offset_y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_and_get() {
        let mut pool = EntityPool::new();
        let idx = pool.spawn(Entity::new(10.0, 20.0, 5)).unwrap();
        assert_eq!(idx, 0);
        let e = pool.get(idx).unwrap();
        assert_eq!(e.x, 10.0);
        assert_eq!(e.spr, 5);
        assert!(e.active);
    }

    #[test]
    fn pool_full_returns_none() {
        let mut pool = EntityPool::new();
        for _ in 0..MAX_ENTITIES {
            assert!(pool.spawn(Entity::new(0.0, 0.0, 0)).is_some());
        }
        assert!(pool.spawn(Entity::new(0.0, 0.0, 0)).is_none());
    }

    #[test]
    fn reset_clears_pool() {
        let mut pool = EntityPool::new();
        pool.spawn(Entity::new(1.0, 1.0, 1)).unwrap();
        pool.reset();
        assert_eq!(pool.iter_active().count(), 0);
    }

    #[test]
    fn lifetime_deactivates_at_zero_crossing() {
        let mut pool = EntityPool::new();
        let idx = pool.spawn(Entity::new(0.0, 0.0, 0).with_lt(1)).unwrap();
        pool.tick_lifetimes(); // lt: 1 -> 0, still active
        assert!(pool.get(idx).unwrap().active);
        pool.tick_lifetimes(); // lt: 0 -> -1, deactivates
        assert!(!pool.get(idx).unwrap().active);
    }

    #[test]
    fn infinite_lifetime_never_deactivates() {
        let mut pool = EntityPool::new();
        let idx = pool.spawn(Entity::new(0.0, 0.0, 0)).unwrap();
        for _ in 0..1000 {
            pool.tick_lifetimes();
        }
        assert!(pool.get(idx).unwrap().active);
    }

    #[test]
    fn iter_active_skips_inactive() {
        let mut pool = EntityPool::new();
        let a = pool.spawn(Entity::new(0.0, 0.0, 0)).unwrap();
        let _b = pool.spawn(Entity::new(0.0, 0.0, 0)).unwrap();
        pool.get_mut(a).unwrap().active = false;
        assert_eq!(pool.iter_active().count(), 1);
    }

    #[test]
    fn non_map_colliding_entity_moves_freely() {
        let mut e = Entity::new(64.0, 64.0, 0);
        e.vx = 3.0;
        e.vy = -2.0;
        let live_map: LiveMap =
            [0; crate::fissure_blade::data::MAP_W * crate::fissure_blade::data::MAP_H];
        update_physics(&live_map, 0, 0, &mut e);
        assert_eq!((e.x, e.y), (67.0, 62.0));
    }

    #[test]
    fn colliders_in_different_layers_never_overlap_event() {
        let mut pool = EntityPool::new();
        let mut a = Entity::new(10.0, 10.0, 0);
        a.collider = Some(Collider::new(5.0, 1).colliding_with(&[2]));
        let mut b = Entity::new(10.0, 10.0, 0);
        b.collider = Some(Collider::new(5.0, 3)); // layer 3, not in a's mask
        pool.spawn(a).unwrap();
        pool.spawn(b).unwrap();
        let mut state = CollisionState::new();
        let events = update_colliders(&pool, &mut state);
        assert!(events.is_empty());
    }

    #[test]
    fn overlapping_colliders_fire_enter_then_overlapping_then_exit() {
        let mut pool = EntityPool::new();
        let mut a = Entity::new(0.0, 0.0, 0);
        a.collider = Some(Collider::new(5.0, 1).colliding_with(&[2]));
        let mut b = Entity::new(3.0, 0.0, 0);
        b.collider = Some(Collider::new(5.0, 2));
        let a_idx = pool.spawn(a).unwrap();
        let b_idx = pool.spawn(b).unwrap();

        let mut state = CollisionState::new();
        let events = update_colliders(&pool, &mut state);
        assert!(events.contains(&CollisionEvent {
            tester: a_idx,
            other: b_idx,
            kind: CollisionEventKind::Enter
        }));
        assert!(events.contains(&CollisionEvent {
            tester: a_idx,
            other: b_idx,
            kind: CollisionEventKind::Overlapping
        }));

        // Still overlapping next frame: only `Overlapping`, no repeat `Enter`.
        let events2 = update_colliders(&pool, &mut state);
        assert!(!events2.contains(&CollisionEvent {
            tester: a_idx,
            other: b_idx,
            kind: CollisionEventKind::Enter
        }));
        assert!(events2.contains(&CollisionEvent {
            tester: a_idx,
            other: b_idx,
            kind: CollisionEventKind::Overlapping
        }));

        // Move apart: `Exit` fires once.
        pool.get_mut(b_idx).unwrap().x = 100.0;
        let events3 = update_colliders(&pool, &mut state);
        assert!(events3.contains(&CollisionEvent {
            tester: a_idx,
            other: b_idx,
            kind: CollisionEventKind::Exit
        }));
    }

    #[test]
    fn static_collider_never_initiates_a_scan() {
        let mut pool = EntityPool::new();
        let mut a = Entity::new(0.0, 0.0, 0);
        a.collider = Some(Collider::new(5.0, 1)); // no colliding_with -> static
        let mut b = Entity::new(0.0, 0.0, 0);
        b.collider = Some(Collider::new(5.0, 1).colliding_with(&[1]));
        pool.spawn(a).unwrap();
        let b_idx = pool.spawn(b).unwrap();
        let mut state = CollisionState::new();
        let events = update_colliders(&pool, &mut state);
        // Only b (non-static) initiates; a never does, even though a is first.
        for ev in &events {
            assert_eq!(ev.tester, b_idx);
        }
    }

    #[test]
    fn animate_tick_advances_and_wraps() {
        let frames = [10, 11, 12];
        let mut curr_frame = 1u8;
        let mut curr_tic = 0u8;
        // max_tic = 0 -> advances every tick.
        let (spr, done) = animate_tick(&frames, 0, &mut curr_frame, &mut curr_tic);
        assert_eq!(spr, 11);
        assert!(!done);
        let (spr, done) = animate_tick(&frames, 0, &mut curr_frame, &mut curr_tic);
        assert_eq!(spr, 12);
        assert!(!done);
        let (spr, done) = animate_tick(&frames, 0, &mut curr_frame, &mut curr_tic);
        assert!(done, "must report completion the tick it would loop");
        assert_eq!(spr, 10, "wraps back to frame 1");
    }

    #[test]
    fn animate_tick_respects_speed() {
        let frames = [10, 11];
        let mut curr_frame = 1u8;
        let mut curr_tic = 0u8;
        // max_tic = 2 -> only advances every 3rd tick.
        let (spr, _) = animate_tick(&frames, 2, &mut curr_frame, &mut curr_tic);
        assert_eq!(spr, 10);
        let (spr, _) = animate_tick(&frames, 2, &mut curr_frame, &mut curr_tic);
        assert_eq!(spr, 10);
        let (spr, _) = animate_tick(&frames, 2, &mut curr_frame, &mut curr_tic);
        assert_eq!(spr, 11);
    }

    #[test]
    fn body_block_tracks_parent_position_plus_offset() {
        let mut pool = EntityPool::new();
        let parent = pool.spawn(Entity::new(10.0, 20.0, 0)).unwrap();
        let block = create_enemy_bodyblock(&mut pool, parent, 6.0, -2.0).unwrap();
        update_body_block(&mut pool, block);
        let b = pool.get(block).unwrap();
        assert_eq!((b.x, b.y), (10.0, 18.0));

        pool.get_mut(parent).unwrap().x = 50.0;
        pool.get_mut(parent).unwrap().y = 60.0;
        update_body_block(&mut pool, block);
        let b = pool.get(block).unwrap();
        assert_eq!((b.x, b.y), (50.0, 58.0));
    }
}

#[cfg(test)]
mod size_probe {
    /// Regression guard for `MAX_ENTITIES`'s own sizing rationale (see
    /// its doc comment): keeps the whole pool comfortably under ~100 KB
    /// even as later phases add more `EntityKind` variants. Not a hard
    /// technical limit — just a tripwire to notice if some future
    /// variant balloons `Entity` unexpectedly.
    #[test]
    fn entity_pool_stays_within_budget() {
        let entity_size = core::mem::size_of::<super::Entity>();
        let pool_total = entity_size * super::MAX_ENTITIES;
        assert!(
            pool_total < 100_000,
            "entity pool grew to {pool_total} bytes ({entity_size} bytes/entity x {}) -- \
             re-check MAX_ENTITIES's sizing rationale",
            super::MAX_ENTITIES
        );
    }
}
