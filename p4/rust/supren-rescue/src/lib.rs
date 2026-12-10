/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The rescue app: a small ESP-IDF factory app that installs a staged
//! Supren update from SD into the `ota_0` slot, then boots it.
//!
//! Supren validates an uploaded image, stores it as `/UPDATE/SUPREN.BIN`,
//! creates `/UPDATE/PENDING` and selects this app for the next boot. Here
//! the image is validated again, signature included ([`app_image`]), and
//! the image part written with `esp_ota_*`
//! (whose `esp_ota_end` verifies the written image), and its partition
//! SHA-256 compared with the staged file's before `ota_0` is selected.
//! `PENDING` becomes `DONE` (Supren deletes the staged files once it boots)
//! or `FAILED`. With nothing pending, or after a failure, the existing
//! Supren image is booted if it is valid.
//!
//! If power fails while writing, the next boot (still this app: `ota_0` is
//! only selected after a verified write) finds `PENDING` and starts over.
//!
//! The C side (`rescue/main`) only mounts the card; IDF and newlib are
//! called from here directly.

#![no_std]

use core::ffi::{CStr, c_char, c_int, c_void};
use core::fmt::Write;

use app_image::{DIGEST_LEN, Verifier};

const IMAGE: &CStr = c"/sd/UPDATE/SUPREN.BIN";
const PENDING: &CStr = c"/sd/UPDATE/PENDING";
const DONE: &CStr = c"/sd/UPDATE/DONE";
const FAILED: &CStr = c"/sd/UPDATE/FAILED";
/// Install attempts so far (one byte), so a crash or a bad card cannot
/// make every boot retry forever; a power cut mid-write still retries.
const TRIES: &CStr = c"/sd/UPDATE/TRIES";
const MAX_TRIES: u8 = 3;

/// `esp_partition_t`, up to the fields read here.
#[repr(C)]
struct Partition {
    flash_chip: *const c_void,
    kind: u32,
    subtype: u32,
    address: u32,
    size: u32,
}

const ESP_PARTITION_TYPE_APP: u32 = 0;
const ESP_PARTITION_SUBTYPE_APP_OTA_0: u32 = 0x10;
const SEEK_SET: c_int = 0;
const SEEK_END: c_int = 2;
const CHUNK: usize = 32 * 1024;

unsafe extern "C" {
    fn fwrite(ptr: *const c_void, size: usize, count: usize, file: *mut c_void) -> usize;
    fn esp_rom_printf(fmt: *const c_char, ...) -> c_int;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fread(ptr: *mut c_void, size: usize, count: usize, file: *mut c_void) -> usize;
    fn fseek(file: *mut c_void, offset: i32, whence: c_int) -> c_int;
    fn ftell(file: *mut c_void) -> i32;
    fn fclose(file: *mut c_void) -> c_int;
    fn rename(from: *const c_char, to: *const c_char) -> c_int;
    fn remove(path: *const c_char) -> c_int;
    fn esp_partition_find_first(kind: u32, subtype: u32, label: *const c_char) -> *const Partition;
    fn esp_partition_get_sha256(partition: *const Partition, sha: *mut u8) -> i32;
    fn esp_ota_begin(partition: *const Partition, image_size: usize, handle: *mut u32) -> i32;
    fn esp_ota_write(handle: u32, data: *const c_void, size: usize) -> i32;
    fn esp_ota_end(handle: u32) -> i32;
    fn esp_ota_abort(handle: u32) -> i32;
    fn esp_ota_set_boot_partition(partition: *const Partition) -> i32;
    fn esp_restart() -> !;
    fn efuse_hal_chip_revision() -> u32;
    fn abort() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: plain libc call.
    unsafe { abort() }
}

