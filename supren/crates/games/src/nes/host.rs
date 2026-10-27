/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridge and strip-output host for the owned NES core.

use supren_nes::cartridge::Region;
use supren_nes::instance::Host;
use supren_nes::output::LineJob;
use supren_no_panic::{no_panic, panic_unproven};
use supren_render::raw_pixels::{self, PixelRow};

use crate::gameboy::{audio::AudioRing, cart::cache::SectorCache};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

pub(crate) const PRG_RAM_BYTES: usize = 8 * 1024;
pub(crate) const CHR_RAM_BYTES: usize = 8 * 1024;
pub(crate) const AUDIO_SAMPLES_MAX: usize = 882;

// A fetched line job fits inside the existing indexed-row storage.
const _: () = assert!(core::mem::size_of::<LineJob>() <= 256);

#[derive(Clone, Copy)]
union PendingPixels {
    indices: [u8; 256],
    job: LineJob,
}

/// One NES line waiting to be packed into its strip row.
#[derive(Clone, Copy)]
pub(crate) struct PendingLine {
    row: usize,
    pixels: PendingPixels,
    palette: u8,
    is_job: bool,
}

const PENDING_NONE: PendingLine = PendingLine {
    row: 0,
    pixels: PendingPixels { indices: [0; 256] },
    palette: 0,
    is_job: false,
};

/// Palette snapshots kept per strip. The palette is rebuilt at most once per
/// line, and each strip has one snapshot at its start, so this never overflows.
const PALETTE_SLOTS: usize = raw_pixels::STRIP_HEIGHT + 1;

/// NES source row is 256 pixels; crop `[8, 248)` into 240 display pixels,
/// which are 120 pairs of source indices.
#[no_panic]
fn pack_row(row: &mut PixelRow, palette: &[u16; 64], indices: &[u8; 256]) {
    let Some(visible) = indices.get(8..248) else {
        return;
    };
    for (pair, src) in row.iter_mut().zip(visible.chunks_exact(2)) {
        let left = palette[usize::from(src[0] & 63)];
        let right = palette[usize::from(src[1] & 63)];
        pair[0] = (left >> 4) as u8;
        pair[1] = ((left as u8 & 0x0f) << 4) | (right >> 8) as u8;
        pair[2] = right as u8;
    }
}

/// Copies one line's palette snapshot and 240 display source indices.
/// Kept out of the prover-checked draw path: LLVM lowers these copy loops to
/// `__aeabi_memcpy`, a call into another overlay that the prover cannot verify.
#[inline(never)]
#[panic_unproven(reason = "copy loops lower to __aeabi_memcpy in another overlay")]
fn record_line_copy(line: &mut PendingLine, indices: &[u8; 256]) {
    // SAFETY: this path selects the indexed member before publication.
    if let Some(dst) = unsafe { &mut line.pixels.indices }.get_mut(8..248) {
        dst.copy_from_slice(&indices[8..248]);
    }
}

#[inline(never)]
#[panic_unproven(reason = "line-job copy may lower to __aeabi_memcpy outside the overlay")]
fn record_job_copy(line: &mut PendingLine, job: &LineJob) {
    // SAFETY: the producer exclusively owns this unpublished slot. A typed
    // write initializes the job before is_job and produced publish its tag.
    unsafe { (&raw mut line.pixels.job).write(*job) };
}

/// Line handoff between the NES step on core 0 and the line packer on core 1.
///
/// Core 0 fills slot `produced` and then publishes it with a Release store.
/// The packer reads slots below `produced` (Acquire) and publishes `packed`
/// after writing each strip row. `end_strip` waits for `packed == produced`
/// before the strip can be sent, then resets both counters.
pub(crate) struct LineRing {
    lines: UnsafeCell<[PendingLine; raw_pixels::STRIP_HEIGHT]>,
    palettes: UnsafeCell<[[u16; 64]; PALETTE_SLOTS]>,
    palette_count: usize,
    rows: AtomicUsize,
    produced: AtomicUsize,
    packed: AtomicUsize,
}

