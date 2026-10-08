/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Match-based entity dispatch — the Rust equivalent of the original's
//! `entityTemplates.h`'s `entityPointers[]` function-pointer table, plus
//! the generic `Entity::update`/`Entity::onCollide` wrapper logic
//! (stun-count gating, death-poof triggering, the `ITEM_DROP` dice roll).
//!
//! The original routes through function pointers stored per-entity;
//! Rust's enum/match replaces that with a single dispatch site per
//! lifecycle method.  Each match arm calls into the existing per-entity
//! module (`entities::blob`, `entities::bat`, …) — the type-specific
//! behavior code is unchanged.
//!
//! Aliasing notes (see `§6` of the port plan):
//!
//! Several `on_collide`/`update` handlers need `&mut Game` alongside
//! `me`, which lives inside `game.entities[]`.  Rust forbids simultaneous
//! `&mut Game` + `&mut game.entities[i]`.  Three solutions are used,
//! depending on what the handler actually touches:
//!
//! 1. **Copy-out / copy-back** — copy the entity to the stack, call the
//!    handler with the copy + `&mut Game`, copy back.  Used for bat,
//!    common_enemy, nemesis, lock, secret_wall (they mutate both `me`
//!    and `Game`).
//! 2. **Index-based dispatch** — handler receives `&mut Game` + the
//!    entity's index and accesses it through the array.  Used for switch
//!    and boomerang's `on_collide` (which already have this signature).
//! 3. **Disjoint borrows** — when the handler only needs non-`entities`
//!    fields of `Game`, borrow those fields individually.  Not currently
//!    used, but `nemesis::update`'s existing signature (taking separate
//!    `mode`/`sword`/`rng` params) is a preview.
//!
//! ardynia:src/entity.cpp:130 Entity::update
//! ardynia:src/entity.cpp:147 Entity::onCollide
//! ardynia:src/entityTemplates.h entityPointers[]

use super::entities::{
    bat, blob, blob_mother, bomb, boomerang, chest, common_enemy, explosion, lock, nemesis, pot,
    projectile, secret_wall, skeleton, snake, spike, switch, sword, torch, trigger_door,
};
use super::entity::Entity;
use super::entity_types::{self, EntityType};
use super::game::{Game, MAX_ENTITIES, ROOM_WIDTH_PX};
use super::player::{MAX_PLAYER_ENTITIES, Player};
use super::state::ArdyniaSaveData;
use supren_no_panic::no_panic;

/// ardynia:src/entity.cpp:13 itemDropItems
const ITEM_DROP_ITEMS: [EntityType; 3] =
    [entity_types::UNSET, entity_types::HEART, entity_types::BOMB];

// ── Generic wrappers ────────────────────────────────────────────────

/// Resolve an `ITEM_DROP` result into the actual entity to spawn (or
/// `UNSET` if the dice say "nothing").
///
/// ardynia:src/entity.cpp:159-164
#[no_panic]
fn resolve_item_drop(game: &mut Game, save: &ArdyniaSaveData) -> EntityType {
    let max_roll: i32 = if save.num_acquired_items > 1 { 3 } else { 2 };
    let dice_roll = game.rng.range(0, max_roll) as usize;
    ITEM_DROP_ITEMS[dice_roll]
}

// ── Update dispatch ─────────────────────────────────────────────────

