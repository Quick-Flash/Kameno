/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The touch UI: one task draws the screen in front and moves between
//! screens (`ui/`), another polls the touch panel.

mod battery;
mod controller;
mod controls;
mod game;
mod groups;
mod home;
mod music;
mod nav;
mod options;
mod photos;
mod recipes;
mod scores;
mod settings;
mod sleep;
mod status;
mod sticks;
mod video;
mod wifi;

use core::sync::atomic::Ordering::{AcqRel, Relaxed};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use frame_ui::Canvas;
use frame_ui::touch::{Event, Finger};
use log::{info, warn};
use platform::board::{Display, FrameBuffer, MAX_TOUCH_POINTS, Touch, TouchPoint};

/// Backlight percentage from settings.
pub static BRIGHTNESS: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(80);
/// The phone asks to put the frame to sleep.
pub static SLEEP: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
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
            crate::diagnostics::task_stats::spawn(spawner, "render", render(display, spawner).unwrap())
        }
        Err(e) => warn!("display init failed: {:?}", e),
    }
    match Touch::init() {
        Ok(touch) => crate::diagnostics::task_stats::spawn(spawner, "touch_poll", touch_poll(touch).unwrap()),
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
    /// The menu of the running game, which waits.
    Options,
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
    /// The network (`frame_ui::screens::wifi`).
    Wifi,
    /// The videos (`crate::media::video`).
    Video,
    /// Sorting things into groups (`frame_ui::screens::groups`).
    Groups(groups::Of),
    /// Off until a tap ([`sleep`]).
    Sleep,
}

/// Upright drawing on the back buffer, stored turned (see `FrameBuffer`).
fn canvas<'a>(fb: &'a mut FrameBuffer<'_>) -> Canvas<'a> {
    let (width, height) = (i32::from(fb.width()), i32::from(fb.height()));
    let (pixels, stride) = fb.pixels_mut();
    Canvas::with_stride(pixels, width, height, stride).turned().with_stops(nav::stops)
}

/// Show the back buffer.
async fn present(display: &mut Display) -> bool {
    let result = display.present().await;
    if let Err(e) = &result {
        warn!("present failed: {:?}", e);
    }
    result.is_ok()
}

/// Nothing to draw: look again in a frame.
async fn tick() {
    Timer::after(Duration::from_millis(16)).await;
}

/// Look again in a frame, or as soon as a touch changes.
async fn touch_or_tick() {
    let _ = with_timeout(Duration::from_millis(16), TOUCH_CHANGED.wait()).await;
}

/// How long a screen may stand unused before the photos come back, ms
/// (`None`: it stays).
fn stays_for(mode: Mode, recipes: &recipes::Screen) -> Option<u32> {
    // Who starts in the status screen does not want the photos.
    if crate::settings::storage::read_cached(|c| c.hardware_settings.start_in_photos) == 0
        || crate::media::photo::GALLERY.lock(|g| g.borrow().count) == 0
    {
        return None;
    }
    let minutes = match mode {
        Mode::Home | Mode::Library | Mode::Groups(_) | Mode::Music | Mode::Settings | Mode::Status => 5,
        // It is saved, and waits.
        Mode::Game | Mode::Options => 15,
        Mode::Recipes if recipes.browsing() => 5,
        Mode::Wifi if crate::network::wifi::link(|l| matches!(l, frame_ui::screens::wifi::Link::Connected { .. })) => 5,
        // Someone cooks, plays a board game, sets the frame up, or watches.
        Mode::Video | Mode::Recipes | Mode::Scores | Mode::Wifi | Mode::Photo | Mode::Sleep => return None,
    };
    Some(minutes * 60_000)
}

/// The fingers on the panel this time round.
struct Input {
    now_ms: u32,
    points: [TouchPoint; MAX_TOUCH_POINTS],
    /// How many of `points` touch.
    n: usize,
    /// What the first finger did.
    event: Event,
    /// Where it went down, and how far it has moved since.
    start: (i32, i32),
    delta: (i32, i32),
}

