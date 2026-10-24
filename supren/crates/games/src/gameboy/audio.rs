/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game Boy sound. The runner renders each emulated frame's APU output
//! (32,768 Hz stereo) into a ring in the session's scratch; [`GbVoice`], in
//! the game-audio mixer, resamples it to the 44.1 kHz output with linear
//! interpolation.
//!
//! Emulated frames are paced by the CPU clock and output by the I2S clock,
//! so the two drift apart. The voice speeds up or slows down its reading by
//! up to 1% to hold the ring near `TARGET` frames, and waits for the ring to
//! refill after running dry.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use supren_no_panic::no_panic;

/// Ring capacity in stereo frames (~62 ms).
const CAPACITY: usize = 2048;
/// Frames the voice keeps queued (27 ms). Room stays for two frames' worth
/// (2 × 549) arriving at once, when the runner catches up.
const TARGET: u32 = 900;
const _: () = assert!(TARGET + 2 * 549 <= CAPACITY as u32);
/// Read step at nominal speed: 32,768 / 44,100 in 16.16 fixed point.
const STEP: u32 = ((32_768u64 << 16) / 44_100) as u32;
/// Largest speed correction, 1/100 of `STEP`.
const MAX_CORRECTION: i64 = STEP as i64 / 100;

/// The ring's frames, in the session's scratch. One stereo frame per word:
/// left in the high half, right in the low half (the I2S word layout).
pub struct AudioRing(UnsafeCell<[u32; CAPACITY]>);
// SAFETY: single producer (the runner) and single consumer (the mixer);
// each slot is written before `WRITTEN` covers it and read before `READ`
// releases it.
unsafe impl Sync for AudioRing {}

impl AudioRing {
    pub const EMPTY: Self = AudioRing(UnsafeCell::new([0; CAPACITY]));
}

/// Frames written and read since the stream started; the ring holds
/// `WRITTEN - READ`.
static WRITTEN: AtomicU32 = AtomicU32::new(0);
static READ: AtomicU32 = AtomicU32::new(0);
/// The streaming session's ring; null when not streaming.
static RING: AtomicPtr<AudioRing> = AtomicPtr::new(core::ptr::null_mut());
/// Set by the mixer while it may read `RING`'s ring.
static MIXING: AtomicBool = AtomicBool::new(false);

/// Starts the stream from `ring`, empty: nothing queued earlier plays. The
/// session calls this before the runner gets the machine, and [`stop`]
/// before the scratch goes away.
#[no_panic]
pub(super) fn start(ring: &'static AudioRing) {
    stop();
    WRITTEN.store(0, Ordering::SeqCst);
    READ.store(0, Ordering::SeqCst);
    RING.store(core::ptr::from_ref(ring).cast_mut(), Ordering::SeqCst);
}

/// Ends the stream; returns once the mixer no longer reads the ring.
#[no_panic]
pub(super) fn stop() {
    RING.store(core::ptr::null_mut(), Ordering::SeqCst);
    while MIXING.load(Ordering::SeqCst) {
        core::hint::spin_loop();
    }
}

/// Queues one frame's `samples` (interleaved left, right) in `ring`, unless
/// the ring is already more than half a frame past `TARGET`: after a stall
/// the voice runs dry and refills to `TARGET` while the runner catches up,
/// and more would overflow and play late. A frame normally arrives with the
/// ring near `TARGET - 549 / 2`, leaving 17 ms for timing jitter. Frames
/// that do not fit are dropped.
#[no_panic]
pub(super) fn push(ring: &AudioRing, samples: &[i16]) {
    let written = WRITTEN.load(Ordering::Relaxed);
    let queued = written.wrapping_sub(READ.load(Ordering::Acquire));
    if queued >= TARGET + 549 / 2 {
        return;
    }
    let free = CAPACITY as u32 - queued;
    let (pairs, _) = samples.as_chunks::<2>();
    let mut count = 0;
    for &[left, right] in pairs.iter().take(free as usize) {
        let slot = written.wrapping_add(count) as usize % CAPACITY;
        // SAFETY: slots past `WRITTEN` are not read until it covers them.
        unsafe { (*ring.0.get())[slot] = u32::from(left as u16) << 16 | u32::from(right as u16) };
        count += 1;
    }
    WRITTEN.store(written.wrapping_add(count), Ordering::Release);
    super::diag::sound_overflow(pairs.len() as u32 - count);
}

