/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Board drivers: panel, touch,
//! frame buffer drawing, shared I2C bus.
//!
//! Hardware here: DSI scanout (`display`), backlight PWM (`backlight`), GT911
//! (`touch`). Fills use the AXI GDMA, and scaling and the blends after a
//! scale the PPA (see `dma`); other blending runs on the CPU (`gfx`).

use core::cell::{RefCell, UnsafeCell};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::i2c::master::I2c;
use esp_hal::peripherals::{GPIO7, GPIO8, GPIO23, GPIO32, GPIO33, I2C0, LEDC, MIPI_DSI, VDMA_CH0};

use crate::backlight::Backlight;
use crate::display::{self, Display as Panel};

pub use crate::touch::{MAX_TOUCH_POINTS, TouchPoint};

/// The peripherals the board drivers take over, handed to [`install`] once.
pub struct BoardPins {
    pub dsi: MIPI_DSI<'static>,
    pub vdma: VDMA_CH0<'static>,
    pub lcd_reset: GPIO33<'static>,
    pub ledc: LEDC<'static>,
    pub backlight: GPIO32<'static>,
    pub i2c: I2C0<'static>,
    pub sda: GPIO7<'static>,
    pub scl: GPIO8<'static>,
    pub touch_reset: GPIO23<'static>,
}

