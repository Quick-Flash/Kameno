/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Boot chime: a short rising arpeggio through the speaker, synthesized
//! with `kameno-math`.

use embassy_executor::Spawner;
use log::{info, warn};
use platform::audio::Audio;

/// The Game Boy core's output rate, so the emulator can reuse the driver.
const RATE: u32 = kameno_gb::apu::AUDIO_SAMPLE_RATE as u32;
/// 10 ms of stereo frames per write.
const CHUNK: usize = (RATE as usize / 100) * 2;

pub fn spawn(spawner: Spawner) {
    match Audio::init(RATE) {
        Ok(audio) => crate::diagnostics::task_stats::spawn(spawner, "chime", chime(audio).unwrap()),
        Err(e) => {
            warn!("audio init failed: {:?}", e);
            AUDIO_READY.signal(None);
        }
    }
}

#[embassy_executor::task]
async fn chime(mut audio: Audio) {
    // SAFETY: the future holds only `Audio` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let volume = crate::settings::storage::read_cached(|cache| cache.global_settings.volume);
    if volume != 0 && option_env!("KAMENO_BENCH_MUTE").is_none() {
        audio.set_amp(true);
        play_chime(&mut audio, volume).await;
    }
    audio.set_amp(false);
    AUDIO_READY.signal(Some(audio));
}

async fn play_chime(audio: &mut Audio, volume: u8) {
    let notes_hz = [523.25f32, 659.25, 783.99, 1046.5];
    let note_ms = 140u32;
    // Not in the future: a task's is internal RAM that is never freed.
    let mut buf = alloc::vec![0i16; CHUNK];
    let start = platform::now_us();
    for hz in notes_hz {
        let samples = RATE * note_ms / 1000;
        let step = 2.0 * core::f32::consts::PI * hz / RATE as f32;
        let mut n = 0u32;
        while n < samples {
            for frame in buf.chunks_exact_mut(2) {
                // Linear decay envelope so notes do not click.
                let env = 1.0 - (n as f32 / samples as f32);
                let v = kameno_math::sin(step * n as f32) * env * (60.0 * f32::from(volume));
                let s = v as i16;
                frame[0] = s;
                frame[1] = s;
                n += 1;
            }
            if audio.write(&buf).await.is_err() {
                warn!("audio write failed");
                return;
            }
        }
    }
    buf.fill(0);
    for _ in 0..10 {
        let _ = audio.write(&buf).await;
    }
    info!("chime done in {} ms", platform::now_us().wrapping_sub(start) / 1000);
}

/// Report the speaker once boot initialization and the chime finish.
static AUDIO_READY: embassy_sync::signal::Signal<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    Option<Audio>,
> = embassy_sync::signal::Signal::new();

pub async fn take_audio() -> Option<Audio> {
    AUDIO_READY.wait().await
}

/// The panel's refresh rate (`board_crowpanel7/display.c`).
pub const DISPLAY_HZ: f32 = 60.007;
/// One refresh, in microseconds: an emulator frame when the audio is silent.
pub const DISPLAY_FRAME_US: u64 = 16_665;

/// Emulator output with hardware mute and timed frames while the speaker is off.
/// Audible gaps: writes that came after the queued audio had run out, and
/// their total length in microseconds (counted while the speaker plays).
pub static UNDERRUNS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
pub static UNDERRUN_US: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// The quietest a timer's alarm plays, percent.
const ALARM_VOLUME: i32 = 80;

/// More samples than one frame of any emulator, stretched.
const STRETCHED_MAX: usize = 4096;

pub struct EmulatorAudio {
    /// When the audio written so far finishes playing (µs), and the rate.
    queued_until: Option<u64>,
    rate: u32,
    /// Stretched audio for rate control (reused).
    stretched: alloc::vec::Vec<i16>,
    audio: Option<Audio>,
    amp_on: bool,
    ready: bool,
    frame_deadline: Option<u64>,
    dc: [i32; 2],
    primed: bool,
    gain: i32,
    /// The rate the hardware runs at: the game's, or the music's while a
    /// game waits.
    hw_rate: u32,
}

impl EmulatorAudio {
    pub fn new(audio: Option<Audio>) -> Self {
        // Allocated now, not in a game: it stays, and behind a ROM it would
        // split the memory that the next game's ROM needs in one piece.
        let stretched = alloc::vec::Vec::with_capacity(STRETCHED_MAX);
        Self { queued_until: None, rate: 32_768, stretched, audio, amp_on: false, ready: false, frame_deadline: None, dc: [0; 2], primed: false, gain: 0, hw_rate: 0 }
    }

    pub fn pause(&mut self) {
        self.frame_deadline = None;
        self.queued_until = None;
        if self.amp_on {
            if let Some(audio) = self.audio.as_mut() {
                audio.set_amp(false);
            }
            self.amp_on = false;
            self.primed = false;
            self.gain = 0;
        }
    }

