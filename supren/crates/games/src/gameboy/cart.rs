/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The cartridge as the emulator sees it: ROM and battery RAM streamed from
//! the SD card through a RAM page cache, and the frame the PPU draws.
//!
//! Pages are 512 bytes, one card sector: the ROM file's, then the save
//! file's (the cartridge RAM, which the save file holds as other emulators
//! write it). The pool holds the page map (one byte per page: the cache
//! slot holding it, or `NONE`) and the slots. A miss reads the one sector
//! synchronously, in the middle of the instruction that needed it; slots
//! are replaced first in, first out, a changed RAM page being written back
//! to its sector first. Saving writes the remaining changed pages
//! (`CartHost::flush`). Games touch most of their RAM only while saving, so
//! the cache holds what is in use instead of all of it.

use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use supren_gb::core::{CgbState, Gb, Host};
use supren_no_panic::{no_panic, panic_boundary, panic_unproven};

#[path = "cache.rs"]
pub(crate) mod cache;

#[cfg(test)]
use super::store::SECTOR;
use super::store::{LIST_MAX, RomLayout, RomName, RomStore};

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
/// A frame row: 160 palette indices of 6 bits, four in three bytes.
pub const ROW_BYTES: usize = WIDTH * 6 / 8;
/// The cartridge pool: cached ROM pages and cartridge RAM. Pokémon Puzzle
/// Challenge reads ~75 KB of ROM a second in play; growing the pool by 64 KB
/// to about this size cut its cache misses from ~29 a frame to under one
/// (host, `miss_bursts` with input). The other titles gain little past 32 KB.
pub const POOL_BYTES: usize = 112 * 1024;

/// The machine's frame, sound and cache bookkeeping. Any byte pattern is
/// valid.
#[repr(C)]
pub struct GbScratch {
    pub frame: Frame,
    pub audio: super::audio::AudioRing,
    tables: CartTables,
}

/// The cartridge's bookkeeping.
#[repr(C)]
struct CartTables {
    /// The ROM file.
    rom: RomName,
    cache: cache::CacheTables,
}

/// The frame, shared line by line by the PPU and the display (`beam`).
#[repr(C)]
pub struct Frame(UnsafeCell<FrameBytes>);
// SAFETY: rows are only accessed through `Frame::row` and the PPU's
// `write_row`, which `beam` keeps off each other's lines; palettes are
// written at line 0 before `beam` lets the display read it.
unsafe impl Sync for Frame {}

impl Frame {
    /// Row `line`.
    ///
    /// # Safety
    /// Nothing may write the row while the result is in use.
    #[no_panic]
    pub unsafe fn row(&self, line: usize) -> Option<&[u8; ROW_BYTES]> {
        // SAFETY: no writer of this row, per the caller; only this row is
        // referenced.
        unsafe { (*core::ptr::addr_of!((*self.0.get()).pixels)).get(line) }
    }

    /// The palettes of the frame being drawn, and whether it is CGB.
    ///
    /// # Safety
    /// Line 0 of the frame must be written and the next frame's not begun.
    #[no_panic]
    pub unsafe fn palettes(&self) -> ([[u8; 64]; 2], bool) {
        // SAFETY: per the caller, nothing writes these meanwhile.
        unsafe {
            let frame = self.0.get();
            (
                core::ptr::addr_of!((*frame).palettes).read(),
                core::ptr::addr_of!((*frame).cgb).read() != 0,
            )
        }
    }

    /// Blanks the frame.
    ///
    /// # Safety
    /// Nothing may read or write the frame meanwhile.
    #[no_panic]
    pub unsafe fn clear(&self) {
        // SAFETY: no other access, per the caller; zero bytes are valid.
        unsafe { core::ptr::write_bytes(self.0.get(), 0, 1) };
    }