/// Generic `Entity::update` wrapper for entities in `game.entities[]`.
/// Handles the UNSET / stun-count gating, dispatches to the type-specific
/// update function, then returns the `EntityType` to spawn (or `UNSET`).
///
/// ardynia:src/entity.cpp:130 Entity::update
#[no_panic]
pub fn update_game_entity(
    game: &mut Game,
    entity_index: usize,
    frame: u8,
    save: &ArdyniaSaveData,
) -> EntityType {
    // death_count and took_damage_count are decremented in the render
    // path (session.rs), matching the original's Entity::render().

    if game.entities[entity_index].kind == entity_types::UNSET {
        return entity_types::UNSET;
    }

    if game.entities[entity_index].stun_count > 0 {
        game.entities[entity_index].stun_count -= 1;
        return entity_types::UNSET;
    }

    let kind = game.entities[entity_index].kind;
    let player_entity = game.player.entity;

    match kind {
        entity_types::SWORD => sword::update(&mut game.entities[entity_index], &player_entity),
        entity_types::CHEST => chest::update(&mut game.entities[entity_index], &player_entity),
        entity_types::TRIGGER_DOOR => trigger_door::update(
            &mut game.entities[entity_index],
            &player_entity,
            &mut game.player.audio,
        ),
        entity_types::SPIKE => {
            spike::update(&mut game.entities[entity_index], &player_entity, frame)
        }
        entity_types::PROJECTILE => projectile::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            &mut game.player.audio,
        ),
        entity_types::EXPLOSION => explosion::update(&mut game.entities[entity_index], frame),
        entity_types::TORCH => torch::update(&mut game.entities[entity_index], frame),
        entity_types::BOMB => {
            bomb::update(&mut game.entities[entity_index], &mut game.player.audio)
        }
        entity_types::BLOB => blob::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            &mut game.rng,
        ),
        entity_types::BAT | entity_types::GIANT_BAT => bat::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            &mut game.rng,
        ),
        entity_types::BLOB_MOTHER => blob_mother::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            &mut game.rng,
        ),
        entity_types::SKELETON => skeleton::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            save,
            &mut game.rng,
        ),
        entity_types::SNAKE => snake::update(
            &mut game.entities[entity_index],
            &player_entity,
            frame,
            &game.tile_room,
        ),
        entity_types::NEMESIS => {
            // Disjoint borrows: entities[i] vs nemesis_mode/nemesis_sword/rng.
            let (entities, rest) = {
                let ents = &mut game.entities as *mut [Entity; MAX_ENTITIES];
                let mode = &mut game.nemesis_mode as *mut _;
                let sword = &mut game.nemesis_sword as *mut _;
                let rng = &mut game.rng as *mut _;
                // SAFETY: nemesis_mode, nemesis_sword, and rng are all
                // separate fields of Game, none of which overlaps with
                // entities[]. This is a well-known disjoint-field borrow.
                unsafe {
                    (
                        &mut (*ents)[entity_index],
                        (&mut *mode, &mut *sword, &mut *rng),
                    )
                }
            };
            nemesis::update(entities, &player_entity, frame, rest.0, rest.1, rest.2)
        }
        entity_types::BOOMERANG => {
            // Boomerangs in game.entities[] shouldn't happen (they live
            // in player.entities[]), but dispatch gracefully.
            // Copy-out / copy-back: boomerang::update needs &mut Game
            // for room_type / set_all_switches.
            let mut me = game.entities[entity_index];
            let r = boomerang::update(&mut me, &player_entity, frame, game);
            game.entities[entity_index] = me;
            r
        }
        // HEART, KEY, TELEPORTER, LOCK, BOSS_LOCK, SECRET_WALL, SWITCH,
        // POT, SUNKEN_BRIDGE — no update function (NULL updatePtr).
        _ => entity_types::UNSET,
    }
}

/// Generic `Entity::update` wrapper for entities in
/// `game.player.entities[]` (sword slot 0, B-button item slot 1).
///
/// The original's `updatePlay` iterates these separately from
/// `game.entities[]`, calling `entity.update(player, frame)` — then, if
/// a new entity spawned, repositions it (the original's `-4` offsets).
///
/// ardynia:src/entity.cpp:130 (same generic wrapper)
/// ardynia:src/game.cpp:557-568 (the updatePlay call-site)
#[no_panic]
pub fn update_player_entity(game: &mut Game, pe_index: usize, frame: u8) -> EntityType {
    // death_count and took_damage_count are decremented in the render
    // path (session.rs), matching the original's Entity::render().

    let kind = game.player.entities[pe_index].kind;
    if kind == entity_types::UNSET {
        return entity_types::UNSET;
    }

    if game.player.entities[pe_index].stun_count > 0 {
        game.player.entities[pe_index].stun_count -= 1;
        return entity_types::UNSET;
    }

    let player_entity = game.player.entity;

    match kind {
        entity_types::SWORD => sword::update(&mut game.player.entities[pe_index], &player_entity),
        entity_types::BOOMERANG => {
            // Copy-out / copy-back: boomerang::update needs &mut Game.
            let mut me = game.player.entities[pe_index];
            let r = boomerang::update(&mut me, &player_entity, frame, game);
            game.player.entities[pe_index] = me;
            r
        }
        entity_types::BOMB => {
            bomb::update(&mut game.player.entities[pe_index], &mut game.player.audio)
        }
        entity_types::EXPLOSION => explosion::update(&mut game.player.entities[pe_index], frame),
        entity_types::PROJECTILE => projectile::update(
            &mut game.player.entities[pe_index],
            &player_entity,
            frame,
            &mut game.player.audio,
        ),
        _ => entity_types::UNSET,
    }
}

