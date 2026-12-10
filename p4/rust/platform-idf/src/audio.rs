/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Speaker output: 16-bit interleaved stereo PCM to the board's I2S DAC or
//! amplifier. `write` awaits DMA space instead of blocking a worker.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

use crate::board::EspError;

unsafe extern "C" {
    fn supren_audio_init(sample_rate: u32) -> i32;
    fn supren_audio_amp(on: u32) -> i32;
    fn supren_audio_set_rate(sample_rate: u32) -> i32;
    fn supren_audio_write(stereo: *const i16, bytes: u32) -> i32;
}

static TX_READY: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Called by the board driver when a DMA buffer has been sent (ISR).
#[unsafe(no_mangle)]
extern "C" fn supren_audio_tx_ready() {
    TX_READY.signal(());
}

pub struct Audio(());

impl Audio {
    pub fn init(sample_rate: u32) -> Result<Self, EspError> {
        // SAFETY: plain driver call.
        let err = unsafe { supren_audio_init(sample_rate) };
        if err == 0 { Ok(Self(())) } else { Err(EspError(err)) }
    }

    pub fn set_rate(&mut self, sample_rate: u32) -> Result<(), EspError> {
        // SAFETY: plain driver call.
        let err = unsafe { supren_audio_set_rate(sample_rate) };
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }

    pub fn set_amp(&mut self, on: bool) {
        // SAFETY: plain driver call.
        unsafe { supren_audio_amp(u32::from(on)) };
    }

    /// Frames the DMA ring holds when full (8 descriptors of 240 frames,
    /// see the board driver).
    pub const RING_FRAMES: u32 = 8 * 240;

    /// Queue all of `frames` (interleaved L/R), awaiting DMA space. Returns
    /// whether it had to wait, which means the ring is now full.
    pub async fn write(&mut self, mut frames: &[i16]) -> Result<bool, EspError> {
        let mut waited = false;
        while !frames.is_empty() {
            TX_READY.reset();
            // SAFETY: pointer and byte length describe `frames`.
            let n = unsafe { supren_audio_write(frames.as_ptr(), (frames.len() * 2) as u32) };
            if n < 0 {
                return Err(EspError(-n));
            }
            frames = frames.get(n as usize / 2..).unwrap_or(&[]);
            if !frames.is_empty() {
                waited = true;
                // ESP-IDF calls on_sent before publishing the freed buffer.
                // On the other core a retry can beat that publication.
                let _ = embassy_time::with_timeout(
                    embassy_time::Duration::from_millis(1), TX_READY.wait(),
                ).await;
            }
        }
        Ok(waited)
    }
}
