/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Acro drone flight over a choice of worlds, timed races through their
//! gates, and the fixed-path benchmark. Title menu: Fly, Race, Records,
//! Benchmark (48-second orbit), Settings; all but Settings pick a world
//! next, then a track for worlds with several. Races run lap after lap;
//! each track keeps its fastest laps and fastest three laps in a row. In flight, A resets to spawn (in a race, to
//! the start line); Back or Start returns to the menu. The city world is based on Pico3D's (MIT, see
//! LICENSE-Pico3D.txt).
mod collide;
mod depth;
mod menu;
mod movers;
pub mod options;
mod parallel;
pub mod physics;
#[cfg(test)]
mod qa;
mod race;
mod records;
pub mod renderer;
mod world;
mod worlds;
pub use parallel::{help as help_raster, set_helper_ready as set_raster_helper_ready};
mod spans;
use crate::input::{ButtonAction, Sticks};
use crate::plugin::{GameData, GamePlugin, GameRequest, SessionContext, StripBuf};
use crate::ui::MenuNav;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};
use options::DroneOptions;
use physics::Drone;
use race::Race;
use renderer::{Camera, Course, FrameStats, Scratch};
use supren_no_panic::no_panic;
use world::{Gate, Track, World};

/// Simulation and benchmark rate.
const FPS: u64 = 30;
/// Matches the display task's 48-second benchmark window.
const BENCH_FRAMES: u64 = 48 * FPS;
/// Frames simulated per tick at most; a longer stall skips time instead.
const MAX_CATCH_UP: u64 = 4;

/// What the world picker leads to.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Fly,
    Race,
    Records,
    Bench,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    /// World picker for a mode.
    Pick(Mode),
    /// Track picker for a mode, in the world at this place in the picker.
    PickTrack(Mode, usize),
    Settings,
    Fly,
    Race,
    /// Orbit benchmark; holds the frame it started.
    Bench(u64),
    /// A track's records: the world's place in the picker, the track's in
    /// the world.
    Records(usize, usize),
}

/// Worlds offered for `mode`: races and records need a track.
#[no_panic]
fn choices(mode: Mode) -> impl Iterator<Item = &'static World> + Clone {
    let racing = matches!(mode, Mode::Race | Mode::Records);
    worlds::ALL.iter().copied().filter(move |world| {
        (!racing || !world.tracks.is_empty())
            && (!world.name.starts_with("JOURNEY ") || world.name == "JOURNEY CITY")
    })
}

/// Journey is one destination; expedition courses precede local stage races.
#[no_panic]
fn tracks(
    world: &'static World,
) -> impl Iterator<Item = (&'static World, usize, &'static Track)> + Clone {
    let journey = world.name.starts_with("JOURNEY ");
    let stages = move || {
        worlds::ALL.iter().copied().filter(move |stage| {
            if journey {
                stage.name.starts_with("JOURNEY ")
            } else {
                core::ptr::eq(*stage, world)
            }
        })
    };
    // Expedition, eight-world laps, then the shorter cross-world sprints.
    [
        "GRAND JOURNEY",
        "SKY TO FIRE",
        "FIRE TO SKY",
        "RIVER RUN",
        "ASH DIVE",
        "COMMUTER CHASE",
    ]
    .into_iter()
    .flat_map(move |name| {
        stages().flat_map(move |stage| {
            stage
                .tracks
                .iter()
                .enumerate()
                .filter(move |(_, track)| track.name == name && !track.gate_worlds.is_empty())
                .map(move |(index, track)| (stage, index, track))
        })
    })
    .chain(stages().flat_map(move |stage| {
        stage
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| track.gate_worlds.is_empty())
            .map(move |(index, track)| (stage, index, track))
    }))
}

#[no_panic]
fn pick_name(world: &World) -> &'static str {
    if world.name.starts_with("JOURNEY ") {
        "JOURNEY"
    } else {
        world.name
    }
}

