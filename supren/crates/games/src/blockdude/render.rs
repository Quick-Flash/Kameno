/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude gameplay — a tile world drawn with the original 16×16 sprites,
//! scrolled by a camera that follows the dude (levels are wider than the
//! screen). Turn-based, so the whole board is redrawn each move (cheap at
//! that cadence), double-buffered like 2048.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_render::{RawPixelBytes, render_via_commands};

use super::BlockDude;
use super::EMPTY;
use super::theme::{ACCENT, SKY, TILE, draw_carried, draw_dude, draw_tile};
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::fill;

// A two-line HUD strip (stats + a control hint), then the board.
const HUD_H: i32 = 28;
const BOARD_Y: i32 = HUD_H;
const BOARD_H: i32 = 320 - HUD_H;
const SCREEN_W: i32 = 240;

// Rendering overhaul Phase 4: Block Dude's tiles/dude/carried-block are all
// raw 16x16 `Image` blits (`theme::blit`), which — unlike `fill_solid`-based
// shapes — really are genuinely per-pixel through `CommandSink` (there's no
// scanline-fill override for arbitrary image data). At 16x16=256px that's
// still cheap per call; the danger (per this file's own Phase-4 history —
// see `rendering_overhaul_design.md`) is batching many of them into one
// call, not the per-tile cost itself. So every tile/dude/carried-block blit
// gets its own `render_via_commands` call, same granularity as Snake's
// per-segment / Tetris's per-row calls. Text draws (`Text::draw`) are also
// genuinely per-glyph-ink-pixel through `CommandSink` (no scanline-fill
// override), and — same surprise as Game2048's tile labels — ink-pixel
// count depends on which digits appear, not just how many (e.g. '8'/'9'
// cost more than '1'/'7'), so the HUD and solved-panel sizing tests sweep
// the whole `u16` moves/best range rather than assuming the largest
// number is worst. Real measured counts (host build): hud (worst over
// full moves/best sweep)=777, board_bg=1, tile/dude(single 16x16
// blit)=256, solved_panel (worst over full moves sweep)=540,
// controls_panel (5-row legend)=1035. Controls header and each row are
// separate batches; HUD stats and hint also render separately, in draw order.
// Command-count tests check each batch's bound.
const HUD_MAX_COMMANDS: usize = 600;
const BOARD_BG_MAX_COMMANDS: usize = 10;
const TILE_MAX_COMMANDS: usize = 340;
// Full u16 move-count sweep measures at most 540 commands.
const SOLVED_MAX_COMMANDS: usize = 600;
const CONTROLS_PART_MAX_COMMANDS: usize = 400;

const CONTROLS_ROWS: [(&str, &str); 5] = [
    ("LEFT / RIGHT", "walk / climb"),
    ("UP", "forward"),
    ("DOWN", "grab / drop"),
    ("WHEEL", "undo / redo"),
    ("HOLD CTR", "pause"),
];

#[inline]
#[no_panic]
fn window_intersects<D: RawPixelBytes>(target: &D, y0: i32, y1: i32) -> bool {
    target
        .window_rows()
        .is_none_or(|(window_y0, height)| y0 < window_y0 + height && y1 > window_y0)
}

/// Camera coordinate along one axis: the world pixel drawn at the view's
/// start. If the level is smaller than the view it's pinned to the end (so
/// short levels sit on the floor); otherwise the camera follows the player,
/// clamped to the level bounds.
#[no_panic]
fn cam(follow: i32, level_px: i32, view_px: i32) -> i32 {
    let max = level_px - view_px;
    if max <= 0 { max } else { follow.clamp(0, max) }
}

/// Camera `(x, y)` in world pixels for the current player position.
#[no_panic]
fn camera(g: &BlockDude) -> (i32, i32) {
    let px = g.x as i32 * TILE + TILE / 2;
    let py = g.y as i32 * TILE + TILE / 2;
    let cx = cam(px - SCREEN_W / 2, g.width() as i32 * TILE, SCREEN_W);
    let cy = cam(py - BOARD_H / 2, g.height() as i32 * TILE, BOARD_H);
    (cx, cy)
}

#[inline(never)]
#[no_panic]
fn draw_hud_stats<D>(target: &mut D, g: &BlockDude, best: u16)
where
    D: DrawTarget<Color = Rgb444>,
{
    Rectangle::new(Point::zero(), Size::new(SCREEN_W as u32, HUD_H as u32))
        .into_styled(fill(TOKYO_BG))
        .draw(target)
        .ok();
    let y = 11;
    let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let mut t: String<16> = String::new();
    t.put("LEVEL ").field(g.level + 1);
    draw_text(target, &t, Point::new(6, y), bright, Alignment::Left);
    let mut t: String<16> = String::new();
    t.put("MOVES ").field(g.moves);
    draw_text(
        target,
        &t,
        Point::new(DISPLAY_WIDTH / 2, y),
        dim,
        Alignment::Center,
    );
    if best > 0 {
        let mut t: String<16> = String::new();
        t.put("BEST ").field(best);
        draw_text(
            target,
            &t,
            Point::new(DISPLAY_WIDTH - 6, y),
            dim,
            Alignment::Right,
        );
    }
}