impl Input {
    fn at(&self) -> (i32, i32) {
        (i32::from(self.points[0].x), i32::from(self.points[0].y))
    }

    fn held(&self) -> bool {
        self.n > 0
    }
}

#[embassy_executor::task]
async fn render(display: Display, spawner: Spawner) {
    // SAFETY: the future holds only `Display` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    // The panel and the PPA wait for this task, which a game's long polls
    // would keep from running.
    embassy_executor::raw::make_urgent().await;
    alloc::boxed::Box::pin(render_body(display, spawner)).await;
}

async fn render_body(mut display: Display, spawner: Spawner) {
    crate::media::viewer::spawn_copiers(spawner);
    crate::storage::library::init();
    info!("render: {}x{}", display.width(), display.height());
    if option_env!("KAMENO_PPA_BENCH").is_some() {
        controls::ppa_blend_bench();
    }

    let start_in_photos = crate::settings::storage::read_cached(|c| c.hardware_settings.start_in_photos) == 1;
    let mut mode = if start_in_photos { Mode::Photo } else { Mode::Status };
    // The screen drawn last: another one is entered below.
    let mut shown = mode;
    let mut home = home::Screen::default();
    let mut music = music::Screen::default();
    let mut scores = scores::Screen::default();
    let mut recipes = recipes::Screen::default();
    let mut settings = settings::Screen::default();
    let mut status = status::Screen::default();
    let mut wifi = wifi::Screen::default();
    // In PSRAM: this future takes from core 0's stack.
    let photos = alloc::boxed::Box::leak(alloc::boxed::Box::new(photos::Screen::new()));
    let mut video = video::Screen::new();
    let mut game = game::Screen::new();
    let mut options = options::Screen::default();
    nav::init();
    let mut nav = nav::Nav::new();
    let groups = groups::Screen::new();
    // The game library re-reads /ROMS each time it is opened.
    let mut library_stale = true;
    // The screen in front has something new to draw.
    let mut dirty = true;
    // A touch that caused a screen change belongs to the old screen: ignore
    // it until the finger lifts.
    let mut swallow = false;
    let mut finger = Finger::new();
    let mut battery = battery::Watch::new();
    let mut applied_brightness = None;
    // When a finger, the controller or another screen was there last.
    let mut used_ms = 0;

    loop {
        let now_ms = (platform::now_us() / 1000) as u32;
        if mode != Mode::Photo {
            photos.end_recipe();
        }
        // A recipe timer ran out: show it from the idle screens.
        if recipes.timers(now_ms, matches!(mode, Mode::Home | Mode::Photo)) {
            mode = Mode::Recipes;
        }
        // Home shows the level.
        dirty |= battery.check(now_ms, &mut display).await && mode == Mode::Home;
        // An emulator is about to need the memory: free the decoded photos
        // here, the only place that may (nothing is being copied from them
        // between iterations).
        if crate::media::photo::releasing() {
            let freed = crate::media::photo::GALLERY.lock(|g| {
                let mut g = g.borrow_mut();
                (g.prev.take(), g.current.take(), g.next.take())
            });
            drop(freed);
            if mode == Mode::Video {
                mode = Mode::Photo;
            }
            // Not one just opened over a game.
            if crate::storage::library::starting() {
                crate::storage::library::release();
            }
        }
        let brightness = BRIGHTNESS.load(Relaxed);
        if applied_brightness != Some(brightness) {
            match display.set_backlight(brightness) {
                Ok(()) => {
                    applied_brightness = Some(brightness);
                    info!("render: backlight {}%", brightness);
                }
                Err(e) => warn!("render: could not set backlight: {:?}", e),
            }
        }

        let (mut points, mut n) = CONTACTS.lock(|c| c.get());
        let on = match mode {
            Mode::Game | Mode::Sleep => nav::On::Other,
            Mode::Settings if settings.takes_pad() => nav::On::Other,
            Mode::Options if options.takes_pad() => nav::On::Other,
            Mode::Photo if photos.controls_up() => nav::On::PhotoControls,
            Mode::Video if video.controls_up() => nav::On::PhotoControls,
            Mode::Photo | Mode::Video => nav::On::Photo,
            _ => nav::On::Screen,
        };
        match nav.update(now_ms, on, n > 0, &mut dirty) {
            nav::Does::Nothing => {}
            nav::Does::Touch((x, y)) => {
                points[0] = TouchPoint { x: x as u16, y: y as u16, ..TouchPoint::default() };
                n = 1;
            }
            nav::Does::Turn(by) => crate::media::photo::step(by),
            nav::Does::Leave => mode = if mode == Mode::Photo { photos.home() } else { Mode::Home },
        }
        if swallow {
            swallow = n > 0;
            n = 0;
        }
        let event = finger.update(n > 0, i32::from(points[0].x), i32::from(points[0].y));
        let input = Input { now_ms, points, n, event, start: finger.start(), delta: finger.delta() };
        if crate::games::SHOW_UPLOADED_GAME.swap(false, AcqRel) {
            mode = Mode::Game;
        }
        if crate::games::SHOW_LIBRARY.swap(false, AcqRel) {
            mode = Mode::Library;
        }
        if crate::media::photo::SHOW.swap(false, AcqRel) {
            mode = Mode::Photo;
        }
        // A new frame: nothing to look at yet but how to set it up.
        if crate::network::wifi::NEW_FRAME.swap(false, AcqRel)
            && matches!(mode, Mode::Photo | Mode::Status | Mode::Home)
            && crate::media::photo::GALLERY.lock(|g| g.borrow().count) == 0
        {
            mode = Mode::Wifi;
        }
        let next = match mode {
            Mode::Home => home.touch(&input, &mut dirty),
            Mode::Music => music.touch(&input, &mut dirty).await,
            Mode::Scores => scores.touch(&input, &mut dirty),
            Mode::Recipes => recipes.touch(&input, &mut dirty).await,
            Mode::Settings => settings.touch(&input, &mut dirty).await,
            Mode::Status => status.touch(&input),
            Mode::Wifi => wifi.touch(&input, &mut dirty),
            Mode::Game => game.touch(&input, &mut swallow),
            Mode::Options => options.touch(&input, &mut dirty).await,
            Mode::Library => library_touch(&input, &mut dirty).await,
            Mode::Groups(_) => groups.touch(&input, &mut dirty, &mut recipes).await,
            Mode::Video => video.touch(&input).await,
            // Handled as it draws: a swipe moves the photo.
            Mode::Photo | Mode::Sleep => None,
        };
        if SLEEP.swap(false, AcqRel) || next == Some(Mode::Sleep) {
            sleep::run(&mut display).await;
            // Tapped in time to stay awake.
            dirty = true;
            swallow = true;
            continue;
        }
        match (mode, next) {
            // The list may have changed since.
            (Mode::Home | Mode::Groups(_), Some(Mode::Recipes)) => recipes.stale = true,
            (Mode::Recipes, Some(Mode::Photo)) => photos.show_recipe(),
            _ => {}
        }
        mode = next.unwrap_or(mode);
        // Not while the button is being chosen in the settings.
        if crate::games::controller::MODE_REQUEST.swap(false, AcqRel) && !settings.takes_pad() {
            mode = match crate::games::running_system() {
                Some(_) if mode == Mode::Game => Mode::Options,
                Some(_) => Mode::Game,
                None => Mode::Home,
            };
        }
        if input.held() || swallow || mode != shown || crate::games::controller::held() {
            used_ms = now_ms;
        } else if stays_for(mode, &recipes).is_some_and(|ms| now_ms.wrapping_sub(used_ms) > ms) {
            info!("render: {:?} unused, back to the photos", mode);
            mode = Mode::Photo;
        }
        game.press(&input, mode == Mode::Game && !swallow);

        if mode != shown {
            groups.close();
            if mode == Mode::Video || shown == Mode::Video {
                video.show(mode == Mode::Video);
            }
            let after_video = shown == Mode::Video && mode == Mode::Photo;
            shown = mode;
            info!("render: {:?} mode", mode);
            crate::games::set_game_visible(mode == Mode::Game, mode == Mode::Options);
            nav::forget();
            home = home::Screen::default();
            settings = settings::Screen::default();
            options = options::Screen::default();
            status = status::Screen::default();
            wifi = wifi::Screen::default();
            scores.reset();
            recipes.reset();
            photos.reset();
            if after_video {
                photos.after_video(now_ms, video.leave);
            }
            game.reset();
            match mode {
                Mode::Music => music.open(),
                Mode::Library => library_stale = true,
                Mode::Game => crate::storage::library::release(),
                Mode::Groups(of) => groups.open(of, &mut recipes),
                _ => {}
            }
            dirty = true;
            // A finger that moves a video away moves the next photo in.
            swallow |= input.held() && !after_video;
            if swallow {
                continue;
            }
        }

        match mode {
            Mode::Home => home.frame(&mut display, &mut dirty).await,
            Mode::Music => music.frame(&mut display, &mut dirty).await,
            Mode::Scores => scores.frame(&mut display, now_ms, &mut dirty).await,
            Mode::Recipes => recipes.frame(&mut display, now_ms, &mut dirty).await,
            Mode::Settings => settings.frame(&mut display, &mut dirty).await,
            Mode::Status => status.frame(&mut display).await,
            Mode::Wifi => wifi.frame(&mut display, &mut dirty).await,
            Mode::Game => game.frame(&mut display).await,
            Mode::Options => options.frame(&mut display, &mut dirty).await,
            Mode::Library => library_frame(&mut display, &mut library_stale, &mut dirty).await,
            Mode::Groups(_) => groups.frame(&mut display, &mut dirty, &mut recipes).await,
            Mode::Video => mode = video.frame(&mut display, now_ms, &mut photos.clock_face).await.unwrap_or(mode),
            // Never in front: `sleep::run` returns to Home.
            Mode::Sleep => mode = Mode::Home,
            Mode::Photo => {
                if let Some(next) = photos.frame(&mut display, &input).await {
                    mode = next;
                    swallow = input.held();
                }
            }
        }
    }
}

