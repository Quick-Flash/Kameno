/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;

use super::host::{AUDIO_SAMPLES_MAX, CHR_RAM_BYTES, NesHost, PRG_RAM_BYTES};
use crate::gameboy::{
    audio::AudioRing,
    cart::cache::{CacheTables, SectorCache},
    store::{EXTENTS_MAX, Extent, OpenError, RomFolder, RomLayout, RomName, RomStore, SECTOR},
};
use supren_nes::{cartridge::Region, instance::Host};
use supren_render::raw_pixels::{self, PixelRow};

struct EmptyStore;

impl RomStore for EmptyStore {
    fn acquire(&self) -> bool {
        true
    }

    fn list(&self, _folder: RomFolder, _names: &mut [RomName]) -> Option<usize> {
        Some(0)
    }

    fn open(
        &self,
        _folder: RomFolder,
        _name: &RomName,
        _layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        Err(OpenError::NotFound)
    }

    fn read_sectors(&self, _lba: u32, _out: &mut [u8]) -> bool {
        false
    }

    fn write_sectors(&self, _lba: u32, _data: &[u8]) -> bool {
        false
    }

    fn open_save(
        &self,
        _folder: RomFolder,
        _name: &RomName,
        _len: u32,
        _layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        Err(OpenError::NotFound)
    }
}

static STORE: EmptyStore = EmptyStore;

pub(super) fn host() -> NesHost {
    let pool = std::boxed::Box::leak(std::vec![0; SECTOR * 40].into_boxed_slice());
    let tables = std::boxed::Box::leak(std::boxed::Box::new(CacheTables::ZERO));
    let mut cache = SectorCache::new(pool, tables, &STORE, |_| {});
    cache.configure_rom(RomLayout {
        len: 0,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 0,
    });
    cache.configure_ram(0, None).unwrap();
    NesHost::new(
        cache,
        std::boxed::Box::leak(std::boxed::Box::new([0; PRG_RAM_BYTES])),
        std::boxed::Box::leak(std::boxed::Box::new([0; CHR_RAM_BYTES])),
        std::boxed::Box::leak(std::boxed::Box::new([0; AUDIO_SAMPLES_MAX])),
        std::boxed::Box::leak(std::boxed::Box::new(AudioRing::EMPTY)),
        std::boxed::Box::leak(std::boxed::Box::new(super::host::LineRing::new())),
    )
}

#[test]
fn cartridge_ram_reads_writes_and_bounds_match_host_contract() {
    let mut host = host();
    assert_eq!(host.prg_ram_len(), PRG_RAM_BYTES as u32);
    assert_eq!(host.chr_ram_len(), CHR_RAM_BYTES as u32);

    host.prg_ram_write(0, 0x12);
    host.prg_ram_write((PRG_RAM_BYTES - 1) as u16, 0x34);
    host.chr_ram_write(0, 0x56);
    host.chr_ram_write((CHR_RAM_BYTES - 1) as u32, 0x78);
    assert_eq!(host.prg_ram_read(0), 0x12);
    assert_eq!(host.prg_ram_read((PRG_RAM_BYTES - 1) as u16), 0x34);
    assert_eq!(host.chr_ram_read(0), 0x56);
    assert_eq!(host.chr_ram_read((CHR_RAM_BYTES - 1) as u32), 0x78);

    host.prg_ram_write(PRG_RAM_BYTES as u16, 0x9a);
    host.chr_ram_write(CHR_RAM_BYTES as u32, 0xbc);
    assert_eq!(host.prg_ram_read(PRG_RAM_BYTES as u16), 0xff);
    assert_eq!(host.chr_ram_read(CHR_RAM_BYTES as u32), 0xff);
}

#[test]
fn audio_callback_stages_full_frames_and_truncates_oversize_input() {
    let mut host = host();
    for count in [735, AUDIO_SAMPLES_MAX, AUDIO_SAMPLES_MAX + 118] {
        let input: std::vec::Vec<u8> = (0..count).map(|i| (i * 37) as u8).collect();
        let original = input.clone();
        Host::audio(&mut host, &input);
        let (_, staged) = host.take_audio_samples();
        let expected_len = count.min(AUDIO_SAMPLES_MAX);
        assert_eq!(staged.len(), expected_len);
        assert_eq!(staged, &original[..expected_len]);
        assert_eq!(input, original, "host callback changed source samples");
    }
}

