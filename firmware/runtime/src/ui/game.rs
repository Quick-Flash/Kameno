/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game screen: each frame an emulator publishes, scaled, with the
//! on-screen controls.

use core::sync::atomic::Ordering::Relaxed;

use embassy_time::{Duration, Timer};
use frame_ui::screens::options::PALETTES;
use frame_ui::touch::Event;
use log::{info, warn};
use platform::board::Display;

use super::controls::{ControlsOverlay, GameMargins, hardware_blend_matches};
use super::{Input, Mode};
use crate::storage::files::GameSystem;
use crate::games::controls::{Layout, Menu, Show};

const WIDTH: i32 = 1024;
const HEIGHT: i32 = 600;

/// How long the menu buttons stay after a tap, or once a game opens.
const MENU_US: u64 = 4_000_000;

/// What a frame buffer's margins were drawn for: what is shown, pressed
/// buttons, and the NES overscan crop or the GBA layout.
type Overlay = (Show, u16, u32);

/// The buttons beside the picture.
fn layout(system: Option<GameSystem>) -> Layout {
    match system {
        Some(GameSystem::Gba) => Layout::Gba,
        Some(GameSystem::Snes) => Layout::Snes,
        Some(GameSystem::Ps1) => Layout::Ps1,
        _ => Layout::Two,
    }
}

pub struct Screen {
    /// The on-screen buttons are shown.
    controls: bool,
    /// Until when the menu buttons are, without them.
    menu_until: u64,
    overlay: ControlsOverlay,
    /// The Game Boy picture in RGB565.
    image: Option<platform::gfx::Image>,
    margins: GameMargins,
    /// Per frame buffer: its address and the overlay its margins hold.
    buffers: [(usize, Overlay); 3],
    /// The system, picture number and overlay last presented.
    last_draw: Option<(Option<GameSystem>, u32, Overlay)>,
    // Statistics, logged every 300 pictures.
    rebuilds: (u32, u32),
    blits: (u64, u64, u32),
    pictures: (u32, u32),
    /// When the SNES's pictures are shown.
    cadence: kameno_snes::Cadence,
    /// PS1: the refresh of the last picture, and how long pictures stayed.
    shown_at: u32,
    held: [u32; 5],
    pico_pictures: (u32, u32),
}

impl Screen {
    pub fn new() -> Self {
        Self {
            controls: option_env!("KAMENO_BENCH_PLAY").is_some(),
            menu_until: 0,
            overlay: ControlsOverlay::default(),
            image: None,
            margins: GameMargins::default(),
            buffers: [(0, (Show::Nothing, 0, 0)); 3],
            last_draw: None,
            rebuilds: (0, 0),
            blits: (0, 0, 0),
            pictures: (0, 0),
            cadence: kameno_snes::Cadence::new(),
            shown_at: 0,
            held: [0; 5],
            pico_pictures: (0, 0),
        }
    }

    /// Another screen comes or goes: the frame buffers no longer hold the
    /// margins.
    pub fn reset(&mut self) {
        if self.last_draw.is_some_and(|(system, _, _)| system == Some(GameSystem::Pico8)) {
            info!(
                "Pico8 display final: {} pictures presented, {} superseded, {} pending",
                self.pico_pictures.0,
                self.pico_pictures.1,
                crate::games::pico8::PICTURES.pending_count(),
            );
        }
        self.last_draw = None;
        self.menu_until = 0;
        self.pictures = (0, 0);
        self.buffers.fill((0, (Show::Nothing, 0, 0)));
    }

    fn show(&self) -> Show {
        if self.controls {
            Show::Controls
        } else if platform::now_us() < self.menu_until {
            Show::Menu
        } else {
            Show::Nothing
        }
    }

