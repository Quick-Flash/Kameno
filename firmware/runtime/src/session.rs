/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Internal RAM shared by the running game. The frame runs one game at a
//! time, so the emulators' hot state takes turns in one region of fast
//! internal SRAM instead of each keeping its own.
//!
//! Only the emulator task uses the region, for one machine at a time: a
//! machine is dropped before the next one is placed (see `games`).

use alloc::boxed::Box;
use core::cell::UnsafeCell;
use core::mem::{MaybeUninit, align_of, size_of};

use kameno_gba::IWRAM_WORDS;
use kameno_snes::Painter;
use kameno_snes::ppu::VramWords;

use crate::storage::files::GameSystem;

const fn max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// The largest user: the Game Boy machine, the NES machine, the GBA's
/// internal work RAM, or the SNES's painter.
const SIZE: usize = max(
    max(crate::games::gameboy::MACHINE_BYTES, crate::games::nes::MACHINE_BYTES),
    max(size_of::<[u32; IWRAM_WORDS]>(), size_of::<Painter>()),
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

/// How much internal RAM is reserved for PS1 initialized C statics (reloaded on each launch).
/// With `CODE_IN_PSRAM` + 512 KB L2 cache, emulator code runs directly from 250 MHz PSRAM.
const CODE_BYTES: usize = 4 * 1024;

/// Where PS1 initialized statics live: main/overlay.x links `.overlay.ps1` for this address.
#[repr(C, align(64))]
struct Code(UnsafeCell<[u8; CODE_BYTES]>);

// SAFETY: only `load_code` writes it, while no emulator runs.
unsafe impl Sync for Code {}

#[unsafe(export_name = "kameno_overlay_area")]
static CODE: Code = Code(UnsafeCell::new([0; CODE_BYTES]));

/// Reloads per-game initialized statics (PS1 C `.data`). Other emulators run
/// directly from 250 MHz PSRAM cached by the 512 KB L2 cache.
///
/// # Safety
/// The caller is the emulator task, and has no machine.
pub unsafe fn load_code(system: GameSystem) {
    #[cfg(feature = "ps1")]
    if system == GameSystem::Ps1 {
        unsafe extern "C" {
            static kameno_overlay_ps1: u8;
            static kameno_overlay_ps1_end: u8;
        }
        // SAFETY: per the caller, no PS1 machine runs.
        unsafe { load_at(0, &raw const kameno_overlay_ps1, &raw const kameno_overlay_ps1_end) };
    }
    #[cfg(not(feature = "ps1"))]
    let _ = system;
}

/// Copies code that is in flash from `start` to `end`.
///
/// # Safety
/// Nothing runs from the part of [`CODE`] behind `offset`.
unsafe fn load_at(offset: usize, start: *const u8, end: *const u8) {
    let len = (end as usize - start as usize).min(CODE_BYTES - offset);
    // SAFETY: `len` bytes are in flash, and fit behind `offset`.
    unsafe {
        let to = CODE.0.get().cast::<u8>().add(offset);
        core::ptr::copy_nonoverlapping(start, to, len);
        platform::code::publish(to, len);
    }
}

/// The SNES's painter in internal RAM: itself in the session region, and its video memory behind the code,
/// if that place is free.
pub struct FastPainter {
    painter: &'static mut Painter,
    /// The video memory that it had, if it has the fast one.
    slow: Option<Box<VramWords>>,
}

impl FastPainter {
    /// # Safety
    /// As for [`slot`], with the code of the SNES loaded; this must be dropped before another machine is
    /// placed or the code of another emulator is loaded. With `move_vram`, the cartridge has no SA-1.
    pub unsafe fn new(painter: Box<Painter>, _move_vram: bool) -> Self {
        // SAFETY: per the caller, nothing else uses the session region. The painter is
        // moved into internal SRAM; its VRAM stays in PSRAM cached by the 512 KB L2 cache.
        unsafe {
            let place = slot::<Painter>().cast::<Painter>();
            let old = Box::into_raw(painter);
            place.copy_from_nonoverlapping(old, 1);
            drop(Box::from_raw(old.cast::<MaybeUninit<Painter>>()));
            Self { painter: &mut *place, slow: None }
        }
    }
}

impl Drop for FastPainter {
    fn drop(&mut self) {
        if let Some(slow) = self.slow.take() {
            core::mem::forget(self.painter.move_vram(slow));
        }
        // SAFETY: it was moved here, and is not used again.
        unsafe { core::ptr::drop_in_place(self.painter) };
    }
}

impl core::ops::Deref for FastPainter {
    type Target = Painter;

    fn deref(&self) -> &Painter {
        self.painter
    }
}

impl core::ops::DerefMut for FastPainter {
    fn deref_mut(&mut self) -> &mut Painter {
        self.painter
    }
}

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

/// Internal RAM for the panel to show a PS1 game with (`Display::present_lines_at`): that console
/// does not use the region. `games` waits until the panel is done with it after the game.
#[cfg(feature = "ps1")]
pub fn panel_lines() -> *mut u8 {
    const LINE: usize = 128;
    const { assert!(SIZE >= platform::board::LINE_MEMORY + LINE) };
    let start = REGION.0.get().cast::<u8>();
    start.wrapping_add(start.align_offset(LINE))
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
