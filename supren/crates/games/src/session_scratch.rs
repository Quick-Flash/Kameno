/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Large session buffers kept outside `ActiveGame`. The drone sim and the
//! Game Boy share one static: only one session is live at a time, and it
//! holds `TAKEN` from construction until drop, including across task
//! migration.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use supren_no_panic::no_panic;

use crate::drone_sim::renderer::Scratch as DroneScratch;
use crate::gameboy::cart::GbScratch;
use crate::nes::NesScratch;

/// Bytes past the drone sim's scratch, which only the Game Boy's ROM cache
/// uses: Pokémon Puzzle Challenge reads ~75 KB of ROM a second in play, and
/// with 64 KB more its cache misses fall from ~29 a frame to under one (host,
/// `miss_bursts` with input); the other titles gain little past 32 KB.
const GB_CACHE_EXTRA: usize = 64 * 1024;
/// NES cache profile uses the measured 64 KiB candidate, leaving the rest of
/// the shared Game Boy reservation unused instead of consuming a larger pool.
const NES_CACHE_BYTES: usize = 64 * 1024;
/// Size of the shared buffers.
pub const SESSION_BYTES: usize = core::mem::size_of::<DroneScratch>() + GB_CACHE_EXTRA;

/// The drone sim's scratch, or the Game Boy's hot code, `GbScratch` and its
/// cartridge pool, depending on which session holds `TAKEN`.
#[repr(C, align(8))]
struct Buffers([u8; SESSION_BYTES]);
const _: () = assert!(core::mem::align_of::<DroneScratch>() <= 8);
const _: () = assert!(core::mem::align_of::<GbScratch>() <= 8);
const _: () = assert!(core::mem::align_of::<NesScratch>() <= 8);

struct Shared(UnsafeCell<Buffers>);
// SAFETY: `TAKEN` grants exclusive access for a whole session; release
// follows the end of that session's reference.
unsafe impl Sync for Shared {}

/// In `.bss` on the host; on the device in `.gb_session`, which is not
/// zeroed at boot: any bytes form a `GbScratch`, and the drone sim resets
/// its view before first use.
#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.gb_session"))]
static BUFFERS: Shared = Shared(UnsafeCell::new(Buffers([0; SESSION_BYTES])));
static TAKEN: AtomicBool = AtomicBool::new(false);
/// Which view was last handed out.
static LAST: AtomicU8 = AtomicU8::new(GB);
const DRONE: u8 = 0;
const GB: u8 = 1;
const NES: u8 = 2;

#[no_panic]
fn take() -> Option<*mut u8> {
    TAKEN
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
        .then(|| BUFFERS.0.get().cast::<u8>())
}

/// The drone sim's buffers, or `None` while another session holds them.
#[no_panic]
pub fn take_drone() -> Option<&'static mut DroneScratch> {
    let buffers = take()?;
    // SAFETY: `take` grants exclusive access. A drone scratch left by
    // another view is reset first, since its bytes may not form one.
    unsafe {
        let drone = buffers.cast::<DroneScratch>();
        if LAST.swap(DRONE, Ordering::Relaxed) != DRONE {
            DroneScratch::reset_in_place(drone);
        }
        Some(&mut *drone)
    }
}

/// The Game Boy's buffers and the cartridge pool after them, or `None`
/// while another session holds them. On the device this first loads the
/// emulator's hot code (`.gb_ramfunc`) into the start of the buffers, where
/// it is linked to run (memory.x).
#[no_panic]
pub fn take_gb() -> Option<(&'static mut GbScratch, &'static mut [u8])> {
    let buffers = take()?;
    LAST.store(GB, Ordering::Relaxed);
    let Some(code) = load_gb_code(buffers) else {
        release();
        return None;
    };
    let fixed = code.next_multiple_of(8);
    let pool = fixed + core::mem::size_of::<GbScratch>();
    let Some(pool_len) = core::mem::size_of::<Buffers>().checked_sub(pool) else {
        release();
        return None;
    };
    // SAFETY: `take` grants exclusive access to all of the buffers; the
    // code, `GbScratch` and the pool are disjoint parts of them, 8-aligned,
    // and any bytes form a `GbScratch` or pool.
    unsafe {
        let scratch = &mut *buffers.add(fixed).cast::<GbScratch>();
        let pool = core::slice::from_raw_parts_mut(buffers.add(pool), pool_len);
        Some((scratch, pool))
    }
}

