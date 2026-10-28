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

pub(crate) const PRG_RAM_BYTES: usize = 8 * 1024;
pub(crate) const CHR_RAM_BYTES: usize = 8 * 1024;
pub(crate) const AUDIO_SAMPLES_MAX: usize = 882;

// A fetched line job fits inside the existing indexed-row storage.
const _: () = assert!(core::mem::size_of::<LineJob>() <= 256);

#[derive(Clone, Copy)]
enum PendingPixels {
    Indices([u8; 256]),
    Job(LineJob),
}

/// One NES line waiting to be packed into its strip row.
#[derive(Clone, Copy)]
pub(crate) struct PendingLine {
    row: usize,
    pixels: PendingPixels,
    palette: u8,
}

const PENDING_NONE: PendingLine = PendingLine {
    row: 0,
    pixels: PendingPixels::Indices([0; 256]),
    palette: 0,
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
fn record_line_copy(line: &mut PendingLine, source: &[u8; 256]) {
    let PendingPixels::Indices(destination) = &mut line.pixels else {
        return;
    };
    if let Some(dst) = destination.get_mut(8..248) {
        dst.copy_from_slice(&source[8..248]);
    }
}

#[inline(never)]
#[panic_unproven(reason = "line-job copy may lower to __aeabi_memcpy outside the overlay")]
fn record_job_copy(line: &mut PendingLine, job: &LineJob) {
    line.pixels = PendingPixels::Job(*job);
}

/// Staged line data packed into caller-owned strip rows at strip completion.
pub(crate) struct LineRing {
    lines: [PendingLine; raw_pixels::STRIP_HEIGHT],
    palettes: [[u16; 64]; PALETTE_SLOTS],
    palette_count: usize,
    produced: usize,
    packed: usize,
}

impl LineRing {
    #[no_panic]
    const fn new() -> Self {
        Self {
            lines: [PENDING_NONE; raw_pixels::STRIP_HEIGHT],
            palettes: [[0; 64]; PALETTE_SLOTS],
            palette_count: 0,
            produced: 0,
            packed: 0,
        }
    }

    /// Stores a palette snapshot and returns its slot. Core 0 only.
    #[no_panic]
    fn push_palette(&mut self, palette: &[u16; 64]) -> u8 {
        let slot = self.palette_count.min(PALETTE_SLOTS - 1);
        self.palette_count = slot + 1;
        let Some(dst) = self.palettes.get_mut(slot) else {
            return 0;
        };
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

/// Packs next staged line into active strip. Returns false when empty.
#[no_panic]
fn pack_one(ring: &mut LineRing, rows: &mut [PixelRow]) -> bool {
    let packed = ring.packed;
    if packed >= ring.produced {
        return false;
    }
    let Some(line) = ring.lines.get(packed) else {
        return false;
    };
    let Some(row) = rows.get_mut(line.row) else {
        ring.packed += 1;
        return true;
    };
    let Some(palette) = ring.palettes.get(usize::from(line.palette)) else {
        ring.packed += 1;
        return true;
    };
    match line.pixels {
        PendingPixels::Job(job) => {
            let mut indices = [0_u8; 256];
            supren_nes::nes::render_line_job(&job, &mut indices);
            pack_row(row, palette, &indices);
        }
        PendingPixels::Indices(indices) => pack_row(row, palette, &indices),
    }
    ring.packed += 1;
    true
}

/// Host state borrowed by the NES instance. Writable RAM lives in the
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
    strip_active: bool,
    strip_len: usize,
    strip_y0: i32,
    strip_display_h: i32,
    ring: LineRing,
    palette_id: u8,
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
            strip_active: false,
            strip_len: 0,
            strip_y0: 0,
            strip_display_h: 0,
            ring: LineRing::new(),
            palette_id: 0,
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
        (self.strip_active, self.audio_len)
    }

    #[no_panic]
    pub(crate) fn begin_strip(&mut self, rows: &mut [PixelRow], window_y0: i32, display_h: i32) {
        self.strip_active = true;
        self.strip_len = rows.len().min(raw_pixels::STRIP_HEIGHT);
        self.strip_y0 = window_y0;
        self.strip_display_h = display_h;
        self.ring.palette_count = 0;
        self.ring.produced = 0;
        self.ring.packed = 0;
        self.palette_id = self.ring.push_palette(&self.palette);
    }

    #[no_panic]
    pub(crate) fn end_strip(&mut self, rows: &mut [PixelRow]) {
        while pack_one(&mut self.ring, rows) {}
        self.ring.produced = 0;
        self.ring.packed = 0;
        self.strip_active = false;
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
        if !self.strip_active || !(8..232).contains(&y) {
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
        let produced = self.ring.produced;
        if produced >= raw_pixels::STRIP_HEIGHT {
            return None;
        }
        let Some(line) = self.ring.lines.get_mut(produced) else {
            return None;
        };
        line.row = row_index as usize;
        line.palette = self.palette_id;
        Some(produced)
    }

    #[no_panic]
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        let Some(produced) = self.prepare_line(y, mask) else {
            return;
        };
        let Some(line) = self.ring.lines.get_mut(produced) else {
            return;
        };
        record_line_copy(line, indices);
        self.ring.produced = produced + 1;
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
        let Some(line) = self.ring.lines.get_mut(produced) else {
            return false;
        };
        record_job_copy(line, job);
        self.ring.produced = produced + 1;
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
        for (destination, source) in self.audio_samples.iter_mut().zip(samples.iter()).take(len) {
            *destination = *source;
        }
        self.audio_len = len;
    }
}

#[cfg(test)]
mod lifecycle_tests {
    extern crate std;

    use super::*;
    use supren_render::raw_pixels::PixelRow;

    #[test]
    fn end_strip_packs_synchronously() {
        let mut host = super::super::tests::host();
        let mut rows = [[[0; 3]; raw_pixels::STRIP_WIDTH / 2]; raw_pixels::STRIP_HEIGHT];
        host.begin_strip(&mut rows, 0, 240);
        host.end_strip(&mut rows);
        assert_eq!(host.ring.produced, 0);
        assert_eq!(host.ring.packed, 0);
    }

    #[test]
    fn line_job_publication_copies_union_kind_before_reader_consumes_it() {
        let mut host = std::boxed::Box::new(super::super::tests::host());
        let mut rows = [[[0; 3]; raw_pixels::STRIP_WIDTH / 2]; raw_pixels::STRIP_HEIGHT];
        host.begin_strip(&mut rows, 0, 240);

        // A nonzero mask distinguishes this union arm from treating the same
        // bytes as raw indexed pixels.
        let mut job = LineJob::default();
        job.mask = 0xe1;
        let expected_job = job;
        assert!(Host::draw_line_job(&mut *host, 8, &job));
        job.mask = 0x00;
        assert_eq!(job.mask, 0x00);

        assert_eq!(host.ring.produced, 1);
        let pending = &host.ring.lines[0];
        let PendingPixels::Job(copied) = pending.pixels else {
            panic!("expected copied line job");
        };
        assert_eq!(copied.mask, expected_job.mask);
        let palette = host.ring.palettes[usize::from(pending.palette)];

        let mut source = [0; 256];
        supren_nes::nes::render_line_job(&expected_job, &mut source);
        let mut expected: PixelRow = [[0; 3]; raw_pixels::STRIP_WIDTH / 2];
        pack_row(&mut expected, &palette, &source);
        host.end_strip(&mut rows);
        assert_eq!(rows[8], expected);
    }
}
