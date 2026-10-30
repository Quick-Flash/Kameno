/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Room/world system — port of `maps.lua`.
//!
//! The 128×64 world is a single static tilemap split into 16×16-tile
//! rooms; the current room is identified by its origin (`map_x, map_y`
//! in the source, always a multiple of 16). `precompute_special_tiles`
//! (`pre_read_map`) runs once at game start: it scans the *whole* map,
//! remembers which tiles hold triggers/decorations, and overwrites those
//! cells in the *live* map with a plain background-fill tile (so a
//! room's normal tile-collision/rendering never sees the raw trigger
//! sprite). `load_room` (`read_map`) then runs on every room load,
//! consulting that cache — not the live map — to decide what to spawn.
//!
//! **Read before touching the read_map-equivalent logic below**: the
//! source's own `read_map` has what looks like a real bug —
//! `elseif map_spr > 118 or is_top_layer then` references the
//! `is_top_layer` *function itself* (no parens, no argument), which is
//! always truthy in Lua (functions are never `nil`/`false`), unlike
//! `pre_read_map`'s own `is_top_layer(map_spr)` two lines earlier, which
//! *is* called correctly. The practical effect: this `elseif` fires for
//! literally every one of a room's 256 tiles that isn't a `map_map`
//! trigger, regardless of content, spawning an inert placeholder
//! gameobject (`spr = -1` when nothing was cached there → invisible, no
//! collider, no `update` — matches `new_gameobject`'s own "draw nothing
//! for spr == -1" rule) for ~250 tiles per room load. In the source this
//! is harmless — PICO-8/Lua tables grow unboundedly, so it's silent
//! memory bloat with zero visible or gameplay effect. This port uses a
//! **fixed 256-slot** entity pool (`entity::MAX_ENTITIES`); faithfully
//! reproducing the bug would exhaust the *entire* pool on the very first
//! room load, leaving no room for the player, let alone bosses. Ported
//! as the evidently-intended, *called* form (`is_top_layer(map_spr)`,
//! matching `pre_read_map`'s own correct usage and exactly the same
//! condition `precompute_special_tiles` already used to decide what to
//! cache in the first place) — the only tiles this drops relative to a
//! literal reading are ones that were never cached (ordinary floor,
//! `get_from_cache` returns `-1`), which spawned 100% inert, invisible,
//! non-colliding placeholders either way. Zero visible difference, and
//! the only choice that's actually playable on bounded memory — a
//! deliberate, disclosed exception to strict 1:1 fidelity.

use super::data;
use super::entity::{self, Entity, EntityIdx, EntityPool, LiveMap};
use super::player;
use supren_no_panic::no_panic;

/// `maps.lua`'s `map_map` dict keys — trigger tiles whose spawner isn't
/// built yet (bosses/NPCs/cutscenes land in later phases). Checkpoints
/// are handled directly here since `player::spawn_checkpoint` already
/// exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    ApeBoss,
    WizardBoss,
    SwordBossPhase1,
    FinalBossTransition,
    SwordBossPhase2,
    EndingCutscene,
}

/// A deferred `map_map` trigger encountered while loading a room —
/// consumed by whichever future phase implements that trigger's spawner
/// (bosses: Phase 6-9; cutscenes: Phase 9). Checkpoints and NPCs are
/// handled directly (Phases 3 and 5 already built their spawners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTriggerEvent {
    pub kind: TriggerKind,
    pub x: f32,
    pub y: f32,
}

#[no_panic]
fn trigger_kind(tile: u8) -> Option<TriggerKind> {
    Some(match tile {
        data::TILE_APE_BOSS => TriggerKind::ApeBoss,
        data::TILE_WIZARD_BOSS => TriggerKind::WizardBoss,
        data::TILE_SWORD_BOSS_PHASE1 => TriggerKind::SwordBossPhase1,
        data::TILE_FINAL_BOSS_TRANSITION => TriggerKind::FinalBossTransition,
        data::TILE_SWORD_BOSS_PHASE2 => TriggerKind::SwordBossPhase2,
        data::TILE_ENDING_CUTSCENE => TriggerKind::EndingCutscene,
        _ => return None,
    })
}

