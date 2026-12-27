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

/// How much RAM the hot code of an emulator can have. What a game's code leaves is for its data.
const CODE_BYTES: usize = SNES_CODE_BYTES + SA1_CODE_BYTES;
const SNES_CODE_BYTES: usize = 125 * 1024;
/// The second processor of some cartridges. For the others, video memory is there.
const SA1_CODE_BYTES: usize = 66 * 1024;
const _: () = assert!(size_of::<VramWords>() <= SA1_CODE_BYTES);

/// Where that code runs: main/overlay.x links it for this address.
#[repr(C, align(64))]
struct Code(UnsafeCell<[u8; CODE_BYTES]>);

// SAFETY: only `load_code` writes it, while no emulator runs.
unsafe impl Sync for Code {}

#[unsafe(export_name = "kameno_overlay_area")]
static CODE: Code = Code(UnsafeCell::new([0; CODE_BYTES]));

unsafe extern "C" {
    static kameno_overlay_gb: u8;
    static kameno_overlay_gb_end: u8;
    static kameno_overlay_nes: u8;
    static kameno_overlay_nes_end: u8;
    static kameno_overlay_gba: u8;
    static kameno_overlay_gba_end: u8;
    static kameno_overlay_snes: u8;
    static kameno_overlay_snes_end: u8;
    static kameno_overlay_sa1: u8;
    static kameno_overlay_sa1_end: u8;
}

/// Gets the hot code of a system's emulator into internal RAM. Without this, it must not run.
///
/// # Safety
/// The caller is the emulator task, and has no machine.
pub unsafe fn load_code(system: GameSystem) {
    // The linker script puts each code between its two symbols, in flash.
    let (start, end) = match system {
        GameSystem::GameBoy => (&raw const kameno_overlay_gb, &raw const kameno_overlay_gb_end),
        GameSystem::Nes => (&raw const kameno_overlay_nes, &raw const kameno_overlay_nes_end),
        GameSystem::Gba => (&raw const kameno_overlay_gba, &raw const kameno_overlay_gba_end),
        GameSystem::Snes => (&raw const kameno_overlay_snes, &raw const kameno_overlay_snes_end),
        GameSystem::Pico8 => return,
    };
    // SAFETY: per the caller, nothing runs from there.
    unsafe { load_at(0, start, end) };
    if system == GameSystem::Snes {
        // SAFETY: as above.
        unsafe { load_at(SNES_CODE_BYTES, &raw const kameno_overlay_sa1, &raw const kameno_overlay_sa1_end) };
    }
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
    pub unsafe fn new(mut painter: Box<Painter>, move_vram: bool) -> Self {
        // SAFETY: per the caller, nothing else uses the two places. The video memory is inside `CODE`, aligned
        // to 64 bytes and initialized, and `drop` takes it away from the heap's box again. The painter is
        // moved: its old memory is given back without dropping it.
        unsafe {
            let vram = CODE.0.get().cast::<u8>().add(SNES_CODE_BYTES).cast::<VramWords>();
            let slow = move_vram.then(|| {
                // It can have had code.
                vram.write_bytes(0, 1);
                painter.move_vram(Box::from_raw(vram))
            });
            let place = slot::<Painter>().cast::<Painter>();
            let old = Box::into_raw(painter);
            place.copy_from_nonoverlapping(old, 1);
            drop(Box::from_raw(old.cast::<MaybeUninit<Painter>>()));
            Self { painter: &mut *place, slow }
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
