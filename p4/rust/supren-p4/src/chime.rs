/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Boot chime: a short rising arpeggio through the speaker, synthesized
//! with `supren-math` (the same no-libm math as the RP2350 firmware).

use embassy_executor::Spawner;
use log::{info, warn};
use platform_idf::audio::Audio;

/// The Game Boy core's output rate, so the emulator can reuse the driver.
const RATE: u32 = supren_gb::apu::AUDIO_SAMPLE_RATE as u32;
/// 10 ms of stereo frames per write.
const CHUNK: usize = (RATE as usize / 100) * 2;

pub fn spawn(spawner: Spawner) {
    match Audio::init(RATE) {
        Ok(audio) => spawner.spawn(chime(audio).unwrap()),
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
    let volume = crate::tasks::storage::read_cached(|cache| cache.global_settings.volume);
    if volume != 0 {
        audio.set_amp(true);
        play_chime(&mut audio, volume).await;
    }
    audio.set_amp(false);
    AUDIO_READY.signal(Some(audio));
}

async fn play_chime(audio: &mut Audio, volume: u8) {
    let notes_hz = [523.25f32, 659.25, 783.99, 1046.5];
    let note_ms = 140u32;
    let mut buf = [0i16; CHUNK];
    let start = platform_idf::now_us();
    for hz in notes_hz {
        let samples = RATE * note_ms / 1000;
        let step = 2.0 * core::f32::consts::PI * hz / RATE as f32;
        let mut n = 0u32;
        while n < samples {
            for frame in buf.chunks_exact_mut(2) {
                // Linear decay envelope so notes do not click.
                let env = 1.0 - (n as f32 / samples as f32);
                let v = supren_math::sin(step * n as f32) * env * (60.0 * f32::from(volume));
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
    info!("chime done in {} ms", platform_idf::now_us().wrapping_sub(start) / 1000);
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
pub const DISPLAY_HZ: f32 = 60.0;
/// One refresh, in microseconds: an emulator frame when the audio is silent.
pub const DISPLAY_FRAME_US: u64 = 16_667;

/// Emulator output with hardware mute and timed frames while the speaker is off.
pub struct EmulatorAudio {
    audio: Option<Audio>,
    amp_on: bool,
    ready: bool,
    dc: [i32; 2],
    primed: bool,
    gain: i32,
}

impl EmulatorAudio {
    pub fn new(audio: Option<Audio>) -> Self {
        Self { audio, amp_on: false, ready: false, dc: [0; 2], primed: false, gain: 0 }
    }

    pub fn pause(&mut self) {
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

    pub fn set_rate(&mut self, rate: u32) -> Result<(), platform_idf::board::EspError> {
        self.amp_on = false;
        self.primed = false;
        self.ready = false;
        self.gain = 0;
        if let Some(audio) = self.audio.as_mut() {
            audio.set_amp(false);
            audio.set_rate(rate)?;
            self.ready = true;
        }
        Ok(())
    }

    pub async fn play_frame(
        &mut self, samples: &mut [i16], frame_start: u64, frame_us: u64,
    ) -> Result<(), platform_idf::board::EspError> {
        let volume = crate::tasks::storage::read_cached(|cache| cache.global_settings.volume);
        if volume == 0 && self.amp_on {
            self.pause();
            info!("emulator audio: muted");
        }
        let audio = self.audio.as_mut().filter(|_| self.ready && volume != 0 && samples.len() >= 2);
        let Some(audio) = audio else {
            // A silent frame cannot wait on I2S, so keep time independently.
            let elapsed = platform_idf::now_us().wrapping_sub(frame_start);
            embassy_time::Timer::after_micros(frame_us.saturating_sub(elapsed).max(1)).await;
            return Ok(());
        };
        if !self.primed {
            self.dc = [i32::from(samples[0]) << 8, i32::from(samples[1]) << 8];
            self.primed = true;
        }
        filter_pcm(samples, &mut self.dc, volume, &mut self.gain);
        if let Err(error) = audio.write(samples).await {
            audio.set_amp(false);
            self.amp_on = false;
            self.ready = false;
            return Err(error);
        }
        if !self.amp_on {
            audio.set_amp(true);
            self.amp_on = true;
            info!("emulator audio: speaker enabled");
        }
        Ok(())
    }
}

/// Remove the mixer's DC bias and apply gain to interleaved stereo PCM.
fn filter_pcm(samples: &mut [i16], dc: &mut [i32; 2], volume: u8, gain: &mut i32) {
    let target = i32::from(volume) * 256;
    for (index, sample) in samples.iter_mut().enumerate() {
        let bias = &mut dc[index & 1];
        let input = i32::from(*sample) << 8;
        let ac = input - *bias;
        *bias += ac >> 9;
        if index & 1 == 0 {
            // Slew both channels together over several milliseconds.
            *gain += (target - *gain).clamp(-128, 128);
        }
        let scaled = (ac >> 8) * *gain / (100 * 256);
        *sample = scaled.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    }
}