impl LineRing {
    #[no_panic]
    const fn new() -> Self {
        Self {
            lines: UnsafeCell::new([PENDING_NONE; raw_pixels::STRIP_HEIGHT]),
            palettes: UnsafeCell::new([[0; 64]; PALETTE_SLOTS]),
            palette_count: 0,
            rows: AtomicUsize::new(0),
            produced: AtomicUsize::new(0),
            packed: AtomicUsize::new(0),
        }
    }

    /// Stores a palette snapshot and returns its slot. Core 0 only.
    #[no_panic]
    fn push_palette(&mut self, palette: &[u16; 64]) -> u8 {
        let slot = self.palette_count.min(PALETTE_SLOTS - 1);
        self.palette_count = slot + 1;
        // SAFETY: slot is below PALETTE_SLOTS. The packer reads a slot only
        // after a line that names it is published, and pushes happen before
        // that publish.
        let dst = unsafe { &mut *self.palettes.get().cast::<[u16; 64]>().add(slot) };
        copy_palette(dst, palette);
        slot as u8
    }
}

/// Copies one palette snapshot. Kept in a helper for the same reason as
/// `record_line_copy`: LLVM lowers the copy to `__aeabi_memcpy`.
#[inline(never)]
#[panic_unproven(reason = "copy loops lower to __aeabi_memcpy in another overlay")]
fn copy_palette(dst: &mut [u16; 64], palette: &[u16; 64]) {
    *dst = *palette;
}

/// Ring the core-1 packer reads. Null when no strip is in flight.
static ACTIVE_RING: AtomicPtr<LineRing> = AtomicPtr::new(core::ptr::null_mut());
/// Single packer holds this while it may dereference ACTIVE_RING. Closing a
/// strip clears the pointer and waits for this reader before resetting memory.
static READING_RING: AtomicBool = AtomicBool::new(false);
/// Set by the core-1 packer task once it runs. Until then strips pack inline.
static PACKER_RUNNING: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
static TEST_PAUSE_STAGE: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
static TEST_REACHED_STAGE: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
fn test_pause(stage: usize) {
    if TEST_PAUSE_STAGE.load(Ordering::Acquire) == stage {
        TEST_REACHED_STAGE.store(stage, Ordering::Release);
        while TEST_PAUSE_STAGE.load(Ordering::Acquire) == stage {
            core::hint::spin_loop();
        }
    }
}

/// Packs one recorded line from `ring` into its strip row. Returns false when
/// no recorded line is waiting.
#[no_panic]
fn pack_one(ring: &LineRing) -> bool {
    let packed = ring.packed.load(Ordering::Relaxed);
    if packed >= ring.produced.load(Ordering::Acquire) {
        return false;
    }
    let rows = ring.rows.load(Ordering::Relaxed) as *mut PixelRow;
    // SAFETY: slot `packed` is below the Acquire-loaded `produced`, so core 0
    // finished writing it and will not touch it again this strip. `rows` is
    // the strip buffer that begin_strip borrowed; end_strip keeps it alive
    // until `packed` reaches `produced`.
    let line = unsafe { &*ring.lines.get().cast::<PendingLine>().add(packed) };
    // SAFETY: draw_line checked line.row against the strip length.
    let row = unsafe { &mut *rows.add(line.row) };
    // SAFETY: palette slots below the current count are written by core 0
    // before the line that names them is published.
    let palette = unsafe {
        &*ring
            .palettes
            .get()
            .cast::<[u16; 64]>()
            .add(usize::from(line.palette))
    };
    if line.is_job {
        let mut indices = [0_u8; 256];
        // SAFETY: is_job is published only after the entire job is copied.
        supren_nes::nes::render_line_job(unsafe { &line.pixels.job }, &mut indices);
        pack_row(row, palette, &indices);
    } else {
        // SAFETY: the indexed path publishes only initialized indexed data.
        pack_row(row, palette, unsafe { &line.pixels.indices });
    }
    ring.packed.store(packed + 1, Ordering::Release);
    true
}

