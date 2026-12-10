/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: speaker output (PLAN.md step 8).

use core::sync::atomic::{AtomicBool, Ordering};

use crate::board::EspError;

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

/// Never constructed yet.
pub struct Audio(());

impl Audio {
    pub fn init(_sample_rate: u32) -> Result<Self, EspError> {
        static WARNED: AtomicBool = AtomicBool::new(false);
        if !WARNED.swap(true, Ordering::Relaxed) {
            log::warn!("audio: not implemented yet (PLAN.md step 8)");
        }
        Err(NOT_SUPPORTED)
    }

    pub fn set_rate(&mut self, _sample_rate: u32) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }

    pub fn set_amp(&mut self, _on: bool) {}

    /// Frames the DMA ring holds when full.
    pub const RING_FRAMES: u32 = 8 * 240;

    /// Queue all of `frames` (interleaved L/R). Returns whether it had to
    /// wait.
    pub async fn write(&mut self, _frames: &[i16]) -> Result<bool, EspError> {
        Err(NOT_SUPPORTED)
    }
}
