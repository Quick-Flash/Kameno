/* SPDX-License-Identifier: GPL-3.0-or-later */

//! PS1, work in progress: a `.cue` sheet in `/ROMS` is the game, and the disc
//! image it names is read from the card while it plays. The memory card is
//! `<game>.ps1.sav` beside it.

use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Timer;
use kameno_ps1::{CARD, Machine, Step, pad};
use log::{info, warn};
use platform::gfx::PsramBuf;

use crate::chime::EmulatorAudio;
use crate::storage::files::{Path, SaveName};

pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
pub static PICTURES: crate::media::pictures::Pictures =
    crate::media::pictures::Pictures::with_count(3);
/// Wakes the task that draws, on core 1.
static DRAW: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// The console's drawing, on the core the console does not run on. Spawned on
/// core 1, and boot-pinned there.
#[embassy_executor::task]
pub async fn draw() {
    loop {
        DRAW.wait().await;
        let before = platform::now_us();
        kameno_ps1::run_gpu();
        GPU_US.fetch_add(platform::now_us().wrapping_sub(before) as u32, Ordering::Relaxed);
        // A new wake can already be pending. Give the executor a turn even
        // when the GPU queue never stays empty long enough to sleep.
        embassy_futures::yield_now().await;
    }
}

/// Width and height of the newest picture, a halfword each.
static SIZE: AtomicU32 = AtomicU32::new(320 << 16 | 240);
/// The largest picture of the console.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 512;
/// The console's sound, and its frames a second.
const SOUND_RATE: u32 = 44_100;
const FPS: f32 = 59.94;
/// The card is looked at this often (frames).
const SAVE_INTERVAL: u32 = 60;

#[derive(Debug)]
pub enum StartError {
    NoMemory,
    /// The sheet names no image, or it is not on the card.
    NoImage,
    Core(kameno_ps1::StartError),
    Console(i32),
}

pub fn size() -> (u32, u32) {
    let size = SIZE.load(Ordering::Relaxed);
    (size >> 16, size & 0xffff)
}

/// What a controller holds, in the order of the touch controls, with L3 and R3
/// above them; and its sticks, a byte each, once one of them has moved.
pub static PAD: AtomicU32 = AtomicU32::new(0);
pub static STICKS: AtomicU32 = AtomicU32::new(0);

/// From the buttons in the order touch and controllers give them: the GBA's,
/// then the SNES's X and Y, the second shoulder buttons and the sticks' own.
/// They go by their place on the pad.
fn buttons(held: u16) -> u16 {
    [
        pad::CIRCLE,
        pad::CROSS,
        pad::SELECT,
        pad::START,
        pad::RIGHT,
        pad::LEFT,
        pad::UP,
        pad::DOWN,
        pad::R1,
        pad::L1,
        pad::TRIANGLE,
        pad::SQUARE,
        pad::L2,
        pad::R2,
        pad::L3,
        pad::R3,
    ]
    .iter()
    .enumerate()
    .filter(|&(bit, _)| held >> bit & 1 != 0)
    .fold(0, |all, (_, &button)| all | button)
}

/// The image a sheet names first: the data track.
fn image_of(cue: &[u8]) -> Option<Path> {
    let line = cue
        .split(|&b| b == b'\n')
        .map(<[u8]>::trim_ascii)
        .find(|line| line.starts_with(b"FILE "))?;
    let from = line.iter().position(|&b| b == b'"')? + 1;
    let name = line.get(from..)?;
    let name = name.get(..name.iter().position(|&b| b == b'"')?)?;
    Path::join(&["ROMS", core::str::from_utf8(name).ok()?])
}

static GPU_US: AtomicU32 = AtomicU32::new(0);
static PICTURE_US: AtomicU32 = AtomicU32::new(0);

fn publish(picture: &kameno_ps1::Picture) {
    let before = platform::now_us();
    let (width, height) = picture.size();
    let (width, height) = (u32::from(width).min(WIDTH), u32::from(height).min(HEIGHT));
    let Some(mut drawing) = PICTURES.take_free() else {
        return;
    };
    drawing.image.width = width;
    drawing.image.height = height;
    picture.draw(drawing.image.pixels_mut(), WIDTH as usize);
    SIZE.store(width << 16 | height, Ordering::Relaxed);
    PICTURES.publish(drawing);
    PICTURE_US.fetch_add(platform::now_us().wrapping_sub(before) as u32, Ordering::Relaxed);
}

