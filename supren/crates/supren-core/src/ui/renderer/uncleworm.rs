/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Uncle Worm's persistent extras: player-chosen options.
pub(super) struct UncleWormPersist {
    pub(super) options: Persisted<UncleWormOptions>,
}

impl UncleWormPersist {
    pub(super) fn new() -> Self {
        Self {
            options: Persisted::new(),
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Uncle Worm steering via the GamePlugin trait.
    pub(super) fn worm_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::UncleWorm(g)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(g, &gc);
        changed
    }

    /// Builds a fresh Uncle Worm session for `ensure_session`.
    pub(super) fn build_uncleworm_session(&mut self, now_ms: u64) -> GameSession {
        let ctx = SessionContext { now_ms };
        GameSession::UncleWorm(UncleWorm::new_session(ctx, &self.worm.options.val))
    }
}

/// Renders Uncle Worm's `GamePlay` frame — full redraw or an incremental
/// head/tail step, based on the frame-stamp delta since last drawn (also
/// forces full on a level change). A free function — see
/// `snake::render_snake_gameplay` for why.
pub(super) fn render_uncleworm_gameplay<D: DrawTarget<Color = Rgb565>>(
    session: &mut Option<GameSession>,
    ui: &mut Ui<'_, D, Rgb565>,
    needs_full_repaint: bool,
    best: u32,
) {
    let Some(GameSession::UncleWorm(s)) = session.as_mut() else {
        return;
    };
    let stamp = s.stamp();
    let delta = stamp.wrapping_sub(s.redraw.prev_stamp);
    if needs_full_repaint || s.redraw.needs_full || s.level != s.prev_level || delta > 1 {
        page_worm::render(ui, s, best);
        s.redraw.needs_full = false;
    } else if delta == 1 {
        let cleared = (s.len == s.redraw.prev_len).then_some(s.redraw.prev_tail);
        page_worm::render_step(ui, s, cleared, s.prev_apple, s.prev_complete, best);
    }
    s.redraw.prev_tail = s.segment(s.len - 1);
    s.redraw.prev_len = s.len;
    s.redraw.prev_stamp = stamp;
    s.prev_level = s.level;
    s.prev_apple = s.apple();
    s.prev_complete = s.lvl_complete;
}
