/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player struct — verbatim port of `src/entities/player.h`'s fields,
//! `update`/`useSword`/`bButtonAction`/`onCollide`/`receiveItemFromChest`.
//!
//! The original `Player : public Entity` holds a `Game*` back-pointer
//! and reads buttons via the global `Arduboy2` object.  This port
//! passes `&mut Game`/`&GameControls` into whichever method needs them
//! instead of storing pointers.
//!
//! ardynia:src/entities/player.h ardynia:src/entities/player.cpp

use super::entity::{Entity, HEIGHT, WIDTH};
use super::entity_types::{self, EntityType};
use super::game::{ChestState, Game, RoomType};
use super::state::ArdyniaSaveData;
use crate::input::ButtonAction;
use crate::input::GameControls;
use supren_no_panic::no_panic;

pub const MAX_PLAYER_ENTITIES: usize = 2;
pub const MAX_BOMB_COUNT: u8 = 6;

/// ardynia:src/entities/player.cpp:15
const PLAYER_VELOCITY: i16 = 2;

/// ardynia:src/entities/player.h:13 class Player
pub struct Player {
    pub audio: super::audio::Audio,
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
    #[no_panic]
    pub fn new(px: i16, py: i8) -> Self {
        let mut entity = Entity {
            kind: entity_types::PLAYER,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        entity.move_to(px, py, true);

        Player {
            audio: super::audio::Audio::default(),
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
    #[no_panic]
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

    /// ardynia:src/entities/player.cpp:38 Player::useSword
    #[no_panic]
    pub fn use_sword(&mut self, save: &ArdyniaSaveData) {
        if save.has_sword == 0 || self.entities[0].kind != entity_types::UNSET {
            return;
        }
        Game::load_entity(&mut self.entities[0], entity_types::SWORD);
        self.audio.play(super::audio::Effect::Sword);
    }

    /// ardynia:src/entities/player.cpp:47 Player::bButtonAction
    #[no_panic]
    pub fn b_button_action(&mut self) {
        if self.entities[1].kind != entity_types::UNSET
            || self.b_button_entity_type == entity_types::UNSET
        {
            return;
        }

        if self.b_button_entity_type == entity_types::BOMB {
            if self.num_bombs == 0 {
                return;
            }
            self.num_bombs -= 1;
        }

        let entity_to_load = if self.b_button_entity_type == entity_types::RING {
            entity_types::PROJECTILE
        } else {
            self.b_button_entity_type
        };

        Game::load_entity(&mut self.entities[1], entity_to_load);

        if self.b_button_entity_type == entity_types::BOMB {
            // Hint that this is an active bomb, not an item drop.
            self.entities[1].health = 1;
            self.entities[1].x = self.entity.x;
            self.entities[1].y = self.entity.y - 4;
        }
    }

    /// ardynia:src/entities/player.cpp:127 Player::update
    ///
    /// Button mapping: d-pad movement uses `raw` (held-down) state;
    /// sword (`a`) and B-item (`b`) use edge-triggered `Pressed`.
    /// The session remaps physical Supren buttons before calling.
    #[no_panic]
    pub fn update(&mut self, controls: &GameControls, save: &ArdyniaSaveData) -> EntityType {
        if self.entity.took_damage_count > 0 {
            self.entity.took_damage_count -= 1;
        }

        if self.receive_item_count > 0 {
            self.receive_item_count -= 1;
            return entity_types::UNSET;
        }

        let mut new_x = self.entity.x;
        let mut new_y = self.entity.y as i16;

        if controls.raw.down {
            new_y += PLAYER_VELOCITY;
        }
        if controls.raw.up {
            new_y -= PLAYER_VELOCITY;
        }
        if controls.raw.left {
            new_x -= PLAYER_VELOCITY;
        }
        if controls.raw.right {
            new_x += PLAYER_VELOCITY;
        }

        if controls.a == ButtonAction::Pressed {
            self.use_sword(save);
        }
        if controls.b == ButtonAction::Pressed {
            self.b_button_action();
        }

        self.moved_this_frame = false;
        let attacking_with_sword = self.entities[0].kind == entity_types::SWORD;

        if !attacking_with_sword && (new_x != self.entity.x || new_y as i8 != self.entity.y) {
            self.moved_this_frame = true;
            self.entity.move_to(new_x, new_y as i8, false);
        }

        entity_types::UNSET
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
    #[no_panic]
    pub fn on_collide(
        game: &mut Game,
        other_index: usize,
        save: &mut ArdyniaSaveData,
    ) -> EntityType {
        if other_index >= game.entities.len() {
            return entity_types::UNSET;
        }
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
            game.player.audio.play(super::audio::Effect::PlayerDamage);
            game.player.entity.took_damage_count = 30;
        }

        if game.entities[other_index].kind == entity_types::HEART {
            game.entities[other_index].kind = entity_types::UNSET;
            game.player.entity.health =
                ((game.player.entity.health as i16 + 1).min(save.total_health as i16)) as i8;
            game.player.audio.play(super::audio::Effect::PickUpItem);
        }

        if game.entities[other_index].kind == entity_types::BOMB {
            game.entities[other_index].kind = entity_types::UNSET;
            game.player.num_bombs = game.player.num_bombs.saturating_add(3).min(MAX_BOMB_COUNT);
            game.player.audio.play(super::audio::Effect::PickUpItem);
        }

        if game.entities[other_index].kind == entity_types::KEY {
            game.entities[other_index].kind = entity_types::UNSET;
            if let Some(keys) = save.num_keys.get_mut(save.current_dungeon as usize) {
                *keys += 1;
            }
            game.set_current_room_triggered(save);
            game.player.audio.play(super::audio::Effect::SuccessJingle);
        }

        entity_types::UNSET
    }

    /// ardynia:src/entities/player.cpp:220 Player::receiveItemFromChest
    #[no_panic]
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
                        game.player.audio.play(super::audio::Effect::SuccessJingle);
                        game.player.received_item = entity_types::HAPPY_FACE;
                        return;
                    }
                    ChestState::ChestsOpenedWrong => {
                        game.player.received_item = entity_types::SAD_FACE;
                        game.player.audio.play(super::audio::Effect::PlayerDamage);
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
                if let Some(keys) = save.num_keys.get_mut(save.current_dungeon as usize) {
                    *keys += 1;
                }
                // toast(gotKey) — deferred.
            }

            if received_item == entity_types::BOSS_KEY {
                if let Some(keys) = save.boss_keys.get_mut(save.current_dungeon as usize) {
                    *keys += 1;
                }
                // toast(gotBossKey) — deferred.
            }

            game.player.audio.play(super::audio::Effect::SuccessJingle);
            game.set_current_room_triggered(save);
            // toast(...) — deferred to the rendering phase.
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

    fn make_controls() -> GameControls {
        GameControls {
            up: ButtonAction::None,
            down: ButtonAction::None,
            left: ButtonAction::None,
            right: ButtonAction::None,
            a: ButtonAction::None,
            b: ButtonAction::None,
            x: ButtonAction::None,
            y: ButtonAction::None,
            center: ButtonAction::None,
            start: ButtonAction::None,
            back: ButtonAction::None,
            encoder: crate::input::EncoderAction::None,
            raw: crate::input::RawButtons::default(),
            now_ms: 0,
        }
    }

    #[test]
    fn use_sword_requires_has_sword() {
        let mut p = Player::new(10, 10);
        let save = ArdyniaSaveData::default(); // has_sword == 0
        p.use_sword(&save);
        assert_eq!(p.entities[0].kind, entity_types::UNSET);

        let mut save2 = ArdyniaSaveData::default();
        save2.has_sword = 1;
        p.use_sword(&save2);
        assert_eq!(p.entities[0].kind, entity_types::SWORD);
    }

    #[test]
    fn use_sword_wont_overwrite_active_sword() {
        let mut p = Player::new(10, 10);
        let mut save = ArdyniaSaveData::default();
        save.has_sword = 1;
        p.use_sword(&save);
        assert_eq!(p.entities[0].kind, entity_types::SWORD);
        p.entities[0].duration = 5;
        // Calling again while sword is active should be a no-op.
        p.use_sword(&save);
        assert_eq!(p.entities[0].duration, 5);
    }

    #[test]
    fn b_button_bomb_consumes_ammo() {
        let mut p = Player::new(10, 10);
        p.b_button_entity_type = entity_types::BOMB;
        p.num_bombs = 2;
        p.b_button_action();
        assert_eq!(p.num_bombs, 1);
        assert_eq!(p.entities[1].kind, entity_types::BOMB);
        assert_eq!(p.entities[1].health, 1); // active-bomb hint
    }

    #[test]
    fn b_button_no_bombs_no_spawn() {
        let mut p = Player::new(10, 10);
        p.b_button_entity_type = entity_types::BOMB;
        p.num_bombs = 0;
        p.b_button_action();
        assert_eq!(p.entities[1].kind, entity_types::UNSET);
    }

    #[test]
    fn b_button_ring_spawns_projectile() {
        let mut p = Player::new(10, 10);
        p.b_button_entity_type = entity_types::RING;
        p.b_button_action();
        assert_eq!(p.entities[1].kind, entity_types::PROJECTILE);
    }

    #[test]
    fn update_moves_player_with_dpad() {
        let mut p = Player::new(50, 30);
        let save = ArdyniaSaveData::default();
        let mut c = make_controls();
        c.raw.right = true;
        c.raw.down = true;
        p.update(&c, &save);
        assert!(p.moved_this_frame);
        assert_eq!(p.entity.x, 52); // 50 + 2
        assert_eq!(p.entity.y, 32); // 30 + 2
    }

    #[test]
    fn update_blocks_movement_while_sword_active() {
        let mut p = Player::new(50, 30);
        let mut save = ArdyniaSaveData::default();
        save.has_sword = 1;
        let mut c = make_controls();
        c.a = ButtonAction::Pressed;
        c.raw.right = true;
        p.update(&c, &save);
        // Sword should be spawned but movement blocked.
        assert_eq!(p.entities[0].kind, entity_types::SWORD);
        assert!(!p.moved_this_frame);
        assert_eq!(p.entity.x, 50);
    }

    #[test]
    fn update_damage_count_ticks_down() {
        let mut p = Player::new(50, 30);
        let save = ArdyniaSaveData::default();
        p.entity.took_damage_count = 5;
        p.update(&make_controls(), &save);
        assert_eq!(p.entity.took_damage_count, 4);
    }

    #[test]
    fn update_receive_item_blocks_movement() {
        let mut p = Player::new(50, 30);
        let save = ArdyniaSaveData::default();
        p.receive_item_count = 3;
        let mut c = make_controls();
        c.raw.right = true;
        p.update(&c, &save);
        assert_eq!(p.receive_item_count, 2);
        assert_eq!(p.entity.x, 50); // didn't move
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
