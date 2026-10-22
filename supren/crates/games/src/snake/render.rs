/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Snake gameplay — its own look, distinct from tetris: a near-full-screen
//! playfield with a thick border that lines up exactly with the grid, a faint
//! in-field grid, rounded cells, a head with eyes, an apple, and a single
//! compact HUD line (no tetris-style side panel, no block-letter text).
//!
//! Two render paths: [`render`] draws the whole page (on page entry / new
//! game), and [`render_step`] applies just one step's delta (a couple of
//! cells) so per-frame work stays O(1) as the snake grows. Snake runs
//! single-buffered, so the persistent framebuffer makes the delta valid.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::Alignment;
#[cfg(test)]
use embedded_graphics::text::Text;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_render::{RawPixelBytes, render_via_commands};

use crate::Color;
use crate::snake::Snake;
use crate::ui::board::{BoardGeometry, draw_grid};
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, rgb444,
};
use crate::ui::game_theme::{cell_shades, fill};

use super::theme::{
    SNAKE_BG, draw_food, draw_head, draw_round_cell, draw_snake_glyph, snake_word_width,
};

// A compact HUD strip up top; the board takes essentially the rest of the
// screen (snake is its own game — it doesn't need tetris's stat column).
const HUD: Rectangle = Rectangle::new(Point::new(0, 2), Size::new(240, 20));
const BOARD: Rectangle = Rectangle::new(Point::new(2, 26), Size::new(236, 292));

/// Board border thickness (px) — chunky so the edge reads at every size.
const BORDER: i32 = 3;
/// Faint in-field grid, like the tetris playfield.
const GRID_COLOR: Rgb444 = rgb444(0x1A2A1A);

// Rendering overhaul Phase 4: Snake's cells are `RoundedRectangle`/`Circle`
// fills rather than Tetris's plain `Rectangle::fill_solid` — turns out
// `embedded-graphics` draws a filled `RoundedRectangle`/`Circle` as one
// `fill_solid` call *per row* (`Scanline::draw`,
// `embedded-graphics-0.8.2/src/primitives/common/scanline.rs:140-154`),
// not one `DrawCommand::Pixel` per pixel of the shape — an initial,
// wrong assumption (checked by reading the library source after real
// numbers came back far lower than expected) corrected before it led to
// building unneeded cache infrastructure. Still measured against real
// board-size presets rather than guessed — note the worst case differs
// *per constant*: per-cell shape cost (segment/food) is worst on
// `SnakeSize::Small` (12x16, fewer/bigger ~17px cells), while grid-line
// count (board_frame) is worst on `SnakeSize::Large` (20x28, more/smaller
// cells — more grid lines to draw, not fewer). Every `render_via_commands`
// call here is still scoped to one segment/one letter/one HUD line, not
// the whole frame, matching Tetris's own discipline. Real measured counts
// (host build): hud=350, board_frame(Large preset)=48, segment(17px round
// cell + eyes)=19, food(17px)=18, game_over_panel(no rounded shapes)=527,
// game_over_letter(one 7px rounded-cell glyph)=77. Each constant below
// keeps ~30-35% headroom.
const HUD_MAX_COMMANDS: usize = 470;
const BOARD_FRAME_MAX_COMMANDS: usize = 65;
const SEGMENT_MAX_COMMANDS: usize = 30;
const FOOD_MAX_COMMANDS: usize = 30;
const CLEAR_CELL_MAX_COMMANDS: usize = 10;
const GAME_OVER_PANEL_MAX_COMMANDS: usize = 600;
const GAME_OVER_LETTER_MAX_COMMANDS: usize = 110;

#[inline]
#[no_panic]
fn window_intersects<D: RawPixelBytes>(target: &D, y0: i32, y1: i32) -> bool {
    target
        .window_rows()
        .is_none_or(|(window_y0, height)| y0 < window_y0 + height && y1 > window_y0)
}

/// Board geometry for the current grid size.
#[no_panic]
fn geo(s: &Snake) -> (BoardGeometry, Rectangle) {
    BoardGeometry::framed(BOARD, s.width() as i32, s.height() as i32, BORDER)
}

#[no_panic]
pub fn cell_row_band(s: &Snake, a: (i8, i8), b: (i8, i8)) -> (i32, i32) {
    let (g, _) = geo(s);
    let ay = g.cell_point(0, a.1 as i32).y;
    let by = g.cell_point(0, b.1 as i32).y;
    (ay.min(by), ay.max(by) + g.cell)
}