    /// The PPU's row write; at line 0 also the palettes it is drawn with.
    #[no_panic]
    fn write_row(&self, line: usize, pixels: &[u8; WIDTH], cgb: &CgbState) {
        let frame = self.0.get();
        // SAFETY: `beam::before_write` kept the display off this row; the
        // one machine is the only writer.
        unsafe {
            if let Some(slot) = (*core::ptr::addr_of_mut!((*frame).pixels)).get_mut(line) {
                pack_into(pixels, slot);
            }
            if line == 0 {
                core::ptr::addr_of_mut!((*frame).palettes).write([cgb.bg_palette, cgb.oam_palette]);
                core::ptr::addr_of_mut!((*frame).cgb).write(u8::from(cgb.cgb_mode));
            }
        }
    }
}

/// A frame: the PPU's palette indices (`draw_line`, packed by `pack_row`),
/// the CGB palettes as they stood at line 0 (BGR555, background then
/// objects), and whether the machine ran in CGB mode.
#[repr(C)]
pub struct FrameBytes {
    pixels: [[u8; ROW_BYTES]; HEIGHT],
    palettes: [[u8; 64]; 2],
    cgb: u8,
}

impl GbScratch {
    /// Fresh scratch, all zero.
    #[no_panic]
    pub const fn zero() -> Self {
        GbScratch {
            frame: Frame(UnsafeCell::new(FrameBytes {
                pixels: [[0; ROW_BYTES]; HEIGHT],
                palettes: [[0; 64]; 2],
                cgb: 0,
            })),
            audio: super::audio::AudioRing::empty(),
            tables: CartTables {
                cache: cache::CacheTables::ZERO,
                rom: RomName::EMPTY,
            },
        }
    }
}

/// Packs 160 palette indices (0..64) into a frame row.
#[inline(always)]
#[no_panic]
pub fn pack_row(pixels: &[u8; WIDTH]) -> [u8; ROW_BYTES] {
    let mut row = [0u8; ROW_BYTES];
    pack_into(pixels, &mut row);
    row
}

/// [`pack_row`] into `row` in place, so no copy of the result runs.
#[inline(always)]
#[no_panic]
fn pack_into(pixels: &[u8; WIDTH], row: &mut [u8; ROW_BYTES]) {
    for (out, &[a, b, c, d]) in row
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(pixels.as_chunks::<4>().0)
    {
        let packed = u32::from(a & 63)
            | u32::from(b & 63) << 6
            | u32::from(c & 63) << 12
            | u32::from(d & 63) << 18;
        let [x, y, z, _] = packed.to_le_bytes();
        *out = [x, y, z];
    }
}

/// Why a cartridge does not fit the pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitError {
    /// The page map leaves fewer than `MIN_SLOTS` slots.
    TooLarge,
    /// The cartridge has RAM but no save file to back it.
    NoSave,
}

/// The machine's buffers. Any byte pattern is valid.
#[repr(C)]
struct Storage {
    scratch: GbScratch,
    pool: [u8; POOL_BYTES],
}

/// A machine built in place in a session with the buffers it borrows,
/// present only when there is a card to load from.
pub struct Machine {
    gb: MaybeUninit<Gb<CartHost>>,
    /// Lent to `gb` for as long as the machine lives.
    storage: MaybeUninit<Storage>,
    present: bool,
}

impl Machine {
    /// Builds the machine at `this` with a fresh host for `store`.
    ///
    /// # Safety
    /// `this` must be valid for writes and aligned, and hold no live value.
    /// The machine must not move while it lives: its host borrows `storage`.
    #[no_panic]
    pub unsafe fn init_in_place(this: *mut Self, store: &'static dyn RomStore) {
        // SAFETY: per the caller. Zero bytes are valid buffers, and they are
        // borrowed only by `gb`, which lives exactly as long as the machine
        // at this address. `Gb::init_in_place` fully initializes the machine
        // before `present` says so.
        unsafe {
            let storage = core::ptr::addr_of_mut!((*this).storage).cast::<Storage>();
            storage.write_bytes(0, 1);
            let scratch = &mut *core::ptr::addr_of_mut!((*storage).scratch);
            let pool = &mut *core::ptr::addr_of_mut!((*storage).pool);
            let gb = core::ptr::addr_of_mut!((*this).gb).cast::<Gb<CartHost>>();
            Gb::init_in_place(gb, CartHost::new(scratch, pool, store));
            core::ptr::addr_of_mut!((*this).present).write(true);
        }
    }

