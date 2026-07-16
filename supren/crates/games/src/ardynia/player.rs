/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player struct — verbatim port of `src/entities/player.h`'s fields and
//! the parts of `player.cpp` that don't yet have somewhere to live.
//!
//! The original `Player : public Entity` holds a `Game*` back-pointer
//! (used by `receiveItemFromChest`/`toast`/`roomType`) — this port
//! doesn't have a `Game` yet (port phase 6), and won't reach for a
//! back-pointer even then: idiomatic Rust passes `&mut Game` into
//! whichever `Player` method needs it instead of storing a pointer.
//! `useSword`/`bButtonAction`/`render`/`update` all need button-state
//! reads (`GameControls`) and/or `Sfx`, which land with the state
//! machine (port phase 6). `onCollide`/`receiveItemFromChest` only need
//! `Game`'s core data (already pulled forward for phase 5, see
//! `super::game`'s doc comment) and are ported here alongside the rest
//! of this phase's entity behaviors.
//!
//! ardynia:src/entities/player.h ardynia:src/entities/player.cpp

use super::entity::{Entity, HEIGHT, WIDTH};
use super::entity_types::{self, EntityType};
use super::game::{ChestState, Game, RoomType};
use super::state::ArdyniaSaveData;

pub const MAX_PLAYER_ENTITIES: usize = 2;
pub const MAX_BOMB_COUNT: u8 = 6;

// `PLAYER_VELOCITY` (player.cpp:15) belongs to `update` — not ported
// yet (see module doc) — so it's not declared here either, to avoid a
// genuinely-unused constant. Re-added alongside that method.

/// ardynia:src/entities/player.h:13 class Player
pub struct Player {
    /// The base `Entity` fields (`Player : public Entity` in the
    /// original) — composition instead of inheritance.
    pub entity: Entity,
    pub moved_this_frame: bool,
    pub receive_item_count: u8,
    pub received_item: EntityType,
    /// Slot 0 = the sword (A button), slot 1 = the equipped B-button
    /// item (boomerang/bomb/ring throw) — spawn-and-forget, same
    /// pattern as every other entity slot.
    pub entities: [Entity; MAX_PLAYER_ENTITIES],
    pub b_button_entity_type: EntityType,
    pub num_bombs: u8,
    /// The chest-receive cutscene's floating-item-icon position —
    /// only meaningful while `receive_item_count > 0`.
    /// ardynia:src/entities/player.h:18 receiveX/receiveY
    pub receive_x: i8,
    pub receive_y: i8,
}