struct SharedScratch(UnsafeCell<Scratch>);
// SAFETY: TAKEN grants exclusive access for entire session lifetime, including
// task migration. Release follows destruction of session's mutable reference.
unsafe impl Sync for SharedScratch {}
static SCRATCH: SharedScratch = SharedScratch(UnsafeCell::new(Scratch::EMPTY));
static TAKEN: AtomicBool = AtomicBool::new(false);

pub struct DroneSim {
    scratch: Option<&'static mut Scratch>,
    start_ms: u64,
    /// Frames elapsed since session start.
    frame: u64,
    stamp: u32,
    page: Page,
    menu_nav: MenuNav,
    pick_nav: MenuNav,
    track_nav: MenuNav,
    /// The world being flown, raced or benchmarked; portals change it.
    world: &'static World,
    /// The world picked: where the flight started and the track is.
    home: &'static World,
    /// The track raced, in `home.tracks`.
    track: usize,
    race: Race,
    settings_sel: usize,
    settings_editing: bool,
    drone: Drone,
    /// Latest sticks, mapped by the global stick mode.
    sticks: Sticks,
    /// Settings copy; refreshed whenever the settings page edits them.
    options: DroneOptions,
    /// Drawn frames per second for the HUD: count and window start.
    fps: u32,
    fps_frames: u32,
    fps_window_us: u64,
}
impl Drop for DroneSim {
    #[no_panic]
    fn drop(&mut self) {
        if self.scratch.take().is_some() {
            TAKEN.store(false, Ordering::Release);
        }
    }
}
impl DroneSim {
    /// Benchmark frame counters; `None` outside the orbit benchmark so
    /// free flight and menus never pollute a run.
    #[no_panic]
    pub fn stats(&self) -> Option<FrameStats> {
        match self.page {
            Page::Bench(_) => self.scratch.as_ref().map(|scratch| scratch.stats),
            _ => None,
        }
    }

    /// Analog sticks arrive here, not through event-driven `handle_input`,
    /// so physics sees fresh values every frame.
    #[no_panic]
    pub fn set_sticks(&mut self, sticks: Sticks) {
        self.sticks = sticks;
    }

    #[no_panic]
    fn camera(&self) -> Camera {
        match self.page {
            Page::Bench(start) => {
                Camera::orbit(self.frame.saturating_sub(start) * 1000 / FPS, self.world)
            }
            _ => {
                let tuning = self.options.tuning();
                Camera {
                    position: self.drone.position,
                    basis: self.drone.camera_basis(tuning.camera_tilt),
                    focal: tuning.focal,
                }
            }
        }
    }

    /// Seconds that move the clouds; from the start of a benchmark there,
    /// so every run sees the same sky.
    #[no_panic]
    fn clock(&self) -> f32 {
        match self.page {
            Page::Bench(start) => self.frame.saturating_sub(start) as f32 / FPS as f32,
            _ => self.now(),
        }
    }

    #[no_panic]
    fn rendering_world(&self) -> bool {
        matches!(self.page, Page::Fly | Page::Race | Page::Bench(_))
    }

    /// Seconds into the session at the current frame.
    #[no_panic]
    fn now(&self) -> f32 {
        self.frame as f32 / FPS as f32
    }