/// [`BoardPins`] with every part individually takeable.
#[derive(Default)]
struct Parts {
    panel: Option<(MIPI_DSI<'static>, VDMA_CH0<'static>, GPIO33<'static>)>,
    backlight: Option<(LEDC<'static>, GPIO32<'static>)>,
    i2c: Option<(I2C0<'static>, GPIO7<'static>, GPIO8<'static>)>,
    touch_reset: Option<GPIO23<'static>>,
}

static PARTS: Mutex<RefCell<Option<Parts>>> = Mutex::new(RefCell::new(None));
static I2C: Bus = Bus { busy: AtomicBool::new(false), i2c: UnsafeCell::new(None) };

/// The I2C bus, for the task that set `busy`.
struct Bus {
    busy: AtomicBool,
    i2c: UnsafeCell<Option<I2c<'static, Blocking>>>,
}

// SAFETY: `with_i2c` is the only access, and `busy` lets in one at a time.
unsafe impl Sync for Bus {}

/// Store the board's peripherals for the drivers' `init()` calls. Call once
/// at start-up; a second call replaces parts not yet taken.
pub fn install(pins: BoardPins) {
    let parts = Parts {
        panel: Some((pins.dsi, pins.vdma, pins.lcd_reset)),
        backlight: Some((pins.ledc, pins.backlight)),
        i2c: Some((pins.i2c, pins.sda, pins.scl)),
        touch_reset: Some(pins.touch_reset),
    };
    critical_section::with(|cs| *PARTS.borrow(cs).borrow_mut() = Some(parts));
}

/// Install only the I2C pins, for bring-up code that owns the other
/// peripherals itself.
pub fn install_i2c(i2c: I2C0<'static>, sda: GPIO7<'static>, scl: GPIO8<'static>) {
    critical_section::with(|cs| {
        PARTS.borrow(cs).borrow_mut().get_or_insert_with(Parts::default).i2c = Some((i2c, sda, scl));
    });
}

fn take<R>(f: impl FnOnce(&mut Parts) -> Option<R>) -> Option<R> {
    critical_section::with(|cs| PARTS.borrow(cs).borrow_mut().as_mut().and_then(f))
}

/// Run `f` on the shared I2C bus (GT911 now, ES8311 later). The bus is built
/// on first use. `None` if the pins were never installed. The other core waits
/// for the transfer (a few hundred microseconds), and interrupts do not: the
/// display's cannot be that late. So not for interrupts, nor inside `f`.
pub fn with_i2c<R>(f: impl FnOnce(&mut I2c<'static, Blocking>) -> R) -> Option<R> {
    while I2C.busy.swap(true, Ordering::Acquire) {
        core::hint::spin_loop();
    }
    // SAFETY: `busy` was not set, so nothing else has the bus until it is cleared.
    let bus = unsafe { &mut *I2C.i2c.get() };
    if bus.is_none() {
        *bus = take(|p| p.i2c.take()).map(|(i2c, sda, scl)| crate::touch::i2c_bus(i2c, sda, scl));
    }
    let result = bus.as_mut().map(f);
    I2C.busy.store(false, Ordering::Release);
    result
}

/// ESP-IDF error code from a board call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EspError(pub i32);

const ESP_ERR_NO_MEM: i32 = 0x101;
const ESP_ERR_INVALID_STATE: i32 = 0x103;
const ESP_ERR_NOT_FOUND: i32 = 0x105;

/// A block of a foreground picture (`fg`, `fg_pic_w` wide, black
/// transparent) to blend at half opacity at `x, y`: its `w x h` block at
/// column `fg_x`, row `y`. In the frame buffer's own (turned) coordinates,
/// with `fg` stored turned too (see [`FrameBuffer`]).
#[derive(Clone, Copy)]
pub struct Blend {
    pub fg: *const u16,
    pub fg_pic_w: u32,
    pub x: u32,
    pub fg_x: u32,
    pub w: u32,
    pub y: u32,
    pub h: u32,
}

impl Blend {
    pub const EMPTY: Self = Self { fg: core::ptr::null(), fg_pic_w: 0, x: 0, fg_x: 0, w: 0, y: 0, h: 0 };
}

/// Microseconds spent in (CPU) scaled blits and blends, for display
/// statistics.
pub static PPA_SCALE_US: AtomicU32 = AtomicU32::new(0);
pub static PPA_BLEND_US: AtomicU32 = AtomicU32::new(0);

static PRESENTED: AtomicU32 = AtomicU32::new(0);
/// Frames sent to the panel since it started (panel refreshes, not renders).
pub fn scanout_frames() -> u32 {
    esp_hal::mipi_dsi::dpi::frames_done()
}

/// Rows of a picture shown with [`Display::present_lines_at`], and the bytes of internal RAM it takes.
pub const LINES: u32 = 240;
pub use esp_hal::mipi_dsi::dpi::LINE_MEMORY;

/// Whether the panel uses the memory given to [`Display::present_lines_at`], or will soon.
pub fn uses_line_memory() -> bool {
    esp_hal::mipi_dsi::dpi::uses_line_memory()
}

pub use esp_hal::mipi_dsi::dpi::late_lines;

/// Frames presented since boot by any app (renders, not panel refreshes).
pub fn presented_frames() -> u32 {
    PRESENTED.load(Ordering::Relaxed)
}

/// The panel with three RGB565 frame buffers in PSRAM.
///
/// One buffer is scanned out, one may be queued to become the front at the
/// next frame, and the third is free to draw. esp-hal's ring of three
/// buffers gives exactly that: the back buffer is always the one scanned two
/// commits ago. So a frame can be composed while the previous one waits;
/// only presenting again waits, and only if the queued frame is not yet
/// being scanned out.
pub struct Display {
    panel: Panel,
    backlight: Backlight,
    /// A frame was committed and may not be on screen yet.
    queued: bool,
}

// SAFETY: the frame buffers and DPI state are owned by this value for the
// program's lifetime and only reached through `&mut Display`.
unsafe impl Send for Display {}

impl Display {
    /// Bring up the panel and its backlight (0 %). Call once.
    pub fn init() -> Result<Self, EspError> {
        let (dsi, vdma, reset) = take(|p| p.panel.take()).ok_or(EspError(ESP_ERR_INVALID_STATE))?;
        let (ledc, pin) = take(|p| p.backlight.take()).ok_or(EspError(ESP_ERR_INVALID_STATE))?;
        let panel = Panel::new::<3>(dsi, vdma, reset).map_err(|e| match e {
            display::DisplayError::NoMemory => EspError(ESP_ERR_NO_MEM),
            _ => EspError(ESP_ERR_NOT_FOUND),
        })?;
        let backlight = Backlight::new(ledc, pin);
        Ok(Self { panel, backlight, queued: false })
    }

    pub fn width(&self) -> u16 {
        self.panel.width()
    }

    pub fn height(&self) -> u16 {
        self.panel.height()
    }

    pub fn set_backlight(&mut self, percent: u8) -> Result<(), EspError> {
        self.backlight.set(percent);
        Ok(())
    }

    /// The free buffer, for drawing the next frame.
    pub fn back_buffer(&mut self) -> FrameBuffer<'_> {
        let (width, height) = (self.panel.width(), self.panel.height());
        FrameBuffer { pixels: self.panel.back_buffer(), width, height, stride: usize::from(width) }
    }

    /// The free buffer for [`crate::jpeg::decode`]: with room for a
    /// screen-sized picture's last blocks. Stored turned, like all buffers.
    pub fn back_buffer_in_blocks(&mut self) -> &mut [u16] {
        self.panel.back_buffer_in_blocks()
    }

    /// Waits until [`scanout_frames`] is `count` (at most a few frames), and
    /// the last presented frame is being scanned out.
    pub async fn wait_until(&mut self, count: u32) {
        if self.queued {
            self.panel.wait_committed().await;
            self.queued = false;
        }
        self.panel.wait_frames(count).await;
    }

    /// [`Self::present`] as if called once [`scanout_frames`] is `count` (at
    /// most a few frames), without waiting: the display's interrupt does it.
    /// For a task that may not run on time.
    pub async fn present_at(&mut self, count: u32) {
        if self.queued {
            self.panel.wait_committed().await;
        }
        self.panel.present_at(count);
        self.queued = true;
        PRESENTED.fetch_add(1, Ordering::Relaxed);
    }

    /// [`Self::present_at`] for a picture in the first [`LINES`] rows, which the panel stretches to
    /// its height. The refresh then reads 60 % less PSRAM, which the emulator gets.
    ///
    /// # Safety
    /// `memory` is [`LINE_MEMORY`] bytes of internal RAM aligned to 128. Nothing else uses it until
    /// something is presented in another way, and then until [`uses_line_memory`] is `false`.
    pub async unsafe fn present_lines_at(&mut self, count: u32, memory: *mut u8) {
        if self.queued {
            self.panel.wait_committed().await;
        }
        // SAFETY: per the caller.
        unsafe { self.panel.present_lines_at(count, memory) };
        self.queued = true;
        PRESENTED.fetch_add(1, Ordering::Relaxed);
    }

    /// Queue the buffer last returned by [`Display::back_buffer`] to be
    /// scanned out from the next frame. Returns without waiting; if a
    /// frame is already queued, first waits until it is being scanned out.
    pub async fn present(&mut self) -> Result<(), EspError> {
        if self.queued {
            self.panel.wait_committed().await;
        }
        self.panel.present();
        self.queued = true;
        PRESENTED.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

/// A frame buffer being drawn: RGB565, row-major.
///
/// The panel shows its buffer upside down in the case, and not every panel
/// takes the command that would turn it: the picture is turned here
/// instead. The drawing methods take upright (screen) coordinates and draw
/// turned 180 degrees. `row_mut`, `pixels_mut`, `as_mut_ptr` and [`Blend`]
/// are the buffer as stored: what goes there must be turned already
/// (`frame_ui::Canvas::turned` draws so).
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

    /// RGB565 storage and its row stride in pixels.
    pub fn pixels_mut(&mut self) -> (&mut [u16], usize) {
        (self.pixels, self.stride)
    }

    /// Raw pixels, for copies that run while this borrow is held.
    pub fn as_mut_ptr(&mut self) -> *mut u16 {
        self.pixels.as_mut_ptr()
    }

    pub fn fill(&mut self, color: u16) {
        self.fill_rect(0, 0, i32::from(self.width), i32::from(self.height), color);
    }

    /// The stored top-left corner of the upright `w x h` rectangle at `x, y`.
    fn turned(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
        (i32::from(self.width) - x.saturating_add(w), i32::from(self.height) - y.saturating_add(h))
    }

    /// [`Self::turned`] for a picture that must fit: `None` if it does not.
    fn turned_fit(&self, x: u32, y: u32, w: u32, h: u32) -> Option<(u32, u32)> {
        Some((u32::from(self.width).checked_sub(x.checked_add(w)?)?, u32::from(self.height).checked_sub(y.checked_add(h)?)?))
    }

    /// Fill the clipped rectangle with `color`: by DMA when it is large, else
    /// (or if the DMA is unavailable) on the CPU.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        let (x, y) = self.turned(x, y, w, h);
        let x0 = x.clamp(0, i32::from(self.width)) as usize;
        let x1 = x.saturating_add(w).clamp(0, i32::from(self.width)) as usize;
        let y0 = y.clamp(0, i32::from(self.height));
        let y1 = y.saturating_add(h).clamp(0, i32::from(self.height));
        if x1 > x0 && y1 > y0 && (x1 - x0) * (y1 - y0) as usize * 2 >= crate::dma::MIN_DMA_BYTES {
            // SAFETY: the clipped rectangle lies inside this frame buffer,
            // which is exclusively borrowed.
            let done = unsafe {
                crate::dma::fill_rows(self.pixels.as_mut_ptr(), self.stride, x0, x1, y0 as usize, y1 as usize, color)
            };
            if done {
                return;
            }
        }
        for row in y0..y1 {
            if let Some(span) = self.row_mut(row as u16).and_then(|r| r.get_mut(x0..x1)) {
                fill_span(span, color);
            }
        }
    }

    /// Scale `image` to fit inside the frame (aspect preserved, centered).
    /// A screen-sized image is a straight copy. Software, nearest neighbour.
    pub fn blit_fit(&mut self, image: &crate::gfx::Image) -> bool {
        if self.stride != usize::from(self.width) {
            return false;
        }
        // SAFETY: `pixels` is the whole frame buffer, exclusively borrowed.
        unsafe {
            crate::gfx::blit_fit_turned_raw(image, self.pixels.as_mut_ptr(), u32::from(self.width), u32::from(self.height), 2, false)
        }
    }

    /// Scale `image` by a whole `factor` with its top-left at `x, y`, each
    /// pixel an exact square: the PPA always filters, which blurs pixel art.
    /// The DMA writes the rows out, yielding while it runs; the CPU does it
    /// all if the DMA is busy. False (nothing drawn) if it would not fit.
    /// The DMA cannot turn a picture: `image` must be stored turned.
    pub async fn blit_integer(&mut self, image: &crate::gfx::Image, x: u32, y: u32, factor: u32) -> bool {
        let width = usize::from(self.width);
        let (w, h, f) = (image.width as usize, image.height as usize, factor as usize);
        let Some((x, y)) = self.turned_fit(x, y, image.width * factor, image.height * factor) else {
            return false;
        };
        if self.stride != width || f == 0 || x as usize + w * f > width || y as usize + h * f > usize::from(self.height) {
            return false;
        }
        // SAFETY: the rectangle fits (checked above) in the frame buffer,
        // exclusively borrowed for the call, and `image` is borrowed too.
        let done = unsafe {
            crate::dma::integer_scale(
                self.pixels.as_mut_ptr(), width, x as usize, y as usize, image.pixels(), image.pic_w as usize, w, h, f,
            )
        }
        .await;
        done || self.blit_integer_cpu(image, x, y, factor)
    }

    /// [`Self::blit_integer`] on the CPU, `x, y` as stored.
    fn blit_integer_cpu(&mut self, image: &crate::gfx::Image, x: u32, y: u32, factor: u32) -> bool {
        let width = usize::from(self.width);
        let (w, h, f) = (image.width as usize, image.height as usize, factor as usize);
        let (x, y) = (x as usize, y as usize);
        if self.stride != width || f == 0 || x + w * f > width || y + h * f > usize::from(self.height) {
            return false;
        }
        for (sy, row) in image.pixels().chunks_exact(image.pic_w as usize).take(h).enumerate() {
            let first = (y + sy * f) * width + x;
            let Some(out) = self.pixels.get_mut(first..first + w * f) else {
                return false;
            };
            for (block, &pixel) in out.chunks_exact_mut(f).zip(row) {
                block.fill(pixel);
            }
            // The other rows of the block repeat it (in bounds: checked above).
            for copy in 1..f {
                self.pixels.copy_within(first..first + w * f, first + copy * width);
            }
        }
        true
    }

    /// Scale `image` by `scale` (a multiple of 1/16) with its top-left at
    /// `x, y`.
    pub fn blit_scaled(&mut self, image: &crate::gfx::Image, x: u32, y: u32, scale: f32) -> bool {
        self.blit_region_scaled(image, crate::gfx::Region::whole(image), x, y, scale)
    }

    /// As [`Self::blit_scaled`], yielding to other tasks while the PPA
    /// runs (a GBA frame's scale takes ~5.6 ms, which held up the renderer
    /// sharing this core).
    pub async fn blit_scaled_offloaded(&mut self, image: &crate::gfx::Image, x: u32, y: u32, scale: f32) -> bool {
        let start = crate::now_us();
        let ok = self.blit_region_scaled_async(image, crate::gfx::Region::whole(image), x, y, scale).await;
        PPA_SCALE_US.fetch_add(crate::now_us().wrapping_sub(start) as u32, Ordering::Relaxed);
        ok
    }

    /// Blend blocks of `fg` (`fg_pic_w` wide, black transparent) at half
    /// opacity over this buffer: each block is (destination x, source
    /// column, width, first row, rows), at the same rows in both. False if
    /// one was rejected (blocks before it are done). Runs inline. As
    /// [`Blend`], in stored coordinates.
    pub async fn blend_half_keyed_offloaded(&mut self, fg: &[u16], fg_pic_w: u32, blocks: &[(u32, u32, u32, u32, u32)]) -> bool {
        if self.stride != usize::from(self.width) || fg_pic_w == 0 || blocks.len() > 4 {
            return false;
        }
        let rows = ((fg.len() / fg_pic_w as usize) as u32).min(u32::from(self.height));
        if blocks.iter().any(|&(_, _, _, y, h)| y + h > rows) {
            return false;
        }
        let start = crate::now_us();
        let ok = blocks.iter().all(|&(x, fg_x, w, y, h)| {
            // SAFETY: row `y` lies inside `fg` (checked above).
            let pixels = unsafe { fg.as_ptr().add((y * fg_pic_w) as usize) };
            let fg = crate::gfx::Foreground { pixels, pic_w: fg_pic_w, x: fg_x, w, h };
            // SAFETY: `pixels` is the whole frame buffer, exclusively borrowed.
            unsafe { crate::gfx::blend_half_keyed_raw(self.pixels.as_mut_ptr(), u32::from(self.width), u32::from(self.height), x, y, fg) }
        });
        PPA_BLEND_US.fetch_add(crate::now_us().wrapping_sub(start) as u32, Ordering::Relaxed);
        ok
    }

    /// [`Self::blit_scaled_offloaded`], then blend `blends` over the result.
    /// False if the blit or a blend was rejected. Other tasks run while the
    /// PPA does it all (the CPU blends if the PPA refuses).
    pub async fn blit_scaled_blended_offloaded(
        &mut self,
        image: &crate::gfx::Image,
        x: u32,
        y: u32,
        scale: f32,
        blends: &[Blend],
    ) -> bool {
        if self.stride != usize::from(self.width) || blends.len() > crate::dma::BLENDS {
            return false;
        }
        let (width, height) = (u32::from(self.width), u32::from(self.height));
        // SAFETY: the caller's foregrounds stay untouched meanwhile, and only
        // the scale below writes the frame buffer.
        let queued = unsafe { crate::dma::blend_queue(blends, &mut self.pixels[..], (width, height), false, true) };
        let start = crate::now_us();
        let scaled = self.blit_region_scaled_async(image, crate::gfx::Region::whole(image), x, y, scale).await;
        let blended_at = crate::now_us();
        PPA_SCALE_US.fetch_add(blended_at.wrapping_sub(start) as u32, Ordering::Relaxed);
        if !scaled {
            return false;
        }
        let ok = match queued {
            Some(job) => job.wait().await,
            None => blends.iter().all(|blend| {
                // SAFETY: the caller's blocks lie inside their pictures.
                let pixels = unsafe { blend.fg.add((blend.y * blend.fg_pic_w) as usize) };
                let fg = crate::gfx::Foreground { pixels, pic_w: blend.fg_pic_w, x: blend.fg_x, w: blend.w, h: blend.h };
                // SAFETY: `pixels` is the whole frame buffer, exclusively borrowed.
                unsafe { crate::gfx::blend_half_keyed_raw(self.pixels.as_mut_ptr(), width, height, blend.x, blend.y, fg) }
            }),
        };
        PPA_BLEND_US.fetch_add(crate::now_us().wrapping_sub(blended_at) as u32, Ordering::Relaxed);
        ok
    }

    /// [`Self::blit_region_scaled`], yielding to other tasks while the PPA
    /// runs. `image` must stay untouched until this completes.
    pub async fn blit_region_scaled_async(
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
        let Some((x, y)) = self.turned_scaled(image, region, x, y, scale) else {
            return false;
        };
        // SAFETY: `pixels` is the whole frame buffer, exclusively borrowed
        // for the whole call.
        unsafe {
            crate::gfx::blit_region_scaled_raw_async(
                image,
                region,
                self.pixels.as_mut_ptr(),
                u32::from(self.width),
                u32::from(self.height),
                x,
                y,
                scale,
                2,
            )
            .await
        }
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
        let Some((x, y)) = self.turned_scaled(image, region, x, y, scale) else {
            return false;
        };
        // SAFETY: `pixels` is the whole frame buffer, exclusively borrowed.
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
                2,
            )
        }
    }

