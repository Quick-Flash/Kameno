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
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_10X20};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor, WebColors};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle};
use embedded_graphics::text::Text;
use log::{info, warn};
use platform_idf::board::{Display, MAX_TOUCH_POINTS, Touch, TouchPoint};

/// Backlight percentage from settings.
pub static BRIGHTNESS: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(80);

/// Latest touch contacts, shared from the touch task to the renderer.
static CONTACTS: Mutex<CriticalSectionRawMutex, core::cell::Cell<([TouchPoint; MAX_TOUCH_POINTS], usize)>> =
    Mutex::new(core::cell::Cell::new(([TouchPoint { x: 0, y: 0, strength: 0, id: 0 }; MAX_TOUCH_POINTS], 0)));

static TOUCH_CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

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
}

impl Mode {
    /// Where a plain tap leads (photo mode uses long press instead).
    fn next(self) -> Self {
        match self {
            Mode::Status | Mode::Game | Mode::Settings | Mode::Library => Mode::Photo,
            Mode::Photo => Mode::Settings,
        }
    }
}

/// Whether an emulator is running (the Game screen has something to show).
pub fn game_running() -> bool {
    crate::gameboy::RUNNING.load(core::sync::atomic::Ordering::Acquire)
        || crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire)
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
    let mut load = [0u32; 2];
    let mut applied_brightness = None;
    // A tap cycles: status -> photo frame -> game (if a ROM runs).
    // The photo viewer is the first app: start there.
    let mut mode = if crate::tasks::storage::get_cached_app_cache().hardware_settings.start_in_photos == 1 {
        Mode::Photo
    } else {
        Mode::Status
    };
    let mut settings_dirty = true;
    // The game library re-reads /ROMS each time it is opened.
    let mut library_stale = true;
    let mut swallow_touch = false;
    let mut settings_seen = 0usize;
    let mut game_controls = false;
    let mut game_last_draw = None;
    // Per frame buffer: its address and the overlay (controls shown, pressed
    // buttons, NES overscan crop) its margins were drawn for.
    let mut game_buffers = [(0, (false, 0, 0)); 3];
    let mut game_image: Option<platform_idf::gfx::Image> = None;
    let mut touching = false;
    // Photo generation last drawn in photo mode (u32::MAX: none yet).
    let mut drawn_generation = u32::MAX;
    let mut drawn_position = (0, false);
    let mut gesture = crate::viewer::Gesture::new();
    // AXI-GDMA copier for the viewer (128-byte bursts: ~9 ms per frame).
    let mut dma = platform_idf::dma::DmaCopier::with_burst(128).ok();
    if dma.is_none() {
        warn!("render: no DMA copier; photo viewer disabled");
    }
    let mut rect = if option_env!("SUPREN_P4_COPY") != Some("axi") {
        // SAFETY: the renderer is the only owner of the 2D copy engine.
        match unsafe { platform_idf::dma::RectCopier::new() } {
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
    let mut photo_window_ms = 0u32;
    let mut photo_frames = 0u32;
    let mut photo_us_max = 0u32;
    let mut photo_us_sum = 0u32;
    let mut photo_present_us = 0u32;
    let mut photo_unchanged = 0u32;
    let mut photo_manual = false;

    loop {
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
        let pad_request = crate::controller::MODE_REQUEST.swap(false, core::sync::atomic::Ordering::AcqRel);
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
        // In photo mode taps come from the gesture; in settings they hit
        // buttons.
        if n > 0 && !touching && mode == Mode::Settings {
            touching = true;
            match crate::settings_screen::tap(i32::from(points[0].x), i32::from(points[0].y)).await {
                crate::settings_screen::Action::Done => mode = Mode::Photo,
                crate::settings_screen::Action::Status => mode = Mode::Status,
                crate::settings_screen::Action::Games => mode = Mode::Library,
                crate::settings_screen::Action::None => {}
            }
            settings_dirty = true;
        }
        if n > 0 && !touching && mode == Mode::Library {
            touching = true;
            match crate::library::tap(i32::from(points[0].x), i32::from(points[0].y)).await {
                crate::library::Action::Back => mode = Mode::Settings,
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
                Some(crate::game_controls::Menu::Photos) => mode = Mode::Photo,
                Some(crate::game_controls::Menu::Games) => mode = Mode::Library,
                None => {}
            }
        }
        if (n > 0 && !touching && mode == Mode::Status) || pad_request {
            mode = mode.next();
        }
        touching = n > 0;
        crate::game_controls::update(if mode == Mode::Game && game_controls && !swallow_touch {
            points.get(..n).unwrap_or(&[])
        } else {
            &[]
        });
        if mode != previous_mode {
            crate::sd_probe::set_game_visible(mode == Mode::Game);
            drawn_generation = u32::MAX;
            game_last_draw = None;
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
            let is_nes = crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire);
            let frames = if is_nes { crate::nes::FRAMES.load(Relaxed) } else { crate::gameboy::FRAMES.load(Relaxed) };
            // A crop change resizes the picture, so its margins are redrawn.
            let overlay = (game_controls, crate::game_controls::pressed(), crate::nes::visible_region().width);
            let frame_key = (is_nes, frames, overlay);
            if game_last_draw == Some(frame_key) {
                Timer::after(Duration::from_millis(2)).await;
                continue;
            }
            if game_last_draw.is_some_and(|(was_nes, _, _)| was_nes != is_nes) {
                game_buffers.fill((0, (false, 0, 0)));
            }
            let start = platform_idf::now_us();
            if game_image.is_none() {
                game_image = platform_idf::gfx::Image::blank(crate::gameboy::WIDTH as u32, crate::gameboy::HEIGHT as u32);
            }
            {
                let mut fb = display.back_buffer();
                let address = fb.as_mut_ptr() as usize;
                let cached = game_buffers.iter().position(|(ptr, _)| *ptr == address);
                let margins_dirty = cached.is_none_or(|i| game_buffers[i].1 != overlay);
                if margins_dirty {
                    fb.fill(0);
                    if let Some(i) = cached.or_else(|| game_buffers.iter().position(|(ptr, _)| *ptr == 0)) {
                        game_buffers[i] = (address, overlay);
                    }
                }
                if is_nes {
                    // The part a TV showed (see nes::visible_region), centered.
                    let region = crate::nes::visible_region();
                    let scale = crate::nes::display_scale(region);
                    let (w, h) = ((region.width as f32 * scale) as u32, (region.height as f32 * scale) as u32);
                    crate::nes::with_latest_frame(|image| {
                        fb.blit_region_scaled(image, region, (1024 - w) / 2, (600 - h) / 2, scale)
                    });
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
                if margins_dirty {
                    crate::game_controls::draw(&mut fb, game_controls);
                }
            }
            render_us_max = render_us_max.max(platform_idf::now_us().wrapping_sub(start) as u32);
            match display.present().await {
                Ok(()) => game_last_draw = Some(frame_key),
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
                    crate::library::draw(&mut fb);
                }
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
            match gesture.update(touch_x, has, now_ms) {
                // A tap shows nothing new; long press opens settings.
                Outcome::Tap => {}
                Outcome::LongPress => {
                    mode = Mode::Settings;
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

            let generation = crate::photo::GENERATION.load(core::sync::atomic::Ordering::Acquire);
            let position = (crate::viewer::quantize_dx(gesture.dx), gesture.dx == 0);
            let movement_finished = photo_frames > 0 && !gesture.active();
            if position != drawn_position || redraw || generation != drawn_generation || movement_finished {
                drawn_position = position;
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
                        Some(dma) => crate::viewer::compose(ptr, view, position.0, dma, &mut rect).await,
                        None => false,
                    };
                    if !drew {
                        let _ = Text::new("Loading photos...", Point::new(width / 2 - 90, height / 2), big).draw(&mut fb);
                    }
                    if position.1 {
                        crate::photo::CAPTION.lock(|c| {
                            let _ = Text::new(c.borrow().as_str(), Point::new(16, height - 16), big).draw(&mut fb);
                        });
                    }
                }
                let render_us = platform_idf::now_us().wrapping_sub(start) as u32;
                let present_start = platform_idf::now_us();
                if let Err(e) = display.present().await {
                    warn!("present failed: {:?}", e);
                }
                let present_us = platform_idf::now_us().wrapping_sub(present_start) as u32;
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
        frame = frame.wrapping_add(1);
        window_frames += 1;
        let now = platform_idf::now_us();
        let elapsed = now.wrapping_sub(window_start);
        if elapsed >= 1_000_000 {
            fps = (u64::from(window_frames) * 1_000_000 / elapsed) as u32;
            render_ms_max = render_us_max / 1000;
            for (dst, src) in load.iter_mut().zip(&crate::protocol::CPU_LOAD_X10) {
                *dst = src.load(core::sync::atomic::Ordering::Relaxed);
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
