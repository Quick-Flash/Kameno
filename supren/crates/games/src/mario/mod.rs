/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Super Mario Bros. PICO-8 rebuild from development Lua source.
//!
//! Verified assets, level decoding, title selection and scene rendering.
//! Original cart credits jadelombax. Small/big-player land movement, block/coin
//! actors, powerups, growth pause, stars, powered bricks, and fireballs implemented.
//! Goomba/Koopa variants, shells, moving platforms, and pipe plants match source checkpoints.
//! Player stomps, star kills, shrink/invulnerability, and death motion/timers
//! and checkpoint/game-over/flag reloads implemented. World 1-1/1-2 live spawning, pipes and subareas implemented; other transitions, audio
//! playback, and session integration follow; Mario remains absent from menu.
//! Payload restoration evidence lives beside original source carts.

mod actors;
pub mod audio;
pub mod blocks;
pub mod data;
pub mod game;
pub mod level;
pub mod playback;
pub mod player;
pub mod save;
pub mod session;
pub mod spawn;

pub use game::MarioGame;