/// The compact HUD line: SCORE left, LENGTH center, BEST right.
#[no_panic]
fn draw_hud<D>(target: &mut D, s: &Snake, best_score: u32)
where
    D: RawPixelBytes,
{
    render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        HUD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
        let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
        let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
        let y = HUD.top_left.y + 14;
        let mut txt: String<20> = String::new();
        txt.put("SCORE ").field(s.score);
        draw_text(sink, &txt, Point::new(6, y), bright, Alignment::Left);
        let mut txt: String<16> = String::new();
        txt.put("LENGTH ").field(s.len);
        draw_text(
            sink,
            &txt,
            Point::new(DISPLAY_WIDTH / 2, y),
            dim,
            Alignment::Center,
        );
        let mut txt: String<20> = String::new();
        txt.put("BEST ").field(best_score.max(s.score));
        draw_text(
            sink,
            &txt,
            Point::new(DISPLAY_WIDTH - 6, y),
            dim,
            Alignment::Right,
        );
    });
}

/// Clears one grid cell back to the field background. Cells are drawn one
/// pixel smaller than the pitch, so the 1px grid lines live in the gap and are
/// left untouched — no grid restore needed.
#[no_panic]
fn clear_cell<D>(target: &mut D, g: &BoardGeometry, cell: (i8, i8))
where
    D: RawPixelBytes,
{
    let b = g.block();
    let p = g.cell_point(cell.0 as i32, cell.1 as i32);
    render_via_commands::<_, CLEAR_CELL_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            Rectangle::new(p, Size::new(b, b))
                .into_styled(fill(SNAKE_BG))
                .draw(sink)
                .ok();
        },
    );
}

/// The game-over overlay (drawn over whatever board is already on screen).
/// Panel and score text use separate calls; each block-letter glyph
/// of "GAME"/"OVER" is its own call (see
/// `theme::draw_snake_glyph`'s doc comment — a whole 4-letter word in
/// rounded cells would be tens of KB batched together).
#[no_panic]
fn draw_game_over<D>(target: &mut D, s: &Snake, accent: Rgb444)
where
    D: RawPixelBytes,
{
    let panel_w: u32 = 130;
    let panel_h: u32 = 108;
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
    render_via_commands::<_, GAME_OVER_PANEL_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            panel.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(accent)
                        .stroke_width(2)
                        .build(),
                )
                .draw(sink)
                .ok();
        },
    );
    let mut sc: String<20> = String::new();
    sc.put("SCORE ").field(s.score);
    let style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    // Same center offset as embedded-graphics Text; drawing label returns
    // exact start of digits. Neither batch needs whole-line command storage.
    let font = TITLE_FONT[0];
    let advance = Point::new(
        sc.len() as i32
            * (i32::from(font.character_size.width) + i32::from(font.character_spacing)),
        0,
    );
    let origin = Point::new(px + panel_w as i32 / 2, py + 98) - (advance - Point::new(1, 0)) / 2;
    let (label, digits) = sc.split_at_checked(6).unwrap_or((&sc, ""));
    let mut next = origin;
    render_via_commands::<_, GAME_OVER_PANEL_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            draw_text(sink, label, origin, style, Alignment::Left);
            next = origin
                + Point::new(
                    6 * (i32::from(font.character_size.width) + i32::from(font.character_spacing)),
                    0,
                );
        },
    );
    render_via_commands::<_, GAME_OVER_PANEL_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            draw_text(sink, digits, next, style, Alignment::Left);
        },
    );

    const GO_BLOCK: i32 = 7;
    let word_x = |w: &[u8]| px + (panel_w as i32 - snake_word_width(w, GO_BLOCK)) / 2;
    for (word, y) in [(&b"GAME"[..], py + 12), (&b"OVER"[..], py + 50)] {
        let origin = Point::new(word_x(word), y);
        let total_w = snake_word_width(word, GO_BLOCK);
        for (li, &ch) in word.iter().enumerate() {
            render_via_commands::<_, GAME_OVER_LETTER_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_snake_glyph(sink, ch, li, origin, GO_BLOCK, total_w);
                },
            );
        }
    }
}