/// Packs the next recorded NES line on the active strip, if any. Called by the
/// core-1 packer task.
#[no_panic]
pub fn pack_next_line() -> bool {
    // Idle check never dereferences the pointer. Reload after announcing the
    // reader so end_strip can either exclude us or wait for us.
    if ACTIVE_RING.load(Ordering::Relaxed).is_null() {
        return false;
    }
    #[cfg(test)]
    test_pause(1);
    if READING_RING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
        .is_err()
    {
        return false;
    }
    #[cfg(test)]
    test_pause(2);
    let ring = ACTIVE_RING.load(Ordering::SeqCst);
    // SAFETY: end_strip clears ACTIVE_RING then waits for READING_RING to
    // clear. SeqCst orders reader announcement against pointer removal: if
    // we see the old pointer, end_strip must see our reader or its completion.
    let packed = if let Some(ring) = unsafe { ring.as_ref() } {
        pack_one(ring)
    } else {
        false
    };
    READING_RING.store(false, Ordering::SeqCst);
    packed
}

/// Records that the core-1 packer is running, so strips use it.
#[no_panic]
pub fn mark_line_packer_running() {
    PACKER_RUNNING.store(true, Ordering::Release);
}

/// Host state stored with the pinned NES instance. Writable RAM lives in the
/// exclusive session scratch; ROM bytes come from the shared sector cache.
pub(crate) struct NesHost {
    cache: SectorCache,
    prg_ram: &'static mut [u8; PRG_RAM_BYTES],
    chr_ram: &'static mut [u8; CHR_RAM_BYTES],
    audio_samples: &'static mut [u8; AUDIO_SAMPLES_MAX],
    audio_len: usize,
    audio_ring: &'static AudioRing,
    region: Region,
    palette: [u16; 64],
    palette_mask: u8,
    strip_rows: usize,
    strip_len: usize,
    strip_y0: i32,
    strip_display_h: i32,
    ring: LineRing,
    palette_id: u8,
    async_pack: bool,
    #[cfg(test)]
    trace: supren_nes::bench::BenchHost,
}

impl NesHost {
    #[no_panic]
    pub(crate) fn new(
        cache: SectorCache,
        prg_ram: &'static mut [u8; PRG_RAM_BYTES],
        chr_ram: &'static mut [u8; CHR_RAM_BYTES],
        audio_samples: &'static mut [u8; AUDIO_SAMPLES_MAX],
        audio_ring: &'static AudioRing,
    ) -> Self {
        Self {
            cache,
            prg_ram,
            chr_ram,
            audio_samples,
            audio_len: 0,
            audio_ring,
            region: Region::Ntsc,
            palette: [0; 64],
            palette_mask: 0xff,
            strip_rows: 0,
            strip_len: 0,
            strip_y0: 0,
            strip_display_h: 0,
            ring: LineRing::new(),
            palette_id: 0,
            async_pack: false,
            #[cfg(test)]
            trace: supren_nes::bench::BenchHost::new(supren_nes::bench::BenchCase::BusyBg),
        }
    }

    #[no_panic]
    pub(crate) fn set_region(&mut self, region: Region) {
        self.region = region;
        self.palette_mask = 0xff;
    }

    #[cfg(test)]
    pub(crate) fn cached_palette_mask(&self) -> u8 {
        self.palette_mask
    }

    #[cfg(test)]
    pub(crate) fn test_trace(&self) -> &supren_nes::bench::BenchHost {
        &self.trace
    }

    #[cfg(test)]
    pub(crate) fn test_output_state(&self) -> (bool, usize) {
        (self.strip_rows != 0, self.audio_len)
    }

    #[no_panic]
    pub(crate) fn begin_strip(&mut self, rows: &mut [PixelRow], window_y0: i32, display_h: i32) {
        self.strip_rows = rows.as_mut_ptr() as usize;
        self.strip_len = rows.len().min(raw_pixels::STRIP_HEIGHT);
        self.strip_y0 = window_y0;
        self.strip_display_h = display_h;
        self.ring.rows.store(self.strip_rows, Ordering::Relaxed);
        self.ring.palette_count = 0;
        self.palette_id = self.ring.push_palette(&self.palette);
        self.async_pack = PACKER_RUNNING.load(Ordering::Acquire);
        if self.async_pack {
            ACTIVE_RING.store(&raw mut self.ring, Ordering::SeqCst);
        }
    }