impl Player {
    /// ardynia:src/entities/player.h:32 Player(px, py, game)
    pub fn new(px: i16, py: i8) -> Self {
        let mut entity = Entity {
            kind: entity_types::PLAYER,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        entity.move_to(px, py, true);

        Player {
            entity,
            moved_this_frame: false,
            receive_item_count: 0,
            received_item: entity_types::UNSET,
            entities: [Entity::default(), Entity::default()],
            b_button_entity_type: entity_types::UNSET,
            num_bombs: 0,
            receive_x: 0,
            receive_y: 0,
        }
    }

    /// ardynia:src/entities/player.cpp:17 Player::reset
    pub fn reset(&mut self, save: &ArdyniaSaveData) {
        self.entity.move_to(
            WIDTH / 2 - self.entity.width as i16,
            HEIGHT as i8 / 2 - self.entity.height as i8,
            true,
        );
        self.entity.dir = super::entity::Direction::Down;
        self.entity.took_damage_count = 0;
        self.num_bombs = 0;
        self.entity.health = 2;
        self.receive_item_count = 0;

        self.b_button_entity_type = entity_types::UNSET;
        self.entities[0].kind = entity_types::UNSET;
        self.entities[1].kind = entity_types::UNSET;

        // If the player found the boomerang, equip it. Can't save the
        // last-equipped item in EEPROM (would require a save on every
        // equip change) — this is a compromise, better than nothing
        // equipped, and the boomerang is the most useful item.
        if save.num_acquired_items > 0 {
            self.b_button_entity_type = entity_types::BOOMERANG;
        }
    }

    /// Takes `game`/`other_index` rather than `other: &mut Entity` —
    /// same reasoning as `switch::on_collide`: `receive_item_from_chest`
    /// (via `close_all_chests`) needs to rescan the *whole* `entities[]`
    /// array including whichever slot `other` is, so `other` has to stay
    /// addressable by index rather than a detached borrow. The original
    /// also takes a `player` parameter here that's never read (`this` is
    /// the player) — dropped, not just unused.
    ///
    /// ardynia:src/entities/player.cpp:174 Player::onCollide
    pub fn on_collide(
        game: &mut Game,
        other_index: usize,
        save: &mut ArdyniaSaveData,
    ) -> EntityType {
        if game.entities[other_index].kind == entity_types::CHEST {
            game.player.entity.undo_move();
            Self::receive_item_from_chest(game, other_index, save);
            return entity_types::UNSET;
        }

        if game.entities[other_index].damage != 0 && game.player.entity.took_damage_count == 0 {
            // This only works because all enemies do exactly one
            // damage — otherwise this would need
            // `max(0, health - other.damage)`.
            game.player.entity.health = game.player.entity.health.wrapping_sub(1);
            let player_copy = game.player.entity;
            let other_copy = game.entities[other_index];
            game.player.entity.bounce_back(&player_copy, &other_copy);
            // Sfx::play(playerDamage) — audio stubbed project-wide.
            game.player.entity.took_damage_count = 30;
        }

        if game.entities[other_index].kind == entity_types::HEART {
            game.entities[other_index].kind = entity_types::UNSET;
            game.player.entity.health =
                ((game.player.entity.health as i16 + 1).min(save.total_health as i16)) as i8;
            // Sfx::play(pickUpItem) — dropped.
        }

        if game.entities[other_index].kind == entity_types::BOMB {
            game.entities[other_index].kind = entity_types::UNSET;
            game.player.num_bombs = game.player.num_bombs.saturating_add(3).min(MAX_BOMB_COUNT);
            // Sfx::play(pickUpItem) — dropped.
        }

        if game.entities[other_index].kind == entity_types::KEY {
            game.entities[other_index].kind = entity_types::UNSET;
            save.num_keys[save.current_dungeon as usize] += 1;
            game.set_current_room_triggered(save);
            // Sfx::play(successJingle) + toast(gotKey) — the toast
            // display is deferred to the rendering phase (port phase
            // 7), same as every `Sfx::play` call being a no-op
            // project-wide.
        }

        entity_types::UNSET
    }

    /// ardynia:src/entities/player.cpp:220 Player::receiveItemFromChest
    fn receive_item_from_chest(game: &mut Game, chest_index: usize, save: &mut ArdyniaSaveData) {
        let chest = game.entities[chest_index];

        // Hardcoding the chest's height (8) saves 4 bytes in the
        // original.
        if game.player.entity.y as i16 >= chest.y as i16 + 8 && chest.current_frame == 0 {
            game.entities[chest_index].current_frame = 1;
            game.player.receive_item_count = 60;
            game.player.receive_x = (chest.x + 2) as i8;
            game.player.receive_y = (chest.y as i16 - 10) as i8;

            if game.room_type == RoomType::OpenChestsInRightOrder {
                match game.chest_opening_order_state() {
                    ChestState::AllChestsOpenCorrectly => {
                        game.player.received_item = entity_types::KEY;
                    }
                    ChestState::ChestsOpenCorrectlySoFar => {
                        // Sfx::play(successJingle) — dropped.
                        game.player.received_item = entity_types::HAPPY_FACE;
                        return;
                    }
                    ChestState::ChestsOpenedWrong => {
                        game.player.received_item = entity_types::SAD_FACE;
                        // Sfx::play(playerDamage) — dropped.
                        game.player.entity.health =
                            (game.player.entity.health as i16 - 1).max(0) as i8;
                        let player_copy = game.player.entity;
                        let chest_copy = game.entities[chest_index];
                        game.player.entity.bounce_back(&player_copy, &chest_copy);
                        game.close_all_chests();
                        return;
                    }
                }
            } else {
                game.player.received_item = chest.health as EntityType;
            }

            let received_item = game.player.received_item;

            if received_item == entity_types::BOMB {
                game.player.num_bombs = 3;
            }

            if received_item == entity_types::SWORD {
                save.has_sword = 1;
                // toast(gotSword) — deferred to the rendering phase.
            }

            if (entity_types::BOOMERANG..=entity_types::BOMB).contains(&received_item)
                || received_item == entity_types::RING
            {
                save.num_acquired_items += 1;
                game.player.b_button_entity_type = received_item;
                // toast(toasts[receivedItem - BOOMERANG]) — deferred.
            }

            if received_item == entity_types::HEART {
                save.total_health += 1;
                game.player.entity.health = save.total_health;
                // toast(gotHeartContainer) — deferred.
            }

            if received_item == entity_types::KEY {
                save.num_keys[save.current_dungeon as usize] += 1;
                // toast(gotKey) — deferred.
            }

            if received_item == entity_types::BOSS_KEY {
                save.boss_keys[save.current_dungeon as usize] += 1;
                // toast(gotBossKey) — deferred.
            }

            // Sfx::play(successJingle) — dropped.
            game.set_current_room_triggered(save);
            // toast(...) — deferred to the rendering phase (port phase
            // 7), same reasoning as every `Sfx::play` call above.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_player_is_positioned_and_unarmed() {
        let p = Player::new(10, 20);
        assert_eq!(p.entity.kind, entity_types::PLAYER);
        assert_eq!(p.entity.x, 10);
        assert_eq!(p.entity.y, 20);
        assert_eq!(p.b_button_entity_type, entity_types::UNSET);
    }

    #[test]
    fn reset_equips_boomerang_if_previously_acquired() {
        let mut p = Player::new(0, 0);
        let mut save = ArdyniaSaveData::default();
        save.num_acquired_items = 0;
        p.reset(&save);
        assert_eq!(p.b_button_entity_type, entity_types::UNSET);

        save.num_acquired_items = 1;
        p.reset(&save);
        assert_eq!(p.b_button_entity_type, entity_types::BOOMERANG);
    }

    #[test]
    fn reset_clears_held_entities() {
        let mut p = Player::new(0, 0);
        p.entities[0].kind = entity_types::SWORD;
        p.entities[1].kind = entity_types::BOOMERANG;
        p.reset(&ArdyniaSaveData::default());
        assert_eq!(p.entities[0].kind, entity_types::UNSET);
        assert_eq!(p.entities[1].kind, entity_types::UNSET);
    }

    #[test]
    fn heart_pickup_heals_up_to_total_health() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.total_health = 3;
        game.player.entity.health = 2;
        game.entities[0].kind = entity_types::HEART;

        Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(game.player.entity.health, 3);
        assert_eq!(game.entities[0].kind, entity_types::UNSET);

        // Already at the cap: stays put, doesn't overshoot.
        Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(game.player.entity.health, 3);
    }

    #[test]
    fn damage_bounces_player_and_starts_invuln() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        game.player.entity.health = 3;
        game.entities[0].kind = entity_types::BLOB;
        game.entities[0].damage = 1;

        Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(game.player.entity.health, 2);
        assert_eq!(game.player.entity.took_damage_count, 30);

        // Invulnerable now — a second hit this "frame" doesn't stack.
        Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(game.player.entity.health, 2);
    }

