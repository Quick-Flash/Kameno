/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The shared `embedded_graphics::DrawTarget` adapter — see
//! `rendering_overhaul_design.md` Section 21. Both UI systems and six
//! of the eleven games already draw through `DrawTarget`; this type is
//! what lets all of them join the command-based pipeline later without
//! changing a single one of their own drawing calls — only what they
//! draw *into* changes, from a raw framebuffer reference to this.
//!
//! Text rendering needs no special handling: `multi_mono_font`'s
//! `MultiMonoTextStyle::draw` only ever calls `fill_solid`/
//! `fill_contiguous`/`draw_iter` on whatever target it's given, so
//! glyph draws arrive here as ordinary `DrawCommand::Rect`/`Pixel`
//! values automatically.

use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::primitives::Rectangle;
use heapless::Vec;
use supren_no_panic::no_panic;

use crate::command::{DrawCommand, Rect};

/// Collects `DrawCommand`s from ordinary `embedded_graphics` draw
/// calls instead of writing pixels. `N` is the max commands storable
/// per frame — sized by the caller; once full, further commands are
/// silently dropped (never blocks or panics, matching Section 16's
/// "never block rendering waiting on a cache fill" — the same
/// discipline applies to a full command queue) and counted via
/// [`CommandSink::dropped`] so a caller *can* notice if it wants to,
/// without the drawing call site needing to handle a `Result`.
pub struct CommandSink<'a, const N: usize> {
    pub commands: Vec<DrawCommand<'a>, N>,
    size: Size,
    dropped: usize,
}

impl<'a, const N: usize> CommandSink<'a, N> {
    #[no_panic]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            commands: Vec::new(),
            size: Size::new(width, height),
            dropped: 0,
        }
    }

    /// Clears the command list for a fresh frame, keeping the drop
    /// counter's history (call [`CommandSink::reset_dropped`]
    /// separately if that's also meant to reset per-frame).
    #[no_panic]
    pub fn clear_commands(&mut self) {
        self.commands.clear();
    }

    /// How many commands have been silently dropped due to the queue
    /// being full, cumulatively since construction or the last
    /// [`CommandSink::reset_dropped`] call.
    #[no_panic]
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    #[no_panic]
    pub fn reset_dropped(&mut self) {
        self.dropped = 0;
    }

    #[no_panic]
    fn push(&mut self, cmd: DrawCommand<'a>) {
        if self.commands.push(cmd).is_err() {
            self.dropped += 1;
        }
    }
}

impl<const N: usize> OriginDimensions for CommandSink<'_, N> {
    #[no_panic]
    fn size(&self) -> Size {
        self.size
    }
}

impl<const N: usize> DrawTarget for CommandSink<'_, N> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    /// Required by the trait; also what a caller's `draw_iter`-only
    /// (no `fill_solid` override) calls funnel through — e.g. plotting
    /// individual pixels one at a time. Not batched into rectangles
    /// here (a known Phase 0 limitation, not a correctness gap — see
    /// the module doc): a future phase could coalesce runs of
    /// same-color adjacent pixels into `DrawCommand::Rect`s if profiling
    /// shows this path matters enough to bother.
    #[no_panic]
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            self.push(DrawCommand::Pixel {
                x: point.x as i16,
                y: point.y as i16,
                color,
            });
        }
        Ok(())
    }

    /// Overriding this (rather than relying on the trait's default,
    /// which decomposes into `draw_iter` pixel-by-pixel) is the whole
    /// point: every solid-fill rectangle — which is most of what UI
    /// draws (borders, highlights, backgrounds) and what `map()`-style
    /// tile blits eventually resolve to — becomes exactly one
    /// `DrawCommand`, not `width * height` of them.
    #[no_panic]
    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let rect = Rect::new(
            area.top_left.x as i16,
            area.top_left.y as i16,
            area.size.width as u16,
            area.size.height as u16,
        );
        self.push(DrawCommand::Rect { rect, color });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};

    #[test]
    fn size_matches_construction() {
        let sink: CommandSink<'_, 8> = CommandSink::new(240, 320);
        assert_eq!(sink.size(), Size::new(240, 320));
    }

    #[test]
    fn fill_solid_becomes_one_rect_command() {
        let mut sink: CommandSink<'_, 8> = CommandSink::new(240, 320);
        Rectangle::new(Point::new(1, 2), Size::new(3, 4))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
            .draw(&mut sink)
            .unwrap();
        assert_eq!(sink.commands.len(), 1, "one fill must become one command");
        match sink.commands[0] {
            DrawCommand::Rect { rect, color } => {
                assert_eq!(rect, Rect::new(1, 2, 3, 4));
                assert_eq!(color, Rgb565::new(31, 0, 0));
            }
            other => panic!("expected Rect, got {other:?}"),
        }
    }

    #[test]
    fn draw_iter_produces_one_pixel_command_per_pixel() {
        let mut sink: CommandSink<'_, 8> = CommandSink::new(240, 320);
        sink.draw_iter([
            Pixel(Point::new(0, 0), Rgb565::new(0, 63, 0)),
            Pixel(Point::new(1, 1), Rgb565::new(0, 0, 31)),
        ])
        .unwrap();
        assert_eq!(sink.commands.len(), 2);
        assert!(matches!(
            sink.commands[0],
            DrawCommand::Pixel { x: 0, y: 0, .. }
        ));
        assert!(matches!(
            sink.commands[1],
            DrawCommand::Pixel { x: 1, y: 1, .. }
        ));
    }

    #[test]
    fn overflow_drops_silently_and_counts_it() {
        let mut sink: CommandSink<'_, 2> = CommandSink::new(240, 320);
        for i in 0..5 {
            sink.draw_iter([Pixel(Point::new(i, 0), Rgb565::new(0, 0, 0))])
                .unwrap(); // must never return an Err even when full
        }
        assert_eq!(sink.commands.len(), 2, "queue caps at its capacity");
        assert_eq!(
            sink.dropped(),
            3,
            "the other 3 pushes must be counted as dropped"
        );
    }

    #[test]
    fn clear_commands_empties_the_queue_but_not_the_drop_counter() {
        let mut sink: CommandSink<'_, 1> = CommandSink::new(240, 320);
        sink.draw_iter([
            Pixel(Point::new(0, 0), Rgb565::new(0, 0, 0)),
            Pixel(Point::new(1, 0), Rgb565::new(0, 0, 0)),
        ])
        .unwrap();
        assert_eq!(sink.dropped(), 1);
        sink.clear_commands();
        assert!(sink.commands.is_empty());
        assert_eq!(
            sink.dropped(),
            1,
            "clear_commands must not reset the drop counter"
        );
        sink.reset_dropped();
        assert_eq!(sink.dropped(), 0);
    }

    #[test]
    fn multiple_fills_preserve_draw_order() {
        let mut sink: CommandSink<'_, 8> = CommandSink::new(240, 320);
        Rectangle::new(Point::new(0, 0), Size::new(2, 2))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
            .draw(&mut sink)
            .unwrap();
        Rectangle::new(Point::new(1, 1), Size::new(2, 2))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::new(0, 0, 31)))
            .draw(&mut sink)
            .unwrap();
        assert_eq!(sink.commands.len(), 2);
        match (sink.commands[0], sink.commands[1]) {
            (DrawCommand::Rect { color: c0, .. }, DrawCommand::Rect { color: c1, .. }) => {
                assert_eq!(c0, Rgb565::new(31, 0, 0));
                assert_eq!(c1, Rgb565::new(0, 0, 31));
            }
            other => panic!("expected two Rect commands, got {other:?}"),
        }
    }
}