    /// The menu buttons; the rest of the touches are the gamepad's. Without
    /// controls on the screen a tap brings the menu or clears it, and using a
    /// controller clears everything. Sets `swallow` when this touch is used up.
    pub fn touch(&mut self, input: &Input, swallow: &mut bool) -> Option<Mode> {
        if crate::games::controller::USED.swap(false, Relaxed) {
            self.controls = false;
            self.menu_until = 0;
        }
        if input.event != Event::Down {
            return None;
        }
        let show = self.show();
        let menu = crate::games::controls::menu(input.points[0]).filter(|_| show != Show::Nothing);
        if menu.is_none() && !self.controls {
            self.menu_until = if show == Show::Nothing { platform::now_us() + MENU_US } else { 0 };
        }
        match menu? {
            Menu::Controls => {
                self.controls = !self.controls;
                self.menu_until = 0;
                *swallow = true;
                None
            }
            Menu::Photos => Some(Mode::Home),
            Menu::Games => Some(Mode::Library),
        }
    }

    /// Pass the fingers on the on-screen buttons to the running game.
    pub fn press(&self, input: &Input, visible: bool) {
        let layout = layout(crate::games::running_system());
        let touches = if visible && self.controls { input.points.get(..input.n).unwrap_or(&[]) } else { &[] };
        crate::games::controls::update(touches, layout);
    }

    /// The newest PS1 picture, as large as fits between the buttons.
    #[cfg(feature = "ps1")]
    async fn ps1_frame(&mut self, display: &mut Display) {
        use crate::games::ps1::{PICTURES, size};
        let (width, height) = size();
        let overlay = (
            self.show(),
            crate::games::controls::held(),
            width << 16 | height,
        );
        let Some(generation) = PICTURES.generation() else {
            embassy_futures::select::select(
                crate::games::ps1::wait_published(),
                Timer::after(Duration::from_millis(16)),
            )
            .await;
            return;
        };
        let mut key = (Some(GameSystem::Ps1), generation, overlay);
        if self.last_draw.is_none_or(|(prev, _, _)| prev != Some(GameSystem::Ps1)) {
            self.buffers.fill((0, (Show::Nothing, 0, 0)));
            self.pictures = (0, 0);
        }
        // Defer held-button-only updates to the next PS1 picture so a press
        // never triggers an extra full-frame scale that contends with the game.
        if self.last_draw.is_some_and(|(prev, prev_gen, prev_overlay)| {
            prev == Some(GameSystem::Ps1)
                && prev_gen == generation
                && prev_overlay.0 == overlay.0
                && prev_overlay.2 == overlay.2
        }) {
            embassy_futures::select::select(
                crate::games::ps1::wait_published(),
                Timer::after(Duration::from_millis(16)),
            )
            .await;
            return;
        }
        // The panel can stretch a low picture itself, with the buttons in its lines.
        let lines = height <= platform::board::LINES && height % 2 == 0;
        self.margins.update(overlay.0, overlay.1, Layout::Ps1, lines);
        {
            let mut fb = display.back_buffer();
            let address = fb.as_mut_ptr() as usize;
            let cached = self.buffers.iter().position(|(ptr, _)| *ptr == address);
            let prev_overlay = cached.map(|i| self.buffers[i].1);
            let margins_dirty = prev_overlay.is_none_or(|prev| prev != overlay);
            if margins_dirty {
                if let Some(prev) = prev_overlay && prev.0 == overlay.0 && prev.2 == overlay.2 {
                    self.margins.copy_changed(&mut fb, prev.1 ^ overlay.1);
                } else {
                    fb.fill(0);
                    if overlay.0 != Show::Nothing {
                        self.margins.copy_all(&mut fb);
                    }
                }
                if let Some(i) =
                    cached.or_else(|| self.buffers.iter().position(|(ptr, _)| *ptr == 0))
                {
                    self.buffers[i] = (address, overlay);
                }
            }
            let blends = self.margins.ps1_blends();
            let blocks = if lines || overlay.0 == Show::Nothing { &[][..] } else { &blends[..] };
            let Some((generation, blended)) = PICTURES.blit_console(&mut fb, 800, lines, blocks, self.margins.dirty).await else {
                Timer::after(Duration::from_millis(2)).await;
                return;
            };
            key.1 = generation;
            if blended {
                self.margins.dirty = false;
            }
            if !blended && overlay.0 != Show::Nothing {
                self.margins.draw_ps1_overlap(&mut fb);
            }
        }
        // Each picture stays as long as the console showed it, however long it took to draw.
        // The emulator leaves this task little time on this core, so the display
        // puts the picture up when it is due.
        let now = platform::board::scanout_frames();
        let due = if self.last_draw.is_none_or(|(_, last, _)| last != key.1) {
            self.cadence.refresh_for(key.1, now, PICTURES.pending_count())
        } else {
            now
        };
        if lines {
            // SAFETY: a PS1 game runs, so the region is free for the panel, and `games` waits for
            // the panel before it gives the region to another console.
            unsafe { display.present_lines_at(due, crate::session::panel_lines()).await };
        } else {
            display.present_at(due).await;
        }
        {
                if let Some((Some(GameSystem::Ps1), prev_gen, _)) = self.last_draw
                    && prev_gen != key.1
                {
                    crate::games::ps1::PRESENTED.fetch_add(1, Relaxed);
                    let shown = if due.wrapping_sub(now).cast_signed() > 0 { due } else { platform::board::scanout_frames() };
                    let held = shown.wrapping_sub(self.shown_at).clamp(1, 5) as usize;
                    if let Some(count) = self.held.get_mut(held - 1) {
                        *count += 1;
                    }
                    self.shown_at = shown;
                    self.pictures.0 += 1;
                    self.pictures.1 += key.1.wrapping_sub(prev_gen).saturating_sub(1);
                    if self.pictures.0 == 300 {
                        info!(
                            "Ps1 display: 300 new pictures presented over {} vblanks, on screen 1/2/3/4/5+ refreshes {:?}, lines late since boot {:?}",
                            self.pictures.1 + 300, self.held, platform::board::late_lines()
                        );
                        self.held = [0; 5];
                        self.pictures = (0, 0);
                    }
                }
                self.last_draw = Some(key);
        }
    }