#[inline(never)]
#[no_panic]
fn draw_hud_hint<D>(target: &mut D)
where
    D: DrawTarget<Color = Rgb444>,
{
    // Second line: a persistent, simplified control hint (kept short to fit).
    draw_text(
        target,
        "L/R move  DN grab  WHEEL undo/redo",
        Point::new(DISPLAY_WIDTH / 2, 24),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}

#[cfg(test)]
fn draw_hud<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &BlockDude, best: u16) {
    draw_hud_stats(target, g, best);
    draw_hud_hint(target);
}

#[inline(never)]
#[no_panic]
fn draw_solved<D>(target: &mut D, g: &BlockDude)
where
    D: DrawTarget<Color = Rgb444>,
{
    let (pw, ph): (u32, u32) = (180, 74);
    let px = (SCREEN_W - pw as i32) / 2;
    let py = BOARD_Y + (BOARD_H - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
    panel
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(ACCENT)
                .stroke_width(2)
                .build(),
        )
        .draw(target)
        .ok();
    draw_text(
        target,
        "SOLVED!",
        Point::new(px + pw as i32 / 2, py + 26),
        MultiMonoTextStyle::new(TITLE_FONT, ACCENT),
        Alignment::Center,
    );
    let mut t: String<24> = String::new();
    t.field(g.moves).put(" moves  -  press any");
    draw_text(
        target,
        &t,
        Point::new(px + pw as i32 / 2, py + ph as i32 - 14),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}

/// The controls legend, shown until the player makes their first move on a
/// level (so we always learn the buttons, without eating board space in play).
#[inline(never)]
#[cfg(test)]
fn draw_controls<D>(target: &mut D)
where
    D: DrawTarget<Color = Rgb444>,
{
    draw_controls_header(target);
    for row in 0..CONTROLS_ROWS.len() {
        draw_controls_row(target, row);
    }
}

#[inline(never)]
#[no_panic]
fn draw_controls_header<D>(target: &mut D)
where
    D: DrawTarget<Color = Rgb444>,
{
    let (pw, ph): (u32, u32) = (210, 116);
    let px = (SCREEN_W - pw as i32) / 2;
    let py = BOARD_Y + (BOARD_H - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
    panel
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(ACCENT)
                .stroke_width(2)
                .build(),
        )
        .draw(target)
        .ok();
    draw_text(
        target,
        "CONTROLS",
        Point::new(px + pw as i32 / 2, py + 16),
        MultiMonoTextStyle::new(BODY_FONT, ACCENT),
        Alignment::Center,
    );
}

#[inline(never)]
#[no_panic]
fn draw_controls_row<D>(target: &mut D, row: usize)
where
    D: DrawTarget<Color = Rgb444>,
{
    let (pw, ph): (u32, u32) = (210, 116);
    let px = (SCREEN_W - pw as i32) / 2;
    let py = BOARD_Y + (BOARD_H - ph as i32) / 2;
    let key = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let act = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let (k, a) = CONTROLS_ROWS[row];
    let y = py + 34 + row as i32 * 15;
    draw_text(target, k, Point::new(px + 12, y), key, Alignment::Left);
    draw_text(
        target,
        a,
        Point::new(px + pw as i32 - 12, y),
        act,
        Alignment::Right,
    );
}

/// Full page draw — HUD, the visible slice of the tile map, and the dude.
#[inline(never)]
#[no_panic]
pub fn render<D>(target: &mut D, g: &BlockDude, best: u16)
where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    // Board background.
    render_via_commands::<_, BOARD_BG_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            Rectangle::new(
                Point::new(0, BOARD_Y),
                Size::new(SCREEN_W as u32, BOARD_H as u32),
            )
            .into_styled(fill(SKY))
            .draw(sink)
            .ok();
        },
    );

    let (cam_x, cam_y) = camera(g);
    let screen = |c: i32, r: i32| Point::new(c * TILE - cam_x, BOARD_Y + r * TILE - cam_y);

    let first_col = (cam_x / TILE).max(0);
    let last_col = ((cam_x + SCREEN_W) / TILE + 1).min(g.width() as i32);
    let first_row = (cam_y / TILE).max(0);
    let last_row = ((cam_y + BOARD_H) / TILE + 1).min(g.height() as i32);
    for c in first_col..last_col {
        for r in first_row..last_row {
            let t = g.tile(c as i16, r as i16);
            let tile_y = screen(c, r).y;
            if t != EMPTY && window_intersects(target, tile_y, tile_y + TILE) {
                // One call per tile blit — a 16x16 `Image` blit is
                // genuinely per-pixel through `CommandSink` (see this
                // file's module doc comment), so batching many tiles
                // into one call would multiply that cost by the visible
                // tile count.
                render_via_commands::<_, TILE_MAX_COMMANDS>(
                    target,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                    |sink| {
                        draw_tile(sink, screen(c, r), t);
                    },
                );
            }
        }
    }

    // The dude, and the block above his head when carrying.
    let dude = screen(g.x as i32, g.y as i32);
    if g.holding && window_intersects(target, dude.y - TILE, dude.y) {
        render_via_commands::<_, TILE_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_carried(sink, dude - Point::new(0, TILE));
            },
        );
    }
    if window_intersects(target, dude.y, dude.y + TILE) {
        render_via_commands::<_, TILE_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_dude(sink, dude, g.facing_right);
            },
        );
    }

    // HUD drawn last so tiles that scrolled up under it are covered.
    if window_intersects(target, 0, HUD_H) {
        render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
            draw_hud_stats(sink, g, best);
        });
        render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
            draw_hud_hint(sink);
        });
    }

    if g.won {
        render_via_commands::<_, SOLVED_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_solved(sink, g);
            },
        );
    } else if !g.started() {
        render_via_commands::<_, CONTROLS_PART_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_controls_header(sink);
            },
        );
        for row in 0..CONTROLS_ROWS.len() {
            render_via_commands::<_, CONTROLS_PART_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| draw_controls_row(sink, row),
            );
        }
    }
}

