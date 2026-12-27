/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The frame's touch UI, drawn by the CPU into an RGB565 frame buffer:
//! anti-aliased Noto Sans text ([`fonts`]), anti-aliased rounded shapes
//! ([`Canvas`]), a few widgets in one theme ([`widgets`]) and the screens
//! built from them ([`screens`]). Screens describe their layout once, for
//! drawing and for hit-testing taps. Everything is plain `no_std` over a
//! pixel slice, so host tests render the screens to PNG.

#![no_std]

pub mod clock;
pub mod cover;
pub mod focus;
pub mod screens;
mod sky;
pub mod weather;
pub mod touch;
pub mod widgets;

/// An RGB565 colour.
pub type Color = u16;

/// RGB888 to RGB565.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}

fn expand(c: Color) -> (u32, u32, u32) {
    let (r, g, b) = (u32::from(c >> 11), u32::from((c >> 5) & 63), u32::from(c & 31));
    ((r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2))
}

/// `src` over `dst` at coverage `a` (0-255).
pub fn blend(dst: Color, src: Color, a: u32) -> Color {
    if a >= 255 {
        return src;
    }
    if a == 0 {
        return dst;
    }
    let (dr, dg, db) = expand(dst);
    let (sr, sg, sb) = expand(src);
    let mix = |d: u32, s: u32| ((s * a + d * (255 - a)) / 255) as u8;
    rgb(mix(dr, sr), mix(dg, sg), mix(db, sb))
}