// ── On-collide dispatch ─────────────────────────────────────────────

/// Generic `Entity::onCollide` wrapper for entities in
/// `game.entities[]`.  `other` is a snapshot of the colliding entity
/// (player, player-entity, or another game entity).  For handlers that
/// need to mutate `other` (bat, torch, pot, trigger_door), the caller
/// must write-back any changes it cares about.
///
/// Returns the entity type to spawn at the entity's position (after the
/// ITEM_DROP dice roll, if applicable) — or `UNSET` for "nothing".
///
/// ardynia:src/entity.cpp:147 Entity::onCollide
#[no_panic]
pub fn on_collide_game_entity(
    game: &mut Game,
    me_index: usize,
    other: &mut Entity,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    if me_index >= game.entities.len() || game.entities[me_index].kind == entity_types::UNSET {
        return entity_types::UNSET;
    }

    let kind = game.entities[me_index].kind;
    let player_entity = game.player.entity;

    let result = match kind {
        entity_types::BLOB
        | entity_types::SKELETON
        | entity_types::SNAKE
        | entity_types::BLOB_MOTHER => {
            // Copy-out / copy-back: common_enemy::on_collide takes
            // `game: &Game` (for set_current_room_triggered on BlobMother
            // death), but me lives in game.entities[].
            let mut me = game.entities[me_index];
            let r = common_enemy::on_collide(&mut me, other, &player_entity, game, save);
            game.entities[me_index] = me;
            r
        }
        entity_types::BAT | entity_types::GIANT_BAT => {
            let mut me = game.entities[me_index];
            let r = bat::on_collide(&mut me, other, &player_entity, game, save);
            game.entities[me_index] = me;
            r
        }
        entity_types::NEMESIS => {
            let mut me = game.entities[me_index];
            let r = nemesis::on_collide(
                &mut me,
                other,
                &player_entity,
                &mut game.nemesis_mode,
                &mut game.nemesis_sword,
            );
            game.entities[me_index] = me;
            r
        }
        entity_types::SPIKE => {
            spike::on_collide(&mut game.entities[me_index], other, &mut game.player.audio)
        }
        entity_types::LOCK | entity_types::BOSS_LOCK => {
            let mut me = game.entities[me_index];
            let r = lock::on_collide(&mut me, other, game, save);
            game.entities[me_index] = me;
            r
        }
        entity_types::SECRET_WALL => {
            let mut me = game.entities[me_index];
            let r = secret_wall::on_collide(&mut me, other, game, save);
            game.entities[me_index] = me;
            r
        }
        entity_types::SWITCH => switch::on_collide(game, me_index, other.kind),
        entity_types::POT => pot::on_collide(&mut game.entities[me_index], other),
        entity_types::TRIGGER_DOOR => trigger_door::on_collide(&game.entities[me_index], other),
        entity_types::TORCH => {
            let mut me = game.entities[me_index];
            let r = torch::on_collide(&mut me, other, game, me_index);
            game.entities[me_index] = me;
            r
        }
        // SWORD, BOOMERANG, BOMB, CHEST, HEART, KEY, TELEPORTER,
        // PROJECTILE, EXPLOSION, SUNKEN_BRIDGE — no onCollide (NULL ptr).
        _ => entity_types::UNSET,
    };

    // Death-poof: if the handler just killed the entity (set kind to UNSET),
    // start the death animation.
    if game.entities[me_index].kind == entity_types::UNSET && kind != entity_types::UNSET {
        game.entities[me_index].death_count = 10;
    }

    // ITEM_DROP dice roll.
    if result == entity_types::ITEM_DROP {
        resolve_item_drop(game, save)
    } else {
        result
    }
}

/// Handles the player entity's on_collide when one of
/// `game.player.entities[pe_index]` collides with a game entity at
/// `other_index`.  Only the boomerang has an on_collide handler among
/// the types that can occupy player entity slots.
///
/// ardynia:src/entity.cpp:147 (generic wrapper, applied to player entities)
#[no_panic]
pub fn on_collide_player_entity(
    game: &mut Game,
    pe_index: usize,
    other_index: usize,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    let kind = game.player.entities[pe_index].kind;
    if kind == entity_types::UNSET {
        return entity_types::UNSET;
    }

    let result = match kind {
        entity_types::BOOMERANG => boomerang::on_collide(game, pe_index, other_index, save),
        // SWORD, BOMB, EXPLOSION, PROJECTILE — no on_collide handler.
        _ => return entity_types::UNSET,
    };

    // Death-poof for the player entity.
    if game.player.entities[pe_index].kind == entity_types::UNSET && kind != entity_types::UNSET {
        game.player.entities[pe_index].death_count = 10;
    }

    if result == entity_types::ITEM_DROP {
        resolve_item_drop(game, save)
    } else {
        result
    }
}

