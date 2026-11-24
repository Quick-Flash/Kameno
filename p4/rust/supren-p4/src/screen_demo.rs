/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Phase 0 display + touch bring-up screen.
//!
//! Draws color bars (checks RGB565 channel order), live statistics (frame
//! rate, render time, per-core load), a moving block (checks tearing and
//! pacing) and a marker under every touch contact.

use core::fmt::Write;

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_10X20};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor, WebColors};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle};
use embedded_graphics::text::Text;
use log::{info, warn};
use platform_idf::board::{Display, MAX_TOUCH_POINTS, Touch, TouchPoint};
use platform_idf::executor::idle_us;

/// Backlight percentage from settings.
pub static BRIGHTNESS: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(80);

/// Latest touch contacts, shared from the touch task to the renderer.
static CONTACTS: Mutex<CriticalSectionRawMutex, core::cell::Cell<([TouchPoint; MAX_TOUCH_POINTS], usize)>> =
    Mutex::new(core::cell::Cell::new(([TouchPoint { x: 0, y: 0, strength: 0, id: 0 }; MAX_TOUCH_POINTS], 0)));

pub fn spawn(spawner: Spawner) {
    if !platform_idf::gfx::init() {
        warn!("PPA unavailable; CPU fills");
    }
    match Display::init() {
        Ok(display) => spawner.spawn(render(display, spawner).unwrap()),
        Err(e) => warn!("display init failed: {:?}", e),
    }
    match Touch::init() {
        Ok(touch) => spawner.spawn(touch_poll(touch).unwrap()),
        Err(e) => warn!("touch init failed: {:?}", e),
    }
}

#[embassy_executor::task]
async fn touch_poll(mut touch: Touch) {
    // SAFETY: the future holds only `Touch` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
    let mut was_touched = false;
    loop {
        let n = touch.read(&mut points).unwrap_or(0);
        CONTACTS.lock(|c| c.set((points, n)));
        if n > 0 && !was_touched {
            info!("touch down at {},{}", points[0].x, points[0].y);
        }
        was_touched = n > 0;
        Timer::after(Duration::from_millis(16)).await;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Status,
    Settings,
    Photo,
    Game,
}

impl Mode {
    fn next(self) -> Self {
        match self {
            Mode::Status => Mode::Settings,
            Mode::Settings => Mode::Photo,
            Mode::Photo
                if crate::gameboy::RUNNING.load(core::sync::atomic::Ordering::Acquire)
                    || crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire) =>
            {
                Mode::Game
            }
            Mode::Photo | Mode::Game => Mode::Status,
        }
    }
}

/// Fixed-capacity text line.
struct Line<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Line<N> {
    fn new() -> Self {
        Self { buf: [0; N], len: 0 }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

impl<const N: usize> Write for Line<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let take = s.len().min(N - self.len);
        if let (Some(dst), Some(src)) = (self.buf.get_mut(self.len..self.len + take), s.as_bytes().get(..take)) {
            dst.copy_from_slice(src);
            self.len += take;
        }
        Ok(())
    }
}

