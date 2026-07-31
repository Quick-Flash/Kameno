/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Proc macro infrastructure for game registration.
//!
//! `define_games!` generates `GameId`, `ActiveGame`, `PersistedGames`,
//! `PendingGameData`, flash key constants, storage size constants,
//! `GAME_LOAD_TABLE`, and all `GamesHost` dispatch methods from a single
//! declarative list of `Name: LiveType` pairs.
//!
//! # Syntax
//!
//! ```rust,ignore
//! define_games! {
//!     base_key: 0x4000,
//!     Snake:        crate::snake::session::SnakeLive,
//!     Tetris:       crate::tetris::lifecycle::TetrisLive,
//!     // ... one line per game
//! }
//! ```
//!
//! Each `LiveType` must implement `GamePlugin`. The macro uses
//! `<LiveType as GamePlugin>::Options/Scores/Save` in generated code;
//! keys for `()` types are allocated but never written to flash.

use proc_macro::TokenStream;

mod define_games;

/// See the crate-level documentation for full syntax and generated output.
#[proc_macro]
pub fn define_games(input: TokenStream) -> TokenStream {
    define_games::expand(input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