    pub async fn frame(&mut self, display: &mut Display) {
        #[cfg(feature = "ps1")]
        if crate::games::ps1::RUNNING.load(Relaxed) {
            self.ps1_frame(display).await;
            return;
        }
        // The PS1 game is over: give back the memory its last picture is shown with.
        #[cfg(feature = "ps1")]
        if platform::board::uses_line_memory() {
            display.back_buffer().fill(0);
            display.present_at(platform::board::scanout_frames()).await;
            return;
        }
        let system = crate::games::running_system();
        let shoulders = system == Some(GameSystem::Gba);
        if system == Some(GameSystem::Pico8) && self.last_draw.is_none() {
            self.pico_pictures = (0, 0);
        }
        let is_nes = system == Some(GameSystem::Nes);
        let frames = match system {
            Some(GameSystem::Nes) => crate::games::nes::FRAMES.load(Relaxed),
            Some(GameSystem::GameBoy) => crate::games::gameboy::FRAMES.load(Relaxed),
            Some(GameSystem::Gba) => crate::games::gba::PICTURES.generation().unwrap_or_default(),
            Some(GameSystem::Pico8) => crate::games::pico8::PICTURES.generation().unwrap_or_default(),
            Some(GameSystem::Snes) => crate::games::snes::PICTURES.generation().unwrap_or_default(),
            // Drawn by `ps1_frame` above.
            Some(GameSystem::Ps1) => return,
            None => {
                Timer::after(Duration::from_millis(16)).await;
                return;
            }
        };
        // A crop change resizes the picture, so its margins are redrawn.
        let region = crate::games::nes::visible_region();
        let mut held = crate::games::controls::held();
        if option_env!("KAMENO_BENCH_PLAY").is_some() {
            held |= match system {
                Some(GameSystem::Gba) => {
                    crate::games::gba::benchmark_buttons(crate::games::gba::FRAMES.load(Relaxed))
                }
                Some(GameSystem::Pico8) => {
                    crate::games::pico8::benchmark_buttons(crate::games::pico8::FRAMES.load(Relaxed))
                }
                _ => 0,
            };
        }
        // GBA picture between the controls (smaller) instead of under them.
        let gba_fit = shoulders && crate::settings::storage::read_cached(|cache| cache.hardware_settings.gba_fit) == 1;
        // A crop or layout change resizes the picture and redraws the margins.
        let overlay = (self.show(), held, if is_nes { region.width } else { u32::from(gba_fit) });
        let mut frame_key = (system, frames, overlay);
        let deferred_picture = matches!(system, Some(GameSystem::Gba | GameSystem::Pico8 | GameSystem::Snes));
        // The game's next picture will carry any changed controls. An
        // overlay-only update would scale the previous picture again and
        // could hold the back buffer when the next picture arrives.
        if self.last_draw.is_some_and(|(previous_system, previous_frame, previous_overlay)| {
            previous_system == system
                && previous_frame == frames
                // The SNES's next picture only comes with something new in it.
                && (deferred_picture && system != Some(GameSystem::Snes) || previous_overlay == overlay)
        }) {
            Timer::after(Duration::from_millis(2)).await;
            return;
        }
        if self.last_draw.is_some_and(|(previous, _, _)| previous != system) {
            self.buffers.fill((0, (Show::Nothing, 0, 0)));
            self.pictures = (0, 0);
        }
        if system == Some(GameSystem::GameBoy) && self.image.is_none() {
            self.image = platform::gfx::Image::blank(
                crate::games::gameboy::WIDTH as u32,
                crate::games::gameboy::HEIGHT as u32,
            );
        }
        {
            let mut fb = display.back_buffer();
            let address = fb.as_mut_ptr() as usize;
            let cached = self.buffers.iter().position(|(ptr, _)| *ptr == address);
            let margins_dirty = cached.is_none_or(|i| self.buffers[i].1 != overlay);
            // What this buffer showed last, before it is updated below.
            let buffer_overlay = cached.map(|i| self.buffers[i].1);
            if margins_dirty {
                let crop_dirty = cached.is_none_or(|i| self.buffers[i].1.2 != overlay.2);
                let previous_overlay = cached.map(|i| self.buffers[i].1);
                // The GBA's PPA path rewrites its margins itself, only
                // where the controls changed: no clearing first.
                if crop_dirty {
                    fb.fill(0);
                } else if shoulders && (gba_fit || self.overlay.hardware != Some(true)) {
                    let side = frame_ui::screens::gamepad::SIDE;
                    fb.fill_rect(0, 0, side, HEIGHT, 0);
                    fb.fill_rect(WIDTH - side, 0, side, HEIGHT, 0);
                }
                if shoulders && !gba_fit {
                    // The GBA picture and the overlay pass cover all of
                    // the controls once the PPA path runs.
                    if self.overlay.hardware != Some(true) {
                        crate::games::controls::draw(&mut super::canvas(&mut fb), overlay.0, overlay.1, Layout::Gba);
                    }
                } else {
                    self.margins.update(overlay.0, overlay.1, layout(system), false);
                    let redraw_all = crop_dirty
                        || previous_overlay.is_none_or(|previous| {
                            previous.0 != overlay.0 && !GameMargins::only_menu(previous.0, overlay.0)
                        });
                    if redraw_all {
                        self.margins.copy_all(&mut fb);
                    } else if previous_overlay.is_some_and(|previous| previous.0 != overlay.0) {
                        self.margins.copy_menu(&mut fb);
                    } else if let Some(previous) = previous_overlay {
                        if previous.0 == Show::Controls {
                            self.margins.copy_changed(&mut fb, previous.1 ^ overlay.1);
                        }
                    }
                }
                if let Some(i) =
                    cached.or_else(|| self.buffers.iter().position(|(ptr, _)| *ptr == 0))
                {
                    self.buffers[i] = (address, overlay);
                }
            }
            if is_nes {
                // The part a TV showed (see nes::visible_region), centered.
                let scale = crate::games::nes::display_scale(region);
                let (w, h) = (
                    (region.width as f32 * scale) as u32,
                    (region.height as f32 * scale) as u32,
                );
                // The slot stays held across the PPA wait, which yields.
                let frame = crate::games::nes::acquire_latest_frame();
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
                let picture_width = (crate::games::gba::WIDTH as f32 * SCALE) as u32;
                let picture_height = (crate::games::gba::HEIGHT as f32 * SCALE) as u32;
                let (x, y) = (((1024 - picture_width) / 2) & !1, ((600 - picture_height) / 2) & !1);
                let Some((generation, _)) = crate::games::gba::PICTURES
                    .blit_next_blended(&mut fb, x, y, SCALE / crate::games::gba::ENLARGED as f32, &[])
                    .await
                else {
                    Timer::after(Duration::from_millis(2)).await;
                    return;
                };
                frame_key.1 = generation;
            } else if shoulders {
                // The full panel height, 900x600, with the menu buttons
                // and any on-screen controls laid over the picture.
                const SCALE: f32 = 3.75;
                let picture_width = (crate::games::gba::WIDTH as f32 * SCALE) as u32;
                let picture_x = (1024 - picture_width) / 2;
                let hardware = *self.overlay.hardware.get_or_insert_with(|| {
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
                    if self.overlay.update_strips(overlay.0, overlay.1, picture_x, picture_end) {
                        self.rebuilds.0 += 1;
                        self.rebuilds.1 += platform::now_us().wrapping_sub(start) as u32;
                    }
                    if margins_dirty {
                        let (x, end) = (picture_x as usize, picture_end as usize);
                        match buffer_overlay {
                            // Only presses changed: the rows of the widgets they changed.
                            Some((show, held, crop)) if show == overlay.0 && crop == overlay.2 => {
                                for (mask, rect) in ControlsOverlay::WIDGETS {
                                    if (held ^ overlay.1) & mask != 0 {
                                        self.overlay.write_margins(&mut fb, x, end, rect.y as usize..rect.bottom() as usize);
                                    }
                                }
                            }
                            _ => self.overlay.write_margins(&mut fb, x, end, 0..ControlsOverlay::HEIGHT as usize),
                        }
                    }
                    blends = self.overlay.blends(picture_x, picture_width);
                    if self.rebuilds.0 == 1 && self.blits.2 < 3 {
                        let px: u32 = blends.0[..blends.1].iter().map(|b| b.w * b.h).sum();
                        info!("gba display: {} blend blocks, {} pixels", blends.1, px);
                        for b in &blends.0[..blends.1] {
                            info!("  blend x {} y {} {}x{}", b.x, b.y, b.w, b.h);
                        }
                    }
                }
                let blit_start = platform::now_us();
                let Some((generation, blended)) = crate::games::gba::PICTURES
                    .blit_next_blended(&mut fb, picture_x, 0, SCALE / crate::games::gba::ENLARGED as f32, &blends.0[..blends.1])
                    .await
                else {
                    Timer::after(Duration::from_millis(2)).await;
                    return;
                };
                frame_key.1 = generation;
                let overlay_start = platform::now_us();
                if !hardware || !blended {
                    if self.overlay.state != Some((overlay.0, overlay.1, Layout::Gba)) {
                        let start = platform::now_us();
                        self.overlay.rebuild(overlay.0, overlay.1, Layout::Gba);
                        self.rebuilds.0 += 1;
                        self.rebuilds.1 += platform::now_us().wrapping_sub(start) as u32;
                    }
                    self.overlay.draw_over(&mut fb, overlay.0, overlay.1, picture_x as usize, picture_width as usize);
                }
                let done = platform::now_us();
                self.blits.0 += overlay_start.wrapping_sub(blit_start);
                self.blits.1 += done.wrapping_sub(overlay_start);
                self.blits.2 += 1;
                if self.blits.2 == 300 {
                                let (sync_us, ppa_us) = platform::gfx::take_times();
                    info!("gba display: cache write-back {} us, PPA operations {} us per frame", sync_us / 300, ppa_us / 300);
                    info!(
                        "gba display: blit avg {} us (PPA {}), overlay avg {} us (PPA {}); {} control rebuilds, {} us each",
                        self.blits.0 / 300,
                        platform::board::PPA_SCALE_US.swap(0, Relaxed) / 300,
                        self.blits.1 / 300,
                        platform::board::PPA_BLEND_US.swap(0, Relaxed) / 300,
                        self.rebuilds.0,
                        self.rebuilds.1 / self.rebuilds.0.max(1),
                    );
                    self.blits = (0, 0, 0);
                    self.rebuilds = (0, 0);
                }
            } else if system == Some(GameSystem::Pico8) {
                // 576x576, centered between the touch controls.
                let side = crate::games::pico8::PICTURE;
                let Some(generation) = crate::games::pico8::PICTURES
                    .blit_next_pending(&mut fb, (1024 - side) / 2, (600 - side) / 2, crate::games::pico8::SCALE)
                    .await
                else {
                    Timer::after(Duration::from_millis(2)).await;
                    return;
                };
                frame_key.1 = generation;
            } else if system == Some(GameSystem::Snes) {
                // 640x560, between the touch controls.
                const SCALE: f32 = 1.25;
                let (width, height) = (crate::games::snes::WIDTH * 5 / 4, crate::games::snes::HEIGHT * 5 / 4);
                let Some((generation, _)) = crate::games::snes::PICTURES
                    .blit_next_blended(&mut fb, (1024 - width) / 2, (600 - height) / 2, SCALE, &[])
                    .await
                else {
                    Timer::after(Duration::from_millis(2)).await;
                    return;
                };
                frame_key.1 = generation;
            } else if let Some(image) = self.image.as_mut() {
                let pixels = image.pixels_mut();
                let palette = crate::settings::storage::read_cached(|c| c.game_settings.gb_palette);
                let shades = PALETTES.get(usize::from(palette)).copied().unwrap_or(PALETTES[0]);
                crate::games::gameboy::with_latest_frame(|frame| {
                    let colors = crate::games::gameboy::frame_colors(frame, shades);
                    // Stored turned: `blit_integer` copies it as it is.
                    for (dst, src) in pixels
                        .chunks_exact_mut(crate::games::gameboy::WIDTH)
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
        if system == Some(GameSystem::Snes) && self.last_draw.is_none_or(|(_, last, _)| last != frame_key.1) {
            let waiting = crate::games::snes::PICTURES.pending_count();
            display.wait_until(self.cadence.refresh_for(frame_key.1, platform::board::scanout_frames(), waiting)).await;
        }
        match display.present().await {
            Ok(()) => {
                if system == Some(GameSystem::Pico8) {
                    crate::games::pico8::PICTURES.mark_presented(frame_key.1);
                    self.pico_pictures.0 += 1;
                }
                if deferred_picture
                    && let Some((previous_system, previous_frame, _)) = self.last_draw
                    && previous_system == system
                    && previous_frame != frame_key.1
                {
                    self.pictures.0 += 1;
                    self.pictures.1 +=
                        frame_key.1.wrapping_sub(previous_frame).saturating_sub(1);
                    if system == Some(GameSystem::Pico8) {
                        self.pico_pictures.1 +=
                            frame_key.1.wrapping_sub(previous_frame).saturating_sub(1);
                    }
                    if self.pictures.0 == 300 {
                        info!(
                            "{system:?} display: 300 new pictures presented, {} superseded",
                            self.pictures.1
                        );
                        self.pictures = (0, 0);
                    }
                }
                self.last_draw = Some(frame_key);
            }
            Err(e) => warn!("present failed: {:?}", e),
        }
    }
}
