/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core `Game` data and the entity-array-wide query/action methods that
//! individual entities' `onCollide`/`update` bodies call through the
//! original's `extern Game game;` global — verbatim port of the
//! corresponding pieces of `src/game.h`/`src/game.cpp`.
//!
//! Grew beyond entity-only data in phase 6 (state machine + collision
//! detection): the room-transition bookkeeping (`next_room_x/y`,
//! `teleport_transition_count`, …) and the `detectEntityCollisions`
//! dispatch now live in `super::dispatch`.  `Game` still owns all the
//! core gameplay data while `ArdyniaSession` (the host-integration
//! layer) owns `Game` + save data + the update/render FSM.
//!
//! ardynia:src/game.h ardynia:src/game.cpp

use super::entities::nemesis::NemesisMode;
use super::entity::Entity;
use super::entity_types::{self, EntityType};
use super::map::{TileDef, TileRoom};
use super::player::Player;
use super::state::ArdyniaSaveData;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

/// ardynia:src/game.h:12 MAX_ENTITIES
pub const MAX_ENTITIES: usize = 8;
/// ardynia:src/game.cpp:17-18 ROOM_WIDTH_PX/ROOM_HEIGHT_PX
pub const ROOM_WIDTH_PX: i16 = super::entity::WIDTH - 16;
pub const ROOM_HEIGHT_PX: i16 = super::entity::HEIGHT;

/// A room's "clear condition" mechanic, as read back from an entity's
/// misc field — see `entity_types`' `NORMAL`..`LAST_TORCH_OPENS_DOORS`
/// constants (kept as plain `u8` there, not this enum, so map-data call
/// sites read identically to the source). This is the typed form
/// `Game::roomType`/`RoomType` uses once decoded.
///
/// ardynia:src/entityTypes.h:62 enum RoomType
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum RoomType {
    Normal = 0,
    SlamShut = 1,
    LastEnemyHasKey = 2,
    LastEnemyHasHeartContainer = 3,
    LastEnemyHasBossKey = 4,
    ThreeSwitchesOneBoomerang = 5,
    OpenChestsInRightOrder = 6,
    LastTorchOpensDoors = 7,
}

impl RoomType {
    #[no_panic]
    pub fn from_raw(raw: u8) -> RoomType {
        use RoomType::*;
        match raw {
            1 => SlamShut,
            2 => LastEnemyHasKey,
            3 => LastEnemyHasHeartContainer,
            4 => LastEnemyHasBossKey,
            5 => ThreeSwitchesOneBoomerang,
            6 => OpenChestsInRightOrder,
            7 => LastTorchOpensDoors,
            _ => Normal,
        }
    }
}

/// ardynia:src/game.h:18 ChestState
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChestState {
    AllChestsOpenCorrectly,
    ChestsOpenCorrectlySoFar,
    ChestsOpenedWrong,
}

/// Core game data — entity arrays, tile room, room-transition
/// bookkeeping, and all the state the update/render loop needs.
pub struct Game {
    pub player: Player,
    pub entities: [Entity; MAX_ENTITIES],
    pub tile_room: TileRoom,
    pub room_type: RoomType,
    pub is_boss_room: bool,
    /// The original reaches for `Arduino.h`'s global `random()`
    /// directly wherever it needs it (Blob/Bat/BlobMother/Nemesis
    /// movement, `Entity::onCollide`'s item-drop roll) — this port
    /// needs somewhere to own the generator instead. See
    /// `super::rng`'s doc comment for why this is the same xorshift64
    /// generator Tetris/Snake/UncleWorm/2048 already use, not a new
    /// implementation.
    pub rng: XorShift64,
    /// The boss's FSM state and its detached sword sub-entity — file-
    /// scope `static` state in the original (`Nemesis::mode`/
    /// `Nemesis::sword`), pulled in here for the same reason as every
    /// other field on this struct. See `entities::nemesis`'s doc
    /// comment.
    pub nemesis_mode: NemesisMode,
    pub nemesis_sword: Entity,

