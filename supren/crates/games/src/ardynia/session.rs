/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Ardynia lifecycle — the Rust equivalent of the
//! original's `Game::update`/`Game::render` function-pointer state
//! machine, wired into `GamesHost` via `ArdyniaLive`.
//!
//! States: Title → Play ↔ Menu / RoomTransition / TeleportTransition
//!                      → GameOver → Title / Play.
//!
//! Rendering is deferred to port phase 7 — this file drives the *logic*
//! side (state transitions, entity updates, collision detection, room
//! transitions).
//!
//! ardynia:src/game.cpp (updateLogo, updateTitle, updatePlay,
//!   updateMenu, updateRoomTransition, updateTeleportTransition,
//!   updateGameOver, loadSave, goToNextRoom, push, pop, update, render)

use super::dispatch;
use super::dungeons_data;
use super::entity_types::{self, EntityType};
use super::game::{Game, MAX_ENTITIES, ROOM_HEIGHT_PX, ROOM_WIDTH_PX, RoomType};
use super::overworld_data;
use super::player::MAX_PLAYER_ENTITIES;
use super::render::Renderer;
use super::state::ArdyniaSaveData;
use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::input::GameControls;
use supren_no_panic::no_panic;

// ── Constants ────────────────────────────────────────────────────────

/// ardynia:src/game.cpp:16
const ROOM_TRANSITION_VELOCITY: u8 = 2;

/// ardynia:src/game.cpp:19
const FINAL_BOSS_ROOM: u8 = 59;

/// Title-screen menu rows.
const PLAY_GAME: u8 = 0;
#[allow(dead_code)]
const SFX_ON_OFF: u8 = 1;
const DELETE_SAVE: u8 = 2;

/// Starting room (x, y) per dungeon index (0 = overworld).
/// ardynia:src/game.cpp:25 startingRooms
const STARTING_ROOMS: [(u8, u8); 4] = [
    (1, 2), // overworld
    (0, 7), // dungeon 1
    (3, 7), // dungeon 2
    (6, 0), // dungeon 3
];

const OVERWORLD_WIDTH_IN_ROOMS: u8 = 7;
const DUNGEONS_WIDTH_IN_ROOMS: u8 = 8;

// ── State enum ───────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SessionState {
    Title,
    Play,
    Menu,
    RoomTransition,
    TeleportTransition,
    GameOver,
}

/// Which map set is active.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MapKind {
    Overworld,
    Dungeons,
}

// ── Session ──────────────────────────────────────────────────────────

/// Only resident while Ardynia is the active game.
pub struct ArdyniaLive {
    pub game: Game,
    pub save: ArdyniaSaveData,
    pub renderer: Renderer,
    state: SessionState,
    prev_state: SessionState,
    pending_state: Option<SessionState>,
    /// Render state — lags `state` by one frame, matching the original
    /// where `nextRender` is applied at the end of `render()`, not
    /// `update()`.  Captured at the start of `advance_one_frame()`.
    draw_state: SessionState,
    frame: u8,
    title_row: u8,
    map_kind: MapKind,
    swap_rooms: bool,
    last_room_was_lit: bool,
    /// In-game menu state (chosen item row).
    menu_row: u8,
    menu_chosen_item: EntityType,
    /// Set when `save` has been mutated and needs to be persisted.
    save_dirty: bool,
    /// Buffered controls from the latest `handle_input` call.
    latest_controls: GameControls,
    /// Monotonic counter incremented every `tick`, used for `visual_key`.
    tick_count: u64,
    /// Deadline for the next 60 Hz simulation frame (see `tick`).
    next_tick_ms: Option<u64>,
    /// Guards against double-buffer rendering ticking entity counters
    /// more than once per simulation frame.  Reset in `advance_one_frame`,
    /// set `true` after the first `draw` ticks the counters.
    render_counters_ticked: bool,
}

impl ArdyniaLive {
    #[no_panic]
    pub fn new(save: &ArdyniaSaveData, seed: u64) -> Self {
        let game = Game {
            rng: crate::rng::XorShift64::new(seed),
            ..Game::default()
        };
        let mut live = ArdyniaLive {
            game,
            save: *save,
            renderer: Renderer::default(),
            state: SessionState::Title,
            prev_state: SessionState::Title,
            pending_state: None,
            draw_state: SessionState::Title,
            frame: 1,
            title_row: 0,
            map_kind: MapKind::Overworld,
            swap_rooms: false,
            last_room_was_lit: false,
            menu_row: 0,
            menu_chosen_item: entity_types::UNSET,
            save_dirty: false,
            latest_controls: GameControls::default(),
            tick_count: 0,
            next_tick_ms: None,
            render_counters_ticked: false,
        };
        live.load_save(false);
        live
    }

