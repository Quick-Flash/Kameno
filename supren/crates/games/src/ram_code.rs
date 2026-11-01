/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session RAM code: hot functions of games that never run at the same time
//! share one RAM region.
//!
//! A function joins a game's image with
//! `#[cfg_attr(target_os = "none", unsafe(link_section = ".<game>_ramfunc"))]`
//! (`.gb_ramfunc`, `.nes_ramfunc`, `.drone_ramfunc`, `.pico8_ramfunc`).
//! `memory.x` links every image to run at the same RAM address (an
//! `OVERLAY`) and keeps each one in flash; a game names its image in
//! `GamePlugin::RAM_CODE`, and [`load`] copies it in before the session.
//! Code that runs outside its session (menus, tasks, interrupts) stays in
//! `.data.ramfunc`, which is resident. See docs/ram-code.md.

use supren_no_panic::no_panic;

macro_rules! images {
    ($($image:ident => $start:ident, $end:ident, $load:ident;)*) => {
        /// A RAM code image: one game's, or one shared by several games.
        #[derive(Clone, Copy)]
        pub enum RamCode {
            $($image,)*
        }

        /// Copies `code`'s image into the shared region. Called before a
        /// session starts (`GamePlugin::initialize_session`), before it runs
        /// any of its RAM code; the previous image is gone afterwards.
        #[cfg(target_os = "none")]
        #[no_panic]
        pub fn load(code: RamCode) {
            unsafe extern "C" {
                $(static $start: u8; static $end: u8; static $load: u8;)*
            }
            let (start, end, image) = match code {
                $(RamCode::$image => (&raw const $start, &raw const $end, &raw const $load),)*
            };
            let len = (end as usize).wrapping_sub(start as usize);
            // SAFETY: memory.x links the image to run at `start..end` in the
            // overlay region, which holds nothing else, and keeps its bytes
            // at `image` in flash. No other session's RAM code is running:
            // sessions are exclusive and this one has not started. The
            // barriers make the new code visible to instruction fetch.
            unsafe {
                core::ptr::copy_nonoverlapping(image, start.cast_mut(), len);
                core::arch::asm!("dsb", "isb");
            }
        }
    };
}

images! {
    Gb => __gb_code_start, __gb_code_end, __gb_code_load;
    Nes => __nes_code_start, __nes_code_end, __nes_code_load;
    Drone => __drone_code_start, __drone_code_end, __drone_code_load;
    Pico8 => __pico8_code_start, __pico8_code_end, __pico8_code_load;
}

/// The host runs the code where it was compiled.
#[cfg(not(target_os = "none"))]
#[no_panic]
pub fn load(_code: RamCode) {}