/// One log line on the UART console.
struct Line {
    buf: [u8; 160],
    len: usize,
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let room = self.buf.len() - 1 - self.len;
        let n = s.len().min(room);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

fn log(args: core::fmt::Arguments<'_>) {
    let mut line = Line { buf: [0; 160], len: 0 };
    let _ = line.write_fmt(args);
    line.buf[line.len] = 0;
    // SAFETY: NUL-terminated buffer; "%s\n" takes one string.
    unsafe { esp_rom_printf(c"rescue: %s\n".as_ptr(), line.buf.as_ptr()) };
}

macro_rules! log {
    ($($t:tt)*) => { log(format_args!($($t)*)) };
}

/// A FILE that is closed when dropped.
struct File(*mut c_void);

impl File {
    fn open(path: &CStr) -> Option<File> {
        // SAFETY: NUL-terminated path and mode.
        let f = unsafe { fopen(path.as_ptr(), c"rb".as_ptr()) };
        (!f.is_null()).then_some(File(f))
    }

    fn len(&self) -> Option<u32> {
        // SAFETY: open FILE.
        let len = unsafe {
            if fseek(self.0, 0, SEEK_END) != 0 {
                return None;
            }
            let len = ftell(self.0);
            fseek(self.0, 0, SEEK_SET);
            len
        };
        u32::try_from(len).ok()
    }

    fn rewind(&self) -> bool {
        // SAFETY: open FILE.
        unsafe { fseek(self.0, 0, SEEK_SET) == 0 }
    }

    fn read(&self, buf: &mut [u8]) -> usize {
        // SAFETY: open FILE; `buf` is writable for its length.
        unsafe { fread(buf.as_mut_ptr().cast(), 1, buf.len(), self.0) }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: open FILE, closed once.
        unsafe { fclose(self.0) };
    }
}

/// Count this attempt; false once [`MAX_TRIES`] attempts have been made.
fn count_attempt() -> bool {
    let mut tries = [0u8; 1];
    if let Some(file) = File::open(TRIES) {
        file.read(&mut tries);
    }
    if tries[0] >= MAX_TRIES {
        return false;
    }
    tries[0] += 1;
    // SAFETY: NUL-terminated path and mode; one byte from `tries`.
    unsafe {
        let f = fopen(TRIES.as_ptr(), c"wb".as_ptr());
        if !f.is_null() {
            fwrite(tries.as_ptr().cast(), 1, 1, f);
            fclose(f);
        }
    }
    true
}

fn exists(path: &CStr) -> bool {
    File::open(path).is_some()
}

fn move_marker(from: &CStr, to: &CStr) {
    // SAFETY: NUL-terminated paths.
    unsafe {
        remove(to.as_ptr());
        rename(from.as_ptr(), to.as_ptr());
    }
}

/// Read the whole file through `f`, in `CHUNK`s, `len` bytes in all.
fn each_chunk(file: &File, len: u32, buf: &mut [u8; CHUNK], mut f: impl FnMut(&[u8]) -> Result<(), &'static str>) -> Result<(), &'static str> {
    if !file.rewind() {
        return Err("seek failed");
    }
    let mut left = len as usize;
    while left > 0 {
        let want = left.min(CHUNK);
        let got = file.read(&mut buf[..want]);
        if got != want {
            return Err("SD read failed");
        }
        f(&buf[..got])?;
        left -= got;
    }
    Ok(())
}

fn install(slot: *const Partition, buf: &mut [u8; CHUNK]) -> Result<(), &'static str> {
    let file = File::open(IMAGE).ok_or("no SUPREN.BIN")?;
    let len = file.len().ok_or("cannot size SUPREN.BIN")?;
    // SAFETY: `slot` is a partition record from the table, never freed.
    let capacity = unsafe { (*slot).size };
    let chip = efuse_chip_revision();

    // 1. The staged file must be a whole, signed image for this chip.
    if len > capacity.saturating_add(app_image::TRAILER_LEN as u32) {
        return Err(describe(app_image::Error::TooLarge));
    }
    let mut check = Verifier::new(capacity);
    each_chunk(&file, len, buf, |bytes| {
        check.update(bytes);
        Ok(())
    })?;
    let app_image::Checked { header, digest, image_len } = check.finish(chip, &app_image::UPDATE_KEY).map_err(describe)?;
    // Only the image goes to flash, not the signature trailer.
    let len = image_len;
    log!(
        "staged image {} bytes for v{}.{}..v{}.{}, signature good; writing",
        len,
        header.min_rev / 100,
        header.min_rev % 100,
        header.max_rev / 100,
        header.max_rev % 100
    );

    // 2. Write it. esp_ota_end verifies the written image.
    let mut handle = 0u32;
    // SAFETY: valid partition (not the running one) and out-pointer.
    if unsafe { esp_ota_begin(slot, len as usize, &mut handle) } != 0 {
        return Err("esp_ota_begin failed");
    }
    let written = each_chunk(&file, len, buf, |bytes| {
        // SAFETY: open handle; `bytes` is readable for its length.
        match unsafe { esp_ota_write(handle, bytes.as_ptr().cast(), bytes.len()) } {
            0 => Ok(()),
            _ => Err("esp_ota_write failed"),
        }
    });
    if let Err(e) = written {
        // SAFETY: open handle, ended once.
        unsafe { esp_ota_abort(handle) };
        return Err(e);
    }
    // SAFETY: open handle, ended once.
    if unsafe { esp_ota_end(handle) } != 0 {
        return Err("written image failed verification");
    }

    // 3. The slot now holds exactly the staged image.
    let mut flashed = [0u8; DIGEST_LEN];
    // SAFETY: valid partition, 32-byte output.
    if unsafe { esp_partition_get_sha256(slot, flashed.as_mut_ptr()) } != 0 || flashed != digest {
        return Err("slot SHA-256 differs from the staged image");
    }
    Ok(())
}

fn efuse_chip_revision() -> u16 {
    // SAFETY: reads eFuse, no side effects.
    unsafe { efuse_hal_chip_revision() as u16 }
}

fn describe(e: app_image::Error) -> &'static str {
    use app_image::Error::*;
    match e {
        TooShort => "staged image is truncated",
        TooLarge => "staged image does not fit the Supren slot",
        Magic => "staged file is not an ESP-IDF app image",
        Chip(_) => "staged image is for another chip",
        Revision { .. } => "staged image is for another chip revision (rev1 vs rev3 build)",
        NoDigest => "staged image has no appended SHA-256",
        Digest => "staged image is corrupt (SHA-256 mismatch)",
        Unsigned => "staged image is not signed",
        BadSignature => "staged image is not signed with this frame's update key",
    }
}

