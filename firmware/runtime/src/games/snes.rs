/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Super Nintendo games, with the `kameno-snes` core.
//!
//! The emulator task runs the console and plays its sound, which paces the game. What the console did to
//! the picture chips goes to the [`painter`] task, on the other core, which draws the pictures and does most
//! of the work for the sound. The game never waits for a picture: when the painter is behind, it leaves
//! some out.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

use embassy_futures::yield_now;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Timer;
use kameno_snes::cartridge::{ChipKind, Error, Video};
use kameno_snes::input::button;
use kameno_snes::{Console, Log, Painter, Picture, Screens, Showing, Shown, SoundSide};
use log::{info, warn};
use platform::gfx::PsramBuf;
use platform::offload;
use platform::pie::Pixels;

use crate::chime::EmulatorAudio;
use crate::storage::files::SaveName;
use crate::session::FastPainter;

pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
/// What the controllers of both players hold, one bit per control (`hid_gamepad::map`).
pub static BUTTONS: [AtomicU16; 2] = [const { AtomicU16::new(0) }; 2];

/// The pictures are drawn twice as large as the console's, in both directions.
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 448;
pub static PICTURES: crate::media::pictures::Pictures = crate::media::pictures::Pictures::with_count(4);

/// Lines of the console that are shown: PAL games can have 239, and then the middle ones are.
const LINES: usize = HEIGHT as usize / 2;
/// Enlarged, more do not fit into the buffer for the DMA.
const LINES_PER_COPY: usize = 4;
/// How many times eight pixels a line of the console has.
const LINE: usize = WIDTH as usize / 2 / 8;
/// Frames on their way to the painter and back. While one is drawn, two can wait and one is made.
const LOGS: usize = 4;
/// The save is looked at this often (frames), and written once it is the same twice.
const SAVE_INTERVAL: u32 = 60;
/// The painter waits for the next frame without working for the sound after this long.
const IDLE_US: u64 = 30_000;

/// The games' controls (`hid_gamepad::map`) as the console's buttons.
const BUTTON_MAP: [u16; 12] = [
    button::A,
    button::B,
    button::SELECT,
    button::START,
    button::RIGHT,
    button::LEFT,
    button::UP,
    button::DOWN,
    button::R,
    button::L,
    button::X,
    button::Y,
];

/// Puts the rows of a picture into one for the display as they are drawn, while most of it is still in the
/// cache and the DMA can work beside the painter. It is only for pictures of 256 by 224 pixels.
struct Enlarger<'a> {
    screens: &'a mut Shows,
    showing: Showing,
    /// It is made of `out` for the first rows.
    doubler: Option<platform::dma::Doubler<'a>>,
    out: Option<&'a mut [u16]>,
}

/// What each of [`PICTURES`] has.
type Shows = Screens<{ crate::media::pictures::MAX_PICTURES }>;

impl<'a> Enlarger<'a> {
    fn new(screens: &'a mut Shows, drawing: &'a mut crate::media::pictures::Drawing) -> Self {
        let showing = screens.begin(drawing.index());
        Self { screens, showing, doubler: None, out: Some(drawing.image.pixels_mut()) }
    }

    /// Enlarges the rows that were finished since the last time.
    fn work(&mut self, painter: &mut Painter) {
        let Self { screens, showing, doubler, out } = self;
        screens.work(showing, painter, |rows| {
            let doubler = doubler.get_or_insert_with(|| platform::dma::Doubler::new(out.take().unwrap_or_default()));
            match rows {
                Some(rows) => doubler.push(rows, LINE * 8, rows.len() * 8 / LINES_PER_COPY),
                None => doubler.skip(LINE * 8 * 4 * LINES_PER_COPY),
            }
        });
    }

    /// Enlarges the last rows.
    fn finish(mut self, painter: &mut Painter) -> Shown {
        self.work(painter);
        let Self { screens, showing, doubler, .. } = self;
        let screen = showing.screen();
        let is_written = doubler.is_none_or(platform::dma::Doubler::finish);
        let shown = screens.end(showing, painter);
        if !is_written {
            screens.forget(screen);
        }
        shown
    }
}

