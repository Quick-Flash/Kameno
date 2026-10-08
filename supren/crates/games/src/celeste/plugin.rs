/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Celeste Classic.
//!
//! Celeste is a self-managed PICO-8 game: it has its own title screen, pause
//! overlay, and save/load slots. `handle_input` here covers active-gameplay
//! button latching only; title/pause menu cursor nav lives on `CelesteGame`
//! itself (`title_input`/`pause_input`, not part of this trait — a
//! different calling context). `is_frozen`/`visual_key`/
//! `take_game_over_score` are all trivial (Celeste never ends). Session
//! init, tick, and the save-slot picker stay in the renderer because they
//! need the `Pico8State` subsystem and flash-backed storage that live
//! outside `CelesteGame`.

use crate::GameId;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::CelesteGame;

impl CoreGame for CelesteGame {
    const ID: GameId = GameId::Celeste;
    type Options = ();

    #[no_panic]
    fn new_session(_ctx: SessionContext, _opts: &()) -> Self {
        // Celeste needs a seed (Instant::now) and pico8 init + optional
        // checkpoint load — session creation stays in the renderer.
        CelesteGame::new(0)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Gameplay button latching (d-pad + A jump + B dash), applied to
        // `Pico8` next tick (see `renderer.rs`'s `update()`). Title/pause/
        // save UI input stays in the renderer (framework navigation) — see
        // `title_input`/`pause_input`.
        let btns = c.raw.pico8_bits();
        let changed = self.buttons != btns;
        self.buttons = btns;
        (changed, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        // Celeste tick needs pico8 state (set_buttons_raw + advance with
        // Pico8Screen) — stays in the renderer's update() match arm.
        (false, GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 58)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
