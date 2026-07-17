/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! **TEMPORARY PLACEHOLDER.** The real `dispatch.rs` was written in an
//! earlier session on another machine but was never `git add`ed there
//! before committing (`git log --all` shows no commit, on any branch,
//! ever touching this path) — only `mod.rs`'s two `pub mod` lines made it
//! into the repo. This stand-in exists solely so `session.rs` (which
//! already calls these three functions) type-checks and the workspace
//! compiles again; it runs no real entity-update or collision logic.
//!
//! Replace this file wholesale with the recovered/rebuilt version. See
//! `ARDYNIA_PORT_PLAN.md` §7 for what the real dispatch layer needs to do
//! (match-based `EntityKind` routing over `game.entities[]`/
//! `game.player.entities[]`, the generic stun-count/death-poof/
//! `ITEM_DROP` wrapper).

use super::entity_types::{self, EntityType};
use super::game::Game;
use super::state::ArdyniaSaveData;

/// Stub — always reports "nothing spawned/changed".
#[allow(unused_variables, clippy::missing_const_for_fn)]
pub fn update_player_entity(game: &mut Game, slot: usize, frame: u8) -> EntityType {
    entity_types::UNSET
}

/// Stub — always reports "nothing spawned/changed".
#[allow(unused_variables, clippy::missing_const_for_fn)]
pub fn update_game_entity(
    game: &mut Game,
    index: usize,
    frame: u8,
    save: &ArdyniaSaveData,
) -> EntityType {
    entity_types::UNSET
}

/// Stub — always reports "no teleport triggered".
#[allow(unused_variables, clippy::missing_const_for_fn)]
pub fn detect_entity_collisions(game: &mut Game, save: &mut ArdyniaSaveData) -> bool {
    false
}
