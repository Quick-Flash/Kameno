/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `StripBuffer` — see `rendering_overhaul_design.md` Sections 5-6. A
//! small, fixed-size RGB565 byte buffer sized to one DMA window (16 rows
//! today, `STRIP_HEIGHT` in the display task — not hardcoded here, see
//! this type's own doc comment), not a full-screen framebuffer. Two
//! instances, ping-ponged the same way `FRAMEBUF_A`/`FRAMEBUF_B` already
//! are today, let CPU-render-next-window and DMA-transmit-previous-window
//! overlap — the same `embassy_futures::join` pattern already proven at
//! whole-frame scale, just re-targeted to a much smaller window.

use crate::raw_pixels::{PixelRow, RawPixelBytes, STRIP_WIDTH};
use supren_no_panic::no_panic;

/// `WIDTH`/`HEIGHT` in pixels; storage is `WIDTH * HEIGHT` RGB565 pixels
/// (2 bytes each), matching every other raw framebuffer in this codebase
/// (`FRAMEBUF_A`/`FRAMEBUF_B`'s own byte layout) — not the design doc's
/// illustrative `[u16; ...]` sketch, since `RawPixelBytes`/`render_strip`
/// both operate on raw bytes directly and there's no reason to add a
/// `u16`-to-bytes conversion step this doesn't need.
///
/// Deliberately generic over `WIDTH`/`HEIGHT` rather than hardcoding
/// screen width and a strip height: the display task picks both (screen
/// width, and whatever `STRIP_HEIGHT` it's tuned to — see Section 5's
/// "a strip is one DMA-window choice, not the design" framing), and nothing
/// in this crate needs to know either concrete value.
///
/// `BYTES` must equal `WIDTH * HEIGHT * 2` — stable Rust can't compute
/// that product from `WIDTH`/`HEIGHT` inside the array length itself
/// (needs the unstable `generic_const_exprs` feature), so the caller
/// supplies it explicitly, e.g. `StripBuffer<240, 16, { 240 * 16 * 2 }>`
/// (a literal-only const-generic argument expression, which *is* stable).
/// [`StripBuffer::new`] const-evaluates a same-crate assertion that
/// `BYTES` was sized correctly, so a mismatch is a compile error, not a
/// silent out-of-bounds bug.
pub struct StripBuffer<const WIDTH: usize, const HEIGHT: usize, const BYTES: usize> {
    /// Whole rows, so no code path ever sees a partial one.
    rows: [PixelRow; HEIGHT],
}

impl<const WIDTH: usize, const HEIGHT: usize, const BYTES: usize>
    StripBuffer<WIDTH, HEIGHT, BYTES>
{
    const SIZE_CHECK: () = {
        assert!(
            BYTES == WIDTH * HEIGHT * 2,
            "StripBuffer's BYTES const generic must equal WIDTH * HEIGHT * 2"
        );
        assert!(
            WIDTH == STRIP_WIDTH,
            "StripBuffer is as wide as the panel (STRIP_WIDTH)"
        );
    };

    #[no_panic]
    pub const fn new() -> Self {
        let () = Self::SIZE_CHECK;
        Self {
            rows: [[[0u8; 2]; STRIP_WIDTH]; HEIGHT],
        }
    }

    /// Read-only view of the raw RGB565 bytes — for the DMA-transmit side
    /// (the render side goes through [`RawPixelBytes::as_mut_rgb565_bytes`]).
    #[no_panic]
    pub fn as_bytes(&self) -> &[u8] {
        self.rows.as_flattened().as_flattened()
    }
}

impl<const WIDTH: usize, const HEIGHT: usize, const BYTES: usize> Default
    for StripBuffer<WIDTH, HEIGHT, BYTES>
{
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl<const WIDTH: usize, const HEIGHT: usize, const BYTES: usize> RawPixelBytes
    for StripBuffer<WIDTH, HEIGHT, BYTES>
{
    #[no_panic]
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.rows.as_flattened_mut().as_flattened_mut()
    }

    #[no_panic]
    fn pixel_rows(&mut self) -> &mut [PixelRow] {
        &mut self.rows
    }

    #[no_panic]
    fn width_px(&self) -> usize {
        WIDTH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_zeroed_and_correctly_sized() {
        let buf: StripBuffer<240, 16, { 240 * 16 * 2 }> = StripBuffer::new();
        assert_eq!(buf.as_bytes().len(), 240 * 16 * 2);
        assert!(buf.as_bytes().iter().all(|&b| b == 0));
    }

    #[test]
    fn width_px_matches_const_generic() {
        let buf: StripBuffer<240, 16, { 240 * 16 * 2 }> = StripBuffer::new();
        assert_eq!(buf.width_px(), 240);
    }

    #[test]
    fn as_mut_rgb565_bytes_and_as_bytes_see_the_same_storage() {
        let mut buf: StripBuffer<240, 2, { 240 * 2 * 2 }> = StripBuffer::new();
        buf.as_mut_rgb565_bytes()[0] = 0xAB;
        assert_eq!(buf.as_bytes()[0], 0xAB);
    }
}
