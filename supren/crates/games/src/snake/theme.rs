/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Snake-only look — deliberately *not* the beveled tetromino blocks. Snake
//! draws flat, corner-rounded cells with a subtle inner shade, a head with
//! eyes, and an apple-style food marker. Also the decorative block-snake that
//! winds along the bottom of Snake's menus.

use embedded_graphics::pixelcolor::raw::{RawData, RawU16};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use supren_no_panic::no_panic;

use crate::Color;
use crate::snake::Direction;
use crate::ui::display::rgb565;
use crate::ui::game_theme::{DECOR_BLOCK, cell_shades, fill, glyph, word_width};

/// Word gradient endpoints — a living green→lime shift along the reading
/// direction (like light running down a snake), not tetris's per-letter rainbow.
const WORD_START: Rgb565 = rgb565(0x1FB25A); // deep green
const WORD_END: Rgb565 = rgb565(0xCDEE3C); // lime-yellow

/// Linear RGB565 interpolation, `num/den` of the way from `a` to `b`.
#[no_panic]
fn lerp565(a: Rgb565, b: Rgb565, num: i32, den: i32) -> Rgb565 {
    let ra = RawU16::from(a).into_inner();
    let rb = RawU16::from(b).into_inner();
    let ch = |raw: u16, sh: u16, mask: u16| ((raw >> sh) & mask) as i32;
    let mix = |a: i32, b: i32| (a + (b - a) * num / den.max(1)) as u16;
    let r = mix(ch(ra, 11, 0x1F), ch(rb, 11, 0x1F));
    let g = mix(ch(ra, 5, 0x3F), ch(rb, 5, 0x3F));
    let bl = mix(ch(ra, 0, 0x1F), ch(rb, 0, 0x1F));
    Rgb565::from(RawU16::new((r << 11) | (g << 5) | bl))
}

/// Fills a rounded cell with a raw color (the palette-enum `draw_round_cell`
/// can't express the gradient shades).
#[no_panic]
fn draw_round_fill<D>(target: &mut D, top_left: Point, size: u32, color: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    let radius = (size / 3).max(1);
    RoundedRectangle::with_equal_corners(
        Rectangle::new(top_left, Size::new(size, size)),
        Size::new(radius, radius),
    )
    .into_styled(PrimitiveStyle::with_fill(color))
    .draw(target)
    .ok();
}

/// Spells `word` in Snake's own title style: full-size rounded cells (so
/// adjacent cells merge into smooth, connected strokes rather than a tetris
/// grid of gapped blocks) shaded by a green→lime gradient along the word.
#[no_panic]
pub fn draw_snake_word<D>(target: &mut D, word: &[u8], origin: Point, block: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let total_w = word_width(word, block);
    for (li, &ch) in word.iter().enumerate() {
        draw_snake_glyph(target, ch, li, origin, block, total_w);
    }
}

/// Draws the `li`-th letter of a word `draw_snake_word` would otherwise draw
/// as a whole — same rounded-cell shapes, same green→lime gradient (which
/// needs `total_w`, the *whole* word's pixel width, and `origin`, the whole
/// word's start point, to place this one letter's slice of the gradient
/// correctly).
///
/// Exposed separately (rendering overhaul Phase 4) so a caller that needs to
/// keep each `render_via_commands` call small — a 4-letter word in rounded
/// cells at a real game-over block size can be tens of KB if batched whole,
/// since `RoundedRectangle` fills don't hit `CommandSink`'s cheap
/// `fill_solid` path the way `game_theme::draw_block`'s plain rects do —
/// can batch per letter instead of per word. See
/// `snake::render::draw_game_over`.
#[no_panic]
pub fn draw_snake_glyph<D>(
    target: &mut D,
    ch: u8,
    li: usize,
    origin: Point,
    block: i32,
    total_w: i32,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let rows = glyph(ch);
    let letter_x = origin.x + li as i32 * 4 * block;
    for (ry, row) in rows.iter().enumerate() {
        for cx in 0..3 {
            if row & (0b100 >> cx) != 0 {
                let px = letter_x + cx * block;
                let color = lerp565(WORD_START, WORD_END, px - origin.x, total_w);
                draw_round_fill(
                    target,
                    Point::new(px, origin.y + ry as i32 * block),
                    block as u32,
                    color,
                );
            }
        }
    }
}