    /// The track being raced.
    #[no_panic]
    fn track(&self) -> Option<&'static Track> {
        self.home.tracks.get(self.track)
    }

    /// Back to the start of the track being raced.
    #[no_panic]
    fn race_start(&self) -> Drone {
        match self.track() {
            Some(track) => Drone::race_start(self.home, track),
            None => Drone::spawn(self.home),
        }
    }

    #[no_panic]
    fn start(&mut self, mode: Mode, world: &'static World, track: usize) {
        self.world = world;
        self.home = world;
        self.track = track;
        self.page = match mode {
            Mode::Fly => {
                self.drone = Drone::spawn(world);
                Page::Fly
            }
            Mode::Race => {
                self.drone = self.race_start();
                self.race = Race::default();
                Page::Race
            }
            Mode::Bench => Page::Bench(self.frame),
            // Picked in `input_pick`; never started.
            Mode::Records => Page::Menu,
        };
    }

    /// Enters a finished lap in the track's records, saving any that place,
    /// and notes the places for the lap banner.
    #[no_panic]
    fn record(&mut self, track: &Track, lap: race::Lap, data: &mut GameData<Self>) {
        let exists = |key| {
            worlds::ALL.iter().any(|world| {
                world
                    .tracks
                    .iter()
                    .any(|track| records::key(world.name, track.name) == key)
            })
        };
        let (rank, streak_rank) =
            data.scores
                .submit(self.home.name, track.name, exists, lap.time, lap.streak);
        if rank.is_some() || streak_rank.is_some() {
            data.mark_scores_dirty();
        }
        if let Some(last) = self.race.last.as_mut() {
            last.rank = rank;
            last.streak_rank = streak_rank;
        }
    }

    #[no_panic]
    fn input_menu(&mut self, c: &crate::GameControls) -> GameRequest {
        self.menu_nav.step(c, menu::MENU_COUNT);
        if c.cancel_pressed() {
            return GameRequest::Quit;
        }
        if c.confirm_pressed() {
            let pick = |mode| Page::Pick(mode);
            match self.menu_nav.sel {
                menu::MENU_FLY => self.page = pick(Mode::Fly),
                menu::MENU_RACE => self.page = pick(Mode::Race),
                menu::MENU_RECORDS => self.page = pick(Mode::Records),
                menu::MENU_BENCH => self.page = pick(Mode::Bench),
                menu::MENU_SETTINGS => {
                    self.settings_sel = 0;
                    self.settings_editing = false;
                    self.page = Page::Settings;
                }
                _ => return GameRequest::Quit,
            }
            self.pick_nav.reset();
        }
        GameRequest::None
    }

    #[no_panic]
    fn input_pick(&mut self, c: &crate::GameControls, mode: Mode) {
        let count = choices(mode).count();
        // Worlds, then Back.
        self.pick_nav.step(c, count + 1);
        if c.cancel_pressed() {
            self.page = Page::Menu;
        } else if c.confirm_pressed() {
            let place = self.pick_nav.sel;
            match choices(mode).nth(place) {
                Some(world)
                    if matches!(mode, Mode::Race | Mode::Records) && tracks(world).count() > 1 =>
                {
                    self.track_nav.reset();
                    self.page = Page::PickTrack(mode, place);
                }
                Some(_) if mode == Mode::Records => self.page = Page::Records(place, 0),
                Some(world) => self.start(mode, world, 0),
                None => self.page = Page::Menu,
            }
        }
    }

    #[no_panic]
    fn input_pick_track(&mut self, c: &crate::GameControls, mode: Mode, place: usize) {
        let Some(world) = choices(mode).nth(place) else {
            self.page = Page::Pick(mode);
            return;
        };
        // Tracks, then Back.
        self.track_nav.step(c, tracks(world).count() + 1);
        if c.cancel_pressed() {
            self.page = Page::Pick(mode);
        } else if c.confirm_pressed() {
            let track = self.track_nav.sel;
            if tracks(world).nth(track).is_none() {
                self.page = Page::Pick(mode);
            } else if mode == Mode::Records {
                self.page = Page::Records(place, track);
            } else if let Some((home, index, _)) = tracks(world).nth(track) {
                self.start(mode, home, index);
            }
        }
    }
}
impl GamePlugin for DroneSim {
    const DISPLAY_NAME: &'static str = "Drone City";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"DRONE CITY",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    type Options = DroneOptions;
    type Scores = records::Records;
    type Save = ();