    /// Centre a 4:3 console picture using separate PPA scales in sixteenths.
    pub async fn blit_console(&mut self, image: &crate::gfx::Image, max_width: u32, lines: bool, blends: &[Blend], dirty: bool) -> (bool, bool) {
        if self.stride != usize::from(self.width) || image.width == 0 || image.height == 0 {
            return (false, false);
        }
        let (dw, dh) = (u32::from(self.width), u32::from(self.height));
        let target = max_width.min(dw).min(dh * 4 / 3);
        let mut sx = target * 16 / image.width;
        // The panel stretches the lines itself.
        let mut sy = if lines { 16 } else { target * 12 / image.height };
        let rows = if lines { LINES } else { dh };
        // The PPA writes complete 2×2 blocks.
        while image.width * sx / 16 % 2 != 0 {
            sx -= 1;
        }
        while image.height * sy / 16 % 2 != 0 {
            sy -= 1;
        }
        let (w, h) = (image.width * sx / 16, image.height * sy / 16);
        let (x, y) = (((dw - w) / 2) & !1, ((rows - h) / 2) & !1);
        // SAFETY: foreground strips stay live and unchanged until the job ends.
        let queued = unsafe { crate::dma::blend_queue(blends, self.pixels, (dw, dh), true, dirty) };
        if crate::dma::srm_stretch(image, self.pixels, (dw, dh), x, y, (sx, sy)).await {
            return (true, match queued {
                Some(job) => job.wait().await,
                None => false,
            });
        }
        drop(queued);
        {
            static LOGGED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
            if !LOGGED.swap(true, core::sync::atomic::Ordering::Relaxed) {
                log::warn!(
                    "blit_console: srm_stretch failed! img={}x{} pic_w={} dst={}x{} pos={},{} size={}x{} scale=({},{})",
                    image.width, image.height, image.pic_w, dw, dh, x, y, w, h, sx, sy
                );
            }
        }
        // The PPA can be busy. Match its 180-degree panel orientation.
        let pixels = image.pixels();
        for row in 0..h {
            let src = (row * 16 / sy * image.pic_w) as usize;
            let dest = ((rows - 1 - y - row) * dw + dw - x - w) as usize;
            for (i, out) in self.pixels[dest..dest + w as usize].iter_mut().rev().enumerate() {
                *out = pixels[src + i * 16 / sx as usize];
            }
        }
        (true, false)
    }