    /// Drains the pending save (if the save data was mutated since the
    /// last drain). Returns the current save data for the host to
    /// persist to flash.
    #[no_panic]
    pub fn take_pending_save(&mut self) -> Option<ArdyniaSaveData> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.save)
        } else {
            None
        }
    }

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.tick_count
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }

        // Buffer the latest controls; game logic runs in tick().
        self.latest_controls = *c;

        UpdateOutput {
            redraw: true,
            request: HostRequest::None,
        }
    }

    /// Monotonic frame counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.tick_count as u32
    }

    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        // Fixed 60 Hz simulation rate, independent of display refresh.
        const FRAME_MS: u64 = 16; // ~60 Hz

        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            self.advance_one_frame();
        }
        self.next_tick_ms = Some(deadline);

        HostRequest::None
    }

    /// Runs exactly one simulation frame.
    #[no_panic]
    fn advance_one_frame(&mut self) {
        // Apply deferred room swap from the previous frame's state
        // transition — deferred so both double-buffer draws see the
        // pre-swap offsets, matching the original where swapRooms runs
        // at the end of render().
        if self.swap_rooms {
            self.game.tile_room.swap_rooms();
            self.swap_rooms = false;
        }

        // Capture the render state BEFORE any pending state change is
        // applied.  The original applies nextRender at the end of
        // render(), so the render on the push/pop frame still uses the
        // OLD renderer.
        self.draw_state = self.state;

        self.tick_count = self.tick_count.wrapping_add(1);
        self.frame += 1;
        if self.frame == 61 {
            self.frame = 1;
        }
        self.render_counters_ticked = false;

        let c = self.latest_controls;
        // Runs exactly one of these six handlers per call, but without a
        // real call boundary they all inline together into this function
        // regardless — each is marked `#[inline(never)]` at its
        // definition. See docs/stack-budget.md.
        match self.state {
            SessionState::Title => self.update_title(&c),
            SessionState::Play => self.update_play(&c),
            SessionState::Menu => self.update_menu(&c),
            SessionState::RoomTransition => self.update_room_transition(),
            SessionState::TeleportTransition => self.update_teleport_transition(),
            SessionState::GameOver => self.update_game_over(&c),
        }

        // Clear edge-triggered button actions after processing so they
        // don't repeat on the next tick.  Level-triggered state (`raw`)
        // is kept — it reflects physical button-down state.
        self.latest_controls.clear_events();

        // Apply pending state transition (push/pop).
        // swap_rooms is NOT applied here — it is deferred to the start
        // of the next advance_one_frame() so the current frame's draw()
        // still sees pre-swap offsets.
        if let Some(next) = self.pending_state.take() {
            self.prev_state = self.state;
            self.state = next;
        }
    }

    // ── Push / pop ───────────────────────────────────────────────────

    /// ardynia:src/game.cpp:79 Game::push
    #[no_panic]
    fn push(&mut self, new_state: SessionState) {
        self.pending_state = Some(new_state);
    }

    /// ardynia:src/game.cpp:87 Game::pop
    #[no_panic]
    fn pop(&mut self) {
        self.pending_state = Some(self.prev_state);
    }

    // ── Map helpers ──────────────────────────────────────────────────

    #[no_panic]
    fn entity_def_for_room(&self, rx: u8, ry: u8) -> &'static [u8] {
        match self.map_kind {
            MapKind::Overworld => room_defs(&overworld_data::OVERWORLD_ENTITY_DEFS, rx, ry),
            MapKind::Dungeons => room_defs(&dungeons_data::DUNGEONS_ENTITY_DEFS, rx, ry),
        }
    }

    #[no_panic]
    fn door_defs(&self) -> &'static [u8] {
        match self.map_kind {
            MapKind::Overworld => &overworld_data::OVERWORLD_TELEPORTERS,
            MapKind::Dungeons => &dungeons_data::DUNGEONS_TELEPORTERS,
        }
    }

    // ── loadSave ─────────────────────────────────────────────────────

    /// ardynia:src/game.cpp:39 Game::loadSave
    #[no_panic]
    fn load_save(&mut self, straight_to_play: bool) {
        // State::load() — in the original, this reads from EEPROM.
        // In this port, save data is loaded externally and passed in.
        // For now, start with defaults (new game).

        let dungeon = self.save.current_dungeon;
        if dungeon == 0 || dungeon > 3 {
            self.save.current_dungeon = 0;
            self.game.tile_room.map = &overworld_data::OVERWORLD_MAP;
            self.map_kind = MapKind::Overworld;
            self.game.map_width_in_rooms = OVERWORLD_WIDTH_IN_ROOMS;
        } else {
            self.game.tile_room.map = &dungeons_data::DUNGEONS_MAP;
            self.map_kind = MapKind::Dungeons;
            self.game.map_width_in_rooms = DUNGEONS_WIDTH_IN_ROOMS;
        }

        let idx = (dungeon as usize).min(3);
        let (sx, sy) = STARTING_ROOMS[idx];
        self.game.tile_room.x = sx;
        self.game.tile_room.y = sy;

        self.game
            .tile_room
            .load_room(sx, sy, self.game.tile_room.current_room_offset);

        let room_def = self.entity_def_for_room(sx, sy);
        let door_defs = self.door_defs();
        let room_index = self.game.tile_room.get_room_index(sx, sy);
        let offset = self.game.tile_room.current_room_offset;
        self.game
            .load_entities_in_room(room_def, door_defs, room_index, offset, &mut self.save);

        self.game.player.reset(&self.save);

        if straight_to_play {
            self.state = SessionState::Play;
        } else {
            self.title_row = 0;
            self.state = SessionState::Title;
        }

        self.save.visit_room(sx, sy, self.game.map_width_in_rooms);
    }

    // ── updateTitle ──────────────────────────────────────────────────

    /// ardynia:src/game.cpp:479 Game::updateTitle
    #[inline(never)]
    #[no_panic]
    fn update_title(&mut self, c: &GameControls) {
        if c.a == ButtonAction::Pressed {
            if self.title_row == PLAY_GAME {
                self.load_save(false);
                self.push(SessionState::Play);
            } else if self.title_row == DELETE_SAVE {
                self.title_row = 0;
                self.save = ArdyniaSaveData::default();
                self.save_dirty = true; // State::clearEEPROM()
            }
            if self.title_row == SFX_ON_OFF {
                self.game.player.audio.toggle();
            }
        }

        let max_rows: u8 = if self.save.has_user_saved() { 2 } else { 1 };

        if c.menu_previous() && self.title_row > 0 {
            self.title_row -= 1;
        } else if c.menu_next() && self.title_row < max_rows {
            self.title_row += 1;
        }
    }

    // ── updatePlay ───────────────────────────────────────────────────

    /// ardynia:src/game.cpp:520 Game::updatePlay
    #[inline(never)]
    #[no_panic]
    fn update_play(&mut self, c: &GameControls) {
        // Final-boss congratulation toast — set every frame so the
        // toast never disappears once the boss is defeated.
        // ardynia:src/game.cpp:521-524
        if self.save.is_triggered(FINAL_BOSS_ROOM, false) {
            self.game.toast_count = 10;
            self.game.toast_string = &super::strings::CONGRATS_STRING;
        }

        // Boss-room delay.
        if self.game.boss_delay_count > 0 {
            self.game.boss_delay_count -= 1;
            return;
        }

        // Hold A for 50 frames → open in-game menu.
        if c.raw.a {
            self.game.hold_a_count += 1;
            if self.game.hold_a_count == 50 {
                if self.game.player.b_button_entity_type != entity_types::UNSET {
                    self.menu_chosen_item = self.game.player.b_button_entity_type;
                    self.menu_row = self.game.player.b_button_entity_type - 1;
                } else {
                    self.menu_row = 0;
                }
                self.push(SessionState::Menu);
                return;
            }
        } else {
            self.game.hold_a_count = 0;
        }

        // Player update (movement + button actions).
        self.game.player.update(c, &self.save);

        // Freeze while the player is showing off a new item.
        if self.game.player.receive_item_count > 0 {
            return;
        }

        // Update player entities (sword/boomerang/bomb slots).
        let frame = self.frame;
        for pe in 0..MAX_PLAYER_ENTITIES {
            let new_entity = dispatch::update_player_entity(&mut self.game, pe, frame);
            if new_entity != entity_types::UNSET {
                Game::load_entity(&mut self.game.player.entities[pe], new_entity);
                self.game.player.entities[pe].x -= 4;
                self.game.player.entities[pe].y -= 4;
            }
        }

        // Snapshot save data before entity updates / collisions / room-
        // clear logic — any of these may call `set_current_room_triggered`
        // (the original's `saveToEEPROM`) or mutate keys/items.
        let save_before = self.save;

        // Update game entities (enemies, items, etc.).
        for e in 0..MAX_ENTITIES {
            let new_entity = dispatch::update_game_entity(&mut self.game, e, frame, &self.save);
            if new_entity != entity_types::UNSET {
                let spawner = self.game.entities[e];
                self.game.spawn_new_entity(new_entity, &spawner);
            }
        }

        // Collision detection.
        let teleport_triggered = dispatch::detect_entity_collisions(&mut self.game, &mut self.save);

        if teleport_triggered {
            self.push(SessionState::TeleportTransition);
        }

        // Room transition: player walked off-screen.
        let px = self.game.player.entity.x;
        let py = self.game.player.entity.y;
        if super::entity::util::is_off_screen(px, py, 0) {
            self.go_to_next_room(px, py);
        }

        // Death.
        if self.game.player.entity.health <= 0 {
            self.title_row = 0;
            self.save_dirty = true; // State::saveToEEPROM()
            self.push(SessionState::GameOver);
        }

        // Room-clear puzzle logic.
        self.check_room_clear_conditions();

        // If any entity/collision/room-clear path mutated save data,
        // mark dirty for flash persistence.
        if self.save != save_before {
            self.save_dirty = true;
        }
    }

    /// The tail of `updatePlay`: checks whether all enemies are defeated
    /// in rooms with clear conditions (SLAM_SHUT, LAST_ENEMY_HAS_*).
    ///
    /// ardynia:src/game.cpp:589-610
    #[no_panic]
    fn check_room_clear_conditions(&mut self) {
        if self.game.room_type <= RoomType::Normal
            || self.game.room_type >= RoomType::ThreeSwitchesOneBoomerang
        {
            return;
        }

        let still_has_enemies = self
            .game
            .entities
            .iter()
            .any(|e| e.kind >= entity_types::BLOB && e.kind <= entity_types::NEMESIS);

        if !still_has_enemies {
            match self.game.room_type {
                RoomType::SlamShut => {
                    self.game.remove_all_trigger_doors();
                    self.game.set_current_room_triggered(&mut self.save);
                }
                RoomType::LastEnemyHasKey => {
                    self.game.spawn_chest(entity_types::KEY);
                }
                RoomType::LastEnemyHasBossKey => {
                    self.game.spawn_chest(entity_types::BOSS_KEY);
                }
                RoomType::LastEnemyHasHeartContainer => {
                    self.game.spawn_chest(entity_types::HEART);
                }
                _ => {}
            }
            self.game.room_type = RoomType::Normal;
        }
    }

    // ── goToNextRoom ─────────────────────────────────────────────────

    /// ardynia:src/game.cpp:283 Game::goToNextRoom
    #[no_panic]
    fn go_to_next_room(&mut self, px: i16, py: i8) {
        let map_width = self.game.tile_room.map_byte(2);
        let map_height = self.game.tile_room.map_byte(3);

        if px < 0 {
            if self.game.tile_room.x == 0 {
                self.game.player.entity.x = 0;
                return;
            }
            self.game.next_room_x = self.game.tile_room.x - 1;
            self.game.next_room_y = self.game.tile_room.y;
            self.game.room_transition_count = ROOM_WIDTH_PX as u8;
        } else if px >= ROOM_WIDTH_PX {
            if self.game.tile_room.x + 1 >= map_width {
                self.game.player.entity.x = ROOM_WIDTH_PX - 1;
                return;
            }
            self.game.next_room_x = self.game.tile_room.x + 1;
            self.game.next_room_y = self.game.tile_room.y;
            self.game.room_transition_count = ROOM_WIDTH_PX as u8;
        } else if py < 0 {
            if self.game.tile_room.y == 0 {
                self.game.player.entity.y = 0;
                return;
            }
            self.game.next_room_x = self.game.tile_room.x;
            self.game.next_room_y = self.game.tile_room.y - 1;
            self.game.room_transition_count = ROOM_HEIGHT_PX as u8;
        } else {
            if self.game.tile_room.y + 1 >= map_height {
                self.game.player.entity.y = (ROOM_HEIGHT_PX - 1) as i8;
                return;
            }
            self.game.next_room_x = self.game.tile_room.x;
            self.game.next_room_y = self.game.tile_room.y + 1;
            self.game.room_transition_count = ROOM_HEIGHT_PX as u8;
        }

        self.last_room_was_lit = self.room_is_lit();

        self.game.tile_room.load_room(
            self.game.next_room_x,
            self.game.next_room_y,
            self.game.tile_room.next_room_offset,
        );

        self.game.first_room_transition_frame = true;

        // Letting toasts span rooms looks weird.
        // ardynia:src/game.cpp:313
        self.game.toast_count = 0;

        self.push(SessionState::RoomTransition);
    }

    // ── updateRoomTransition ─────────────────────────────────────────

    /// ardynia:src/game.cpp:689 Game::updateRoomTransition
    #[inline(never)]
    #[no_panic]
    fn update_room_transition(&mut self) {
        self.game.room_transition_count -= ROOM_TRANSITION_VELOCITY;

        if self.game.first_room_transition_frame {
            self.game.first_room_transition_frame = false;

            let room_def = self.entity_def_for_room(self.game.next_room_x, self.game.next_room_y);
            let door_defs = self.door_defs();
            let room_index = self
                .game
                .tile_room
                .get_room_index(self.game.next_room_x, self.game.next_room_y);
            let offset = self.game.tile_room.next_room_offset;
            self.game.load_entities_in_room(
                room_def,
                door_defs,
                room_index,
                offset,
                &mut self.save,
            );
        }

        if self.game.room_transition_count == 0 {
            self.swap_rooms = true;

            let nrx = self.game.next_room_x;
            let nry = self.game.next_room_y;
            let crx = self.game.tile_room.x;
            let cry = self.game.tile_room.y;

            if nrx < crx {
                let y = self.game.player.entity.y;
                self.game.player.entity.move_to(ROOM_WIDTH_PX, y, true);
            } else if nrx > crx {
                let y = self.game.player.entity.y;
                self.game.player.entity.move_to(0, y, true);
            } else if nry < cry {
                let x = self.game.player.entity.x;
                self.game
                    .player
                    .entity
                    .move_to(x, ROOM_HEIGHT_PX as i8, true);
            } else {
                let x = self.game.player.entity.x;
                self.game.player.entity.move_to(x, 0, true);
            }

            self.game.player.entity.stay_inside(
                4,
                ROOM_WIDTH_PX as u8 - 4,
                4,
                ROOM_HEIGHT_PX as u8 - 4,
            );

            self.game.tile_room.x = nrx;
            self.game.tile_room.y = nry;

            self.save.visit_room(nrx, nry, self.game.map_width_in_rooms);

            // Clear player sub-entities on room change.
            self.game.player.entities[0].kind = entity_types::UNSET;
            self.game.player.entities[1].kind = entity_types::UNSET;

            self.pop();
        }
    }

    // ── updateTeleportTransition ──────────────────────────────────────

    /// ardynia:src/game.cpp:112 Game::updateTeleportTransition
    #[inline(never)]
    #[no_panic]
    fn update_teleport_transition(&mut self) {
        self.game.teleport_transition_count -= 1;

        if self.game.teleport_transition_count == super::entity::WIDTH as u8 / 4 {
            // Switch map.
            self.map_kind = match self.map_kind {
                MapKind::Overworld => MapKind::Dungeons,
                MapKind::Dungeons => MapKind::Overworld,
            };
            self.game.tile_room.map = match self.map_kind {
                MapKind::Overworld => &overworld_data::OVERWORLD_MAP,
                MapKind::Dungeons => &dungeons_data::DUNGEONS_MAP,
            };

            let nrx = self.game.next_room_x;
            let nry = self.game.next_room_y;

            // Determine new current_dungeon.
            if (self.map_kind == MapKind::Dungeons && nrx.is_multiple_of(3))
                || self.map_kind == MapKind::Overworld
            {
                self.save.current_dungeon = if self.save.current_dungeon == 0 {
                    nrx / 3 + 1
                } else {
                    0
                };
            } else {
                // Secret room — dungeon index 4.
                self.save.current_dungeon = 4;
            }

            self.game.map_width_in_rooms = if self.save.is_in_dungeon() {
                DUNGEONS_WIDTH_IN_ROOMS
            } else {
                OVERWORLD_WIDTH_IN_ROOMS
            };

            self.game.tile_room.x = nrx;
            self.game.tile_room.y = nry;

            self.game
                .tile_room
                .load_room(nrx, nry, self.game.tile_room.current_room_offset);

            let room_def = self.entity_def_for_room(nrx, nry);
            let door_defs = self.door_defs();
            let room_index = self.game.tile_room.get_room_index(nrx, nry);
            let offset = self.game.tile_room.current_room_offset;
            self.game.load_entities_in_room(
                room_def,
                door_defs,
                room_index,
                offset,
                &mut self.save,
            );

            self.save.visit_room(nrx, nry, self.game.map_width_in_rooms);

            // Center the player in the destination room.
            self.game.player.entity.move_to(57, 33, true);
            self.game.player.entity.dir = super::entity::Direction::Down;

            // Clear sub-entities.
            self.game.player.entities[0].kind = entity_types::UNSET;
            self.game.player.entities[1].kind = entity_types::UNSET;
        } else if self.game.teleport_transition_count == 0 {
            self.pop();
        }
    }

    // ── updateMenu ───────────────────────────────────────────────────

    /// ardynia:src/game.cpp:668 Game::updateMenu
    #[inline(never)]
    #[no_panic]
    fn update_menu(&mut self, c: &GameControls) {
        // InGameMenu::update — navigate rows.
        let max_rows = self.save.num_acquired_items.max(0) as u8;
        if c.menu_previous() && self.menu_row > 0 {
            self.menu_row -= 1;
        } else if c.menu_next() && self.menu_row < max_rows.saturating_sub(1) {
            self.menu_row += 1;
        }
        self.menu_chosen_item = self.menu_row + 1;

        if c.a == ButtonAction::Pressed {
            self.game.player.b_button_entity_type = self.menu_chosen_item;
            self.game.player.entities[1].kind = entity_types::UNSET;
            self.pop();
        }
    }

    // ── updateGameOver ───────────────────────────────────────────────

    /// ardynia:src/game.cpp:92 Game::updateGameOver
    #[inline(never)]
    #[no_panic]
    fn update_game_over(&mut self, c: &GameControls) {
        if c.menu_previous() {
            self.title_row = 0;
        } else if c.menu_next() {
            self.title_row = 1;
        } else if c.a == ButtonAction::Pressed {
            // row 0 = continue (load save, straight to play)
            // row 1 = quit (load save, go to title)
            self.load_save(self.title_row == 0);
        }
    }

    // ── Room lighting ────────────────────────────────────────────────

    /// ardynia:src/game.cpp:613 Game::roomIsLit
    #[no_panic]
    pub fn room_is_lit(&self) -> bool {
        if self.save.current_dungeon != 3 {
            return true;
        }
        let mut found_torch = false;
        for e in &self.game.entities {
            if e.kind == entity_types::TORCH {
                found_torch = true;
                if e.health == 0 {
                    return true;
                }
            }
        }
        !found_torch
    }

    // ── Rendering ────────────────────────────────────────────────────

    /// Top-level draw: clear the framebuffer, dispatch to the current
    /// state's renderer, then reset translate.
    ///
    /// ardynia:src/game.cpp:787 Game::render
    #[no_panic]
    pub fn draw(&mut self) {
        self.renderer.clear();

        match self.draw_state {
            SessionState::Title => self.render_title(),
            SessionState::Play => self.render_play(),
            SessionState::Menu => self.render_menu(),
            SessionState::RoomTransition => self.render_room_transition(),
            SessionState::TeleportTransition => self.render_teleport_transition(),
            SessionState::GameOver => self.render_game_over(),
        }

        self.renderer.translate_x = 0;
        self.renderer.translate_y = 0;

        // Congrats toast is handled by the normal toast mechanism in
        // render_play / render_room_transition: updatePlay sets
        // toast_count = 10 every frame once the final boss is beaten,
        // so the toast never expires.
    }

    /// Decrement `death_count` and `took_damage_count` exactly as the
    /// original's `Entity::render()` does — called once per entity per
    /// rendered frame, right before the draw logic reads them.
    #[no_panic]
    fn tick_render_counters(e: &mut super::entity::Entity) {
        if e.death_count > 0 {
            e.death_count -= 1;
        }
        if e.kind != entity_types::UNSET && e.took_damage_count > 0 {
            e.took_damage_count -= 1;
        }
    }

    /// ardynia:src/entity.cpp:93 Entity::render
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    fn render_entity(
        &mut self,
        kind: EntityType,
        x: i16,
        y: i8,
        tiles: Option<&[u8]>,
        current_frame: u8,
        mirror: super::entity::MirrorMode,
        needs_mask: bool,
        took_damage_count: u8,
        death_count: u8,
        frame: u8,
    ) {
        use super::render::DrawMode;

        let draw_mode = if self.save.is_in_dungeon() {
            if kind == entity_types::BAT || kind == entity_types::GIANT_BAT {
                DrawMode::Xor
            } else {
                DrawMode::Invert
            }
        } else {
            DrawMode::Normal
        };

        if death_count > 0 {
            self.renderer.draw_plus_mask(
                x,
                y as i16,
                &super::sprites::DEATH_POOF_PLUS_MASK,
                0,
                frame & 1,
                draw_mode,
            );
        }

        if kind == entity_types::UNSET {
            return;
        }

        if took_damage_count > 0 && took_damage_count % 3 == 1 {
            return;
        }

        let Some(tiles) = tiles else { return };

        if needs_mask {
            let is_nemesis = kind == entity_types::NEMESIS;
            let ox: i16 = if is_nemesis { -4 } else { 0 };
            let oy: i16 = if is_nemesis { -8 } else { 0 };
            self.renderer.draw_plus_mask(
                x + ox,
                y as i16 + oy,
                tiles,
                current_frame,
                mirror,
                draw_mode,
            );
        } else {
            self.renderer
                .draw_overwrite(x, y as i16, tiles, current_frame, mirror, draw_mode);
        }
    }

    /// ardynia:src/entities/player.cpp:87 Player::render
    #[no_panic]
    fn render_player(&mut self) {
        use super::entity::{Direction, MIRROR_HORIZONTAL};
        use super::render::DrawMode;
        use super::sprites::{PLAYER_PLUS_MASK, SECONDARY_ITEM_SPRITES};

        let p = &self.game.player;

        if p.entity.took_damage_count > 0 && p.entity.took_damage_count % 3 == 1 {
            return;
        }

        let sprite_index: u8;
        let mirror: super::entity::MirrorMode;

        if p.receive_item_count > 0 {
            sprite_index = 2;
            let item_bmp = SECONDARY_ITEM_SPRITES
                .get(p.received_item as usize)
                .copied()
                .unwrap_or_default();
            let dm: DrawMode = if self.save.is_in_dungeon() {
                DrawMode::Invert
            } else {
                DrawMode::Normal
            };
            self.renderer.draw_plus_mask(
                p.receive_x as i16,
                p.receive_y as i16 - (6 - p.receive_item_count as i16 / 8),
                item_bmp,
                0,
                0,
                dm,
            );
            mirror = 0;
        } else {
            // playerSpriteIndexAndMirror table.
            // LEFT: (0, 4, 0), RIGHT: (0, 4, MH), UP: (2, 5, 0), DOWN: (3, 6, 0)
            const TABLE: [(u8, u8, super::entity::MirrorMode); 4] = [
                (0, 4, 0),                 // LEFT
                (0, 4, MIRROR_HORIZONTAL), // RIGHT
                (2, 5, 0),                 // UP
                (3, 6, 0),                 // DOWN
            ];

            let attacking = p.entities[0].kind == entity_types::SWORD
                || ((p.entities[1].kind == entity_types::BOOMERANG
                    || p.entities[1].kind == entity_types::PROJECTILE)
                    && !p.moved_this_frame);

            let dir_idx = p.entity.dir as usize;
            let (normal, attack, base_mirror) = TABLE[dir_idx.min(3)];
            // C++ logic: spriteIndex = arr[dir*3 + attacking], mirror always = arr[dir*3+2].
            let mut final_si = if attacking { attack } else { normal };
            let final_m;

            if p.moved_this_frame && (self.frame / 6).is_multiple_of(2) {
                if p.entity.dir == Direction::Left || p.entity.dir == Direction::Right {
                    final_si += 1;
                    final_m = base_mirror;
                } else {
                    final_m = MIRROR_HORIZONTAL;
                }
            } else {
                final_m = base_mirror;
            }

            sprite_index = final_si;
            mirror = final_m;
        }

        self.renderer.draw_plus_mask(
            p.entity.x - 4,
            p.entity.y as i16 - 8,
            &PLAYER_PLUS_MASK,
            sprite_index,
            mirror,
            super::render::DrawMode::Normal,
        );
    }

    /// ardynia:src/tileRoom.cpp:69 TileRoom::renderRoom
    #[no_panic]
    fn render_room(&mut self, offset: usize) {
        use super::map::{
            TILE_SIZE, TILES_PER_ROOM, TILES_PER_ROW, TileRenderOp, resolve_tile_render,
        };
        use super::render::DrawMode;
        use super::sprites::MAP_TILES;

        let mut seed: u8 = 0;
        let is_in_dungeon = self.save.is_in_dungeon();

        for ti in 0..TILES_PER_ROOM {
            let tx = (ti % TILES_PER_ROW as usize) as u8;
            let ty = (ti / TILES_PER_ROW as usize) as u8;
            let tile_id = self
                .game
                .tile_room
                .rooms
                .get(offset + ti)
                .copied()
                .unwrap_or(super::map::TileDef::Blank);
            seed = seed.wrapping_add(tile_id as u8 + 1);

            match resolve_tile_render(tile_id, seed, is_in_dungeon) {
                TileRenderOp::Decoration { mirror_seed } => {
                    self.renderer.draw_overwrite(
                        tx as i16 * TILE_SIZE as i16,
                        ty as i16 * TILE_SIZE as i16,
                        &MAP_TILES,
                        8,
                        mirror_seed,
                        DrawMode::Normal,
                    );
                }
                TileRenderOp::Tile {
                    tile,
                    mirror,
                    invert,
                } => {
                    let dm = if invert {
                        DrawMode::Invert
                    } else {
                        DrawMode::Normal
                    };
                    self.renderer.draw_overwrite(
                        tx as i16 * TILE_SIZE as i16,
                        ty as i16 * TILE_SIZE as i16,
                        &MAP_TILES,
                        tile as u8,
                        mirror,
                        dm,
                    );
                }
            }
        }
    }

    /// ardynia:src/hud.cpp:37 Hud::render
    #[no_panic]
    fn render_hud(&mut self) {
        use super::render::DrawMode;
        use super::sprites::*;

        self.renderer.fill_rect(0, 0, 16, 64, 0);

        // Health hearts.
        let health = self.game.player.entity.health;
        let total = self.save.total_health;
        let mut hx: i16 = 1;
        let mut hy: i16 = 1;
        for i in 0..total as u8 {
            let frame = if (i as i8) < health { 0u8 } else { 1u8 };
            self.renderer
                .draw_overwrite(hx, hy, &HEART_DOT_TILES, frame, 0, DrawMode::Normal);
            hx += 4;
            if i == 3 {
                hy += 4;
                hx -= 16;
            }
        }

        // Secondary item.
        if self.game.player.b_button_entity_type != entity_types::UNSET {
            let idx = self.game.player.b_button_entity_type as usize;
            if idx < SECONDARY_ITEM_SPRITES.len() {
                self.renderer.draw_plus_mask(
                    7,
                    15,
                    SECONDARY_ITEM_SPRITES[idx],
                    0,
                    0,
                    DrawMode::Invert,
                );
            }
        }

        // 'B' indicator frame.
        self.renderer
            .draw_overwrite(1, 13, &HUD_B_FRAME_TILES, 0, 0, DrawMode::Normal);

        // Keys.
        let dungeon = self.save.current_dungeon as usize;
        let num_keys = if dungeon < self.save.num_keys.len() {
            self.save.num_keys[dungeon].max(0) as u8
        } else {
            0
        };
        Self::draw_item_count(&mut self.renderer, &KEY_PLUS_MASK, 1, 48, num_keys);

        // Bombs.
        Self::draw_item_count(
            &mut self.renderer,
            &BOMB_PLUS_MASK,
            0,
            30,
            self.game.player.num_bombs,
        );

        // Boss key.
        if dungeon < self.save.boss_keys.len() && self.save.boss_keys[dungeon] != 0 {
            self.renderer
                .draw_plus_mask(0, 23, &BOSS_KEY_PLUS_MASK, 0, 0, DrawMode::Invert);
        }
    }

    /// ardynia:src/hud.cpp:25 Hud::drawItemCount
    #[no_panic]
    fn draw_item_count(r: &mut Renderer, bmp: &[u8], mut x: i16, mut y: i16, count: u8) {
        use super::render::DrawMode;
        for i in 0..count {
            r.draw_plus_mask(x, y, bmp, 0, 0, DrawMode::Invert);
            x += 4;
            if i == 2 {
                y += 8;
                x -= 12;
            }
        }
    }

    /// ardynia:src/game.cpp:905 Game::drawToast
    #[no_panic]
    fn draw_toast(&mut self) {
        let w = super::entity::WIDTH as u8 - 16;
        self.renderer.fill_rect(0, 0, w, 6, 0);
        self.renderer.draw_string(1, 1, self.game.toast_string);
    }

    /// ardynia:src/map.cpp:11 Map::render — minimap for the menu screen.
    #[no_panic]
    fn render_minimap(&mut self) {
        use super::render::DrawMode;
        use super::sprites::SQUARE_ICON_TILES;

        let dungeon = self.save.current_dungeon;
        if dungeon > 3 {
            return;
        }

        self.renderer.draw_string(0, 2, &super::strings::MAP_STRING);

        let mw = self.game.map_width_in_rooms.max(1);
        for room_index in 0..64u8 {
            let ry = room_index / mw;
            let rx = room_index % mw;

            let byte_idx = (room_index >> 3) as usize;
            let bit_mask = 1u8 << (room_index % 8);

            let has_visited = if (dungeon as usize) < self.save.map_states.len()
                && byte_idx < self.save.map_states[dungeon as usize].len()
            {
                self.save.map_states[dungeon as usize][byte_idx] & bit_mask != 0
            } else {
                false
            };

            let frame = if rx == self.game.tile_room.x && ry == self.game.tile_room.y {
                1
            } else if has_visited {
                2
            } else {
                0
            };

            self.renderer.draw_overwrite(
                2 + rx as i16 * 4,
                8 + ry as i16 * 4,
                &SQUARE_ICON_TILES,
                frame,
                0,
                DrawMode::Normal,
            );
        }
    }

    /// ardynia:src/game.cpp:634 Game::renderPlay
    #[no_panic]
    fn render_play(&mut self) {
        let lit = self.room_is_lit();
        let frame = self.frame;

        if lit {
            let offset = self.game.tile_room.current_room_offset;
            self.render_room(offset);
        }

        // Game entities.
        // The original's Entity::render() decrements deathCount and
        // tookDamageCount inline — replicated here at the call site.
        // Guarded by `render_counters_ticked` so double-buffer rendering
        // doesn't decrement twice per simulation frame.
        let should_tick = !self.render_counters_ticked;
        for e in 0..MAX_ENTITIES {
            if lit || self.game.entities[e].kind == entity_types::TORCH {
                if should_tick {
                    Self::tick_render_counters(&mut self.game.entities[e]);
                }
                let ent = self.game.entities[e];
                self.render_entity(
                    ent.kind,
                    ent.x,
                    ent.y,
                    ent.tiles,
                    ent.current_frame,
                    ent.mirror,
                    ent.needs_mask,
                    ent.took_damage_count,
                    ent.death_count,
                    frame,
                );
            }
        }

        // Player.
        self.render_player();

        // Player sub-entities (sword, boomerang, bomb, projectile).
        for pe in 0..MAX_PLAYER_ENTITIES {
            if should_tick {
                Self::tick_render_counters(&mut self.game.player.entities[pe]);
            }
            let ent = self.game.player.entities[pe];
            self.render_entity(
                ent.kind,
                ent.x,
                ent.y,
                ent.tiles,
                ent.current_frame,
                ent.mirror,
                ent.needs_mask,
                ent.took_damage_count,
                ent.death_count,
                frame,
            );
        }

        // Nemesis sword.
        {
            if should_tick {
                Self::tick_render_counters(&mut self.game.nemesis_sword);
            }
            let ns = self.game.nemesis_sword;
            self.render_entity(
                ns.kind,
                ns.x,
                ns.y,
                ns.tiles,
                ns.current_frame,
                ns.mirror,
                ns.needs_mask,
                ns.took_damage_count,
                ns.death_count,
                frame,
            );
        }

        // Toast.
        if self.game.toast_count > 0 {
            if should_tick {
                self.game.toast_count -= 1;
            }
            self.draw_toast();
        }

        self.render_counters_ticked = true;

        // HUD on the right side.
        self.renderer.translate_x = super::entity::WIDTH - 16;
        self.renderer.translate_y = 0;
        self.render_hud();
    }

    /// ardynia:src/game.cpp:504 Game::renderTitle
    #[no_panic]
    fn render_title(&mut self) {
        use super::render::DrawMode;
        use super::sprites::*;
        use super::strings::*;

        self.renderer
            .draw_overwrite(35, 11, &TITLE_TEXT_TILES, 0, 0, DrawMode::Normal);
        self.renderer
            .draw_overwrite(76, 7, &TITLE_KEY_TILES, 0, 0, DrawMode::Normal);

        let label = if self.save.has_user_saved() {
            &CONTINUE_STRING[..]
        } else {
            &NEW_GAME_STRING[..]
        };

        self.renderer.draw_string(42, 42, label);
        self.renderer.draw_string(
            42,
            50,
            if self.game.player.audio.enabled {
                &SFX_ON_STRING
            } else {
                &SFX_OFF_STRING
            },
        );

        if self.save.has_user_saved() {
            self.renderer.draw_string(42, 58, &DELETE_SAVE_STRING);
        }

        self.renderer.draw_overwrite(
            34,
            42 + self.title_row as i16 * 8,
            &SQUARE_ICON_TILES,
            2,
            0,
            DrawMode::Normal,
        );
    }

    /// ardynia:src/game.cpp:102 Game::renderGameOver
    #[no_panic]
    fn render_game_over(&mut self) {
        use super::entity::{HEIGHT, WIDTH};
        use super::render::DrawMode;
        use super::sprites::SQUARE_ICON_TILES;
        use super::strings::*;

        self.renderer.fill_rect(0, 0, WIDTH as u8, HEIGHT as u8, 0);
        self.renderer.draw_string(42, 20, &GAME_OVER_STRING);
        self.renderer.draw_overwrite(
            34,
            42 + self.title_row as i16 * 8,
            &SQUARE_ICON_TILES,
            2,
            0,
            DrawMode::Normal,
        );
        self.renderer.draw_string(42, 42, &CONTINUE_STRING);
        self.renderer
            .draw_string(42, 50, &QUIT_FROM_GAME_OVER_STRING);
    }

    /// ardynia:src/game.cpp:680 Game::renderMenu — in-game equip menu.
    #[no_panic]
    fn render_menu(&mut self) {
        use super::entity::WIDTH;
        use super::render::DrawMode;
        use super::sprites::*;
        use super::strings::*;

        // HUD on the right.
        self.renderer.translate_x = WIDTH - 16;
        self.renderer.translate_y = 0;
        self.render_hud();
        self.renderer.translate_x = 0;

        let x: i16 = 20;

        self.renderer.draw_string(x + 4, 2, &EQUIP_STRING);

        // Sword icon.
        if self.save.has_sword != 0 {
            self.renderer.draw_plus_mask(
                6,
                super::entity::HEIGHT - 20,
                &SWORD_ICON_PLUS_MASK,
                0,
                0,
                DrawMode::Invert,
            );
        }

        // Item rows.
        let num = self.save.num_acquired_items.max(0) as u8;
        for i in 0..num {
            if i == self.menu_row {
                self.renderer.draw_overwrite(
                    x + 4,
                    10 + 15 * i as i16,
                    &HUD_B_FRAME_TILES,
                    0,
                    0,
                    DrawMode::Normal,
                );
            }
            let item_idx = (i + 1) as usize;
            if item_idx < SECONDARY_ITEM_SPRITES.len() {
                self.renderer.draw_plus_mask(
                    x + 10,
                    12 + 15 * i as i16,
                    SECONDARY_ITEM_SPRITES[item_idx],
                    0,
                    0,
                    DrawMode::Invert,
                );
            }
        }

        // Minimap on the right side of the menu.
        self.renderer.translate_x = 68;
        self.renderer.translate_y = 0;
        self.render_minimap();
    }

    /// ardynia:src/game.cpp:727 Game::renderRoomTransition
    #[no_panic]
    fn render_room_transition(&mut self) {
        use super::entity::WIDTH;

        let nrx = self.game.next_room_x;
        let nry = self.game.next_room_y;
        let crx = self.game.tile_room.x;
        let cry = self.game.tile_room.y;
        let count = self.game.room_transition_count as i16;

        let (tx, ty): (i16, i8) = if nrx < crx {
            (ROOM_WIDTH_PX - count, 0)
        } else if nrx > crx {
            (count - ROOM_WIDTH_PX, 0)
        } else if nry < cry {
            (0, (ROOM_HEIGHT_PX - count) as i8)
        } else {
            (0, (count - ROOM_HEIGHT_PX) as i8)
        };

        // Draw current room translated.
        self.renderer.translate_x = tx;
        self.renderer.translate_y = ty;

        if self.last_room_was_lit {
            let offset = self.game.tile_room.current_room_offset;
            self.render_room(offset);
        }

        // Draw next room translated.
        let sign: i16 = if tx < 0 || (ty as i16) < 0 { 1 } else { -1 };
        self.renderer.translate_x = if tx != 0 {
            tx + ROOM_WIDTH_PX * sign
        } else {
            0
        };
        self.renderer.translate_y = if ty != 0 {
            (ty as i16 + ROOM_HEIGHT_PX * sign) as i8
        } else {
            0
        };

        let lit = self.room_is_lit();
        if lit {
            let offset = self.game.tile_room.next_room_offset;
            self.render_room(offset);
        }

        let frame = self.frame;
        let should_tick = !self.render_counters_ticked;
        for e in 0..MAX_ENTITIES {
            if !lit && self.game.entities[e].kind != entity_types::TORCH {
                continue;
            }
            if should_tick {
                Self::tick_render_counters(&mut self.game.entities[e]);
            }
            let ent = self.game.entities[e];
            self.render_entity(
                ent.kind,
                ent.x,
                ent.y,
                ent.tiles,
                ent.current_frame,
                ent.mirror,
                ent.needs_mask,
                ent.took_damage_count,
                ent.death_count,
                frame,
            );
        }

        self.render_counters_ticked = true;

        // Player drawn at the current-room offset.
        self.renderer.translate_x = tx;
        self.renderer.translate_y = ty;
        self.render_player();

        // HUD.
        self.renderer.translate_x = WIDTH - 16;
        self.renderer.translate_y = 0;
        self.render_hud();
    }

    /// ardynia:src/game.cpp:157 Game::renderTeleportTransition
    #[no_panic]
    fn render_teleport_transition(&mut self) {
        self.render_play();

        self.renderer.translate_x = 0;
        self.renderer.translate_y = 0;

        let count = self.game.teleport_transition_count;
        let rect_h: u8 = if count > 32 {
            128u8.wrapping_sub(count.wrapping_mul(2))
        } else {
            count.wrapping_mul(2)
        };

        let rect_w = rect_h.wrapping_mul(2);
        let rect_x = 64u8.wrapping_sub(rect_w / 2);
        let rect_y = 32u8.wrapping_sub(rect_h / 2);

        self.renderer
            .fill_rect(rect_x as i16, rect_y as i16, rect_w, rect_h, 0);
    }
}

