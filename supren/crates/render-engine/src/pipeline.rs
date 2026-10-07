/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Collect drawing commands in shared static scratch storage, then rasterize
//! into caller's pixel buffer. UI and games use same renderer without cyclic
//! crate dependencies. Atomic guard serializes concurrent callers.
//!
//! Draw closures must not call this pipeline recursively: nested acquisition
//! would wait on current owner. Command capacity is limited by SCRATCH_COMMANDS;
//! use command_count_for to measure each batch before choosing its capacity.

use crate::draw_target::CommandSink;
use crate::raw_pixels::RawPixelBytes;
use crate::strip::render_strip;
use supren_no_panic::{no_panic, panic_unproven};

// Largest production batches: game HUD/overlay text (600 commands).
// Derive bytes from the target layout; host pointers make commands larger.
const SCRATCH_COMMANDS: usize = 600;
const SCRATCH_BYTES: usize = core::mem::size_of::<CommandSink<'static, SCRATCH_COMMANDS>>();

#[repr(align(8))]
struct ScratchStorage([core::mem::MaybeUninit<u8>; SCRATCH_BYTES]);

static mut SCRATCH: ScratchStorage =
    ScratchStorage([core::mem::MaybeUninit::uninit(); SCRATCH_BYTES]);
static SCRATCH_BUSY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

struct ScratchGuard;

impl ScratchGuard {
    #[no_panic]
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
    #[no_panic]
    fn drop(&mut self) {
        SCRATCH_BUSY.store(false, core::sync::atomic::Ordering::Release);
    }
}

/// Collect one batch and rasterize into display's existing pixel buffer.
/// Uses display's window rows when present, otherwise full screen.
/// Buffer is not cleared; draw background before calling when needed.
#[inline(never)]
#[panic_unproven(reason = "draws through a render_via_commands closure that is not yet proven")]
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

/// Rasterize one command batch into specified display window. Commands retain
/// full-screen coordinates; window selects rows written to pixel buffer.
/// window_height must fit display's actual buffer capacity.
#[inline(never)]
#[panic_unproven(reason = "draws through embedded-graphics, which is not proven panic-free")]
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
        // The window is at most as tall as the buffer's rows.
        let rows = display.pixel_rows();
        let window = (window_height.max(0) as usize).min(rows.len());
        render_strip(&sink.commands, window_y0, &mut rows[..window]);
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
#[no_panic]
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
            bytes: [u8; 240 * 4 * 2],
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
            bytes: [0u8; 240 * 4 * 2],
            width: 240,
        };
        render_via_commands::<_, 8>(&mut fb, 240, 4, |sink| {
            Rectangle::new(Point::new(1, 1), Size::new(2, 2))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });
        let stride = 240 * 2;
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

        let mut bytes = [0u8; 240 * 4 * 2];
        let mut target = WindowedTarget::new(&mut bytes, 240, 4, 4, 240, 8);
        render_via_commands::<_, 8>(&mut target, 240, 8, |sink| {
            Rectangle::new(Point::new(0, 5), Size::new(4, 1))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });

        let stride = 240 * 2;
        assert!(bytes[..stride].iter().all(|&byte| byte == 0));
        assert!(bytes[stride..stride + 8].iter().any(|&byte| byte != 0));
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

        const WIDTH: i32 = crate::raw_pixels::STRIP_WIDTH as i32;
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
