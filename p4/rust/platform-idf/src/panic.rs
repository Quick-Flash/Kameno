/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rust panics print their message, then enter ESP-IDF's panic handler
//! (`abort()`), which prints a backtrace and reboots.

#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    let mut message = [0u8; 256];
    let mut len = 0;
    crate::logger::format(format_args!("{info}"), |bytes| {
        let n = bytes.len().min(message.len());
        if let (Some(dst), Some(src)) = (message.get_mut(..n), bytes.get(..n)) {
            dst.copy_from_slice(src);
            len = n;
        }
    });
    // SAFETY: pointer and length describe the initialized prefix.
    unsafe { crate::ffi::supren_abort(message.as_ptr(), len) }
}
