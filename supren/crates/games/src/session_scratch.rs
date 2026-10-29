/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Large session buffers kept outside `ActiveGame`. The drone sim and the
//! Game Boy share one static: only one session is live at a time, and it
//! holds `TAKEN` from construction until drop, including across task
//! migration.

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
// Export compile-time memory requirement for linker budget; no runtime storage.
#[cfg(target_os = "none")]
core::arch::global_asm!(
    ".global __nes_session_bytes_required",
    ".equ __nes_session_bytes_required, {bytes}",
    bytes = const core::mem::size_of::<NesScratch>() + NES_CACHE_BYTES,
);

/// Size of the shared buffers.
pub const SESSION_BYTES: usize = core::mem::size_of::<DroneScratch>() + GB_CACHE_EXTRA;

/// Shared bytes hold code, scratch and cartridge pool for active session.
#[repr(C, align(8))]
struct Buffers {
    bytes: [u8; SESSION_BYTES],
}

const _: () = assert!(core::mem::size_of::<NesScratch>() < SESSION_BYTES);
const _: () = assert!(core::mem::align_of::<DroneScratch>() <= 8);
const _: () = assert!(core::mem::align_of::<GbScratch>() <= 8);
const _: () = assert!(core::mem::align_of::<NesScratch>() <= 8);

/// In `.bss` on the host; on the device in `.gb_session`, which is not
/// zeroed at boot: any bytes form a `GbScratch`, and the drone sim resets
/// its view before first use.
#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.gb_session"))]
static mut BUFFERS: Buffers = Buffers {
    bytes: [0; SESSION_BYTES],
};
static TAKEN: AtomicBool = AtomicBool::new(false);
/// Which view was last handed out.
static LAST: AtomicU8 = AtomicU8::new(GB);
const DRONE: u8 = 0;
const GB: u8 = 1;
const NES: u8 = 2;

#[no_panic]
#[allow(static_mut_refs)]
fn acquire() -> bool {
    TAKEN
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
}

#[no_panic]
#[allow(static_mut_refs)]
fn take() -> Option<&'static mut [u8; SESSION_BYTES]> {
    if !acquire() {
        return None;
    }
    // SAFETY: atomic lease grants unique access; caller selects byte view.
    Some(unsafe { &mut BUFFERS.bytes })
}

/// The drone sim's buffers, or `None` while another session holds them.
#[no_panic]
pub fn take_drone() -> Option<&'static mut DroneScratch> {
    let buffers = take()?;
    // SAFETY: `take` grants exclusive access. A drone scratch left by
    // another view is reset first, since its bytes may not form one.
    unsafe {
        let drone = buffers.as_mut_ptr().cast::<DroneScratch>();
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
    let Some((fixed_storage, pool_storage)) = buffers.split_at_mut_checked(pool) else {
        release();
        return None;
    };
    let Some(pool_slice) = pool_storage.get_mut(..pool_len) else {
        release();
        return None;
    };
    // SAFETY: the fixed offset is 8-aligned and disjoint from the checked pool
    // slice; all byte patterns are valid before the caller initializes it.
    let scratch = unsafe { &mut *fixed_storage.as_mut_ptr().add(fixed).cast::<GbScratch>() };
    Some((scratch, pool_slice))
}

/// The pinned NES VM scratch and page pool, or `None` while another session
/// owns the shared storage.
#[allow(static_mut_refs)]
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
    let Some((fixed_storage, pool_storage)) = buffers.split_at_mut_checked(pool) else {
        release();
        return None;
    };
    let Some(pool) = pool_storage.get_mut(..NES_CACHE_BYTES) else {
        release();
        return None;
    };
    // SAFETY: exclusive lease; aligned scratch follows loaded code and is
    // disjoint from pool. All scratch fields accept arbitrary bytes before reset.
    let scratch = unsafe { &mut *fixed_storage.as_mut_ptr().add(fixed).cast::<NesScratch>() };
    scratch.reset();
    Some((scratch, pool))
}

/// Copies the hot Game Boy code into its execution address; `None` if linker
/// placement does not match the shared buffer base.
#[cfg(target_os = "none")]
#[no_panic]
fn load_gb_code(buffers: &mut [u8; SESSION_BYTES]) -> Option<usize> {
    unsafe extern "C" {
        static __gb_code_start: u8;
        static __gb_code_end: u8;
        static __gb_code_load: u8;
    }
    let start = (&raw const __gb_code_start).cast_mut();
    let len = (&raw const __gb_code_end) as usize - start as usize;
    // Compared as plain numbers: LLVM assumes two statics never share an
    // address and would fold a pointer comparison to "different".
    if core::hint::black_box(start as usize) != core::hint::black_box(buffers.as_mut_ptr() as usize)
    {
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
fn load_gb_code(_buffers: &mut [u8; SESSION_BYTES]) -> Option<usize> {
    Some(0)
}

#[cfg(target_os = "none")]
#[no_panic]
fn load_nes_code(buffers: &mut [u8; SESSION_BYTES]) -> Option<usize> {
    unsafe extern "C" {
        static __nes_code_start: u8;
        static __nes_code_end: u8;
        static __nes_code_load: u8;
    }
    let start = (&raw const __nes_code_start).cast_mut();
    let len = (&raw const __nes_code_end) as usize - start as usize;
    if core::hint::black_box(start as usize) != core::hint::black_box(buffers.as_mut_ptr() as usize)
    {
        return None;
    }
    // SAFETY: `.nes_code` overlays `.gb_session`; the image is in flash.
    unsafe {
        core::ptr::copy_nonoverlapping(&raw const __nes_code_load, start, len);
        core::arch::asm!("dsb", "isb");
    }
    crate::gameboy::diag::code_loaded(start as u32);
    Some(len)
}

#[cfg(not(target_os = "none"))]
#[no_panic]
fn load_nes_code(_buffers: &mut [u8; SESSION_BYTES]) -> Option<usize> {
    Some(0)
}

/// Ends the current holder's access. Call only after its reference is gone.
#[no_panic]
pub fn release() {
    TAKEN.store(false, Ordering::Release);
}