    // ── State-machine / room-transition bookkeeping (phase 6) ────
    /// Destination room for the next room or teleport transition.
    /// ardynia:src/game.h:30-31
    pub next_room_x: u8,
    pub next_room_y: u8,
    /// Delay frames before boss-room action starts.
    /// ardynia:src/game.h:32 bossDelayCount
    pub boss_delay_count: u8,
    /// Pixel counter for the scrolling room transition.
    /// ardynia:src/game.h:33 roomTransitionCount
    pub room_transition_count: u8,
    /// First frame of a room transition — triggers the "next room"
    /// load. ardynia:src/game.h:34 firstRoomTransitionFrame
    pub first_room_transition_frame: bool,
    /// Pixel counter for the cross-fade teleport transition.
    /// ardynia:src/game.h:35 teleportTransitionCount
    pub teleport_transition_count: u8,
    /// Current map's width in rooms (7 for overworld, 8 for dungeons).
    /// ardynia:src/game.h:36 mapWidthInRooms
    pub map_width_in_rooms: u8,
    /// Frames the A button has been held — at 50, open the in-game
    /// menu. ardynia:src/game.cpp:534
    pub hold_a_count: u8,
    /// Countdown for how long the toast message stays visible.
    /// ardynia:src/game.h:39 toastCount
    pub toast_count: u8,
    /// Which string slice to display as the current toast.
    /// ardynia:src/game.h:40 toastString
    pub toast_string: &'static [u8],
}

impl Default for Game {
    #[no_panic]
    fn default() -> Self {
        Game {
            player: Player::new(
                super::entity::WIDTH / 2 - 4,
                super::entity::HEIGHT as i8 / 2 - 4,
            ),
            entities: [Entity::default(); MAX_ENTITIES],
            tile_room: TileRoom::default(),
            room_type: RoomType::Normal,
            is_boss_room: false,
            // Real seeding (from uptime) happens at session construction
            // — port phase 6. Arbitrary fixed seed here just needs to be
            // non-zero (`XorShift64::new` already ORs in 1).
            rng: XorShift64::new(0),
            nemesis_mode: NemesisMode::default(),
            nemesis_sword: Entity::default(),
            next_room_x: 0,
            next_room_y: 0,
            boss_delay_count: 0,
            room_transition_count: 0,
            first_room_transition_frame: false,
            teleport_transition_count: 0,
            map_width_in_rooms: 7,
            hold_a_count: 0,
            toast_count: 0,
            toast_string: &[0xFF],
        }
    }
}

impl Game {
    /// Populate a template-fresh entity in place — the port's
    /// equivalent of `loadEntity()` (`src/loadEntity.cpp`), now that
    /// `ENTITY_TEMPLATES` exists. `UNSET` leaves the entity untouched,
    /// matching the original's early return.
    #[no_panic]
    pub fn load_entity(entity: &mut Entity, kind: EntityType) {
        if kind == entity_types::UNSET {
            return;
        }
        let Some(entity_kind) = super::entity::EntityKind::from_raw(kind) else {
            return;
        };
        let tpl = entity_kind.template();
        *entity = Entity {
            kind,
            current_frame: 0,
            mirror: 0,
            took_damage_count: 0,
            stun_count: 0,
            prev_x: 0,
            prev_y: 0,
            vx: 0,
            vy: 0,
            width: tpl.width,
            height: tpl.height,
            tiles: tpl.tiles,
            health: tpl.health,
            damage: tpl.damage,
            duration: tpl.duration,
            needs_mask: tpl.needs_mask,
            // Position/direction are spawn-site concerns, not part of
            // the template — preserved from before the reset in the
            // original (uninitialized garbage there; here, whatever the
            // slot held), matching call sites that always set position
            // right after loading.
            x: entity.x,
            y: entity.y,
            dir: entity.dir,
            death_count: 0,
        };
    }

    /// Find a free (`UNSET`) slot in `entities[]`, populate it as
    /// `entity_type`, and position it at `spawner`'s location. Returns
    /// `None` if `entity_type` is `UNSET` or there's no free slot (the
    /// original returns `-1` for both).
    ///
    /// ardynia:src/game.cpp:316 Game::spawnNewEntity
    #[no_panic]
    pub fn spawn_new_entity(&mut self, entity_type: EntityType, spawner: &Entity) -> Option<usize> {
        if entity_type == entity_types::UNSET {
            return None;
        }

        let slot = self
            .entities
            .iter()
            .position(|e| e.kind == entity_types::UNSET)?;

        if slot >= self.entities.len() {
            return None;
        }
        Self::load_entity(&mut self.entities[slot], entity_type);
        self.entities[slot].x = spawner.x;
        self.entities[slot].y = spawner.y;

        Some(slot)
    }

