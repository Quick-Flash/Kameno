/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Internal RAM shared by the running game. The frame runs one game at a
//! time, so the emulators' hot state takes turns in one region of fast
//! internal SRAM instead of each keeping its own.
//!
//! Only the emulator task uses the region, for one machine at a time: a
//! machine is dropped before the next one is placed (see `sd_probe`).

use core::cell::UnsafeCell;
use core::mem::{MaybeUninit, align_of, size_of};

use kameno_gba::IWRAM_WORDS;

const fn max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// The largest user: the Game Boy machine, the NES machine, or the GBA's
/// internal work RAM.
const SIZE: usize = max(
    max(crate::gameboy::MACHINE_BYTES, crate::nes::MACHINE_BYTES),
    size_of::<[u32; IWRAM_WORDS]>(),
);
const ALIGN: usize = 16;

#[repr(C, align(16))]
struct Region(UnsafeCell<MaybeUninit<[u8; SIZE]>>);

// SAFETY: one task uses the region at a time (see the module notes).
unsafe impl Sync for Region {}

// In the RAM the second-stage boot loader ran from (60 KiB, free once the
// app runs): internal RAM like the rest, and it needs no zeroing.
#[unsafe(link_section = ".dram2_uninit")]
static REGION: Region = Region(UnsafeCell::new(MaybeUninit::uninit()));

/// The session region as storage for a `T`.
///
/// # Safety
/// The caller is the emulator task, and no other value lives in the region
/// while it uses the pointer.
pub unsafe fn slot<T>() -> *mut MaybeUninit<T> {
    const {
        assert!(size_of::<T>() <= SIZE);
        assert!(align_of::<T>() <= ALIGN);
    }
    REGION.0.get().cast()
}

/// The GBA's internal work RAM, in the session region.
pub struct GbaIwram(&'static mut [u32; IWRAM_WORDS]);

impl GbaIwram {
    /// # Safety
    /// As for [`slot`]; the GBA machine owning this must be dropped before
    /// the region is used for anything else.
    pub unsafe fn take() -> Self {
        // SAFETY: per the caller; zeroing makes every word initialized.
        unsafe {
            let words = slot::<[u32; IWRAM_WORDS]>();
            words.write_bytes(0, 1);
            Self((*words).assume_init_mut())
        }
    }
}

impl AsRef<[u32; IWRAM_WORDS]> for GbaIwram {
    fn as_ref(&self) -> &[u32; IWRAM_WORDS] {
        self.0
    }
}

impl AsMut<[u32; IWRAM_WORDS]> for GbaIwram {
    fn as_mut(&mut self) -> &mut [u32; IWRAM_WORDS] {
        self.0
    }
}
