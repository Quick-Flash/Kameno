/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Function-by-function port of Lazy Devs' PICO-8 `pico checkmate`.
//!
//! Port order follows cart order: board/engine first, then update state,
//! drawing, and CPU search. No gameplay rules are rewritten or simplified.

pub mod data;
pub mod engine;
pub mod game;
pub mod live;
pub mod render;
pub mod search;

pub use live::PicoCheckmateLive;