/// Mix two colours, `t` in 0..=255 towards `b`.
pub fn mix(a: Color, b: Color, t: u32) -> Color {
    blend(a, b, t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// Shrunk by `d` on every side.
    pub fn inset(&self, d: i32) -> Self {
        Rect::new(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

/// A rasterized font face (see `build.rs`).
pub struct Font {
    pub ascent: i32,
    pub descent: i32,
    glyphs: &'static [Glyph],
    bitmap: &'static [u8],
}

struct Glyph {
    offset: usize,
    w: usize,
    h: usize,
    x: i32,
    y: i32,
    advance: i32,
}

impl Font {
    fn glyph(&self, c: char) -> Option<&Glyph> {
        let i = (c as u32).checked_sub(32)? as usize;
        self.glyphs.get(i).or_else(|| self.glyphs.get(usize::from(b'?' - 32)))
    }

    /// Width of `text` in pixels.
    pub fn width(&self, text: &str) -> i32 {
        text.chars().filter_map(|c| self.glyph(c).or_else(|| self.glyph('?'))).map(|g| g.advance).sum()
    }

    /// Line height.
    pub fn height(&self) -> i32 {
        self.ascent + self.descent
    }
}

/// The UI fonts: Noto Sans (SIL OFL 1.1, `fonts/OFL.txt`).
pub mod fonts {
    use super::{Font, Glyph};
    include!(concat!(env!("OUT_DIR"), "/fonts.rs"));
}

/// Takes a screen's controls as it is drawn; returns the one to mark.
pub type Stops = fn(&mut dyn Iterator<Item = focus::Stop>) -> Option<Rect>;

/// A screen-sized RGB565 surface.
pub struct Canvas<'a> {
    px: &'a mut [u16],
    stride: usize,
    clip: Rect,
    /// Stored turned 180 degrees (see [`Canvas::turned`]).
    turned: bool,
    stops: Option<Stops>,
    pub w: i32,
    pub h: i32,
}

impl<'a> Canvas<'a> {
    /// `px` holds `w * h` pixels, row-major.
    pub fn new(px: &'a mut [u16], w: i32, h: i32) -> Self {
        Self::with_stride(px, w, h, w as usize)
    }

    /// `stride` is the number of pixels between consecutive row starts.
    pub fn with_stride(px: &'a mut [u16], w: i32, h: i32, stride: usize) -> Self {
        Self::with_clip_stride(px, w, h, stride, Rect::new(0, 0, w, h))
    }

    /// Draw in full-surface coordinates while storing only `clip`.
    ///
    /// `px` stores the clipped rows separated by `stride` pixels (normally
    /// `stride == clip.w`); geometry outside the clip is ignored. This lets
    /// callers rasterize screen-space widgets into compact regions without
    /// translating layouts.
    pub fn with_clip_stride(px: &'a mut [u16], w: i32, h: i32, stride: usize, clip: Rect) -> Self {
        Canvas { px, stride, clip, turned: false, stops: None, w, h }
    }

    /// Draw in the same upright coordinates but store the picture turned
    /// 180 degrees: pixel `(x, y)` lands at `(w - 1 - x, h - 1 - y)`, and
    /// `px` then holds the clip turned (its rows from `(w - clip.right(),
    /// h - clip.bottom())`). For a panel mounted upside down.
    pub fn turned(mut self) -> Self {
        self.turned = true;
        self
    }

    /// Tell `stops` where the controls are, for a game controller.
    pub fn with_stops(mut self, stops: Stops) -> Self {
        self.stops = Some(stops);
        self
    }

    /// The controls of the screen just drawn, those on top first (as a
    /// touch finds them). A ring goes around the one in focus.
    pub fn stops(&mut self, mut stops: impl Iterator<Item = focus::Stop>) {
        let Some(r) = self.stops.and_then(|take| take(&mut stops)) else { return };
        let (x, y) = ((r.x - 5).max(0), (r.y - 5).max(0));
        let ring = Rect::new(x, y, (r.right() + 5).min(self.w) - x, (r.bottom() + 5).min(self.h) - y);
        self.round_outline(ring, 22.min(ring.h / 2), 4, widgets::theme::TEXT);
    }

    /// Where pixel `(x, y)`, inside the clip, is stored.
    #[inline]
    fn index(&self, x: i32, y: i32) -> usize {
        let (row, col) = if self.turned {
            (self.clip.bottom() - 1 - y, self.clip.right() - 1 - x)
        } else {
            (y - self.clip.y, x - self.clip.x)
        };
        row as usize * self.stride + col as usize
    }

    /// Pixels `x0..x1` of row `y` (inside the clip) as stored: one run,
    /// right to left when turned.
    #[inline]
    fn span(&self, x0: i32, x1: i32, y: i32) -> core::ops::Range<usize> {
        if x1 <= x0 {
            return 0..0;
        }
        if self.turned {
            self.index(x1 - 1, y)..self.index(x0, y) + 1
        } else {
            self.index(x0, y)..self.index(x1 - 1, y) + 1
        }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Color, a: u32) {
        if x < self.clip.x || y < self.clip.y || x >= self.clip.right() || y >= self.clip.bottom()
            || x < 0 || y < 0 || x >= self.w || y >= self.h
        {
            return;
        }
        let i = self.index(x, y);
        if let Some(p) = self.px.get_mut(i) {
            *p = blend(*p, c, a);
        }
    }

    /// `x0..x1` x `y0..y1` limited to the clip and the surface: shapes
    /// iterate only pixels that can be stored (identical output, less work).
    #[inline]
    fn bounds(&self, x0: i32, x1: i32, y0: i32, y1: i32) -> (core::ops::Range<i32>, core::ops::Range<i32>) {
        let xs = x0.max(self.clip.x).max(0)..x1.min(self.clip.right()).min(self.w);
        let ys = y0.max(self.clip.y).max(0)..y1.min(self.clip.bottom()).min(self.h);
        (xs, ys)
    }

    pub fn fill(&mut self, c: Color) {
        self.fill_rect(Rect::new(0, 0, self.w, self.h), c);
    }

    pub fn fill_rect(&mut self, r: Rect, c: Color) {
        let (x0, x1) = (r.x.max(self.clip.x).max(0), r.right().min(self.clip.right()).min(self.w));
        for y in r.y.max(self.clip.y).max(0)..r.bottom().min(self.clip.bottom()).min(self.h) {
            let span = self.span(x0, x1, y);
            if let Some(span) = self.px.get_mut(span) {
                span.fill(c);
            }
        }
    }

    /// Top-to-bottom gradient, ordered-dithered: RGB565 has too few levels
    /// for a dark gradient to look smooth (visible bands) otherwise.
    pub fn gradient(&mut self, r: Rect, top: Color, bottom: Color) {
        const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        // Channels in 565 units, 4 fractional bits.
        let split = |c: Color| [u32::from(c >> 11) << 4, u32::from((c >> 5) & 63) << 4, u32::from(c & 31) << 4];
        let (a, b) = (split(top), split(bottom));
        let h = r.h.max(1) as u32;
        let (x0, x1) = (r.x.max(self.clip.x).max(0), r.right().min(self.clip.right()).min(self.w));
        for y in r.y.max(self.clip.y).max(0)..r.bottom().min(self.clip.bottom()).min(self.h) {
            let t = (y - r.y) as u32;
            let level = |i: usize| (a[i] * (h - t) + b[i] * t) / h;
            let (lr, lg, lb) = (level(0), level(1), level(2));
            let bayer = BAYER[(y & 3) as usize];
            let pattern = bayer.map(|d| {
                let up = |v: u32| ((v >> 4) + u32::from(v & 15 > d)) as u16;
                (up(lr).min(31) << 11) | (up(lg).min(63) << 5) | up(lb).min(31)
            });
            for x in x0..x1 {
                let i = self.index(x, y);
                if let Some(p) = self.px.get_mut(i) {
                    *p = pattern[(x & 3) as usize];
                }
            }
        }
    }

    /// Rounded rectangle, anti-aliased corners; `alpha` 0-255.
    pub fn round_rect(&mut self, r: Rect, radius: i32, c: Color, alpha: u32) {
        let rad = radius.min(r.w / 2).min(r.h / 2).max(0);
        let (xs, ys) = self.bounds(r.x, r.right(), r.y, r.bottom());
        for y in ys {
            for x in xs.clone() {
                // Distance into the corner circle, if in a corner square.
                let cx = if x < r.x + rad { r.x + rad } else if x >= r.right() - rad { r.right() - rad - 1 } else { x };
                let cy = if y < r.y + rad { r.y + rad } else if y >= r.bottom() - rad { r.bottom() - rad - 1 } else { y };
                let a = if cx == x || cy == y {
                    255
                } else {
                    disc_cover(rad, x - cx, y - cy)
                };
                self.put(x, y, c, a * alpha / 255);
            }
        }
    }

    /// The picture `px`, `r.w * r.h` pixels, with rounded, anti-aliased
    /// corners.
    pub fn image(&mut self, r: Rect, radius: i32, px: &[u16]) {
        let rad = radius as f32;
        let (xs, ys) = self.bounds(r.x, r.right(), r.y, r.bottom());
        for y in ys {
            // How far into the corners' rows this one is (0: none).
            let dy = (r.y + radius - y).max(y - (r.bottom() - 1 - radius)).max(0) as f32;
            for x in xs.clone() {
                let dx = (r.x + radius - x).max(x - (r.right() - 1 - radius)).max(0) as f32;
                let a = if dx == 0.0 || dy == 0.0 {
                    255
                } else {
                    ((rad - sqrt(dx * dx + dy * dy) + 0.5).clamp(0.0, 1.0) * 255.0) as u32
                };
                if let Some(&c) = px.get(((y - r.y) * r.w + x - r.x) as usize) {
                    self.put(x, y, c, a);
                }
            }
        }
    }

    /// Outline of a rounded rectangle, `width` px wide.
    pub fn round_outline(&mut self, r: Rect, radius: i32, width: i32, c: Color) {
        let rad = radius as f32;
        let wf = width as f32;
        let (xs, ys) = self.bounds(r.x, r.right(), r.y, r.bottom());
        // Between the corners only the sides have pixels.
        let edge = radius.max(width) + 1;
        for y in ys {
            let sides = y >= r.y + edge && y < r.bottom() - edge;
            for x in xs.clone() {
                if sides && x > r.x + width && x < r.right() - width - 1 {
                    continue;
                }
                // Signed distance to the rounded rectangle's edge (inside < 0).
                let hx = (r.w as f32) / 2.0 - rad;
                let hy = (r.h as f32) / 2.0 - rad;
                let px = (x as f32 + 0.5 - (r.x as f32 + r.w as f32 / 2.0)).abs() - hx;
                let py = (y as f32 + 0.5 - (r.y as f32 + r.h as f32 / 2.0)).abs() - hy;
                let outside = sqrt(px.max(0.0) * px.max(0.0) + py.max(0.0) * py.max(0.0)) + px.max(py).min(0.0) - rad;
                let cover = (0.5 - outside).clamp(0.0, 1.0) * (outside + wf + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.put(x, y, c, (cover * 255.0) as u32);
                }
            }
        }
    }

    /// Filled circle, anti-aliased; `alpha` 0-255.
    pub fn circle(&mut self, cx: i32, cy: i32, radius: i32, c: Color, alpha: u32) {
        let (xs, ys) = self.bounds(cx - radius - 1, cx + radius + 2, cy - radius - 1, cy + radius + 2);
        for y in ys {
            for x in xs.clone() {
                let a = disc_cover(radius, x - cx, y - cy);
                if a > 0 {
                    self.put(x, y, c, a * alpha / 255);
                }
            }
        }
    }

    /// Ring (circle outline).
    pub fn ring(&mut self, cx: i32, cy: i32, radius: i32, width: i32, c: Color) {
        let (r, w) = (radius as f32, width as f32);
        let (xs, ys) = self.bounds(cx - radius - 1, cx + radius + 2, cy - radius - 1, cy + radius + 2);
        for y in ys {
            for x in xs.clone() {
                let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                // Only pixels near the ring need their exact distance.
                let hole = (radius - width - 1).max(0);
                if d2 >= (radius + 1) * (radius + 1) || d2 < hole * hole {
                    continue;
                }
                let d = sqrt(d2 as f32);
                let a = (r - d + 0.5).clamp(0.0, 1.0) * (d - (r - w) + 0.5).clamp(0.0, 1.0);
                self.put(x, y, c, (a * 255.0) as u32);
            }
        }
    }

    /// A filled triangle (for arrows), anti-aliased edges.
    pub fn triangle(&mut self, p: [(f32, f32); 3], c: Color) {
        let xs = p.map(|q| q.0);
        let ys = p.map(|q| q.1);
        let (x0, x1) = (xs.iter().cloned().fold(f32::MAX, f32::min) as i32 - 1, xs.iter().cloned().fold(f32::MIN, f32::max) as i32 + 2);
        let (y0, y1) = (ys.iter().cloned().fold(f32::MAX, f32::min) as i32 - 1, ys.iter().cloned().fold(f32::MIN, f32::max) as i32 + 2);
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
        let sign = if area < 0.0 { -1.0 } else { 1.0 };
        let (xs, ys) = self.bounds(x0, x1, y0, y1);
        for y in ys {
            for x in xs.clone() {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut cover: f32 = 1.0;
                for i in 0..3 {
                    let (a, b) = (p[i], p[(i + 1) % 3]);
                    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                    let len = sqrt(ex * ex + ey * ey).max(1e-3);
                    let d = sign * ((fx - a.0) * ey - (fy - a.1) * ex) / len;
                    cover = cover.min((0.5 - d).clamp(0.0, 1.0));
                }
                if cover > 0.0 {
                    self.put(x, y, c, (cover * 255.0) as u32);
                }
            }
        }
    }

    /// Draw `text` with its baseline at `y`; returns the width drawn.
    pub fn text(&mut self, font: &Font, x: i32, y: i32, c: Color, text: &str) -> i32 {
        let mut pen = x;
        for ch in text.chars() {
            let Some(g) = font.glyph(ch) else { continue };
            // Skip glyphs entirely outside the clip.
            let (gx0, gy0) = (pen + g.x, y + g.y);
            let (xs, ys) = self.bounds(gx0, gx0 + g.w as i32, gy0, gy0 + g.h as i32);
            if xs.is_empty() || ys.is_empty() {
                pen += g.advance;
                continue;
            }
            for gy in 0..g.h {
                for gx in 0..g.w {
                    let a = u32::from(font.bitmap.get(g.offset + gy * g.w + gx).copied().unwrap_or(0));
                    if a > 0 {
                        self.put(pen + g.x + gx as i32, y + g.y + gy as i32, c, a);
                    }
                }
            }
            pen += g.advance;
        }
        pen - x
    }

    /// `text` centred in `r` (vertically by the font's cap height).
    pub fn text_centered(&mut self, font: &Font, r: Rect, c: Color, text: &str) {
        let (cx, cy) = r.center();
        let baseline = cy + (font.ascent - font.descent) / 2 - font.descent / 2;
        self.text(font, cx - font.width(text) / 2, baseline, c, text);
    }

    /// `text`, cut with "..." to fit `max_w`.
    pub fn text_fit(&mut self, font: &Font, x: i32, y: i32, max_w: i32, c: Color, text: &str) {
        if font.width(text) <= max_w {
            self.text(font, x, y, c, text);
            return;
        }
        let dots = font.width("...");
        let mut end = 0;
        for (i, ch) in text.char_indices() {
            if font.width(&text[..i + ch.len_utf8()]) + dots > max_w {
                break;
            }
            end = i + ch.len_utf8();
        }
        let w = self.text(font, x, y, c, &text[..end]);
        self.text(font, x + w, y, c, "...");
    }
}

use kameno_math::sqrt;

#[cfg(test)]
pub(crate) mod snapshot {
    extern crate std;

    /// Write `px` (RGB565, `w` x `h`) as `target/ui/<name>.png` for review.
    pub fn save(name: &str, px: &[u16], w: u32, h: u32) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/ui");
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            let (r, g, b) = super::expand(px[(y * w + x) as usize]);
            image::Rgb([r as u8, g as u8, b as u8])
        });
        img.save(dir.join(std::format!("{name}.png"))).unwrap();
    }
}