    /// The audio rate that paces an emulator running at `native_fps` with
    /// `native_rate` samples a second at exactly the panel's 60 Hz: one new
    /// game frame per refresh, no repeated or dropped frames. The pitch moves
    /// by under half a percent.
    pub fn locked_rate(native_rate: u32, native_fps: f32) -> u32 {
        (native_rate as f32 * DISPLAY_HZ / native_fps) as u32
    }

    pub fn set_rate(&mut self, rate: u32) -> Result<(), platform::board::EspError> {
        self.frame_deadline = None;
        self.queued_until = None;
        self.rate = rate.max(1);
        self.amp_on = false;
        self.primed = false;
        self.ready = false;
        self.gain = 0;
        if let Some(audio) = self.audio.as_mut() {
            audio.set_amp(false);
            audio.set_rate(rate)?;
            self.hw_rate = rate;
            self.ready = true;
        }
        Ok(())
    }

    /// Play decoded music: interleaved stereo at `rate`, scaled by the
    /// volume setting. False if the speaker failed.
    pub async fn play_music(&mut self, pcm: &mut [i16], rate: u32) -> bool {
        let volume = i32::from(crate::settings::storage::read_cached(|cache| cache.global_settings.volume).min(100));
        self.play_at(pcm, rate, volume).await
    }

    /// A kitchen timer's alarm: like music, but never quieter than
    /// `ALARM_VOLUME` percent, so it is heard across the kitchen.
    pub async fn play_alarm(&mut self, pcm: &mut [i16], rate: u32) -> bool {
        let volume = i32::from(crate::settings::storage::read_cached(|cache| cache.global_settings.volume).min(100));
        self.play_at(pcm, rate, volume.max(ALARM_VOLUME)).await
    }

    async fn play_at(&mut self, pcm: &mut [i16], rate: u32, volume: i32) -> bool {
        let Some(audio) = self.audio.as_mut() else { return false };
        if self.hw_rate != rate {
            audio.set_amp(false);
            self.amp_on = false;
            if audio.set_rate(rate).is_err() {
                return false;
            }
            self.hw_rate = rate;
        }
        if volume == 0 {
            if self.amp_on {
                audio.set_amp(false);
                self.amp_on = false;
            }
            // Muted: keep time so the track still moves on.
            let us = (pcm.len() as u64 / 2) * 1_000_000 / u64::from(rate.max(1));
            embassy_time::Timer::after_micros(us).await;
            return true;
        }
        for sample in pcm.iter_mut() {
            *sample = (i32::from(*sample) * volume / 100) as i16;
        }
        if audio.write(pcm).await.is_err() {
            return false;
        }
        if !self.amp_on {
            audio.set_amp(true);
            self.amp_on = true;
        }
        true
    }

    /// Whether the game is slower than real time: the ring is less than three quarters full, or, muted, a frame came late.
    pub fn is_behind(&self) -> bool {
        let now = platform::now_us();
        match self.queued_until {
            Some(until) => {
                let ring_us = u64::from(platform::audio::Audio::RING_FRAMES) * 1_000_000 / u64::from(self.rate);
                until < now + ring_us * 3 / 4
            }
            None => self.frame_deadline.is_some_and(|deadline| deadline + 1_000 < now),
        }
    }

    pub async fn play_frame(
        &mut self, samples: &mut [i16], frame_start: u64, frame_us: u64,
    ) -> Result<(), platform::board::EspError> {
        self.play_frame_with_limit(samples, frame_start, frame_us, 10_000).await
    }

