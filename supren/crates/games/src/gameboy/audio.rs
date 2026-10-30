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

#[cfg(test)]
extern crate std;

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

/// The ring's frames, in the session's scratch. One stereo frame per word:
/// left in the high half, right in the low half (the I2S word layout).
pub struct AudioRing(UnsafeCell<[u32; CAPACITY]>);
// SAFETY: single producer (the runner) and single consumer (the mixer);
// each slot is written before `WRITTEN` covers it and read before `READ`
// releases it.
unsafe impl Sync for AudioRing {}

impl AudioRing {
    // A template for initializing fresh rings; never shared itself.
    #[allow(clippy::declare_interior_mutable_const)]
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

#[cfg(test)]
pub(crate) static TEST_AUDIO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn test_counts() -> (u32, u32) {
    (
        WRITTEN.load(Ordering::Acquire),
        READ.load(Ordering::Acquire),
    )
}

/// Starts the stream from `ring`, empty: nothing queued earlier plays. The
/// session calls this before the runner gets the machine, and [`stop`]
/// before the scratch goes away.
#[no_panic]
pub(crate) fn start(ring: &'static AudioRing) {
    stop();
    WRITTEN.store(0, Ordering::SeqCst);
    READ.store(0, Ordering::SeqCst);
    RING.store(core::ptr::from_ref(ring).cast_mut(), Ordering::SeqCst);
}

/// Ends the stream; returns once the mixer no longer reads the ring.
#[no_panic]
pub(crate) fn stop() {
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

/// Queues NES mono samples (unsigned mixed APU levels, silence at zero) at
/// 44.1 kHz. `dc_q16` belongs to the active cartridge and tracks slow bias;
/// high-pass conversion centers the signal before duplicating it to stereo.
#[no_panic]
pub(crate) fn push_nes(ring: &AudioRing, samples: &[u8], dc_q16: &mut i32) {
    let written = WRITTEN.load(Ordering::Relaxed);
    let queued = written.wrapping_sub(READ.load(Ordering::Acquire));
    if queued >= TARGET + 441 / 2 {
        crate::nes::diag::sound_overflow(samples.len() as u32);
        return;
    }
    let free = (CAPACITY as u32 - queued) as usize;
    let count = samples.len().min(free);
    for (i, &sample) in samples.iter().take(count).enumerate() {
        let pcm = nes_pcm(sample, dc_q16);
        let word = u32::from(pcm as u16);
        let slot = written.wrapping_add(i as u32) as usize % CAPACITY;
        // SAFETY: slots past WRITTEN are not read until publication.
        unsafe { (*ring.0.get())[slot] = word << 16 | word };
    }
    WRITTEN.store(written.wrapping_add(count as u32), Ordering::Release);
    crate::nes::diag::sound_overflow(samples.len().saturating_sub(count) as u32);
}

#[inline(always)]
#[no_panic]
fn nes_pcm(sample: u8, dc_q16: &mut i32) -> i16 {
    let high_pass = (i32::from(sample) << 16) - *dc_q16;
    *dc_q16 += high_pass >> 9;
    (high_pass >> 9).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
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
    /// Input samples per 44.1 kHz output sample in 16.16 fixed point.
    source_step: u32,
}

impl GbVoice {
    #[no_panic]
    pub const fn new() -> Self {
        GbVoice {
            phase: 0,
            previous: 0,
            next: 0,
            filling: true,
            source_step: STEP,
        }
    }

    /// Voice for NES APU samples already produced at the 44.1 kHz output rate.
    #[no_panic]
    pub const fn new_nes() -> Self {
        GbVoice {
            phase: 0,
            previous: 0,
            next: 0,
            filling: true,
            source_step: 1 << 16,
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
        if self.source_step == 1 << 16 {
            crate::nes::diag::sound_queued(queued);
        } else {
            super::diag::sound_queued(queued);
        }
        if self.filling {
            if queued < TARGET {
                return;
            }
            self.filling = false;
        }
        // Proportional correction toward `TARGET`, within 1%.
        let error = i64::from(queued) - i64::from(TARGET);
        let max_correction = i64::from(self.source_step / 100);
        let correction =
            (error * max_correction / i64::from(TARGET)).clamp(-max_correction, max_correction);
        let step = (i64::from(self.source_step) + correction) as u32;
        let volume = i32::from(volume.min(100));
        let mut taken = 0u32;
        for word in words {
            self.phase += step;
            while self.phase >= 1 << 16 {
                self.phase -= 1 << 16;
                if taken >= queued {
                    // Ran dry: hold the last frame and refill first.
                    self.filling = true;
                    if self.source_step == 1 << 16 {
                        crate::nes::diag::sound_dry();
                    } else {
                        super::diag::sound_dry();
                    }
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

impl Default for GbVoice {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use supren_nes::{
        cartridge::Region,
        instance::{Host, HostContext, Nes},
    };

    const DAC_BLOCK_FRAMES: usize = 64;
    const NTSC_FRAME_RATE_MILLIHZ: u64 = 60_099;
    const PAL_FRAME_RATE_MILLIHZ: u64 = 50_007;
    const BENCH_SECONDS: usize = 10 * 60;

    struct ToneHost {
        rom: std::vec::Vec<u8>,
        samples: [u8; 882],
        samples_len: usize,
    }

    impl ToneHost {
        fn new(region: Region) -> Self {
            let mut rom = std::vec![0; 16 + 16 * 1024];
            rom[..4].copy_from_slice(b"NES\x1a");
            rom[4] = 1;
            rom[9] = u8::from(region == Region::Pal);

            // NROM program enables pulse 1 at fixed volume and leaves it
            // running. Reset/NMI/IRQ vectors all point to $8000.
            let program = [
                0x78, 0xd8, 0xa2, 0xff, 0x9a, 0xa9, 0x01, 0x8d, 0x15, 0x40, 0xa9, 0xbf, 0x8d, 0x00,
                0x40, 0xa9, 0x08, 0x8d, 0x01, 0x40, 0xa9, 0x40, 0x8d, 0x02, 0x40, 0xa9, 0x08, 0x8d,
                0x03, 0x40, 0x4c, 0x1e, 0x80,
            ];
            rom[16..16 + program.len()].copy_from_slice(&program);
            for vector in [0x3ffa, 0x3ffc, 0x3ffe] {
                rom[16 + vector] = 0x00;
                rom[16 + vector + 1] = 0x80;
            }
            Self {
                rom,
                samples: [0; 882],
                samples_len: 0,
            }
        }
    }

    impl Host for ToneHost {
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn rom_read(&mut self, offset: u32) -> u8 {
            self.rom.get(offset as usize).copied().unwrap_or(0xff)
        }
        fn prg_ram_len(&self) -> u32 {
            8192
        }
        fn prg_ram_read(&mut self, _offset: u16) -> u8 {
            0
        }
        fn prg_ram_write(&mut self, _offset: u16, _value: u8) {}
        fn chr_ram_len(&self) -> u32 {
            8192
        }
        fn chr_ram_read(&mut self, _offset: u32) -> u8 {
            0
        }
        fn chr_ram_write(&mut self, _offset: u32, _value: u8) {}
        fn draw_line(&mut self, _y: u16, _indices: &[u8; 256], _mask: u8) {}
        fn audio(&mut self, samples: &[u8]) {
            assert!(samples.len() <= self.samples.len());
            self.samples[..samples.len()].copy_from_slice(samples);
            self.samples_len = samples.len();
        }
    }

    fn long_nes_audio_mix(region: Region) {
        let frame_rate_millihz = match region {
            Region::Ntsc => NTSC_FRAME_RATE_MILLIHZ,
            Region::Pal => PAL_FRAME_RATE_MILLIHZ,
        };
        let apu_samples_per_frame = match region {
            Region::Ntsc => 735,
            Region::Pal => 882,
        };
        let total_frames = (BENCH_SECONDS as u64 * frame_rate_millihz).div_ceil(1000);
        let ring: &'static AudioRing =
            std::boxed::Box::leak(std::boxed::Box::new(AudioRing::EMPTY));
        start(ring);

        let context = HostContext::new(ToneHost::new(region));
        let mut slot = core::mem::MaybeUninit::<Nes<'_, ToneHost>>::uninit();
        let vm = unsafe { Nes::init_in_place(&mut slot, &context) }.unwrap();
        assert_eq!(
            vm.context().timing.frame_rate,
            match region {
                Region::Ntsc => 60,
                Region::Pal => 50,
            }
        );

        let mut voice = GbVoice::new_nes();
        let mut dc_q16 = 0;
        let mut dac = [0u32; DAC_BLOCK_FRAMES];
        let mut samples_produced = 0u64;
        let mut dac_samples_requested = 0u64;
        let mut dac_remainder = 0u64;
        let mut peak_queued = 0u32;
        let mut started = false;
        let mut audible = false;

        for frame in 0..total_frames {
            vm.run_frame();
            let (_, mut host) = vm.context_and_host();
            let count = host.samples_len;
            assert_eq!(count, apu_samples_per_frame, "{region:?} frame {frame}");
            let samples = &host.samples[..count];
            assert!(samples.iter().any(|&sample| sample != 0));

            let before = WRITTEN.load(Ordering::Acquire);
            push_nes(ring, samples, &mut dc_q16);
            let after = WRITTEN.load(Ordering::Acquire);
            assert_eq!(
                after.wrapping_sub(before),
                count as u32,
                "dropped APU samples"
            );
            samples_produced += count as u64;
            host.samples_len = 0;

            let queued = after.wrapping_sub(READ.load(Ordering::Acquire));
            peak_queued = peak_queued.max(queued);
            assert!(queued <= CAPACITY as u32, "ring exceeded capacity");

            // Frame output uses the APU's integer 735/882 samples. Advance
            // simulated DAC by the native preferred frame rate, carrying
            // fractional samples across frames instead of forcing 60/50 Hz.
            dac_remainder += 44_100_000;
            let dac_this_frame = dac_remainder / frame_rate_millihz;
            dac_remainder %= frame_rate_millihz;
            dac_samples_requested += dac_this_frame;
            let mut remaining = dac_this_frame as usize;
            while remaining != 0 {
                let block = remaining.min(DAC_BLOCK_FRAMES);
                dac[..block].fill(0);
                voice.mix_into(&mut dac[..block], 100);
                audible |= dac[..block].iter().any(|&word| word != 0);
                remaining -= block;

                if !voice.filling {
                    started = true;
                } else if started {
                    panic!("{region:?} voice refilled after initial prebuffer at frame {frame}");
                }
            }
        }

        let written = WRITTEN.load(Ordering::Acquire);
        let read = READ.load(Ordering::Acquire);
        assert!(total_frames * 1000 >= BENCH_SECONDS as u64 * frame_rate_millihz);
        assert!((total_frames - 1) * 1000 < BENCH_SECONDS as u64 * frame_rate_millihz);
        assert_eq!(
            samples_produced,
            total_frames * apu_samples_per_frame as u64
        );
        assert_eq!(
            written as u64, samples_produced,
            "APU output not fully queued"
        );
        assert!(dac_samples_requested > (BENCH_SECONDS * 44_100) as u64 - 1);
        assert_eq!(
            dac_samples_requested,
            total_frames * 44_100_000 / frame_rate_millihz
        );
        assert!(started, "voice never left initial prebuffer");
        assert!(!voice.filling, "voice ended in refill state");
        assert!(audible, "tone did not reach simulated DAC");
        assert!(peak_queued <= CAPACITY as u32);
        let queued = written.wrapping_sub(read);
        assert!(queued <= CAPACITY as u32);
        assert_eq!(samples_produced, read as u64 + queued as u64);
        stop();
    }

    #[test]
    fn voice_waits_for_the_target_then_plays_the_stream() {
        let _audio_guard = TEST_AUDIO_LOCK.lock().unwrap();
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

        let mut dc = 0;
        assert_eq!(nes_pcm(0, &mut dc), 0);
        for _ in 0..20_000 {
            let _ = nes_pcm(128, &mut dc);
        }
        assert_eq!(nes_pcm(128, &mut dc), 0, "steady DC must be silent");

        let mut waveform_dc = 0;
        let low = nes_pcm(32, &mut waveform_dc);
        let high = nes_pcm(224, &mut waveform_dc);
        assert!(low != 0 || high != 0, "AC signal must remain audible");

        assert_eq!(GbVoice::new().source_step, STEP);
        assert_eq!(GbVoice::new_nes().source_step, 1 << 16);

        let mut dc = 0;
        start(ring);
        push_nes(ring, &[0, 128, 0], &mut dc);
        let written = WRITTEN.load(Ordering::Acquire);
        assert_eq!(written, 3);
        let queued = unsafe { &*ring.0.get() };
        for word in &queued[..written as usize] {
            assert_eq!((*word >> 16) as u16, *word as u16);
        }
        assert!(queued[1] != 0 || queued[2] != 0);
        stop();

        long_nes_audio_mix(Region::Ntsc);
        long_nes_audio_mix(Region::Pal);
    }
}
