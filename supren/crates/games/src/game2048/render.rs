/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! 2048 gameplay — a 4×4 board of rounded numbered tiles under a compact HUD.
//! Its own look: warm value-graded tiles, no tetris blocks or snake cells.

use core::fmt::Write;

use crate::Game2048;
use crate::game2048::SIZE;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_render::{RawPixelBytes, render_via_commands};

use super::theme::{BOARD_BG, draw_tile};
use crate::ui::board::BoardGeometry;
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, rgb565,
};
use crate::ui::game_theme::fill;

const HUD: Rectangle = Rectangle::new(Point::new(0, 2), Size::new(240, 20));
const BOARD: Rectangle = Rectangle::new(Point::new(2, 26), Size::new(236, 236));

// Rendering overhaul Phase 4: Game2048's tiles are `RoundedRectangle`
// fills, same as Snake's cells — measuring first (rather than assuming,
// after an earlier wrong guess here cost real time — see
// `snake/render.rs`'s doc comment) confirmed `embedded-graphics` draws a
// filled `RoundedRectangle` as one `fill_solid` call *per row*, not per
// pixel, so even the largest real tile (~57px, `BOARD` 236x236 over a
// 4x4 grid) is cheap. Every `render_via_commands` call here is still
// scoped to one HUD/one tile/one overlay, not the whole frame, matching
// every other migrated game.
//
// `TILE_MAX_COMMANDS`'s worst case is *not* the largest number: `draw_tile`
// switches to the smaller `BODY_FONT` once `value >= 1024`
// (`theme::draw_tile`), so a *small* value (fewer digits, but the
// bigger `TITLE_FONT`) can cost more ink-pixel commands than a large one.
// Measured every real tile value 2..=32768 at the largest tile size
// (57px) rather than guessing which end of the range was worse: the
// actual worst is value=256 (191 commands), not 2048 or 4096 as a naive
// "biggest number" guess would assume. Real measured counts (host
// build): hud=284, board_bg=1, tile(worst, value=256)=191,
// game_over_overlay=585. Header and score now use separate batches.
// Command-count tests and direct pixel comparisons bound both parts.
const HUD_MAX_COMMANDS: usize = 380;
const BOARD_BG_MAX_COMMANDS: usize = 10;
const TILE_MAX_COMMANDS: usize = 260;
const GAME_OVER_MAX_COMMANDS: usize = 600;

pub fn render<D>(target: &mut D, g: &Game2048, best_score: u32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    // ── HUD: SCORE left, BEST right ──
    render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        HUD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
        let y = HUD.top_left.y + 14;
        let mut txt: String<20> = String::new();
        let _ = write!(txt, "SCORE {}", g.score);
        Text::with_alignment(
            &txt,
            Point::new(6, y),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
            Alignment::Left,
        )
        .draw(sink)
        .ok();
        let mut txt: String<20> = String::new();
        let _ = write!(txt, "BEST {}", best_score.max(g.score));
        Text::with_alignment(
            &txt,
            Point::new(DISPLAY_WIDTH - 6, y),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
            Alignment::Right,
        )
        .draw(sink)
        .ok();
    });

    // ── Board: a rounded panel of cells; tiles sit in each cell ──
    render_via_commands::<_, BOARD_BG_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            BOARD.into_styled(fill(BOARD_BG)).draw(sink).ok();
        },
    );
    let geo = BoardGeometry::fit(BOARD, SIZE as i32, SIZE as i32, 4);
    for r in 0..SIZE {
        for c in 0..SIZE {
            let p = geo.cell_point(c as i32, r as i32);
            let size = (geo.cell - 2).max(1) as u32;
            let value = g.board[r][c];
            // A 1px gutter between tiles reads as the classic 2048 grid.
            render_via_commands::<_, TILE_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_tile(sink, p + Point::new(1, 1), size, value);
                },
            );
        }
    }

    // ── Overlay: game over (or a subtle WIN banner up top) ──
    if g.game_over {
        let panel_w: u32 = 150;
        let panel_h: u32 = 70;
        let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
        let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
        let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
        render_via_commands::<_, GAME_OVER_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                panel.into_styled(fill(TOKYO_BG)).draw(sink).ok();
                panel
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(rgb565(0xF2C21B))
                            .stroke_width(2)
                            .build(),
                    )
                    .draw(sink)
                    .ok();
                Text::with_alignment(
                    "GAME OVER",
                    Point::new(px + panel_w as i32 / 2, py + 28),
                    MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                    Alignment::Center,
                )
                .draw(sink)
                .ok();
            },
        );
        render_via_commands::<_, GAME_OVER_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                let mut sc: String<20> = String::new();
                let _ = write!(sc, "SCORE {}", g.score);
                Text::with_alignment(
                    &sc,
                    Point::new(px + panel_w as i32 / 2, py + 52),
                    MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                    Alignment::Center,
                )
                .draw(sink)
                .ok();
            },
        );
    } else if g.won {
        // Non-blocking win badge (play continues past 2048) — one call
        // per digit tile (`draw_2048_title` draws 4), same granularity
        // as the board tiles above.
        draw_2048_title_via_commands(target, DISPLAY_WIDTH / 2, BOARD.top_left.y - 24, 0);
    }
}