    /// Where `region` of `image` scaled by `scale` goes when drawn upright
    /// at `x, y`: `None` if it does not fit.
    fn turned_scaled(&self, image: &crate::gfx::Image, region: crate::gfx::Region, x: u32, y: u32, scale: f32) -> Option<(u32, u32)> {
        let region = region.clipped(image);
        let scale16 = crate::gfx::scale_16ths(scale).max(1);
        self.turned_fit(x, y, region.width * scale16 / 16, region.height * scale16 / 16)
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
            if x >= usize::from(self.width) || y >= usize::from(self.height) {
                continue;
            }
            let (x, y) = (usize::from(self.width) - 1 - x, usize::from(self.height) - 1 - y);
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
pub struct Touch(crate::touch::Touch);

impl Touch {
    pub fn init() -> Result<Self, EspError> {
        let reset = take(|p| p.touch_reset.take()).ok_or(EspError(ESP_ERR_INVALID_STATE))?;
        crate::touch::Touch::new(reset).map(Self).map_err(|_| EspError(ESP_ERR_NOT_FOUND))
    }

    /// Current contacts, written to the front of `points`.
    pub fn read(&mut self, points: &mut [TouchPoint; MAX_TOUCH_POINTS]) -> Result<usize, EspError> {
        self.0.read(points).map_err(|_| EspError(ESP_ERR_INVALID_STATE))
    }
}
