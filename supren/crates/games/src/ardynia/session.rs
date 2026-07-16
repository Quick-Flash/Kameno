/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Ardynia lifecycle — stub for now (port phase 1). The
//! real state machine (title/play/menu/game-over), map, and entities land
//! in later phases; this only wires the game into `GamesHost` so it
//! compiles and appears in the games list. `back` quits back to the games
//! list in the meantime.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::GameControls;

/// Only resident while Ardynia is the active game.
#[derive(Default)]
pub struct ArdyniaLive {}

impl ArdyniaLive {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_frozen(&self) -> bool {
        false
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        0
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let request = if c.back == ButtonAction::Pressed {
            HostRequest::Quit
        } else {
            HostRequest::None
        };
        UpdateOutput {
            redraw: false,
            request,
        }
    }

    pub fn tick(&mut self, _now_ms: u64) -> HostRequest {
        HostRequest::None
    }
}
