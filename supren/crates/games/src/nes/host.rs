/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridge and line-output host for the NES core, used on the runner task.

use supren_nes::cartridge::Region;
use supren_nes::instance::Host;
use supren_no_panic::{no_panic, panic_unproven};
use supren_render::raw_pixels::PixelRow;

use super::queue::{LineQueue, VISIBLE};
use crate::gameboy::{audio::AudioRing, cart::cache::SectorCache};

pub(crate) const PRG_RAM_BYTES: usize = 8 * 1024;
pub(crate) const CHR_RAM_BYTES: usize = 8 * 1024;
pub(crate) const AUDIO_SAMPLES_MAX: usize = 882;
/// Source lines shown: 224 of 240, the usual overscan crop.
pub(crate) const FIRST_LINE: u8 = 8;
pub(crate) const LAST_LINE: u8 = 232;

/// A row of RGB444 colors for one PPU palette mask, cached across lines:
/// the mask's color-relevant bits (emphasis, grayscale) rarely change.
pub(crate) struct Palette {
    colors: [u16; 64],
    /// The mask `colors` is for; 0xff (never a masked value) when stale.
    mask: u8,
    region: Region,
}

impl Palette {
    #[no_panic]
    pub(crate) const fn new() -> Self {
        Self {
            colors: [0; 64],
            mask: 0xff,
            region: Region::Ntsc,
        }
    }

    #[no_panic]
    pub(crate) fn set_region(&mut self, region: Region) {
        self.region = region;
        self.mask = 0xff;
    }

    #[cfg(test)]
    pub(crate) fn cached_mask(&self) -> u8 {
        self.mask
    }

    /// The colors for PPU mask `mask`.
    #[no_panic]
    pub(crate) fn colors(&mut self, mask: u8) -> &[u16; 64] {
        let mask = mask & 0xe1;
        if self.mask != mask {
            for (index, color) in self.colors.iter_mut().enumerate() {
                let argb = supren_nes::output::rgb(index as u8, mask, self.region);
                *color = ((((argb >> 20) & 0x0f) << 8)
                    | (((argb >> 12) & 0x0f) << 4)
                    | ((argb >> 4) & 0x0f)) as u16;
            }
            self.mask = mask;
        }
        &self.colors
    }
}

/// Packs a line's 240 visible palette indices into a display row.
#[no_panic]
pub(crate) fn pack_row(row: &mut PixelRow, colors: &[u16; 64], pixels: &[u8; VISIBLE]) {
    for (pair, src) in row.iter_mut().zip(pixels.as_chunks::<2>().0) {
        let left = colors[usize::from(src[0] & 63)];
        let right = colors[usize::from(src[1] & 63)];
        pair[0] = (left >> 4) as u8;
        pair[1] = ((left as u8 & 0x0f) << 4) | (right >> 8) as u8;
        pair[2] = right as u8;
    }
}

/// Host state borrowed by the NES instance, on the runner task. Writable RAM
/// lives in the session's storage; ROM bytes come from the shared sector
/// cache; finished lines go to the display through `queue`.
pub(crate) struct NesHost {
    cache: SectorCache,
    prg_ram: &'static mut [u8; PRG_RAM_BYTES],
    /// The board's CHR RAM: [`CHR_RAM_BYTES`] of session storage, or more
    /// taken from the page pool (`live::board_chr_ram`).
    chr_ram: &'static mut [u8],
    audio_samples: &'static mut [u8; AUDIO_SAMPLES_MAX],
    audio_len: usize,
    audio_ring: &'static AudioRing,
    queue: &'static LineQueue,
    /// The frame being run, stamped on its lines.
    frame: u32,
    #[cfg(test)]
    trace: supren_nes::bench::BenchHost,
}

