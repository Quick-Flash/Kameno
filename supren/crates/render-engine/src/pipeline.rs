/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `render_via_commands` — moved here from `supren-core::ui::command_pipeline`
//! (rendering overhaul Phase 4) so `supren-games` can call it directly
//! for the six `DrawTarget` games, without `supren-games` gaining a
//! dependency on `supren-core` (which already depends on
//! `supren-games` — a dependency the other way would cycle).
//! `supren-core` re-exports everything here from its own
//! `ui::command_pipeline` module so existing call sites (the UI
//! pages) don't need to change.
//!
//! See `raw_pixels.rs`'s module doc for why `RawPixelBytes` lives next
//! to this rather than in either consuming crate.
//!
//! `MAX_COMMANDS` sizing note: measuring "ABOUT" (Phase 2, the UI's
//! About page) against the *original* Phase 0 `DrawCommand` shape (a
//! `Blit` variant that owned its pixel data inline as `[u16; 64]`)
//! found it alone produces ~250 individual `DrawCommand::Pixel`s (one
//! per glyph ink pixel — `Text::draw` never hits `fill_solid`), and
//! every variant of that enum cost ~138 bytes regardless of which one
//! was actually in use (a Rust enum sizes to its largest variant) —
//! ~34KB for one five-letter title, landing squarely in the exact
//! range that crashed real hardware twice before
//! (`rendering_overhaul_design.md` Section 3). Fixed at the source
//! (`command.rs`): `Blit` now borrows `&[u16]` instead of owning it,
//! shrinking `DrawCommand` to 32 bytes. Phase 3 (UI's remaining
//! pages) found the same danger reappears at the *call-site* level even
//! with the small `DrawCommand`: batching a whole page/frame's draws
//! into one `CommandSink` multiplies cost by item count, not just
//! per-item size — call this once per small, independent unit of
//! content (one label, one game-board block/cell), never once per
//! frame. Always measure the real count with [`command_count_for`]
//! rather than guessing a bound.

use crate::draw_target::CommandSink;
use crate::raw_pixels::RawPixelBytes;
use crate::strip::render_strip;

// Largest production batch: Block Dude controls (1,400 commands).
// Derive bytes from the target layout; host pointers make commands larger.
const SCRATCH_COMMANDS: usize = 1400;
const SCRATCH_BYTES: usize = core::mem::size_of::<CommandSink<'static, SCRATCH_COMMANDS>>();

#[repr(align(8))]
struct ScratchStorage([core::mem::MaybeUninit<u8>; SCRATCH_BYTES]);

static mut SCRATCH: ScratchStorage =
    ScratchStorage([core::mem::MaybeUninit::uninit(); SCRATCH_BYTES]);
static SCRATCH_BUSY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

struct ScratchGuard;

impl ScratchGuard {
    fn acquire() -> Self {
        while SCRATCH_BUSY
            .compare_exchange(
                false,
                true,
                core::sync::atomic::Ordering::Acquire,
                core::sync::atomic::Ordering::Relaxed,
            )
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self
    }
}

impl Drop for ScratchGuard {
    fn drop(&mut self) {
        SCRATCH_BUSY.store(false, core::sync::atomic::Ordering::Release);
    }
}

/// Draws through `draw` into a fresh command list, then rasterizes every
/// command directly into `display`'s existing raw framebuffer bytes via
/// the strip renderer, treating the whole screen as a single "strip"
/// spanning `[0, height)`. Does *not* clear `display` first: callers
/// that need a background (e.g. a raw byte image blit) must draw it
/// directly, before calling this.
///
/// A thin wrapper over [`render_via_commands_windowed`] with the window
/// set to the full screen (`window_y0 = 0`, `window_height = height`) —
/// every caller migrated in Phases 1-4 and the glyph cache (rendering
/// overhaul Phase 5) uses this, since none of them render into a real
/// sub-screen DMA window yet. [`render_via_commands_windowed`] is what a
/// real strip/DMA-window renderer (Section 20's literal Phase 5) calls
/// once per window, with `display` sized to just that window and
/// `window_y0`/`window_height` set to the window's actual screen
/// position — everything else (command commands still carry their real,
/// full-screen coordinates; only what gets rasterized changes) is
/// unchanged.
#[inline(never)]
pub fn render_via_commands<D, const N: usize>(
    display: &mut D,
    width: i32,
    height: i32,
    draw: impl FnOnce(&mut CommandSink<N>),
) where
    D: RawPixelBytes,
{
    let (window_y0, window_height) = display.window_rows().unwrap_or((0, height));
    render_via_commands_windowed(display, width, height, window_y0, window_height, draw);
}