// Immutable special-tile snapshot comes from original ROM, never live map.
#[no_panic]
fn is_special_sprite(spr: u8) -> bool {
    trigger_kind(spr).is_some()
        || spr == data::TILE_CHECKPOINT
        || spr == data::TILE_NPC
        || spr > 118
        || data::is_top_layer(spr)
}

/// Every deferred/side effect from loading a room — mirrors the
/// `PlayerFrameEvents` pattern (a typed list of what couldn't be applied
/// directly yet, for a later phase to consume).
#[derive(Debug, Default)]
pub struct RoomLoadEvents {
    pub triggers: heapless::Vec<RoomTriggerEvent, 16>,
    /// `play_track(24)` — `if not music_playing`.
    pub play_track: Option<i32>,
    /// `create_npc`'s own `(x == 84 or x == 124) and not ending` ->
    /// `stop_music()` — see `npcs::npc_creation_stops_music`'s own doc
    /// comment for the `not ending` caveat (not modeled yet).
    pub stop_music: bool,
}

pub struct World {
    /// The *live* tilemap — starts as a copy of `data::TILEMAP_DATA`,
    /// mutated once by `precompute_special_tiles` (`pre_read_map`'s own
    /// `mset` calls). All gameplay `mget`/`fget`/collision reads go
    /// through this, never `data::TILEMAP_DATA` directly, from here on.
    live_map: LiveMap,
    /// Current room origin, in absolute map tiles (`map_x, map_y`).
    pub room_tile_x: i32,
    pub room_tile_y: i32,
    /// The shared attack-effect pools (`create_enemy_attack_pools()`),
    /// re-populated on every room load, same as the source's own
    /// `reset()`. `None` only before the very first `load_room` call.
    pub attack_pools: Option<super::bosses::AttackPools>,
}