/// Keeps the memory card on the card: written once the game has left it alone
/// for a while, without waiting.
struct Saver {
    name: SaveName,
    image: Vec<u8>,
    changed: bool,
    pending: bool,
}

impl Saver {
    fn finish_write(&mut self, written: bool) {
        self.pending = false;
        if written {
            info!("ps1: saved {}", self.name.as_str());
        } else {
            warn!("ps1: could not write {}", self.name.as_str());
            self.changed = true;
        }
    }

    async fn poll(&mut self, machine: &mut Machine) {
        if self.pending {
            let Some(written) = crate::storage::files::save_finished() else {
                return;
            };
            self.finish_write(written);
        }
        // A save takes a game many frames.
        if machine.card_written() {
            self.changed = true;
        } else if self.changed
            && let Some(card) = machine.card()
        {
            self.image.copy_from_slice(card);
            self.pending = crate::storage::files::store_save_start(&self.name, &self.image).await;
            self.changed = !self.pending;
        }
    }

    /// Writes what is left, and waits for it.
    async fn finish(&mut self, machine: &mut Machine) {
        while self.pending {
            match crate::storage::files::save_finished() {
                Some(written) => self.finish_write(written),
                None => Timer::after_millis(5).await,
            }
        }
        if (machine.card_written() || self.changed)
            && let Some(card) = machine.card()
        {
            self.image.copy_from_slice(card);
            self.changed = false;
            let written = crate::storage::files::store_save(&self.name, &self.image).await;
            self.finish_write(written);
        }
    }
}