// ── detectEntityCollisions ──────────────────────────────────────────

/// ardynia:src/game.cpp:182 Game::detectEntityCollisions
///
/// Returns `true` if a teleport was triggered this frame (the session
/// should push a `TeleportTransition` state).
#[no_panic]
pub fn detect_entity_collisions(game: &mut Game, save: &mut ArdyniaSaveData) -> bool {
    use super::map::TileDef;

    for ge in 0..MAX_ENTITIES {
        if game.entities[ge].kind == entity_types::UNSET {
            continue;
        }

        // ── Game entity vs player ───────────────────────────────
        let entity_snap = game.entities[ge];
        let player_snap = game.player.entity;
        if entity_snap.overlaps(&player_snap) {
            if entity_snap.kind == entity_types::TELEPORTER {
                // Teleporters store dest coords in prevX/prevY.
                game.next_room_x = entity_snap.prev_x as u8;
                game.next_room_y = entity_snap.prev_y as u8;
                game.teleport_transition_count = (super::entity::WIDTH / 2) as u8;
            } else if entity_snap.kind == entity_types::SECRET_WALL
                || entity_snap.kind == entity_types::LOCK
                || entity_snap.kind == entity_types::BOSS_LOCK
            {
                if entity_snap.health == 1 {
                    game.player.entity.undo_move();
                }
            } else {
                // Player's on_collide with the game entity.
                let new_entity = Player::on_collide(game, ge, save);
                if new_entity != entity_types::UNSET {
                    let spawner = game.player.entity;
                    game.spawn_new_entity(new_entity, &spawner);
                }
            }

            // The game entity's on_collide with the player.
            let mut player_as_other = game.player.entity;
            let spawn = on_collide_game_entity(game, ge, &mut player_as_other, save);
            // Write-back: some handlers mutate other (pot, trigger_door,
            // torch call other.undo_move() to block the player).
            game.player.entity = player_as_other;
            if spawn != entity_types::UNSET {
                let spawner = game.entities[ge];
                game.spawn_new_entity(spawn, &spawner);
            }
        }

        // ── Game entity vs player entities (sword/boomerang/…) ──
        for pe in 0..MAX_PLAYER_ENTITIES {
            if game.player.entities[pe].kind == entity_types::UNSET {
                continue;
            }

            let pe_snap = game.player.entities[pe];
            let ge_snap = game.entities[ge];
            if ge_snap.overlaps(&pe_snap) {
                // Game entity's on_collide with the player entity.
                let mut pe_as_other = game.player.entities[pe];
                let new_entity = on_collide_game_entity(game, ge, &mut pe_as_other, save);
                // Write-back: some handlers mutate other (e.g. bat zeros
                // boomerang's duration).
                game.player.entities[pe] = pe_as_other;
                if new_entity != entity_types::UNSET {
                    let spawner = game.entities[ge];
                    game.spawn_new_entity(new_entity, &spawner);
                }

                // Player entity's on_collide with the game entity.
                let new_entity2 = on_collide_player_entity(game, pe, ge, save);
                if new_entity2 != entity_types::UNSET {
                    let spawner = game.player.entities[pe];
                    game.spawn_new_entity(new_entity2, &spawner);
                }
            }
        }

        // ── Spike vs spike ──────────────────────────────────────
        if game.entities[ge].kind == entity_types::SPIKE {
            for e in 0..MAX_ENTITIES {
                if ge == e || game.entities[e].kind != entity_types::SPIKE {
                    continue;
                }
                let a = game.entities[ge];
                let b = game.entities[e];
                if a.overlaps(&b) {
                    spike::on_collide(&mut game.entities[ge], &b, &mut game.player.audio);
                    spike::on_collide(&mut game.entities[e], &a, &mut game.player.audio);
                }
            }
        }
    }

    // ── HACK: player's own explosion damages the player ─────────
    if game.player.entities[1].kind == entity_types::EXPLOSION {
        let explosion = game.player.entities[1];
        if game.player.entity.overlaps(&explosion) {
            // Player::on_collide expects the other entity in
            // game.entities[], so we temporarily stash a copy there.
            // Instead, handle the damage inline (same as on_collide's
            // damage branch, matching the original's `player.onCollide(
            // player.entities[1], player)`).
            player_take_damage_from(game, &explosion);
        }
    }

    // ── HACK: Nemesis's sword damages the player ────────────────
    if game.nemesis_sword.kind == entity_types::SWORD {
        let nem_sword = game.nemesis_sword;
        if nem_sword.overlaps(&game.player.entity) {
            player_take_damage_from(game, &nem_sword);
        }
    }

    // Track whether a teleporter was hit this frame.
    let teleport_triggered = game.teleport_transition_count > 0;

    // ── Keep the player on-screen / off solid tiles ─────────────
    let px = game.player.entity.x;
    let py = game.player.entity.y;

    if super::entity::util::is_off_screen(px, py, 0) {
        let prev_tile = game.tile_room.get_tile_at(
            game.player.entity.prev_x as u8,
            game.player.entity.prev_y as u8,
        );

        let block = if px < 0 {
            prev_tile != TileDef::Blank
                && prev_tile != TileDef::UpperWall
                && prev_tile != TileDef::LowerWall
                && prev_tile != TileDef::RightWall
        } else if px >= ROOM_WIDTH_PX {
            prev_tile != TileDef::Blank
                && prev_tile != TileDef::UpperWall
                && prev_tile != TileDef::LowerWall
                && prev_tile != TileDef::LeftWall
        } else if py < 0 {
            prev_tile != TileDef::Blank
                && prev_tile != TileDef::LeftWall
                && prev_tile != TileDef::RightWall
                && prev_tile != TileDef::LowerWall
        } else {
            // py >= ROOM_HEIGHT_PX
            prev_tile != TileDef::Blank
                && prev_tile != TileDef::LeftWall
                && prev_tile != TileDef::RightWall
                && prev_tile != TileDef::UpperWall
        };

        if block {
            game.player.entity.undo_move();
        }
    } else {
        let current_tile = game.tile_room.get_tile_at(px as u8, py as u8);
        if current_tile == TileDef::Water || current_tile == TileDef::Stone {
            game.player.entity.undo_move();
        }
    }

    teleport_triggered
}