    #[test]
    fn key_pickup_increments_current_dungeons_key_count() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.current_dungeon = 2;
        game.entities[0].kind = entity_types::KEY;

        Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(save.num_keys[2], 1);
        assert_eq!(game.entities[0].kind, entity_types::UNSET);
    }

    #[test]
    fn chest_grants_sword_and_marks_room_triggered() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        game.player.entity.move_to(10, 20, true);
        game.entities[0] = Entity {
            kind: entity_types::CHEST,
            x: 10,
            y: 12, // player.y (20) >= chest.y (12) + 8
            health: entity_types::SWORD as i8,
            current_frame: 0,
            ..Entity::default()
        };

        let result = Player::on_collide(&mut game, 0, &mut save);
        assert_eq!(result, entity_types::UNSET);
        assert_eq!(game.entities[0].current_frame, 1);
        assert_eq!(save.has_sword, 1);
        assert_eq!(game.player.receive_item_count, 60);
    }

    #[test]
    fn wrong_order_chest_pick_damages_and_closes_all_chests() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        game.room_type = RoomType::OpenChestsInRightOrder;
        game.player.entity.health = 3;
        game.player.entity.move_to(10, 20, true);
        // Chest 0 still closed; opening chest 1 first (the one hit,
        // also still closed going in) skips ahead — once
        // `receive_item_from_chest` marks it open, `chestOpeningOrderState`
        // sees a closed chest (0) followed by an open one (1) and
        // reports `ChestsOpenedWrong`.
        game.entities[0] = Entity {
            kind: entity_types::CHEST,
            current_frame: 0,
            ..Entity::default()
        };
        game.entities[1] = Entity {
            kind: entity_types::CHEST,
            x: 10,
            y: 12,
            current_frame: 0,
            ..Entity::default()
        };

        Player::on_collide(&mut game, 1, &mut save);
        assert_eq!(game.player.entity.health, 2);
        // closeAllChests re-closes every chest, including the one just
        // hit.
        assert_eq!(game.entities[1].current_frame, 0);
    }
}