/// `defs[ry][rx]`, or no entities outside the table.
#[no_panic]
fn room_defs<const W: usize, const H: usize>(
    defs: &[[&'static [u8]; W]; H],
    rx: u8,
    ry: u8,
) -> &'static [u8] {
    defs.get(ry as usize)
        .and_then(|row| row.get(rx as usize))
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sword_event_reaches_host_and_title_toggle_mutes_it() {
        use super::super::audio::Effect;
        use crate::plugin::{GameAudioEvent, GamePlugin};
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        // Unowned sword must not produce a cue.
        live.game.player.use_sword(&live.save);
        assert_eq!(live.take_audio_event(), None);
        live.save.has_sword = 1;
        live.game.player.use_sword(&live.save);
        assert_eq!(
            live.take_audio_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::Sword))
        );
        assert_eq!(live.take_audio_event(), None);
        live.title_row = SFX_ON_OFF;
        let c = GameControls {
            a: ButtonAction::Pressed,
            ..GameControls::default()
        };
        live.update_title(&c);
        assert_eq!(live.take_audio_event(), Some(GameAudioEvent::StopGameAudio));
        live.game.player.entities[0].kind = entity_types::UNSET;
        live.game.player.use_sword(&live.save);
        assert_eq!(live.take_audio_event(), None);
        live.update_title(&c);
        live.game.player.entities[0].kind = entity_types::UNSET;
        live.game.player.use_sword(&live.save);
        assert_eq!(
            live.take_audio_event(),
            Some(GameAudioEvent::ArdyniaSfx(Effect::Sword))
        );
    }

    #[test]
    fn new_session_starts_at_title() {
        let live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        assert_eq!(live.state, SessionState::Title);
    }

    #[test]
    fn load_save_sets_overworld_for_default_save() {
        let live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        assert_eq!(live.map_kind, MapKind::Overworld);
        assert_eq!(live.game.tile_room.x, 1);
        assert_eq!(live.game.tile_room.y, 2);
        assert_eq!(live.game.map_width_in_rooms, OVERWORLD_WIDTH_IN_ROOMS);
    }

    #[test]
    fn load_save_sets_dungeons_for_dungeon_save() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.save.current_dungeon = 1;
        live.load_save(true);
        assert_eq!(live.map_kind, MapKind::Dungeons);
        assert_eq!(live.game.tile_room.x, 0);
        assert_eq!(live.game.tile_room.y, 7);
        assert_eq!(live.state, SessionState::Play);
    }

    #[test]
    fn title_row_navigates() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        assert_eq!(live.title_row, 0);

        let mut c = make_controls();
        c.down = ButtonAction::Pressed;
        live.update_title(&c);
        assert_eq!(live.title_row, 1);

        c.down = ButtonAction::None;
        c.up = ButtonAction::Pressed;
        live.update_title(&c);
        assert_eq!(live.title_row, 0);
    }

    #[test]
    fn play_game_from_title() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        let mut c = make_controls();
        c.a = ButtonAction::Pressed;
        live.handle_input(&c);
        // handle_input buffers controls; advance_one_frame() runs game logic.
        live.advance_one_frame();
        assert_eq!(live.state, SessionState::Play);
    }

    #[test]
    fn boss_delay_blocks_update() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Play;
        live.game.boss_delay_count = 3;
        let c = make_controls();
        live.update_play(&c);
        assert_eq!(live.game.boss_delay_count, 2);
    }

    #[test]
    fn hold_a_opens_menu() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Play;
        live.save.num_acquired_items = 1;
        live.game.player.b_button_entity_type = entity_types::BOOMERANG;

        let mut c = make_controls();
        c.raw.a = true;
        // Hold for 49 frames — no menu yet.
        for _ in 0..49 {
            live.game.hold_a_count += 1;
        }
        assert_ne!(live.game.hold_a_count, 50);

        // 50th frame triggers the menu push.
        live.update_play(&c);
        assert!(live.pending_state.is_some());
    }

    #[test]
    fn player_death_pushes_game_over() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Play;
        live.game.player.entity.health = 0;
        let c = make_controls();
        live.update_play(&c);
        assert_eq!(live.pending_state, Some(SessionState::GameOver));
    }

    #[test]
    fn game_over_continue_returns_to_play() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::GameOver;
        live.title_row = 0; // continue
        let mut c = make_controls();
        c.a = ButtonAction::Pressed;
        live.update_game_over(&c);
        assert_eq!(live.state, SessionState::Play);
    }

    #[test]
    fn room_is_lit_outside_dungeon_3() {
        let live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        assert!(live.room_is_lit());
    }

    #[test]
    fn menu_selects_item() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Menu;
        live.save.num_acquired_items = 3;
        live.menu_row = 0;

        let mut c = make_controls();
        c.down = ButtonAction::Pressed;
        live.update_menu(&c);
        assert_eq!(live.menu_row, 1);
        assert_eq!(live.menu_chosen_item, 2); // BOMB

        c.down = ButtonAction::None;
        c.a = ButtonAction::Pressed;
        live.update_menu(&c);
        assert_eq!(live.game.player.b_button_entity_type, 2);
    }

    #[test]
    fn room_clear_spawns_chest() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Play;
        live.game.room_type = RoomType::LastEnemyHasKey;
        // No enemies in the room — should spawn a chest with KEY.
        live.check_room_clear_conditions();
        assert_eq!(live.game.room_type, RoomType::Normal);
        let chest_slot = live
            .game
            .entities
            .iter()
            .position(|e| e.kind == entity_types::CHEST);
        assert!(chest_slot.is_some());
    }

    #[test]
    fn player_death_marks_save_dirty() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        live.state = SessionState::Play;
        live.game.player.entity.health = 0;
        assert!(!live.save_dirty);
        let c = make_controls();
        live.update_play(&c);
        assert!(live.save_dirty);
    }

    #[test]
    fn delete_save_marks_dirty() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        // Need has_user_saved() to return true so DELETE_SAVE row is reachable.
        live.save.room_states[0] = 0xFF;
        live.title_row = DELETE_SAVE;
        let mut c = make_controls();
        c.a = ButtonAction::Pressed;
        live.update_title(&c);
        assert!(live.save_dirty);
        assert_eq!(live.save, ArdyniaSaveData::default());
    }

    #[test]
    fn take_pending_save_drains_flag() {
        let mut live = ArdyniaLive::new(&ArdyniaSaveData::default(), 0);
        assert!(live.take_pending_save().is_none());
        live.save_dirty = true;
        let s = live.take_pending_save();
        assert!(s.is_some());
        assert!(!live.save_dirty);
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn new_loads_persisted_save() {
        let mut save = ArdyniaSaveData::default();
        save.current_dungeon = 2;
        save.has_sword = 1;
        let live = ArdyniaLive::new(&save, 0);
        assert_eq!(live.save.has_sword, 1);
        // load_save uses current_dungeon to pick the map.
        assert_eq!(live.map_kind, MapKind::Dungeons);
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
}

impl crate::plugin::GamePlugin for ArdyniaLive {
    const DISPLAY_NAME: &'static str = "Ardynia";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"ARDYNIA",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];

    type Options = ();
    type Scores = ();
    type Save = ArdyniaSaveData;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        ArdyniaLive::new(&data.save, ctx.now_ms)
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = ArdyniaLive::handle_input(self, c);
        if let Some(save) = ArdyniaLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = ArdyniaLive::tick(self, now_ms);
        if let Some(save) = ArdyniaLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        match req {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game.player.audio.take_event()
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        ArdyniaLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        ArdyniaLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        ArdyniaLive::stamp(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = super::render::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    /// Renders the scene into the internal mono framebuffer once per frame;
    /// the per-strip `draw_raw` only blits out of it.
    #[no_panic]
    fn prepare_draw(&mut self) {
        ArdyniaLive::draw(self);
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        mut buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let geo = super::render::fit_geometry(buf.display_w, buf.display_h);
        buf.letterbox(geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);
        self.renderer.blit_to_rows(
            buf.rows,
            geo.blit_origin_x,
            geo.origin_y - buf.window_y0,
            geo.scale,
            crate::plugin::MONO_FG,
            crate::plugin::MONO_BG,
        );
        true
    }
}
