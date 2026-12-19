/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! MP3 player: the files in `/MUSIC`, in name order, played while no game
//! is on screen.
//!
//! Two halves. [`reader`] is a task of its own that lists the folder and
//! reads the current track into a ring of compressed audio; it is never
//! cancelled, because a card request answered after its requester gave up
//! would reach the next one. [`play`] decodes from the ring to the speaker:
//! the emulator task runs it while it waits for a game and drops it when one
//! starts. The ring holds seconds of audio, so the card may be busy (a photo
//! loading) without a gap. Controls ([`command`]) only change shared state.

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use frame_ui::screens::overlay::Music;
use nanomp3_core::{Decoder, MAX_SAMPLES_PER_FRAME};

use crate::files::{self, ReadBlock, Tracks};

/// Compressed audio read ahead: 128 KiB is 3 s at 320 kbit/s, 8 s at 128.
const RING: usize = 128 * 1024;
/// The decoder's input window; it decodes once this much is there (several
/// frames: a frame only counts when the next is seen), or at the track's end.
const WINDOW: usize = 24 * 1024;
const MIN_DECODE: usize = 16 * 1024;
/// Bytes moved per lock of the shared state.
const COPY: usize = 4 * 1024;

struct Shared {
    tracks: Option<&'static mut Tracks>,
    ring: Option<&'static mut [u8; RING]>,
    track: usize,
    /// Changes with the track: reads and decoding for an older one are dropped.
    generation: u32,
    /// Next byte of the track to read.
    offset: u32,
    /// The whole track is in the ring.
    end: bool,
    /// Bytes written to and taken from the ring (wrapping).
    head: usize,
    tail: usize,
    playing: bool,
}

impl Shared {
    fn count(&self) -> usize {
        self.tracks.as_ref().map_or(0, |t| t.count)
    }

    fn select(&mut self, track: usize) {
        self.track = track;
        self.generation = self.generation.wrapping_add(1);
        self.offset = 0;
        self.end = false;
        self.tail = self.head;
        CHANGED.fetch_add(1, Ordering::Relaxed);
        WAKE_READER.signal(());
        WAKE_PLAYER.signal(());
    }
}

static SHARED: Mutex<CriticalSectionRawMutex, RefCell<Shared>> = Mutex::new(RefCell::new(Shared {
    tracks: None,
    ring: None,
    track: 0,
    generation: 0,
    offset: 0,
    end: false,
    head: 0,
    tail: 0,
    playing: false,
}));
static WAKE_READER: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static WAKE_PLAYER: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static RESCAN: AtomicBool = AtomicBool::new(true);
/// Bumped whenever what [`now`] reports changes.
pub static CHANGED: AtomicU32 = AtomicU32::new(0);

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    SHARED.lock(|s| f(&mut s.borrow_mut()))
}

/// `/MUSIC` changed (an upload, a delete): list it again.
pub fn rescan() {
    RESCAN.store(true, Ordering::Release);
    WAKE_READER.signal(());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    PlayPause,
    Next,
    Previous,
}

pub fn command(c: Command) {
    with(|s| {
        let count = s.count();
        if count == 0 {
            return;
        }
        match c {
            Command::PlayPause => {
                s.playing = !s.playing;
                CHANGED.fetch_add(1, Ordering::Relaxed);
                WAKE_PLAYER.signal(());
            }
            Command::Next => {
                s.playing = true;
                s.select((s.track + 1) % count);
            }
            Command::Previous => {
                s.playing = true;
                s.select((s.track + count - 1) % count);
            }
        }
    });
}

/// What the player is doing, and the track's name (without `.mp3`).
pub fn now<R>(f: impl FnOnce(Music, &str) -> R) -> R {
    with(|s| {
        let state = match (s.count(), s.playing) {
            (0, _) => Music::Empty,
            (_, false) => Music::Paused,
            (_, true) => Music::Playing,
        };
        let name = s.tracks.as_ref().and_then(|t| t.names.get(s.track)).map_or("", |n| n.as_str());
        f(state, name.rsplit_once('.').map_or(name, |(stem, _)| stem))
    })
}

/// The reader's memory, in PSRAM.
struct Buffers {
    block: ReadBlock,
    scan: Tracks,
    tracks: Tracks,
    ring: [u8; RING],
}

