/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session RAM code: hot functions of games that never run at the same time
//! share one RAM region.
//!
//! A function joins a game's image with
//! `#[cfg_attr(target_os = "none", unsafe(link_section = ".<game>_ramfunc"))]`
//! (`.gb_ramfunc`, `.nes_ramfunc`, `.drone_ramfunc`). `memory.x` links every
//! image to run at the same RAM address (an `OVERLAY`) and keeps each one in
//! flash; the session calls [`load`] before running any of it. Code that runs
//! outside its session (menus, tasks, interrupts) stays in `.data.ramfunc`,
//! which is resident.

use supren_no_panic::no_panic;

/// A game with a RAM code image.
#[derive(Clone, Copy)]
pub enum RamCode {
    Gb,
    Nes,
    Drone,
}

/// Copies `code`'s image into the shared region. Call at session start,
/// before the session runs any of its RAM code; the previous image is gone
/// afterwards.
#[cfg(target_os = "none")]
#[no_panic]
pub fn load(code: RamCode) {
    unsafe extern "C" {
        static __gb_code_start: u8;
        static __gb_code_end: u8;
        static __gb_code_load: u8;
        static __nes_code_start: u8;
        static __nes_code_end: u8;
        static __nes_code_load: u8;
        static __drone_code_start: u8;
        static __drone_code_end: u8;
        static __drone_code_load: u8;
    }
    let (start, end, image) = match code {
        RamCode::Gb => (
            &raw const __gb_code_start,
            &raw const __gb_code_end,
            &raw const __gb_code_load,
        ),
        RamCode::Nes => (
            &raw const __nes_code_start,
            &raw const __nes_code_end,
            &raw const __nes_code_load,
        ),
        RamCode::Drone => (
            &raw const __drone_code_start,
            &raw const __drone_code_end,
            &raw const __drone_code_load,
        ),
    };
    let len = (end as usize).wrapping_sub(start as usize);
    // SAFETY: memory.x links the image to run at `start..end` in the
    // overlay region, which holds nothing else, and keeps its bytes at
    // `image` in flash. No other session's RAM code is running: sessions are
    // exclusive and this one has not started. The barriers make the new
    // code visible to instruction fetch.
    unsafe {
        core::ptr::copy_nonoverlapping(image, start.cast_mut(), len);
        core::arch::asm!("dsb", "isb");
    }
}

/// The host runs the code where it was compiled.
#[cfg(not(target_os = "none"))]
#[no_panic]
pub fn load(_code: RamCode) {}
