/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Acro drone flight over a choice of worlds, timed races through their
//! gates, and the fixed-path benchmark. Title menu: Fly, Race, Records,
//! Benchmark (48-second orbit), Settings; all but Settings pick a world
//! next, then a track for worlds with several. Races run lap after lap;
//! each track keeps its fastest laps and fastest three laps in a row. In flight, A resets to spawn (in a race, to
//! the start line); Back or Start opens a resumable pause menu. The city world is based on Pico3D's (MIT, see
//! LICENSE-Pico3D.txt).
mod collide;
mod depth;
mod menu;
mod movers;
pub mod options;
mod parallel;
pub mod physics;
mod preview;
#[cfg(test)]
mod qa;
mod race;
mod race_field;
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
    Paused(Mode),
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

/// Whether picking `world` leads on to its courses: races and records
/// always do; free flight does where the course sets where you start (the
/// race field's courses, the journey's stages).
#[no_panic]
fn picks_course(mode: Mode, world: &World) -> bool {
    matches!(mode, Mode::Race | Mode::Records) || starts_on_course(world)
}

/// Free flight here starts at the picked course's start, not the spawn.
#[no_panic]
fn starts_on_course(world: &World) -> bool {
    race_field::is_field(world) || world.name.starts_with("JOURNEY ")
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
    /// Flight time excludes menus and pause/settings time.
    flight_frame: u64,
    field_maneuver: bool,
    /// Restart the sightseeing camera when the highlighted destination changes.
    preview_start: u64,
    stamp: u32,
    page: Page,
    menu_nav: MenuNav,
    pick_nav: MenuNav,
    track_nav: MenuNav,
    pause_nav: MenuNav,
    settings_return: Page,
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
    respawn: Drone,
    respawn_world: &'static World,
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
    /// The view, and in a menu preview whether it shows the course.
    fn camera(&self) -> (Camera, bool) {
        if let Some((world, track)) = self.preview_scene() {
            return preview::camera(
                self.frame.saturating_sub(self.preview_start) * 1000 / FPS,
                world,
                track,
            );
        }
        let camera = match self.page {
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
        };
        (camera, false)
    }

    /// Seconds that move the clouds; from the start of a benchmark there,
    /// so every run sees the same sky.
    #[no_panic]
    fn clock(&self) -> f32 {
        match self.page {
            Page::Bench(start) => self.frame.saturating_sub(start) as f32 / FPS as f32,
            _ if self.preview_scene().is_some() => self.frame as f32 / FPS as f32,
            _ => self.now(),
        }
    }

    #[no_panic]
    fn rendering_world(&self) -> bool {
        matches!(
            self.page,
            Page::Menu
                | Page::Pick(_)
                | Page::PickTrack(..)
                | Page::Fly
                | Page::Race
                | Page::Bench(_)
                | Page::Paused(_)
                | Page::Settings
                | Page::Records(..)
        )
    }

    #[no_panic]
    fn preview_scene(&self) -> Option<(&'static World, Option<&'static Track>)> {
        let (world, track) = match self.page {
            Page::Menu => Some((self.home, None)),
            Page::Settings if !self.paused() => Some((self.home, None)),
            Page::Records(place, index) => {
                let world = choices(Mode::Records).nth(place).unwrap_or(self.home);
                Some(
                    tracks(world)
                        .nth(index)
                        .map_or((world, None), |(stage, _, track)| (stage, Some(track))),
                )
            }
            Page::Pick(mode) => Some((
                choices(mode).nth(self.pick_nav.sel).unwrap_or(self.home),
                None,
            )),
            Page::PickTrack(mode, place) => {
                let world = choices(mode).nth(place).unwrap_or(self.home);
                Some(
                    tracks(world)
                        .nth(self.track_nav.sel)
                        .map_or((world, None), |(stage, _, track)| (stage, Some(track))),
                )
            }
            _ => None,
        }?;
        let index = track
            .and_then(|track| world.tracks.iter().position(|t| core::ptr::eq(t, track)))
            .unwrap_or(0);
        Some((race_field::scene(world, index), track))
    }

    #[no_panic]
    fn home_scene(&self) -> &'static World {
        race_field::scene(self.home, self.track)
    }

    /// Seconds into the session at the current frame.
    #[no_panic]
    fn now(&self) -> f32 {
        self.flight_frame as f32 / FPS as f32
    }

    #[no_panic]
    fn paused(&self) -> bool {
        matches!(self.page, Page::Paused(_))
            || (self.page == Page::Settings && matches!(self.settings_return, Page::Paused(_)))
    }

    #[no_panic]
    fn racing(&self) -> bool {
        self.page == Page::Race
            || self.page == Page::Paused(Mode::Race)
            || (self.page == Page::Settings && self.settings_return == Page::Paused(Mode::Race))
    }

    #[no_panic]
    fn resume(&mut self, mode: Mode, now_ms: u64) {
        // The host may reduce ticks while frozen. Never catch up paused time.
        self.frame = self
            .frame
            .max(frame_index(now_ms.saturating_sub(self.start_ms)));
        self.page = if mode == Mode::Race {
            Page::Race
        } else {
            Page::Fly
        };
    }

    #[no_panic]
    fn input_pause(&mut self, c: &crate::GameControls, mode: Mode) {
        self.pause_nav.step(c, menu::PAUSE_COUNT);
        if c.cancel_pressed() || c.pause_pressed() {
            self.resume(mode, c.now_ms);
        } else if c.confirm_pressed() {
            match self.pause_nav.sel {
                menu::PAUSE_RESUME => self.resume(mode, c.now_ms),
                menu::PAUSE_RESPAWN => {
                    self.field_maneuver = false;
                    self.world = self.respawn_world;
                    self.drone = self.respawn;
                    self.resume(mode, c.now_ms);
                }
                menu::PAUSE_RESTART => {
                    let best = (self.race.best, self.race.best_streak);
                    self.start(mode, self.home, self.track);
                    self.race.best = best.0;
                    self.race.best_streak = best.1;
                    self.resume(mode, c.now_ms);
                }
                menu::PAUSE_SETTINGS => {
                    self.settings_sel = 0;
                    self.settings_editing = false;
                    self.settings_return = self.page;
                    self.page = Page::Settings;
                }
                _ => self.page = Page::Menu,
            }
        }
    }

    #[no_panic]
    fn remember_respawn(&mut self) {
        self.respawn = self.drone;
        self.respawn.velocity = [0.0; 3];
        self.respawn.angular_rates = [0.0; 3];
        self.respawn_world = self.world;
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
            Some(track) => {
                Drone::race_start(self.home, track, self.options.tuning().collision_radius)
            }
            None => Drone::spawn(self.home, self.options.tuning().collision_radius),
        }
    }

    #[no_panic]
    fn start(&mut self, mode: Mode, world: &'static World, track: usize) {
        self.flight_frame = 0;
        self.field_maneuver = false;
        self.world = race_field::scene(world, track);
        self.home = world;
        self.track = track;
        self.page = match mode {
            Mode::Fly => {
                self.drone = if starts_on_course(world) {
                    self.race_start()
                } else {
                    Drone::spawn(world, self.options.tuning().collision_radius)
                };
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
        self.remember_respawn();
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
                    self.settings_return = Page::Menu;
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
                Some(world) if picks_course(mode, world) && tracks(world).count() > 1 => {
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
            flight_frame: 0,
            field_maneuver: false,
            preview_start: 0,
            stamp: 0,
            page: Page::Menu,
            menu_nav: MenuNav::new(),
            pick_nav: MenuNav::new(),
            track_nav: MenuNav::new(),
            pause_nav: MenuNav::new(),
            settings_return: Page::Menu,
            world: worlds::ALL[0],
            home: worlds::ALL[0],
            track: 0,
            race: Race::default(),
            settings_sel: 0,
            settings_editing: false,
            drone: Drone::spawn(worlds::ALL[0], data.options.val.tuning().collision_radius),
            respawn: Drone::spawn(worlds::ALL[0], data.options.val.tuning().collision_radius),
            respawn_world: worlds::ALL[0],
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
        let before = (
            self.page,
            self.pick_nav.sel,
            self.track_nav.sel,
            self.pause_nav.sel,
        );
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
                let count = data.options.val.item_count();
                if crate::ui::controls::edit_options(
                    c,
                    &mut self.settings_sel,
                    &mut self.settings_editing,
                    count,
                    &mut data.options,
                    |options, row, increase| options.adjust(options.item(row), increase),
                ) {
                    self.page = self.settings_return;
                }
                // Live while editing; cancel restores, and this copy follows.
                self.options = data.options.val;
                GameRequest::None
            }
            Page::Fly | Page::Race => {
                if c.cancel_pressed() || c.pause_pressed() {
                    self.page = Page::Paused(if self.page == Page::Race {
                        Mode::Race
                    } else {
                        Mode::Fly
                    });
                    self.pause_nav.reset();
                } else if c.a == ButtonAction::Pressed {
                    self.field_maneuver = false;
                    self.world = self.home_scene();
                    if self.page == Page::Race {
                        self.drone = self.race_start();
                        self.race.restart();
                    } else {
                        self.drone = if starts_on_course(self.home) {
                            self.race_start()
                        } else {
                            Drone::spawn(self.home, self.options.tuning().collision_radius)
                        };
                    }
                    self.remember_respawn();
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
            Page::Paused(mode) => {
                self.input_pause(c, mode);
                GameRequest::None
            }
        };
        if before
            != (
                self.page,
                self.pick_nav.sel,
                self.track_nav.sel,
                self.pause_nav.sel,
            )
        {
            self.preview_start = self.frame;
            self.stamp = self.stamp.wrapping_add(1);
        }
        (true, request)
    }
    #[no_panic]
    fn tick(&mut self, now_ms: u64, data: &mut GameData<Self>) -> GameRequest {
        let target = frame_index(now_ms.saturating_sub(self.start_ms));
        if target <= self.frame {
            return GameRequest::None;
        }
        let preview_tick = target / 2 != self.frame / 2;
        let from_frame = self.frame;
        self.frame = self.frame.max(target.saturating_sub(MAX_CATCH_UP));
        if matches!(self.page, Page::Fly | Page::Race) {
            // Preserve elapsed active time across a slow frame while limiting
            // the number of physics steps, as before pause support.
            self.flight_frame += self.frame - from_frame;
            let tuning = self.options.tuning();
            while self.frame < target {
                let checkpoint = (self.race.next, self.race.laps, self.race.finished);
                let from = self.drone.position;
                let t0 = self.now();
                self.drone.frame_at(self.sticks, &tuning, self.world, t0);
                self.frame += 1;
                self.flight_frame += 1;
                let to = self.drone.position;
                if self.page == Page::Race
                    && let Some(track) = self.track()
                {
                    let allowed = !race_field::is_field(self.home)
                        || race_field::allow_checkpoint(
                            self.track,
                            self.race.next,
                            from,
                            to,
                            &mut self.field_maneuver,
                        );
                    if let Some(gate) = track
                        .checkpoint(self.world, self.home_scene(), self.race.next)
                        .filter(|_| allowed)
                    {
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
                            && race::crossing_with_radius(gate, to, from, tuning.collision_radius)
                                .is_some()
                        {
                            oriented.through = oriented.through.map(|v| -v);
                        }
                        let lap = self.race.advance_with_radius(
                            &oriented,
                            track.gates.len(),
                            [from, to],
                            [t0, self.now()],
                            track.sprint,
                            tuning.collision_radius,
                        );
                        if let Some(lap) = lap {
                            self.record(track, lap, data);
                        }
                    }
                }
                if let Some(portal) = self.world.portals.iter().find(|portal| {
                    race::crossing_with_radius(&portal.opening, from, to, tuning.collision_radius)
                        .is_some()
                        || race::crossing_with_radius(
                            &portal.opening,
                            to,
                            from,
                            tuning.collision_radius,
                        )
                        .is_some()
                }) {
                    self.drone.carry(portal);
                    self.world = portal.to;
                    if self.page == Page::Fly {
                        self.remember_respawn();
                    }
                }
                if self.page == Page::Race
                    && checkpoint != (self.race.next, self.race.laps, self.race.finished)
                {
                    self.field_maneuver = false;
                    self.remember_respawn();
                }
            }
        }
        self.frame = target;
        if let Page::Bench(start) = self.page
            && self.frame - start >= BENCH_FRAMES
        {
            self.page = Page::Menu;
        }
        // Flight redraws every frame, menu previews at half rate; settings
        // and records hold still, redrawn only as they change.
        let animated = match self.page {
            Page::Fly | Page::Race | Page::Bench(_) => true,
            Page::Menu | Page::Pick(_) | Page::PickTrack(..) => preview_tick,
            _ => false,
        };
        if animated {
            self.stamp = self.stamp.wrapping_add(1);
        }
        GameRequest::None
    }
    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.paused()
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
            Page::Paused(_) => 9,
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
        let (camera, shows_course) = self.camera();
        let now = embassy_time::Instant::now().as_micros();
        self.fps_frames += 1;
        if now.saturating_sub(self.fps_window_us) >= 1_000_000 {
            self.fps = self.fps_frames;
            self.fps_frames = 0;
            self.fps_window_us = now;
        }
        let clock = self.clock();
        let preview_scene = self.preview_scene();
        let world = preview_scene.map_or(self.world, |(world, _)| world);
        let preview_track = preview_scene.and_then(|(_, track)| track);
        // A preview looking around from the course start would sit in its
        // own line.
        let course = preview_track
            .filter(|_| shows_course)
            .or_else(|| {
                self.track().filter(|track| {
                    self.racing()
                        && !self.race.finished
                        && (!track.gate_worlds.is_empty()
                            || core::ptr::eq(self.world, self.home_scene()))
                })
            })
            .map(|track| Course {
                journey: (!track.gate_worlds.is_empty()).then_some(track),
                gates: track.gates,
                path: track.path,
                closed: track.gate_worlds.is_empty(),
                next: if preview_scene.is_some() {
                    0
                } else {
                    self.race.next
                },
            });
        if let Some(scratch) = self.scratch.as_mut() {
            let start = embassy_time::Instant::now().as_micros();
            scratch.preview = preview_scene.is_some();
            scratch.prepare(camera, world, clock, course);
            scratch.stats.prepare_us = embassy_time::Instant::now()
                .as_micros()
                .saturating_sub(start);
        }
    }
    #[no_panic]
    fn draw<D>(&mut self, target: &mut D, _: bool, _: usize, data: &GameData<Self>) -> bool
    where
        D: embedded_graphics::draw_target::DrawTarget<Color = supren_render::Rgb444>
            + supren_render::RawPixelBytes,
    {
        let _ = (target, data);
        false
    }
    #[no_panic]
    fn draw_raw(&mut self, buf: StripBuf<'_>, data: &GameData<Self>) -> bool {
        if let Some(scratch) = self.scratch.as_mut() {
            let start = embassy_time::Instant::now().as_micros();
            // Host sessions run concurrently with the explicit dual-core test.
            // Like prepare(), leave shared job slot to that test alone.
            #[cfg(not(test))]
            scratch.draw_shared(buf.rows, buf.window_y0);
            #[cfg(test)]
            scratch.draw(buf.rows, buf.window_y0);
            menu::shade_strip(buf.rows, buf.window_y0, self.page);
            let elapsed = embassy_time::Instant::now()
                .as_micros()
                .saturating_sub(start);
            scratch.stats.raster_us += elapsed;
            scratch.stats.max_strip_us = scratch.stats.max_strip_us.max(elapsed);
            let height = buf.rows.len() as i32;
            let racing = self.page == Page::Race || self.page == Page::Paused(Mode::Race);
            let banner = self
                .race
                .last
                .filter(|lap| self.page == Page::Race && self.now() - lap.at < menu::BANNER_SECONDS)
                .filter(|_| {
                    buf.window_y0 < menu::BANNER_BOTTOM && buf.window_y0 + height > menu::BANNER_TOP
                });
            let flight_hud =
                self.page == Page::Fly && self.options.hud && buf.window_y0 < menu::HUD_BOTTOM;
            let race_hud = racing && buf.window_y0 < menu::RACE_HUD_BOTTOM;
            if flight_hud
                || race_hud
                || banner.is_some()
                || self.preview_scene().is_some()
                || self.paused()
            {
                let mut target = supren_render::WindowedTarget::new(
                    buf.rows.as_flattened_mut().as_flattened_mut(),
                    buf.display_w as usize,
                    height as usize,
                    buf.window_y0,
                    buf.display_w,
                    buf.display_h,
                );
                match self.page {
                    Page::Menu => {
                        menu::render_menu(&mut target, self.menu_nav.sel, self.home.name);
                    }
                    Page::Pick(mode) => {
                        menu::render_pick(
                            &mut target,
                            mode,
                            None,
                            choices(mode).map(pick_name),
                            self.pick_nav.sel,
                        );
                    }
                    Page::PickTrack(mode, place) => {
                        if let Some(world) = choices(mode).nth(place) {
                            let best = tracks(world)
                                .nth(self.track_nav.sel)
                                .map_or(0, |(stage, _, track)| {
                                    data.scores.get(stage.name, track.name).laps[0]
                                });
                            menu::render_track_pick(
                                &mut target,
                                mode,
                                pick_name(world),
                                tracks(world),
                                self.track_nav.sel,
                                best,
                            );
                        }
                    }
                    Page::Paused(_) => menu::render_pause(&mut target, self.pause_nav.sel),
                    Page::Settings => menu::render_settings(
                        &mut target,
                        &data.options.val,
                        self.settings_sel,
                        self.settings_editing,
                    ),
                    Page::Records(place, index) => {
                        if let Some(world) = choices(Mode::Records).nth(place)
                            && let Some((stage, _, track)) = tracks(world).nth(index)
                        {
                            let records = data.scores.get(stage.name, track.name);
                            menu::render_records(&mut target, stage.name, track.name, &records);
                        }
                    }
                    _ => {}
                }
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
                            .checkpoint(self.world, self.home_scene(), self.race.next)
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
                supren_render::raw_pixels::fill_row(
                    row,
                    0,
                    supren_render::STRIP_WIDTH,
                    0x0f00u16.to_be_bytes(),
                );
            }
        }
        true
    }
}

#[no_panic]
fn frame_index(elapsed_ms: u64) -> u64 {
    elapsed_ms / 1000 * FPS + elapsed_ms % 1000 * FPS / 1000
}
