/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

/// Minesweeper's persistent extras: player-chosen options.
pub(super) struct MinesweeperPersist {
    pub(super) options: Persisted<MinesweeperOptions>,
}

impl MinesweeperPersist {
    pub(super) fn new() -> Self {
        Self {
            options: Persisted::new(),
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Post-game input: all directions pan the board (dismissing the
    /// overlay on first move), encoder always zooms, center starts a new
    /// game. Active gameplay (cursor moves, reveal/chord-reveal, flag,
    /// zoom) is mapped via the `GamePlugin` trait (`Minesweeper::
    /// handle_input`) — same as the other standard games.
    pub(super) fn minesweeper_input(&mut self, c: UIControls) -> bool {
        let pressed =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);

        let Some(GameSession::Minesweeper(m)) = self.session.as_mut() else {
            return false;
        };

        if m.game_over || m.won {
            // Encoder always zooms in post-game.
            if c.encoder == EncoderAction::ClockwiseDetent {
                return m.zoom_in();
            }
            if c.encoder == EncoderAction::CounterClockwiseDetent {
                return m.zoom_out();
            }
            // All four d-pad directions pan the board; first move dismisses the overlay.
            // (Exit via center-hold → global nav menu, or center tap → new game.)
            let moved = if pressed(c.up) {
                m.move_cursor(0, -1)
            } else if pressed(c.down) {
                m.move_cursor(0, 1)
            } else if pressed(c.left) {
                m.move_cursor(-1, 0)
            } else if pressed(c.right) {
                m.move_cursor(1, 0)
            } else {
                false
            };
            if moved {
                if !m.post_game_moved {
                    m.needs_full = true; // dismiss overlay → full repaint
                }
                m.post_game_moved = true;
                return true;
            }
            // Center = start a new game.
            if c.center == ButtonAction::Pressed {
                self.session = None;
                return true;
            }
            return false;
        }

        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(m, &gc);
        changed
    }

    /// Builds a fresh Minesweeper session for `ensure_session`.
    pub(super) fn build_minesweeper_session(&mut self, now_ms: u64) -> GameSession {
        let ctx = SessionContext { now_ms };
        GameSession::Minesweeper(Minesweeper::new_session(ctx, &self.ms.options.val))
    }
}

/// Renders Minesweeper's `GamePlay` frame — a full redraw when the board
/// changed (or forced), otherwise just the HUD/flag/cursor cells that
/// actually moved, unioning each into `dirty_rows`. A free function — see
/// `snake::render_snake_gameplay` for why.
pub(super) fn render_minesweeper_gameplay<D: DrawTarget<Color = Rgb565>>(
    session: &mut Option<GameSession>,
    ui: &mut Ui<'_, D, Rgb565>,
    needs_full_repaint: bool,
    dirty_rows: &mut Option<(i32, i32)>,
) {
    let Some(GameSession::Minesweeper(m)) = session.as_mut() else {
        return;
    };
    let now_ms = Instant::now().as_millis();
    let timer_s = if !m.game_over && !m.won {
        now_ms / 1000
    } else {
        0
    };
    let board_stamp = m.stamp;
    let flag_stamp = m.flag_stamp;
    let do_full = needs_full_repaint || m.needs_full || board_stamp != m.prev_board_stamp;
    if do_full {
        page_ms::render(ui, m, now_ms, !m.post_game_moved);
        m.needs_full = false;
        m.prev_timer_s = timer_s;
        m.prev_flag_stamp = flag_stamp;
        *dirty_rows = Some((0, DISPLAY_HEIGHT));
    } else {
        let timer_changed = timer_s != m.prev_timer_s;
        let flag_changed = flag_stamp != m.prev_flag_stamp;
        let cursor_moved = m.cursor != m.prev_cursor;

        if timer_changed || flag_changed {
            page_ms::render_hud(ui, m, now_ms, !m.post_game_moved);
            union_band(dirty_rows, (0, 22));
            m.prev_timer_s = timer_s;
        }
        if flag_changed {
            if let Some(fc) = m.last_flagged {
                let band = page_ms::render_cells(ui, m, &[fc]);
                if band.0 < band.1 {
                    union_band(dirty_rows, band);
                }
            }
            m.prev_flag_stamp = flag_stamp;
        }
        if cursor_moved {
            let prev = m.prev_cursor;
            let band = page_ms::render_cells(ui, m, &[prev, m.cursor]);
            if band.0 < band.1 {
                union_band(dirty_rows, band);
            }
        }
    }
    m.prev_cursor = m.cursor;
    m.prev_board_stamp = board_stamp;
}
