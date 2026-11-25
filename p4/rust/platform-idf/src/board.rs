/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Board-neutral drivers (`components/supren_shim/include/supren_board.h`),
//! implemented in C by the board component.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

pub const MAX_FBS: usize = 3;
pub const MAX_TOUCH_POINTS: usize = 5;

#[repr(C)]
struct DisplayInfo {
    width: u16,
    height: u16,
    stride_bytes: u32,
    num_fbs: u32,
    fbs: [*mut u16; MAX_FBS],
}

/// One touch contact, in panel pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPoint {
    pub x: u16,
    pub y: u16,
    pub strength: u16,
    pub id: u16,
}

unsafe extern "C" {
    fn supren_display_init(info: *mut DisplayInfo) -> i32;
    fn supren_display_present(index: u32) -> i32;
    fn supren_display_backlight(percent: u32) -> i32;
    fn supren_touch_init() -> i32;
    fn supren_touch_read(points: *mut TouchPoint, max: u32) -> i32;
}

/// ESP-IDF error code from a board call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EspError(pub i32);

fn check(code: i32) -> Result<(), EspError> {
    if code == 0 { Ok(()) } else { Err(EspError(code)) }
}

static VSYNC: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static FRAMES: AtomicU32 = AtomicU32::new(0);
static PRESENTED: AtomicU32 = AtomicU32::new(0);

/// Called by the board driver at the end of each scanned-out frame (ISR).
#[unsafe(no_mangle)]
extern "C" fn supren_display_vsync() {
    FRAMES.fetch_add(1, Ordering::Relaxed);
    VSYNC.signal(());
}

/// Frames scanned out since boot (panel refreshes, not renders).
pub fn scanout_frames() -> u32 {
    FRAMES.load(Ordering::Relaxed)
}

/// Frames presented since boot by any app (renders, not panel refreshes).
pub fn presented_frames() -> u32 {
    PRESENTED.load(Ordering::Relaxed)
}

/// The panel with its triple-buffered RGB565 frame buffers in PSRAM.
///
/// One buffer is scanned out (`front`), one may be queued to become the
/// front at the next vsync (`pending`), and the third is free to draw. So a
/// frame can be composed while the previous one waits for its vsync; only
/// presenting again waits, and only if that vsync has not happened yet.
pub struct Display {
    width: u16,
    height: u16,
    stride_px: usize,
    fbs: [*mut u16; MAX_FBS],
    front: usize,
    pending: Option<usize>,
}

// SAFETY: the frame buffers are owned by the panel driver for the program's
// lifetime and only reached through `&mut Display`.
unsafe impl Send for Display {}

impl Display {
    /// Bring up the panel. Call once.
    pub fn init() -> Result<Self, EspError> {
        let mut info = DisplayInfo {
            width: 0,
            height: 0,
            stride_bytes: 0,
            num_fbs: 0,
            fbs: [core::ptr::null_mut(); MAX_FBS],
        };
        // SAFETY: `info` is a valid out-pointer for the call.
        check(unsafe { supren_display_init(&mut info) })?;
        if info.num_fbs as usize != MAX_FBS || info.fbs.iter().any(|p| p.is_null()) {
            return Err(EspError(-1));
        }
        Ok(Self {
            width: info.width,
            height: info.height,
            stride_px: info.stride_bytes as usize / 2,
            fbs: info.fbs,
            front: 0,
            pending: None,
        })
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn set_backlight(&mut self, percent: u8) -> Result<(), EspError> {
        // SAFETY: plain driver call.
        check(unsafe { supren_display_backlight(u32::from(percent)) })
    }

    /// A buffer neither scanned out nor queued, for drawing the next frame.
    fn free_index(&self) -> usize {
        (0..MAX_FBS).find(|&i| i != self.front && Some(i) != self.pending).unwrap_or(0)
    }

    /// The free buffer, for drawing the next frame.
    pub fn back_buffer(&mut self) -> FrameBuffer<'_> {
        let index = self.free_index();
        let len = self.stride_px * usize::from(self.height);
        // SAFETY: the driver allocated `stride * height` pixels for each
        // buffer; `&mut self` gives exclusive access to the back buffer,
        // which the panel does not scan until `present`.
        let pixels = unsafe { core::slice::from_raw_parts_mut(self.fbs[index], len) };
        FrameBuffer {
            pixels,
            width: self.width,
            height: self.height,
            stride: self.stride_px,
        }
    }

    /// Queue the buffer last returned by [`Display::back_buffer`] to be
    /// scanned out from the next frame. Returns without waiting; if a
    /// frame is already queued, first waits for the vsync that shows it.
    pub async fn present(&mut self) -> Result<(), EspError> {
        let index = self.free_index();
        if let Some(pending) = self.pending.take() {
            VSYNC.wait().await;
            self.front = pending;
        }
        VSYNC.reset();
        // SAFETY: plain driver call; index is in range.
        check(unsafe { supren_display_present(index as u32) })?;
        self.pending = Some(index);
        PRESENTED.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

/// A frame buffer being drawn: RGB565, row-major.
pub struct FrameBuffer<'a> {
    pixels: &'a mut [u16],
    width: u16,
    height: u16,
    stride: usize,
}

impl FrameBuffer<'_> {
    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// Row `y` (exactly `width` pixels), if in range.
    pub fn row_mut(&mut self, y: u16) -> Option<&mut [u16]> {
        let start = usize::from(y) * self.stride;
        self.pixels.get_mut(start..start + usize::from(self.width))
    }

    /// Raw pixels, for copies that run while this borrow is held.
    pub fn as_mut_ptr(&mut self) -> *mut u16 {
        self.pixels.as_mut_ptr()
    }

    pub fn fill(&mut self, color: u16) {
        self.fill_rect(0, 0, i32::from(self.width), i32::from(self.height), color);
    }

