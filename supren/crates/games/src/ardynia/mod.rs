/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Ardynia — a faithful 1:1 Rust port of the Zelda/Link's-Awakening-style
//! Arduboy action-adventure by city41 (https://github.com/city41/ardynia).
//!
//! The game is a top-down action-adventure: an overworld connects to five
//! dungeons, each built from 16px-tile rooms with enemies, puzzles
//! (switches, chest ordering, torches), locked doors, and a boss fight.
//! The player fights with a sword plus one equippable item (boomerang,
//! bomb, or a magic ring/projectile), collecting hearts/keys/bomb ammo
//! along the way.
//!
//! Original: 128×64 monochrome at 60 fps, with a 16px HUD sidebar carved
//! out of the 128px width (112×64 play area). Map data, entity
//! templates/behaviors, and the core `Game` data are ported; the game
//! state machine (collision detection, room transitions), rendering,
//! and save/flash wiring land in later phases — entering this game
//! currently just shows a blank cleared screen.

pub mod dispatch;
pub mod dungeons_data;
pub mod entities;
pub mod entity;
pub mod entity_types;
pub mod game;
pub mod map;
pub mod overworld_data;
pub mod player;
pub mod render;
pub mod rng;
#[cfg(feature = "render")]
pub mod session;
pub mod sprites;
pub mod state;
pub mod strings;
