/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Arduventure's persistent extras: a load request queued for the next
/// session init. Unlike the other save-slot games, the full slots array
/// isn't kept resident here — it round-trips through the live session (see
/// `take_pending_arduventure_saves`), so this only holds the pending load.
pub(super) struct ArduventurePersist {
    pub(super) pending_load: Option<ArduventureSaveSlots>,
}

impl ArduventurePersist {
    pub(super) fn new() -> Self {
        Self { pending_load: None }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Arduventure via the GamePlugin trait.
    pub(super) fn arduventure_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Arduventure(game)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(game, &gc);
        changed
    }

    /// Builds a fresh Arduventure session for `ensure_session`.
    pub(super) fn build_arduventure_session(&mut self) -> GameSession {
        let mut game = ArduventureGame::new();
        game.reset();
        if let Some(slots) = self.ardu.pending_load {
            game.set_loaded_saves(slots);
        }
        GameSession::Arduventure(game)
    }

    /// Advances Arduventure one tick — called from `update()` while
    /// `GamePlay` is showing. Arduventure's own in-game menu has a "quit"
    /// option (no separate pause page); its `GamePlugin::tick` emits
    /// `GameRequest::Quit` for it, same as Celeste's title/pause menus do
    /// for `GameRequest::Quit`/`OpenSaveUi`.
    pub(super) fn tick_arduventure(&mut self, now_ms: u64) {
        let Some(GameSession::Arduventure(game)) = self.session.as_mut() else {
            return;
        };
        let (_, req) = GamePlugin::tick(game, now_ms);
        if matches!(req, GameRequest::Quit) {
            self.session = None;
            self.menu_system.goto_page(MenuState::Games);
        }
    }

    /// Blits the 128×64 mono framebuffer into the display's raw RGB565
    /// bytes at 2× scale with 4px crop per side. No pause menu —
    /// Arduventure has no `GamePause` state to draw here at all.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_arduventure_raw<
        D: DrawTarget<Color = Rgb565> + page_celeste::RawPixelBytes,
    >(
        &mut self,
        fbuf: &mut D,
        current_page: MenuState,
        back_idx: usize,
        needs_full_repaint: bool,
        dirty_rows: &mut Option<(i32, i32)>,
    ) {
        if !matches!(current_page, MenuState::GamePlay) {
            return;
        }
        let Some(GameSession::Arduventure(game)) = self.session.as_mut() else {
            return;
        };
        game.draw();
        let native_dirty = game.dirty_native_row_range(back_idx);
        let stride_px = fbuf.width_px();
        let dst = fbuf.as_mut_rgb565_bytes();
        let p = page_ardu::blit_params();
        let fg = Rgb565::WHITE.into_storage().to_be_bytes();
        let bg = Rgb565::BLACK.into_storage().to_be_bytes();
        game.blit_to_rgb565(dst, stride_px, p.origin_x, p.origin_y, p.scale, fg, bg);
        game.needs_full = false;

        // Shrink the transmitted band to just the rows that actually
        // changed instead of the full game viewport computed above —
        // full-page changes (dialogue opening, entering a menu) still
        // send everything, but the common case (idle animation ticks, a
        // couple of tiles) sends far less, which also shrinks the window
        // during which an in-flight SPI write can race the panel's own
        // scanout and tear.
        if !needs_full_repaint && let Some((r0, r1)) = native_dirty {
            union_band(
                dirty_rows,
                (
                    p.origin_y + r0 as i32 * p.scale,
                    p.origin_y + r1 as i32 * p.scale,
                ),
            );
        }
    }
}
