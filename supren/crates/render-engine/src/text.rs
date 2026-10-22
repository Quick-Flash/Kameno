/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Panic-free text building for UI labels.
//!
//! `write!` goes through `core::fmt`, whose machinery cannot be proven
//! panic-free and costs several KB. Everything here is plain integer-to-ASCII
//! and `push_str`; output that does not fit is truncated, as `let _ = write!`
//! already did.

use crate::Rgb444;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Point, Size};
use embedded_graphics::image::GetPixel;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::{GlyphData, MultiMonoTextStyle};
use supren_no_panic::no_panic;

/// `bytes[..len]`, or empty when `len` is out of range. Same single check the
/// slice index made, without the panic.
#[inline(always)]
#[no_panic]
pub fn prefix(bytes: &[u8], len: usize) -> &[u8] {
    bytes.get(..len).unwrap_or_default()
}

const SPACES: &str = "                ";

/// Decimal digits of a `$ty`, right-aligned in the returned buffer, with how
/// many trailing bytes are digits. Separate 32- and 64-bit versions because a
/// 64-bit divide by ten is a libcall on this target.
macro_rules! digits_fn {
    ($name:ident, $ty:ty, $len:expr) => {
        #[inline(always)]
        #[no_panic]
        fn $name(mut value: $ty) -> ([u8; $len], usize) {
            let mut buf = [b'0'; $len];
            let mut count = 0;
            for slot in buf.iter_mut().rev() {
                *slot = b'0' + (value % 10) as u8;
                value /= 10;
                count += 1;
                if value == 0 {
                    break;
                }
            }
            (buf, count)
        }
    };
}
digits_fn!(digits32, u32, 10);
digits_fn!(digits64, u64, 20);

pub trait PutText {
    /// Appends `s`.
    fn put(&mut self, s: &str) -> &mut Self;
    /// Appends `value` in decimal, right-aligned in `width` columns.
    fn put_u32_width(&mut self, value: u32, width: usize) -> &mut Self;
    /// Appends `value` in decimal, right-aligned in `width` columns.
    fn put_i32_width(&mut self, value: i32, width: usize) -> &mut Self;
    fn put_u64(&mut self, value: u64) -> &mut Self;
    fn put_i64(&mut self, value: i64) -> &mut Self;
    /// Appends `value` as `width` upper-case hex digits (at most 8).
    fn put_hex_u32(&mut self, value: u32, width: usize) -> &mut Self;
    /// Appends `value` in decimal with leading zeros up to `width` digits.
    fn put_u32_zero_padded(&mut self, value: u32, width: usize) -> &mut Self;
    /// Appends `s` left-aligned in `width` columns.
    fn put_left(&mut self, s: &str, width: usize) -> &mut Self;

    #[inline(always)]
    #[no_panic]
    fn put_u32(&mut self, value: u32) -> &mut Self {
        self.put_u32_width(value, 0)
    }
    #[inline(always)]
    #[no_panic]
    fn put_i32(&mut self, value: i32) -> &mut Self {
        self.put_i32_width(value, 0)
    }
}

/// Non-generic bodies shared by every capacity, so each is compiled once
/// instead of once per `String<N>` size.
mod view {
    use super::{SPACES, digits32, digits64, no_panic};
    use heapless::string::StringView;

    #[no_panic]
    pub(super) fn pad(out: &mut StringView, count: usize) {
        let _ = out.push_str(SPACES.get(..count).unwrap_or(SPACES));
    }

