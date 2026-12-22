/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Frame renderer and touch navigation.

use core::fmt::Write;

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_10X20;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics::text::Text;
use frame_ui::screens::{home, music, overlay, recipes, scores, settings, status};
use frame_ui::touch::{Event, Finger};
use frame_ui::{Canvas, Rect};
use log::{info, warn};

use crate::files::GameSystem;
use platform::board::{Display, FrameBuffer, MAX_TOUCH_POINTS, Touch, TouchPoint};

/// Backlight percentage from settings.
pub static BRIGHTNESS: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(80);
/// How long the photo screen's controls stay up after a tap or a touch.
const OVERLAY_MS: u32 = 8_000;

/// Latest touch contacts, shared from the touch task to the renderer.
static CONTACTS: Mutex<
    CriticalSectionRawMutex,
    core::cell::Cell<([TouchPoint; MAX_TOUCH_POINTS], usize)>,
> = Mutex::new(core::cell::Cell::new((
    [TouchPoint {
        x: 0,
        y: 0,
        strength: 0,
        id: 0,
    }; MAX_TOUCH_POINTS],
    0,
)));

static TOUCH_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub fn spawn(spawner: Spawner) {
    if !platform::gfx::init() {
        warn!("PPA unavailable; CPU fills");
    }
    match Display::init() {
        Ok(display) => {
            crate::task_stats::spawn(spawner, "render", render(display, spawner).unwrap())
        }
        Err(e) => warn!("display init failed: {:?}", e),
    }
    match Touch::init() {
        Ok(touch) => crate::task_stats::spawn(spawner, "touch_poll", touch_poll(touch).unwrap()),
        Err(e) => warn!("touch init failed: {:?}", e),
    }
}