    #[no_panic]
    fn new_session(ctx: SessionContext, data: &GameData<Self>) -> Self {
        let scratch = if TAKEN
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            // SAFETY: successful acquisition is only way to obtain this reference.
            Some(unsafe { &mut *SCRATCH.0.get() })
        } else {
            None
        };
        Self {
            scratch,
            start_ms: ctx.now_ms,
            frame: 0,
            stamp: 0,
            page: Page::Menu,
            menu_nav: MenuNav::new(),
            pick_nav: MenuNav::new(),
            track_nav: MenuNav::new(),
            world: worlds::ALL[0],
            home: worlds::ALL[0],
            track: 0,
            race: Race::default(),
            settings_sel: 0,
            settings_editing: false,
            drone: Drone::spawn(worlds::ALL[0]),
            sticks: Sticks::default(),
            options: data.options.val,
            fps: 0,
            fps_frames: 0,
            fps_window_us: 0,
        }
    }
    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::GameControls,
        data: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        let request = match self.page {
            Page::Menu => self.input_menu(c),
            Page::Pick(mode) => {
                self.input_pick(c, mode);
                GameRequest::None
            }
            Page::PickTrack(mode, place) => {
                self.input_pick_track(c, mode, place);
                GameRequest::None
            }
            Page::Settings => {
                if crate::ui::controls::edit_options(
                    c,
                    &mut self.settings_sel,
                    &mut self.settings_editing,
                    options::ITEM_COUNT,
                    &mut data.options,
                    |options, row, increase| options.adjust(row, increase),
                ) {
                    self.page = Page::Menu;
                }
                // Live while editing; cancel restores, and this copy follows.
                self.options = data.options.val;
                GameRequest::None
            }
            Page::Fly | Page::Race => {
                if c.cancel_pressed() || c.pause_pressed() {
                    self.page = Page::Menu;
                } else if c.a == ButtonAction::Pressed {
                    self.world = self.home;
                    if self.page == Page::Race {
                        self.drone = self.race_start();
                        self.race.restart();
                    } else {
                        self.drone = Drone::spawn(self.home);
                    }
                }
                GameRequest::None
            }
            Page::Records(place, _) => {
                if c.cancel_pressed() || c.confirm_pressed() {
                    let several = choices(Mode::Records)
                        .nth(place)
                        .is_some_and(|world| tracks(world).count() > 1);
                    self.page = if several {
                        Page::PickTrack(Mode::Records, place)
                    } else {
                        Page::Pick(Mode::Records)
                    };
                }
                GameRequest::None
            }
            Page::Bench(_) => {
                // Abort; the display task drops the partial run.
                if c.cancel_pressed() {
                    self.page = Page::Menu;
                }
                GameRequest::None
            }
        };
        (true, request)
    }
    #[no_panic]
    fn tick(&mut self, now_ms: u64, data: &mut GameData<Self>) -> GameRequest {
        let target = frame_index(now_ms.saturating_sub(self.start_ms));
        if target <= self.frame {
            return GameRequest::None;
        }
        self.frame = self.frame.max(target.saturating_sub(MAX_CATCH_UP));
        if matches!(self.page, Page::Fly | Page::Race) {
            let tuning = self.options.tuning();
            while self.frame < target {
                let from = self.drone.position;
                let t0 = self.now();
                self.drone.frame_at(self.sticks, &tuning, self.world, t0);
                self.frame += 1;
                let to = self.drone.position;
                if self.page == Page::Race
                    && let Some(track) = self.track()
                {
                    if let Some(gate) = track.checkpoint(self.world, self.home, self.race.next) {
                        let mut oriented = Gate {
                            center: gate.center,
                            across: gate.across,
                            up: gate.up,
                            through: gate.through,
                            point: gate.point,
                        };
                        // Portal checkpoints are bidirectional; reused race frames
                        // retain their course direction.
                        if !track.gate_worlds.is_empty()
                            && self
                                .world
                                .portals
                                .iter()
                                .any(|portal| portal.opening.center == gate.center)
                            && race::crossing(gate, to, from).is_some()
                        {
                            oriented.through = oriented.through.map(|v| -v);
                        }
                        let lap = if track.sprint {
                            self.race.advance_sprint(
                                &oriented,
                                track.gates.len(),
                                from,
                                to,
                                t0,
                                self.now(),
                            )
                        } else if track.gate_worlds.is_empty() {
                            self.race.advance(track.gates, from, to, t0, self.now())
                        } else {
                            self.race.advance_gate(
                                &oriented,
                                track.gates.len(),
                                from,
                                to,
                                t0,
                                self.now(),
                            )
                        };
                        if let Some(lap) = lap {
                            self.record(track, lap, data);
                        }
                    }
                }
                if let Some(portal) = self.world.portals.iter().find(|portal| {
                    race::crossing(&portal.opening, from, to).is_some()
                        || race::crossing(&portal.opening, to, from).is_some()
                }) {
                    self.drone.carry(portal);
                    self.world = portal.to;
                }
            }
        }
        self.frame = target;
        if let Page::Bench(start) = self.page
            && self.frame - start >= BENCH_FRAMES
        {
            self.page = Page::Menu;
        }
        if self.rendering_world() {
            self.stamp = self.stamp.wrapping_add(1);
        }
        GameRequest::None
    }
    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }
    #[no_panic]
    fn visual_key(&self, _: u64) -> u64 {
        // Menu pages redraw on input; the tag catches tick-driven page changes.
        let tag = match self.page {
            Page::Menu => 1,
            Page::Settings => 2,
            Page::Fly => 3,
            Page::Bench(_) => 4,
            Page::Pick(_) => 5,
            Page::Race => 6,
            Page::Records(..) => 7,
            Page::PickTrack(..) => 8,
        };
        tag << 32 | u64::from(self.stamp)
    }
    #[no_panic]
    fn stamp(&self) -> u32 {
        self.stamp
    }
    #[no_panic]
    fn prepare_draw(&mut self) {
        if !self.rendering_world() {
            return;
        }
        let camera = self.camera();
        let now = embassy_time::Instant::now().as_micros();
        self.fps_frames += 1;
        if now.saturating_sub(self.fps_window_us) >= 1_000_000 {
            self.fps = self.fps_frames;
            self.fps_frames = 0;
            self.fps_window_us = now;
        }
        let clock = self.clock();
        let course = self
            .track()
            .filter(|track| {
                self.page == Page::Race
                    && !self.race.finished
                    && (!track.gate_worlds.is_empty() || core::ptr::eq(self.world, self.home))
            })
            .map(|track| Course {
                journey: (!track.gate_worlds.is_empty()).then_some(track),
                gates: track.gates,
                path: track.path,
                closed: track.gate_worlds.is_empty(),
                next: self.race.next,
            });
        if let Some(scratch) = self.scratch.as_mut() {
            let start = embassy_time::Instant::now().as_micros();
            scratch.prepare(camera, self.world, clock, course);
            scratch.stats.prepare_us = embassy_time::Instant::now()
                .as_micros()
                .saturating_sub(start);
        }
    }
    #[no_panic]
    fn draw<D>(&mut self, target: &mut D, _: bool, _: usize, data: &GameData<Self>) -> bool
    where
        D: embedded_graphics::draw_target::DrawTarget<
                Color = embedded_graphics::pixelcolor::Rgb565,
            > + supren_render::RawPixelBytes,
    {
        match self.page {
            Page::Menu => {
                target.clear(crate::ui::display::TOKYO_BG).ok();
                menu::render_menu(target, self.menu_nav.sel);
                true
            }
            Page::Pick(mode) => {
                target.clear(crate::ui::display::TOKYO_BG).ok();
                let names = choices(mode).map(pick_name);
                menu::render_pick(target, mode, None, names, self.pick_nav.sel);
                true
            }
            Page::PickTrack(mode, place) => {
                target.clear(crate::ui::display::TOKYO_BG).ok();
                if let Some(world) = choices(mode).nth(place) {
                    menu::render_track_pick(
                        target,
                        mode,
                        pick_name(world),
                        tracks(world),
                        self.track_nav.sel,
                    );
                }
                true
            }
            Page::Records(place, track) => {
                target.clear(crate::ui::display::TOKYO_BG).ok();
                if let Some(world) = choices(Mode::Records).nth(place)
                    && let Some((world, _, track)) = tracks(world).nth(track)
                {
                    let records = data.scores.get(world.name, track.name);
                    menu::render_records(target, world.name, track.name, &records);
                }
                true
            }
            Page::Settings => {
                target.clear(crate::ui::display::TOKYO_BG).ok();
                menu::render_settings(
                    target,
                    &data.options.val,
                    self.settings_sel,
                    self.settings_editing,
                );
                true
            }
            // World pages use `draw_raw`.
            Page::Fly | Page::Race | Page::Bench(_) => false,
        }
    }
    #[no_panic]
    fn draw_raw(&mut self, buf: StripBuf<'_>, data: &GameData<Self>) -> bool {
        if let Some(scratch) = self.scratch.as_mut() {
            let start = embassy_time::Instant::now().as_micros();
            scratch.draw_shared(buf.rows, buf.window_y0);
            let elapsed = embassy_time::Instant::now()
                .as_micros()
                .saturating_sub(start);
            scratch.stats.raster_us += elapsed;
            scratch.stats.max_strip_us = scratch.stats.max_strip_us.max(elapsed);
            let height = buf.rows.len() as i32;
            let racing = self.page == Page::Race;
            let banner = self
                .race
                .last
                .filter(|lap| racing && self.now() - lap.at < menu::BANNER_SECONDS)
                .filter(|_| {
                    buf.window_y0 < menu::BANNER_BOTTOM && buf.window_y0 + height > menu::BANNER_TOP
                });
            let flight_hud =
                self.page == Page::Fly && self.options.hud && buf.window_y0 < menu::HUD_BOTTOM;
            let race_hud = racing && buf.window_y0 < menu::RACE_HUD_BOTTOM;
            if flight_hud || race_hud || banner.is_some() {
                let mut target = supren_render::WindowedTarget::new(
                    buf.rows.as_flattened_mut().as_flattened_mut(),
                    buf.display_w as usize,
                    height as usize,
                    buf.window_y0,
                    buf.display_w,
                    buf.display_h,
                );
                if flight_hud {
                    let velocity = self.drone.velocity;
                    let speed = supren_math::sqrt(
                        velocity[0] * velocity[0]
                            + velocity[1] * velocity[1]
                            + velocity[2] * velocity[2],
                    );
                    menu::render_hud(&mut target, self.fps, self.drone.position[1], speed);
                }
                if race_hud && let Some(track) = self.track() {
                    if !self.race.finished
                        && let Some(expected) = track.gate_worlds.get(self.race.next)
                    {
                        let returning = !core::ptr::eq(self.world, *expected);
                        let destination = if returning {
                            *expected
                        } else {
                            track
                                .gate_worlds
                                .iter()
                                .skip(self.race.next + 1)
                                .chain(track.gate_worlds.iter().take(if track.sprint {
                                    0
                                } else {
                                    self.race.next
                                }))
                                .copied()
                                .find(|world| !core::ptr::eq(*world, self.world))
                                .unwrap_or(self.world)
                        };
                        let bearing = track
                            .checkpoint(self.world, self.home, self.race.next)
                            .map_or("", |gate| {
                                gate.bearing(
                                    self.drone.position,
                                    self.drone.camera_basis(self.options.tuning().camera_tilt),
                                )
                            });
                        menu::render_journey_exit(
                            &mut target,
                            destination.name,
                            returning,
                            bearing,
                        );
                    }
                    let elapsed = if self.race.finished {
                        self.race.last.map_or(0., |lap| lap.time)
                    } else {
                        self.race.elapsed(self.now())
                    };
                    let record = data.scores.get(self.home.name, track.name).laps[0];
                    menu::render_race_hud(
                        &mut target,
                        &self.race,
                        track.gates.len(),
                        elapsed,
                        record,
                        self.options.hud.then_some(self.fps),
                    );
                }
                if let Some(lap) = banner {
                    menu::render_lap_banner(&mut target, self.race.laps, &lap);
                }
            }
        } else {
            for row in buf.rows.iter_mut() {
                row.fill(0xf800u16.to_be_bytes());
            }
        }
        true
    }
}

#[no_panic]
fn frame_index(elapsed_ms: u64) -> u64 {
    elapsed_ms / 1000 * FPS + elapsed_ms % 1000 * FPS / 1000
}