    /// Mark the current room triggered so its one-time event (chest
    /// opened, key taken, enemy room cleared, ...) never re-fires. The
    /// common call site entity behaviors reach for.
    ///
    /// ardynia:src/state.cpp:42 State::setCurrentRoomTriggered
    #[no_panic]
    pub fn set_current_room_triggered(&self, save: &mut ArdyniaSaveData) {
        let room_index = self
            .tile_room
            .get_room_index(self.tile_room.x, self.tile_room.y);
        save.set_triggered(room_index);
    }

    /// ardynia:src/game.cpp:449 Game::removeAllTriggerDoors
    #[no_panic]
    pub fn remove_all_trigger_doors(&mut self) {
        for e in &mut self.entities {
            if e.kind == entity_types::TRIGGER_DOOR {
                e.kind = entity_types::UNSET;
            }
        }
    }

    /// `tile_room_offset = None` means "the current room" (the
    /// original's sentinel `255`).
    ///
    /// ardynia:src/game.cpp:457 Game::emergeAllBridges
    #[no_panic]
    pub fn emerge_all_bridges(&mut self, tile_room_offset: Option<usize>) {
        let offset = tile_room_offset.unwrap_or(self.tile_room.current_room_offset);

        for e in &self.entities {
            if e.kind == entity_types::SUNKEN_BRIDGE {
                self.tile_room
                    .set_tile_at(e.x as u8, e.y as u8, offset, TileDef::Ladder);
            }
        }
    }

    /// ardynia:src/game.cpp:818 Game::chestOpeningOrderState
    #[no_panic]
    pub fn chest_opening_order_state(&self) -> ChestState {
        let mut found_closed_chest = false;
        let mut chest_count = 0u8;
        let mut open_chest_count = 0u8;

        for e in &self.entities {
            if e.kind == entity_types::CHEST {
                let this_chest_is_open = e.current_frame == 1;

                if this_chest_is_open && found_closed_chest {
                    return ChestState::ChestsOpenedWrong;
                }

                found_closed_chest = found_closed_chest || !this_chest_is_open;
                chest_count += 1;
                open_chest_count += this_chest_is_open as u8;
            }
        }

        if open_chest_count == chest_count {
            ChestState::AllChestsOpenCorrectly
        } else {
            ChestState::ChestsOpenCorrectlySoFar
        }
    }

    /// ardynia:src/game.cpp:844 Game::closeAllChests
    #[no_panic]
    pub fn close_all_chests(&mut self) {
        for e in &mut self.entities {
            if e.kind == entity_types::CHEST {
                e.current_frame = 0;
            }
        }
    }

    /// ardynia:src/game.cpp:852 Game::setAllSwitches
    #[no_panic]
    pub fn set_all_switches(&mut self, triggered: super::entity::MirrorMode) {
        for e in &mut self.entities {
            if e.kind == entity_types::SWITCH {
                e.mirror = triggered;
            }
        }
    }

    /// ardynia:src/game.cpp:860 Game::areAllSwitchesTriggered
    #[no_panic]
    pub fn are_all_switches_triggered(&self) -> bool {
        !self
            .entities
            .iter()
            .any(|e| e.kind == entity_types::SWITCH && e.mirror == 0)
    }

    /// ardynia:src/game.cpp:870 Game::areAllTorchesLit
    #[no_panic]
    pub fn are_all_torches_lit(&self) -> bool {
        !self
            .entities
            .iter()
            .any(|e| e.kind == entity_types::TORCH && e.health == 1)
    }

    /// ardynia:src/game.cpp:880 Game::spawnChest
    #[no_panic]
    pub fn spawn_chest(&mut self, contained_item: EntityType) {
        let player_entity = self.player.entity;
        let Some(slot) = self.spawn_new_entity(entity_types::CHEST, &player_entity) else {
            return;
        };
        self.entities[slot].x = ROOM_WIDTH_PX / 2 - 8;
        self.entities[slot].y = (ROOM_HEIGHT_PX / 2 - 4) as i8;
        self.entities[slot].health = contained_item as i8;
    }

    /// ardynia:src/game.cpp:899 Game::toast
    #[no_panic]
    pub fn toast(&mut self, str: &'static [u8]) {
        self.toast_string = str;
        self.toast_count = 130;
    }