    /// A machine that is not there (`get` returns `None`). Whole-machine
    /// value: for host-side construction only.
    #[no_panic]
    pub const fn absent() -> Self {
        Machine {
            gb: MaybeUninit::uninit(),
            storage: MaybeUninit::uninit(),
            present: false,
        }
    }

    /// Makes `this` a machine that is not there (`get` returns `None`)
    /// without a whole-machine temporary.
    ///
    /// # Safety
    /// `this` must be valid for writes and aligned, and hold no live value.
    #[no_panic]
    pub unsafe fn init_absent(this: *mut Self) {
        // SAFETY: per the caller; `gb` and `storage` may stay uninitialized.
        unsafe { core::ptr::addr_of_mut!((*this).present).write(false) };
    }

    #[no_panic]
    pub fn get(&self) -> Option<&Gb<CartHost>> {
        // SAFETY: `present` is set only once `gb` is initialized.
        self.present.then(|| unsafe { self.gb.assume_init_ref() })
    }

    #[no_panic]
    pub fn get_mut(&mut self) -> Option<&mut Gb<CartHost>> {
        // SAFETY: as in `get`.
        self.present.then(|| unsafe { self.gb.assume_init_mut() })
    }

    /// For handing to the runner; valid while `self` is.
    #[no_panic]
    pub fn as_mut_ptr(&mut self) -> Option<*mut Gb<CartHost>> {
        self.present.then_some(self.gb.as_mut_ptr())
    }
}

pub struct CartHost {
    cache: cache::SectorCache,
    frame: &'static Frame,
    audio: &'static super::audio::AudioRing,
    store: &'static dyn RomStore,
    rom: &'static mut RomName,
    /// Kept for the cart diagnostics tests.
    slots: usize,
    /// Cartridge RAM changed since the last flush.
    pub ram_dirty: bool,
    /// Cartridge RAM changed since the session last cleared this.
    pub ram_written: bool,
}

impl CartHost {
    /// An empty slot: no ROM until [`CartHost::load`].
    #[no_panic]
    pub fn new(
        scratch: &'static mut GbScratch,
        pool: &'static mut [u8],
        store: &'static dyn RomStore,
    ) -> Self {
        let GbScratch {
            frame,
            audio,
            tables,
        } = scratch;
        let CartTables {
            rom,
            cache: cache_tables,
        } = tables;
        let cache = cache::SectorCache::new(pool, cache_tables, store, super::diag::card_read);
        CartHost {
            cache,
            frame,
            audio,
            store,
            rom,
            slots: 0,
            ram_dirty: false,
            ram_written: false,
        }
    }

    /// Inserts the ROM at `layout`, with no cartridge RAM until
    /// [`CartHost::fit_ram`] (which the header decides). Fails when even the
    /// page map does not fit.
    #[no_panic]
    pub fn load(&mut self, layout: RomLayout, rom: RomName) -> Result<(), FitError> {
        self.cache.configure_rom(layout);
        *self.rom = rom;
        self.fit_ram(0, None)
    }

    /// Lays out the pool for `ram_len` bytes of cartridge RAM backed by the
    /// save file at `save` (at least `ram_len` long), emptying the cache.
    #[no_panic]
    pub fn fit_ram(&mut self, ram_len: usize, save: Option<RomLayout>) -> Result<(), FitError> {
        let result = self
            .cache
            .configure_ram(ram_len, save)
            .map_err(|error| match error {
                cache::CacheError::NoSave => FitError::NoSave,
                cache::CacheError::TooLarge => FitError::TooLarge,
            });
        if result.is_ok() {
            self.slots = self.cache.slots();
        }
        result
    }

    /// The loaded ROM file; empty when none is.
    #[no_panic]
    pub fn rom(&self) -> &RomName {
        self.rom
    }

