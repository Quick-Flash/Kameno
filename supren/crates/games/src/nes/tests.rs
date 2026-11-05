/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;

use super::host::{AUDIO_SAMPLES_MAX, CHR_RAM_BYTES, NesHost, PRG_RAM_BYTES, Palette, pack_row};
use super::queue::{LineQueue, QUEUE_LINES};
use crate::gameboy::{
    audio::AudioRing,
    cart::cache::{CacheTables, SectorCache},
    store::{EXTENTS_MAX, Extent, OpenError, RomFolder, RomLayout, RomName, RomStore, SECTOR},
};
use supren_nes::{cartridge::Region, instance::Host, output::LineJob};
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
        std::boxed::Box::leak(std::boxed::Box::new(AudioRing::empty())),
        std::boxed::Box::leak(std::boxed::Box::new(LineQueue::EMPTY)),
    )
}

/// A host with its queue, for reading back what it queued.
fn host_and_queue() -> (NesHost, &'static LineQueue) {
    let queue = std::boxed::Box::leak(std::boxed::Box::new(LineQueue::EMPTY));
    let mut host = host();
    host.set_queue_for_test(queue);
    (host, queue)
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
fn visible_lines_are_built_in_queue_slots() {
    let (mut host, queue) = host_and_queue();
    let job = LineJob::backdrop(0x21, 0x01);
    host.begin_frame(7);
    for y in [7, 8, 231, 232] {
        match Host::line_job_slot(&mut host, y) {
            Some(mut slot) => {
                // SAFETY: the slot is the producer's until commit.
                unsafe { *slot.as_mut() = job };
                Host::commit_line_job(&mut host, y);
            }
            None => assert!(Host::draw_line_job(&mut host, y, &job)),
        }
    }
    queue.draw_begin();
    for y in [8, 231] {
        let line = queue.peek().expect("queued line");
        assert_eq!((line.frame, line.y, line.job.mask), (7, y, 0x01));
        let mut indices = [0; 256];
        supren_nes::nes::render_line_job(&line.job, &mut indices);
        assert_eq!(indices, [0x21; 256]);
        queue.pop();
    }
    assert!(
        queue.peek().is_none(),
        "overscan lines 7 and 232 are not shown"
    );
}

#[test]
fn queue_keeps_order_across_wraparound_and_drops_when_full() {
    let queue = std::boxed::Box::leak(std::boxed::Box::new(LineQueue::EMPTY));
    let job = LineJob::default();
    queue.frame_begin();
    queue.draw_begin();
    for round in 0..3u32 {
        for y in 0..QUEUE_LINES as u8 {
            queue.push(round, y, &job);
        }
        // Full: waits once for the display, then drops the rest of the frame.
        queue.push(round, 0xff, &job);
        for y in 0..QUEUE_LINES as u8 {
            let line = queue.peek().expect("queued line");
            assert_eq!((line.frame, line.y), (round, y));
            queue.pop();
        }
        assert!(
            queue.peek().is_none(),
            "the line pushed while full was dropped"
        );
        queue.frame_begin();
        queue.draw_begin();
    }
}

fn scalar_rgb444(index: u8, mask: u8, region: Region) -> u16 {
    let argb = supren_nes::output::rgb(index, mask, region);
    ((((argb >> 20) & 0x0f) << 8) | (((argb >> 12) & 0x0f) << 4) | ((argb >> 4) & 0x0f)) as u16
}

#[test]
fn packed_palette_matches_scalar_oracle_for_all_masks_and_regions() {
    let mut palette = Palette::new();
    let pixels: [u8; 240] = std::array::from_fn(|index| index as u8);
    let mut row: PixelRow = [[0; 3]; 120];
    for region in [Region::Ntsc, Region::Pal] {
        palette.set_region(region);
        for mask in 0..=u8::MAX {
            pack_row(&mut row, palette.colors(mask), &pixels);
            for x in 0..240 {
                assert_eq!(
                    raw_pixels::read_rgb444(&row, x),
                    scalar_rgb444(pixels[x], mask, region),
                    "region={region:?} mask={mask:#04x} x={x}"
                );
            }
        }
    }
}

#[test]
fn palette_reuses_mask_and_rebuilds_after_mask_or_region_change() {
    let mut palette = Palette::new();
    palette.set_region(Region::Ntsc);
    assert_eq!(palette.cached_mask(), 0xff);
    palette.colors(0x01);
    assert_eq!(palette.cached_mask(), 0x01);
    palette.colors(0x03);
    assert_eq!(
        palette.cached_mask(),
        0x01,
        "irrelevant mask bit reuses palette"
    );
    palette.colors(0xe1);
    assert_eq!(palette.cached_mask(), 0xe1);
    palette.set_region(Region::Pal);
    assert_eq!(palette.cached_mask(), 0xff, "region change rebuilds");
    let pal = *palette.colors(0xe1);
    for (index, color) in pal.iter().enumerate() {
        assert_eq!(*color, scalar_rgb444(index as u8, 0xe1, Region::Pal));
    }
}