    /// ardynia:src/game.cpp:887 Game::countEntities
    #[no_panic]
    pub fn count_entities(&self, entity_type: EntityType) -> u8 {
        self.entities
            .iter()
            .filter(|e| e.kind == entity_type)
            .count() as u8
    }

    /// Load a room's entities from its raw def stream — the per-type
    /// special handling the map engine phase deliberately deferred
    /// (teleporter dest lookup, already-triggered removal, room-type
    /// resolution). `room_index` is local to whichever map is active
    /// (caller applies any overworld/dungeon offset via `save`).
    ///
    /// ardynia:src/game.cpp:340 Game::loadEntitiesInRoom
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn load_entities_in_room(
        &mut self,
        room_def: &[u8],
        door_defs: &[u8],
        room_index: u8,
        tile_room_offset: usize,
        save: &mut ArdyniaSaveData,
    ) {
        let room_is_triggered = save.is_triggered(room_index, true);

        self.room_type = RoomType::Normal;
        let mut is_defeated_slam_shut_room = false;
        self.is_boss_room = false;

        let num_entities_in_room = room_def.first().copied().unwrap_or(0) as usize;

        for (i, def) in super::map::decode_room_entities(room_def).enumerate() {
            let Some(current) = self.entities.get_mut(i) else {
                break;
            };
            Self::load_entity(current, def.entity_type);
            current.x = def.x as i16;
            current.y = def.y as i8;

            // ardynia:src/entityTypes.h "isBossRoom = type is in
            // (SNAKE, TELEPORTER) exclusive range" — GIANT_BAT(11),
            // BLOB_MOTHER(12), NEMESIS(13).
            self.is_boss_room = self.is_boss_room
                || (def.entity_type > entity_types::SNAKE
                    && def.entity_type < entity_types::TELEPORTER);

            if def.entity_type == entity_types::TRIGGER_DOOR && def.misc != 0 {
                current.width = 8;
                current.height = 16;
            } else if def.entity_type == entity_types::TELEPORTER {
                // Reuse prevX/prevY for destX/destY for doors.
                current.prev_x = door_defs[def.misc as usize * 2] as i16;
                current.prev_y = door_defs[def.misc as usize * 2 + 1] as i8;
            } else if def.entity_type == entity_types::SECRET_WALL && room_is_triggered {
                current.health = 0;
                current.tiles = None;
                self.tile_room.set_tile_at(
                    current.x as u8,
                    current.y as u8,
                    tile_room_offset,
                    TileDef::Blank,
                );
            } else if def.entity_type == entity_types::CHEST {
                current.health = def.misc as i8;
                if room_is_triggered {
                    current.current_frame = 1;
                }
            } else if def.entity_type == entity_types::POT {
                if !room_is_triggered {
                    current.health = def.misc as i8;
                }
            } else if (def.entity_type == entity_types::LOCK
                || def.entity_type == entity_types::KEY)
                && room_is_triggered
            {
                current.kind = entity_types::UNSET;
            } else if def.misc > 0 {
                self.room_type = RoomType::from_raw(def.misc);

                if self.room_type == RoomType::SlamShut && room_is_triggered {
                    current.kind = entity_types::UNSET;
                    self.room_type = RoomType::Normal;
                    is_defeated_slam_shut_room = true;
                } else if matches!(
                    self.room_type,
                    RoomType::LastEnemyHasKey
                        | RoomType::LastEnemyHasBossKey
                        | RoomType::LastEnemyHasHeartContainer
                ) && room_is_triggered
                {
                    self.room_type = RoomType::Normal;
                    Self::load_entity(current, entity_types::CHEST);
                    current.current_frame = 1;
                    current.x = ROOM_WIDTH_PX / 2 - 8;
                    current.y = (ROOM_HEIGHT_PX / 2 - 4) as i8;
                }
            }
        }

        for e in self.entities.iter_mut().skip(num_entities_in_room) {
            e.kind = entity_types::UNSET;
        }

        self.nemesis_sword.kind = entity_types::UNSET;

        if is_defeated_slam_shut_room {
            self.remove_all_trigger_doors();
        }

        if self.room_type == RoomType::ThreeSwitchesOneBoomerang && room_is_triggered {
            self.room_type = RoomType::Normal;
            self.set_all_switches(1);
        }

        if self.is_boss_room {
            if room_is_triggered {
                self.emerge_all_bridges(Some(tile_room_offset));
            } else {
                self.player.audio.play(super::audio::Effect::BossRoar);
                self.boss_delay_count = 100;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_new_entity_uses_first_free_slot() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::BLOB;
        let spawner = Entity {
            x: 10,
            y: 20,
            ..Entity::default()
        };
        let slot = game
            .spawn_new_entity(entity_types::HEART, &spawner)
            .unwrap();
        assert_eq!(slot, 1);
        assert_eq!(game.entities[1].kind, entity_types::HEART);
        assert_eq!(game.entities[1].x, 10);
        assert_eq!(game.entities[1].y, 20);
    }

    #[test]
    fn spawn_new_entity_fails_when_full() {
        let mut game = Game::default();
        for e in &mut game.entities {
            e.kind = entity_types::BLOB;
        }
        assert_eq!(
            game.spawn_new_entity(entity_types::HEART, &Entity::default()),
            None
        );
    }

    #[test]
    fn remove_all_trigger_doors_clears_only_doors() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::TRIGGER_DOOR;
        game.entities[1].kind = entity_types::BLOB;
        game.remove_all_trigger_doors();
        assert_eq!(game.entities[0].kind, entity_types::UNSET);
        assert_eq!(game.entities[1].kind, entity_types::BLOB);
    }

    #[test]
    fn switches_triggered_state() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::SWITCH;
        game.entities[0].mirror = 0;
        game.entities[1].kind = entity_types::SWITCH;
        game.entities[1].mirror = super::super::entity::MIRROR_HORIZONTAL;
        assert!(!game.are_all_switches_triggered());
        game.set_all_switches(super::super::entity::MIRROR_HORIZONTAL);
        assert!(game.are_all_switches_triggered());
    }