    /// The save file's card sector holding byte `offset`.
    #[no_panic]
    pub fn save_lba(&self, offset: usize) -> Option<u32> {
        self.cache.save_lba(offset)
    }

    /// Whether a ROM is loaded (the list has not borrowed the pool since).
    #[no_panic]
    pub fn loaded(&self) -> bool {
        self.cache.loaded()
    }

    /// The ROM list written by [`CartHost::names_mut`]; `None` while a ROM
    /// is loaded.
    #[no_panic]
    pub fn names(&self) -> Option<&[RomName; LIST_MAX]> {
        let bytes = self
            .cache
            .pool
            .first_chunk::<{ core::mem::size_of::<[RomName; LIST_MAX]>() }>()?;
        // SAFETY: `RomName` is bytes with alignment 1 and any value valid;
        // nothing else uses the pool while no ROM is loaded.
        (!self.loaded())
            .then(|| unsafe { &*core::ptr::from_ref(bytes).cast::<[RomName; LIST_MAX]>() })
    }

    /// Room for the ROM list, in the pool: unloads the ROM. Flush first.
    #[no_panic]
    pub fn names_mut(&mut self) -> Option<&mut [RomName; LIST_MAX]> {
        self.cache.clear_layout();
        *self.rom = RomName::EMPTY;
        let bytes = self
            .cache
            .pool
            .first_chunk_mut::<{ core::mem::size_of::<[RomName; LIST_MAX]>() }>()?;
        // SAFETY: `RomName` is bytes with alignment 1 and any value valid,
        // and the ROM that used the pool is gone.
        Some(unsafe { &mut *core::ptr::from_mut(bytes).cast::<[RomName; LIST_MAX]>() })
    }

    #[no_panic]
    pub fn frame(&self) -> &'static Frame {
        self.frame
    }

    #[no_panic]
    pub fn audio(&self) -> &'static super::audio::AudioRing {
        self.audio
    }

    #[no_panic]
    pub fn store(&self) -> &'static dyn RomStore {
        self.store
    }

    /// Writes every changed cartridge RAM page to the save file.
    #[panic_boundary(
        reason = "writes cartridge RAM pages to the card through the firmware's RomStore"
    )]
    pub fn flush(&mut self) -> bool {
        let ok = self.cache.flush();
        if ok {
            self.ram_dirty = false;
        }
        ok
    }

    /// Writes one changed cartridge RAM page; `None` means none changed.
    #[panic_boundary(
        reason = "writes cartridge RAM pages to the card through the firmware's RomStore"
    )]
    pub fn flush_one(&mut self) -> Option<bool> {
        self.cache.flush_one()
    }
}

impl Host for CartHost {
    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn rom_read(&mut self, addr: u32) -> u8 {
        self.cache.read_rom(addr)
    }

    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn rom_read16(&mut self, addr: u32) -> u16 {
        u16::from(self.rom_read(addr)) | u16::from(self.rom_read(addr.wrapping_add(1))) << 8
    }

    #[no_panic]
    fn rom_len(&self) -> u32 {
        self.cache.rom_len()
    }

    // Rare next to ROM reads; kept out of the many instruction copies.
    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn cart_ram_read(&mut self, addr: u32) -> u8 {
        self.cache.read_ram(addr)
    }

    // Rare next to ROM reads; kept out of the many instruction copies.
    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn cart_ram_write(&mut self, addr: u32, value: u8) {
        if self.cache.write_ram(addr, value) {
            self.ram_dirty = true;
            self.ram_written = true;
        }
    }

    #[no_panic]
    fn draws_lines(&self) -> bool {
        true
    }