#[cfg(test)]
mod blockdude_command_pipeline_tests {
    use core::convert::Infallible;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize / 2 * 3;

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

    /// Verbatim copy of the pre-migration render body.
    mod direct {
        use super::*;

        pub fn render<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &BlockDude, best: u16) {
            Rectangle::new(
                Point::new(0, BOARD_Y),
                Size::new(SCREEN_W as u32, BOARD_H as u32),
            )
            .into_styled(fill(SKY))
            .draw(target)
            .ok();

            let (cam_x, cam_y) = camera(g);
            let screen = |c: i32, r: i32| Point::new(c * TILE - cam_x, BOARD_Y + r * TILE - cam_y);

            let first_col = (cam_x / TILE).max(0);
            let last_col = ((cam_x + SCREEN_W) / TILE + 1).min(g.width() as i32);
            let first_row = (cam_y / TILE).max(0);
            let last_row = ((cam_y + BOARD_H) / TILE + 1).min(g.height() as i32);
            for c in first_col..last_col {
                for r in first_row..last_row {
                    let t = g.tile(c as i16, r as i16);
                    if t != EMPTY {
                        draw_tile(target, screen(c, r), t);
                    }
                }
            }

            let dude = screen(g.x as i32, g.y as i32);
            if g.holding {
                draw_carried(target, dude - Point::new(0, TILE));
            }
            draw_dude(target, dude, g.facing_right);

            draw_hud(target, g, best);

            if g.won {
                draw_solved(target, g);
            } else if !g.started() {
                draw_controls(target);
            }
        }
    }

    fn assert_matches_direct(g: &BlockDude, best: u16) {
        let mut direct = FakeFramebuf::new();
        direct::render(&mut direct, g, best);
        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, g, best);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Block Dude render must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_level_matches_direct_draw_pixel_for_pixel() {
        let g = BlockDude::new(0);
        assert_matches_direct(&g, 0);
    }

    #[test]
    fn split_controls_match_direct_draw_across_strip_boundaries() {
        let game = BlockDude::new(0);
        let mut expected = FakeFramebuf::new();
        direct::render(&mut expected, &game, 0);
        let stride = DISPLAY_WIDTH as usize / 2 * 3;
        for strip_height in [7, 32] {
            let mut bytes = [0u8; DISPLAY_WIDTH as usize * 32 / 2 * 3];
            for y0 in (0..DISPLAY_HEIGHT as usize).step_by(strip_height) {
                let height = strip_height.min(DISPLAY_HEIGHT as usize - y0);
                bytes.fill(0);
                let mut target = supren_render::windowed_target::WindowedTarget::new(
                    &mut bytes[..height * stride],
                    DISPLAY_WIDTH as usize,
                    height,
                    y0 as i32,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                );
                render(&mut target, &game, 0);
                assert_eq!(
                    &bytes[..height * stride],
                    &expected.bytes[y0 * stride..(y0 + height) * stride],
                    "strip y={y0}, height={height}"
                );
            }
        }
    }

    #[test]
    fn holding_a_block_matches_direct_draw_pixel_for_pixel() {
        let mut g = BlockDude::new(3);
        g.holding = true;
        g.moves = 42;
        assert_matches_direct(&g, 12);
    }

    #[test]
    fn started_level_hides_controls_matches_direct_draw_pixel_for_pixel() {
        // `started()` is driven by undo/redo history, not a public setter;
        // drive a real move so this exercises the "controls hint hidden"
        // branch faithfully rather than poking private fields.
        let mut g = BlockDude::new(1);
        g.input(super::super::Action::Right);
        assert_matches_direct(&g, 0);
    }

    #[test]
    fn won_level_matches_direct_draw_pixel_for_pixel() {
        let mut g = BlockDude::new(2);
        g.won = true;
        g.moves = 999;
        assert_matches_direct(&g, 5);
    }

    #[test]
    fn best_score_hud_matches_direct_draw_pixel_for_pixel() {
        let g = BlockDude::new(crate::blockdude::NUM_LEVELS - 1);
        assert_matches_direct(&g, 65535);
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn hud_command_count_is_known_and_bounded() {
        // As with the solved panel below: digit *shape* (e.g. '8'/'9' vs
        // '1'/'7') affects ink-pixel count more than digit *count*, so
        // sweep the full `moves` and `best` ranges rather than assuming
        // the largest number is worst.
        let mut g = BlockDude::new(0);
        g.level = crate::blockdude::NUM_LEVELS - 1;
        let hint = command_count_for::<PROBE_CAPACITY>(|sink| draw_hud_hint(sink));
        assert!((1..=HUD_MAX_COMMANDS).contains(&hint));
        let mut worst = 0usize;
        for moves in (0..=u16::MAX).step_by(1) {
            g.moves = moves;
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_hud_stats(sink, &g, 65535);
            });
            worst = worst.max(count);
        }
        g.moves = 65535;
        for best in (0..=u16::MAX).step_by(1) {
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_hud_stats(sink, &g, best);
            });
            worst = worst.max(count);
        }
        assert!(
            worst <= HUD_MAX_COMMANDS,
            "Block Dude HUD produced {worst} commands (worst over the full \
             moves/best range) — re-measure and update HUD_MAX_COMMANDS if this \
             genuinely grew"
        );
        assert!(worst > 0);
    }

    #[test]
    fn board_bg_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Rectangle::new(
                Point::new(0, BOARD_Y),
                Size::new(SCREEN_W as u32, BOARD_H as u32),
            )
            .into_styled(fill(SKY))
            .draw(sink)
            .ok();
        });
        assert!(
            count <= BOARD_BG_MAX_COMMANDS,
            "Block Dude board background produced {count} commands — re-measure \
             and update BOARD_BG_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn tile_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_tile(sink, Point::new(0, 0), super::super::WALL);
        });
        let dude_count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_dude(sink, Point::new(0, 0), true);
        });
        let count = count.max(dude_count);
        assert!(
            count <= TILE_MAX_COMMANDS,
            "a single Block Dude 16x16 sprite blit produced {count} commands — \
             re-measure and update TILE_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn solved_command_count_is_known_and_bounded() {
        // Text ink-pixel count depends on which digits appear, not just how
        // many (a glyph like '8' or '9' costs more ink than '1' or '7') —
        // the same surprise Game2048's tile-label sizing hit earlier this
        // phase. Sweep the whole `moves: u16` range rather than guessing
        // the "biggest" value is worst.
        let mut g = BlockDude::new(0);
        let mut worst = 0usize;
        for moves in 0..=u16::MAX {
            g.moves = moves;
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_solved(sink, &g);
            });
            worst = worst.max(count);
        }
        assert!(
            worst <= SOLVED_MAX_COMMANDS,
            "Block Dude's solved panel produced {worst} commands (worst over the \
             full moves range) — re-measure and update SOLVED_MAX_COMMANDS if this \
             genuinely grew"
        );
        assert!(worst > 0);
    }

    #[test]
    fn controls_command_count_is_known_and_bounded() {
        let header = command_count_for::<PROBE_CAPACITY>(|sink| draw_controls_header(sink));
        assert!((1..=CONTROLS_PART_MAX_COMMANDS).contains(&header));
        let mut total = header;
        for row in 0..CONTROLS_ROWS.len() {
            let count = command_count_for::<PROBE_CAPACITY>(|sink| draw_controls_row(sink, row));
            assert!(
                (1..=CONTROLS_PART_MAX_COMMANDS).contains(&count),
                "controls row {row} produced {count} commands"
            );
            total += count;
        }
        let unsplit = command_count_for::<PROBE_CAPACITY>(|sink| draw_controls(sink));
        assert_eq!(total, unsplit);
    }
}