    #[no_panic]
    pub(crate) fn end_strip(&mut self) {
        if self.async_pack {
            while self.ring.packed.load(Ordering::Acquire)
                != self.ring.produced.load(Ordering::Relaxed)
            {
                core::hint::spin_loop();
            }
            ACTIVE_RING.store(core::ptr::null_mut(), Ordering::SeqCst);
            while READING_RING.load(Ordering::SeqCst) {
                core::hint::spin_loop();
            }
        } else {
            while pack_one(&self.ring) {}
        }
        self.ring.produced.store(0, Ordering::Relaxed);
        self.ring.packed.store(0, Ordering::Relaxed);
        self.strip_rows = 0;
        self.strip_len = 0;
        self.strip_y0 = 0;
        self.strip_display_h = 0;
    }

    #[no_panic]
    pub(crate) fn take_audio_samples(&mut self) -> (&'static AudioRing, &[u8]) {
        let len = self.audio_len.min(self.audio_samples.len());
        self.audio_len = 0;
        (self.audio_ring, &self.audio_samples[..len])
    }

    #[no_panic]
    fn prepare_line(&mut self, y: u16, mask: u8) -> Option<usize> {
        if self.strip_rows == 0 || !(8..232).contains(&y) {
            return None;
        }
        let top = (self.strip_display_h - 224) / 2;
        let screen_y = top + i32::from(y) - 8;
        let row_index = screen_y - self.strip_y0;
        if row_index < 0 || row_index as usize >= self.strip_len {
            return None;
        }
        let palette_mask = mask & 0xe1;
        if self.palette_mask != palette_mask {
            for (index, color) in self.palette.iter_mut().enumerate() {
                let argb = supren_nes::output::rgb(index as u8, palette_mask, self.region);
                *color = ((((argb >> 20) & 0x0f) << 8)
                    | (((argb >> 12) & 0x0f) << 4)
                    | ((argb >> 4) & 0x0f)) as u16;
            }
            self.palette_mask = palette_mask;
            self.palette_id = self.ring.push_palette(&self.palette);
        }
        let produced = self.ring.produced.load(Ordering::Relaxed);
        if produced >= raw_pixels::STRIP_HEIGHT {
            return None;
        }
        // SAFETY: this slot is not visible to the worker until publication.
        let line = unsafe { &mut *self.ring.lines.get().cast::<PendingLine>().add(produced) };
        line.row = row_index as usize;
        line.palette = self.palette_id;
        Some(produced)
    }

    #[no_panic]
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        let Some(produced) = self.prepare_line(y, mask) else {
            return;
        };
        // SAFETY: prepare_line selected the next unpublished slot.
        let line = unsafe { &mut *self.ring.lines.get().cast::<PendingLine>().add(produced) };
        if !core::ptr::eq(indices, unsafe { &line.pixels.indices }) {
            record_line_copy(line, indices);
        }
        line.is_job = false;
        self.ring.produced.store(produced + 1, Ordering::Release);
    }
}

impl Host for NesHost {
    const ROM_PREFETCH: bool = true;
    const LINE_JOBS: bool = true;

    #[no_panic]
    fn draw_line_job(&mut self, y: u16, job: &LineJob) -> bool {
        let Some(produced) = self.prepare_line(y, job.mask) else {
            return false;
        };
        #[cfg(test)]
        {
            let mut indices = [0; 256];
            supren_nes::nes::render_line_job(job, &mut indices);
            self.trace.draw_line(y, &indices, job.mask);
        }
        // SAFETY: the selected slot is unpublished and exclusively produced.
        let line = unsafe { &mut *self.ring.lines.get().cast::<PendingLine>().add(produced) };
        record_job_copy(line, job);
        line.is_job = true;
        self.ring.produced.store(produced + 1, Ordering::Release);
        true
    }

    #[no_panic]
    #[inline(always)]
    fn rom_prefetch(&mut self, offset: u32, out: &mut [u8; 16]) -> bool {
        self.cache.copy_rom_line(offset, out)
    }

    #[no_panic]
    fn rom_len(&self) -> u32 {
        self.cache.rom_len()
    }