/// Same digit tiles as `theme::draw_2048_title`, one `render_via_commands`
/// call per tile instead of drawing the whole 4-digit logo directly —
/// see this module's own `TILE_MAX_COMMANDS` doc comment.
fn draw_2048_title_via_commands<D>(target: &mut D, center_x: i32, top_y: i32, tile: i32)
where
    D: RawPixelBytes,
{
    use super::theme::{digit_tile_positions, draw_label_tile};

    for (label, color, text_color, pos) in digit_tile_positions(center_x, top_y, tile) {
        render_via_commands::<_, TILE_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_label_tile(sink, pos, tile as u32, label, color, text_color, false);
            },
        );
    }
}

#[cfg(test)]
mod game2048_command_pipeline_tests {
    use core::convert::Infallible;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;
    use crate::game2048::theme::draw_label_tile;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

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
        type Color = Rgb565;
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
                let off = (point.y as usize * DISPLAY_WIDTH as usize + point.x as usize) * 2;
                let raw = ((color.r() as u16) << 11) | ((color.g() as u16) << 5) | color.b() as u16;
                let be = raw.to_be_bytes();
                self.bytes[off] = be[0];
                self.bytes[off + 1] = be[1];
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
        fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
            &mut self.bytes
        }
        fn width_px(&self) -> usize {
            DISPLAY_WIDTH as usize
        }
    }

    /// Verbatim copy of `render`'s pre-migration body.
    mod direct {
        use super::*;

        pub fn render<D: DrawTarget<Color = Rgb565>>(
            target: &mut D,
            g: &Game2048,
            best_score: u32,
        ) {
            HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
            let y = HUD.top_left.y + 14;
            let mut txt: String<20> = String::new();
            let _ = write!(txt, "SCORE {}", g.score);
            Text::with_alignment(
                &txt,
                Point::new(6, y),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
                Alignment::Left,
            )
            .draw(target)
            .ok();
            let mut txt: String<20> = String::new();
            let _ = write!(txt, "BEST {}", best_score.max(g.score));
            Text::with_alignment(
                &txt,
                Point::new(DISPLAY_WIDTH - 6, y),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Right,
            )
            .draw(target)
            .ok();

            BOARD.into_styled(fill(BOARD_BG)).draw(target).ok();
            let geo = BoardGeometry::fit(BOARD, SIZE as i32, SIZE as i32, 4);
            for r in 0..SIZE {
                for c in 0..SIZE {
                    let p = geo.cell_point(c as i32, r as i32);
                    crate::game2048::theme::draw_tile(
                        target,
                        p + Point::new(1, 1),
                        (geo.cell - 2).max(1) as u32,
                        g.board[r][c],
                    );
                }
            }

            if g.game_over {
                let panel_w: u32 = 150;
                let panel_h: u32 = 70;
                let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
                let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
                let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
                panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
                panel
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(rgb565(0xF2C21B))
                            .stroke_width(2)
                            .build(),
                    )
                    .draw(target)
                    .ok();
                Text::with_alignment(
                    "GAME OVER",
                    Point::new(px + panel_w as i32 / 2, py + 28),
                    MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                    Alignment::Center,
                )
                .draw(target)
                .ok();
                let mut sc: String<20> = String::new();
                let _ = write!(sc, "SCORE {}", g.score);
                Text::with_alignment(
                    &sc,
                    Point::new(px + panel_w as i32 / 2, py + 52),
                    MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                    Alignment::Center,
                )
                .draw(target)
                .ok();
            } else if g.won {
                crate::game2048::theme::draw_2048_title(
                    target,
                    DISPLAY_WIDTH / 2,
                    BOARD.top_left.y - 24,
                    0,
                );
            }
        }
    }

    fn assert_matches_direct(g: &Game2048, best: u32) {
        let mut direct = FakeFramebuf::new();
        direct::render(&mut direct, g, best);
        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, g, best);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Game2048 render must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_game_matches_direct_draw_pixel_for_pixel() {
        let g = Game2048::new(0);
        assert_matches_direct(&g, 999);
    }

    #[test]
    fn full_board_with_large_values_matches_direct_draw_pixel_for_pixel() {
        let mut g = Game2048::new(1);
        let mut v = 2u16;
        for row in g.board.iter_mut() {
            for cell in row.iter_mut() {
                *cell = v;
                v = v.wrapping_mul(2).max(2);
                if v == 0 || v > 32768 {
                    v = 2;
                }
            }
        }
        g.score = 999_999;
        assert_matches_direct(&g, 500_000);
    }

    #[test]
    fn game_over_matches_direct_draw_pixel_for_pixel() {
        let mut g = Game2048::new(2);
        g.game_over = true;
        g.score = 12345;
        assert_matches_direct(&g, 54321);
    }

    #[test]
    fn won_banner_matches_direct_draw_pixel_for_pixel() {
        let mut g = Game2048::new(3);
        g.won = true;
        assert_matches_direct(&g, 100);
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 4096;
    /// Worst real tile size: `BOARD` is 236x236 over a 4x4 grid with a
    /// 4px inset, so `geo.cell` (`BoardGeometry::fit`) is the largest a
    /// tile is ever drawn.
    const WORST_TILE_PX: u32 = 57;

    #[test]
    fn hud_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            HUD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            Text::with_alignment(
                "SCORE 999999",
                Point::new(6, 16),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
                Alignment::Left,
            )
            .draw(sink)
            .ok();
            Text::with_alignment(
                "BEST 999999",
                Point::new(DISPLAY_WIDTH - 6, 16),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Right,
            )
            .draw(sink)
            .ok();
        });
        assert!(
            count <= HUD_MAX_COMMANDS,
            "Game2048 HUD produced {count} commands — re-measure and update \
             HUD_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn board_bg_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            BOARD.into_styled(fill(BOARD_BG)).draw(sink).ok();
        });
        assert!(
            count <= BOARD_BG_MAX_COMMANDS,
            "Game2048 board background produced {count} commands — re-measure and \
             update BOARD_BG_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn tile_command_count_is_known_and_bounded() {
        // Every real tile value, not just a "looks biggest" guess —
        // `draw_tile` switches to the smaller `BODY_FONT` at value >=
        // 1024, so a *small* value (fewer digits, bigger `TITLE_FONT`)
        // can cost more than a large one. Real worst case measured is
        // value=256, not 2048/4096 (see this module's `TILE_MAX_COMMANDS`
        // doc comment) — check the whole range so this doesn't bit-rot
        // back into a wrong assumption.
        let mut worst = 0usize;
        for value in [
            2u16, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768,
        ] {
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_tile(sink, Point::new(0, 0), WORST_TILE_PX, value);
            });
            worst = worst.max(count);
        }
        assert!(
            worst <= TILE_MAX_COMMANDS,
            "a Game2048 tile (worst-case size + label) produced {worst} commands — \
             re-measure and update TILE_MAX_COMMANDS if this genuinely grew"
        );
        assert!(worst > 0);
    }

    #[test]
    fn game_over_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            let panel_w: u32 = 150;
            let panel = Rectangle::new(Point::new(0, 0), Size::new(panel_w, 70));
            panel.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(rgb565(0xF2C21B))
                        .stroke_width(2)
                        .build(),
                )
                .draw(sink)
                .ok();
            Text::with_alignment(
                "GAME OVER",
                Point::new(panel_w as i32 / 2, 28),
                MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                Alignment::Center,
            )
            .draw(sink)
            .ok();
            Text::with_alignment(
                "SCORE 999999",
                Point::new(panel_w as i32 / 2, 52),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            )
            .draw(sink)
            .ok();
        });
        assert!(
            count <= GAME_OVER_MAX_COMMANDS,
            "Game2048's game-over overlay produced {count} commands — re-measure and \
             update GAME_OVER_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn split_game_over_score_batch_covers_every_digit_at_u32_width() {
        for digit in b'0'..=b'9' {
            let mut text: String<20> = String::new();
            text.push_str("SCORE ").unwrap();
            for _ in 0..10 {
                text.push(char::from(digit)).unwrap();
            }
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                Text::with_alignment(
                    &text,
                    Point::new(120, 52),
                    MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                    Alignment::Center,
                )
                .draw(sink)
                .unwrap();
            });
            assert!(count <= GAME_OVER_MAX_COMMANDS);
        }
    }

    #[test]
    fn win_title_tile_command_count_is_known_and_bounded() {
        // The largest single tile in the "2048" win-banner logo.
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_label_tile(
                sink,
                Point::new(0, 0),
                24,
                "8",
                crate::game2048::theme::tile_color(512),
                crate::game2048::theme::text_color(512),
                false,
            );
        });
        assert!(
            count <= TILE_MAX_COMMANDS,
            "Game2048 win-title tile produced {count} commands — re-measure and \
             update TILE_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }
}