enum Job {
    Start(FastPainter, SoundSide),
    Draw(Box<Log>),
    Stop,
}

/// The game is slower than real time. Then the painter's core does all of the sound.
static BEHIND: AtomicBool = AtomicBool::new(false);
/// How many parts of a frame's sound the painter's core does while it draws. The console's core does the rest,
/// as drawing mostly takes longer.
static HELP: AtomicU32 = AtomicU32::new(0);
/// How the cores share the sound. Only one can be at it, so the painter's core has to help while the console's
/// still runs the game, and how long that takes is a guess from the frames before.
#[derive(Default)]
struct Share {
    /// What the game takes: more at once when a frame takes longer, and less only slowly.
    game_us: u32,
    /// What all sound of a frame takes.
    sound_us: u32,
    /// What the painter's core was asked to do in the last frame.
    helped: u32,
}

impl Share {
    /// What the game and the sound can have of a frame. The rest is for the screen and the network.
    const MOST_US: u32 = 15_600;

    /// The parts that the console's core has no time for, after a frame in which it had `game_us` and `sound_us`.
    fn painter_parts(&mut self, game_us: u32, sound_us: u32) -> u32 {
        const PARTS: u32 = SoundSide::PARTS;
        self.game_us = game_us.max(self.game_us - self.game_us / 8 + game_us / 8);
        // With few parts of its own, this core learns nothing about them.
        let own = PARTS.saturating_sub(self.helped);
        if own > PARTS / 4 {
            self.sound_us = (self.sound_us * 7 + sound_us * PARTS / own) / 8;
        }
        let fit = Self::MOST_US.saturating_sub(self.game_us) * PARTS / self.sound_us.max(1);
        self.helped = PARTS.saturating_sub(fit);
        self.helped
    }
}

static JOBS: Channel<CriticalSectionRawMutex, Job, LOGS> = Channel::new();
static DONE: Channel<CriticalSectionRawMutex, Option<Box<Log>>, LOGS> = Channel::new();

#[derive(Debug)]
pub enum StartError {
    NoMemory,
    BadRom(Error),
}

pub fn spawn_painter(spawner: embassy_executor::Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "snes_painter", painter().unwrap());
}

fn buttons(held: u16) -> u16 {
    BUTTON_MAP.iter().enumerate().fold(0, |bits, (at, &button)| if held >> at & 1 != 0 { bits | button } else { bits })
}

#[embassy_executor::task]
async fn painter() {
    // SAFETY: the task owns what it works on, and holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut running: Option<(FastPainter, SoundSide)> = None;
    let mut screens = Box::new(Shows::new());
    // Of the last frame, of all games.
    let mut number = 0u32;
    let mut last = platform::now_us();
    let mut stats = (0u32, 0u32, 0u64);
    loop {
        let job = match (JOBS.try_receive(), &running) {
            (Ok(job), _) => job,
            (Err(_), Some((_, sound))) if platform::now_us().wrapping_sub(last) < IDLE_US => {
                sound.work();
                yield_now().await;
                continue;
            }
            _ => JOBS.receive().await,
        };
        match job {
            Job::Start(painter, sound) => {
                // The code that this core runs was just loaded.
                // SAFETY: an instruction barrier with no other effect.
                unsafe { core::arch::asm!("fence.i") };
                running = Some((painter, sound));
                *screens = Shows::new();
            }
            Job::Stop => {
                running = None;
                DONE.send(None).await;
            }
            Job::Draw(log) => {
                number = number.wrapping_add(1);
                let start = platform::now_us();
                if let Some((painter, sound)) = &mut running {
                    // A frame that took long can be made up for by the next ones, up to one that waits. With
                    // two, the game would soon have to wait, so this one is not shown.
                    let mut drawing = if JOBS.len() < 2 { PICTURES.take_free() } else { None };
                    let drawn = drawing.is_some();
                    let mut enlarger = drawing.as_mut().map(|drawing| Enlarger::new(&mut screens, drawing));
                    // It is late already, so half of the lines that changed have to do.
                    painter.halve(!JOBS.is_empty());
                    let mut help = HELP.load(Ordering::Relaxed);
                    painter.follow(&log, drawn, |painter| {
                        if let Some(enlarger) = &mut enlarger {
                            enlarger.work(painter);
                        }
                        if help != 0 {
                            help -= u32::from(sound.work());
                        }
                    });
                    let mut shown = enlarger.map_or(Shown::Not, |enlarger| enlarger.finish(painter));
                    match drawing {
                        Some(mut drawing) => {
                            if shown == Shown::Not && painter.is_whole() {
                                shown = show_other(&mut screens, painter, &mut drawing);
                            }
                            if shown == Shown::New {
                                PICTURES.publish_frame(drawing, number);
                            } else {
                                // It is shown already, or rows are missing: the first picture of another size.
                                PICTURES.give_back(drawing);
                            }
                        }
                        None => stats.1 += 1,
                    }
                }
                last = platform::now_us();
                stats.0 += 1;
                stats.2 += last.wrapping_sub(start);
                DONE.send(Some(log)).await;
                if stats.0 == 300 {
                    info!("snes painter: {} us a frame, {} of 300 not drawn", stats.2 / 300, stats.1);
                    stats = (0, 0, 0);
                }
                yield_now().await;
            }
        }
    }
}

