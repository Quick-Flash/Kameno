/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Borrowed packed RGB444 framebuffer for immediate drawing and host previews.

use crate::Rgb444;
use crate::{RawPixelBytes, WindowedTarget};
use embedded_graphics::{
    Pixel,
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    primitives::Rectangle,
};
use supren_no_panic::no_panic;

pub struct PackedFrameBuf<'a> {
    bytes: &'a mut [u8],
    width: usize,
    height: usize,
}

impl<'a> PackedFrameBuf<'a> {
    #[no_panic]
    pub fn new(bytes: &'a mut [u8], width: usize, height: usize) -> Self {
        Self {
            bytes,
            width,
            height,
        }
    }
}

impl OriginDimensions for PackedFrameBuf<'_> {
    #[no_panic]
    fn size(&self) -> Size {
        Size::new(self.width as u32, self.height as u32)
    }
}

impl RawPixelBytes for PackedFrameBuf<'_> {
    #[no_panic]
    fn as_mut_rgb444_bytes(&mut self) -> &mut [u8] {
        self.bytes
    }
    #[no_panic]
    fn width_px(&self) -> usize {
        self.width
    }
}

impl DrawTarget for PackedFrameBuf<'_> {
    type Color = Rgb444;
    type Error = core::convert::Infallible;

    #[no_panic]
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        WindowedTarget::new(
            self.bytes,
            self.width,
            self.height,
            0,
            self.width as i32,
            self.height as i32,
        )
        .draw_iter(pixels)
    }

    #[no_panic]
    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        WindowedTarget::new(
            self.bytes,
            self.width,
            self.height,
            0,
            self.width as i32,
            self.height as i32,
        )
        .fill_solid(area, color)
    }
}