/// Inline equivalent of `player.onCollide(damager, player)` for the two
/// HACK cases at the end of `detectEntityCollisions` — the player's own
/// explosion and the Nemesis sword.  These "other" entities don't live
/// in `game.entities[]`, so we can't use `Player::on_collide`'s
/// index-based API.
#[no_panic]
fn player_take_damage_from(game: &mut Game, other: &Entity) {
    if other.damage != 0 && game.player.entity.took_damage_count == 0 {
        game.player.entity.health = game.player.entity.health.wrapping_sub(1);
        let player_copy = game.player.entity;
        game.player.entity.bounce_back(&player_copy, other);
        game.player.entity.took_damage_count = 30;
        game.player
            .audio
            .play(crate::ardynia::audio::Effect::PlayerDamage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bomb_and_projectile_dispatch_emit_original_throw_effect() {
        use crate::ardynia::audio::Effect;
        use crate::plugin::GameAudioEvent;
        let mut game = Game::default();
        Game::load_entity(&mut game.player.entities[1], entity_types::BOMB);
        game.player.entities[1].health = 1;
        game.player.entities[1].duration = 1;
        update_player_entity(&mut game, 1, 0);
        assert_eq!(game.player.audio.take_event(), None);
        assert_eq!(
            update_player_entity(&mut game, 1, 0),
            entity_types::EXPLOSION
        );
        assert_eq!(
            game.player.audio.take_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::Boomerang))
        );
        Game::load_entity(&mut game.player.entities[1], entity_types::PROJECTILE);
        update_player_entity(&mut game, 1, 0);
        assert_eq!(
            game.player.audio.take_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::Boomerang))
        );
        update_player_entity(&mut game, 1, 0);
        assert_eq!(game.player.audio.take_event(), None);
    }

    #[test]
    fn damage_cue_obeys_invulnerability() {
        use crate::ardynia::audio::Effect;
        use crate::plugin::GameAudioEvent;
        let mut game = Game::default();
        let damager = Entity {
            damage: 1,
            ..Entity::default()
        };
        player_take_damage_from(&mut game, &damager);
        assert_eq!(
            game.player.audio.take_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::PlayerDamage))
        );
        player_take_damage_from(&mut game, &damager);
        assert_eq!(game.player.audio.take_event(), None);
    }

    #[test]
    fn unset_entity_update_is_noop() {
        let mut game = Game::default();
        let save = ArdyniaSaveData::default();
        let result = update_game_entity(&mut game, 0, 0, &save);
        assert_eq!(result, entity_types::UNSET);
    }

    #[test]
    fn stunned_entity_counts_down_without_update() {
        let mut game = Game::default();
        let save = ArdyniaSaveData::default();
        game.entities[0].kind = entity_types::BLOB;
        game.entities[0].stun_count = 3;
        let result = update_game_entity(&mut game, 0, 0, &save);
        assert_eq!(result, entity_types::UNSET);
        assert_eq!(game.entities[0].stun_count, 2);
    }

    #[test]
    fn item_drop_resolves_to_real_item() {
        let mut game = Game::default();
        let save = ArdyniaSaveData::default();
        // With num_acquired_items <= 1, max_roll=2, so only UNSET or HEART.
        let item = resolve_item_drop(&mut game, &save);
        assert!(item == entity_types::UNSET || item == entity_types::HEART);
    }

    #[test]
    fn item_drop_can_yield_bomb_with_enough_items() {
        let mut save = ArdyniaSaveData::default();
        save.num_acquired_items = 2;
        // Run multiple times to exercise the 3-way roll.
        let mut saw_bomb = false;
        for seed in 1..100u64 {
            let mut game = Game::default();
            game.rng = crate::rng::XorShift64::new(seed);
            let item = resolve_item_drop(&mut game, &save);
            assert!(
                item == entity_types::UNSET
                    || item == entity_types::HEART
                    || item == entity_types::BOMB
            );
            if item == entity_types::BOMB {
                saw_bomb = true;
            }
        }
        assert!(saw_bomb, "expected at least one bomb drop in 99 rolls");
    }

    #[test]
    fn death_poof_triggers_on_entity_death() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        // Set up a blob with 1 health hit by a damage-dealing entity.
        game.entities[0].kind = entity_types::BLOB;
        game.entities[0].health = 1;
        let mut other = Entity {
            damage: 1,
            ..Entity::default()
        };
        on_collide_game_entity(&mut game, 0, &mut other, &mut save);
        assert_eq!(game.entities[0].kind, entity_types::UNSET);
        assert_eq!(game.entities[0].death_count, 10);
    }

    #[test]
    fn player_entity_boomerang_update_dispatches() {
        let mut game = Game::default();
        game.player.entities[1].kind = entity_types::BOOMERANG;
        game.player.entities[1].duration = 20;
        game.player.entity.dir = super::super::entity::Direction::Right;
        let result = update_player_entity(&mut game, 1, 0);
        assert_eq!(result, entity_types::UNSET);
        // The boomerang should have spawned at the player's position.
        assert_eq!(
            game.player.entities[1].dir,
            super::super::entity::Direction::Right
        );
    }

    #[test]
    fn solid_tiles_block_player_movement() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        // Load a room so tiles are real.
        game.tile_room
            .load_room(0, 0, game.tile_room.current_room_offset);
        // Player on-screen, standing on stone: should undo move.
        // Find a stone tile position from the loaded room.
        let stone_pos = (0..super::super::map::TILES_PER_ROOM).find(|&i| {
            game.tile_room.rooms[game.tile_room.current_room_offset + i]
                == super::super::map::TileDef::Stone
        });
        if let Some(idx) = stone_pos {
            let tx = (idx % super::super::map::TILES_PER_ROW as usize) as u8
                * super::super::map::TILE_SIZE;
            let ty = (idx / super::super::map::TILES_PER_ROW as usize) as u8
                * super::super::map::TILE_SIZE;
            game.player.entity.prev_x = 50;
            game.player.entity.prev_y = 30;
            game.player.entity.x = tx as i16;
            game.player.entity.y = ty as i8;
            detect_entity_collisions(&mut game, &mut save);
            // Player should have been moved back to prev position.
            assert_eq!(game.player.entity.x, 50);
            assert_eq!(game.player.entity.y, 30);
        }
    }

    #[test]
    fn took_damage_count_not_decremented_in_update() {
        // took_damage_count is decremented in the render path
        // (session.rs::tick_render_counters), matching the original
        // Entity::render(). update_game_entity must not touch it.
        let mut game = Game::default();
        let save = ArdyniaSaveData::default();
        game.entities[0].kind = entity_types::BLOB;
        game.entities[0].took_damage_count = 5;
        game.entities[0].health = 3;
        update_game_entity(&mut game, 0, 0, &save);
        assert_eq!(game.entities[0].took_damage_count, 5);
    }
}
