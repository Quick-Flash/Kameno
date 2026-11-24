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
        Err(e) => warn!("audio init failed: {:?}", e),
    }
}

#[embassy_executor::task]
async fn chime(mut audio: Audio) {
    // SAFETY: the future holds only `Audio` (Send) and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    audio.set_amp(true);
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
                let v = supren_math::sin(step * n as f32) * env * 6000.0;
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
    // Hand the speaker on (to the emulator); amplifier stays on.
    AUDIO.lock(|a| *a.borrow_mut() = Some(audio));
    AUDIO_READY.signal(());
}

/// The speaker, once the chime is done with it.
pub static AUDIO: embassy_sync::blocking_mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    core::cell::RefCell<Option<Audio>>,
> = embassy_sync::blocking_mutex::Mutex::new(core::cell::RefCell::new(None));
pub static AUDIO_READY: embassy_sync::signal::Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, ()> =
    embassy_sync::signal::Signal::new();

/// Take the speaker, waiting for the chime to finish.
pub async fn take_audio() -> Audio {
    loop {
        if let Some(a) = AUDIO.lock(|a| a.borrow_mut().take()) {
            return a;
        }
        AUDIO_READY.wait().await;
    }
}