#[test]
fn strip_draw_crops_overscan_and_writes_rgb444_to_existing_rows() {
    let mut host = host();
    let mut rows: [PixelRow; 2] = [[[0; 3]; 120]; 2];
    let mut indices = [0; 256];
    for (i, pixel) in indices.iter_mut().enumerate() {
        *pixel = i as u8;
    }

    host.set_region(Region::Ntsc);
    // SAFETY: rows remain borrowed until strip closes below.
    unsafe { host.begin_strip(&mut rows, 48, 320) };
    host.draw_line(7, &indices, 0);
    host.draw_line(8, &indices, 0);
    host.draw_line(231, &indices, 0);
    host.draw_line(232, &indices, 0);
    host.end_strip();

    for x in 0..240 {
        let expected = supren_nes::output::rgb(indices[x + 8], 0, Region::Ntsc);
        let expected = (((expected >> 20) & 0xf) << 8)
            | (((expected >> 12) & 0xf) << 4)
            | ((expected >> 4) & 0xf);
        assert_eq!(
            raw_pixels::read_rgb444(&rows[0], x),
            expected as u16,
            "x={x}"
        );
        assert_eq!(
            raw_pixels::read_rgb444(&rows[1], x),
            0,
            "outside drawn lines x={x}"
        );
    }

    let mut final_rows: [PixelRow; 1] = [[[0; 3]; 120]; 1];
    // SAFETY: rows remain borrowed until strip closes below.
    unsafe { host.begin_strip(&mut final_rows, 271, 320) };
    host.draw_line(231, &indices, 0);
    host.draw_line(232, &indices, 0);
    host.end_strip();
    for x in 0..240 {
        let expected = supren_nes::output::rgb(indices[x + 8], 0, Region::Ntsc);
        let expected = (((expected >> 20) & 0xf) << 8)
            | (((expected >> 12) & 0xf) << 4)
            | ((expected >> 4) & 0xf);
        assert_eq!(raw_pixels::read_rgb444(&final_rows[0], x), expected as u16);
    }
}

fn scalar_rgb444(index: u8, mask: u8, region: Region) -> u16 {
    let argb = supren_nes::output::rgb(index, mask, region);
    ((((argb >> 20) & 0x0f) << 8) | (((argb >> 12) & 0x0f) << 4) | ((argb >> 4) & 0x0f)) as u16
}

#[test]
fn packed_palette_matches_scalar_oracle_for_all_masks_and_regions() {
    let mut host = host();
    let mut rows: [PixelRow; 1] = [[[0; 3]; 120]; 1];
    let indices = std::array::from_fn(|index| index as u8);
    for region in [Region::Ntsc, Region::Pal] {
        host.set_region(region);
        // SAFETY: rows remain borrowed until strip closes below.
        unsafe { host.begin_strip(&mut rows, 0, 224) };
        for mask in 0..=u8::MAX {
            Host::draw_line(&mut host, 8, &indices, mask);
            // Rows are packed when the strip ends, before display reads them.
            host.end_strip();
            // SAFETY: rows remain borrowed until strip closes below.
            unsafe { host.begin_strip(&mut rows, 0, 224) };
            for x in 0..240 {
                assert_eq!(
                    raw_pixels::read_rgb444(&rows[0], x),
                    scalar_rgb444(indices[x + 8], mask, region),
                    "region={region:?} mask={mask:#04x} x={x}"
                );
            }
        }
        host.end_strip();
    }
}

#[test]
fn palette_rebuilt_every_line_reuses_slots_without_changing_rows() {
    let mut host = host();
    let mut rows: [PixelRow; 24] = [[[0; 3]; 120]; 24];
    let indices = std::array::from_fn(|index| index as u8);
    // Alternating masks force a palette rebuild on every line, more than the
    // ring has palette slots.
    let mask_for = |line: usize| if line % 2 == 0 { 0x00 } else { 0x01 };
    // SAFETY: rows remain borrowed until the strip closes below.
    unsafe { host.begin_strip(&mut rows, 0, 224) };
    for line in 0..24 {
        Host::draw_line(&mut host, 8 + line as u16, &indices, mask_for(line));
    }
    host.end_strip();
    for (line, row) in rows.iter().enumerate() {
        for x in 0..240 {
            assert_eq!(
                raw_pixels::read_rgb444(row, x),
                scalar_rgb444(indices[x + 8], mask_for(line), Region::Ntsc),
                "line={line} x={x}"
            );
        }
    }
}

#[test]
fn palette_reuses_mask_and_rebuilds_after_mask_or_region_change() {
    let mut host = host();
    let mut rows: [PixelRow; 1] = [[[0; 3]; 120]; 1];
    let indices = std::array::from_fn(|index| (63 - (index & 63)) as u8);
    // SAFETY: rows remain borrowed until strip closes below.
    unsafe { host.begin_strip(&mut rows, 0, 224) };
    host.set_region(Region::Ntsc);
    assert_eq!(host.cached_palette_mask(), 0xff);
    Host::draw_line(&mut host, 8, &indices, 0x01);
    assert_eq!(host.cached_palette_mask(), 0x01);
    Host::draw_line(&mut host, 8, &indices, 0x03);
    assert_eq!(
        host.cached_palette_mask(),
        0x01,
        "irrelevant mask bit reuses palette"
    );
    for (region, mask) in [(Region::Ntsc, 0xe1), (Region::Pal, 0xe1)] {
        if region == Region::Pal {
            host.set_region(region);
            assert_eq!(host.cached_palette_mask(), 0xff);
        }
        Host::draw_line(&mut host, 8, &indices, mask);
        assert_eq!(host.cached_palette_mask(), mask);
        host.end_strip();
        // SAFETY: rows remain borrowed until strip closes below.
        unsafe { host.begin_strip(&mut rows, 0, 224) };
        for x in 0..240 {
            assert_eq!(
                raw_pixels::read_rgb444(&rows[0], x),
                scalar_rgb444(indices[x + 8], mask, region)
            );
        }
    }
    host.end_strip();
}