#[embassy_executor::task]
async fn touch_poll(mut touch: Touch) {
    // SAFETY: the future holds only `Touch` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
    let mut previous_x = None;
    loop {
        let n = touch.read(&mut points).unwrap_or(0);
        CONTACTS.lock(|c| c.set((points, n)));
        let x = (n > 0).then(|| points[0].x);
        if x != previous_x {
            TOUCH_CHANGED.signal(());
        }
        if x.is_some() && previous_x.is_none() {
            info!("touch down at {},{}", points[0].x, points[0].y);
        }
        previous_x = x;
        Timer::after(Duration::from_millis(16)).await;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Status,
    Settings,
    Photo,
    Game,
    /// The game library (`library`).
    Library,
    /// The apps (`frame_ui::screens::home`).
    Home,
    /// The board-game score keeper.
    Scores,
    /// Recipes, step by step.
    Recipes,
    /// The song list (`frame_ui::screens::music`).
    Music,
}

impl Mode {
    /// Where a plain tap leads (photo mode uses long press instead).
    fn next(self) -> Self {
        match self {
            Mode::Status | Mode::Game | Mode::Settings | Mode::Library | Mode::Home | Mode::Scores | Mode::Recipes | Mode::Music => Mode::Photo,
            Mode::Photo => Mode::Home,
        }
    }
}

/// Whether an emulator is running (the Game screen has something to show).
pub fn game_running() -> bool {
    running_system().is_some()
}

fn running_system() -> Option<GameSystem> {
    use core::sync::atomic::Ordering::Acquire;
    if crate::gba::RUNNING.load(Acquire) {
        Some(GameSystem::Gba)
    } else if crate::nes::RUNNING.load(Acquire) {
        Some(GameSystem::Nes)
    } else if crate::gameboy::RUNNING.load(Acquire) {
        Some(GameSystem::GameBoy)
    } else if crate::pico8::RUNNING.load(Acquire) {
        Some(GameSystem::Pico8)
    } else {
        None
    }
}

/// Upright drawing on the back buffer, stored turned (see `FrameBuffer`).
fn canvas<'a>(fb: &'a mut FrameBuffer<'_>) -> Canvas<'a> {
    let (width, height) = (i32::from(fb.width()), i32::from(fb.height()));
    let (pixels, stride) = fb.pixels_mut();
    Canvas::with_stride(pixels, width, height, stride).turned()
}

/// Where an upright rectangle of the screen is stored (see `FrameBuffer`).
fn turned(r: Rect) -> Rect {
    Rect::new(1024 - r.right(), 600 - r.bottom(), r.w, r.h)
}

/// Clear upright `rect` of a stored-turned control strip that shows the
/// upright columns from `x_origin`, then draw the controls clipped to it.
/// Turned, the upright left strip holds the screen's right columns.
fn redraw_strip(surface: &mut [u16], x_origin: i32, rect: Rect, draw: impl FnOnce(&mut Canvas)) {
    let side = frame_ui::screens::gamepad::SIDE;
    let stored = turned(rect);
    let x = (stored.x - (1024 - x_origin - side)) as usize;
    let side = side as usize;
    for y in stored.y as usize..stored.bottom() as usize {
        let start = y * side + x;
        if let Some(row) = surface.get_mut(start..start + rect.w as usize) {
            row.fill(0);
        }
    }
    let start = stored.y as usize * side + x;
    let Some(surface) = surface.get_mut(start..) else { return };
    draw(&mut Canvas::with_clip_stride(surface, 1024, 600, side, rect).turned());
}

/// The game controls drawn once into their own buffer whenever they change,
/// kept as runs of visible pixels, and blended over each game frame at half
/// opacity. Black is transparent.
struct ControlsOverlay {
    state: Option<(bool, u16)>,
    /// (row, first column, start in `pixels`, length).
    spans: alloc::vec::Vec<(u16, u16, u32, u16)>,
    pixels: alloc::vec::Vec<u16>,
    /// The controls occupy only the two 190 px margins. Keep persistent
    /// cropped raster buffers there instead of allocating/scanning a full
    /// 1024x600 surface on every held-button transition.
    left: alloc::vec::Vec<u16>,
    right: alloc::vec::Vec<u16>,
    /// Whether the PPA blends like `composite_rgb565_span` (tested once).
    hardware: Option<bool>,
    /// What `left`/`right` hold on the PPA path (spans are not kept there),
    /// and the row bands of each strip that cover the picture.
    strip_state: Option<(bool, u16)>,
    strip_bands: [[Option<(u32, u32)>; 4]; 2],
}

/// Development (`KAMENO_PPA_BENCH`): PPA blend cost by block shape, and a
/// CPU blend of the same pixels, to choose how controls are laid over games.
fn ppa_blend_bench() {
    const W: u32 = 512;
    const H: u32 = 256;
    let Some(mut bg) = platform::gfx::Image::blank(W, H) else { return };
    let fg = alloc::vec![0x7befu16; (W * H) as usize];
    let target = bg.pixels_mut().as_mut_ptr();
    // Same 32768 pixels each: (width, height).
    for (w, h) in [(512u32, 64u32), (256, 128), (128, 256), (64, 256)] {
        let source = platform::gfx::Foreground { pixels: fg.as_ptr(), pic_w: W, x: 0, w, h };
        let start = platform::now_us();
        for _ in 0..4 {
            // SAFETY: `bg` is a whole aligned picture and `fg` covers the block.
            unsafe { platform::gfx::blend_half_keyed_raw(target, W, H, 0, 0, source) };
        }
        let us = platform::now_us().wrapping_sub(start) / 4;
        info!("ppa bench: blend {}x{} ({} px) {} us", w, h, w * h, us);
    }
    let start = platform::now_us();
    {
        let pixels = bg.pixels_mut();
        for row in 0..256usize {
            let base = row * W as usize;
            composite_rgb565_span(&mut pixels[base..base + 128], &fg[base..base + 128], false);
        }
    }
    info!("ppa bench: CPU blend 128x256 {} us", platform::now_us().wrapping_sub(start));
}

/// Blend a test pattern on the PPA and compare with the CPU blend.
fn hardware_blend_matches() -> bool {
    const W: u32 = 64;
    const H: u32 = 8;
    let Some(mut bg) = platform::gfx::Image::blank(W, H) else { return false };
    let mut fg = alloc::vec![0u16; (W * H) as usize];
    let mut expected = alloc::vec![0u16; (W * H) as usize];
    {
        let pixels = bg.pixels_mut();
        for (i, (b, f)) in pixels.iter_mut().zip(fg.iter_mut()).enumerate() {
            let hash = (i as u32).wrapping_mul(2_654_435_761);
            *b = (hash >> 16) as u16;
            *f = if i % 3 == 0 { 0 } else { (hash >> 3) as u16 | 1 };
        }
        for ((e, &b), &f) in expected.iter_mut().zip(pixels.iter()).zip(fg.iter()) {
            *e = if f == 0 { b } else { ((f >> 1) & 0x7bef) + ((b >> 1) & 0x7bef) };
        }
    }
    let target = bg.pixels_mut().as_mut_ptr();
    let source = platform::gfx::Foreground { pixels: fg.as_ptr(), pic_w: W, x: 0, w: W, h: H };
    // SAFETY: `bg` is a whole aligned picture and `fg` matches the block.
    if !unsafe { platform::gfx::blend_half_keyed_raw(target, W, H, 0, 0, source) } {
        return false;
    }
    let near = |a: u16, b: u16, shift: u16, mask: u16, slack: i32| {
        (i32::from((a >> shift) & mask) - i32::from((b >> shift) & mask)).abs() <= slack
    };
    let matches = bg
        .pixels_mut()
        .iter()
        .zip(&expected)
        .all(|(&got, &want)| near(got, want, 11, 31, 1) && near(got, want, 5, 63, 2) && near(got, want, 0, 31, 1));
    if !matches {
        let got = bg.pixels_mut();
        info!(
            "gba display: PPA blend test differs: got {:04x} {:04x} {:04x}, want {:04x} {:04x} {:04x}",
            got[0], got[1], got[2], expected[0], expected[1], expected[2]
        );
    }
    matches
}

impl Default for ControlsOverlay {
    fn default() -> Self {
        let side_pixels = (frame_ui::screens::gamepad::SIDE * Self::HEIGHT) as usize;
        Self {
            state: None,
            spans: alloc::vec::Vec::new(),
            pixels: alloc::vec::Vec::new(),
            left: alloc::vec![0; side_pixels],
            right: alloc::vec![0; side_pixels],
            hardware: None,
            strip_state: None,
            strip_bands: [[None; 4]; 2],
        }
    }
}

impl ControlsOverlay {
    const WIDTH: i32 = 1024;
    const HEIGHT: i32 = 600;

    fn rebuild(&mut self, visible: bool, held: u16) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.left.fill(0);
        self.right.fill(0);
        crate::game_controls::draw(
            &mut Canvas::with_clip_stride(
                &mut self.left,
                Self::WIDTH,
                Self::HEIGHT,
                side as usize,
                Rect::new(0, 0, side, Self::HEIGHT),
            )
            .turned(),
            visible,
            held,
            true,
        );
        crate::game_controls::draw(
            &mut Canvas::with_clip_stride(
                &mut self.right,
                Self::WIDTH,
                Self::HEIGHT,
                side as usize,
                Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT),
            )
            .turned(),
            visible,
            held,
            true,
        );
        self.spans.clear();
        self.pixels.clear();
        // Spans in stored columns: turned, `left` is the screen's right.
        Self::append_spans(&mut self.spans, &mut self.pixels, &self.left, Self::WIDTH - side);
        Self::append_spans(&mut self.spans, &mut self.pixels, &self.right, 0);
        self.state = Some((visible, held));
    }

    fn append_spans(
        spans: &mut alloc::vec::Vec<(u16, u16, u32, u16)>,
        pixels: &mut alloc::vec::Vec<u16>,
        surface: &[u16],
        x_origin: i32,
    ) {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        for (row, line) in surface.chunks_exact(side).enumerate() {
            let mut x = 0;
            while x < line.len() {
                let Some(start) = line[x..]
                    .iter()
                    .position(|&p| p != 0)
                    .map(|offset| x + offset)
                else {
                    break;
                };
                let end = line[start..]
                    .iter()
                    .position(|&p| p == 0)
                    .map_or(line.len(), |offset| start + offset);
                let screen_x = x_origin as usize + start;
                // Keep each RGB565 source run at the same 32-bit alignment
                // parity as its framebuffer destination. The packed blend
                // path can then process pairs after at most one scalar pixel.
                if (pixels.len() ^ screen_x) & 1 != 0 {
                    pixels.push(0);
                }
                spans.push((
                    row as u16,
                    screen_x as u16,
                    pixels.len() as u32,
                    (end - start) as u16,
                ));
                pixels.extend_from_slice(&line[start..end]);
                x = end;
            }
        }
    }

    /// Widgets and the buttons they show, for redrawing only what a press
    /// changed (see `GameMargins`, plus the GBA shoulder buttons).
    const WIDGETS: [(u16, Rect); 7] = {
        use frame_ui::screens::gamepad::{A, B, DOWN, L, LEFT, R, RIGHT, SELECT, START, UP};
        [
            ((UP | DOWN | LEFT | RIGHT) as u16, Rect::new(0, 276, 190, 192)),
            (A as u16, Rect::new(928, 290, 96, 100)),
            (B as u16, Rect::new(840, 360, 96, 96)),
            (SELECT as u16, Rect::new(20, 528, 150, 50)),
            (START as u16, Rect::new(854, 528, 150, 50)),
            (L, Rect::new(60, 146, 68, 68)),
            (R, Rect::new(896, 146, 68, 68)),
        ]
    };

    /// Bring `left`/`right` up to date for the PPA path: everything when
    /// the controls are shown or hidden, else only the pressed or released
    /// widgets. Returns whether anything was drawn.
    fn update_strips(&mut self, visible: bool, held: u16, picture_x: u32, picture_end: u32) -> bool {
        let side = frame_ui::screens::gamepad::SIDE;
        match self.strip_state {
            Some((was_visible, old)) if was_visible == visible => {
                let changed = old ^ held;
                if changed == 0 || !visible {
                    self.strip_state = Some((visible, held));
                    return false;
                }
                for (mask, rect) in Self::WIDGETS {
                    if changed & mask != 0 {
                        let (surface, origin) =
                            if rect.x < side { (&mut self.left, 0) } else { (&mut self.right, Self::WIDTH - side) };
                        Self::redraw_rect(surface, origin, rect, visible, held);
                    }
                }
            }
            _ => {
                self.left.fill(0);
                self.right.fill(0);
                Self::redraw_rect(&mut self.left, 0, Rect::new(0, 0, side, Self::HEIGHT), visible, held);
                Self::redraw_rect(&mut self.right, Self::WIDTH - side, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT), visible, held);
                // The strips' stored columns over the (stored) picture.
                let right_x = (Self::WIDTH - side) as u32;
                let (start, end) = (Self::WIDTH as u32 - picture_end, Self::WIDTH as u32 - picture_x);
                self.strip_bands = [
                    Self::strip_bands(&self.left, 0..end.saturating_sub(right_x) as usize),
                    Self::strip_bands(&self.right, start as usize..side as usize),
                ];
            }
        }
        self.strip_state = Some((visible, held));
        true
    }

    /// Clear `rect` (upright) of a strip and draw the controls clipped to it.
    fn redraw_rect(surface: &mut [u16], x_origin: i32, rect: Rect, visible: bool, held: u16) {
        redraw_strip(surface, x_origin, rect, |c| crate::game_controls::draw(c, visible, held, true));
    }

    /// Row bands of a strip with control pixels in `columns`, merging gaps
    /// under 24 rows (at most four; the last absorbs any more).
    fn strip_bands(strip: &[u16], columns: core::ops::Range<usize>) -> [Option<(u32, u32)>; 4] {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let mut bands: [Option<(u32, u32)>; 4] = [None; 4];
        let mut count = 0;
        for (row, line) in strip.chunks_exact(side).enumerate() {
            if !line.get(columns.clone()).is_some_and(|cols| cols.iter().any(|&p| p != 0)) {
                continue;
            }
            let row = row as u32;
            match bands[..count].last_mut() {
                Some(Some((first, rows))) if row < *first + *rows + 24 || count == 4 => {
                    *rows = row + 1 - *first;
                }
                _ => {
                    bands[count] = Some((row, 1));
                    count += 1;
                }
            }
        }
        bands
    }

    /// The controls over the black margins (columns outside the picture),
    /// at half brightness, straight from the strips, in upright `rows`.
    fn write_margins(&self, fb: &mut FrameBuffer<'_>, picture_x: usize, picture_end: usize, rows: core::ops::Range<usize>) {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let right_x = Self::WIDTH as usize - side;
        // As stored (turned): the stored left margin comes from the upright
        // right strip.
        let (width, height) = (Self::WIDTH as usize, Self::HEIGHT as usize);
        let (picture_x, picture_end) = (width - picture_end, width - picture_x);
        let rows = height.saturating_sub(rows.end)..height.saturating_sub(rows.start);
        let (target, stride) = fb.pixels_mut();
        for row in rows {
            let (Some(out), Some(src)) = (target.get_mut(row * stride..row * stride + picture_x), self.right.get(row * side..row * side + picture_x)) else {
                break;
            };
            for (d, &p) in out.iter_mut().zip(src) {
                *d = (p >> 1) & 0x7bef;
            }
            let width = Self::WIDTH as usize - picture_end;
            let from = row * side + (picture_end - right_x);
            let (Some(out), Some(src)) = (target.get_mut(row * stride + picture_end..row * stride + picture_end + width), self.left.get(from..from + width)) else {
                break;
            };
            for (d, &p) in out.iter_mut().zip(src) {
                *d = (p >> 1) & 0x7bef;
            }
        }
    }

    /// Blend the controls over the picture on the PPA, in the row bands
    /// that hold them. False: use the CPU.
    /// The PPA blends for the controls over the picture: the strips' row
    /// bands (with the controls hidden that is just the menu buttons).
    fn blends(&self, picture_x: u32, picture_width: u32) -> ([platform::board::Blend; 8], usize) {
        let side = frame_ui::screens::gamepad::SIDE as u32;
        let right_x = Self::WIDTH as u32 - side;
        // Stored (turned) coordinates, as `Blend` takes them: the stored
        // left side comes from the upright right strip.
        let start = Self::WIDTH as u32 - picture_x - picture_width;
        let end = Self::WIDTH as u32 - picture_x;
        let mut list = [platform::board::Blend::EMPTY; 8];
        let mut count = 0;
        for (fg, bands, x, fg_x, w) in [
            (&self.right, &self.strip_bands[1], start, start, side.saturating_sub(start)),
            (&self.left, &self.strip_bands[0], right_x, 0, end.saturating_sub(right_x)),
        ] {
            if w == 0 {
                continue;
            }
            for &(y, h) in bands.iter().flatten() {
                if let Some(slot) = list.get_mut(count) {
                    *slot = platform::board::Blend { fg: fg.as_ptr(), fg_pic_w: side, x, fg_x, w, y, h };
                    count += 1;
                }
            }
        }
        (list, count)
    }

    #[allow(dead_code)]
    async fn blend_over_picture(&self, fb: &mut FrameBuffer<'_>, picture_x: u32, picture_width: u32) -> bool {
        let side = frame_ui::screens::gamepad::SIDE as u32;
        let right_x = Self::WIDTH as u32 - side;
        let start = Self::WIDTH as u32 - picture_x - picture_width;
        let end = Self::WIDTH as u32 - picture_x;
        let mut ok = true;
        for (fg, bands, x, fg_x, w) in [
            (&self.right, &self.strip_bands[1], start, start, side.saturating_sub(start)),
            (&self.left, &self.strip_bands[0], right_x, 0, end.saturating_sub(right_x)),
        ] {
            if w == 0 || !ok {
                continue;
            }
            let mut blocks = [(0u32, 0u32, 0u32, 0u32, 0u32); 4];
            let n = bands.iter().flatten().count();
            for (slot, &(y, h)) in blocks.iter_mut().zip(bands.iter().flatten()) {
                *slot = (x, fg_x, w, y, h);
            }
            ok = n == 0 || fb.blend_half_keyed_offloaded(fg, side, &blocks[..n]).await;
        }
        ok
    }

    fn draw_over(
        &mut self,
        fb: &mut FrameBuffer<'_>,
        visible: bool,
        held: u16,
        picture_x: usize,
        picture_width: usize,
    ) {
        if self.state != Some((visible, held)) {
            self.rebuild(visible, held);
        }
        // The spans are in stored (turned) columns.
        let picture_x = Self::WIDTH as usize - picture_x - picture_width;
        let (target, stride) = fb.pixels_mut();
        for &(row, x, start, len) in &self.spans {
            let x = usize::from(x);
            let mut offset = 0;
            let end = x + usize::from(len);
            while offset < usize::from(len) {
                let screen_x = x + offset;
                let over_picture = (picture_x..picture_x + picture_width).contains(&screen_x);
                let segment_end = if over_picture {
                    end.min(picture_x + picture_width)
                } else if screen_x < picture_x {
                    end.min(picture_x)
                } else {
                    end
                };
                let segment_len = segment_end - screen_x;
                let to = usize::from(row) * stride + screen_x;
                let source_start = start as usize + offset;
                let (Some(out), Some(source)) = (
                    target.get_mut(to..to + segment_len),
                    self.pixels.get(source_start..source_start + segment_len),
                ) else {
                    break;
                };
                composite_rgb565_span(out, source, !over_picture);
                offset += segment_len;
            }
        }
    }
}

