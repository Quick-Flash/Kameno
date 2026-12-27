/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The videos of the albums (see `frame_video`).
//!
//! Three parts. [`reader`] reads the file ahead in blocks, round and round.
//! [`Player`], in the renderer, takes the blocks apart and decodes each
//! picture into the frame buffer when it is due. [`play_sound`] plays the
//! sound, in the music player's place; the pictures follow its clock.

use core::cell::RefCell;
use core::sync::atomic::Ordering;

use alloc::boxed::Box;
use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::Timer;
use frame_video::{Demux, Event, FRAME_MAX, Format};
use platform::gfx::PsramBuf;

use crate::storage::files::{self, Path};

/// Read ahead: about a quarter of a second.
const BLOCKS: usize = 12;
const BLOCK: usize = 64 * 1024;
/// Samples (left and right apart) of sound ahead: 0.7 s at 44.1 kHz.
const SOUND: usize = 64 * 1024;
/// Samples moved per lock of the shared state.
const COPY: usize = 2 * 1024;

/// A part of the file, handed from the reader to the player.
#[derive(Clone, Copy)]
struct Block {
    buf: usize,
    /// Zero: the file cannot be read.
    len: usize,
    generation: u32,
    /// The file begins here.
    start: bool,
}

struct Shared {
    path: Option<Path>,
    /// Changes with the video: blocks of an older one are dropped.
    generation: u32,
    /// The screen is in front.
    open: bool,
    /// Sound: where it is, its rate, and samples written and played. Its
    /// memory and the blocks' are there only while a video is in front: a
    /// large GBA game needs it.
    ring: Option<PsramBuf>,
    /// The blocks' memory.
    blocks: Option<PsramBuf>,
    rate: Option<u32>,
    head: u64,
    tail: u64,
}

impl Shared {
    /// The video from its start.
    fn restart(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.rate = None;
        self.tail = self.head;
        WAKE_READER.signal(());
    }
}

static SHARED: Mutex<CriticalSectionRawMutex, RefCell<Shared>> = Mutex::new(RefCell::new(Shared {
    path: None,
    generation: 0,
    open: false,
    ring: None,
    blocks: None,
    rate: None,
    head: 0,
    tail: 0,
}));
static WAKE_READER: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static FREE: Channel<CriticalSectionRawMutex, usize, BLOCKS> = Channel::new();
static FULL: Channel<CriticalSectionRawMutex, Block, BLOCKS> = Channel::new();
/// `Shared::blocks`' address.
static MEMORY: core::sync::atomic::AtomicPtr<u8> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    SHARED.lock(|s| f(&mut s.borrow_mut()))
}

/// Block `i`'s memory.
///
/// # Safety
/// The caller holds `i`, from `FREE` or in a [`Block`].
unsafe fn memory(i: usize) -> &'static mut [u8] {
    // SAFETY: `i` came from `Player::open`, which allocated all blocks
    // first; `free_memory` frees them once it holds every one.
    unsafe { core::slice::from_raw_parts_mut(MEMORY.load(Ordering::Acquire).add(i * BLOCK), BLOCK) }
}

/// The video to play once the screen is in front.
pub fn play(path: Path) {
    with(|s| {
        s.path = Some(path);
        s.restart();
    });
}

/// Whether videos play their own sound, or the music goes on.
pub fn own_sound() -> bool {
    crate::settings::storage::read_cached(|c| c.slideshow_settings.video_sound) == 1
}

/// The choice's name, on the controls.
pub fn sound_name() -> &'static str {
    if own_sound() { "The video" } else { "My music" }
}

/// The other choice of sound: the video starts again.
pub async fn change_sound() {
    let own = !own_sound();
    if crate::board_settings::update_and_queue_slideshow_settings(|s| s.video_sound = u8::from(own)).await.is_err() {
        log::warn!("video: choice of sound not saved");
    }
    with(|s| s.restart());
    if !own && crate::media::music::now(|n| n.music) == frame_ui::screens::overlay::Music::Paused {
        crate::media::music::command(crate::media::music::Command::PlayPause);
    }
    crate::media::music::wake();
}

/// Reads the current video round and round, while the
/// screen is open.
#[embassy_executor::task]
pub async fn reader() {
    // SAFETY: the future holds only plain data and 'static references.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let (mut generation, mut offset) = (0, 0);
    loop {
        let path = with(|s| {
            if !s.open {
                return None;
            }
            if s.generation != generation {
                (generation, offset) = (s.generation, 0);
            }
            s.path
        });
        let Some(path) = path else {
            free_memory().await;
            WAKE_READER.wait().await;
            continue;
        };
        let buf = FREE.receive().await;
        if with(|s| s.generation != generation || !s.open) {
            let _ = FREE.try_send(buf);
            continue;
        }
        // SAFETY: `buf` came from `FREE`.
        let result = files::read_part(&path, offset, unsafe { memory(buf) }).await;
        let (total, len) = result.unwrap_or_else(|e| {
            log::warn!("video: read failed: {:?}", e);
            (0, 0)
        });
        FULL.send(Block { buf, len, generation, start: offset == 0 }).await;
        offset += len as u32;
        if len == 0 {
            // Until another is chosen.
            WAKE_READER.wait().await;
        }
        if offset >= total {
            offset = 0;
        }
    }
}

