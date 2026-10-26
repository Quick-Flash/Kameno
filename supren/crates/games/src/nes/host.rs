/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridge and strip-output host for the owned NES core.

use supren_nes::cartridge::Region;
use supren_nes::instance::Host;
use supren_no_panic::{no_panic, panic_unproven};
use supren_render::raw_pixels::{self, PixelRow};

use crate::gameboy::{audio::AudioRing, cart::cache::SectorCache};

pub(crate) const PRG_RAM_BYTES: usize = 8 * 1024;
pub(crate) const CHR_RAM_BYTES: usize = 8 * 1024;
pub(crate) const AUDIO_SAMPLES_MAX: usize = 882;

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
    }

    #[no_panic]
    pub(crate) fn end_strip(&mut self) {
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
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        if self.strip_rows == 0 || !(8..232).contains(&y) {
            return;
        }
        let top = (self.strip_display_h - 224) / 2;
        let screen_y = top + i32::from(y) - 8;
        let row_index = screen_y - self.strip_y0;
        if row_index < 0 || row_index as usize >= self.strip_len {
            return;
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
        }
        // SAFETY: begin_strip borrows this row until end_strip; callback runs
        // synchronously inside draw_raw. Row index was checked above.
        let row = unsafe { &mut *((self.strip_rows as *mut PixelRow).add(row_index as usize)) };
        for (pair_index, pair) in row.iter_mut().enumerate() {
            // NES source row is 256 pixels; crop `[8, 248)` into 240 display
            // pixels, so each of these 120 pairs remains inside the source.
            let src_x = 8 + pair_index * 2;
            let left = self.palette[usize::from(indices[src_x] & 63)];
            let right = self.palette[usize::from(indices[src_x + 1] & 63)];
            pair[0] = (left >> 4) as u8;
            pair[1] = ((left as u8 & 0x0f) << 4) | (right >> 8) as u8;
            pair[2] = right as u8;
        }
    }
}

impl Host for NesHost {
    #[no_panic]
    fn rom_len(&self) -> u32 {
        self.cache.rom_len()
    }

    #[panic_unproven(reason = "a ROM cache miss reads the firmware's SD card")]
    #[inline(always)]
    fn rom_read(&mut self, offset: u32) -> u8 {
        self.cache.read_rom(offset)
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
        NesHost::draw_line(self, y, indices, mask);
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