/// Shows a finished picture that is not one of 256 by 224 pixels.
fn show_other(screens: &mut Shows, painter: &Painter, drawing: &mut crate::media::pictures::Drawing) -> Shown {
    let (picture, screen) = (painter.picture(), drawing.index());
    let wide = WIDTH as usize;
    if picture.width != wide || picture.height != LINES || picture.interlaced {
        enlarge(&picture, drawing.image.pixels_mut());
        screens.show_other(screen);
        return Shown::New;
    }
    let (mut out, mut doubler) = (Some(drawing.image.pixels_mut()), None);
    let shown = screens.whole(screen, painter, |rows| {
        let doubler = doubler.get_or_insert_with(|| platform::dma::Doubler::new(out.take().unwrap_or_default()));
        match rows.and_then(|rows| picture.pixels.get(rows.start * picture.stride..rows.end * picture.stride)) {
            Some(rows) => doubler.push_wide(rows, wide),
            None => doubler.skip(wide * 2 * LINES_PER_COPY),
        }
    });
    if !doubler.is_none_or(platform::dma::Doubler::finish) {
        screens.forget(screen);
    }
    shown
}

/// Puts a picture into one of [`WIDTH`] by [`HEIGHT`] for the display.
fn enlarge(picture: &Picture<'_>, out: &mut [u16]) {
    let lines = if picture.interlaced { picture.height / 2 } else { picture.height };
    let first = lines.saturating_sub(LINES) / 2;
    if picture.width == WIDTH as usize / 2 && !picture.interlaced {
        let mut doubler = platform::dma::Doubler::new(out);
        let mut rows = [Pixels([0; 8]); LINE * LINES_PER_COPY];
        for at in (first..first + LINES).step_by(LINES_PER_COPY) {
            for (row, line) in rows.chunks_exact_mut(LINE).zip(at..) {
                let from = picture.pixels.get(line * picture.stride..).unwrap_or(&[]);
                platform::pie::flat_slice_mut(row).iter_mut().zip(from).for_each(|(to, from)| *to = *from);
            }
            doubler.push(&rows, LINE * 8, LINE * 8);
        }
        return;
    }
    let step = WIDTH as usize / picture.width.max(1);
    // Made in internal RAM, as rows without interlace are written twice.
    let mut wide = [0; WIDTH as usize];
    for (at, rows) in out.chunks_exact_mut(WIDTH as usize * 2).enumerate() {
        for (half, row) in rows.chunks_exact_mut(WIDTH as usize).enumerate() {
            if half == 0 || picture.interlaced {
                let line = if picture.interlaced { first * 2 + at * 2 + half } else { first + at };
                let from = picture.pixels.get(line * picture.stride..).unwrap_or(&[]);
                for (to, &colour) in wide.chunks_exact_mut(step).zip(from) {
                    to.fill(colour << 11 | (colour & 0x3E0) << 1 | (colour >> 4) & 0x20 | colour >> 10);
                }
            }
            row.copy_from_slice(&wide);
        }
    }
}

