// SPDX-License-Identifier: GPL-3.0-or-later

//! The disc drive's side of `cdriso.h`, for one image read through a cache:
//! a data track, and any audio tracks after it.

use alloc::alloc::{Layout, alloc, alloc_zeroed, dealloc};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_void};

pub const SECTOR: usize = 2352;
/// Sectors before the first track: two seconds.
const PREGAP: usize = 150;
/// The sector's data follows its sync pattern.
const SYNC: usize = 12;
/// The image is read a block of sectors at a time: 75 KB, a multiple of a
/// cache line, so that the card's driver can read straight into it.
const BLOCK: usize = 32 * SECTOR;
const BLOCKS: usize = 24;
/// Enough to start with, and to go on with after a break.
const LEAST_BLOCKS: usize = 12;
/// What the cache leaves free in one piece for everything else.
const SPARE: Layout = Layout::new::<[u8; 192 * 1024]>();

#[repr(C, align(128))]
struct Block([u8; BLOCK]);

/// The most tracks a CD has.
const TRACKS: usize = 99;

struct Drive {
    sectors: usize,
    /// The image's sector where each track starts, and how many there are.
    starts: [u32; TRACKS],
    tracks: usize,
    sector: [u8; SECTOR],
    cache: Vec<Box<Block>>,
    /// Which block each of `cache` holds.
    held: [usize; BLOCKS],
    /// The next to be replaced.
    next: usize,
    /// The read the host is asked for: the cache entry and the block.
    wanted: (usize, usize),
    failed: bool,
    /// The block read last, and the cache entry and block being read ahead.
    last: usize,
    ahead: Option<(usize, usize)>,
}

struct Global(UnsafeCell<Drive>);
// SAFETY: only the thread that runs the machine uses it.
unsafe impl Sync for Global {}

#[cfg_attr(target_os = "none", unsafe(link_section = ".psram.data"))]
static DRIVE: Global = Global(UnsafeCell::new(Drive {
    sectors: 0,
    starts: [0; TRACKS],
    tracks: 1,
    sector: [0; SECTOR],
    cache: Vec::new(),
    held: [usize::MAX; BLOCKS],
    next: 0,
    wanted: (0, 0),
    failed: false,
    last: usize::MAX,
    ahead: None,
}));

fn drive() -> &'static mut Drive {
    // SAFETY: one thread, and no caller keeps the reference across another call.
    unsafe { &mut *DRIVE.0.get() }
}

/// Where each track of `sheet` (a `.cue`) starts in its image, in sectors:
/// the `INDEX 01` lines, in order. Returns how many there are.
fn parse_tracks(sheet: &[u8], starts: &mut [u32; TRACKS]) -> usize {
    let found = sheet.split(|&b| b == b'\n').filter_map(|line| {
        let time = line.trim_ascii().strip_prefix(b"INDEX 01 ")?;
        let mut parts = time.split(|&b| b == b':').map(|part| core::str::from_utf8(part).ok()?.trim().parse::<u32>().ok());
        let (m, s, f) = (parts.next()??, parts.next()??, parts.next()??);
        Some((m * 60 + s) * 75 + f)
    });
    starts.iter_mut().zip(found).map(|(slot, start)| *slot = start).count()
}

/// Take the memory for a disc of `length` bytes with the tracks of `sheet`;
/// false if there is none.
pub fn insert(length: u64, sheet: &[u8]) -> bool {
    let drive = drive();
    drive.starts = [0; TRACKS];
    // A sheet with no index is one data track.
    drive.tracks = parse_tracks(sheet, &mut drive.starts).max(1);
    drive.sectors = (length / SECTOR as u64) as usize;
    drop_cache();
    // The console takes its memory next; the rest of the cache comes when it has started.
    grow_cache(LEAST_BLOCKS)
}

/// Give the cache's memory back, for as long as the console does not run.
/// No read ahead may be going on.
pub fn drop_cache() {
    let drive = drive();
    drive.held = [usize::MAX; BLOCKS];
    drive.next = 0;
    drive.last = usize::MAX;
    drive.ahead = None;
    drive.cache.clear();
}