/// Play the game of the sheet `cue`.
pub async fn run(
    cue: PsramBuf,
    output: &mut EmulatorAudio,
    show: bool,
    save: Option<SaveName>,
) -> Result<(), StartError> {
    let image = image_of(cue.as_slice()).ok_or(StartError::NoImage)?;
    let (length, _) = crate::storage::files::read_part(&image, 0, &mut [])
        .await
        .map_err(|_| StartError::NoImage)?;
    if !PICTURES.allocate(WIDTH, HEIGHT) {
        return Err(StartError::NoMemory);
    }
    // No card yet: the console formats a new one.
    let mut card = vec![0; CARD];
    let found = match &save {
        Some(name) => crate::storage::files::load_save(name, &mut card).await,
        None => false,
    };
    let mut saver = save.map(|name| Saver {
        name,
        image: vec![0; CARD],
        changed: false,
        pending: false,
    });

    kameno_ps1::set_publish(platform::code::publish);
    kameno_ps1::set_picture_publish(publish);
    PICTURE_US.store(0, Ordering::Relaxed);
    GPU_US.store(0, Ordering::Relaxed);
    kameno_ps1::set_gpu_wake(|| DRAW.signal(()));
    let start = platform::now_us();
    info!("ps1: starting, {} KiB PSRAM free", platform::heap_stats().psram_free / 1024);
    kameno_ps1::take_wait_cycles();
    let mut machine = Machine::new(u64::from(length), cue.as_slice(), if found { &card } else { &[] })
        .map_err(StartError::Core)?;
    drop(cue);
    drop(card);
    if output
        .set_rate(EmulatorAudio::locked_rate(SOUND_RATE, FPS))
        .is_err()
    {
        warn!("ps1: could not set the audio rate");
    }

    let mut sound = Vec::with_capacity(4096);
    let mut started = false;
    let mut paced: Option<platform::dma::Paced> = None;
    let mut bench_frame = 0u32;
    // Frames, the time emulating them and drawing them, and reads of the disc.
    let mut disc_us = 0;
    let mut audio_us = 0;
    let mut window = (platform::now_us(), 0u32, 0u64, 0u32);
    loop {
        if started {
            if !crate::games::game_visible() {
                paced = None;
                if let Some(saver) = &mut saver {
                    saver.finish(&mut machine).await;
                }
            }
            if !crate::games::wait_for_game(output).await {
                break;
            }
            paced.get_or_insert_with(platform::dma::Paced::new);
        }
        let held = PAD.load(Ordering::Relaxed) as u16 | crate::games::controls::held();
        let held = if option_env!("KAMENO_TEK_BENCH").is_some() {
            let press = match bench_frame {
                0..=630 if bench_frame % 90 < 6 => 8,
                631..=1560 if bench_frame % 50 < 6 => 2,
                1561.. if bench_frame % 40 < 8 => 2 | 16,
                _ => 0,
            };
            held | press
        } else {
            held
        };
        let sticks = STICKS.load(Ordering::Relaxed);
        machine.set_sticks((sticks != 0).then(|| sticks.to_le_bytes()));
        let begin = platform::now_us();
        let mut emulate = 0;
        // A frame stops for each block of the disc it waits for.
        let frame = loop {
            let before = platform::now_us();
            let step = machine.step(buttons(held));
            emulate += platform::now_us().wrapping_sub(before);
            match step {
                Step::Read { offset, into } => {
                    window.3 += 1;
                    let before = platform::now_us();
                    let read = match u32::try_from(offset) {
                        Ok(offset) => crate::storage::files::read_part(&image, offset, into)
                            .await
                            .ok(),
                        Err(_) => None,
                    };
                    disc_us += platform::now_us().wrapping_sub(before);
                    if read.is_none_or(|(_, len)| len == 0) {
                        warn!("ps1: could not read the disc at {}", offset);
                        machine.read_failed();
                    }
                }
                Step::Started => break false,
                Step::Frame => break true,
                Step::Failed(step) => return Err(StartError::Console(step)),
            }
        };
        if !frame {
            info!(
                "ps1: started in {} ms",
                platform::now_us().wrapping_sub(start) / 1000
            );
            started = true;
            RUNNING.store(true, Ordering::Release);
            if show {
                crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
            }
            continue;
        }

        let drawn = platform::now_us();
        bench_frame += 1;
        window.1 += 1;
        window.2 += emulate;

        let passed = drawn.wrapping_sub(window.0);
        if passed >= 5_000_000 {
            let frames = u64::from(window.1);
            let buckets = kameno_ps1::gpu_profile();
            info!("ps1 GPU us/frame: flat {} textured {} gouraud {} GT {} sprites {} other {}",
                buckets[0] as u64 / frames / 400, buckets[1] as u64 / frames / 400,
                buckets[2] as u64 / frames / 400, buckets[3] as u64 / frames / 400,
                buckets[4] as u64 / frames / 400, buckets[5] as u64 / frames / 400);
            let (mdec, spu, jit, dma) = kameno_ps1::take_core_cycles();
            info!(
                "ps1: {} frames a second, emulate {} us, GPU {} wait {} us, MDEC {} SPU {} JIT {} DMA {} disc {} audio {} us, picture {} us, {} disc reads, {}x{}",
                frames * 1_000_000 / passed,
                window.2 / frames,
                u64::from(GPU_US.swap(0, Ordering::Relaxed)) / frames,
                u64::from(kameno_ps1::take_wait_cycles()) / frames / 400,
                u64::from(mdec) / frames / 400,
                u64::from(spu) / frames / 400,
                u64::from(jit) / frames / 400,
                u64::from(dma) / frames / 400,
                disc_us / frames,
                audio_us / frames,
                u64::from(PICTURE_US.swap(0, Ordering::Relaxed)) / frames,
                window.3,
                size().0,
                size().1,
            );
            disc_us = 0;
            audio_us = 0;
            window = (drawn, 0, 0, 0);
        }
        if FRAMES.fetch_add(1, Ordering::Relaxed) % SAVE_INTERVAL == 0
            && let Some(saver) = &mut saver
        {
            saver.poll(&mut machine).await;
        }
        let before_audio = platform::now_us();
        sound.clear();
        machine.take_sound(&mut sound);
        // The speaker, or a timer while muted, paces the frames.
        if output
            .play_frame(&mut sound, begin, crate::chime::DISPLAY_FRAME_US)
            .await
            .is_err()
        {
            warn!("ps1: audio write failed");
        }
        audio_us += platform::now_us().wrapping_sub(before_audio);
        embassy_futures::yield_now().await;
    }
    drop(paced);
    if let Some(saver) = &mut saver {
        saver.finish(&mut machine).await;
    }
    RUNNING.store(false, Ordering::Release);
    Ok(())
}
