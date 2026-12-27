/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A scripted player for measuring a cart in play rather than on its title
//! screen: it presses O to start, then runs, jumps and dashes in a rhythm,
//! turning around every eight seconds.

/// Buttons held on `frame`. Bits: left 1, right 2, up 4, down 8, O 16, X 32.
pub fn buttons(frame: u32) -> u8 {
    if frame < 90 {
        return if (60..64).contains(&frame) { 16 } else { 0 };
    }
    let t = frame % 48;
    let direction = if (frame / 240) % 2 == 0 { 2 } else { 1 };
    let jump = if t < 10 { 16 } else { 0 };
    let dash = if (14..17).contains(&t) && frame % 96 < 48 { 32 | 4 } else { 0 };
    direction | jump | dash
}