/// Pixel width of a Snake block-word (delegates to the shared metric).
#[no_panic]
pub fn snake_word_width(word: &[u8], block: i32) -> i32 {
    word_width(word, block)
}

/// The Snake *logo*: the word "SNAKE" as a green snake body (the gradient
/// letters) whose head — eyes + a forked red tongue — emerges from the final
/// letter and reaches toward a little apple. Horizontally centered on
/// `center_x`; the whole composition (letters + head + apple) is fit and
/// centered together.
#[no_panic]
pub fn draw_snake_logo<D>(target: &mut D, center_x: i32, top_y: i32, block: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    const WORD: &[u8] = b"SNAKE";
    let ww = word_width(WORD, block);
    let head_d = (block * 5 / 2).max(12) as u32; // ~2.5 cells
    let overlap = block / 2; // head emerges from the E
    let tongue_len = block;
    let apple_gap = block;
    let apple_d = (block * 7 / 4).max(11) as u32;

    let total = ww - overlap + head_d as i32 + tongue_len + apple_gap + apple_d as i32;
    let ox = center_x - total / 2;
    let origin = Point::new(ox, top_y);

    // Body: the gradient letters.
    draw_snake_word(target, WORD, origin, block);

    let green = cell_shades(Color::Green);
    let red = cell_shades(Color::Red);
    let letter_h = 5 * block;

    // Head — a green blob emerging from the last letter, vertically centered.
    let hx = ox + ww - overlap;
    let hy = top_y + (letter_h - head_d as i32) / 2;
    Circle::new(Point::new(hx, hy), head_d)
        .into_styled(PrimitiveStyle::with_fill(green.1))
        .draw(target)
        .ok();
    // Two eyes on the front (right) half, stacked.
    let eye = (head_d / 6).max(2);
    let ex = hx + head_d as i32 - head_d as i32 / 3 - eye as i32;
    let eye_sz = Size::new(eye, eye);
    Rectangle::new(Point::new(ex, hy + head_d as i32 / 4), eye_sz)
        .into_styled(fill(SNAKE_BG))
        .draw(target)
        .ok();
    Rectangle::new(
        Point::new(ex, hy + head_d as i32 * 3 / 4 - eye as i32),
        eye_sz,
    )
    .into_styled(fill(SNAKE_BG))
    .draw(target)
    .ok();
    // Forked red tongue flicking out the front toward the apple.
    let tx = hx + head_d as i32;
    let ty = hy + head_d as i32 / 2;
    Rectangle::new(Point::new(tx, ty - 1), Size::new(tongue_len as u32, 2))
        .into_styled(fill(red.1))
        .draw(target)
        .ok();
    let fork = tx + tongue_len;
    Rectangle::new(Point::new(fork, ty - 3), Size::new(3, 2))
        .into_styled(fill(red.1))
        .draw(target)
        .ok();
    Rectangle::new(Point::new(fork, ty + 1), Size::new(3, 2))
        .into_styled(fill(red.1))
        .draw(target)
        .ok();

    // The apple.
    let ax = fork + apple_gap;
    let ay = hy + (head_d as i32 - apple_d as i32) / 2;
    Circle::new(Point::new(ax, ay), apple_d)
        .into_styled(PrimitiveStyle::with_fill(red.1))
        .draw(target)
        .ok();
    Rectangle::new(
        Point::new(ax + apple_d as i32 / 4, ay + apple_d as i32 / 4),
        Size::new(2, 2),
    )
    .into_styled(fill(red.0))
    .draw(target)
    .ok();
    Rectangle::new(
        Point::new(ax + apple_d as i32 / 2 - 1, ay - 3),
        Size::new(2, 3),
    )
    .into_styled(fill(green.2))
    .draw(target)
    .ok();
}