/// Full page draw — the whole board and every segment. Used on page entry and
/// on a fresh game (see [`render_step`] for the per-frame delta path).
#[no_panic]
pub fn render<D>(target: &mut D, s: &Snake, best_score: u32)
where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    if window_intersects(
        target,
        HUD.top_left.y,
        HUD.top_left.y + HUD.size.height as i32,
    ) {
        draw_hud(target, s, best_score);
    }

    // Board: a frame that hugs the grid exactly, the dark field, then grid —
    // all plain fill_solid rects, cheap regardless of size, one call.
    let (g, frame) = geo(s);
    let green = cell_shades(Color::Green);
    render_via_commands::<_, BOARD_FRAME_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            frame.into_styled(fill(green.1)).draw(sink).ok();
            g.content_rect().into_styled(fill(SNAKE_BG)).draw(sink).ok();
            draw_grid(sink, &g, GRID_COLOR);
        },
    );

    let block = g.block();
    let cell_point = |c: (i8, i8)| g.cell_point(c.0 as i32, c.1 as i32);
    let food_p = cell_point(s.food);
    if window_intersects(target, food_p.y, food_p.y + g.cell) {
        render_via_commands::<_, FOOD_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_food(sink, food_p, block, SNAKE_BG);
            },
        );
    }
    for i in (0..s.len).rev() {
        let p = cell_point(s.segment(i));
        if !window_intersects(target, p.y, p.y + g.cell) {
            continue;
        }
        if i == 0 {
            let dir = s.direction();
            render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_head(sink, p, block, dir, SNAKE_BG);
                },
            );
        } else {
            render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_round_cell(sink, p, block, Color::Green, SNAKE_BG);
                },
            );
        }
    }

    if s.game_over {
        draw_game_over(target, s, green.0);
    }
}

/// Applies a single step's delta to the persistent framebuffer: clear the
/// vacated tail (if the snake didn't grow), redraw the previous head as a
/// plain body cell (dropping its eyes), draw the new head, refresh the apple,
/// and the HUD. O(1) regardless of length.
#[no_panic]
pub fn render_step<D>(target: &mut D, s: &Snake, cleared: Option<(i8, i8)>, best: u32)
where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    let (g, _) = geo(s);
    let green = cell_shades(Color::Green);

    if s.game_over {
        // The snake didn't move on the fatal step — just lay the overlay over
        // the existing board.
        draw_game_over(target, s, green.0);
        return;
    }

    let block = g.block();
    if let Some(tail) = cleared {
        clear_cell(target, &g, tail);
    }
    // Old head → plain body (removes the eyes); new head with eyes.
    if s.len >= 2 {
        let old = s.segment(1);
        let p = g.cell_point(old.0 as i32, old.1 as i32);
        render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_round_cell(sink, p, block, Color::Green, SNAKE_BG);
            },
        );
    }
    let head = s.segment(0);
    let head_p = g.cell_point(head.0 as i32, head.1 as i32);
    let dir = s.direction();
    render_via_commands::<_, SEGMENT_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_head(sink, head_p, block, dir, SNAKE_BG);
    });
    // The apple only moves when eaten (then its old cell is now the head), so
    // a single redraw keeps it correct.
    let food_p = g.cell_point(s.food.0 as i32, s.food.1 as i32);
    render_via_commands::<_, FOOD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_food(sink, food_p, block, SNAKE_BG);
    });
    draw_hud(target, s, best);
}

#[cfg(test)]
mod snake_command_pipeline_tests {
    use core::convert::Infallible;
    use core::fmt::Write;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;
    use crate::snake::Direction;
    use crate::snake::options::SnakeSize;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize / 2 * 3;

    /// Same shape as `tetris::render`'s own `FakeFramebuf` — see that
    /// module's doc comment for why `supren-games` builds its own instead
    /// of depending on production framebuffer type.
    struct FakeFramebuf {
        bytes: [u8; FB_BYTES],
    }

    impl FakeFramebuf {
        fn new() -> Self {
            Self {
                bytes: [0u8; FB_BYTES],
            }
        }
    }