/// Free the memory for videos, unless one is opened again meanwhile.
async fn free_memory() {
    if !has_memory() {
        return;
    }
    // Every block back: the player gives up its own as it closes.
    let mut held = [0; BLOCKS];
    for slot in &mut held {
        *slot = match select(FREE.receive(), FULL.receive()).await {
            Either::First(buf) => buf,
            Either::Second(block) => block.buf,
        };
    }
    let freed = with(|s| (!s.open).then(|| (s.blocks.take(), s.ring.take())));
    if freed.is_none() {
        for buf in held {
            let _ = FREE.try_send(buf);
        }
    }
}

/// Whether videos hold memory.
pub fn has_memory() -> bool {
    with(|s| s.blocks.is_some())
}

/// What [`Player::poll`] came to.
pub enum Poll {
    /// A picture is ready: [`Player::due`], [`Player::draw`].
    Frame,
    /// Nothing yet.
    Wait,
    /// It cannot be played.
    Bad(&'static str),
}

/// Takes the video apart, in the renderer.
pub struct Player {
    demux: Demux<'static>,
    header: Box<platform::jpeg::Header>,
    block: Option<Block>,
    /// Bytes of `block` used.
    at: usize,
    generation: u32,
    /// Sound that waits for room, bytes.
    sound: Option<usize>,
    /// The picture last found, bytes.
    frame: usize,
    /// When the first picture of this round was due (µs), and how many
    /// have come since.
    zero: u64,
    frames: u32,
    /// Times it was played to its end.
    pub rounds: u32,
    /// Its sound's rate, if that is played.
    rate: Option<u32>,
    /// `head` of the sound at the start of this round.
    sound_zero: u64,
    /// Pictures shown, and left out as too late, since the last report.
    shown: u32,
    late: u32,
    decode_us: u32,
}

impl Player {
    /// `None` without memory.
    pub fn new() -> Option<Self> {
        Some(Self {
            demux: Demux::new(PsramBuf::new(FRAME_MAX)?.leak()),
            header: platform::jpeg::Header::empty(),
            block: None,
            at: 0,
            generation: u32::MAX,
            sound: None,
            frame: 0,
            zero: 0,
            frames: 0,
            rounds: 0,
            rate: None,
            sound_zero: 0,
            shown: 0,
            late: 0,
            decode_us: 0,
        })
    }

    /// The screen comes to the front: from the video's start.
    pub fn open(&mut self) {
        if !has_memory() {
            match (PsramBuf::new(BLOCKS * BLOCK), PsramBuf::new(SOUND * 2)) {
                (Some(mut blocks), Some(ring)) => {
                    MEMORY.store(blocks.as_mut_slice().as_mut_ptr(), Ordering::Release);
                    with(|s| (s.blocks, s.ring) = (Some(blocks), Some(ring)));
                    for i in 0..BLOCKS {
                        let _ = FREE.try_send(i);
                    }
                }
                // `poll` says so.
                _ => return,
            }
        }
        with(|s| {
            s.open = true;
            s.restart();
        });
    }

    /// The screen is left: the music may play again.
    pub fn close(&mut self) {
        with(|s| {
            s.open = false;
            s.restart();
        });
        self.free();
        while let Ok(block) = FULL.try_receive() {
            let _ = FREE.try_send(block.buf);
        }
        crate::media::music::wake();
    }

    fn free(&mut self) {
        if let Some(block) = self.block.take() {
            let _ = FREE.try_send(block.buf);
        }
    }

    fn format(&self) -> Format {
        self.demux.format()
    }

    /// From this round's first picture to the one last found, µs.
    fn since_zero(&self) -> u64 {
        u64::from(self.frames) * u64::from(self.format().frame_us)
    }

    /// Go on to the next picture, as far as the file has been read.
    pub fn poll(&mut self) -> Poll {
        if !has_memory() {
            return Poll::Bad("no memory");
        }
        let generation = with(|s| s.generation);
        if generation != self.generation {
            self.generation = generation;
            self.free();
            self.sound = None;
            (self.zero, self.rounds, self.rate) = (0, 0, None);
        }
        loop {
            if let Some(len) = self.sound {
                if !put_sound(self.demux.data().get(..len).unwrap_or(&[])) {
                    return Poll::Wait;
                }
                self.sound = None;
            }
            let Some(block) = self.block else {
                let Ok(block) = FULL.try_receive() else { return Poll::Wait };
                (self.block, self.at) = (Some(block), 0);
                if block.generation != generation {
                    self.free();
                } else if block.len == 0 {
                    self.free();
                    return Poll::Bad("It cannot be read from the card");
                } else if block.start {
                    // On from the last round without a break.
                    if self.zero != 0 {
                        self.zero += self.since_zero();
                        self.rounds += 1;
                    }
                    self.frames = 0;
                    self.sound_zero = with(|s| s.head);
                    self.demux.restart();
                }
                continue;
            };
            // SAFETY: the block is ours until `free`.
            let mut input = unsafe { memory(block.buf) }.get(self.at..block.len).unwrap_or(&[]);
            let event = self.demux.feed(&mut input);
            self.at = block.len - input.len();
            if input.is_empty() {
                self.free();
            }
            match event {
                Event::More => {}
                Event::Sound(len) => self.sound = own_sound().then_some(len),
                Event::Bad(why) => return Poll::Bad(why),
                Event::Frame(len) => {
                    if self.zero == 0 {
                        self.zero = platform::now_us();
                        let f = self.format();
                        let path = with(|s| s.path);
                        log::info!("video: {}, {} us a frame, sound {:?}", path.as_ref().and_then(Path::as_str).unwrap_or(""), f.frame_us, f.sound_rate);
                    }
                    if self.frames == 0 {
                        self.rate = self.format().sound_rate.filter(|_| own_sound());
                        with(|s| s.rate = self.rate);
                        crate::media::music::wake();
                    }
                    self.frames += 1;
                    if len > 0 {
                        self.frame = len;
                        return Poll::Frame;
                    }
                }
            }
        }
    }