async fn library_touch(input: &Input, dirty: &mut bool) -> Option<Mode> {
    let (x, y) = input.start;
    match input.event {
        Event::Down => crate::storage::library::press(x, y),
        Event::Drag => {
            *dirty |= crate::storage::library::drag((x, y), input.delta.1);
            return None;
        }
        Event::Tap => {}
        Event::DragEnd | Event::None => return None,
    }
    *dirty = true;
    if input.event == Event::Down {
        return None;
    }
    match crate::storage::library::tap(x, y).await {
        crate::storage::library::Action::Back => Some(Mode::Home),
        crate::storage::library::Action::Resume => Some(Mode::Game),
        crate::storage::library::Action::Change => Some(Mode::Groups(groups::Of::Games)),
        // The game screen comes up once it is loaded (`SHOW_UPLOADED_GAME`).
        crate::storage::library::Action::Started | crate::storage::library::Action::None => None,
    }
}

async fn library_frame(display: &mut Display, stale: &mut bool, dirty: &mut bool) {
    let failed = crate::games::START_FAILED.swap(false, AcqRel);
    let regrouped = crate::storage::library::GROUPS_CHANGED.swap(false, AcqRel);
    *stale |= regrouped || failed;
    // Its lists are gone: what is shown stays until the game comes up.
    if crate::storage::library::starting() && crate::media::photo::releasing() && !*stale {
        return tick().await;
    }
    if !core::mem::take(dirty) && !failed && !regrouped {
        return tick().await;
    }
    if core::mem::take(stale) {
        crate::storage::library::refresh().await;
    }
    if failed {
        crate::storage::library::start_failed();
    }
    crate::storage::library::draw(&mut canvas(&mut display.back_buffer()));
    present(display).await;
}