#[embassy_executor::task]
async fn render(mut display: Display, spawner: Spawner) {
    // SAFETY: the future holds only `Display` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::viewer::spawn_copiers(spawner);

    let width = i32::from(display.width());
    let height = i32::from(display.height());
    info!("render: {}x{}", width, height);

    let bars = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::WHITE,
        Rgb565::CYAN,
        Rgb565::MAGENTA,
        Rgb565::YELLOW,
        Rgb565::BLACK,
    ];
    let bar_names = ["RED", "GREEN", "BLUE", "WHITE", "CYAN", "MAGENTA", "YELLOW", "BLACK"];
    let big = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);
    let small = MonoTextStyle::new(&FONT_6X10, Rgb565::CSS_LIGHT_GRAY);
    let label = MonoTextStyle::new(&FONT_10X20, Rgb565::CSS_GRAY);

    let mut frame: u32 = 0;
    let mut window_start = platform_idf::now_us();
    let mut window_frames = 0u32;
    let mut render_us_max = 0u32;
    let mut fill_us_max = 0u32;
    let mut fps = 0u32;
    let mut render_ms_max = 0u32;
    let mut last_idle = [idle_us(0), idle_us(1)];
    let mut load = [0u32; 2];
    let mut backlight_on = false;
    let mut applied_brightness = 0u8;
    // A tap cycles: status -> photo frame -> game (if a ROM runs).
    // The photo viewer is the first app: start there.
    let mut mode = if crate::tasks::storage::get_cached_app_cache().hardware_settings.start_in_photos == 1 {
        Mode::Photo
    } else {
        Mode::Status
    };
    let mut settings_dirty = true;
    let mut settings_seen = 0usize;
    let mut game_image: Option<platform_idf::gfx::Image> = None;
    let mut touching = false;
    // Photo generation last drawn in photo mode (u32::MAX: none yet).
    let mut drawn_generation = u32::MAX;
    let mut gesture = crate::viewer::Gesture::new();
    // AXI-GDMA copier for the viewer (128-byte bursts: ~9 ms per frame).
    let mut dma = platform_idf::dma::DmaCopier::with_burst(128).ok();
    if dma.is_none() {
        warn!("render: no DMA copier; photo viewer disabled");
    }
    let mut last_input_ms = 0u32;
    let mut photo_window_ms = 0u32;
    let mut photo_frames = 0u32;
    let mut photo_us_max = 0u32;
    let mut photo_us_sum = 0u32;

    loop {
        let (points, n) = CONTACTS.lock(|c| c.get());
        let pad_request = crate::controller::MODE_REQUEST.swap(false, core::sync::atomic::Ordering::AcqRel);
        // In photo mode taps come from the gesture (a drag is not a tap).
        // In photo mode taps come from the gesture; in settings they hit
        // buttons (Done leaves).
        if n > 0 && !touching && mode == Mode::Settings {
            touching = true;
            if crate::settings_screen::tap(i32::from(points[0].x), i32::from(points[0].y)).await
                == crate::settings_screen::Action::Done
            {
                mode = mode.next();
                drawn_generation = u32::MAX;
                info!("render: {:?} mode", mode);
            }
            settings_dirty = true;
        }
        if (n > 0 && !touching && mode != Mode::Photo && mode != Mode::Settings) || pad_request {
            mode = mode.next();
            drawn_generation = u32::MAX;
            info!("render: {:?} mode", mode);
        }
        touching = n > 0;

        if mode == Mode::Game {
            let start = platform_idf::now_us();
            if game_image.is_none() {
                game_image = platform_idf::gfx::Image::blank(crate::gameboy::WIDTH as u32, crate::gameboy::HEIGHT as u32);
            }
            {
                let mut fb = display.back_buffer();
                fb.fill(0);
                if crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
                    // 2.5x: 640x600, centered.
                    crate::nes::with_latest_frame(|image| fb.blit_scaled(image, (1024 - 640) / 2, 0, 2.5));
                } else if let Some(image) = game_image.as_mut() {
                    let pixels = image.pixels_mut();
                    crate::gameboy::with_latest_frame(|frame| {
                        let colors = crate::gameboy::frame_colors(frame);
                        for (dst, src) in pixels.chunks_exact_mut(crate::gameboy::WIDTH).zip(frame.pixels.iter()) {
                            for (d, &i) in dst.iter_mut().zip(src) {
                                *d = colors.get(usize::from(i)).copied().unwrap_or(0);
                            }
                        }
                    });
                    // 4x: 640x576, centered.
                    let _ = fb.blit_scaled(image, (1024 - 640) / 2, (600 - 576) / 2, 4.0);
                }
                let mut stats: Line<96> = Line::new();
                let _ = write!(
                    stats,
                    "frame {}  core {} us  render {} us",
                    crate::gameboy::FRAMES.load(core::sync::atomic::Ordering::Relaxed)
                        + crate::nes::FRAMES.load(core::sync::atomic::Ordering::Relaxed),
                    crate::gameboy::FRAME_US_MAX.load(core::sync::atomic::Ordering::Relaxed)
                        .max(crate::nes::FRAME_US_MAX.load(core::sync::atomic::Ordering::Relaxed)),
                    render_us_max
                );
                let _ = Text::new(stats.as_str(), Point::new(8, 18), small).draw(&mut fb);
            }
            render_us_max = render_us_max.max(platform_idf::now_us().wrapping_sub(start) as u32);
            if let Err(e) = display.present().await {
                warn!("present failed: {:?}", e);
            }
            continue;
        }

        if mode == Mode::Settings {
            touching = n > 0;
            // Redraw on entry, after a change, or when the registry changed
            // elsewhere (e.g. the GUI).
            let updates = crate::tasks::storage::CACHE_UPDATE_COUNT.load(core::sync::atomic::Ordering::Acquire);
            if settings_dirty || updates != settings_seen {
                settings_dirty = false;
                settings_seen = updates;
                {
                    let mut fb = display.back_buffer();
                    crate::settings_screen::draw(&mut fb);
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
            let now_ms = (platform_idf::now_us() / 1000) as u32;
            let touch_x = (n > 0).then(|| i32::from(points[0].x));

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
            let slide_ms = crate::photo::SLIDE_SECONDS.load(core::sync::atomic::Ordering::Relaxed).max(1) * 1000;
            if touch_x.is_some() || gesture.active() {
                last_input_ms = now_ms;
            } else if now_ms.wrapping_sub(last_input_ms) > slide_ms && has.1 {
                gesture.auto_next();
                last_input_ms = now_ms;
            }

            let mut redraw = false;
            match gesture.update(touch_x, has) {
                Outcome::Tap => {
                    mode = mode.next();
                    info!("render: {:?} mode", mode);
                    continue;
                }
                Outcome::Step(dir) => {
                    // Rotate in the same frame the slide lands, so the photo
                    // that slid in stays put.
                    let old = GALLERY.lock(|g| {
                        let mut g = g.borrow_mut();
                        let n = g.count.max(1);
                        if dir > 0 {
                            let old = g.prev.take();
                            g.prev = g.current.take();
                            g.current = g.next.take();
                            g.index = (g.index + 1) % n;
                            old
                        } else {
                            let old = g.next.take();
                            g.next = g.current.take();
                            g.current = g.prev.take();
                            g.index = (g.index + n - 1) % n;
                            old
                        }
                    });
                    drop(old);
                    GALLERY_CHANGED.signal(());
                    redraw = true;
                }
                Outcome::None => {}
            }

            let generation = crate::photo::GENERATION.load(core::sync::atomic::Ordering::Acquire);
            if gesture.active() || redraw || generation != drawn_generation {
                drawn_generation = generation;
                let start = platform_idf::now_us();
                {
                    let mut fb = display.back_buffer();
                    let view = GALLERY.lock(|g| View::of(&g.borrow()));
                    if view.current.is_none() {
                        fb.fill(0);
                    }
                    let ptr = fb.as_mut_ptr();
                    let drew = match dma.as_mut() {
                        Some(dma) => crate::viewer::compose(ptr, view, gesture.dx, dma).await,
                        None => false,
                    };
                    if !drew {
                        let _ = Text::new("Loading photos...", Point::new(width / 2 - 90, height / 2), big).draw(&mut fb);
                    }
                    if gesture.dx == 0 {
                        crate::photo::CAPTION.lock(|c| {
                            let _ = Text::new(c.borrow().as_str(), Point::new(16, height - 16), big).draw(&mut fb);
                        });
                    }
                }
                let render_us = platform_idf::now_us().wrapping_sub(start) as u32;
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
                // Per-movement statistics: from the first moving frame to
                // the frame the photo comes to rest.
                if gesture.active() {
                    if photo_frames == 0 {
                        photo_window_ms = now_ms;
                    }
                    photo_frames += 1;
                    photo_us_max = photo_us_max.max(render_us);
                    photo_us_sum += render_us;
                } else if photo_frames > 0 {
                    let ms = now_ms.wrapping_sub(photo_window_ms).max(1);
                    use core::sync::atomic::Ordering::Relaxed;
                    info!(
                        "viewer: slide {} frames in {} ms = {} fps; compose avg {} us max {} us; copiers on cores {} {} ({} / {} us)",
                        photo_frames,
                        ms,
                        photo_frames * 1000 / ms,
                        photo_us_sum / photo_frames,
                        photo_us_max,
                        crate::viewer::COPIER_CORE[0].load(Relaxed),
                        crate::viewer::COPIER_CORE[1].load(Relaxed),
                        crate::viewer::COPIER_US[0].load(Relaxed),
                        crate::viewer::COPIER_US[1].load(Relaxed)
                    );
                    photo_frames = 0;
                    photo_us_max = 0;
                    photo_us_sum = 0;
                }
            } else {
                Timer::after(Duration::from_millis(16)).await;
            }
            continue;
        }

        let start = platform_idf::now_us();
        {
            let mut fb = display.back_buffer();
            fb.fill(Rgb565::new(2, 4, 3).into_storage());
            fill_us_max = fill_us_max.max(platform_idf::now_us().wrapping_sub(start) as u32);

            let bar_w = width / bars.len() as i32;
            for (i, (color, name)) in bars.iter().zip(bar_names).enumerate() {
                let x = i as i32 * bar_w;
                fb.fill_rect(x, 0, bar_w, 120, color.into_storage());
                let _ = Text::new(name, Point::new(x + 8, 140), label).draw(&mut fb);
            }

            let _ = Text::new("Supren on ESP32-P4 - CrowPanel Advanced 7\"", Point::new(24, 200), big).draw(&mut fb);
            let mut stats: Line<160> = Line::new();
            let _ = write!(
                stats,
                "{} fps   render max {} ms   load c0 {}.{}%  c1 {}.{}%   frame {}",
                fps,
                render_ms_max,
                load[0] / 10,
                load[0] % 10,
                load[1] / 10,
                load[1] % 10,
                frame
            );
            let _ = Text::new(stats.as_str(), Point::new(24, 236), big).draw(&mut fb);
            let _ = Text::new(
                "Tap to switch to the photo frame (/PHOTOS on the SD card). Executor: Supren SMP fork on FreeRTOS.",
                Point::new(24, 266),
                small,
            )
            .draw(&mut fb);
            crate::sd_probe::SUMMARY.lock(|s| {
                let _ = Text::new(s.borrow().as_str(), Point::new(24, 300), big).draw(&mut fb);
            });
            crate::wifi_probe::STATUS.lock(|s| {
                let _ = Text::new(s.borrow().as_str(), Point::new(24, 330), big).draw(&mut fb);
            });
            crate::photo::CAPTION.lock(|c| {
                let _ = Text::new(c.borrow().as_str(), Point::new(24, 360), big).draw(&mut fb);
            });

            // Moving block: smooth motion means steady pacing, no tearing.
            let travel = (width - 80) as u32;
            let pos = (frame * 6) % (2 * travel);
            let x = if pos < travel { pos } else { 2 * travel - pos } as i32;
            fb.fill_rect(x, height - 120, 80, 80, Rgb565::CSS_ORANGE.into_storage());

            for p in points.iter().take(n) {
                let center = Point::new(i32::from(p.x), i32::from(p.y));
                let _ = Circle::with_center(center, 60)
                    .into_styled(PrimitiveStyle::with_stroke(Rgb565::CSS_LIME, 4))
                    .draw(&mut fb);
                let mut coords: Line<24> = Line::new();
                let _ = write!(coords, "{},{}", p.x, p.y);
                let _ = Text::new(coords.as_str(), center + Point::new(36, -36), big).draw(&mut fb);
            }
        }
        let render_us = platform_idf::now_us().wrapping_sub(start) as u32;
        render_us_max = render_us_max.max(render_us);

        if let Err(e) = display.present().await {
            warn!("present failed: {:?}", e);
        }
        // Apply the backlight setting (first frame, then whenever it changes).
        let brightness = BRIGHTNESS.load(core::sync::atomic::Ordering::Relaxed);
        if !backlight_on || brightness != applied_brightness {
            let _ = display.set_backlight(brightness);
            backlight_on = true;
            applied_brightness = brightness;
        }

        frame = frame.wrapping_add(1);
        crate::protocol::RENDERED_FRAMES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        window_frames += 1;
        let now = platform_idf::now_us();
        let elapsed = now.wrapping_sub(window_start);
        if elapsed >= 1_000_000 {
            fps = (u64::from(window_frames) * 1_000_000 / elapsed) as u32;
            render_ms_max = render_us_max / 1000;
            for core in 0..2 {
                let idle = idle_us(core);
                let delta = idle.wrapping_sub(last_idle[core]).min(elapsed as u32);
                last_idle[core] = idle;
                load[core] = 1000 - (u64::from(delta) * 1000 / elapsed) as u32;
                if let Some(slot) = crate::protocol::CPU_LOAD_X10.get(core) {
                    slot.store(load[core], core::sync::atomic::Ordering::Relaxed);
                }
            }
            info!(
                "screen: {} fps, render max {} us (fill {} us), load c0 {} c1 {} (permille), scanout frames {}",
                fps,
                render_us_max,
                fill_us_max,
                load[0],
                load[1],
                platform_idf::board::scanout_frames()
            );
            window_start = now;
            window_frames = 0;
            render_us_max = 0;
            fill_us_max = 0;
        }
    }
}