// Never inlined: their stack frames of up to 77 KB would become part of the emulator task's, and that has
// 31 KB. They run on the deep-stack lane.
#[inline(never)]
fn turn_on(rom: PsramBuf) -> Result<Box<Console>, Error> {
    #[allow(unused_mut)]
    let mut console = Console::load(rom.as_slice()).map(Box::new)?;
    #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
    console.translate(|size| Some(Box::new(crate::games::jit_code::PsramCode::new(size, 2 << 20)?)));
    Ok(console)
}

#[inline(never)]
fn new_painter(video: Video) -> Box<Painter> {
    let mut painter = Box::new(Painter::new(video));
    painter.leave_rows_out();
    painter
}

/// What the cartridge's battery keeps, and its file.
struct Saver {
    name: SaveName,
    /// The memory as it was when last looked at.
    image: Vec<u8>,
    /// It is not written as it is now.
    changed: bool,
    pending: bool,
}

impl Saver {
    async fn load(console: &mut Console, name: SaveName) -> Option<Self> {
        let mut image = console.cartridge().battery()?.to_vec();
        if crate::storage::files::load_save(&name, &mut image).await && console.load_battery(&image) {
            info!("snes: loaded {}", name.as_str());
        } else {
            image.copy_from_slice(console.cartridge().battery()?);
        }
        Some(Self { name, image, changed: false, pending: false })
    }

    /// Takes the memory as it is now. False if it was so already.
    fn look(&mut self, console: &Console) -> bool {
        let Some(now) = console.cartridge().battery().filter(|&now| now != self.image) else { return false };
        self.image.copy_from_slice(now);
        self.changed = true;
        true
    }

    fn finish_write(&mut self, written: bool) {
        self.pending = false;
        if written {
            info!("snes: saved {}", self.name.as_str());
        } else {
            warn!("snes: could not write {}", self.name.as_str());
            self.changed = true;
        }
    }

    /// Writes what the game has saved, without waiting for the card.
    async fn poll(&mut self, console: &Console) {
        if self.pending {
            // The card still reads the image.
            let Some(written) = crate::storage::files::save_finished() else { return };
            self.finish_write(written);
        }
        // Games write a save in many frames.
        if !self.look(console) && self.changed {
            self.pending = crate::storage::files::store_save_start(&self.name, &self.image).await;
            self.changed = !self.pending;
        }
    }

    /// Writes what is left, and waits for it.
    async fn finish(&mut self, console: &Console) {
        while self.pending {
            match crate::storage::files::save_finished() {
                Some(written) => self.finish_write(written),
                None => Timer::after_millis(5).await,
            }
        }
        self.look(console);
        if self.changed {
            self.changed = false;
            let written = crate::storage::files::store_save(&self.name, &self.image).await;
            self.finish_write(written);
        }
    }
}