    #[no_panic]
    fn draw_line(&mut self, cgb: &CgbState, pixels: &[u8; 160], line: u8) {
        super::beam::before_write(u32::from(line));
        self.frame.write_row(usize::from(line), pixels, cgb);
        super::beam::line_written(u32::from(line));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::super::runner::scripted_joypad as joypad;
    use super::*;
    use crate::gameboy::store::{EXTENTS_MAX, Extent, OpenError, RomName};
    use std::boxed::Box;
    use std::vec::Vec;
    use supren_gb::core::GbInitError;

    /// The device's pool size.
    const TEST_POOL: usize = POOL_BYTES;

    /// A card holding one ROM split into two runs of sectors, second half
    /// first.
    struct MemCard {
        bytes: std::sync::Mutex<Vec<u8>>,
    }

    impl RomStore for MemCard {
        fn acquire(&self) -> bool {
            true
        }
        fn list(
            &self,
            _folder: crate::gameboy::store::RomFolder,
            _names: &mut [RomName],
        ) -> Option<usize> {
            Some(0)
        }
        fn open(
            &self,
            _folder: crate::gameboy::store::RomFolder,
            _name: &RomName,
            _layout: &mut RomLayout,
        ) -> Result<(), OpenError> {
            Err(OpenError::NotFound)
        }
        fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
            MISSLOG.lock().unwrap().push(lba);
            let start = lba as usize * SECTOR;
            match self.bytes.lock().unwrap().get(start..start + out.len()) {
                Some(data) => {
                    out.copy_from_slice(data);
                    true
                }
                None => false,
            }
        }
        fn write_sectors(&self, lba: u32, data: &[u8]) -> bool {
            let start = lba as usize * SECTOR;
            match self
                .bytes
                .lock()
                .unwrap()
                .get_mut(start..start + data.len())
            {
                Some(out) => {
                    out.copy_from_slice(data);
                    true
                }
                None => false,
            }
        }
        /// The save file goes after everything on the card, zeroed.
        fn open_save(
            &self,
            _folder: crate::gameboy::store::RomFolder,
            _name: &RomName,
            len: u32,
            layout: &mut RomLayout,
        ) -> Result<(), OpenError> {
            let mut bytes = self.bytes.lock().unwrap();
            let lba = bytes.len().div_ceil(SECTOR) as u32;
            let sectors = len.div_ceil(SECTOR as u32);
            bytes.resize((lba + sectors) as usize * SECTOR, 0);
            *layout = RomLayout {
                len,
                extents: [Extent::default(); EXTENTS_MAX],
                extent_count: 1,
            };
            layout.extents[0] = Extent {
                file_sector: 0,
                lba,
                sectors,
            };
            Ok(())
        }
    }

    struct Direct {
        rom: Vec<u8>,
        ram: Vec<u8>,
        frame: Box<[[u8; WIDTH]; HEIGHT]>,
    }

    /// Hooks for the measurements in `cart_diag_tests.rs`: whether `Direct`
    /// renders lines, the ROM pages it has read, and the sectors `MemCard`
    /// has read, in order.
    static DRAW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    static TOUCHED: std::sync::Mutex<std::collections::BTreeSet<u32>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    static MISSLOG: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

    /// Host measurements of a ROM file, kept out of the correctness tests.
    mod measure {
        include!("cart_diag_tests.rs");
    }

    impl Host for Direct {
        fn rom_read(&mut self, addr: u32) -> u8 {
            if let Ok(mut pages) = TOUCHED.lock() {
                pages.insert(addr >> 9);
            }
            self.rom.get(addr as usize).copied().unwrap_or(0xff)
        }
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn cart_ram_read(&mut self, addr: u32) -> u8 {
            self.ram.get(addr as usize).copied().unwrap_or(0xff)
        }
        fn cart_ram_write(&mut self, addr: u32, value: u8) {
            if let Some(byte) = self.ram.get_mut(addr as usize) {
                *byte = value;
            }
        }
        fn draws_lines(&self) -> bool {
            DRAW.load(std::sync::atomic::Ordering::Relaxed)
        }
        fn draw_line(&mut self, _cgb: &CgbState, pixels: &[u8; 160], line: u8) {
            self.frame[usize::from(line)] = *pixels;
        }
    }

