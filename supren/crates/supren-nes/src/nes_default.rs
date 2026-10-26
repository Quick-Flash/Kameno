/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(not(target_os = "none"))]
extern crate std;

#[cfg(not(target_os = "none"))]
const ALLOCATION_HEADER_SIZE: usize = core::mem::size_of::<usize>();

pub(crate) unsafe fn nes_malloc(mut num: i32) -> *mut () {
    #[cfg(test)]
    track_heap_call();
    #[cfg(not(target_os = "none"))]
    {
        use std::alloc::{alloc, Layout};
        if num < 0 {
            return ::core::ptr::null_mut();
        }
        let size = num as usize;
        let Some(total) = ALLOCATION_HEADER_SIZE.checked_add(size) else {
            return ::core::ptr::null_mut();
        };
        let Ok(layout) = Layout::from_size_align(total, core::mem::align_of::<usize>()) else {
            return ::core::ptr::null_mut();
        };
        let base = alloc(layout);
        if base.is_null() {
            return ::core::ptr::null_mut();
        }
        base.cast::<usize>().write(size);
        base.add(ALLOCATION_HEADER_SIZE).cast()
    }
    #[cfg(target_os = "none")]
    {
        let _ = num;
        ::core::ptr::null_mut()
    }
}

pub(crate) unsafe fn nes_free(mut address: *mut ()) {
    #[cfg(test)]
    track_heap_call();
    #[cfg(not(target_os = "none"))]
    {
        use std::alloc::{dealloc, Layout};
        if address.is_null() {
            return;
        }
        let base = address.cast::<u8>().sub(ALLOCATION_HEADER_SIZE);
        let size = base.cast::<usize>().read();
        let total = ALLOCATION_HEADER_SIZE + size;
        let layout = Layout::from_size_align_unchecked(total, core::mem::align_of::<usize>());
        dealloc(base, layout);
    }
    #[cfg(target_os = "none")]
    {
        let _ = address;
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memcpy")
)]
pub unsafe fn nes_memcpy(mut str1: *mut (), mut str2: *const (), mut n: usize) -> *mut () {
    // Keep the small OAM/audio copies inside this image. Volatile accesses
    // prevent LLVM from replacing the loop with an out-of-image memory helper
    // through a veneer in the other emulator image. Caller supplies disjoint valid byte ranges,
    // as required by memcpy; this does not support memory-mapped I/O.
    let destination = str1.cast::<u8>();
    let source = str2.cast::<u8>();
    let mut offset = 0;
    while offset < n {
        destination
            .add(offset)
            .write_volatile(source.add(offset).read_volatile());
        offset += 1;
    }
    str1
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memset")
)]
pub(crate) unsafe fn nes_memset(mut str: *mut (), mut c: i32, mut n: usize) -> *mut () {
    str.cast::<u8>().write_bytes(c as u8, n);
    str
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memcmp")
)]
pub(crate) unsafe fn nes_memcmp(mut str1: *const (), mut str2: *const (), mut n: usize) -> i32 {
    let left = core::slice::from_raw_parts(str1.cast::<u8>(), n);
    let right = core::slice::from_raw_parts(str2.cast::<u8>(), n);
    for (&a, &b) in left.iter().zip(right) {
        if a != b {
            return a as i32 - b as i32;
        }
    }
    0
}
#[cfg(test)]
std::thread_local! {
    static HEAP_CALLS: core::cell::Cell<Option<usize>> = const { core::cell::Cell::new(None) };
}
#[cfg(test)]
fn track_heap_call() {
    HEAP_CALLS.with(|count| {
        if let Some(n) = count.get() {
            count.set(Some(n + 1));
        }
    });
}
#[cfg(test)]
pub(crate) fn counted_heap_calls<R>(f: impl FnOnce() -> R) -> (R, usize) {
    HEAP_CALLS.with(|count| {
        assert!(count.replace(Some(0)).is_none());
        let result = f();
        let calls = count.replace(None).unwrap();
        (result, calls)
    })
}