/// Take the cache's memory, as much as there is to spare; false while there is
/// not enough.
pub fn fill_cache() -> bool {
    // Used for nothing, so the compiler would leave it out.
    // SAFETY: the layout has a size.
    let spare = core::hint::black_box(unsafe { alloc(SPARE) });
    if !spare.is_null() {
        grow_cache(BLOCKS);
        // SAFETY: allocated above with this layout.
        unsafe { dealloc(spare, SPARE) };
    }
    drive().cache.len() >= LEAST_BLOCKS
}

/// Up to `blocks`; false if they are not all there.
fn grow_cache(blocks: usize) -> bool {
    let drive = drive();
    if drive.cache.try_reserve_exact(blocks.saturating_sub(drive.cache.len())).is_err() {
        return false;
    }
    while drive.cache.len() < blocks {
        // SAFETY: the layout has a size.
        let block = unsafe { alloc_zeroed(Layout::new::<Block>()) }.cast::<Block>();
        if block.is_null() {
            return false;
        }
        // SAFETY: allocated with `Block`'s layout, and zero bytes are a `Block`.
        drive.cache.push(unsafe { Box::from_raw(block) });
    }
    true
}

pub fn eject() {
    drive().cache = Vec::new();
    drive().sectors = 0;
}

/// Where the host is to read what the core waits for.
pub fn wanted() -> (u64, &'static mut [u8]) {
    let drive = drive();
    let (entry, block) = drive.wanted;
    let length = drive.sectors * SECTOR;
    let size = BLOCK.min(length - block * BLOCK);
    (
        block as u64 * BLOCK as u64,
        &mut drive.cache[entry].0[..size],
    )
}

/// The cache entry for the next block to come in: the oldest, but never the one
/// still being read ahead.
fn replace(drive: &mut Drive) -> usize {
    let mut entry = drive.next;
    if drive.ahead.is_some_and(|(ahead, _)| ahead == entry) {
        entry = (entry + 1) % drive.cache.len();
    }
    drive.next = (entry + 1) % drive.cache.len();
    entry
}

/// The block after the one read last, for the host to read while the console
/// runs on: its offset and room. None if it is here already or one is being
/// read. The host answers with [`ahead_done`] before the disc is ejected.
pub fn read_ahead() -> Option<(u64, &'static mut [u8])> {
    let drive = drive();
    let block = drive.last.checked_add(1)?;
    let length = drive.sectors * SECTOR;
    if drive.ahead.is_some() || block * BLOCK >= length || drive.held.contains(&block) {
        return None;
    }
    let entry = replace(drive);
    *drive.held.get_mut(entry)? = usize::MAX;
    drive.ahead = Some((entry, block));
    let size = BLOCK.min(length - block * BLOCK);
    Some((block as u64 * BLOCK as u64, &mut drive.cache.get_mut(entry)?.0[..size]))
}

/// The read of [`read_ahead`] is over.
pub fn ahead_done(read: bool) {
    let drive = drive();
    if let Some((entry, block)) = drive.ahead.take()
        && read
    {
        drive.held[entry] = block;
    }
}

pub fn read_failed() {
    drive().failed = true;
}

/// Sector `index` of the image, from the cache or from the host.
fn sector(index: usize) -> Option<&'static [u8]> {
    let block = index / (BLOCK / SECTOR);
    if index >= drive().sectors {
        return None;
    }
    // It is on its way: the host waits for it instead of reading it again.
    if let Some((entry, ahead)) = drive().ahead
        && ahead == block
    {
        drive().wanted = (entry, block);
        fetch();
    }
    drive().last = block;
    let entry = match drive().held.iter().position(|&held| held == block) {
        Some(entry) => entry,
        None => {
            let drive = drive();
            let entry = replace(drive);
            drive.held[entry] = usize::MAX;
            drive.wanted = (entry, block);
            drive.failed = false;
            fetch();
            let drive = self::drive();
            if drive.failed {
                return None;
            }
            drive.held[entry] = block;
            entry
        }
    };
    let from = index % (BLOCK / SECTOR) * SECTOR;
    drive().cache.get(entry)?.0.get(from..from + SECTOR)
}

/// Wait for the host to fill [`wanted`].
#[cfg(target_os = "none")]
fn fetch() {
    // SAFETY: the core, which reads, runs on its own stack.
    unsafe { crate::coroutine::suspend() };
}

/// A PC reads the image at once.
#[cfg(not(target_os = "none"))]
fn fetch() {
    let (offset, into) = wanted();
    if !crate::pc::read(offset, into) {
        read_failed();
    }
}