/// The pinned NES VM scratch and page pool after it, or `None` while another
/// session owns the shared storage. `.nes_ramfunc` overlays `.gb_session`.
#[no_panic]
pub(crate) fn take_nes() -> Option<(&'static mut NesScratch, &'static mut [u8])> {
    let buffers = take()?;
    LAST.store(NES, Ordering::Relaxed);
    let Some(code) = load_nes_code(buffers) else {
        release();
        return None;
    };
    let fixed = code.next_multiple_of(8);
    let pool = fixed + core::mem::size_of::<NesScratch>();
    let Some(pool_len) = core::mem::size_of::<Buffers>()
        .checked_sub(pool)
        .map(|remaining| remaining.min(NES_CACHE_BYTES))
    else {
        release();
        return None;
    };
    // SAFETY: `take` grants exclusive access. The code, NES scratch and page
    // pool are disjoint, 8-aligned ranges within the fixed reservation.
    unsafe {
        let scratch_ptr = buffers.add(fixed).cast::<NesScratch>();
        NesScratch::reset_in_place(scratch_ptr);
        let scratch = &mut *scratch_ptr;
        let pool = core::slice::from_raw_parts_mut(buffers.add(pool), pool_len);
        Some((scratch, pool))
    }
}

/// Copies the hot code to `buffers` and returns its length; `None` if the
/// buffers are not where it was linked to run.
#[cfg(target_os = "none")]
#[no_panic]
fn load_gb_code(buffers: *mut u8) -> Option<usize> {
    unsafe extern "C" {
        static __gb_code_start: u8;
        static __gb_code_end: u8;
        static __gb_code_load: u8;
    }
    let start = (&raw const __gb_code_start).cast_mut();
    let len = (&raw const __gb_code_end) as usize - start as usize;
    // Compared as plain numbers: LLVM assumes two statics never share an
    // address and would fold a pointer comparison to "different".
    if core::hint::black_box(start as usize) != core::hint::black_box(buffers as usize) {
        return None;
    }
    // SAFETY: the linker places `.gb_code` (`len` bytes) over the start of
    // `.gb_session`, which holds only these buffers, and keeps its image at
    // `__gb_code_load` in flash. The barriers make the new code visible to
    // instruction fetch.
    unsafe {
        core::ptr::copy_nonoverlapping(&raw const __gb_code_load, start, len);
        core::arch::asm!("dsb", "isb");
    }
    crate::gameboy::diag::code_loaded(start as u32);
    Some(len)
}

/// The host runs the code where it was compiled.
#[cfg(not(target_os = "none"))]
#[no_panic]
fn load_gb_code(_buffers: *mut u8) -> Option<usize> {
    Some(0)
}

#[cfg(target_os = "none")]
#[no_panic]
fn load_nes_code(buffers: *mut u8) -> Option<usize> {
    unsafe extern "C" {
        static __nes_code_start: u8;
        static __nes_code_end: u8;
        static __nes_code_load: u8;
    }
    let start = (&raw const __nes_code_start).cast_mut();
    let len = (&raw const __nes_code_end) as usize - start as usize;
    if core::hint::black_box(start as usize) != core::hint::black_box(buffers as usize) {
        return None;
    }
    // SAFETY: `.nes_code` overlays `.gb_session`; the image is in flash.
    unsafe {
        core::ptr::copy_nonoverlapping(&raw const __nes_code_load, start, len);
        core::arch::asm!("dsb", "isb");
    }
    Some(len)
}

#[cfg(not(target_os = "none"))]
#[no_panic]
fn load_nes_code(_buffers: *mut u8) -> Option<usize> {
    Some(0)
}

/// Ends the current holder's access. Call only after its reference is gone.
#[no_panic]
pub fn release() {
    TAKEN.store(false, Ordering::Release);
}