/// Composite two RGB565 spans. The packed path preserves the renderer's
/// original per-channel floor-half operation while doing two pixels per
/// aligned load/store. `over_black` writes the exact 50%-over-black result.
fn composite_rgb565_span(out: &mut [u16], source: &[u16], over_black: bool) {
    const HALF_MASK: u32 = 0x7bef_7bef;
    let len = out.len().min(source.len());
    let mut i = 0;
    let target_ptr = out.as_mut_ptr();
    let source_ptr = source.as_ptr();
    let same_alignment = (target_ptr as usize ^ source_ptr as usize) & 3 == 0;

    if !cfg!(target_endian = "little") || !same_alignment {
        for (dst, &src) in out.iter_mut().zip(source).take(len) {
            *dst = if over_black {
                (src >> 1) & 0x7bef
            } else {
                ((src >> 1) & 0x7bef) + ((*dst >> 1) & 0x7bef)
            };
        }
        return;
    }

    if len > 0 && (target_ptr as usize & 3) != 0 {
        let src = source[0];
        out[0] = if over_black {
            (src >> 1) & 0x7bef
        } else {
            ((src >> 1) & 0x7bef) + ((out[0] >> 1) & 0x7bef)
        };
        i = 1;
    }

    while i + 1 < len {
        // Both spans have matching 32-bit alignment and i is aligned after
        // the optional scalar head, so these two-word accesses are aligned.
        let src = unsafe { source_ptr.add(i).cast::<u32>().read() };
        let value = if over_black {
            (src >> 1) & HALF_MASK
        } else {
            let dst = unsafe { target_ptr.add(i).cast::<u32>().read() };
            ((src >> 1) & HALF_MASK) + ((dst >> 1) & HALF_MASK)
        };
        unsafe { target_ptr.add(i).cast::<u32>().write(value) };
        i += 2;
    }

    if i < len {
        let src = source[i];
        out[i] = if over_black {
            (src >> 1) & 0x7bef
        } else {
            ((src >> 1) & 0x7bef) + ((out[i] >> 1) & 0x7bef)
        };
    }
}

/// Cached, opaque controls for the PICO/GB/NES margins. Held-button changes
/// rerasterize only the widget that changed; visibility changes rebuild both
/// margins. Back buffers receive only the changed widget rectangles.
struct GameMargins {
    /// (controls shown, buttons held, GBA shoulder buttons).
    state: Option<(bool, u16, bool)>,
    left: alloc::vec::Vec<u16>,
    right: alloc::vec::Vec<u16>,
}

impl Default for GameMargins {
    fn default() -> Self {
        let side_pixels = (frame_ui::screens::gamepad::SIDE * Self::HEIGHT) as usize;
        Self {
            state: None,
            left: alloc::vec![0; side_pixels],
            right: alloc::vec![0; side_pixels],
        }
    }
}

impl GameMargins {
    const WIDTH: i32 = 1024;
    const HEIGHT: i32 = 600;

    fn update(&mut self, visible: bool, held: u16, shoulders: bool) {
        match self.state {
            Some((was_visible, old_held, had_shoulders)) if was_visible == visible && had_shoulders == shoulders => {
                if visible {
                    for (mask, rect) in ControlsOverlay::WIDGETS {
                        if (old_held ^ held) & mask != 0 {
                            self.redraw_rect(rect, visible, held, shoulders);
                        }
                    }
                }
            }
            _ => self.redraw_all(visible, held, shoulders),
        }
        self.state = Some((visible, held, shoulders));
    }

    fn redraw_all(&mut self, visible: bool, held: u16, shoulders: bool) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.left.fill(0);
        self.right.fill(0);
        Self::redraw_surface(&mut self.left, 0, Rect::new(0, 0, side, Self::HEIGHT), visible, held, shoulders);
        Self::redraw_surface(&mut self.right, Self::WIDTH - side, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT), visible, held, shoulders);
    }

    fn redraw_rect(&mut self, rect: Rect, visible: bool, held: u16, shoulders: bool) {
        let side = frame_ui::screens::gamepad::SIDE;
        if rect.x < side {
            Self::redraw_surface(&mut self.left, 0, rect, visible, held, shoulders);
        } else {
            Self::redraw_surface(&mut self.right, Self::WIDTH - side, rect, visible, held, shoulders);
        }
    }

    fn redraw_surface(surface: &mut [u16], x_origin: i32, rect: Rect, visible: bool, held: u16, shoulders: bool) {
        redraw_strip(surface, x_origin, rect, |c| crate::game_controls::draw(c, visible, held, shoulders));
    }

    fn copy_all(&self, fb: &mut FrameBuffer<'_>) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.copy_rect(fb, Rect::new(0, 0, side, Self::HEIGHT));
        self.copy_rect(fb, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT));
    }

    fn copy_changed(&self, fb: &mut FrameBuffer<'_>, changed: u16) {
        for (mask, rect) in ControlsOverlay::WIDGETS {
            if changed & mask != 0 {
                self.copy_rect(fb, rect);
            }
        }
    }

    fn copy_rect(&self, fb: &mut FrameBuffer<'_>, rect: Rect) {
        let (target, stride) = fb.pixels_mut();
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let x_origin = if rect.x < side as i32 {
            0
        } else {
            Self::WIDTH - side as i32
        };
        let source_surface = if x_origin == 0 {
            &self.left
        } else {
            &self.right
        };
        // Both stored turned: the same stored rectangle in each.
        let stored = turned(rect);
        let source_x = (stored.x - (Self::WIDTH - x_origin - side as i32)) as usize;
        for row in stored.y as usize..stored.bottom() as usize {
            let source = row * side + source_x;
            let destination = row * stride + stored.x as usize;
            let width = rect.w as usize;
            let (Some(out), Some(src)) = (target.get_mut(destination..destination + width), source_surface.get(source..source + width)) else {
                break;
            };
            out.copy_from_slice(src);
        }
    }
}

/// The battery's last reading, 0 before the first.
pub static BATTERY_MV: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
const BATTERY_CHECK_MS: u32 = 10_000;
/// Under load: a cell this low is all but empty.
const BATTERY_OFF_MV: u32 = 3200;
/// Readings in a row (so a moment's load doesn't count).
const BATTERY_OFF_READINGS: u32 = 3;
const BATTERY_LOW_MV: u32 = 3450;

fn draw_battery_off(fb: &mut FrameBuffer<'_>) {
    use frame_ui::fonts::{BODY, TITLE};
    use frame_ui::widgets::theme;
    let mut c = canvas(fb);
    c.fill(theme::BG_BOTTOM);
    c.text_centered(&TITLE, frame_ui::Rect::new(0, 220, 1024, 60), theme::DANGER, "Battery low");
    c.text_centered(&BODY, frame_ui::Rect::new(0, 300, 1024, 50), theme::MUTED, "Turning off. Kameno starts again once it is charged.");
}

