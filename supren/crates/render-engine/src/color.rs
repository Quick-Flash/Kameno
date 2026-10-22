/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Native 4-bit RGB colors and 16-color lookup tables.

use embedded_graphics::pixelcolor::{
    BinaryColor, PixelColor, Rgb888, RgbColor,
    raw::{RawData, RawU16},
};
use supren_no_panic::no_panic;

/// Scalar 0RGB color. Pixel buffers pack two colors per three bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rgb444(u16);

impl Rgb444 {
    #[inline]
    #[no_panic]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self(((r as u16 & 15) << 8) | ((g as u16 & 15) << 4) | (b as u16 & 15))
    }
    #[inline]
    #[no_panic]
    pub const fn from_rgb888(hex: u32) -> Self {
        Self::new((hex >> 20) as u8, (hex >> 12) as u8, (hex >> 4) as u8)
    }
    #[inline]
    #[no_panic]
    pub const fn from_raw(value: u16) -> Self {
        Self(value & 0xfff)
    }
    #[inline]
    #[no_panic]
    pub const fn raw(self) -> u16 {
        self.0
    }
}
impl PixelColor for Rgb444 {
    type Raw = RawU16;
}
impl RgbColor for Rgb444 {
    #[inline]
    #[no_panic]
    fn r(&self) -> u8 {
        (self.0 >> 8) as u8
    }
    #[inline]
    #[no_panic]
    fn g(&self) -> u8 {
        (self.0 >> 4) as u8 & 15
    }
    #[inline]
    #[no_panic]
    fn b(&self) -> u8 {
        self.0 as u8 & 15
    }
    const MAX_R: u8 = 15;
    const MAX_G: u8 = 15;
    const MAX_B: u8 = 15;
    const BLACK: Self = Self::new(0, 0, 0);
    const RED: Self = Self::new(15, 0, 0);
    const GREEN: Self = Self::new(0, 15, 0);
    const BLUE: Self = Self::new(0, 0, 15);
    const YELLOW: Self = Self::new(15, 15, 0);
    const MAGENTA: Self = Self::new(15, 0, 15);
    const CYAN: Self = Self::new(0, 15, 15);
    const WHITE: Self = Self::new(15, 15, 15);
}
impl From<RawU16> for Rgb444 {
    #[no_panic]
    fn from(value: RawU16) -> Self {
        Self::from_raw(value.into_inner())
    }
}
impl From<Rgb444> for RawU16 {
    #[no_panic]
    fn from(value: Rgb444) -> Self {
        Self::new(value.raw())
    }
}
impl From<Rgb888> for Rgb444 {
    #[no_panic]
    fn from(value: Rgb888) -> Self {
        Self::new(value.r() >> 4, value.g() >> 4, value.b() >> 4)
    }
}
impl From<BinaryColor> for Rgb444 {
    #[no_panic]
    fn from(value: BinaryColor) -> Self {
        if value.is_on() {
            Self::WHITE
        } else {
            Self::BLACK
        }
    }
}

/// Native 0RGB scalar palette. Pixel buffers remain packed RGB444.
/// Word entries avoid repeating nibble decoding in drawing code. Packing this
/// tiny table saves eight bytes but increases firmware code size and lookup cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette16([u16; 16]);
impl Palette16 {
    #[no_panic]
    pub const fn new(mut colors: [u16; 16]) -> Self {
        let mut i = 0;
        while i < 16 {
            colors[i] &= 0xfff;
            i += 1;
        }
        Self(colors)
    }
    #[inline]
    #[no_panic]
    pub fn get(&self, index: usize) -> u16 {
        self.0[index & 15]
    }
    #[inline]
    #[no_panic]
    pub fn set(&mut self, index: usize, color: u16) {
        self.0[index & 15] = color & 0xfff;
    }
    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_and_palette_cover_all_native_values() {
        for value in 0..4096 {
            let c = Rgb444::from_raw(value);
            assert_eq!(Rgb444::new(c.r(), c.g(), c.b()), c);
            assert_eq!(c.raw(), value);
            assert_eq!(Rgb444::from(RawU16::from(c)), c);
            let source = Rgb888::new(c.r() * 17, c.g() * 17, c.b() * 17);
            assert_eq!(Rgb444::from(source), c);
            assert_eq!(
                Rgb444::from_rgb888(
                    u32::from(source.r()) << 16
                        | u32::from(source.g()) << 8
                        | u32::from(source.b())
                ),
                c
            );
            let mut p = Palette16::new([0xabc; 16]);
            for i in 0..16 {
                p.set(i, value);
                assert_eq!(p.get(i), value);
                for j in 0..16 {
                    if i != j {
                        assert_eq!(p.get(j), if j < i { value } else { 0xabc });
                    }
                }
            }
        }
        assert_eq!(core::mem::size_of::<Palette16>(), 32);
        assert_eq!(Rgb444::from_rgb888(0xabcdef).raw(), 0xace);
    }

    #[test]
    fn palette_masks_high_bits_and_wraps_indices() {
        let mut palette = Palette16::new([u16::MAX; 16]);
        assert_eq!(palette.get(usize::MAX), 0xfff);
        palette.set(17, 0xface);
        assert_eq!(palette.get(1), 0xace);
        assert_eq!(palette.get(0), 0xfff);
        assert_eq!(palette.iter().count(), 16);
    }
}