/// Minutes, seconds and frames at `msf`, as a sector count.
///
/// # Safety
/// `msf` points at three bytes.
unsafe fn sectors(msf: *const u8) -> usize {
    // SAFETY: per the caller.
    let [m, s, f] = unsafe { msf.cast::<[u8; 3]>().read() };
    (usize::from(m) * 60 + usize::from(s)) * 75 + usize::from(f)
}

#[unsafe(no_mangle)]
extern "C" fn ISOinit() -> c_int {
    0
}

#[unsafe(no_mangle)]
extern "C" fn ISOshutdown() -> c_int {
    0
}

#[unsafe(no_mangle)]
extern "C" fn ISOopen(_name: *const c_char) -> c_int {
    0
}

#[unsafe(no_mangle)]
extern "C" fn ISOclose() -> c_int {
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ISOgetTN(buffer: *mut u8) -> c_int {
    // SAFETY: the first and last track, two bytes.
    unsafe { buffer.cast::<[u8; 2]>().write([1, drive().tracks as u8]) };
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ISOgetTD(track: c_int, buffer: *mut u8) -> c_int {
    // Track 0 asks for the end of the disc.
    let drive = drive();
    let start = match usize::try_from(track) {
        Ok(0) => drive.sectors,
        Ok(n) => drive.starts.get(n.min(drive.tracks) - 1).copied().unwrap_or(0) as usize,
        Err(_) => return -1,
    };
    let at = PREGAP + start;
    // SAFETY: three bytes.
    unsafe {
        buffer.cast::<[u8; 3]>().write([
            (at / 75 / 60) as u8,
            (at / 75 % 60) as u8,
            (at % 75) as u8,
        ])
    };
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ISOreadTrack(time: *const u8, buffer: *mut u8) -> c_int {
    // SAFETY: the core passes a time of three bytes.
    let at = unsafe { sectors(time) };
    let Some(source) = at.checked_sub(PREGAP).and_then(sector) else {
        return -1;
    };
    if buffer.is_null() {
        drive().sector.copy_from_slice(source);
    } else {
        // SAFETY: a buffer of one raw sector.
        unsafe { core::ptr::copy_nonoverlapping(source.as_ptr(), buffer, SECTOR) };
    }
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ISOreadCDDA(time: *const u8, buffer: *mut u8) -> c_int {
    // SAFETY: the core passes a time of three bytes.
    let at = unsafe { sectors(time) };
    // An audio sector is its samples, all of it. Silence outside the image.
    match at.checked_sub(PREGAP).and_then(sector) {
        // SAFETY: a buffer of one raw sector.
        Some(source) => unsafe { core::ptr::copy_nonoverlapping(source.as_ptr(), buffer, SECTOR) },
        // SAFETY: the same.
        None => unsafe { buffer.write_bytes(0, SECTOR) },
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn ISOreadSub(_time: *const u8, _buffer: *mut c_void) -> c_int {
    -1
}

unsafe extern "C" fn sector_data() -> *mut c_void {
    // SAFETY: inside the sector buffer.
    unsafe { drive().sector.as_mut_ptr().add(SYNC).cast() }
}

/// The sector last read without a buffer.
#[unsafe(no_mangle)]
static ISOgetBuffer: unsafe extern "C" fn() -> *mut c_void = sector_data;

/// `struct CdrStat` in `plugins.h`.
#[repr(C)]
struct CdrStat {
    kind: u32,
    status: u32,
    no_disc: u8,
    mode1: u8,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ISOgetStatus(stat: *mut CdrStat) -> c_int {
    unsafe extern "C" {
        fn CDR__getStatus(stat: *mut CdrStat) -> c_int;
    }
    // SAFETY: the core's own structure.
    unsafe {
        CDR__getStatus(stat);
        (*stat).kind = 1; // a data track
        (*stat).no_disc = 0;
        (*stat).mode1 = 0;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_of_a_sheet() {
        let sheet = b"FILE \"a.img\" BINARY\r\n  TRACK 01 MODE2/2352\r\n    INDEX 01 00:00:00\r\n  TRACK 02 AUDIO\r\n    INDEX 00 59:45:59\r\n    INDEX 01 59:47:59\r\n";
        let mut starts = [0; TRACKS];
        assert_eq!(parse_tracks(sheet, &mut starts), 2);
        assert_eq!(starts[..2], [0, (59 * 60 + 47) * 75 + 59]);
    }
}
