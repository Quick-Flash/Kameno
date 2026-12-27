/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The photo screen: swipes, the slideshow, and the controls a tap shows
//! over the photo (music, volume, brightness).

use alloc::boxed::Box;
use core::sync::atomic::Ordering::{Acquire, Relaxed};

use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_10X20;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics::text::Text;
use frame_ui::{Canvas, Rect};
use frame_ui::clock::{Corner, STEPS, Face};
use frame_ui::screens::overlay;
use frame_ui::weather::Weather;
use log::{info, warn};
use platform::board::Display;
use platform::dma::{DmaCopier, RectCopier};

use super::groups::Of;
use super::{BRIGHTNESS, Input, Mode};
use crate::media::photo::{GALLERY, GALLERY_CHANGED};
use crate::media::viewer::{Gesture, Outcome, View};

/// How long the controls stay up after a tap or a touch.
const CONTROLS_MS: u32 = 8_000;
const TEXT: MonoTextStyle<'static, Rgb565> = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);

/// Statistics from the first moving frame to the one the photo rests in.
#[derive(Default)]
struct Movement {
    start_ms: u32,
    frames: u32,
    us_max: u32,
    us_sum: u32,
    present_us: u32,
    unchanged: u32,
    manual: bool,
}

/// What a frame buffer holds, apart from the sliders: the picture, its
/// index and generation, the button pressed, the music's changes, and the
/// controller's ring.
type Drawn = (usize, usize, u32, Option<overlay::Target>, u32, Option<Rect>);

pub struct Screen {
    /// A recipe's pictures are shown; leaving goes back to it.
    recipe: bool,
    gesture: Gesture,
    /// AXI-GDMA copier (128-byte bursts: ~9 ms per frame).
    dma: Option<DmaCopier>,
    rect: Option<RectCopier>,
    /// The last touch or slide.
    last_input_ms: u32,
    /// The controls are shown until then.
    controls_until: Option<u32>,
    /// The touch began on the controls (and on which): theirs until it lifts.
    controls_touch: bool,
    press: Option<overlay::Target>,
    /// The volume slider under the finger, saved when it lifts.
    volume: Option<u8>,
    controls_drawn: (bool, Option<overlay::Target>, u8, u32, u8, Option<Rect>),
    /// The buffers with the controls drawn, by address: dragging a slider
    /// then redraws only the sliders.
    buffers: [Option<(usize, Drawn)>; 3],
    /// The clock and weather last drawn.
    clock_drawn: (Option<Corner>, Option<Weather>),
    pub clock_face: Box<Face>,
    /// Photo generation last drawn (`u32::MAX`: none yet).
    drawn_generation: u32,
    drawn_position: (i32, bool),
    movement: Movement,
    /// The video (its place in the album) that has played: not again until
    /// another photo was there.
    played: Option<usize>,
    /// Go on to the next photo.
    advance: bool,
}

