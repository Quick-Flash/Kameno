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
    crate::media::pictures::Pictures::with_count(4);
/// Wakes the task that draws, on core 1.
static DRAW: Signal<CriticalSectionRawMutex, ()> = Signal::new();
/// Wakes the display task immediately when a new PS1 picture is published.
static PUBLISHED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub async fn wait_published() {
    PUBLISHED_SIGNAL.wait().await;
}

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
/// From the start of a frame: until then, time that the game leaves goes to `Machine::prepare`.
const PREPARE_US: u64 = 12_000;
/// And so much if there is none left.
const PREPARE_LEAST_US: u32 = 2_000;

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
static PUBLISHED: AtomicU32 = AtomicU32::new(0);
pub(crate) static PRESENTED: AtomicU32 = AtomicU32::new(0);

fn publish(picture: &kameno_ps1::Picture) {
    let before = platform::now_us();
    let (width, height) = picture.size();
    let (width, height) = (u32::from(width).min(WIDTH), u32::from(height).min(HEIGHT));
    let Some(mut drawing) = PICTURES.take_free() else {
        return;
    };
    let pic_w = width.next_multiple_of(8).min(WIDTH);
    drawing.image.width = width;
    drawing.image.height = height;
    drawing.image.pic_w = pic_w;
    picture.draw(drawing.image.pixels_mut(), pic_w as usize);
    SIZE.store(width << 16 | height, Ordering::Relaxed);
    PICTURES.publish_frame(drawing, picture.frame());
    PUBLISHED.fetch_add(1, Ordering::Relaxed);
    PUBLISHED_SIGNAL.signal(());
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
        // A save takes a game many frames. Skip writing when the card bytes
        // match what is already on SD (games often re-probe or re-write
        // unchanged header sectors at boot).
        if machine.card_written() {
            self.changed = true;
        } else if self.changed
            && let Some(card) = machine.card()
        {
            if card == self.image.as_slice() {
                self.changed = false;
            } else {
                self.image.copy_from_slice(card);
                self.pending = crate::storage::files::store_save_start(&self.name, &self.image).await;
                self.changed = !self.pending;
            }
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

/// Keeps the list of the game's code for the next time. Not while it is played: the card would be busy
/// when the game reads its disc.
async fn store_code(name: Option<&SaveName>, machine: &mut Machine) {
    if let Some(name) = name
        && machine.take_code_learned()
        && !crate::storage::files::store_save(name, machine.code_list()).await
    {
        warn!("ps1: could not write {}", name.as_str());
    }
}

/// Wait for the read ahead of the disc, if there is one.
async fn finish_ahead(ahead: &mut Option<u64>, machine: &mut Machine) {
    if ahead.take().is_some() {
        let read = crate::storage::files::read_ahead_done().await;
        machine.ahead_done(read.is_ok_and(|(_, len)| len != 0));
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
    let code = save.as_ref().and_then(SaveName::code_sidecar);
    // No card yet: the console formats a new one.
    let save = if option_env!("KAMENO_PS1_TEST").is_some() { None } else { save };
    let mut card = vec![0; CARD];
    let found = match &save {
        Some(name) => crate::storage::files::load_save(name, &mut card).await,
        None => false,
    };
    let mut saver = save.map(|name| Saver {
        name,
        image: if found { card.clone() } else { vec![0; CARD] },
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
    let listed = match &code {
        Some(name) => crate::storage::files::load_save(name, machine.code_list()).await,
        None => false,
    };
    machine.code_listed(listed);
    if output
        .set_rate(EmulatorAudio::locked_rate(SOUND_RATE, FPS))
        .is_err()
    {
        warn!("ps1: could not set the audio rate");
    }

    let mut sound = Vec::with_capacity(4096);
    let mut started = false;
    let mut freed = false;
    // Tries to get the memory back.
    let mut waits = 0u32;
    let mut paced: Option<platform::dma::Paced> = None;
    let mut bench_frame = 0u32;
    // Where the disc is being read ahead. Its buffer is the machine's, so every
    // way out of the loop waits for the read first.
    let mut ahead: Option<u64> = None;
    // Frames, the time emulating them and drawing them, and reads of the disc.
    let mut disc_us = 0;
    let mut max_disc_us = 0u64;
    let mut max_emulate_us = 0u64;
    let mut audio_us = 0;
    let mut sound_samples = 0u64;
    let mut window = (platform::now_us(), 0u32, 0u64, 0u32);
    loop {
        if started {
            if !crate::games::game_visible() {
                paced = None;
                if let Some(saver) = &mut saver {
                    saver.finish(&mut machine).await;
                }
                // The console fills nearly all of PSRAM, and the slideshow
                // needs some: give up what can be had again.
                finish_ahead(&mut ahead, &mut machine).await;
                store_code(code.as_ref(), &mut machine).await;
                machine.free_memory();
                PICTURES.release().await;
                freed = true;
            }
            if !crate::games::wait_for_game(output).await {
                break;
            }
            if freed {
                // The photos are gone by now, or will be in a moment. The
                // pictures first: the disc's small blocks would lie in the
                // large pieces they need, and the game stayed frozen.
                if !(PICTURES.allocate(WIDTH, HEIGHT) && machine.restore_memory()) {
                    waits += 1;
                    if waits == 100 {
                        warn!("ps1: no memory to go on, {} KiB PSRAM free", platform::heap_stats().psram_free / 1024);
                    }
                    Timer::after_millis(20).await;
                    continue;
                }
                freed = false;
                waits = 0;
            }
            paced.get_or_insert_with(platform::dma::Paced::new);
        }
        let held = PAD.load(Ordering::Relaxed) as u16 | crate::games::controls::held();
        let held = if option_env!("KAMENO_TEK_BENCH").is_some() {
            let press = if image.as_str().is_some_and(|s| s.contains("Gran Turismo")) {
                match bench_frame {
                    // Skip Sony/Polyphony logos and intro FMV (starts ~18s / frame 1000)
                    0..=1500 if bench_frame % 90 < 6 => 8,
                    // Navigate Arcade -> Race -> Class -> Car -> Track -> Transmission
                    1501..=2600 if bench_frame % 45 < 6 => 2,
                    // Accelerate during 3D race
                    2601.. => 2,
                    _ => 0,
                }
            } else if image.as_str().is_some_and(|s| s.contains("Driver")) {
                // Menus to "Take a Ride", Miami by day, then hold the
                // accelerator through the city, steering a little now and then.
                let tap = bench_frame % 90 < 6;
                let right = [3900, 4100, 4300, 4500, 4700].iter().any(|&at| (at..at + 12).contains(&bench_frame));
                match bench_frame {
                    0..1800 if tap => 8,
                    2400..2500 if (bench_frame - 2400) % 90 < 6 => 2,
                    5000..6300 if (bench_frame - 5000) % 200 < 12 => 2,
                    6400.. => {
                        let steer = |from: u32| bench_frame >= from && (bench_frame - from) % 700 < 18;
                        2 | if steer(6700) { 16 } else { 0 } | if steer(7050) { 32 } else { 0 }
                    }
                    _ if right => 16,
                    _ => 0,
                }
            } else {
                match bench_frame {
                    0..=630 if bench_frame % 90 < 6 => 8,
                    631..=1560 if bench_frame % 50 < 6 => 2,
                    1561.. if bench_frame % 40 < 8 => 2 | 16,
                    _ => 0,
                }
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
                Step::Read { offset, into } if ahead != Some(offset) => {
                    window.3 += 1;
                    let before = platform::now_us();
                    let read = match u32::try_from(offset) {
                        Ok(offset) => crate::storage::files::read_part(&image, offset, into)
                            .await
                            .ok(),
                        Err(_) => None,
                    };
                    let d = platform::now_us().wrapping_sub(before);
                    disc_us += d;
                    if d > max_disc_us {
                        max_disc_us = d;
                    }
                    if read.is_none_or(|(_, len)| len == 0) {
                        warn!("ps1: could not read the disc at {}", offset);
                        machine.read_failed();
                    }
                }
                Step::Read { .. } => {
                    let before = platform::now_us();
                    finish_ahead(&mut ahead, &mut machine).await;
                    disc_us += platform::now_us().wrapping_sub(before);
                }
                Step::Started => break false,
                Step::Frame => break true,
                Step::Failed(step) => {
                    finish_ahead(&mut ahead, &mut machine).await;
                    return Err(StartError::Console(step));
                }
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
                // Its screen comes up in a moment. Until then it is off screen, where it would
                // give up memory, and not always get it back.
                for _ in 0..50 {
                    if crate::games::game_visible() {
                        break;
                    }
                    Timer::after_millis(5).await;
                }
            }
            continue;
        }

        // Also collect a read that nothing waited for, as after a seek.
        if ahead.is_some()
            && let Some(read) = crate::storage::files::try_read_ahead_done()
        {
            ahead = None;
            machine.ahead_done(read.is_ok_and(|(_, len)| len != 0));
        }
        if ahead.is_none()
            && let Some((offset, into)) = machine.read_ahead()
        {
            let started = match u32::try_from(offset) {
                Ok(at) => crate::storage::files::read_ahead_start(&image, at, into).await,
                Err(_) => false,
            };
            if started {
                window.3 += 1;
                ahead = Some(offset);
            } else {
                machine.ahead_done(false);
            }
        }

        let drawn = platform::now_us();
        bench_frame += 1;
        window.1 += 1;
        window.2 += emulate;
        if emulate > max_emulate_us {
            max_emulate_us = emulate;
        }

        let passed = drawn.wrapping_sub(window.0);
        if passed >= 5_000_000 {
            let frames = u64::from(window.1);
            let buckets = kameno_ps1::gpu_profile();
            if buckets.iter().any(|&v| v != 0) {
                info!("ps1 GPU us/frame: flat {} textured {} gouraud {} GT {} sprites {} other {}",
                    buckets[0] as u64 / frames / 400, buckets[1] as u64 / frames / 400,
                    buckets[2] as u64 / frames / 400, buckets[3] as u64 / frames / 400,
                    buckets[4] as u64 / frames / 400, buckets[5] as u64 / frames / 400);
                let (d, dcf, scf) = kameno_ps1::gpu_detail_profile();
                info!(
                    "ps1 GPU detail us/f: b_gt {} b_ft {} rows {} fspan {} direct {} (cf={:#x}) log {} | spr fast {} lit4 {} dir {} (cf={:#x}) sc {} | comp {} cspace_miss {}",
                    d[0] as u64 / frames / 400, d[1] as u64 / frames / 400,
                    d[2] as u64 / frames / 400, d[3] as u64 / frames / 400,
                    d[4] as u64 / frames / 400, dcf, d[5] as u64 / frames / 400,
                    d[6] as u64 / frames / 400, d[7] as u64 / frames / 400,
                    d[8] as u64 / frames / 400, scf, d[9] as u64 / frames / 400,
                    d[10] as u64 / frames / 400, d[11],
                );
            }
            let (mdec, spu, jit, dma) = kameno_ps1::take_core_cycles();
            let gaps = crate::chime::UNDERRUNS.swap(0, Ordering::Relaxed);
            let gap_ms = crate::chime::UNDERRUN_US.swap(0, Ordering::Relaxed) / 1000;
            info!(
                "ps1: {} emulated, {} published, {} presented fps, emulate {} (max {}) us, GPU {} wait {} us, MDEC {} SPU {} JIT {} DMA {} disc {} (max {}) audio {} us ({} smp, {} gaps/{} ms), picture {} us, {} disc reads, {}x{}",
                frames * 1_000_000 / passed,
                u64::from(PUBLISHED.swap(0, Ordering::Relaxed)) * 1_000_000 / passed,
                u64::from(PRESENTED.swap(0, Ordering::Relaxed)) * 1_000_000 / passed,
                window.2 / frames,
                max_emulate_us,
                u64::from(GPU_US.swap(0, Ordering::Relaxed)) / frames,
                u64::from(kameno_ps1::take_wait_cycles()) / frames / 400,
                u64::from(mdec) / frames / 400,
                u64::from(spu) / frames / 400,
                u64::from(jit) / frames / 400,
                u64::from(dma) / frames / 400,
                disc_us / frames,
                max_disc_us,
                audio_us / frames,
                sound_samples / frames,
                gaps,
                gap_ms,
                u64::from(PICTURE_US.swap(0, Ordering::Relaxed)) / frames,
                window.3,
                size().0,
                size().1,
            );
            disc_us = 0;
            max_disc_us = 0;
            max_emulate_us = 0;
            audio_us = 0;
            sound_samples = 0;
            window = (drawn, 0, 0, 0);
        }
        if FRAMES.fetch_add(1, Ordering::Relaxed) % SAVE_INTERVAL == 0
            && let Some(saver) = &mut saver
        {
            saver.poll(&mut machine).await;
        }
        // The sound of the frame is due soon after it would end.
        let left = PREPARE_US.saturating_sub(platform::now_us().wrapping_sub(begin));
        machine.prepare(left as u32 * 400, PREPARE_LEAST_US * 400);
        let before_audio = platform::now_us();
        sound.clear();
        machine.take_sound(&mut sound);
        sound_samples += sound.len() as u64;
        // The speaker, or a timer while muted, paces the frames.
        if output
            .play_frame_with_limit(&mut sound, begin, crate::chime::DISPLAY_FRAME_US, 120_000)
            .await
            .is_err()
        {
            warn!("ps1: audio write failed");
        }
        audio_us += platform::now_us().wrapping_sub(before_audio);
        embassy_futures::yield_now().await;
    }
    drop(paced);
    finish_ahead(&mut ahead, &mut machine).await;
    if let Some(saver) = &mut saver {
        saver.finish(&mut machine).await;
    }
    store_code(code.as_ref(), &mut machine).await;
    RUNNING.store(false, Ordering::Release);
    Ok(())
}