    #[test]
    fn chest_opening_order_detects_wrong_order() {
        // Chests must be opened in order (index 0, then 1, ...) —
        // opening index 1 while index 0 is still closed skips ahead,
        // which is the violation `chestOpeningOrderState` detects.
        let mut game = Game::default();
        game.entities[0].kind = entity_types::CHEST;
        game.entities[0].current_frame = 0; // still closed
        game.entities[1].kind = entity_types::CHEST;
        game.entities[1].current_frame = 1; // opened out of order
        assert_eq!(
            game.chest_opening_order_state(),
            ChestState::ChestsOpenedWrong
        );
    }

    #[test]
    fn chest_opening_order_all_correct() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::CHEST;
        game.entities[0].current_frame = 1;
        game.entities[1].kind = entity_types::CHEST;
        game.entities[1].current_frame = 1;
        assert_eq!(
            game.chest_opening_order_state(),
            ChestState::AllChestsOpenCorrectly
        );
    }

    #[test]
    fn load_entities_in_room_decodes_overworld_room_0_0() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        game.load_entities_in_room(
            &super::super::overworld_data::OVERWORLD_ROOM_0_0,
            &super::super::overworld_data::OVERWORLD_TELEPORTERS,
            0,
            0,
            &mut save,
        );
        assert_eq!(game.entities[0].kind, entity_types::SECRET_WALL);
        assert_eq!(game.entities[1].kind, entity_types::TELEPORTER);
        // Teleporter's misc=2 indexes into OVERWORLD_TELEPORTERS pair 2:
        // (4, 2) per the source data.
        assert_eq!(game.entities[1].prev_x, 4);
        assert_eq!(game.entities[1].prev_y, 2);
        // Remaining slots cleared.
        for e in &game.entities[2..] {
            assert_eq!(e.kind, entity_types::UNSET);
        }
    }

    #[test]
    fn reloading_a_triggered_secret_wall_room_clears_its_sprite() {
        // Regression: revisiting a room whose secret wall was already
        // blown up must clear `tiles` (not just `health`) — otherwise the
        // wall sprite keeps drawing over the now-blanked background tile,
        // even though it's no longer solid (health == 0).
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.set_triggered(game.tile_room.get_room_index(0, 0));

        game.load_entities_in_room(
            &super::super::overworld_data::OVERWORLD_ROOM_0_0,
            &super::super::overworld_data::OVERWORLD_TELEPORTERS,
            0,
            0,
            &mut save,
        );

        assert_eq!(game.entities[0].kind, entity_types::SECRET_WALL);
        assert_eq!(game.entities[0].health, 0);
        assert!(game.entities[0].tiles.is_none());
        assert_eq!(game.tile_room.get_tile_at(16, 16), TileDef::Blank);
    }
}