/// Turn to the next photo, or the previous one.
fn rotate(forward: bool) {
    let old = GALLERY.lock(|g| {
        let mut g = g.borrow_mut();
        if forward {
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
}

/// The controls, the same over a photo and over a video of its album.
pub(super) fn controls<R>(volume: u8, pressed: Option<overlay::Target>, recipe: bool, f: impl FnOnce(&overlay::Model<'_>) -> R) -> R {
    // Copied out: drawing takes milliseconds, too long to hold the player's
    // lock (interrupts off).
    let mut title = heapless::String::<{ crate::storage::files::UPLOAD_NAME_MAX }>::new();
    let mut album = heapless::String::<{ crate::storage::files::FOLDER_MAX }>::new();
    let mut music = crate::media::music::now(|n| {
        let _ = title.push_str(n.title);
        n.music
    });
    // It waits for the video.
    if music == overlay::Music::Playing && crate::media::video::has_sound() {
        music = overlay::Music::Paused;
    }
    let albums = crate::media::photo::album(|name, albums| {
        let _ = album.push_str(name);
        albums
    });
    let shuffled = crate::settings::storage::read_cached(|c| c.slideshow_settings.photo_shuffle) == 1;
    f(&overlay::Model {
        brightness: BRIGHTNESS.load(Relaxed),
        volume,
        music,
        nothing: "No music: send MP3s with the Kameno app",
        title: &title,
        songs: true,
        album: &album,
        albums,
        add: !recipe,
        order: Some(if shuffled { "Shuffled" } else { "In order" }).filter(|_| !recipe),
        sound: Some(crate::media::video::sound_name()).filter(|_| !recipe),
        pressed,
    })
}

/// Do what a control of [`controls`] asks for; returns the screen to go to,
/// if any.
pub(super) async fn act(action: overlay::Action) -> Option<Mode> {
    use crate::media::music::{Command, command};
    match action {
        overlay::Action::Home => return Some(Mode::Home),
        overlay::Action::Songs => return Some(Mode::Music),
        // The music in place of the video's sound.
        overlay::Action::PlayPause if crate::media::video::has_sound() => crate::media::video::change_sound().await,
        overlay::Action::PlayPause => command(Command::PlayPause),
        overlay::Action::Next => command(Command::Next),
        overlay::Action::Previous => command(Command::Previous),
        overlay::Action::Albums => return Some(Mode::Groups(Of::Photos)),
        overlay::Action::PhotoAlbums => return Some(Mode::Groups(Of::Photo)),
        overlay::Action::Order => {
            if crate::board_settings::update_and_queue_slideshow_settings(|s| s.photo_shuffle ^= 1).await.is_err() {
                warn!("overlay: order not saved");
            }
            crate::media::photo::reindex();
        }
        overlay::Action::Sound => crate::media::video::change_sound().await,
        overlay::Action::Brightness(_) => {
            let value = BRIGHTNESS.load(Relaxed);
            if crate::board_settings::update_and_queue_global_settings(|s| s.backlight = value).await.is_err() {
                warn!("overlay: brightness not saved");
            }
        }
        overlay::Action::Volume(value) => {
            if crate::board_settings::update_and_queue_global_settings(|s| s.volume = value).await.is_err() {
                warn!("overlay: volume not saved");
            }
        }
    }
    None
}

impl Screen {
    pub fn new() -> Self {
        let dma = DmaCopier::with_burst(128).ok();
        if dma.is_none() {
            warn!("ui: no DMA copier; photo viewer disabled");
        }
        let rect = if option_env!("KAMENO_APP_COPY") != Some("axi") {
            // SAFETY: the renderer is the only owner of the 2D copy engine.
            match unsafe { RectCopier::new() } {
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
        Self {
            recipe: false,
            gesture: Gesture::new(),
            dma,
            rect,
            last_input_ms: 0,
            controls_until: None,
            controls_touch: false,
            press: None,
            volume: None,
            controls_drawn: (false, None, 0, 0, 0, None),
            buffers: [None; 3],
            clock_drawn: (None, None),
            // SAFETY: zeros are a face (see `Face::EMPTY`).
            clock_face: unsafe { Box::<Face>::new_zeroed().assume_init() },
            drawn_generation: u32::MAX,
            drawn_position: (0, false),
            movement: Movement::default(),
            played: None,
            advance: false,
        }
    }

    /// Back from the album's video.
    pub fn after_video(&mut self, now_ms: u32, why: super::video::Leave) {
        self.controls_until = (why == super::video::Leave::Changed).then(|| now_ms.wrapping_add(CONTROLS_MS));
        self.played = GALLERY.lock(|g| Some(g.borrow().index));
        self.advance = why == super::video::Leave::Ended;
        self.last_input_ms = now_ms;
    }

    /// Another screen comes or goes: draw afresh.
    pub fn reset(&mut self) {
        self.drawn_generation = u32::MAX;
        self.buffers = [None; 3];
        self.gesture = Gesture::new();
        self.movement.frames = 0;
        self.controls_touch = false;
        self.press = None;
        self.volume = None;
        self.played = None;
    }

    /// The pictures asked for are a recipe's (`photo::show_recipe`).
    pub fn show_recipe(&mut self) {
        self.recipe = true;
    }

    /// The screen is not shown: back to the album after a recipe's pictures.
    pub fn end_recipe(&mut self) {
        if core::mem::take(&mut self.recipe) {
            crate::media::photo::end_recipe();
        }
    }

    /// The controls are shown.
    pub fn controls_up(&self) -> bool {
        self.controls_until.is_some()
    }

    /// Where leaving goes.
    pub fn home(&self) -> Mode {
        if self.recipe { Mode::Recipes } else { Mode::Home }
    }

    /// Handle touches and draw; returns the screen to go to, if any.
    pub async fn frame(&mut self, display: &mut Display, input: &Input) -> Option<Mode> {
        let now_ms = input.now_ms;
        let mut touch_x = input.held().then(|| input.at().0);

        if self.controls_up() && crate::games::controller::held() {
            self.controls_until = Some(now_ms.wrapping_add(CONTROLS_MS));
        }
        // The controls over the photo: a touch that starts on them is
        // theirs until it lifts, not a swipe.
        if self.controls_until.is_some_and(|until| until.wrapping_sub(now_ms) as i32 <= 0) {
            self.controls_until = None;
        }
        let (x, y) = input.at();
        if input.held() && !self.controls_touch && !self.gesture.active() && self.controls_until.is_some() && overlay::covers(x, y) {
            self.controls_touch = true;
            self.press = controls(0, None, self.recipe, |model| overlay::target(model, x, y));
        }
        if self.controls_touch {
            touch_x = None;
            self.controls_until = Some(now_ms.wrapping_add(CONTROLS_MS));
            let action = self.press.map(|target| overlay::action(target, y));
            if input.held() {
                // The slider follows the finger: preview live.
                match action {
                    Some(overlay::Action::Brightness(value)) => BRIGHTNESS.store(value, Relaxed),
                    Some(overlay::Action::Volume(value)) => self.volume = Some(value),
                    _ => {}
                }
            } else {
                self.controls_touch = false;
                self.press = None;
                match action {
                    Some(overlay::Action::Home) => {
                        self.controls_until = None;
                        return Some(self.home());
                    }
                    Some(mut action) => {
                        // Where the finger was last seen.
                        if let (overlay::Action::Volume(value), Some(last)) = (&mut action, self.volume.take()) {
                            *value = last;
                        }
                        // Drawn before with what may have changed now.
                        self.buffers = [None; 3];
                        if let Some(next) = act(action).await {
                            self.controls_until = None;
                            return Some(next);
                        }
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
            crate::media::photo::VIDEO.lock(|v| *v.borrow_mut() = None);
            self.played = None;
            self.gesture = Gesture::new();
            GALLERY_CHANGED.signal(());
        }
        let asked = dropped.is_some();
        // Pictures are freed here, outside the lock.
        drop(dropped);

        let has = GALLERY.lock(|g| {
            let g = g.borrow();
            (g.prev.is_some(), g.next.is_some())
        });
        let slide_ms = crate::media::photo::SLIDE_SECONDS
            .load(Relaxed)
            .max(1)
            * 1000;
        // The slideshow waits while the controls are up, and gives a photo
        // asked for (or found here on coming back) its full time.
        if asked || self.drawn_generation == u32::MAX || touch_x.is_some() || self.gesture.active() || self.controls_until.is_some() {
            self.last_input_ms = now_ms;
        } else if now_ms.wrapping_sub(self.last_input_ms) > slide_ms && has.1 {
            self.gesture.auto_next();
            self.last_input_ms = now_ms;
        }

        let mut redraw = false;
        if core::mem::take(&mut self.advance) {
            match has.1 {
                true => self.gesture.auto_next(),
                // Alone in its album: again.
                false => self.played = None,
            }
        }
        // The phone turns it. A neighbour still loading is waited for.
        if touch_x.is_none() && !self.gesture.active() {
            let ready = |step: &i8| if *step > 0 { has.1 } else { has.0 };
            if let Some(step) = crate::media::photo::STEP.lock(|s| s.take().filter(|step| ready(step) || { s.set(Some(*step)); false })) {
                self.controls_until = None;
                self.gesture.auto(step > 0);
            }
        }
        // A video plays once it has come to rest.
        if touch_x.is_none() && !self.gesture.active() && self.controls_until.is_none() && !crate::media::photo::releasing() {
            let index = GALLERY.lock(|g| g.borrow().index);
            let video = crate::media::photo::VIDEO.lock(|v| v.borrow().filter(|(at, _)| *at == index && self.played != Some(index)));
            if let Some((_, path)) = video {
                crate::media::video::play(path);
                return Some(Mode::Video);
            }
        }
        match self.gesture.update(touch_x, has, now_ms) {
            // A tap shows or hides the controls; a long press leaves.
            Outcome::Tap => {
                self.controls_until = match self.controls_until {
                    Some(_) => None,
                    None => Some(now_ms.wrapping_add(CONTROLS_MS)),
                };
            }
            Outcome::LongPress => return Some(self.home()),
            Outcome::Step(dir) => {
                // Rotate in the same frame the slide lands, so the photo
                // that slid in stays put.
                rotate(dir > 0);
                self.played = None;
                redraw = true;
            }
            Outcome::None => {}
        }
        // A swipe puts the controls away: too much to draw on each frame.
        if self.gesture.dx != 0 {
            self.controls_until = None;
        }

        let overlay_now = (
            self.controls_until.is_some(),
            self.press,
            BRIGHTNESS.load(Relaxed),
            crate::media::music::CHANGED.load(Relaxed),
            self.volume.unwrap_or_else(|| {
                crate::settings::storage::read_cached(|cache| cache.global_settings.volume).min(100)
            }),
            super::nav::ring().filter(|_| self.controls_up()),
        );
        if overlay_now != self.controls_drawn {
            self.controls_drawn = overlay_now;
            redraw = true;
        }
        // Where the clock is, the controls have their buttons.
        // Redrawn while the photo rests: it takes too long for a slide.
        let clock = if self.gesture.active() {
            self.clock_drawn
        } else if overlay_now.0 {
            (None, None)
        } else {
            (crate::clock::on_photos(), crate::network::weather::on_photos())
        };
        if clock != self.clock_drawn {
            self.clock_drawn = clock;
            redraw = true;
        }
        let generation = crate::media::photo::GENERATION.load(Acquire);
        let position = (crate::media::viewer::quantize_dx(self.gesture.dx), self.gesture.dx == 0);
        let movement_finished = self.movement.frames > 0 && !self.gesture.active();
        if position != self.drawn_position
            || redraw
            || generation != self.drawn_generation
            || movement_finished
        {
            self.drawn_position = position;
            self.drawn_generation = generation;
            let start = platform::now_us();
            {
                let mut fb = display.back_buffer();
                let (view, index) = GALLERY.lock(|g| {
                    let g = g.borrow();
                    (View::of(&g), g.index)
                });
                if view.current.is_none() {
                    fb.fill(0);
                }
                let ptr = fb.as_mut_ptr();
                let button = self.press.filter(|t| !matches!(t, overlay::Target::Brightness | overlay::Target::Volume));
                let content = view.current.filter(|_| overlay_now.0).map(|picture| (ptr as usize, (picture, index, generation, button, overlay_now.3, overlay_now.5)));
                let sliders_only = content.is_some() && self.buffers.contains(&content);
                if !sliders_only {
                    // Forget what this buffer held; take its place, or a free one.
                    for b in &mut self.buffers {
                        if b.is_some_and(|(at, _)| at == ptr as usize) {
                            *b = None;
                        }
                    }
                    if let Some(free) = self.buffers.iter_mut().find(|b| b.is_none()) {
                        *free = content;
                    }
                }
                // The photos are stored turned, like the screen: a drag
                // to the right moves them left there, and the previous
                // photo comes in from the stored right.
                let stored = View { prev: view.next, current: view.current, next: view.prev };
                // The clock and weather, in steps: the copy beside them needs
                // a hand now and then.
                if !overlay_now.0 {
                    self.clock_face.set(clock.0, clock.1);
                }
                let face = &self.clock_face;
                let over = async {
                    const BAND: usize = crate::media::viewer::BAND;
                    // SAFETY: the buffer's first rows, which nothing else
                    // touches while `compose` runs this.
                    let band = unsafe { core::slice::from_raw_parts_mut(ptr, 1024 * BAND) };
                    let clip = Rect::new(0, 600 - BAND as i32, 1024, BAND as i32);
                    let mut c = Canvas::with_clip_stride(band, 1024, 600, 1024, clip).turned();
                    if clock != (None, None) {
                        for step in 0..STEPS {
                            face.draw(&mut c, step);
                            embassy_futures::yield_now().await;
                        }
                    }
                };
                let drew = match self.dma.as_mut() {
                    _ if sliders_only => true,
                    Some(dma) => {
                        crate::media::viewer::compose(ptr, stored, -position.0, dma, &mut self.rect, over).await
                    }
                    None => false,
                };
                if !drew {
                    let _ = Text::new(
                        "Loading photos...",
                        Point::new(1024 / 2 - 90, 600 / 2),
                        TEXT,
                    )
                    .draw(&mut fb);
                }
                // The photo's number and name only with the controls
                // (or when there is no photo to show).
                if position.1 && !sliders_only && (overlay_now.0 || !drew) {
                    crate::media::photo::CAPTION.lock(|c| {
                        let _ =
                            Text::new(c.borrow().as_str(), Point::new(16, 600 - 16), TEXT)
                                .draw(&mut fb);
                    });
                }
                if overlay_now.0 {
                    let canvas = &mut super::canvas(&mut fb);
                    controls(overlay_now.4, self.press, self.recipe, |model| match sliders_only {
                        true => overlay::sliders(canvas, model),
                        false => overlay::draw(canvas, model),
                    });
                }
            }
            let render_us = platform::now_us().wrapping_sub(start) as u32;
            let present_start = platform::now_us();
            super::present(display).await;
            let present_us = platform::now_us().wrapping_sub(present_start) as u32;
            // Per-movement statistics: from the first moving frame to
            // the frame the photo comes to rest.
            if self.gesture.active() {
                if self.movement.frames == 0 {
                    self.movement = Movement { start_ms: now_ms, ..Movement::default() };
                }
                self.movement.frames += 1;
                self.movement.us_max = self.movement.us_max.max(render_us);
                self.movement.us_sum += render_us;
                self.movement.present_us += present_us;
                self.movement.manual |= touch_x.is_some();
            } else if self.movement.frames > 0 {
                let ms = now_ms.wrapping_sub(self.movement.start_ms).max(1);
                info!(
                    "viewer: step {} px, {} {} slide: {} frames in {} ms = {} fps; compose avg {} us max {} us; present avg {} us; {} unchanged polls; copiers on cores {} {} ({} / {} us)",
                    crate::media::viewer::shift_step(),
                    if self.rect.is_some() { "2D DMA" } else { "AXI" },
                    if self.movement.manual { "touch" } else { "automatic" },
                    self.movement.frames,
                    ms,
                    self.movement.frames * 1000 / ms,
                    self.movement.us_sum / self.movement.frames,
                    self.movement.us_max,
                    self.movement.present_us / self.movement.frames,
                    self.movement.unchanged,
                    crate::media::viewer::COPIER_CORE[0].load(Relaxed),
                    crate::media::viewer::COPIER_CORE[1].load(Relaxed),
                    crate::media::viewer::COPIER_US[0].load(Relaxed),
                    crate::media::viewer::COPIER_US[1].load(Relaxed)
                );
                self.movement.frames = 0;
            }
        } else {
            if self.gesture.active() {
                self.movement.unchanged += 1;
            }
            super::touch_or_tick().await;
        }
        None
    }
}