fn draw_home(fb: &mut FrameBuffer<'_>, pressed: Option<home::Target>) {
    let wifi = crate::wifi_probe::STATUS.lock(|s| *s.borrow());
    let mv = BATTERY_MV.load(core::sync::atomic::Ordering::Relaxed);
    let mut subtitle = crate::sd_probe::Summary::new();
    if mv < platform::battery::ABSENT_MV {
        subtitle.set(format_args!("{}", wifi.as_str()));
    } else if mv < BATTERY_LOW_MV {
        subtitle.set(format_args!("Battery low ({}%): please charge   {}", platform::battery::percent(mv), wifi.as_str()));
    } else {
        subtitle.set(format_args!("Battery {}%   {}", platform::battery::percent(mv), wifi.as_str()));
    }
    let photos = crate::photo::GALLERY.lock(|g| g.borrow().count);
    let mut photo_line = crate::sd_probe::Summary::new();
    match photos {
        0 => photo_line.set(format_args!("No photos yet")),
        1 => photo_line.set(format_args!("1 photo")),
        n => photo_line.set(format_args!("{n} photos")),
    }
    // Copied out of the player's lock: drawing takes milliseconds.
    let mut title = heapless::String::<{ crate::files::UPLOAD_NAME_MAX }>::new();
    let mut playlist = heapless::String::<{ crate::files::FOLDER_MAX }>::new();
    let (music, playlists) = crate::music::now(|n| {
        let _ = title.push_str(n.title);
        let _ = playlist.push_str(n.playlist);
        (n.music, n.playlists)
    });
    let model = home::Model {
        details: [photo_line.as_str(), "Your library", "Step by step", "Board games"],
        subtitle: subtitle.as_str(),
        music,
        title: &title,
        playlist: &playlist,
        playlists,
        pressed,
    };
    home::draw(&mut canvas(fb), &model);
}

/// The song list from `scroll`, and what is playing.
fn draw_music(fb: &mut FrameBuffer<'_>, scroll: usize, pressed: Option<music::Target>) {
    // Copied out of the player's lock: drawing takes milliseconds.
    let mut names = [crate::files::TrackName::EMPTY; music::PAGE];
    let n = crate::music::names(scroll, &mut names);
    let shown: [&str; music::PAGE] = core::array::from_fn(|i| names.get(i).map_or("", |t| t.title()));
    let mut title = heapless::String::<{ crate::files::UPLOAD_NAME_MAX }>::new();
    let mut playlist = heapless::String::<{ crate::files::FOLDER_MAX }>::new();
    let (state, playlists, track, count, shuffle) = crate::music::now(|n| {
        let _ = title.push_str(n.title);
        let _ = playlist.push_str(n.playlist);
        (n.music, n.playlists, n.track, n.count, n.shuffle)
    });
    let mut subtitle = crate::sd_probe::Summary::new();
    match count {
        0 => subtitle.set(format_args!("{}", playlist.as_str())),
        1 => subtitle.set(format_args!("{}, 1 song", playlist.as_str())),
        n => subtitle.set(format_args!("{}, {} songs", playlist.as_str(), n)),
    }
    let model = music::Model {
        names: shown.get(..n).unwrap_or(&[]),
        total: count,
        scroll,
        current: (count > 0).then_some(track),
        music: state,
        title: &title,
        subtitle: subtitle.as_str(),
        playlist: &playlist,
        playlists,
        shuffle,
        pressed,
    };
    music::draw(&mut canvas(fb), &model);
}

/// The song list's layout for a tap (names are not needed to hit-test).
fn music_target(scroll: usize, x: i32, y: i32) -> Option<(music::Target, music::Action)> {
    let blanks = [""; music::PAGE];
    let (state, playlists, count) = crate::music::now(|n| (n.music, n.playlists, n.count));
    let shown = count.saturating_sub(scroll).min(music::PAGE);
    let model = music::Model {
        names: blanks.get(..shown).unwrap_or(&[]),
        total: count,
        scroll,
        current: None,
        music: state,
        title: "",
        subtitle: "",
        playlist: "",
        playlists,
        shuffle: false,
        pressed: None,
    };
    music::target(&model, x, y).map(|t| (t, music::action(&model, t)))
}

fn draw_status(fb: &mut FrameBuffer<'_>) {
    use crate::sd_probe::Summary;
    use core::sync::atomic::Ordering::Relaxed;

    let mut panel = Summary::new();
    let rate = crate::PANEL_CENTI_HZ.load(Relaxed);
    if rate == 0 {
        panel.set(format_args!("Measuring"));
    } else {
        panel.set(format_args!("{}.{:02} Hz", rate / 100, rate % 100));
    }
    let loads = crate::protocol::CPU_LOAD_X10.each_ref().map(|load| {
        let mut line = Summary::new();
        let load = load.load(Relaxed);
        let _ = write!(line, "{}.{}%", load / 10, load % 10);
        line
    });
    let sd = crate::sd_probe::SUMMARY.lock(|s| *s.borrow());
    let wifi = crate::wifi_probe::STATUS.lock(|s| *s.borrow());
    let photo = crate::photo::CAPTION.lock(|s| *s.borrow());
    status::draw(
        &mut canvas(fb),
        &status::Model {
            panel_rate: panel.as_str(),
            core_load: loads.each_ref().map(Summary::as_str),
            sd: sd.as_str(),
            wifi: wifi.as_str(),
            photo: photo.as_str(),
        },
    );
}