impl World {
    /// Initialize world directly in caller-owned storage. This avoids a
    /// temporary whole `World` while starting a game session.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).live_map).write(*data::TILEMAP_DATA);
            core::ptr::addr_of_mut!((*destination).room_tile_x).write(0);
            core::ptr::addr_of_mut!((*destination).room_tile_y).write(48);
            core::ptr::addr_of_mut!((*destination).attack_pools).write(None);
            (*destination).precompute_special_tiles();
        }
    }

    #[no_panic]
    pub fn new() -> Self {
        let mut w = Self {
            live_map: *data::TILEMAP_DATA,
            // `maps.lua`'s own top-level `map_x, map_y = 0, 48`.
            room_tile_x: 0,
            room_tile_y: 48,
            attack_pools: None,
        };
        w.precompute_special_tiles();
        w
    }

    #[inline]
    #[no_panic]
    fn idx(x: usize, y: usize) -> usize {
        y * data::MAP_W + x
    }

    /// `pre_read_map()` — run once, at game start.
    #[no_panic]
    fn precompute_special_tiles(&mut self) {
        for y in 0..data::MAP_H {
            for x in 0..data::MAP_W {
                let i = Self::idx(x, y);
                let spr = self.live_map[i];
                if is_special_sprite(spr) {
                    self.live_map[i] = data::background_fill_tile(x);
                }
            }
        }
    }

    /// `get_from_cache(x, y)`. `-1` (as `i32`) for uncached/out-of-bounds
    /// positions, matching the source's own sentinel.
    #[no_panic]
    fn get_from_cache(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x as usize >= data::MAP_W || y as usize >= data::MAP_H {
            return -1;
        }
        let i = Self::idx(x as usize, y as usize);
        let sprite = data::TILEMAP_DATA[i];
        if is_special_sprite(sprite) {
            sprite as i32
        } else {
            -1
        }
    }

    /// Live-map `mget` — what gameplay collision/rendering actually
    /// reads (post `precompute_special_tiles`), not `data::mget`.
    #[no_panic]
    pub fn mget(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as usize >= data::MAP_W || y as usize >= data::MAP_H {
            return 0;
        }
        self.live_map[Self::idx(x as usize, y as usize)]
    }

    #[no_panic]
    pub fn live_map(&self) -> &LiveMap {
        &self.live_map
    }

    /// `read_map()`. Spawns the player at `(entry_x, entry_y)` (room-local
    /// pixels), the room's checkpoint(s) (already implemented, unlike
    /// bosses/NPCs), and decorative obstacle/top-layer gameobjects
    /// (+ body-blocks for the `> 118` ones) — see this module's own doc
    /// comment for why the `is_top_layer` condition is the *called* form,
    /// not a literal port of the source's apparent bug. Boss/NPC/cutscene
    /// triggers are returned as events for a later phase to spawn.
    #[no_panic]
    pub fn load_room(
        &mut self,
        pool: &mut EntityPool,
        room_tile_x: i32,
        room_tile_y: i32,
        entry_x: f32,
        entry_y: f32,
    ) -> (
        Option<(EntityIdx, super::player::PlayerData)>,
        RoomLoadEvents,
    ) {
        pool.reset(); // `reset()`: `all_game_objects, num_game_objects = {}, 0`.
        // `reset()` also calls `create_enemy_attack_pools()` again on
        // every room load (not just once at cart boot) -- see
        // `bosses/mod.rs`'s own module doc comment for the pool-sizing
        // rationale this depends on.
        self.attack_pools = super::bosses::populate_attack_pools(pool);
        self.room_tile_x = room_tile_x;
        self.room_tile_y = room_tile_y;

        let mut events = RoomLoadEvents {
            play_track: Some(24),
            ..Default::default()
        };

        let player_idx = player::create_player(pool, entry_x, entry_y);

        // Preserve source `read_map()` insertion order: x outer, y inner.
        for x in 0..data::ROOM_TILES {
            for y in 0..data::ROOM_TILES {
                let tx = room_tile_x + x as i32;
                let ty = room_tile_y + y as i32;
                let cached = self.get_from_cache(tx, ty);
                if cached < 0 {
                    continue;
                }
                let map_spr = cached as u8;
                let gx = (x * 8 + 4) as f32;
                let gy = (y * 8 + 4) as f32;

                if map_spr == data::TILE_CHECKPOINT {
                    player::spawn_checkpoint(pool, gx, gy);
                } else if map_spr == data::TILE_NPC {
                    super::npcs::create_npc(pool, gx, gy);
                    if super::npcs::npc_creation_stops_music(gx) {
                        events.stop_music = true;
                    }
                } else if let Some(kind) = trigger_kind(map_spr) {
                    let _ = events
                        .triggers
                        .push(RoomTriggerEvent { kind, x: gx, y: gy });
                } else if map_spr > 118 || data::is_top_layer(map_spr) {
                    let gm = spawn_decoration(pool, gx, gy, map_spr as i32);
                    if let Some(gm) = gm.filter(|_| map_spr > 118) {
                        let _ = entity::create_enemy_bodyblock(pool, gm, 6.0, -2.0);
                    }
                }
            }
        }

        (player_idx, events)
    }
}