/// Install a pending update if there is one, then boot Supren. Returns only
/// when there is no valid Kameno image to boot; the caller retries later.
#[unsafe(no_mangle)]
pub extern "C" fn supren_rescue_run(sd_mounted: bool) {
    static mut BUF: [u8; CHUNK] = [0; CHUNK];
    // SAFETY: called from one task only; the buffer never escapes this call.
    let buf = unsafe { &mut *core::ptr::addr_of_mut!(BUF) };
    // SAFETY: plain partition table lookup.
    let slot = unsafe { esp_partition_find_first(ESP_PARTITION_TYPE_APP, ESP_PARTITION_SUBTYPE_APP_OTA_0, core::ptr::null()) };
    if slot.is_null() {
        log!("no ota_0 partition: wrong partition table");
        return;
    }
    let chip = efuse_chip_revision();
    log!("chip v{}.{}, SD {}", chip / 100, chip % 100, if sd_mounted { "mounted" } else { "missing" });

    if sd_mounted && exists(PENDING) {
        let attempt = if count_attempt() { install(slot, buf) } else { Err("gave up after 3 attempts") };
        // SAFETY: NUL-terminated path.
        unsafe { remove(TRIES.as_ptr()) };
        match attempt {
            Ok(()) => {
                log!("update installed and verified");
                move_marker(PENDING, DONE);
            }
            Err(e) => {
                log!("update not installed: {}", e);
                move_marker(PENDING, FAILED);
            }
        }
    }

    // SAFETY: valid partition; IDF validates the image before selecting it.
    match unsafe { esp_ota_set_boot_partition(slot) } {
        0 => {
            log!("booting Kameno");
            // SAFETY: plain reset.
            unsafe { esp_restart() }
        }
        err => log!("no valid Kameno image in ota_0 (error 0x{:x}); stage SUPREN.BIN and PENDING in /UPDATE", err),
    }
}