/// Board background — slightly lifted from the screen canvas so the playfield
/// reads as its own region even before the border.
pub const SNAKE_BG: Rgb565 = rgb565(0x0C140C);

/// A flat rounded cell — the snake's signature look (a proper rounded
/// rectangle on all four corners, no tetromino bevel). `bg` is unused now
/// that rounding is a real primitive, kept for call-site symmetry.
#[no_panic]
pub fn draw_round_cell<D>(target: &mut D, top_left: Point, size: u32, color: Color, _bg: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (_, base, _) = cell_shades(color);
    let radius = (size / 3).max(1);
    RoundedRectangle::with_equal_corners(
        Rectangle::new(top_left, Size::new(size, size)),
        Size::new(radius, radius),
    )
    .into_styled(PrimitiveStyle::with_fill(base))
    .draw(target)
    .ok();
}

/// The snake head: a rounded cell plus two eye pixels near the leading edge,
/// oriented by `dir`.
#[no_panic]
pub fn draw_head<D>(target: &mut D, top_left: Point, size: u32, dir: Direction, bg: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_round_cell(target, top_left, size, Color::Green, bg);
    let s = size as i32;
    if s < 6 {
        return; // too small for eyes
    }
    let (x, y) = (top_left.x, top_left.y);
    // Two eyes placed toward the heading edge.
    let (a, b) = match dir {
        Direction::Up => ((x + 1, y + 1), (x + s - 3, y + 1)),
        Direction::Down => ((x + 1, y + s - 3), (x + s - 3, y + s - 3)),
        Direction::Left => ((x + 1, y + 1), (x + 1, y + s - 3)),
        Direction::Right => ((x + s - 3, y + 1), (x + s - 3, y + s - 3)),
    };
    for (ex, ey) in [a, b] {
        Rectangle::new(Point::new(ex, ey), Size::new(2, 2))
            .into_styled(fill(SNAKE_BG))
            .draw(target)
            .ok();
    }
}

/// Food as an apple: a filled red circle with a light highlight dot.
#[no_panic]
pub fn draw_food<D>(target: &mut D, top_left: Point, size: u32, _bg: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (light, base, _) = cell_shades(Color::Red);
    Circle::new(top_left, size)
        .into_styled(PrimitiveStyle::with_fill(base))
        .draw(target)
        .ok();
    if size >= 6 {
        Rectangle::new(
            top_left + Point::new((size / 4) as i32, (size / 4) as i32),
            Size::new(2, 2),
        )
        .into_styled(fill(light))
        .draw(target)
        .ok();
    }
}

/// A green snake body snaking across three rows, a yellow head, and a red
/// food block ahead of it. `(col, row)` on a 24×3 grid; the head is the last
/// body cell.
const BODY: &[(i8, i8)] = &[
    (2, 0),
    (2, 1),
    (2, 2),
    (3, 2),
    (4, 2),
    (5, 2),
    (5, 1),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (8, 1),
    (8, 2),
    (9, 2),
    (10, 2),
    (11, 2),
    (11, 1),
    (12, 1),
    (13, 1),
    (14, 1),
    (14, 0),
    (15, 0),
    (16, 0),
    (17, 0),
    (17, 1),
    (17, 2),
    (18, 2),
    (19, 2),
];
/// Food block, a couple cells ahead of the head.
const FOOD: (i8, i8) = (21, 2);

/// Draws the decorative block-snake with its top-left at `top_left`, in
/// Snake's rounded-cell style.
#[no_panic]
pub fn draw_snake<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    let cell = |col: i8, row: i8| {
        top_left + Point::new(col as i32 * DECOR_BLOCK, row as i32 * DECOR_BLOCK)
    };
    let block = (DECOR_BLOCK - 1) as u32;
    for (i, &(col, row)) in BODY.iter().enumerate() {
        let head = i == BODY.len() - 1;
        let p = cell(col, row);
        if head {
            draw_head(target, p, block, Direction::Right, SNAKE_BG);
        } else {
            draw_round_cell(target, p, block, Color::Green, SNAKE_BG);
        }
    }
    draw_food(target, cell(FOOD.0, FOOD.1), block, SNAKE_BG);
}