    /// Fill the clipped rectangle with `color`. Large areas go to the PPA,
    /// which writes PSRAM far faster than CPU stores through the cache.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        /// Below this many pixels the PPA setup costs more than it saves.
        const PPA_MIN_PIXELS: usize = 8 * 1024;
        let x0 = x.clamp(0, i32::from(self.width)) as usize;
        let x1 = (x + w).clamp(0, i32::from(self.width)) as usize;
        let y0 = y.clamp(0, i32::from(self.height));
        let y1 = (y + h).clamp(0, i32::from(self.height));
        let area = (x1 - x0) * (y1 - y0) as usize;
        if area >= PPA_MIN_PIXELS
            && self.stride == usize::from(self.width)
            // SAFETY: `pixels` is the whole driver frame buffer (aligned).
            && unsafe {
                crate::gfx::fill(
                    self.pixels,
                    u32::from(self.width),
                    u32::from(self.height),
                    x0 as u32,
                    y0 as u32,
                    (x1 - x0) as u32,
                    (y1 - y0) as u32,
                    color,
                )
            }
        {
            return;
        }
        for row in y0..y1 {
            if let Some(span) = self.row_mut(row as u16).and_then(|r| r.get_mut(x0..x1)) {
                fill_span(span, color);
            }
        }
    }
}

impl FrameBuffer<'_> {
    /// Scale `image` to fit inside the frame (aspect preserved, centered)
    /// with the PPA. A screen-sized image is a straight copy. Returns false
    /// if the hardware rejected it.
    pub fn blit_fit(&mut self, image: &crate::gfx::Image) -> bool {
        if self.stride != usize::from(self.width) {
            return false;
        }
        // SAFETY: `pixels` is the whole aligned frame buffer, exclusively
        // borrowed.
        unsafe {
            crate::gfx::blit_fit_raw(image, self.pixels.as_mut_ptr(), u32::from(self.width), u32::from(self.height))
        }
    }
}

impl FrameBuffer<'_> {
    /// Scale `image` by `scale` (a multiple of 1/16) with its top-left at
    /// `x, y`, using the PPA.
    pub fn blit_scaled(&mut self, image: &crate::gfx::Image, x: u32, y: u32, scale: f32) -> bool {
        self.blit_region_scaled(image, crate::gfx::Region::whole(image), x, y, scale)
    }

    /// [`Self::blit_scaled`] of only `region` of `image`.
    pub fn blit_region_scaled(
        &mut self,
        image: &crate::gfx::Image,
        region: crate::gfx::Region,
        x: u32,
        y: u32,
        scale: f32,
    ) -> bool {
        if self.stride != usize::from(self.width) {
            return false;
        }
        // SAFETY: `pixels` is the whole aligned frame buffer, exclusively
        // borrowed.
        unsafe {
            crate::gfx::blit_region_scaled_raw(
                image,
                region,
                self.pixels.as_mut_ptr(),
                u32::from(self.width),
                u32::from(self.height),
                x,
                y,
                scale,
            )
        }
    }
}

/// Fill with 32-bit stores (two pixels each); PSRAM write bandwidth is the
/// limit, and halving the store count roughly halves the time.
fn fill_span(span: &mut [u16], color: u16) {
    let pair = u32::from(color) | (u32::from(color) << 16);
    // SAFETY: u32 has no invalid bit patterns; align_to_mut only yields
    // correctly aligned, in-bounds middle words.
    let (head, words, tail) = unsafe { span.align_to_mut::<u32>() };
    head.fill(color);
    words.fill(pair);
    tail.fill(color);
}

impl embedded_graphics_core::geometry::OriginDimensions for FrameBuffer<'_> {
    fn size(&self) -> embedded_graphics_core::geometry::Size {
        embedded_graphics_core::geometry::Size::new(u32::from(self.width), u32::from(self.height))
    }
}

impl embedded_graphics_core::draw_target::DrawTarget for FrameBuffer<'_> {
    type Color = embedded_graphics_core::pixelcolor::Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = embedded_graphics_core::Pixel<Self::Color>>,
    {
        use embedded_graphics_core::pixelcolor::IntoStorage;
        for embedded_graphics_core::Pixel(point, color) in pixels {
            if point.x < 0 || point.y < 0 {
                continue;
            }
            let (x, y) = (point.x as usize, point.y as usize);
            if x >= usize::from(self.width) {
                continue;
            }
            if let Some(px) = self.pixels.get_mut(y * self.stride + x) {
                *px = color.into_storage();
            }
        }
        Ok(())
    }

    fn fill_solid(
        &mut self,
        area: &embedded_graphics_core::primitives::Rectangle,
        color: Self::Color,
    ) -> Result<(), Self::Error> {
        use embedded_graphics_core::pixelcolor::IntoStorage;
        self.fill_rect(
            area.top_left.x,
            area.top_left.y,
            area.size.width as i32,
            area.size.height as i32,
            color.into_storage(),
        );
        Ok(())
    }
}

/// The touch controller.
pub struct Touch(());

impl Touch {
    pub fn init() -> Result<Self, EspError> {
        // SAFETY: plain driver call.
        check(unsafe { supren_touch_init() })?;
        Ok(Self(()))
    }

    /// Current contacts, written to the front of `points`.
    pub fn read(&mut self, points: &mut [TouchPoint; MAX_TOUCH_POINTS]) -> Result<usize, EspError> {
        // SAFETY: `points` has room for MAX_TOUCH_POINTS entries.
        let n = unsafe { supren_touch_read(points.as_mut_ptr(), MAX_TOUCH_POINTS as u32) };
        if n < 0 { Err(EspError(-n)) } else { Ok(n as usize) }
    }
}