/// How much (0-255) of the pixel at `dx, dy` from the centre a disc of
/// `radius` covers. The square root is only for pixels at the edge.
#[inline]
fn disc_cover(radius: i32, dx: i32, dy: i32) -> u32 {
    let d2 = dx * dx + dy * dy;
    if d2 >= (radius + 1) * (radius + 1) {
        0
    } else if radius > 0 && d2 <= (radius - 1) * (radius - 1) {
        255
    } else {
        ((radius as f32 - sqrt(d2 as f32) + 0.5).clamp(0.0, 1.0) * 255.0) as u32
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// Some of everything a canvas draws, cut by the canvas edges.
    fn scene(c: &mut Canvas) {
        c.gradient(Rect::new(-5, 3, 40, 20), 0x1234, 0xfedc);
        c.fill_rect(Rect::new(7, -2, 9, 11), 0x07e0);
        c.round_rect(Rect::new(20, 10, 30, 14), 5, 0xf800, 200);
        c.circle(45, 6, 5, 0x001f, 255);
        c.text(&fonts::SMALL, 2, 28, 0xffff, "Hi!");
    }

    #[test]
    fn disc_cover_is_the_exact_distance_everywhere() {
        for radius in 0..100 {
            for (dx, dy) in (0..=radius + 2).flat_map(|dx| (0..=dx).map(move |dy| (dx, dy))) {
                let d = sqrt((dx * dx + dy * dy) as f32);
                let want = ((radius as f32 - d + 0.5).clamp(0.0, 1.0) * 255.0) as u32;
                assert_eq!(disc_cover(radius, dx, dy), want, "radius {radius} at {dx},{dy}");
            }
        }
    }

    fn turn(px: &[u16]) -> Vec<u16> {
        px.iter().rev().copied().collect()
    }

    #[test]
    fn turned_canvas_is_the_drawing_turned() {
        let (w, h) = (52, 31);
        let mut upright = vec![0u16; (w * h) as usize];
        scene(&mut Canvas::new(&mut upright, w, h));
        let mut turned = vec![0u16; (w * h) as usize];
        scene(&mut Canvas::new(&mut turned, w, h).turned());
        assert_eq!(turned, turn(&upright));
    }

    #[test]
    fn turned_clip_holds_the_turned_strip() {
        let (w, h) = (52, 31);
        let mut upright = vec![0u16; (w * h) as usize];
        scene(&mut Canvas::new(&mut upright, w, h));
        let turned_screen = turn(&upright);
        // The left 12 columns, rows 4.., stored turned: the turned screen's
        // right 12 columns, rows ..h - 4.
        let clip = Rect::new(0, 4, 12, h - 4);
        let mut strip = vec![0u16; (clip.w * clip.h) as usize];
        scene(&mut Canvas::with_clip_stride(&mut strip, w, h, clip.w as usize, clip).turned());
        for row in 0..clip.h {
            for col in 0..clip.w {
                let screen = (row * w + (w - clip.w + col)) as usize;
                assert_eq!(strip[(row * clip.w + col) as usize], turned_screen[screen], "row {row} col {col}");
            }
        }
    }
}