    /// The next free ring slot, while a strip is active. The core renders the
    /// line's indices here, so draw_line needs no copy.
    #[no_panic]
    fn line_buffer(&mut self) -> Option<&mut [u8; 256]> {
        if self.strip_rows == 0 {
            return None;
        }
        let produced = self.ring.produced.load(Ordering::Relaxed);
        if produced >= raw_pixels::STRIP_HEIGHT {
            return None;
        }
        // SAFETY: slot `produced` is not published until draw_line stores
        // `produced + 1`, and the packer reads only published slots.
        Some(unsafe {
            &mut (*self.ring.lines.get().cast::<PendingLine>().add(produced))
                .pixels
                .indices
        })
    }

    #[panic_unproven(reason = "a ROM cache miss reads the firmware's SD card")]
    #[inline(always)]
    fn rom_read(&mut self, offset: u32) -> u8 {
        self.cache.read_rom(offset)
    }

    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn rom_read_row(&mut self, offset: u32) -> u16 {
        self.cache.read_rom_row(offset)
    }

    #[no_panic]
    fn prg_ram_len(&self) -> u32 {
        self.prg_ram.len() as u32
    }

    #[no_panic]
    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.prg_ram
            .get(usize::from(offset))
            .copied()
            .unwrap_or(0xff)
    }

    #[no_panic]
    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        if let Some(byte) = self.prg_ram.get_mut(usize::from(offset)) {
            *byte = value;
        }
    }

    #[no_panic]
    fn chr_ram_len(&self) -> u32 {
        self.chr_ram.len() as u32
    }

    #[no_panic]
    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram.get(offset as usize).copied().unwrap_or(0xff)
    }

    #[no_panic]
    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        if let Some(byte) = self.chr_ram.get_mut(offset as usize) {
            *byte = value;
        }
    }

    #[inline(never)]
    #[no_panic]
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.host.draw_line")
    )]
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        #[cfg(test)]
        Host::draw_line(&mut self.trace, y, indices, mask);
        #[cfg(feature = "nes-diagnostics")]
        let t0 = embassy_time::Instant::now();
        NesHost::draw_line(self, y, indices, mask);
        #[cfg(feature = "nes-diagnostics")]
        super::diag::pixel_time(t0.elapsed().as_micros() as u32);
    }

    #[no_panic]
    fn audio(&mut self, samples: &[u8]) {
        #[cfg(test)]
        Host::audio(&mut self.trace, samples);
        let len = samples.len().min(self.audio_samples.len());
        // SAFETY: separate core-output and host-staging allocations, both
        // valid for `len` bytes. Use the overlay-safe libc boundary.
        unsafe {
            supren_nes::nes_default::nes_memcpy(
                self.audio_samples.as_mut_ptr().cast(),
                samples.as_ptr().cast(),
                len,
            );
        }
        self.audio_len = len;
    }
}

#[cfg(test)]
mod lifecycle_tests {
    extern crate std;

    use super::*;
    use core::sync::atomic::AtomicBool;
    use std::sync::Mutex;
    use std::thread;
    use supren_render::raw_pixels::PixelRow;

    static LOCK: Mutex<()> = Mutex::new(());

    fn wait_for(stage: usize) {
        while TEST_REACHED_STAGE.load(Ordering::Acquire) != stage {
            thread::yield_now();
        }
    }

    fn pause_at(stage: usize) {
        TEST_REACHED_STAGE.store(0, Ordering::Relaxed);
        TEST_PAUSE_STAGE.store(stage, Ordering::Release);
    }

    fn resume() {
        TEST_PAUSE_STAGE.store(0, Ordering::Release);
    }