    /// Runs `rom` through the page cache and directly, comparing every frame.
    fn compare(rom: Vec<u8>, frames: u32) {
        let sectors = rom.len().div_ceil(SECTOR);
        let half = sectors / 2;
        let mut bytes = std::vec![0u8; (sectors + 64) * SECTOR];
        let (first, second) = rom.split_at(half * SECTOR);
        bytes[(half + 32) * SECTOR..][..first.len()].copy_from_slice(first);
        bytes[16 * SECTOR..][..second.len()].copy_from_slice(second);
        let card: &'static MemCard = Box::leak(Box::new(MemCard {
            bytes: std::sync::Mutex::new(bytes),
        }));
        let store: &'static dyn RomStore = card;
        let mut layout = RomLayout {
            len: rom.len() as u32,
            extents: [Extent::default(); EXTENTS_MAX],
            extent_count: 2,
        };
        layout.extents[0] = Extent {
            file_sector: 0,
            lba: half as u32 + 32,
            sectors: half as u32,
        };
        layout.extents[1] = Extent {
            file_sector: half as u32,
            lba: 16,
            sectors: (sectors - half) as u32,
        };
        let scratch: &'static mut GbScratch = Box::leak(Box::new(GbScratch::zero()));
        let pool: &'static mut [u8] = Box::leak(std::vec![0u8; TEST_POOL].into_boxed_slice());
        let mut cached = Box::new(Gb::new(CartHost::new(scratch, pool, store)));
        cached.host.load(layout, RomName::EMPTY).unwrap();
        assert_eq!(cached.init(), GbInitError::NoError);
        let ram_len = cached.get_save_size() as usize;
        let mut save = RomLayout {
            len: 0,
            extents: [Extent::default(); EXTENTS_MAX],
            extent_count: 0,
        };
        store
            .open_save(
                crate::gameboy::store::RomFolder::GameBoy,
                &RomName::EMPTY,
                ram_len as u32,
                &mut save,
            )
            .unwrap();
        let save_at = save.extents[0].lba as usize * SECTOR;
        cached.host.fit_ram(ram_len, Some(save)).unwrap();
        cached.init_lcd();
        let mut direct = Box::new(Gb::new(Direct {
            rom,
            ram: std::vec![0; ram_len],
            frame: Box::new([[0; WIDTH]; HEIGHT]),
        }));
        assert_eq!(direct.init(), GbInitError::NoError);
        direct.init_lcd();
        for frame in 0..frames {
            cached.direct.joypad = joypad(frame);
            direct.direct.joypad = joypad(frame);
            cached.run_frame();
            direct.run_frame();
            // SAFETY: nothing draws into this test's frame meanwhile.
            let rows: std::vec::Vec<[u8; ROW_BYTES]> = (0..HEIGHT)
                .map(|line| *unsafe { cached.host.frame().row(line) }.unwrap())
                .collect();
            let expected: std::vec::Vec<[u8; ROW_BYTES]> =
                direct.host.frame.iter().map(pack_row).collect();
            assert!(rows == expected, "frame {frame} differs");
            assert_eq!(cached.cpu_reg.pc, direct.cpu_reg.pc, "frame {frame}");
            // The autosave's pace: one page between frames, now and then.
            if frame % 4 == 0 {
                assert_ne!(cached.host.flush_one(), Some(false));
            }
        }
        while let Some(written) = cached.host.flush_one() {
            assert!(written);
        }
        assert!(
            card.bytes.lock().unwrap()[save_at..][..ram_len] == direct.host.ram[..],
            "cartridge RAM differs"
        );
        std::println!("{} slots, {frames} frames", cached.host.slots);
    }

    #[test]
    fn page_cache_matches_direct_rom_reads_on_the_bench_cartridge() {
        let mut probe = supren_gb::bench::CASES[1].host();
        let rom: Vec<u8> = (0..0x8000).map(|addr| probe.rom_read(addr)).collect();
        compare(rom, 300);
    }

    /// `GB_ROM=path/to/game.gbc cargo test -p supren-games page_cache -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a ROM file in GB_ROM"]
    fn page_cache_matches_direct_rom_reads_on_a_rom_file() {
        let path = std::env::var("GB_ROM").expect("GB_ROM");
        compare(std::fs::read(path).expect("read GB_ROM"), 3600);
    }
}