    impl DrawTarget for FakeFramebuf {
        type Color = Rgb444;
        type Error = Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            for Pixel(point, color) in pixels {
                if point.x < 0
                    || point.y < 0
                    || point.x >= DISPLAY_WIDTH
                    || point.y >= DISPLAY_HEIGHT
                {
                    continue;
                }
                let index = point.y as usize * DISPLAY_WIDTH as usize + point.x as usize;
                let off = index / 2 * 3;
                let r = color.r();
                let g = color.g();
                let b = color.b();
                if index & 1 == 0 {
                    self.bytes[off] = r << 4 | g;
                    self.bytes[off + 1] = (self.bytes[off + 1] & 15) | b << 4;
                } else {
                    self.bytes[off + 1] = (self.bytes[off + 1] & 0xf0) | r;
                    self.bytes[off + 2] = g << 4 | b;
                }
            }
            Ok(())
        }
    }

    impl OriginDimensions for FakeFramebuf {
        fn size(&self) -> Size {
            Size::new(DISPLAY_WIDTH as u32, DISPLAY_HEIGHT as u32)
        }
    }

    impl RawPixelBytes for FakeFramebuf {
        fn as_mut_rgb444_bytes(&mut self) -> &mut [u8] {
            &mut self.bytes
        }
        fn width_px(&self) -> usize {
            DISPLAY_WIDTH as usize
        }
    }

    /// Verbatim copy of `draw_hud`/`clear_cell`/`draw_game_over`/`render`/
    /// `render_step`'s pre-migration bodies (direct draws, no
    /// `render_via_commands` batching) — the reference this module's
    /// regression tests compare the real, migrated functions against.
    mod direct {
        use super::*;

        pub fn draw_hud<D: DrawTarget<Color = Rgb444>>(target: &mut D, s: &Snake, best_score: u32) {
            HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
            let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
            let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
            let y = HUD.top_left.y + 14;
            let mut txt: String<20> = String::new();
            let _ = write!(txt, "SCORE {}", s.score);
            draw_text(target, &txt, Point::new(6, y), bright, Alignment::Left);
            let mut txt: String<16> = String::new();
            let _ = write!(txt, "LENGTH {}", s.len);
            draw_text(
                target,
                &txt,
                Point::new(DISPLAY_WIDTH / 2, y),
                dim,
                Alignment::Center,
            );
            let mut txt: String<20> = String::new();
            let _ = write!(txt, "BEST {}", best_score.max(s.score));
            draw_text(
                target,
                &txt,
                Point::new(DISPLAY_WIDTH - 6, y),
                dim,
                Alignment::Right,
            );
        }

        pub fn clear_cell<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            g: &BoardGeometry,
            cell: (i8, i8),
        ) {
            let b = g.block();
            Rectangle::new(g.cell_point(cell.0 as i32, cell.1 as i32), Size::new(b, b))
                .into_styled(fill(SNAKE_BG))
                .draw(target)
                .ok();
        }

        pub fn draw_game_over<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            s: &Snake,
            accent: Rgb444,
        ) {
            let panel_w: u32 = 130;
            let panel_h: u32 = 108;
            let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
            let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
            let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
            panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(accent)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            const GO_BLOCK: i32 = 7;
            let word_x = |w: &[u8]| px + (panel_w as i32 - snake_word_width(w, GO_BLOCK)) / 2;
            crate::snake::theme::draw_snake_word(
                target,
                b"GAME",
                Point::new(word_x(b"GAME"), py + 12),
                GO_BLOCK,
            );
            crate::snake::theme::draw_snake_word(
                target,
                b"OVER",
                Point::new(word_x(b"OVER"), py + 50),
                GO_BLOCK,
            );
            let mut sc: String<20> = String::new();
            let _ = write!(sc, "SCORE {}", s.score);
            draw_text(
                target,
                &sc,
                Point::new(px + panel_w as i32 / 2, py + 98),
                MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                Alignment::Center,
            );
        }

        pub fn render<D: DrawTarget<Color = Rgb444>>(target: &mut D, s: &Snake, best_score: u32) {
            draw_hud(target, s, best_score);
            let (g, frame) = geo(s);
            let green = cell_shades(Color::Green);
            frame.into_styled(fill(green.1)).draw(target).ok();
            g.content_rect()
                .into_styled(fill(SNAKE_BG))
                .draw(target)
                .ok();
            draw_grid(target, &g, GRID_COLOR);
            let block = g.block();
            let cell_point = |c: (i8, i8)| g.cell_point(c.0 as i32, c.1 as i32);
            draw_food(target, cell_point(s.food), block, SNAKE_BG);
            for i in (0..s.len).rev() {
                let p = cell_point(s.segment(i));
                if i == 0 {
                    draw_head(target, p, block, s.direction(), SNAKE_BG);
                } else {
                    draw_round_cell(target, p, block, Color::Green, SNAKE_BG);
                }
            }
            if s.game_over {
                draw_game_over(target, s, green.0);
            }
        }

        pub fn render_step<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            s: &Snake,
            cleared: Option<(i8, i8)>,
            best: u32,
        ) {
            let (g, _) = geo(s);
            let green = cell_shades(Color::Green);
            if s.game_over {
                draw_game_over(target, s, green.0);
                return;
            }
            let block = g.block();
            if let Some(tail) = cleared {
                clear_cell(target, &g, tail);
            }
            if s.len >= 2 {
                let old = s.segment(1);
                draw_round_cell(
                    target,
                    g.cell_point(old.0 as i32, old.1 as i32),
                    block,
                    Color::Green,
                    SNAKE_BG,
                );
            }
            let head = s.segment(0);
            draw_head(
                target,
                g.cell_point(head.0 as i32, head.1 as i32),
                block,
                s.direction(),
                SNAKE_BG,
            );
            draw_food(
                target,
                g.cell_point(s.food.0 as i32, s.food.1 as i32),
                block,
                SNAKE_BG,
            );
            draw_hud(target, s, best);
        }
    }

    fn assert_render_matches_direct(s: &Snake, best: u32) {
        let mut direct = FakeFramebuf::new();
        direct::render(&mut direct, s, best);
        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, s, best);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Snake render() must match the direct-draw path exactly"
        );
    }

    fn assert_render_step_matches_direct(s: &Snake, cleared: Option<(i8, i8)>, best: u32) {
        let mut direct = FakeFramebuf::new();
        direct::render_step(&mut direct, s, cleared, best);
        let mut via_commands = FakeFramebuf::new();
        render_step(&mut via_commands, s, cleared, best);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Snake render_step() must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_small_board_render_matches_direct_draw_pixel_for_pixel() {
        let (w, h) = SnakeSize::Small.dims();
        let s = Snake::with_size(0, w, h, false);
        assert_render_matches_direct(&s, 999);
    }

    #[test]
    fn fresh_large_board_render_matches_direct_draw_pixel_for_pixel() {
        let (w, h) = SnakeSize::Large.dims();
        let s = Snake::with_size(1, w, h, true);
        assert_render_matches_direct(&s, 12345);
    }

    #[test]
    fn game_over_render_matches_direct_draw_pixel_for_pixel() {
        let (w, h) = SnakeSize::Small.dims();
        let mut s = Snake::with_size(2, w, h, false);
        s.game_over = true;
        s.score = 42;
        assert_render_matches_direct(&s, 100);
    }

    #[test]
    fn render_step_matches_direct_draw_pixel_for_pixel() {
        let (w, h) = SnakeSize::Small.dims();
        let s = Snake::with_size(3, w, h, false);
        assert_render_step_matches_direct(&s, Some(s.segment(s.len - 1)), 500);
    }

    #[test]
    fn render_step_game_over_matches_direct_draw_pixel_for_pixel() {
        let (w, h) = SnakeSize::Small.dims();
        let mut s = Snake::with_size(4, w, h, false);
        s.game_over = true;
        assert_render_step_matches_direct(&s, None, 500);
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 4096;
    /// Worst real board-size preset for per-cell pixel count: fewer,
    /// bigger cells (`SnakeSize::Small`, 12x16).
    const WORST_CELL_PX: u32 = 17;

    #[test]
    fn hud_command_count_is_known_and_bounded() {
        let s = Snake::with_size(0, 12, 16, false);
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::draw_hud(sink, &s, 999999);
        });
        assert!(
            count <= HUD_MAX_COMMANDS,
            "Snake HUD produced {count} commands — re-measure and update \
             HUD_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn board_frame_command_count_is_known_and_bounded() {
        // Worst case for *grid line count* is the opposite extreme from
        // worst case for *per-cell pixel count*: more, smaller cells
        // (`SnakeSize::Large`) means more grid lines, not fewer.
        let (w, h) = SnakeSize::Large.dims();
        let s = Snake::with_size(0, w, h, false);
        let (g, frame) = geo(&s);
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            frame.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            g.content_rect().into_styled(fill(SNAKE_BG)).draw(sink).ok();
            draw_grid(sink, &g, GRID_COLOR);
        });
        assert!(
            count <= BOARD_FRAME_MAX_COMMANDS,
            "Snake board frame+grid produced {count} commands — re-measure and \
             update BOARD_FRAME_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn segment_command_count_is_known_and_bounded() {
        let head = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_head(
                sink,
                Point::new(0, 0),
                WORST_CELL_PX,
                Direction::Up,
                SNAKE_BG,
            );
        });
        let body = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_round_cell(
                sink,
                Point::new(0, 0),
                WORST_CELL_PX,
                Color::Green,
                SNAKE_BG,
            );
        });
        let count = head.max(body);
        assert!(
            count <= SEGMENT_MAX_COMMANDS,
            "a Snake segment (worst-case cell size) produced {count} commands — \
             re-measure and update SEGMENT_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn food_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_food(sink, Point::new(0, 0), WORST_CELL_PX, SNAKE_BG);
        });
        assert!(
            count <= FOOD_MAX_COMMANDS,
            "Snake food (worst-case cell size) produced {count} commands — \
             re-measure and update FOOD_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn game_over_panel_command_count_is_known_and_bounded() {
        let panel_w: u32 = 130;
        let panel = Rectangle::new(Point::new(0, 0), Size::new(panel_w, 108));
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            panel.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(Rgb444::WHITE)
                        .stroke_width(2)
                        .build(),
                )
                .draw(sink)
                .ok();
            draw_text(
                sink,
                "SCORE 999999",
                Point::new(panel_w as i32 / 2, 98),
                MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                Alignment::Center,
            );
        });
        assert!(
            count <= GAME_OVER_PANEL_MAX_COMMANDS,
            "Snake's game-over panel produced {count} commands — re-measure and \
             update GAME_OVER_PANEL_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn split_game_over_panel_bounds_all_digits_and_matches_strips() {
        for digit in b'0'..=b'9' {
            let mut score: String<20> = String::new();
            for _ in 0..10 {
                score.push(digit as char).unwrap();
            }
            for part in ["SCORE ", score.as_str()] {
                let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                    Text::new(
                        part,
                        Point::new(120, 216),
                        MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                    )
                    .draw(sink)
                    .ok();
                });
                assert!(
                    count <= GAME_OVER_PANEL_MAX_COMMANDS,
                    "digit={digit} count={count}"
                );
            }
        }
        let (w, h) = SnakeSize::Small.dims();
        let mut game = Snake::with_size(0, w, h, false);
        game.score = u32::MAX;
        let accent = Rgb444::WHITE;
        let mut expected = FakeFramebuf::new();
        let mut actual = FakeFramebuf::new();
        direct::draw_game_over(&mut expected, &game, accent);
        draw_game_over(&mut actual, &game, accent);
        assert_eq!(actual.bytes, expected.bytes);
        let stride = DISPLAY_WIDTH as usize / 2 * 3;
        for rows in [7, 32] {
            for y0 in (0..DISPLAY_HEIGHT as usize).step_by(rows) {
                let height = rows.min(DISPLAY_HEIGHT as usize - y0);
                let mut bytes = [0u8; DISPLAY_WIDTH as usize * 32 / 2 * 3];
                let mut target = supren_render::WindowedTarget::new(
                    &mut bytes[..height * stride],
                    DISPLAY_WIDTH as usize,
                    height,
                    y0 as i32,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                );
                draw_game_over(&mut target, &game, accent);
                assert_eq!(
                    &bytes[..height * stride],
                    &expected.bytes[y0 * stride..(y0 + height) * stride],
                    "strip y={y0}, height={height}"
                );
            }
        }
    }

    #[test]
    fn game_over_letter_command_count_is_known_and_bounded() {
        const GO_BLOCK: i32 = 7;
        // Densest letters in "GAME OVER".
        let mut worst = 0usize;
        for &ch in b"GAMEOVR" {
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_snake_glyph(sink, ch, 0, Point::new(0, 0), GO_BLOCK, GO_BLOCK * 4);
            });
            worst = worst.max(count);
        }
        assert!(
            worst <= GAME_OVER_LETTER_MAX_COMMANDS,
            "densest game-over block letter produced {worst} commands — re-measure \
             and update GAME_OVER_LETTER_MAX_COMMANDS if this genuinely grew"
        );
        assert!(worst > 0);
    }
}