/// Lists `/MUSIC` and keeps the ring filled with the current track.
#[embassy_executor::task]
pub async fn reader() {
    // SAFETY: the future holds only plain data and 'static references.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    // SAFETY: all-zero bytes are valid for these arrays and integers.
    let b: &'static mut Buffers = alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<Buffers>::new_zeroed().assume_init() });
    let (block, scan) = (&mut b.block, &mut b.scan);
    with(|s| {
        s.tracks = Some(&mut b.tracks);
        s.ring = Some(&mut b.ring);
    });
    loop {
        if RESCAN.swap(false, Ordering::AcqRel) {
            if files::tracks(scan).await {
                with(|s| {
                    let Some(tracks) = s.tracks.as_deref_mut() else { return };
                    let current = tracks.names.get(s.track).copied().filter(|_| s.track < tracks.count);
                    core::mem::swap(tracks, scan);
                    let tracks = &*tracks;
                    let kept = current.and_then(|c| tracks.names.iter().take(tracks.count).position(|n| n.as_str() == c.as_str()));
                    log::info!("music: {} tracks", tracks.count);
                    match kept {
                        Some(i) => {
                            s.track = i;
                            CHANGED.fetch_add(1, Ordering::Relaxed);
                        }
                        None => {
                            s.playing &= tracks.count > 0;
                            s.select(0);
                        }
                    }
                });
            } else {
                // No card yet, or no folder: look again later.
                let _ = with_timeout(Duration::from_secs(5), WAKE_READER.wait()).await;
                RESCAN.store(true, Ordering::Release);
                continue;
            }
        }
        let job = with(|s| {
            let name = s.tracks.as_ref()?.names.get(s.track).filter(|_| s.track < s.count())?;
            let room = RING - s.head.wrapping_sub(s.tail);
            (!s.end && room >= READ).then(|| (s.generation, path(name.as_str()), s.offset))
        });
        let Some((generation, path, offset)) = job else {
            WAKE_READER.wait().await;
            continue;
        };
        let Some(path) = path else {
            with(|s| s.end = true);
            continue;
        };
        let result = files::read_into(&path, offset, block).await;
        let (total, len) = match result {
            Ok(read) => read,
            Err(e) => {
                log::warn!("music: read failed: {:?}", e);
                with(|s| {
                    if s.generation == generation {
                        s.end = true;
                    }
                });
                WAKE_PLAYER.signal(());
                continue;
            }
        };
        let data = block.bytes().get(..len).unwrap_or(&[]);
        for part in data.chunks(COPY) {
            with(|s| {
                if s.generation != generation {
                    return;
                }
                let head = s.head;
                if let Some(ring) = s.ring.as_deref_mut() {
                    put(ring, head, part);
                }
                s.head = head.wrapping_add(part.len());
            });
        }
        with(|s| {
            if s.generation == generation {
                s.offset = offset + len as u32;
                s.end = len == 0 || s.offset >= total;
            }
        });
        WAKE_PLAYER.signal(());
    }
}

/// A read is one card block.
const READ: usize = core::mem::size_of::<ReadBlock>();

fn path(name: &str) -> Option<files::Path> {
    let mut path = files::Path { bytes: [0; supren_protocol::file_ops::FILE_PATH_MAX_LEN], len: 0 };
    for part in [files::MUSIC_DIR.as_bytes(), b"/", name.as_bytes()] {
        path.bytes.get_mut(path.len..path.len + part.len())?.copy_from_slice(part);
        path.len += part.len();
    }
    Some(path)
}

/// Copy `data` into the ring at absolute position `at`.
fn put(ring: &mut [u8; RING], at: usize, data: &[u8]) {
    for (i, &byte) in data.iter().enumerate() {
        if let Some(slot) = ring.get_mut((at + i) % RING) {
            *slot = byte;
        }
    }
}

/// The player's memory, in PSRAM.
struct Player {
    decoder: alloc::boxed::Box<Decoder>,
    buffers: alloc::boxed::Box<PlayerBuffers>,
    start: usize,
    end: usize,
    generation: u32,
    /// Rate of the last frame, to log a track's format once.
    rate: u32,
}

struct PlayerBuffers {
    window: [u8; WINDOW],
    pcm: [i16; MAX_SAMPLES_PER_FRAME],
}

static PLAYER: Mutex<CriticalSectionRawMutex, core::cell::Cell<Option<&'static mut Player>>> = Mutex::new(core::cell::Cell::new(None));

/// Allocated once, straight into PSRAM (not built on the stack first: the
/// decoder is ~22 KiB, the buffers ~28 KiB).
#[inline(never)]
fn new_player() -> &'static mut Player {
    // SAFETY: all-zero bytes are valid for these byte and sample arrays.
    let buffers = unsafe { alloc::boxed::Box::<PlayerBuffers>::new_zeroed().assume_init() };
    let decoder = new_decoder();
    alloc::boxed::Box::leak(alloc::boxed::Box::new(Player { decoder, buffers, start: 0, end: 0, generation: u32::MAX, rate: 0 }))
}