impl Default for World {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `local gm = new_gameobject(gx, gy, map_spr)` — a plain, inert
/// decorative gameobject (no collider, no custom update).
#[no_panic]
fn spawn_decoration(pool: &mut EntityPool, x: f32, y: f32, spr: i32) -> Option<EntityIdx> {
    pool.spawn(Entity::new(x, y, spr))
}

/// `map_entry_exit`'s room-shift application: advances `room_tile_x/y`
/// by the transition's `dx, dy` and reloads at the new origin.
#[no_panic]
pub fn apply_room_transition(
    world: &mut World,
    pool: &mut EntityPool,
    transition: player::RoomTransition,
) -> (Option<(EntityIdx, player::PlayerData)>, RoomLoadEvents) {
    world.load_room(
        pool,
        world.room_tile_x + transition.dx,
        world.room_tile_y + transition.dy,
        transition.entry_x,
        transition.entry_y,
    )
}

/// A checkpoint-triggered respawn, or the death sequence's respawn
/// target: both name an absolute room origin (not a shift).
#[no_panic]
pub fn apply_respawn(
    world: &mut World,
    pool: &mut EntityPool,
    respawn: player::RespawnTarget,
) -> (Option<(EntityIdx, player::PlayerData)>, RoomLoadEvents) {
    world.load_room(
        pool,
        respawn.map_x as i32,
        respawn.map_y as i32,
        respawn.entry_x,
        respawn.entry_y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fissure_blade::entity::EntityKind;

    #[test]
    fn rom_snapshot_matches_original_cache_for_every_tile_and_ignores_live_edits() {
        let mut world = World::new();
        for y in 0..data::MAP_H {
            for x in 0..data::MAP_W {
                let sprite = data::TILEMAP_DATA[y * data::MAP_W + x];
                let cached = trigger_kind(sprite).is_some()
                    || sprite == data::TILE_CHECKPOINT
                    || sprite == data::TILE_NPC
                    || sprite > 118
                    || data::is_top_layer(sprite);
                let expected = if cached { i32::from(sprite) } else { -1 };
                assert_eq!(world.get_from_cache(x as i32, y as i32), expected);
                assert_eq!(
                    world.mget(x as i32, y as i32),
                    if cached {
                        data::background_fill_tile(x)
                    } else {
                        sprite
                    }
                );
                world.live_map[y * data::MAP_W + x] = sprite.wrapping_add(1);
                assert_eq!(world.get_from_cache(x as i32, y as i32), expected);
            }
        }
    }

    #[test]
    fn precompute_replaces_special_tiles_with_zone_background() {
        let world = World::new();
        // Every checkpoint/trigger tile from data.rs's own test should no
        // longer appear in the *live* map (only in the cache).
        let specials = [
            data::TILE_APE_BOSS,
            data::TILE_NPC,
            data::TILE_WIZARD_BOSS,
            data::TILE_CHECKPOINT,
            data::TILE_SWORD_BOSS_PHASE1,
            data::TILE_FINAL_BOSS_TRANSITION,
            data::TILE_SWORD_BOSS_PHASE2,
            data::TILE_ENDING_CUTSCENE,
        ];
        for y in 0..data::MAP_H {
            for x in 0..data::MAP_W {
                let live = world.mget(x as i32, y as i32);
                assert!(
                    !specials.contains(&live),
                    "live map still has a special tile at ({x},{y}): {live}"
                );
            }
        }
    }

    #[test]
    fn cached_specials_recoverable_via_get_from_cache() {
        let world = World::new();
        // Every special tile from data.rs still appears somewhere in the
        // *cache*, even though it's gone from the live map.
        let mut found_checkpoint = false;
        for y in 0..data::MAP_H {
            for x in 0..data::MAP_W {
                if world.get_from_cache(x as i32, y as i32) == data::TILE_CHECKPOINT as i32 {
                    found_checkpoint = true;
                }
            }
        }
        assert!(found_checkpoint);
    }

    #[test]
    fn get_from_cache_out_of_bounds_is_negative_one() {
        let world = World::new();
        assert_eq!(world.get_from_cache(-1, 0), -1);
        assert_eq!(world.get_from_cache(0, -1), -1);
        assert_eq!(world.get_from_cache(1000, 0), -1);
    }

    #[test]
    fn load_room_spawns_player_and_resets_pool() {
        let mut world = World::new();
        let mut pool = EntityPool::new();
        pool.spawn(Entity::new(0.0, 0.0, 0)).unwrap();
        let (player, events) = world.load_room(&mut pool, 0, 48, 64.0, 64.0);
        let (player_idx, _pd) = player.expect("player must spawn");
        assert_eq!(pool.iter_active().count() >= 1, true);
        let e = pool.get(player_idx).unwrap();
        assert_eq!((e.x, e.y), (64.0, 64.0));
        assert_eq!(events.play_track, Some(24));
    }

    #[test]
    fn load_room_repopulates_attack_pools() {
        // `reset()` calls `create_enemy_attack_pools()` again on every
        // room load, not just once at cart boot.
        let mut world = World::new();
        let mut pool = EntityPool::new();
        assert!(world.attack_pools.is_none());
        world.load_room(&mut pool, 0, 48, 64.0, 64.0);
        assert!(world.attack_pools.is_some());

        // A second room load must repopulate fresh pool entities again
        // (not just reuse stale indices from a wiped-out pool).
        world.load_room(&mut pool, 32, 16, 64.0, 64.0);
        let pools = world.attack_pools.unwrap();
        let explosion_idx = pools.explosions.start;
        assert!(pool.get(explosion_idx).is_some());
    }

    #[test]
    fn load_room_at_ape_boss_room_reports_trigger_event() {
        // The ape boss's cached tile is known (from data.rs's own
        // provenance test) to be at absolute tile (40, 23) -> room
        // origin (32, 16).
        let mut world = World::new();
        let mut pool = EntityPool::new();
        let (_, events) = world.load_room(&mut pool, 32, 16, 64.0, 64.0);
        assert!(
            events
                .triggers
                .iter()
                .any(|t| t.kind == TriggerKind::ApeBoss),
            "expected an ApeBoss trigger event in room (32,16)"
        );
    }

    #[test]
    fn load_room_at_checkpoint_room_spawns_checkpoint_entity() {
        // (101, 7) is a known checkpoint tile -> room origin (96, 0).
        let mut world = World::new();
        let mut pool = EntityPool::new();
        world.load_room(&mut pool, 96, 0, 64.0, 64.0);
        let has_checkpoint = pool
            .iter_active()
            .any(|(_, e)| matches!(e.kind, EntityKind::Checkpoint));
        assert!(has_checkpoint, "expected a spawned Checkpoint entity");
    }

    #[test]
    fn load_room_at_npc_room_spawns_npc_entity() {
        // (19, 4) is a known NPC tile -> room origin (16, 0).
        let mut world = World::new();
        let mut pool = EntityPool::new();
        world.load_room(&mut pool, 16, 0, 64.0, 64.0);
        let has_npc = pool
            .iter_active()
            .any(|(_, e)| matches!(e.kind, EntityKind::Npc { saw_text: false }));
        assert!(has_npc, "expected a spawned Npc entity");
    }

    #[test]
    fn apply_room_transition_shifts_origin_and_reloads() {
        let mut world = World::new();
        let mut pool = EntityPool::new();
        world.load_room(&mut pool, 0, 48, 64.0, 64.0);
        let transition = player::RoomTransition {
            dx: 16,
            dy: 0,
            entry_x: 6.0,
            entry_y: 64.0,
        };
        let (player, _) = apply_room_transition(&mut world, &mut pool, transition);
        assert_eq!(world.room_tile_x, 16);
        assert_eq!(world.room_tile_y, 48);
        let e = pool.get(player.unwrap().0).unwrap();
        assert_eq!((e.x, e.y), (6.0, 64.0));
    }

    #[test]
    fn apply_respawn_jumps_to_absolute_room() {
        let mut world = World::new();
        let mut pool = EntityPool::new();
        let respawn = player::RespawnTarget {
            map_x: 32,
            map_y: 16,
            entry_x: 12.0,
            entry_y: 34.0,
        };
        let (player, _) = apply_respawn(&mut world, &mut pool, respawn);
        assert_eq!(world.room_tile_x, 32);
        assert_eq!(world.room_tile_y, 16);
        let e = pool.get(player.unwrap().0).unwrap();
        assert_eq!((e.x, e.y), (12.0, 34.0));
    }
}