#[embassy_executor::task]
async fn render(mut display: Display, spawner: Spawner) {
    // SAFETY: the future holds only `Display` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::viewer::spawn_copiers(spawner);

    let width = i32::from(display.width());
    let height = i32::from(display.height());
    info!("render: {}x{}", width, height);

    let big = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);
    let mut status_drawn_at = None;
    let mut settings_press = None;
    let mut settings_preview = None;
    let mut applied_brightness = None;
    let mut mode = if crate::tasks::storage::get_cached_app_cache()
        .hardware_settings
        .start_in_photos
        == 1
    {
        Mode::Photo
    } else {
        Mode::Status
    };
    let mut settings_dirty = true;
    // The game library re-reads /ROMS each time it is opened.
    let mut library_stale = true;
    let mut swallow_touch = false;
    let mut settings_seen = 0usize;
    let mut home_press: Option<home::Target> = None;
    let mut home_seen = 0u32;
    let mut score_game: Option<&'static mut scores::Game> = None;
    let mut scores_press: Option<scores::Target> = None;
    let mut scores_second = 0u32;
    let mut music_scroll = 0usize;
    // Where the song list was when a drag began.
    let mut music_anchor = 0usize;
    let mut music_press: Option<(music::Target, music::Action)> = None;
    let mut music_seen = 0u32;
    // In PSRAM (~50 KiB): the recipes and the one open.
    let mut cook: Option<&'static mut crate::recipes::Cook> = None;
    let mut recipes_press: Option<recipes::Target> = None;
    let mut recipes_stale = true;
    let mut recipes_tick = 0u32;
    let mut timer_rang = false;
    // The photo screen shows a recipe's pictures, and goes back to it.
    let mut recipe_photos = false;
    // Home, Music, Scores and Recipes: a tap, or a drag (which is no tap).
    let mut finger = Finger::new();
    let mut battery_checked = 0u32.wrapping_sub(BATTERY_CHECK_MS);
    let mut battery_flat = 0u32;
    let mut game_controls = option_env!("KAMENO_BENCH_PLAY").is_some();
    if option_env!("KAMENO_PPA_BENCH").is_some() {
        ppa_blend_bench();
    }
    let mut gba_overlay = ControlsOverlay::default();
    // The GBA picture enlarged by a whole factor, for the PPA's last step.
    let mut gba_sharp: Option<platform::gfx::Image> = None;
    let mut display_rebuilds = (0u32, 0u32);
    let mut display_stats = (0u64, 0u64, 0u32);
    let mut picture_stats = (0u32, 0u32);
    let mut pico_display_stats = (0u32, 0u32);
    let mut game_last_draw = None;
    // Per frame buffer: its address and the overlay (controls shown, pressed
    // buttons, NES overscan crop) its margins were drawn for.
    let mut game_buffers = [(0, (false, 0, 0)); 3];
    let mut game_image: Option<platform::gfx::Image> = None;
    let mut game_margins = GameMargins::default();
    let mut touching = false;
    // Photo generation last drawn in photo mode (u32::MAX: none yet).
    let mut drawn_generation = u32::MAX;
    let mut drawn_position = (0, false);
    let mut gesture = crate::viewer::Gesture::new();
    // AXI-GDMA copier for the viewer (128-byte bursts: ~9 ms per frame).
    let mut dma = platform::dma::DmaCopier::with_burst(128).ok();
    if dma.is_none() {
        warn!("render: no DMA copier; photo viewer disabled");
    }
    let mut rect = if option_env!("KAMENO_APP_COPY") != Some("axi") {
        // SAFETY: the renderer is the only owner of the 2D copy engine.
        match unsafe { platform::dma::RectCopier::new() } {
            Ok(copier) => {
                info!("viewer: direct 2D DMA enabled");
                Some(copier)
            }
            Err(e) => {
                warn!("viewer: 2D DMA unavailable: {:?}", e);
                None
            }
        }
    } else {
        None
    };
    let mut last_input_ms = 0u32;
    // Photo-screen controls (music, brightness): shown by a tap until this
    // time (ms); the control a touch started on; what was last drawn.
    let mut overlay_until: Option<u32> = None;
    let mut overlay_press: Option<overlay::Target> = None;
    let mut overlay_touch = false;
    // The volume slider under the finger, saved when it lifts.
    let mut overlay_volume: Option<u8> = None;
    let mut overlay_drawn = (false, None, 0u8, 0u32, 0u8);
    let mut photo_window_ms = 0u32;
    let mut photo_frames = 0u32;
    let mut photo_us_max = 0u32;
    let mut photo_us_sum = 0u32;
    let mut photo_present_us = 0u32;
    let mut photo_unchanged = 0u32;
    let mut photo_manual = false;

    loop {
        let now_ms = (platform::now_us() / 1000) as u32;
        if recipe_photos && mode != Mode::Photo {
            recipe_photos = false;
            crate::photo::end_recipe();
        }
        // A recipe timer ran out: beep, and show it from the idle screens.
        if let Some(cook) = cook.as_deref_mut() {
            crate::music::alarm(cook.book.sounding(now_ms));
            let ringing = cook.book.ringing(now_ms);
            if ringing && !timer_rang && matches!(mode, Mode::Home | Mode::Photo) {
                cook.book.show_recipe();
                mode = Mode::Recipes;
                settings_dirty = true;
            }
            timer_rang = ringing;
        }
        // A flat battery: say so, then power off (the boot checks it again).
        if now_ms.wrapping_sub(battery_checked) >= BATTERY_CHECK_MS {
            battery_checked = now_ms;
            let mv = platform::battery::millivolts().unwrap_or(0);
            BATTERY_MV.store(mv, core::sync::atomic::Ordering::Relaxed);
            // Home shows the level.
            settings_dirty |= mode == Mode::Home;
            let flat = (platform::battery::ABSENT_MV..BATTERY_OFF_MV).contains(&mv)
                || option_env!("KAMENO_TEST_BATTERY_OFF").is_some();
            battery_flat = if flat { battery_flat + 1 } else { 0 };
            if battery_flat >= BATTERY_OFF_READINGS {
                warn!("render: battery flat at {} mV", mv);
                draw_battery_off(&mut display.back_buffer());
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
                Timer::after(Duration::from_secs(4)).await;
                platform::battery::power_off();
            }
        }
        // An emulator is about to need the memory: free the decoded photos
        // here, the only place that may (nothing is being copied from them
        // between iterations).
        if crate::photo::releasing() {
            let freed = crate::photo::GALLERY.lock(|g| {
                let mut g = g.borrow_mut();
                (g.prev.take(), g.current.take(), g.next.take())
            });
            drop(freed);
        }
        let brightness = BRIGHTNESS.load(core::sync::atomic::Ordering::Relaxed);
        if applied_brightness != Some(brightness) {
            match display.set_backlight(brightness) {
                Ok(()) => {
                    applied_brightness = Some(brightness);
                    info!("render: backlight {}%", brightness);
                }
                Err(e) => warn!("render: could not set backlight: {:?}", e),
            }
        }
        let (points, mut n) = CONTACTS.lock(|c| c.get());
        let pad_request =
            crate::controller::MODE_REQUEST.swap(false, core::sync::atomic::Ordering::AcqRel);
        // In photo mode taps come from the gesture (a drag is not a tap).
        // A touch that caused a screen change belongs to the old screen:
        // ignore it until the finger lifts.
        if swallow_touch {
            if n == 0 {
                swallow_touch = false;
            }
            n = 0;
        }
        let previous_mode = mode;
        if crate::sd_probe::SHOW_UPLOADED_GAME.swap(false, core::sync::atomic::Ordering::AcqRel) {
            mode = Mode::Game;
        }
        if crate::sd_probe::SHOW_LIBRARY.swap(false, core::sync::atomic::Ordering::AcqRel) {
            mode = Mode::Library;
        }
        if mode == Mode::Settings {
            let (x, y) = (i32::from(points[0].x), i32::from(points[0].y));
            let mut action = None;
            if n > 0 && !touching {
                settings_press = settings::target(x, y);
                action = crate::settings_screen::hit(x, y);
                if settings_press.is_some_and(|target| settings::slider_action(target, x).is_some())
                {
                    settings_preview = action.take();
                }
                settings_dirty = true;
            } else if n > 0
                && let Some(preview) =
                    settings_press.and_then(|target| settings::slider_action(target, x))
            {
                settings_dirty |= settings_preview != Some(preview);
                settings_preview = Some(preview);
            } else if n == 0 && touching {
                action = settings_preview.take();
                settings_press = None;
                settings_dirty = true;
            }
            if let Some(action) = action {
                match crate::settings_screen::apply(action).await {
                    crate::settings_screen::Action::Done => mode = Mode::Home,
                    crate::settings_screen::Action::Status => mode = Mode::Status,
                    crate::settings_screen::Action::None => {}
                }
            }
        }
        if n > 0 && !touching && mode == Mode::Library {
            touching = true;
            match crate::library::tap(i32::from(points[0].x), i32::from(points[0].y)).await {
                crate::library::Action::Back => mode = Mode::Home,
                crate::library::Action::Resume => mode = Mode::Game,
                // The upload path switches to the game once it is loaded.
                crate::library::Action::Started | crate::library::Action::None => {}
            }
            settings_dirty = true;
        }
        if n > 0 && !touching && mode == Mode::Game {
            match crate::game_controls::menu(points[0]) {
                Some(crate::game_controls::Menu::Controls) => {
                    game_controls = !game_controls;
                    swallow_touch = true;
                    n = 0;
                }
                Some(crate::game_controls::Menu::Photos) => mode = Mode::Home,
                Some(crate::game_controls::Menu::Games) => mode = Mode::Library,
                None => {}
            }
        }
        // Home, Music, Scores and Recipes act when the finger lifts, on what
        // it went down on, unless it moved away (a drag).
        let (x, y) = (i32::from(points[0].x), i32::from(points[0].y));
        let touch = finger.update(n > 0, x, y);
        let ((x0, y0), (dx, dy)) = (finger.start(), finger.delta());
        if mode == Mode::Home {
            if touch == Event::Down {
                let (music, playlists) = crate::music::now(|n| (n.music, n.playlists));
                home_press =
                    home::target(&home::Model { details: [""; 4], subtitle: "", music, title: "", playlist: "", playlists, pressed: None }, x, y);
                settings_dirty = true;
            } else if touch == Event::Drag && home_press.take().is_some() {
                settings_dirty = true;
            } else if touch == Event::Tap && let Some(target) = home_press.take() {
                settings_dirty = true;
                match target {
                    home::Target::App(home::App::Photos) => mode = Mode::Photo,
                    home::Target::App(home::App::Games) => mode = Mode::Library,
                    home::Target::App(home::App::Scores) => mode = Mode::Scores,
                    home::Target::App(home::App::Recipes) => {
                        recipes_stale = true;
                        mode = Mode::Recipes;
                    }
                    home::Target::App(home::App::Settings) => mode = Mode::Settings,
                    home::Target::PlayPause => crate::music::command(crate::music::Command::PlayPause),
                    home::Target::Next => crate::music::command(crate::music::Command::Next),
                    home::Target::Playlist => crate::music::command(crate::music::Command::NextPlaylist),
                    home::Target::Music => {
                        music_scroll = music::page_of(crate::music::now(|n| n.track));
                        mode = Mode::Music;
                    }
                }
            }
        }
        if mode == Mode::Music {
            if touch == Event::Down {
                music_press = music_target(music_scroll, x, y);
                music_anchor = music_scroll;
                settings_dirty = true;
            } else if touch == Event::Drag {
                settings_dirty |= music_press.take().is_some();
                let total = crate::music::now(|n| n.count);
                if let Some(first) = music::dragged(total, music_anchor, (x0, y0), dy) {
                    settings_dirty |= first != music_scroll;
                    music_scroll = first;
                }
            } else if touch == Event::Tap && let Some((_, action)) = music_press.take() {
                settings_dirty = true;
                use crate::music::{Command, command};
                match action {
                    music::Action::Back => mode = Mode::Home,
                    music::Action::Play(i) => command(Command::Play(i)),
                    music::Action::Scroll(first) => music_scroll = first,
                    music::Action::Shuffle => {
                        command(Command::Shuffle);
                        crate::music::save().await;
                    }
                    music::Action::NextPlaylist => {
                        command(Command::NextPlaylist);
                        music_scroll = 0;
                    }
                    music::Action::Previous => command(Command::Previous),
                    music::Action::PlayPause => command(Command::PlayPause),
                    music::Action::Next => command(Command::Next),
                }
            }
        }
        if mode == Mode::Scores {
            // In PSRAM: the game is ~1 KiB, kept out of this task's future.
            let game = &mut **score_game.get_or_insert_with(|| alloc::boxed::Box::leak(alloc::boxed::Box::new(scores::Game::new())));
            if touch == Event::Down {
                scores_press = scores::target(game, x, y);
                settings_dirty = true;
            } else if touch == Event::Drag && scores_press.take().is_some() {
                settings_dirty = true;
            } else if touch == Event::Tap && let Some(target) = scores_press.take() {
                settings_dirty = true;
                if game.tap(target, now_ms) {
                    mode = Mode::Home;
                }
            }
        }
        if mode == Mode::Recipes {
            let cook = &mut **cook.get_or_insert_with(crate::recipes::new);
            match touch {
                Event::Down => {
                    recipes_press = recipes::target(&cook.book, x, y);
                    settings_dirty = true;
                }
                Event::Drag => {
                    recipes_press = None;
                    cook.book.drag(x0, y0, dx, dy);
                    settings_dirty = true;
                }
                Event::DragEnd => {
                    cook.book.drag_end(x0, y0, dx, dy, now_ms);
                    settings_dirty = true;
                }
                Event::Tap => {
                    if let Some(target) = recipes_press.take() {
                        settings_dirty = true;
                        match cook.book.tap(target, now_ms) {
                            recipes::Action::Home => mode = Mode::Home,
                            recipes::Action::Load(i) => crate::recipes::load(cook, i).await,
                            recipes::Action::Save => crate::recipes::save(cook).await,
                            recipes::Action::Delete => crate::recipes::delete(cook).await,
                            recipes::Action::Pictures => {
                                crate::photo::show_recipe(cook.book.cooking());
                                recipe_photos = true;
                                mode = Mode::Photo;
                            }
                            recipes::Action::None => {}
                        }
                    }
                }
                Event::None => {}
            }
        }
        if n > 0 && !touching && mode == Mode::Status {
            match status::hit(i32::from(points[0].x), i32::from(points[0].y)) {
                Some(status::Action::Settings) => mode = Mode::Settings,
                Some(status::Action::Photos) => mode = Mode::Photo,
                None => {}
            }
        }
        if pad_request {
            mode = mode.next();
        }
        touching = n > 0;
        let system = running_system();
        let shoulders = system == Some(GameSystem::Gba);
        if system == Some(GameSystem::Pico8) && game_last_draw.is_none() {
            pico_display_stats = (0, 0);
        }
        crate::game_controls::update(
            if mode == Mode::Game && game_controls && !swallow_touch {
                points.get(..n).unwrap_or(&[])
            } else {
                &[]
            },
            shoulders,
        );
        if mode != previous_mode {
            if previous_mode == Mode::Game
                && mode != Mode::Game
                && game_last_draw.is_some_and(|(previous, _, _)| previous == Some(GameSystem::Pico8))
            {
                info!(
                    "Pico8 display final: {} pictures presented, {} superseded, {} pending",
                    pico_display_stats.0,
                    pico_display_stats.1,
                    crate::pico8::PICTURES.pending_count(),
                );
            }
            crate::sd_probe::set_game_visible(mode == Mode::Game);
            drawn_generation = u32::MAX;
            status_drawn_at = None;
            settings_press = None;
            settings_preview = None;
            (home_press, music_press, scores_press, recipes_press) = (None, None, None, None);
            game_last_draw = None;
            picture_stats = (0, 0);
            game_buffers.fill((0, (false, 0, 0)));
            photo_frames = 0;
            settings_dirty = true;
            swallow_touch = n > 0;
            gesture = crate::viewer::Gesture::new();
            info!("render: {:?} mode", mode);
            library_stale |= mode == Mode::Library;
            if swallow_touch {
                continue;
            }
        }

        if mode == Mode::Game {
            use core::sync::atomic::Ordering::Relaxed;
            let is_nes = system == Some(GameSystem::Nes);
            let frames = match system {
                Some(GameSystem::Nes) => crate::nes::FRAMES.load(Relaxed),
                Some(GameSystem::GameBoy) => crate::gameboy::FRAMES.load(Relaxed),
                Some(GameSystem::Gba) => crate::gba::PICTURES.generation().unwrap_or_default(),
                Some(GameSystem::Pico8) => crate::pico8::PICTURES.generation().unwrap_or_default(),
                None => {
                    Timer::after(Duration::from_millis(16)).await;
                    continue;
                }
            };
            // A crop change resizes the picture, so its margins are redrawn.
            let region = crate::nes::visible_region();
            let mut held = crate::game_controls::pressed_with_shoulders();
            if option_env!("KAMENO_BENCH_PLAY").is_some() {
                held |= match system {
                    Some(GameSystem::Gba) => {
                        crate::gba::benchmark_buttons(crate::gba::FRAMES.load(Relaxed))
                    }
                    Some(GameSystem::Pico8) => {
                        crate::pico8::benchmark_buttons(crate::pico8::FRAMES.load(Relaxed))
                    }
                    _ => 0,
                };
            }
            // GBA picture between the controls (smaller) instead of under them.
            let gba_fit = shoulders && crate::tasks::storage::read_cached(|cache| cache.hardware_settings.gba_fit) == 1;
            // A crop or layout change resizes the picture and redraws the margins.
            let overlay = (game_controls, held, if is_nes { region.width } else { u32::from(gba_fit) });
            let mut frame_key = (system, frames, overlay);
            let deferred_picture = matches!(system, Some(GameSystem::Gba | GameSystem::Pico8));
            // The game's next picture will carry any changed controls. An
            // overlay-only update would scale the previous picture again and
            // could hold the back buffer when the next picture arrives.
            if game_last_draw.is_some_and(|(previous_system, previous_frame, previous_overlay)| {
                previous_system == system
                    && previous_frame == frames
                    && (deferred_picture || previous_overlay == overlay)
            }) {
                Timer::after(Duration::from_millis(2)).await;
                continue;
            }
            if game_last_draw.is_some_and(|(previous, _, _)| previous != system) {
                game_buffers.fill((0, (false, 0, 0)));
                picture_stats = (0, 0);
            }
            if system == Some(GameSystem::GameBoy) && game_image.is_none() {
                game_image = platform::gfx::Image::blank(
                    crate::gameboy::WIDTH as u32,
                    crate::gameboy::HEIGHT as u32,
                );
            }
            {
                let mut fb = display.back_buffer();
                let address = fb.as_mut_ptr() as usize;
                let cached = game_buffers.iter().position(|(ptr, _)| *ptr == address);
                let margins_dirty = cached.is_none_or(|i| game_buffers[i].1 != overlay);
                // What this buffer showed last, before it is updated below.
                let buffer_overlay = cached.map(|i| game_buffers[i].1);
                if margins_dirty {
                    let crop_dirty = cached.is_none_or(|i| game_buffers[i].1.2 != overlay.2);
                    let previous_overlay = cached.map(|i| game_buffers[i].1);
                    // The GBA's PPA path rewrites its margins itself, only
                    // where the controls changed: no clearing first.
                    if crop_dirty {
                        fb.fill(0);
                    } else if shoulders && (gba_fit || gba_overlay.hardware != Some(true)) {
                        let side = frame_ui::screens::gamepad::SIDE;
                        fb.fill_rect(0, 0, side, height, 0);
                        fb.fill_rect(width - side, 0, side, height, 0);
                    }
                    if shoulders && !gba_fit {
                        // The GBA picture and the overlay pass cover all of
                        // the controls once the PPA path runs.
                        if gba_overlay.hardware != Some(true) {
                            crate::game_controls::draw(&mut canvas(&mut fb), overlay.0, overlay.1, true);
                        }
                    } else {
                        game_margins.update(overlay.0, overlay.1, shoulders);
                        let redraw_all = crop_dirty
                            || previous_overlay.is_none_or(|previous| previous.0 != overlay.0);
                        if redraw_all {
                            game_margins.copy_all(&mut fb);
                        } else if let Some(previous) = previous_overlay {
                            if previous.0 {
                                game_margins.copy_changed(&mut fb, previous.1 ^ overlay.1);
                            }
                        }
                    }
                    if let Some(i) =
                        cached.or_else(|| game_buffers.iter().position(|(ptr, _)| *ptr == 0))
                    {
                        game_buffers[i] = (address, overlay);
                    }
                }
                if is_nes {
                    // The part a TV showed (see nes::visible_region), centered.
                    let scale = crate::nes::display_scale(region);
                    let (w, h) = (
                        (region.width as f32 * scale) as u32,
                        (region.height as f32 * scale) as u32,
                    );
                    // The slot stays held across the PPA wait, which yields.
                    let frame = crate::nes::acquire_latest_frame();
                    if let Some(image) = frame.image() {
                        // Even offsets: the PPA writes 2x2 blocks and refuses odd ones
                        // (240 px wide scales to 630, centred at x = 197).
                        fb.blit_region_scaled_async(image, region, ((1024 - w) / 2) & !1, ((600 - h) / 2) & !1, scale).await;
                    }
                } else if gba_fit {
                    // 630x420 between the controls: nothing laid over it.
                    // Even offsets: the PPA refuses x = 197 and the CPU
                    // scaled every frame instead.
                    const SCALE: f32 = 2.625;
                    let picture_width = (crate::gba::WIDTH as f32 * SCALE) as u32;
                    let picture_height = (crate::gba::HEIGHT as f32 * SCALE) as u32;
                    let (x, y) = (((1024 - picture_width) / 2) & !1, ((600 - picture_height) / 2) & !1);
                    let Some((generation, _)) = crate::gba::PICTURES
                        .blit_latest_sharp_blended(&mut fb, x, y, SCALE, &mut gba_sharp, &[])
                        .await
                    else {
                        Timer::after(Duration::from_millis(2)).await;
                        continue;
                    };
                    frame_key.1 = generation;
                } else if shoulders {
                    // The full panel height, 900x600, with the menu buttons
                    // and any on-screen controls laid over the picture.
                    const SCALE: f32 = 3.75;
                    let picture_width = (crate::gba::WIDTH as f32 * SCALE) as u32;
                    let picture_x = (1024 - picture_width) / 2;
                    let hardware = *gba_overlay.hardware.get_or_insert_with(|| {
                        let ok = hardware_blend_matches();
                        info!("gba display: controls blended by the {}", if ok { "PPA" } else { "CPU" });
                        ok
                    });
                    // Controls first (only what a press changed), then the
                    // picture scaled and the controls blended over it in one
                    // PPA job. The margins hold the same blend every frame:
                    // they are written when this buffer's controls change.
                    let picture_end = picture_x + picture_width;
                    let mut blends = ([platform::board::Blend::EMPTY; 8], 0);
                    if hardware {
                        let start = platform::now_us();
                        if gba_overlay.update_strips(overlay.0, overlay.1, picture_x, picture_end) {
                            display_rebuilds.0 += 1;
                            display_rebuilds.1 += platform::now_us().wrapping_sub(start) as u32;
                        }
                        if margins_dirty {
                            let (x, end) = (picture_x as usize, picture_end as usize);
                            match buffer_overlay {
                                // Only presses changed: the rows of the widgets they changed.
                                Some((visible, held, crop)) if visible == overlay.0 && crop == overlay.2 => {
                                    for (mask, rect) in ControlsOverlay::WIDGETS {
                                        if (held ^ overlay.1) & mask != 0 {
                                            gba_overlay.write_margins(&mut fb, x, end, rect.y as usize..rect.bottom() as usize);
                                        }
                                    }
                                }
                                _ => gba_overlay.write_margins(&mut fb, x, end, 0..ControlsOverlay::HEIGHT as usize),
                            }
                        }
                        blends = gba_overlay.blends(picture_x, picture_width);
                        if display_rebuilds.0 == 1 && display_stats.2 < 3 {
                            let px: u32 = blends.0[..blends.1].iter().map(|b| b.w * b.h).sum();
                            info!("gba display: {} blend blocks, {} pixels", blends.1, px);
                            for b in &blends.0[..blends.1] {
                                info!("  blend x {} y {} {}x{}", b.x, b.y, b.w, b.h);
                            }
                        }
                    }
                    let blit_start = platform::now_us();
                    let Some((generation, blended)) = crate::gba::PICTURES
                        .blit_latest_sharp_blended(&mut fb, picture_x, 0, SCALE, &mut gba_sharp, &blends.0[..blends.1])
                        .await
                    else {
                        Timer::after(Duration::from_millis(2)).await;
                        continue;
                    };
                    frame_key.1 = generation;
                    let overlay_start = platform::now_us();
                    if !hardware || !blended {
                        if gba_overlay.state != Some((overlay.0, overlay.1)) {
                            let start = platform::now_us();
                            gba_overlay.rebuild(overlay.0, overlay.1);
                            display_rebuilds.0 += 1;
                            display_rebuilds.1 += platform::now_us().wrapping_sub(start) as u32;
                        }
                        gba_overlay.draw_over(&mut fb, overlay.0, overlay.1, picture_x as usize, picture_width as usize);
                    }
                    let done = platform::now_us();
                    display_stats.0 += overlay_start.wrapping_sub(blit_start);
                    display_stats.1 += done.wrapping_sub(overlay_start);
                    display_stats.2 += 1;
                    if display_stats.2 == 300 {
                        use core::sync::atomic::Ordering::Relaxed as R;
                        let (sync_us, ppa_us) = platform::gfx::take_times();
                        info!("gba display: cache write-back {} us, PPA operations {} us per frame", sync_us / 300, ppa_us / 300);
                        info!(
                            "gba display: blit avg {} us (PPA {}), overlay avg {} us (PPA {}); {} control rebuilds, {} us each",
                            display_stats.0 / 300,
                            platform::board::PPA_SCALE_US.swap(0, R) / 300,
                            display_stats.1 / 300,
                            platform::board::PPA_BLEND_US.swap(0, R) / 300,
                            display_rebuilds.0,
                            display_rebuilds.1 / display_rebuilds.0.max(1),
                        );
                        display_stats = (0, 0, 0);
                        display_rebuilds = (0, 0);
                    }
                } else if system == Some(GameSystem::Pico8) {
                    // 576x576, centered between the touch controls.
                    let side = crate::pico8::PICTURE;
                    let Some(generation) = crate::pico8::PICTURES
                        .blit_next_pending(&mut fb, (1024 - side) / 2, (600 - side) / 2, crate::pico8::SCALE)
                        .await
                    else {
                        Timer::after(Duration::from_millis(2)).await;
                        continue;
                    };
                    frame_key.1 = generation;
                } else if let Some(image) = game_image.as_mut() {
                    let pixels = image.pixels_mut();
                    crate::gameboy::with_latest_frame(|frame| {
                        let colors = crate::gameboy::frame_colors(frame);
                        // Stored turned: `blit_integer` copies it as it is.
                        for (dst, src) in pixels
                            .chunks_exact_mut(crate::gameboy::WIDTH)
                            .rev()
                            .zip(frame.pixels.iter())
                        {
                            for (d, &i) in dst.iter_mut().rev().zip(src) {
                                *d = colors.get(usize::from(i)).copied().unwrap_or(0);
                            }
                        }
                    });
                    // 4x: 640x576, centered, square pixels.
                    let _ = fb.blit_integer(image, (1024 - 640) / 2, (600 - 576) / 2, 4).await;
                }
            }
            match display.present().await {
                Ok(()) => {
                    if system == Some(GameSystem::Pico8) {
                        crate::pico8::PICTURES.mark_presented(frame_key.1);
                        pico_display_stats.0 += 1;
                    }
                    if deferred_picture
                        && let Some((previous_system, previous_frame, _)) = game_last_draw
                        && previous_system == system
                        && previous_frame != frame_key.1
                    {
                        picture_stats.0 += 1;
                        picture_stats.1 +=
                            frame_key.1.wrapping_sub(previous_frame).saturating_sub(1);
                        if system == Some(GameSystem::Pico8) {
                            pico_display_stats.1 +=
                                frame_key.1.wrapping_sub(previous_frame).saturating_sub(1);
                        }
                        if picture_stats.0 == 300 {
                            info!(
                                "{system:?} display: 300 new pictures presented, {} superseded",
                                picture_stats.1
                            );
                            picture_stats = (0, 0);
                        }
                    }
                    game_last_draw = Some(frame_key);
                }
                Err(e) => warn!("present failed: {:?}", e),
            }
            continue;
        }

        if mode == Mode::Library {
            touching = n > 0;
            if settings_dirty {
                if library_stale {
                    library_stale = false;
                    crate::library::refresh().await;
                }
                settings_dirty = false;
                {
                    let mut fb = display.back_buffer();
                    crate::library::draw(&mut canvas(&mut fb));
                }
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Home {
            touching = n > 0;
            let changed = crate::music::CHANGED.load(core::sync::atomic::Ordering::Relaxed);
            if settings_dirty || changed != home_seen {
                settings_dirty = false;
                home_seen = changed;
                draw_home(&mut display.back_buffer(), home_press);
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Music {
            touching = n > 0;
            // Redrawn when the player changes (a new song, another playlist).
            let changed = crate::music::CHANGED.load(core::sync::atomic::Ordering::Relaxed);
            if settings_dirty || changed != music_seen {
                settings_dirty = false;
                music_seen = changed;
                let count = crate::music::now(|n| n.count);
                if music_scroll >= count {
                    music_scroll = music::page_of(count.saturating_sub(1));
                }
                draw_music(&mut display.back_buffer(), music_scroll, music_press.map(|(t, _)| t));
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Scores {
            touching = n > 0;
            // The turn clock ticks every second.
            let second = now_ms / 1000;
            if (settings_dirty || second != scores_second)
                && let Some(game) = score_game.as_deref()
            {
                settings_dirty = false;
                scores_second = second;
                scores::draw(&mut canvas(&mut display.back_buffer()), game, now_ms, scores_press);
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Recipes {
            touching = n > 0;
            let cook = &mut **cook.get_or_insert_with(crate::recipes::new);
            if recipes_stale {
                recipes_stale = false;
                crate::recipes::refresh(cook).await;
                settings_dirty = true;
            }
            // A running timer ticks each second; a rung one flashes.
            let tick = if cook.book.ticking() { now_ms / 500 } else { 0 };
            if settings_dirty || tick != recipes_tick {
                settings_dirty = false;
                recipes_tick = tick;
                recipes::draw(&mut canvas(&mut display.back_buffer()), &cook.book, now_ms, recipes_press);
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Settings {
            touching = n > 0;
            // Redraw on entry, after a change, or when the registry changed
            // elsewhere (e.g. the GUI).
            let updates = crate::tasks::storage::CACHE_UPDATE_COUNT
                .load(core::sync::atomic::Ordering::Acquire);
            if settings_dirty || updates != settings_seen {
                settings_dirty = false;
                settings_seen = updates;
                {
                    let mut fb = display.back_buffer();
                    crate::settings_screen::draw(
                        &mut canvas(&mut fb),
                        settings_press,
                        settings_preview,
                    );
                }
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        if mode == Mode::Photo {
            use crate::photo::{GALLERY, GALLERY_CHANGED};
            use crate::viewer::{Outcome, View};
            let now_ms = (platform::now_us() / 1000) as u32;
            let mut touch_x = (n > 0).then(|| i32::from(points[0].x));

            // The controls over the photo: a touch that starts on them is
            // theirs until it lifts, not a swipe.
            if overlay_until.is_some_and(|until| until.wrapping_sub(now_ms) as i32 <= 0) {
                overlay_until = None;
            }
            let (x, y) = (i32::from(points[0].x), i32::from(points[0].y));
            if n > 0 && !overlay_touch && !gesture.active() && overlay_until.is_some() && overlay::covers(x, y) {
                let (music, playlists) = crate::music::now(|n| (n.music, n.playlists));
                let albums = crate::photo::album(|_, albums| albums);
                overlay_touch = true;
                let model = overlay::Model { brightness: 0, volume: 0, music, title: "", playlist: "", playlists, album: "", albums, pressed: None };
                overlay_press = overlay::target(&model, x, y);
            }
            if overlay_touch {
                touch_x = None;
                overlay_until = Some(now_ms.wrapping_add(OVERLAY_MS));
                let action = overlay_press.map(|target| overlay::action(target, y));
                if n > 0 {
                    // The slider follows the finger: preview live.
                    match action {
                        Some(overlay::Action::Brightness(value)) => BRIGHTNESS.store(value, core::sync::atomic::Ordering::Relaxed),
                        Some(overlay::Action::Volume(value)) => overlay_volume = Some(value),
                        _ => {}
                    }
                } else {
                    overlay_touch = false;
                    overlay_press = None;
                    match action {
                        Some(overlay::Action::Home) => {
                            // As a long press does (this branch is past the
                            // check for a changed mode).
                            overlay_until = None;
                            mode = if recipe_photos { Mode::Recipes } else { Mode::Home };
                            photo_frames = 0;
                            settings_dirty = true;
                            gesture = crate::viewer::Gesture::new();
                            info!("render: {:?} mode", mode);
                        }
                        Some(overlay::Action::PlayPause) => crate::music::command(crate::music::Command::PlayPause),
                        Some(overlay::Action::Next) => crate::music::command(crate::music::Command::Next),
                        Some(overlay::Action::Previous) => crate::music::command(crate::music::Command::Previous),
                        Some(overlay::Action::NextPlaylist) => crate::music::command(crate::music::Command::NextPlaylist),
                        Some(overlay::Action::NextAlbum) => crate::photo::next_album(),
                        Some(overlay::Action::Songs) => {
                            overlay_until = None;
                            music_scroll = music::page_of(crate::music::now(|n| n.track));
                            mode = Mode::Music;
                            photo_frames = 0;
                            settings_dirty = true;
                            gesture = crate::viewer::Gesture::new();
                            info!("render: {:?} mode", mode);
                        }
                        Some(overlay::Action::Brightness(_)) => {
                            let value = BRIGHTNESS.load(core::sync::atomic::Ordering::Relaxed);
                            if crate::board_settings::update_and_queue_global_settings(|s| s.backlight = value).await.is_err() {
                                warn!("overlay: brightness not saved");
                            }
                        }
                        Some(overlay::Action::Volume(value)) => {
                            if crate::board_settings::update_and_queue_global_settings(|s| s.volume = value).await.is_err() {
                                warn!("overlay: volume not saved");
                            }
                            overlay_volume = None;
                        }
                        None => {}
                    }
                }
            }

            // A pending jump (e.g. a photo just uploaded) clears the slots.
            let dropped = GALLERY.lock(|g| {
                let mut g = g.borrow_mut();
                let j = g.jump_to.take()?;
                g.index = j;
                Some((g.prev.take(), g.current.take(), g.next.take()))
            });
            if dropped.is_some() {
                gesture = crate::viewer::Gesture::new();
                GALLERY_CHANGED.signal(());
            }
            // Pictures are freed here, outside the lock.
            drop(dropped);

            let has = GALLERY.lock(|g| {
                let g = g.borrow();
                (g.prev.is_some(), g.next.is_some())
            });
            let slide_ms = crate::photo::SLIDE_SECONDS
                .load(core::sync::atomic::Ordering::Relaxed)
                .max(1)
                * 1000;
            if touch_x.is_some() || gesture.active() {
                last_input_ms = now_ms;
            } else if now_ms.wrapping_sub(last_input_ms) > slide_ms && has.1 {
                gesture.auto_next();
                last_input_ms = now_ms;
            }

            let mut redraw = false;
            match gesture.update(touch_x, has, now_ms) {
                // A tap shows or hides the controls; long press opens settings.
                Outcome::Tap => {
                    overlay_until = match overlay_until {
                        Some(_) => None,
                        None => Some(now_ms.wrapping_add(OVERLAY_MS)),
                    };
                }
                Outcome::LongPress => {
                    mode = if recipe_photos { Mode::Recipes } else { Mode::Home };
                    photo_frames = 0;
                    settings_dirty = true;
                    swallow_touch = true;
                    gesture = crate::viewer::Gesture::new();
                    info!("render: {:?} mode", mode);
                    continue;
                }
                Outcome::Step(dir) => {
                    // Rotate in the same frame the slide lands, so the photo
                    // that slid in stays put.
                    let old = GALLERY.lock(|g| {
                        let mut g = g.borrow_mut();
                        if dir > 0 {
                            let old = g.prev.take();
                            g.prev = g.current.take();
                            g.current = g.next.take();
                            g.prev_index = g.index;
                            g.index = g.next_index;
                            old
                        } else {
                            let old = g.next.take();
                            g.next = g.current.take();
                            g.current = g.prev.take();
                            g.next_index = g.index;
                            g.index = g.prev_index;
                            old
                        }
                    });
                    drop(old);
                    GALLERY_CHANGED.signal(());
                    redraw = true;
                }
                Outcome::None => {}
            }

            let overlay_now = (
                overlay_until.is_some(),
                overlay_press,
                BRIGHTNESS.load(core::sync::atomic::Ordering::Relaxed),
                crate::music::CHANGED.load(core::sync::atomic::Ordering::Relaxed),
                overlay_volume.unwrap_or_else(|| {
                    crate::tasks::storage::read_cached(|cache| cache.global_settings.volume).min(100)
                }),
            );
            if overlay_now != overlay_drawn {
                overlay_drawn = overlay_now;
                redraw = true;
            }
            let generation = crate::photo::GENERATION.load(core::sync::atomic::Ordering::Acquire);
            let position = (crate::viewer::quantize_dx(gesture.dx), gesture.dx == 0);
            let movement_finished = photo_frames > 0 && !gesture.active();
            if position != drawn_position
                || redraw
                || generation != drawn_generation
                || movement_finished
            {
                drawn_position = position;
                drawn_generation = generation;
                let start = platform::now_us();
                {
                    let mut fb = display.back_buffer();
                    let view = GALLERY.lock(|g| View::of(&g.borrow()));
                    if view.current.is_none() {
                        fb.fill(0);
                    }
                    let ptr = fb.as_mut_ptr();
                    // The photos are stored turned, like the screen: a drag
                    // to the right moves them left there, and the previous
                    // photo comes in from the stored right.
                    let stored = View { prev: view.next, current: view.current, next: view.prev };
                    let drew = match dma.as_mut() {
                        Some(dma) => {
                            crate::viewer::compose(ptr, stored, -position.0, dma, &mut rect).await
                        }
                        None => false,
                    };
                    if !drew {
                        let _ = Text::new(
                            "Loading photos...",
                            Point::new(width / 2 - 90, height / 2),
                            big,
                        )
                        .draw(&mut fb);
                    }
                    // The photo's number and name only with the controls
                    // (or when there is no photo to show).
                    if position.1 && (overlay_now.0 || !drew) {
                        crate::photo::CAPTION.lock(|c| {
                            let _ =
                                Text::new(c.borrow().as_str(), Point::new(16, height - 16), big)
                                    .draw(&mut fb);
                        });
                    }
                    if overlay_now.0 {
                        // Copied out: drawing takes milliseconds, too long
                        // to hold the player's lock (interrupts off).
                        let mut title = heapless::String::<{ crate::files::UPLOAD_NAME_MAX }>::new();
                        let mut playlist = heapless::String::<{ crate::files::FOLDER_MAX }>::new();
                        let mut album = heapless::String::<{ crate::files::FOLDER_MAX }>::new();
                        let (music, playlists) = crate::music::now(|n| {
                            let _ = title.push_str(n.title);
                            let _ = playlist.push_str(n.playlist);
                            (n.music, n.playlists)
                        });
                        let albums = crate::photo::album(|name, albums| {
                            let _ = album.push_str(name);
                            albums
                        });
                        let model = overlay::Model {
                            brightness: overlay_now.2,
                            volume: overlay_now.4,
                            music,
                            title: &title,
                            playlist: &playlist,
                            playlists,
                            album: &album,
                            albums,
                            pressed: overlay_press,
                        };
                        overlay::draw(&mut canvas(&mut fb), &model);
                    }
                }
                let render_us = platform::now_us().wrapping_sub(start) as u32;
                let present_start = platform::now_us();
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
                let present_us = platform::now_us().wrapping_sub(present_start) as u32;
                // Per-movement statistics: from the first moving frame to
                // the frame the photo comes to rest.
                if gesture.active() {
                    if photo_frames == 0 {
                        photo_window_ms = now_ms;
                        photo_us_max = 0;
                        photo_us_sum = 0;
                        photo_present_us = 0;
                        photo_unchanged = 0;
                        photo_manual = false;
                    }
                    photo_frames += 1;
                    photo_us_max = photo_us_max.max(render_us);
                    photo_us_sum += render_us;
                    photo_present_us += present_us;
                    photo_manual |= touch_x.is_some();
                } else if photo_frames > 0 {
                    let ms = now_ms.wrapping_sub(photo_window_ms).max(1);
                    use core::sync::atomic::Ordering::Relaxed;
                    info!(
                        "viewer: step {} px, {} {} slide: {} frames in {} ms = {} fps; compose avg {} us max {} us; present avg {} us; {} unchanged polls; copiers on cores {} {} ({} / {} us)",
                        crate::viewer::shift_step(),
                        if rect.is_some() { "2D DMA" } else { "AXI" },
                        if photo_manual { "touch" } else { "automatic" },
                        photo_frames,
                        ms,
                        photo_frames * 1000 / ms,
                        photo_us_sum / photo_frames,
                        photo_us_max,
                        photo_present_us / photo_frames,
                        photo_unchanged,
                        crate::viewer::COPIER_CORE[0].load(Relaxed),
                        crate::viewer::COPIER_CORE[1].load(Relaxed),
                        crate::viewer::COPIER_US[0].load(Relaxed),
                        crate::viewer::COPIER_US[1].load(Relaxed)
                    );
                    photo_frames = 0;
                }
            } else {
                if gesture.active() {
                    photo_unchanged += 1;
                }
                let _ = with_timeout(Duration::from_millis(16), TOUCH_CHANGED.wait()).await;
            }
            continue;
        }

        let now = platform::now_us();
        if status_drawn_at.is_none_or(|last| now.wrapping_sub(last) >= 1_000_000) {
            draw_status(&mut display.back_buffer());
            if let Err(e) = display.present().await {
                warn!("present failed: {:?}", e);
            } else {
                status_drawn_at = Some(now);
            }
        }
        let _ = with_timeout(Duration::from_millis(16), TOUCH_CHANGED.wait()).await;
    }
}