/// Run a game until another one is asked for.
pub async fn run(rom: PsramBuf, output: &mut EmulatorAudio, show: bool, save: Option<SaveName>) -> Result<(), StartError> {
    let mut console = offload::run_on(&offload::DEEP, move || turn_on(rom)).await.map_err(StartError::BadRom)?;
    if !PICTURES.allocate(WIDTH, HEIGHT) {
        return Err(StartError::NoMemory);
    }
    let rate = match console.video() {
        Video::Ntsc => EmulatorAudio::locked_rate(SoundSide::RATE, 60.0988),
        Video::Pal => SoundSide::RATE,
    };
    if output.set_rate(rate).is_err() {
        warn!("snes: could not set the audio rate");
    }
    let mut saver = match save {
        Some(name) => Saver::load(&mut console, name).await,
        None => None,
    };
    info!("snes: running {}, {} KiB of PSRAM free", console.cartridge().title(), platform::heap_stats().psram_free / 1024);
    let video = console.video();
    let move_vram = console.cartridge().chip() != Some(ChipKind::Sa1);
    let painter = offload::run_on(&offload::DEEP, move || new_painter(video)).await;
    // SAFETY: this is the emulator task, which waits below until the painter is gone.
    let painter = unsafe { FastPainter::new(painter, move_vram) };
    let sound = console.sound_side();
    JOBS.send(Job::Start(painter, sound.clone())).await;
    let mut logs: Vec<Box<Log>> = (0..LOGS).map(|_| Box::new(Log::new())).collect();
    let mut samples: Vec<i16> = Vec::with_capacity(4096);
    BEHIND.store(false, Ordering::Relaxed);
    HELP.store(0, Ordering::Relaxed);
    RUNNING.store(true, Ordering::Release);
    if show {
        crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
    }

    let mut share = Share::default();
    let mut stats = (0u32, 0u64, 0u32, 0u32);
    loop {
        if !crate::games::game_visible()
            && let Some(saver) = &mut saver
        {
            saver.finish(&console).await;
        }
        if !crate::games::wait_for_game(output).await {
            break;
        }
        let mut log = loop {
            match logs.pop().or_else(|| DONE.try_receive().ok().flatten()) {
                Some(log) => break log,
                // All frames before are still with the painter: help it.
                None => {
                    sound.work();
                    yield_now().await;
                }
            }
        };
        let [first, second] = BUTTONS.each_ref().map(|held| held.load(Ordering::Relaxed));
        let held = [buttons(first | crate::games::controls::held()), buttons(second)];
        let start = platform::now_us();
        console.run_frame(held, &mut log);
        let took = platform::now_us().wrapping_sub(start) as u32;
        // There is room for all frames.
        JOBS.send(Job::Draw(log)).await;
        let t = platform::now_us();
        // A slow game leaves the sound to the painter's core.
        let behind = BEHIND.load(Ordering::Relaxed);
        while (!behind || sound.is_late()) && sound.work() {}
        if !behind {
            sound.finish();
        }
        let sound_us = platform::now_us().wrapping_sub(t) as u32;
        samples.clear();
        sound.take(|made| samples.extend_from_slice(made));
        if !(behind && samples.is_empty()) && output.play_frame(&mut samples, start, crate::chime::DISPLAY_FRAME_US).await.is_err() {
            warn!("snes: audio write failed");
        }
        let is_behind = output.is_behind();
        BEHIND.store(is_behind, Ordering::Relaxed);
        HELP.store(if is_behind { SoundSide::PARTS } else { share.painter_parts(took, sound_us) }, Ordering::Relaxed);
        let count = FRAMES.fetch_add(1, Ordering::Relaxed);
        if count % SAVE_INTERVAL == 0
            && let Some(saver) = &mut saver
        {
            saver.poll(&console).await;
        }
        stats = (stats.0 + 1, stats.1 + u64::from(took), stats.2.max(took), stats.3 + u32::from(took > 16_667));
        if stats.0 == 300 {
            use crate::chime::{UNDERRUN_US, UNDERRUNS};
            info!(
                "snes: {} us a frame, worst {} us, {} of 300 too long; sound: {} gaps, {} ms",
                stats.1 / 300,
                stats.2,
                stats.3,
                UNDERRUNS.swap(0, Ordering::Relaxed),
                UNDERRUN_US.swap(0, Ordering::Relaxed) / 1000,
            );
            stats = (0, 0, 0, 0);
        }
        // A game that is too slow never waits for the sound: let the core's other tasks run.
        yield_now().await;
    }
    JOBS.send(Job::Stop).await;
    // The frames that were still drawn come first.
    while DONE.receive().await.is_some() {}
    if let Some(saver) = &mut saver {
        saver.finish(&console).await;
    }
    RUNNING.store(false, Ordering::Release);
    Ok(())
}