    /// When to show the picture found, µs.
    pub fn due(&mut self) -> u64 {
        let frame_us = u64::from(self.format().frame_us);
        if let Some(rate) = self.rate {
            // Where the sound is, as it leaves the speaker, against where
            // the pictures are: ease the pictures towards it.
            let played = with(|s| s.tail) as i64 - self.sound_zero as i64;
            let queued = i64::from(platform::audio::Audio::RING_FRAMES);
            let heard = (played / 2 - queued) * 1_000_000 / i64::from(rate.max(1));
            let ahead = platform::now_us() as i64 - self.zero as i64 - heard;
            let most = frame_us as i64 / 8;
            self.zero = self.zero.saturating_add_signed((ahead / 16).clamp(-most, most));
        }
        self.zero + self.since_zero() - frame_us
    }

    /// Whether the picture due at `due` is too late to be worth decoding.
    pub fn too_late(&mut self, due: u64) -> bool {
        let behind = platform::now_us().saturating_sub(due);
        if behind > 500_000 {
            // The card was busy: go on from here.
            self.zero += behind;
            return false;
        }
        let late = behind > u64::from(self.format().frame_us) * 2;
        self.late += u32::from(late);
        late
    }

    /// Decode the picture last found into `screen`.
    pub fn draw(&mut self, screen: &mut [u16]) -> bool {
        let start = platform::now_us();
        let data = self.demux.data().get(..self.frame).unwrap_or(&[]);
        let drawn = self.header.parse(data).and_then(|()| platform::jpeg::decode(data, &self.header, screen));
        if let Err(e) = drawn {
            log::warn!("video: picture not shown: {:?}", e);
        }
        self.decode_us = self.decode_us.max(platform::now_us().wrapping_sub(start) as u32);
        self.shown += 1;
        if self.shown == 300 {
            let (sound, blocks) = (with(|s| s.head - s.tail) / 2, FULL.len());
            log::info!("video: 300 frames, {} left out; decode at most {} us; ahead: {} blocks, {} samples of sound", self.late, self.decode_us, blocks, sound);
            (self.shown, self.late, self.decode_us) = (0, 0, 0);
        }
        drawn.is_ok()
    }
}

/// Queue `data` (16-bit stereo) to be played. False if it does not fit yet.
fn put_sound(data: &[u8]) -> bool {
    if with(|s| SOUND - (s.head - s.tail) as usize) < data.len() / 2 {
        return false;
    }
    for part in data.chunks(COPY * 2) {
        with(|s| {
            let head = s.head as usize;
            let Some(ring) = s.ring.as_mut() else { return };
            let ring = ring.as_mut_slice().as_chunks_mut::<2>().0;
            for (i, sample) in part.as_chunks::<2>().0.iter().enumerate() {
                if let Some(slot) = ring.get_mut((head + i) % SOUND) {
                    *slot = *sample;
                }
            }
            s.head += part.len() as u64 / 2;
        });
    }
    true
}

/// A video with sound is in front: the music waits.
pub fn has_sound() -> bool {
    with(|s| s.open && s.rate.is_some())
}

/// Play what sound there is through `pcm`, or wait a moment for some.
pub async fn play_sound(audio: &mut crate::chime::EmulatorAudio, pcm: &mut [i16]) {
    let (rate, n) = with(|s| {
        let n = ((s.head - s.tail) as usize).min(pcm.len()).min(COPY);
        let tail = s.tail as usize;
        if let Some(ring) = s.ring.as_ref() {
            let ring = ring.as_slice().as_chunks::<2>().0;
            for (i, slot) in pcm.iter_mut().take(n).enumerate() {
                *slot = ring.get((tail + i) % SOUND).map_or(0, |sample| i16::from_le_bytes(*sample));
            }
            s.tail += n as u64;
        }
        (s.rate, n)
    });
    let Some(rate) = rate else { return };
    if n == 0 {
        Timer::after_millis(5).await;
    } else if !audio.play_music(pcm.get_mut(..n).unwrap_or(&mut []), rate).await {
        Timer::after_millis(100).await;
    }
}