fn new_decoder() -> alloc::boxed::Box<Decoder> {
    // `Box::new(Decoder::new())` builds it on the stack first (41 KiB frame).
    // SAFETY: in nanomp3-core 0.2.0 (pinned exactly) `Decoder::new()` is all
    // zero bytes: zeroed f32/u8/i32/usize arrays and fields, and
    // `minimp3_compat: false`.
    unsafe { alloc::boxed::Box::<Decoder>::new_zeroed().assume_init() }
}

/// Play music until dropped (a game starts). Only the emulator task calls it.
pub async fn play(audio: &mut crate::chime::EmulatorAudio) -> core::convert::Infallible {
    let p = PLAYER.lock(|c| c.take()).unwrap_or_else(new_player);
    // Given back when dropped, to resume where it was.
    struct Keep(Option<&'static mut Player>);
    impl Drop for Keep {
        fn drop(&mut self) {
            let p = self.0.take();
            PLAYER.lock(|c| c.set(p));
        }
    }
    let mut keep = Keep(Some(p));
    let Some(p) = keep.0.as_deref_mut() else { loop { Timer::after_secs(3600).await } };
    loop {
        let (generation, playing, count) = with(|s| (s.generation, s.playing, s.count()));
        if !playing || count == 0 {
            audio.pause();
            WAKE_PLAYER.wait().await;
            continue;
        }
        if generation != p.generation {
            nanomp3_core::__private::init(&mut p.decoder);
            (p.start, p.end, p.generation, p.rate) = (0, 0, generation, 0);
        }
        let ended = top_up(p);
        let avail = p.end - p.start;
        if avail == 0 && ended {
            // The track is over: the next one (or this one again).
            with(|s| {
                if s.generation == generation {
                    let next = (s.track + 1) % s.count().max(1);
                    s.select(next);
                }
            });
            continue;
        }
        if avail < MIN_DECODE && !ended {
            let _ = with_timeout(Duration::from_millis(20), WAKE_PLAYER.wait()).await;
            continue;
        }
        let (rate, samples) = decode(p);
        if samples > 0 && rate != p.rate {
            p.rate = rate;
            now(|_, title| log::info!("music: {} at {} Hz", title, rate));
        }
        if samples > 0 {
            let pcm = p.buffers.pcm.get_mut(..samples).unwrap_or(&mut []);
            if !audio.play_music(pcm, rate).await {
                Timer::after_millis(100).await;
            }
        }
    }
}

/// Move compressed audio from the ring to the window. Returns whether the
/// track has ended (all of it read, and all of that taken).
fn top_up(p: &mut Player) -> bool {
    if p.start > 0 {
        p.buffers.window.copy_within(p.start..p.end, 0);
        p.end -= p.start;
        p.start = 0;
    }
    loop {
        let (taken, ended) = with(|s| {
            if s.generation != p.generation {
                return (0, true);
            }
            let n = s.head.wrapping_sub(s.tail).min(WINDOW - p.end).min(COPY);
            let tail = s.tail;
            if let (Some(ring), Some(dst)) = (s.ring.as_deref(), p.buffers.window.get_mut(p.end..p.end + n)) {
                for (i, slot) in dst.iter_mut().enumerate() {
                    *slot = ring.get((tail + i) % RING).copied().unwrap_or(0);
                }
            }
            s.tail = tail.wrapping_add(n);
            let ended = s.end && s.head == s.tail;
            if RING - s.head.wrapping_sub(s.tail) >= READ {
                WAKE_READER.signal(());
            }
            (n, ended)
        });
        p.end += taken;
        if taken == 0 {
            return ended;
        }
    }
}

/// Decode one frame from the window into `pcm` as interleaved stereo.
/// Returns the sample rate and the number of samples (0: none came out).
#[inline(never)]
fn decode(p: &mut Player) -> (u32, usize) {
    let PlayerBuffers { window, pcm } = &mut *p.buffers;
    let (used, result) = p.decoder.decode(window.get(p.start..p.end).unwrap_or(&[]), pcm);
    p.start = (p.start + used.max(1)).min(p.end);
    match result {
        Ok(info) => {
            let frames = info.samples_produced;
            if info.channels.num() == 1 {
                // Mono to both channels, from the end so nothing is overwritten.
                for i in (0..frames).rev() {
                    let v = pcm.get(i).copied().unwrap_or(0);
                    if let Some(pair) = pcm.get_mut(2 * i..2 * i + 2) {
                        pair.fill(v);
                    }
                }
            }
            (info.sample_rate, frames * 2)
        }
        // Skipped (tags, a frame needing data from before a skip, damage).
        Err(_) => (0, 0),
    }
}