    /// Appends bytes that are ASCII by construction (digits).
    #[inline(always)]
    #[no_panic]
    fn put_ascii(out: &mut StringView, text: &[u8]) {
        // SAFETY: callers pass only `b'0'..=b'9'` / `b'A'..=b'F'` bytes.
        let _ = out.push_str(unsafe { core::str::from_utf8_unchecked(text) });
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_u32_width(out: &mut StringView, value: u32, width: usize) {
        let (buf, count) = digits32(value);
        pad(out, width.saturating_sub(count));
        if let Some(text) = buf.get(buf.len() - count..) {
            put_ascii(out, text);
        }
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_i32_width(out: &mut StringView, value: i32, width: usize) {
        let (buf, count) = digits32(value.unsigned_abs());
        let negative = value < 0;
        pad(out, width.saturating_sub(count + usize::from(negative)));
        if negative {
            let _ = out.push_str("-");
        }
        if let Some(text) = buf.get(buf.len() - count..) {
            put_ascii(out, text);
        }
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_u64(out: &mut StringView, value: u64) {
        let (buf, count) = digits64(value);
        if let Some(text) = buf.get(buf.len() - count..) {
            put_ascii(out, text);
        }
    }

    #[no_panic]
    pub(super) fn put_i64(out: &mut StringView, value: i64) {
        if value < 0 {
            let _ = out.push_str("-");
        }
        put_u64(out, value.unsigned_abs());
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_hex_u32(out: &mut StringView, value: u32, width: usize) {
        const HEX: [u8; 16] = *b"0123456789ABCDEF";
        let mut buf = [b'0'; 8];
        let mut value = value;
        for slot in buf.iter_mut().rev() {
            *slot = HEX[(value & 0xF) as usize];
            value >>= 4;
        }
        if let Some(text) = buf.get(buf.len() - width.min(buf.len())..) {
            put_ascii(out, text);
        }
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_u32_zero_padded(out: &mut StringView, value: u32, width: usize) {
        let (buf, count) = digits32(value);
        for _ in count..width.min(buf.len()) {
            let _ = out.push_str("0");
        }
        if let Some(text) = buf.get(buf.len() - count..) {
            put_ascii(out, text);
        }
    }

    #[inline(never)]
    #[no_panic]
    pub(super) fn put_left(out: &mut StringView, s: &str, width: usize) {
        let _ = out.push_str(s);
        pad(out, width.saturating_sub(s.chars().count()));
    }
}

impl<const N: usize> PutText for String<N> {
    #[inline(always)]
    #[no_panic]
    fn put(&mut self, s: &str) -> &mut Self {
        let _ = self.as_mut_view().push_str(s);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_u32_width(&mut self, value: u32, width: usize) -> &mut Self {
        view::put_u32_width(self.as_mut_view(), value, width);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_i32_width(&mut self, value: i32, width: usize) -> &mut Self {
        view::put_i32_width(self.as_mut_view(), value, width);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_u64(&mut self, value: u64) -> &mut Self {
        view::put_u64(self.as_mut_view(), value);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_i64(&mut self, value: i64) -> &mut Self {
        view::put_i64(self.as_mut_view(), value);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_hex_u32(&mut self, value: u32, width: usize) -> &mut Self {
        view::put_hex_u32(self.as_mut_view(), value, width);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_u32_zero_padded(&mut self, value: u32, width: usize) -> &mut Self {
        view::put_u32_zero_padded(self.as_mut_view(), value, width);
        self
    }

    #[inline(always)]
    #[no_panic]
    fn put_left(&mut self, s: &str, width: usize) -> &mut Self {
        view::put_left(self.as_mut_view(), s, width);
        self
    }
}

/// Draws `text` with the first font of `style` onto any `DrawTarget`, pixel
/// for pixel what `Text::with_alignment(..).draw(..)` draws for these
/// fixed-width fonts, but reading the glyph sheet directly so it cannot
/// panic. Ink runs go out as one `fill_solid` each, not one pixel at a time,
/// so a command sink records far fewer commands.
///
/// `position` is the baseline-left corner for [`Alignment::Left`], the
/// baseline-right corner for `Right` and the middle for `Center`.
#[no_panic]
pub fn draw_text<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    text: &str,
    position: Point,
    style: MultiMonoTextStyle<'_, Rgb444>,
    alignment: Alignment,
) {
    let Some(font) = style.fonts.first() else {
        return;
    };
    let GlyphData::ImgRaw(sheet) = &font.glyph_data;
    let (width, height) = (
        u32::from(font.character_size.width),
        u32::from(font.character_size.height),
    );
    let advance = width + u32::from(font.character_spacing);
    let Some(per_row) = sheet.size().width.checked_div(width) else {
        return;
    };
    if per_row == 0 {
        return;
    }

    let total =
        (text.chars().count() as u32 * advance).saturating_sub(u32::from(font.character_spacing));
    let start_x = match alignment {
        Alignment::Left => position.x,
        Alignment::Right => position.x - total.saturating_sub(1) as i32,
        Alignment::Center => position.x - (total.saturating_sub(1) / 2) as i32,
    };
    let top = position.y - i32::from(font.baseline);

    for (index, ch) in text.chars().enumerate() {
        let glyph = font.glyph_mapping.index(ch) as u32;
        let (row, column) = (glyph / per_row, glyph % per_row);
        let (sheet_x, sheet_y) = (column * width, row * height);
        let origin_x = start_x + (index as u32 * advance) as i32;
        for y in 0..height {
            let mut run_start: Option<u32> = None;
            for x in 0..=width {
                let ink = x < width
                    && sheet.pixel(Point::new((sheet_x + x) as i32, (sheet_y + y) as i32))
                        == Some(BinaryColor::On);
                match (ink, run_start) {
                    (true, None) => run_start = Some(x),
                    (false, Some(start)) => {
                        run_start = None;
                        let _ = target.fill_solid(
                            &Rectangle::new(
                                Point::new(origin_x + start as i32, top + y as i32),
                                Size::new(x - start, 1),
                            ),
                            style.text_color,
                        );
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_core_fmt() {
        use core::fmt::Write;
        for value in [0u32, 7, 10, 99, 100, 65535, u32::MAX] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_u32_width(value, 6);
            write!(b, "{value:>6}").unwrap();
            assert_eq!(a, b);
        }
        for value in [0i32, -1, 5, -32768, 32767, i32::MIN, i32::MAX] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_i32_width(value, 6);
            write!(b, "{value:>6}").unwrap();
            assert_eq!(a, b);
        }
        for value in [0u64, 7, u64::MAX] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_u64(value);
            write!(b, "{value}").unwrap();
            assert_eq!(a, b);
        }
        for value in [0i64, -1, i64::MIN, i64::MAX] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_i64(value);
            write!(b, "{value}").unwrap();
            assert_eq!(a, b);
        }
        for value in [0u32, 0xAB, 0xDEADBEEF] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_hex_u32(value, 8);
            write!(b, "{value:08X}").unwrap();
            assert_eq!(a, b);
        }
        for value in [0u32, 5, 12, 123] {
            let (mut a, mut b): (String<64>, String<64>) = (String::new(), String::new());
            a.put_u32_zero_padded(value, 2);
            write!(b, "{value:02}").unwrap();
            assert_eq!(a, b);
        }
        let mut a: String<16> = String::new();
        a.put_left("ab", 4).put("|");
        assert_eq!(a, "ab  |");
    }

    #[test]
    fn truncates_instead_of_panicking() {
        let mut a: String<4> = String::new();
        a.put_u32(123456);
        assert!(a.len() <= 4);
    }

    #[test]
    fn draw_text_matches_embedded_graphics_text() {
        use crate::windowed_target::WindowedTarget;
        use embedded_graphics::Drawable;
        use embedded_graphics::text::Text;
        use multi_mono_font::ascii::{FONT_6X10, FONT_9X15, FONT_10X20};

        const W: usize = crate::raw_pixels::STRIP_WIDTH;
        const H: usize = 40;
        let color = Rgb444::new(15, 10, 3);
        for font in [&FONT_6X10, &FONT_9X15, &FONT_10X20] {
            let fonts = [font];
            for text in ["", "A", "Hello, World", "0123456789 ~!?", "wide é text"] {
                for alignment in [Alignment::Left, Alignment::Center, Alignment::Right] {
                    for position in [Point::new(60, 25), Point::new(3, 12), Point::new(118, 30)] {
                        let style = MultiMonoTextStyle::new(&fonts, color);
                        let (mut expected, mut actual) = ([0u8; W * H * 2], [0u8; W * H * 2]);
                        Text::with_alignment(text, position, style, alignment)
                            .draw(&mut WindowedTarget::new(
                                &mut expected,
                                W,
                                H,
                                0,
                                W as i32,
                                H as i32,
                            ))
                            .unwrap();
                        draw_text(
                            &mut WindowedTarget::new(&mut actual, W, H, 0, W as i32, H as i32),
                            text,
                            position,
                            style,
                            alignment,
                        );
                        assert!(
                            expected == actual,
                            "{text:?} {alignment:?} {position:?} font {}x{}",
                            font.character_size.width,
                            font.character_size.height
                        );
                    }
                }
            }
        }
    }
}