/// The Game Boy stream as a mixer voice.
#[derive(Clone, Copy)]
pub struct GbVoice {
    /// Position between `previous` and `next`, 16.16.
    phase: u32,
    previous: u32,
    next: u32,
    /// Waiting for the ring to fill to `TARGET` before playing.
    filling: bool,
}

impl GbVoice {
    #[no_panic]
    pub const fn new() -> Self {
        GbVoice {
            phase: 0,
            previous: 0,
            next: 0,
            filling: true,
        }
    }

    #[no_panic]
    pub fn is_active(&self) -> bool {
        !RING.load(Ordering::Acquire).is_null()
    }

    /// Adds the stream to `words` at `volume` (0..=100).
    #[no_panic]
    pub fn mix_into(&mut self, words: &mut [u32], volume: u8) {
        MIXING.store(true, Ordering::SeqCst);
        let ring = RING.load(Ordering::SeqCst);
        // SAFETY: `stop` waits while `MIXING`, so a ring seen here stays
        // valid until `MIXING` clears.
        if let Some(ring) = unsafe { ring.as_ref() } {
            self.mix_from(ring, words, volume);
        } else {
            self.filling = true;
        }
        MIXING.store(false, Ordering::SeqCst);
    }

    #[no_panic]
    fn mix_from(&mut self, ring: &AudioRing, words: &mut [u32], volume: u8) {
        let read = READ.load(Ordering::Relaxed);
        let queued = WRITTEN.load(Ordering::Acquire).wrapping_sub(read);
        super::diag::sound_queued(queued);
        if self.filling {
            if queued < TARGET {
                return;
            }
            self.filling = false;
        }
        // Proportional correction toward `TARGET`, within 1%.
        let error = i64::from(queued) - i64::from(TARGET);
        let correction =
            (error * MAX_CORRECTION / i64::from(TARGET)).clamp(-MAX_CORRECTION, MAX_CORRECTION);
        let step = (i64::from(STEP) + correction) as u32;
        let volume = i32::from(volume.min(100));
        let mut taken = 0u32;
        for word in words {
            self.phase += step;
            while self.phase >= 1 << 16 {
                self.phase -= 1 << 16;
                if taken >= queued {
                    // Ran dry: hold the last frame and refill first.
                    self.filling = true;
                    super::diag::sound_dry();
                    break;
                }
                self.previous = self.next;
                // SAFETY: slots between `READ` and `WRITTEN` are filled.
                self.next =
                    unsafe { (*ring.0.get())[read.wrapping_add(taken) as usize % CAPACITY] };
                taken += 1;
            }
            let t = (self.phase >> 4) as i32;
            let lerp = |shift: u32| {
                let a = i32::from((self.previous >> shift) as u16 as i16);
                let b = i32::from((self.next >> shift) as u16 as i16);
                (a + (((b - a) * t) >> 12)) * volume / 100
            };
            let add = |current: u32, shift: u32, sample: i32| {
                let mixed =
                    (i32::from((current >> shift) as u16 as i16) + sample).clamp(-32768, 32767);
                u32::from(mixed as i16 as u16) << shift
            };
            *word = add(*word, 16, lerp(16)) | add(*word, 0, lerp(0));
            if self.filling {
                break;
            }
        }
        READ.store(read.wrapping_add(taken), Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn voice_waits_for_the_target_then_plays_the_stream() {
        let ring: &'static AudioRing =
            std::boxed::Box::leak(std::boxed::Box::new(AudioRing::EMPTY));
        start(ring);
        let mut voice = GbVoice::new();
        let mut words = [0u32; 64];
        voice.mix_into(&mut words, 100);
        assert!(words.iter().all(|&w| w == 0), "plays before the ring fills");
        let frame: std::vec::Vec<i16> = (0..TARGET * 2).map(|_| 1000).collect();
        push(ring, &frame);
        voice.mix_into(&mut words, 100);
        let last = words[63];
        assert_eq!((last >> 16) as u16 as i16, 1000);
        assert_eq!(last as u16 as i16, 1000);
        stop();
    }
}
