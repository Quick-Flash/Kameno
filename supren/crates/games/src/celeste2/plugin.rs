/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Celeste Classic 2.
//!
//! Same pattern as Celeste 1: self-managed PICO-8 game with its own title
//! screen, pause overlay, and save/load slots. `handle_input` covers
//! active-gameplay button latching only; title/pause menu cursor nav lives
//! on `Celeste2Game` itself (`title_input`/`pause_input`, not part of this
//! trait). `is_frozen`/`visual_key`/`take_game_over_score` are all trivial.
//! Session init, tick, and the save-slot picker stay in the renderer
//! because they need `Pico8State` and flash-backed storage.

use crate::GameId;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::Celeste2Game;

impl CoreGame for Celeste2Game {
    const ID: GameId = GameId::Celeste2;
    type Options = ();

    #[no_panic]
    fn new_session(_ctx: SessionContext, _opts: &()) -> Self {
        // Celeste 2 needs a seed (Instant::now) and pico8 init + optional
        // checkpoint load — session creation stays in the renderer.
        Celeste2Game::new(0)
    }

    #[inline(never)]
    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Gameplay button latching — same PICO-8 layout as Celeste 1,
        // applied to `Pico8` next tick (see `renderer.rs`'s `update()`).
        // Title/pause/save UI input stays in the renderer — see
        // `title_input`/`pause_input`.
        let btns = c.raw.pico8_bits();
        let changed = self.buttons != btns;
        self.buttons = btns;
        (changed, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        // Celeste 2 tick needs pico8 state — stays in the renderer.
        (false, GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 55)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