    fn rows() -> &'static mut [PixelRow; raw_pixels::STRIP_HEIGHT] {
        std::boxed::Box::leak(std::boxed::Box::new(
            [[[0; 3]; raw_pixels::STRIP_WIDTH / 2]; raw_pixels::STRIP_HEIGHT],
        ))
    }

    fn reset_globals() {
        resume();
        ACTIVE_RING.store(core::ptr::null_mut(), Ordering::SeqCst);
        READING_RING.store(false, Ordering::SeqCst);
        PACKER_RUNNING.store(false, Ordering::SeqCst);
        TEST_REACHED_STAGE.store(0, Ordering::Relaxed);
    }

    #[test]
    fn idle_reader_reloads_null_after_strip_closes() {
        let _guard = LOCK.lock().unwrap();
        reset_globals();
        let mut host = std::boxed::Box::new(super::super::tests::host());
        PACKER_RUNNING.store(true, Ordering::Release);
        host.begin_strip(rows(), 0, 240);

        pause_at(1);
        let reader = thread::spawn(pack_next_line);
        wait_for(1);
        host.end_strip();
        assert!(ACTIVE_RING.load(Ordering::SeqCst).is_null());

        resume();
        assert!(!reader.join().unwrap());
        assert!(!READING_RING.load(Ordering::SeqCst));
        reset_globals();
    }

    #[test]
    fn end_strip_waits_for_announced_reader() {
        let _guard = LOCK.lock().unwrap();
        reset_globals();
        let mut host = std::boxed::Box::new(super::super::tests::host());
        PACKER_RUNNING.store(true, Ordering::Release);
        host.begin_strip(rows(), 0, 240);

        pause_at(2);
        let reader = thread::spawn(pack_next_line);
        wait_for(2);
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let close_done = done.clone();
        let closer = thread::spawn(move || {
            let mut host = host;
            host.end_strip();
            close_done.store(true, Ordering::Release);
        });
        while !ACTIVE_RING.load(Ordering::SeqCst).is_null() {
            thread::yield_now();
        }
        assert!(READING_RING.load(Ordering::SeqCst));
        assert!(!done.load(Ordering::Acquire));

        resume();
        assert!(!reader.join().unwrap());
        closer.join().unwrap();
        assert!(done.load(Ordering::Acquire));
        reset_globals();
    }

    #[test]
    fn synchronous_fallback_never_publishes_active_ring() {
        let _guard = LOCK.lock().unwrap();
        reset_globals();
        let mut host = super::super::tests::host();
        let rows = rows();
        host.begin_strip(rows, 0, 240);
        assert!(ACTIVE_RING.load(Ordering::SeqCst).is_null());

        host.end_strip();
        assert!(ACTIVE_RING.load(Ordering::SeqCst).is_null());
        assert_eq!(host.ring.produced.load(Ordering::Relaxed), 0);
        assert_eq!(host.ring.packed.load(Ordering::Relaxed), 0);
        reset_globals();
    }

    #[test]
    fn line_job_publication_copies_union_kind_before_reader_consumes_it() {
        let _guard = LOCK.lock().unwrap();
        reset_globals();
        let mut host = std::boxed::Box::new(super::super::tests::host());
        let mut rows = [[[0; 3]; raw_pixels::STRIP_WIDTH / 2]; raw_pixels::STRIP_HEIGHT];
        host.begin_strip(&mut rows, 0, 240);

        // LineJob contains only integer-backed POD fields, so all-zero bytes
        // form a valid job. A nonzero mask distinguishes this union arm from
        // treating the same bytes as raw indexed pixels.
        let mut job: LineJob = unsafe { core::mem::MaybeUninit::zeroed().assume_init() };
        job.mask = 0xe1;
        let expected_job = job;
        assert!(Host::draw_line_job(&mut *host, 8, &job));
        job.mask = 0x00;
        assert_eq!(job.mask, 0x00);

        assert_eq!(host.ring.produced.load(Ordering::Acquire), 1);
        let pending = unsafe { &*host.ring.lines.get().cast::<PendingLine>() };
        assert!(pending.is_job);
        let copied = unsafe { &pending.pixels.job };
        assert_eq!(copied.mask, expected_job.mask);
        let palette = unsafe { (*host.ring.palettes.get())[usize::from(pending.palette)] };

        let mut source = [0; 256];
        supren_nes::nes::render_line_job(&expected_job, &mut source);
        let mut expected: PixelRow = [[0; 3]; raw_pixels::STRIP_WIDTH / 2];
        pack_row(&mut expected, &palette, &source);
        host.end_strip();
        assert_eq!(rows[8], expected);
        reset_globals();
    }
}