    /// Stretch PCM by up to max_ppm when the DMA queue runs low.
    /// Higher limits trade pitch accuracy for fewer gaps during slow frames.
    pub async fn play_frame_with_limit(
        &mut self, samples: &mut [i16], frame_start: u64, frame_us: u64, max_ppm: u64,
    ) -> Result<(), platform::board::EspError> {
        let stored_volume = crate::settings::storage::read_cached(|cache| cache.global_settings.volume);
        let volume = if option_env!("KAMENO_BENCH_PLAY").is_some() {
            if stored_volume == 0 { 5 } else { stored_volume.min(5) }
        } else if option_env!("KAMENO_BENCH_MUTE").is_some() {
            0
        } else {
            stored_volume
        };
        if volume == 0 && self.amp_on {
            self.pause();
            info!("emulator audio: muted");
        }
        // Music played while the game waited: back to the game's rate.
        if self.ready && self.hw_rate != self.rate {
            self.set_rate(self.rate)?;
        }
        // With the speaker on, the I2S clock paces emulation: each write
        // waits for room, so the DMA ring stays nearly full (about 58 ms) and
        // the emulator runs at exactly the rate the speaker plays. Pacing on a
        // timer as well would drift from that clock and slowly empty the
        // ring. Muted, the timer keeps the GBA frame rate.
        let base = self.frame_deadline
            .filter(|&last| frame_start <= last.saturating_add(frame_us))
            .unwrap_or(frame_start);
        let deadline = base.saturating_add(frame_us);
        self.frame_deadline = Some(deadline);
        if let Some(audio) = self.audio.as_mut().filter(|_| self.ready && volume != 0 && samples.len() >= 2) {
            if !self.primed {
                self.dc = [i32::from(samples[0]) << 8, i32::from(samples[1]) << 8];
                self.primed = true;
            }
            filter_pcm(samples, &mut self.dc, volume, &mut self.gain);
            let now = platform::now_us();
            if let Some(until) = self.queued_until
                && now > until + 1_000
            {
                use core::sync::atomic::Ordering::Relaxed;
                UNDERRUNS.fetch_add(1, Relaxed);
                UNDERRUN_US.fetch_add((now - until).min(u64::from(u32::MAX)) as u32, Relaxed);
            }
            let rate = u64::from(self.rate);
            // Use the DMA cursor, since a write that waited can finish
            // with a partial chunk and the silence filler can advance it.
            let level = if max_ppm == 10_000 {
                self.queued_until.map_or(0, |until| until.saturating_sub(now)) * rate / 1_000_000
            } else {
                u64::from(audio.queued_frames())
            };
            let low = u64::from(Audio::RING_FRAMES) * 7 / 10;
            let stretch_ppm = low.saturating_sub(level) * max_ppm / low;
            let samples: &[i16] = if stretch_ppm > 0 {
                stretch(samples, stretch_ppm as u32, &mut self.stretched);
                &self.stretched
            } else {
                samples
            };
            let duration = (samples.len() as u64 / 2) * 1_000_000 / rate;
            let waited = match audio.write(samples).await {
                Ok(waited) => waited,
                Err(error) => {
                    audio.set_amp(false);
                    self.amp_on = false;
                    self.ready = false;
                    return Err(error);
                }
            };
            // A game slower than real time never waits here: let the core's
            // other tasks run, and show the watchdog that it is alive.
            if !waited {
                embassy_futures::yield_now().await;
            }
            // A write that waited left the ring full; otherwise add this
            // frame to what was queued (the gap detector's estimate).
            let after = platform::now_us();
            self.queued_until = Some(if waited {
                after + u64::from(platform::audio::Audio::RING_FRAMES) * 1_000_000 / rate
            } else {
                self.queued_until.unwrap_or(now).max(now) + duration
            });
            if !self.amp_on {
                audio.set_amp(true);
                self.amp_on = true;
                info!("emulator audio: speaker enabled at {}%", volume);
            }
            self.frame_deadline = Some(after);
            return Ok(());
        }
        embassy_time::Timer::at(embassy_time::Instant::from_micros(deadline)).await;
        Ok(())
    }
}

/// Interleaved stereo `input` lengthened by `ppm` parts per million
/// (linear interpolation) into `output`.
fn stretch(input: &[i16], ppm: u32, output: &mut alloc::vec::Vec<i16>) {
    let frames = input.len() / 2;
    let extra = (frames as u64 * u64::from(ppm)).div_ceil(1_000_000);
    let out_frames = frames + extra as usize;
    output.clear();
    if frames < 2 {
        output.extend_from_slice(input);
        return;
    }
    // Source position per output frame in 16.16 fixed point.
    let step = ((frames - 1) << 16) / (out_frames - 1).max(1);
    output.resize(out_frames * 2, 0);
    let mut pos = 0;
    for frame in output.chunks_exact_mut(2) {
        let index = (pos >> 16) * 2;
        let frac = ((pos & 0xffff) >> 1) as i32;
        let Some(pair) = input.get(index..index + 4) else {
            frame.copy_from_slice(&input[frames * 2 - 2..frames * 2]);
            break;
        };
        for channel in 0..2 {
            let a = i32::from(pair[channel]);
            let b = i32::from(pair[channel + 2]);
            frame[channel] = (a + ((b - a) * frac >> 15)) as i16;
        }
        pos += step;
    }
}

/// Remove the mixer's DC bias and apply gain to interleaved stereo PCM.
fn filter_pcm(samples: &mut [i16], dc: &mut [i32; 2], volume: u8, gain: &mut i32) {
    let target = i32::from(volume) * 256;
    for frame in samples.chunks_mut(2) {
        *gain += (target - *gain).clamp(-128, 128);
        for (sample, bias) in frame.iter_mut().zip(dc.iter_mut()) {
            let ac = (i32::from(*sample) << 8) - *bias;
            *bias += ac >> 9;
            let scaled = (ac >> 8) * *gain / (100 * 256);
            *sample = scaled.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        }
    }
}
