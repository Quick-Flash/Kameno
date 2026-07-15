/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Snake's persistent extras: player-chosen options.
pub(super) struct SnakePersist {
    pub(super) options: Persisted<SnakeOptions>,
}

impl SnakePersist {
    pub(super) fn new() -> Self {
        Self {
            options: Persisted::new(),
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Snake steering via the GamePlugin trait.
    pub(super) fn snake_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Snake(s)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(s, &gc);
        changed
    }

    /// Builds a fresh Snake session for `ensure_session`.
    pub(super) fn build_snake_session(&mut self, now_ms: u64) -> GameSession {
        let ctx = SessionContext { now_ms };
        GameSession::Snake(Snake::new_session(ctx, &self.snake.options.val))
    }
}

/// Renders Snake's `GamePlay` frame — full redraw or an incremental
/// head/tail step, based on the frame-stamp delta since last drawn. A free
/// function (not a `UiRenderer` method): the caller's `ui` already holds an
/// immutable borrow of `self` (via `back_page_ws`), so it's passed
/// `&mut self.session` directly rather than through a `&mut self` call.
pub(super) fn render_snake_gameplay<D: DrawTarget<Color = Rgb565>>(
    session: &mut Option<GameSession>,
    ui: &mut Ui<'_, D, Rgb565>,
    needs_full_repaint: bool,
    best: u32,
) {
    let Some(GameSession::Snake(s)) = session.as_mut() else {
        return;
    };
    let stamp = s.stamp();
    let delta = stamp.wrapping_sub(s.redraw.prev_stamp);
    if needs_full_repaint || s.redraw.needs_full || delta > 1 {
        page_snake::render(ui, s, best);
        s.redraw.needs_full = false;
    } else if delta == 1 {
        let cleared = (s.len == s.redraw.prev_len).then_some(s.redraw.prev_tail);
        page_snake::render_step(ui, s, cleared, best);
    }
    s.redraw.prev_tail = s.segment(s.len - 1);
    s.redraw.prev_len = s.len;
    s.redraw.prev_stamp = stamp;
}