impl NesHost {
    #[no_panic]
    pub(crate) fn new(
        cache: SectorCache,
        prg_ram: &'static mut [u8; PRG_RAM_BYTES],
        chr_ram: &'static mut [u8],
        audio_samples: &'static mut [u8; AUDIO_SAMPLES_MAX],
        audio_ring: &'static AudioRing,
        queue: &'static LineQueue,
    ) -> Self {
        Self {
            cache,
            prg_ram,
            chr_ram,
            audio_samples,
            audio_len: 0,
            audio_ring,
            queue,
            frame: 0,
            #[cfg(test)]
            trace: supren_nes::bench::BenchHost::new(supren_nes::bench::BenchCase::BusyBg),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_trace(&self) -> &supren_nes::bench::BenchHost {
        &self.trace
    }

    #[cfg(test)]
    pub(crate) fn set_queue_for_test(&mut self, queue: &'static LineQueue) {
        self.queue = queue;
    }

    /// Runner: whether the display's queue has room for another line.
    #[no_panic]
    pub(crate) fn queue_has_room(&self) -> bool {
        self.queue.has_room()
    }

    /// Runner: frame `frame` starts.
    #[no_panic]
    pub(crate) fn begin_frame(&mut self, frame: u32) {
        self.frame = frame;
        self.queue.frame_begin();
    }

    #[no_panic]
    pub(crate) fn take_audio_samples(&mut self) -> (&'static AudioRing, &[u8]) {
        let len = self.audio_len.min(self.audio_samples.len());
        self.audio_len = 0;
        (self.audio_ring, &self.audio_samples[..len])
    }
}

impl Host for NesHost {
    const ROM_PREFETCH: bool = true;
    const LINE_JOBS: bool = true;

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

    /// Every line arrives as a job ([`Host::draw_line_job`] accepts them
    /// all), so composed lines only reach the test trace.
    #[no_panic]
    fn draw_line(&mut self, _y: u16, _indices: &[u8; 256], _mask: u8) {}

    /// Queues the job for the display, which composes it on its own core.
    /// Always accepted: a line the queue drops keeps its old row on screen.
    #[inline(never)]
    #[no_panic]
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.host.draw_line_job")
    )]
    fn draw_line_job(&mut self, y: u16, job: &supren_nes::output::LineJob) -> bool {
        #[cfg(test)]
        {
            let mut indices = [0; 256];
            supren_nes::nes::render_line_job(job, &mut indices);
            Host::draw_line(&mut self.trace, y, &indices, job.mask);
        }
        #[cfg(feature = "nes-diagnostics")]
        let t0 = embassy_time::Instant::now();
        if let Ok(y) = u8::try_from(y)
            && (FIRST_LINE..LAST_LINE).contains(&y)
        {
            self.queue.push(self.frame, y, job);
        }
        #[cfg(feature = "nes-diagnostics")]
        super::diag::pixel_time(t0.elapsed().as_micros() as u32);
        true
    }

    /// Visible lines are built straight into their queue slot.
    #[inline(never)]
    #[no_panic]
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.host.line_job_slot")
    )]
    fn line_job_slot(&mut self, y: u16) -> Option<core::ptr::NonNull<supren_nes::output::LineJob>> {
        if !u8::try_from(y).is_ok_and(|y| (FIRST_LINE..LAST_LINE).contains(&y)) {
            return None;
        }
        #[cfg(feature = "nes-diagnostics")]
        let t0 = embassy_time::Instant::now();
        let slot = self.queue.reserve();
        #[cfg(feature = "nes-diagnostics")]
        super::diag::pixel_time(t0.elapsed().as_micros() as u32);
        slot
    }

    #[inline(never)]
    #[no_panic]
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.host.commit_line_job")
    )]
    fn commit_line_job(&mut self, y: u16) {
        #[cfg(test)]
        {
            let mut indices = [0; 256];
            // SAFETY: the reserved slot holds the job just built; the
            // display reads it only after `commit` below.
            let job = unsafe { self.queue.reserved().as_ref() };
            supren_nes::nes::render_line_job(job, &mut indices);
            Host::draw_line(&mut self.trace, y, &indices, job.mask);
        }
        if let Ok(y) = u8::try_from(y) {
            self.queue.commit(self.frame, y);
        }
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
