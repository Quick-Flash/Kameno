/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ADS7830 8-channel, 8-bit I2C ADC.

use embedded_hal_async::i2c::I2c;
use supren_no_panic::{no_panic, panic_unproven};

/// A1/A0 pick one of these four addresses.
pub const ADDRESSES: [u8; 4] = [0x48, 0x49, 0x4A, 0x4B];
/// Internal reference. One LSB is `REFERENCE_MV / 256`.
pub const REFERENCE_MV: u32 = 2500;

/// Single-ended command byte. Channel select bits are interleaved
/// (CH1 = 0b100, not 0b001). PD = 0b11 keeps the internal reference and
/// ADC powered between conversions, so the reference never re-settles.
#[no_panic]
pub const fn command(channel: u8) -> u8 {
    let select = ((channel >> 1) | ((channel & 1) << 2)) & 7;
    0x80 | (select << 4) | 0x0C
}

/// Converts `channel` and returns the 8-bit code.
#[panic_unproven(
    reason = "async state machine; awaits hardware or timer futures outside driver proof"
)]
pub async fn read<I: I2c>(i2c: &mut I, address: u8, channel: u8) -> Result<u8, I::Error> {
    let mut code = [0u8];
    i2c.write_read(address, &[command(channel)], &mut code)
        .await?;
    let [code] = code;
    Ok(code)
}
