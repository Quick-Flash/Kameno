/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The sound side, shared with another processor core that does most of its work.
//!
//! **Whoever needs it runs it.** The console says in each line what time it is ([`Link::publish`]), and
//! nothing that it does later can be before that. So [`SoundSide::work`] may run the sound side up to
//! there at any moment. What the console writes to a port waits until the sound side gets there. When it
//! reads one, it does what is still missing itself. How the work is shared changes nothing in the result.

use alloc::{collections::VecDeque, sync::Arc};
use core::sync::atomic::{AtomicU32, Ordering};

use spin::Mutex;

use crate::cartridge::Video;
use crate::sound::{PortsRead, Sound};

/// How many master clocks [`SoundSide::work`] does at once: 16 lines. The console can have to wait for as
/// long. Each time costs the same again, however little there is to do.
const CHUNK: u64 = 16 * 1364;

/// The most writes that wait. When there are more, the console catches up itself.
const WRITES: usize = 64;

/// What the console wrote to a port, and when.
#[derive(Clone, Copy, Debug)]
struct Write {
    clock: u64,
    port: u8,
    value: u8,
}

#[derive(Debug)]
struct Shared {
    sound: Mutex<Sound>,
    /// Locked only for a moment, and after `sound` if both are.
    writes: Mutex<VecDeque<Write>>,
    /// The low half of the console's time.
    clock: AtomicU32,
}

impl Shared {
    fn new(sound: Sound, clock: u32) -> Self {
        Self {
            sound: Mutex::new(sound),
            writes: Mutex::new(VecDeque::with_capacity(WRITES)),
            clock: AtomicU32::new(clock),
        }
    }

    /// Runs the sound side to a time, with all that was written before it.
    fn run_to(&self, sound: &mut Sound, clock: u64) {
        while let Some(write) = self.next_write(clock) {
            sound.write_port(write.port.into(), write.value, write.clock);
        }
        sound.run_to(clock);
    }

    fn next_write(&self, until: u64) -> Option<Write> {
        let mut writes = self.writes.lock();
        writes.front().filter(|write| write.clock <= until)?;
        writes.pop_front()
    }
}

/// The console's end.
#[derive(Debug)]
pub(crate) struct Link(Arc<Shared>);

impl Clone for Link {
    /// Another sound side, in the same state.
    fn clone(&self) -> Self {
        let mut sound = self.0.sound.lock();
        let clock = self.0.clock.load(Ordering::Acquire);
        // Nothing waits in the new one.
        while let Some(write) = self.0.next_write(u64::MAX) {
            sound.write_port(write.port.into(), write.value, write.clock);
        }
        Self(Arc::new(Shared::new(sound.clone(), clock)))
    }
}

impl Link {
    pub(crate) fn new(video: Video) -> Self {
        let mut sound = Sound::new(video);
        sound.set_loose(true);
        Self(Arc::new(Shared::new(sound, 0)))
    }

    pub(crate) fn side(&self) -> SoundSide {
        SoundSide(Arc::clone(&self.0))
    }

    /// The console will not use a port before this time.
    pub(crate) fn publish(&self, clock: u64) {
        self.0.clock.store(clock as u32, Ordering::Release);
    }

    pub(crate) fn read_port(&self, port: u32, clock: u64) -> u8 {
        let mut sound = self.0.sound.lock();
        self.0.run_to(&mut sound, clock);
        sound.read_port(port, clock)
    }

    /// While the main processor only waits for the ports: runs on until one changes, but not past `until`. It says
    /// until when they stay as they are.
    pub(crate) fn run_ahead(&self, read: &PortsRead, clock: u64, until: u64) -> u64 {
        let mut sound = self.0.sound.lock();
        self.0.run_to(&mut sound, clock);
        sound.run_ahead(read, until)
    }

    /// As [`Link::run_ahead`], until a port has a value.
    pub(crate) fn run_until_port(&self, port: usize, value: u8, clock: u64, until: u64) -> u64 {
        let mut sound = self.0.sound.lock();
        self.0.run_to(&mut sound, clock);
        sound.run_until_port(port, value, until)
    }

    pub(crate) fn write_port(&self, port: u32, value: u8, clock: u64) {
        let mut writes = self.0.writes.lock();
        if writes.len() == WRITES {
            drop(writes);
            let mut sound = self.0.sound.lock();
            self.0.run_to(&mut sound, clock);
            writes = self.0.writes.lock();
        }
        writes.push_back(Write { clock, port: port as u8, value });
    }

    pub(crate) fn set_exact(&self, on: bool) {
        let mut sound = self.0.sound.lock();
        sound.set_exact(on);
        sound.set_loose(!on);
    }
}

/// The other end: it works for the console, and has the sound. Both processor cores can have one.
#[derive(Clone, Debug)]
pub struct SoundSide(Arc<Shared>);

impl SoundSide {
    /// How many samples a second has for each side.
    pub const RATE: u32 = 32_000;
    /// How often [`SoundSide::work`] has something to do in a frame.
    pub const PARTS: u32 = 262 * 1364 / CHUNK as u32;

    /// Does a part of what the console has left to do. False if there was not enough for that, see
    /// [`SoundSide::finish`].
    pub fn work(&self) -> bool {
        // The console is at it. Then there is less to do soon.
        let Some(mut sound) = self.0.sound.try_lock() else { return true };
        let ahead = self.0.clock.load(Ordering::Acquire).wrapping_sub(sound.clock() as u32) as i32;
        // The console can have used a port since it said the time.
        if ahead < CHUNK as i32 {
            return false;
        }
        let to = sound.clock() + CHUNK;
        self.0.run_to(&mut sound, to);
        true
    }

    /// Does all that is left, with the samples. This is for the end of a frame.
    pub fn finish(&self) {
        let mut sound = self.0.sound.lock();
        let ahead = self.0.clock.load(Ordering::Acquire).wrapping_sub(sound.clock() as u32) as i32;
        let to = sound.clock() + u64::try_from(ahead).unwrap_or(0);
        self.0.run_to(&mut sound, to);
        sound.finish_samples(to);
    }

    /// Whether more than a frame is left to do, while nobody is at it.
    pub fn is_late(&self) -> bool {
        const FRAME: i32 = 262 * 1364;
        let Some(sound) = self.0.sound.try_lock() else { return false };
        self.0.clock.load(Ordering::Acquire).wrapping_sub(sound.clock() as u32) as i32 > FRAME
    }

    /// Gives what was made since the last time, left and right in turn. If nobody asks for longer than
    /// two frames, later ones are left out.
    pub fn take(&self, samples: impl FnOnce(&[i16])) {
        let mut sound = self.0.sound.lock();
        samples(sound.samples());
        sound.clear_samples();
    }
}