/// See [`render_via_commands`]'s doc comment. `full_height` is the whole
/// logical screen height (used only to size the scratch `CommandSink`,
/// which — like every `DrawCommand` producer in this codebase — never
/// clips against it; see `CommandSink`'s own doc comment). `window_y0`/
/// `window_height` select which screen rows actually get rasterized into
/// `display` this call, and must match the size of whatever raw buffer
/// `display` actually is (a small `StripBuffer`, most commonly) — passing
/// a `window_height` larger than `display`'s real capacity is a caller
/// bug, not something this fn can check generically.
#[inline(never)]
pub fn render_via_commands_windowed<D, const N: usize>(
    display: &mut D,
    width: i32,
    full_height: i32,
    window_y0: i32,
    window_height: i32,
    draw: impl FnOnce(&mut CommandSink<N>),
) where
    D: RawPixelBytes,
{
    const {
        assert!(
            N <= SCRATCH_COMMANDS,
            "render batch exceeds shared scratch capacity"
        );
        assert!(core::mem::align_of::<CommandSink<'static, N>>() <= 8);
    }
    let _guard = ScratchGuard::acquire();
    // SAFETY: guard gives exclusive access to scratch arena. CommandSink is
    // initialized before use and dropped before guard releases. DrawCommand
    // borrows cannot escape `draw`, so shortening `'static` to this call is
    // sound.
    unsafe {
        let sink_ptr =
            core::ptr::addr_of_mut!(SCRATCH.0) as *mut u8 as *mut CommandSink<'static, N>;
        core::ptr::write(sink_ptr, CommandSink::new(width as u32, full_height as u32));
        let sink: &mut CommandSink<'_, N> = core::mem::transmute(&mut *sink_ptr);
        draw(sink);
        render_strip(
            &sink.commands,
            window_y0,
            width,
            window_height,
            display.as_mut_rgb565_bytes(),
        );
        core::ptr::drop_in_place(sink_ptr);
    }
}

/// Renders `draw` (expected to call an `embedded_graphics` drawable's
/// `.draw()` method) into a scratch `CommandSink` and returns how many
/// `DrawCommand`s it produced. Shared by every migrated page/game's own
/// sizing test — never guess a `MAX_COMMANDS` bound, measure it here
/// first (see this module's own doc comment). Deliberately not
/// `#[cfg(test)]`-gated (unlike its original `supren-core` copy): a
/// `#[cfg(test)]` item in this crate would be invisible to *other*
/// crates' own test builds, and both `supren-core` and `supren-games`
/// need to call this from their own `#[cfg(test)]` modules.
pub fn command_count_for<const N: usize>(draw: impl FnOnce(&mut CommandSink<N>)) -> usize {
    let mut sink = CommandSink::<N>::new(240, 320);
    draw(&mut sink);
    assert_eq!(
        sink.dropped(),
        0,
        "N={N} was too small to hold every command — grow it and re-measure"
    );
    sink.commands.len()
}

#[cfg(test)]
mod tests {
    use embedded_graphics::Drawable;
    use embedded_graphics::geometry::{Point, Size};
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Primitive;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;
    use multi_mono_font::ascii::FONT_10X20;

    use super::*;

    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn about_title_command_count_is_known_and_bounded() {
        let style = MultiMonoTextStyle::new(&[&FONT_10X20], Rgb565::new(31, 63, 31));
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::with_alignment("ABOUT", Point::new(120, 30), style, Alignment::Center)
                .draw(sink)
                .unwrap();
        });
        assert!(
            count <= 400,
            "ABOUT title produced {count} commands — re-measure and update \
             about::MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0, "must have drawn something");
    }

    #[test]
    fn render_via_commands_writes_into_an_existing_raw_byte_target() {
        struct FakeFramebuf {
            bytes: [u8; 4 * 4 * 2],
            width: usize,
        }
        impl RawPixelBytes for FakeFramebuf {
            fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
                &mut self.bytes
            }
            fn width_px(&self) -> usize {
                self.width
            }
        }

        let mut fb = FakeFramebuf {
            bytes: [0u8; 4 * 4 * 2],
            width: 4,
        };
        render_via_commands::<_, 8>(&mut fb, 4, 4, |sink| {
            Rectangle::new(Point::new(1, 1), Size::new(2, 2))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });
        let stride = 4 * 2;
        let off = stride + 2;
        let px = u16::from_be_bytes([fb.bytes[off], fb.bytes[off + 1]]);
        assert_eq!(
            px,
            (31u16) << 11,
            "the fill must have reached the raw bytes"
        );
    }

    #[test]
    fn render_via_commands_honors_windowed_target_rows() {
        use crate::windowed_target::WindowedTarget;

        let mut bytes = [0u8; 4 * 4 * 2];
        let mut target = WindowedTarget::new(&mut bytes, 4, 4, 4, 4, 8);
        render_via_commands::<_, 8>(&mut target, 4, 8, |sink| {
            Rectangle::new(Point::new(0, 5), Size::new(4, 1))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });

        assert!(bytes[..8].iter().all(|&byte| byte == 0));
        assert!(bytes[8..16].iter().any(|&byte| byte != 0));
    }

    /// The correctness property the whole strip mechanism depends on:
    /// rendering the *same* draw closure through several small windowed
    /// calls (each into its own small `StripBuffer`) and assembling the
    /// results back together in screen order must produce byte-identical
    /// output to one single full-height `render_via_commands` call. If
    /// this ever breaks, a real strip/DMA-window renderer would produce
    /// visibly wrong output despite every individual page's own
    /// byte-identical regression tests still passing (those only ever
    /// exercise the W=1 whole-screen case).
    #[test]
    fn windowed_calls_stitched_together_match_one_full_height_call() {
        use crate::strip_buffer::StripBuffer;

        const WIDTH: i32 = 12;
        const HEIGHT: i32 = 20;
        const WINDOW_H: i32 = 4; // 5 windows cover the full 20-row height

        let draw = |sink: &mut CommandSink<64>| {
            // A handful of shapes spanning the whole height, including
            // ones that straddle a window boundary (rows 0..20 crossed
            // by 4-row windows at 0,4,8,12,16).
            Rectangle::new(Point::new(0, 0), Size::new(WIDTH as u32, HEIGHT as u32))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(0, 20, 0)))
                .draw(sink)
                .unwrap();
            Rectangle::new(Point::new(2, 3), Size::new(4, 6))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
            Text::with_alignment(
                "Hi",
                Point::new(1, 15),
                MultiMonoTextStyle::new(&[&FONT_10X20], Rgb565::new(0, 0, 31)),
                Alignment::Left,
            )
            .draw(sink)
            .ok();
        };

        struct FullFramebuf {
            bytes: [u8; (WIDTH * HEIGHT * 2) as usize],
        }
        impl RawPixelBytes for FullFramebuf {
            fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
                &mut self.bytes
            }
            fn width_px(&self) -> usize {
                WIDTH as usize
            }
        }

        let mut full = FullFramebuf {
            bytes: [0u8; (WIDTH * HEIGHT * 2) as usize],
        };
        render_via_commands::<_, 64>(&mut full, WIDTH, HEIGHT, draw);

        let mut assembled = [0u8; (WIDTH * HEIGHT * 2) as usize];
        let stride = WIDTH as usize * 2;
        let mut window_y0 = 0;
        while window_y0 < HEIGHT {
            let window_height = WINDOW_H.min(HEIGHT - window_y0);
            let mut strip: StripBuffer<
                { WIDTH as usize },
                { WINDOW_H as usize },
                { WIDTH as usize * WINDOW_H as usize * 2 },
            > = StripBuffer::new();
            render_via_commands_windowed::<_, 64>(
                &mut strip,
                WIDTH,
                HEIGHT,
                window_y0,
                window_height,
                draw,
            );
            let byte_len = window_height as usize * stride;
            let dst_off = window_y0 as usize * stride;
            assembled[dst_off..dst_off + byte_len].copy_from_slice(&strip.as_bytes()[..byte_len]);
            window_y0 += WINDOW_H;
        }

        assert!(
            full.bytes.iter().eq(assembled.iter()),
            "stitching per-window renders must reproduce the full-height render exactly"
        );
    }
}
