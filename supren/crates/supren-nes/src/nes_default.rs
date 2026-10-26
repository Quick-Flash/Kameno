/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use ::c2rust_bitfields;
extern "C" {
    pub type _IO_wide_data;
    pub type _IO_codecvt;
    pub type _IO_marker;
    fn remove(__filename: *const ::core::ffi::c_char) -> ::core::ffi::c_int;
    fn fclose(__stream: *mut FILE) -> ::core::ffi::c_int;
    fn fopen(
        __filename: *const ::core::ffi::c_char,
        __modes: *const ::core::ffi::c_char,
    ) -> *mut FILE;
    fn fread(
        __ptr: *mut ::core::ffi::c_void,
        __size: size_t,
        __n: size_t,
        __stream: *mut FILE,
    ) -> ::core::ffi::c_ulong;
    fn fwrite(
        __ptr: *const ::core::ffi::c_void,
        __size: size_t,
        __n: size_t,
        __s: *mut FILE,
    ) -> ::core::ffi::c_ulong;
    fn fseek(
        __stream: *mut FILE,
        __off: ::core::ffi::c_long,
        __whence: ::core::ffi::c_int,
    ) -> ::core::ffi::c_int;
    fn ftell(__stream: *mut FILE) -> ::core::ffi::c_long;
    fn memcpy(
        __dest: *mut ::core::ffi::c_void,
        __src: *const ::core::ffi::c_void,
        __n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memset(
        __s: *mut ::core::ffi::c_void,
        __c: ::core::ffi::c_int,
        __n: size_t,
    ) -> *mut ::core::ffi::c_void;
    fn memcmp(
        __s1: *const ::core::ffi::c_void,
        __s2: *const ::core::ffi::c_void,
        __n: size_t,
    ) -> ::core::ffi::c_int;
    fn malloc(__size: size_t) -> *mut ::core::ffi::c_void;
    fn free(__ptr: *mut ::core::ffi::c_void);
}
pub type __uint64_t = u64;
pub type __off_t = ::core::ffi::c_long;
pub type __off64_t = ::core::ffi::c_long;
pub type size_t = usize;
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct _IO_FILE {
    pub _flags: ::core::ffi::c_int,
    pub _IO_read_ptr: *mut ::core::ffi::c_char,
    pub _IO_read_end: *mut ::core::ffi::c_char,
    pub _IO_read_base: *mut ::core::ffi::c_char,
    pub _IO_write_base: *mut ::core::ffi::c_char,
    pub _IO_write_ptr: *mut ::core::ffi::c_char,
    pub _IO_write_end: *mut ::core::ffi::c_char,
    pub _IO_buf_base: *mut ::core::ffi::c_char,
    pub _IO_buf_end: *mut ::core::ffi::c_char,
    pub _IO_save_base: *mut ::core::ffi::c_char,
    pub _IO_backup_base: *mut ::core::ffi::c_char,
    pub _IO_save_end: *mut ::core::ffi::c_char,
    pub _markers: *mut _IO_marker,
    pub _chain: *mut _IO_FILE,
    pub _fileno: ::core::ffi::c_int,
    #[bitfield(name = "_flags2", ty = "::core::ffi::c_int", bits = "0..=23")]
    pub _flags2: [u8; 3],
    pub _short_backupbuf: [::core::ffi::c_char; 1],
    pub _old_offset: __off_t,
    pub _cur_column: ::core::ffi::c_ushort,
    pub _vtable_offset: ::core::ffi::c_schar,
    pub _shortbuf: [::core::ffi::c_char; 1],
    pub _lock: *mut ::core::ffi::c_void,
    pub _offset: __off64_t,
    pub _codecvt: *mut _IO_codecvt,
    pub _wide_data: *mut _IO_wide_data,
    pub _freeres_list: *mut _IO_FILE,
    pub _freeres_buf: *mut ::core::ffi::c_void,
    pub _prevchain: *mut *mut _IO_FILE,
    pub _mode: ::core::ffi::c_int,
    pub _unused3: ::core::ffi::c_int,
    pub _total_written: __uint64_t,
    pub _unused2: [::core::ffi::c_char; 8],
}
pub type _IO_lock_t = ();
pub type FILE = _IO_FILE;
#[no_mangle]
pub unsafe extern "C" fn nes_malloc(mut num: ::core::ffi::c_int) -> *mut ::core::ffi::c_void {
    #[cfg(test)]
    track_heap_call();
    return malloc(num as size_t);
}
#[no_mangle]
pub unsafe extern "C" fn nes_free(mut address: *mut ::core::ffi::c_void) {
    #[cfg(test)]
    track_heap_call();
    free(address);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memcpy")
)]
pub unsafe extern "C" fn nes_memcpy(
    mut str1: *mut ::core::ffi::c_void,
    mut str2: *const ::core::ffi::c_void,
    mut n: size_t,
) -> *mut ::core::ffi::c_void {
    // Keep the small OAM/audio copies inside this image. Volatile accesses
    // prevent LLVM from replacing the loop with a libc call through a veneer
    // in the other emulator image. Caller supplies disjoint valid byte ranges,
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
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memset")
)]
pub unsafe extern "C" fn nes_memset(
    mut str: *mut ::core::ffi::c_void,
    mut c: ::core::ffi::c_int,
    mut n: size_t,
) -> *mut ::core::ffi::c_void {
    return memset(str, c, n);
}
#[no_mangle]
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_default.nes_memcmp")
)]
pub unsafe extern "C" fn nes_memcmp(
    mut str1: *const ::core::ffi::c_void,
    mut str2: *const ::core::ffi::c_void,
    mut n: size_t,
) -> ::core::ffi::c_int {
    return memcmp(str1, str2, n);
}
#[no_mangle]
pub unsafe extern "C" fn nes_fopen(
    mut filename: *const ::core::ffi::c_char,
    mut mode: *const ::core::ffi::c_char,
) -> *mut FILE {
    return fopen(filename, mode) as *mut FILE;
}
#[no_mangle]
pub unsafe extern "C" fn nes_fread(
    mut ptr: *mut ::core::ffi::c_void,
    mut size: size_t,
    mut nmemb: size_t,
    mut stream: *mut FILE,
) -> size_t {
    return fread(ptr, size, nmemb, stream) as size_t;
}
#[no_mangle]
pub unsafe extern "C" fn nes_fwrite(
    mut ptr: *const ::core::ffi::c_void,
    mut size: size_t,
    mut nmemb: size_t,
    mut stream: *mut FILE,
) -> size_t {
    return fwrite(ptr, size, nmemb, stream) as size_t;
}
#[no_mangle]
pub unsafe extern "C" fn nes_fseek(
    mut stream: *mut FILE,
    mut offset: ::core::ffi::c_long,
    mut whence: ::core::ffi::c_int,
) -> ::core::ffi::c_int {
    return fseek(stream, offset, whence);
}
#[no_mangle]
pub unsafe extern "C" fn nes_fclose(mut stream: *mut FILE) -> ::core::ffi::c_int {
    return fclose(stream);
}
#[no_mangle]
pub unsafe extern "C" fn nes_ftell(mut stream: *mut FILE) -> ::core::ffi::c_long {
    return ftell(stream);
}
#[no_mangle]
pub unsafe extern "C" fn nes_remove(
    mut filename: *const ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    return remove(filename);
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
