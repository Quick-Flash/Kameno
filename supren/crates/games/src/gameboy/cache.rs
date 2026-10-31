/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Allocation-free sector cache for ROM bytes and save-backed RAM bytes.

use supren_no_panic::{no_panic, panic_unproven};

use super::super::store::{RomLayout, RomStore, SECTOR};

const NONE: u8 = u8::MAX;
/// Maximum page slots representable by the one-byte page map. Runtime cache
/// construction uses the actual pool length to select the available subset.
const SLOTS_MAX: usize = NONE as usize - 1;
const MIN_SLOTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheError {
    TooLarge,
    NoSave,
}

/// Page map and replacement/writeback bookkeeping, stored in session scratch.
#[repr(C)]
pub(crate) struct CacheTables {
    rom: RomLayout,
    save: RomLayout,
    /// Page held by each slot; `u16::MAX` means empty.
    owner: [u16; SLOTS_MAX],
    dirty: [u32; SLOTS_MAX.div_ceil(32)],
    used: [u32; SLOTS_MAX.div_ceil(32)],
}

impl CacheTables {
    pub(crate) const ZERO: Self = Self {
        rom: RomLayout {
            len: 0,
            extents: [super::super::store::Extent {
                file_sector: 0,
                lba: 0,
                sectors: 0,
            }; super::super::store::EXTENTS_MAX],
            extent_count: 0,
        },
        save: RomLayout {
            len: 0,
            extents: [super::super::store::Extent {
                file_sector: 0,
                lba: 0,
                sectors: 0,
            }; super::super::store::EXTENTS_MAX],
            extent_count: 0,
        },
        owner: [0; SLOTS_MAX],
        dirty: [0; SLOTS_MAX.div_ceil(32)],
        used: [0; SLOTS_MAX.div_ceil(32)],
    };
}

/// A sector cache backed by caller-owned pool and bookkeeping storage.
pub(crate) struct SectorCache {
    pub(super) pool: &'static mut [u8],
    store: &'static dyn RomStore,
    card_read: fn(bool),
    tables: &'static mut CacheTables,
    rom_pages: usize,
    ram_pages: usize,
    ram_len: usize,
    slots_at: usize,
    slots: usize,
    hand: usize,
    last_page: u32,
    last_at: usize,
    /// The same for [`SectorCache::read_rom_row`] (NES CHR), so pattern
    /// reads and CPU reads don't evict each other's fast path.
    row_page: u32,
    row_at: usize,
}

/// Bit `index` of `words`.
#[inline(always)]
#[no_panic]
fn bit(words: &[u32], index: usize) -> bool {
    words
        .get(index / 32)
        .is_some_and(|word| word & (1 << (index % 32)) != 0)
}

#[inline(always)]
#[no_panic]
fn set_bit(words: &mut [u32], index: usize, on: bool) {
    if let Some(word) = words.get_mut(index / 32) {
        if on {
            *word |= 1 << (index % 32);
        } else {
            *word &= !(1 << (index % 32));
        }
    }
}

impl SectorCache {
    #[no_panic]
    pub(crate) fn new(
        pool: &'static mut [u8],
        tables: &'static mut CacheTables,
        store: &'static dyn RomStore,
        card_read: fn(bool),
    ) -> Self {
        tables.rom.len = 0;
        tables.rom.extent_count = 0;
        Self {
            pool,
            store,
            card_read,
            tables,
            rom_pages: 0,
            ram_pages: 0,
            ram_len: 0,
            slots_at: 0,
            slots: 0,
            hand: 0,
            last_page: u32::MAX,
            last_at: 0,
            row_page: u32::MAX,
            row_at: 0,
        }
    }

    #[no_panic]
    pub(crate) fn configure_rom(&mut self, layout: RomLayout) {
        self.tables.rom = layout;
    }

    /// Lays out pool for RAM and empties cache. Save layout must cover RAM.
    #[no_panic]
    pub(crate) fn configure_ram(
        &mut self,
        ram_len: usize,
        save: Option<RomLayout>,
    ) -> Result<(), CacheError> {
        let rom_pages = (self.tables.rom.len as usize).div_ceil(SECTOR);
        let ram_pages = ram_len.div_ceil(SECTOR);
        match save {
            Some(save) if save.len as usize >= ram_len => self.tables.save = save,
            None if ram_len == 0 => self.tables.save.extent_count = 0,
            _ => return Err(CacheError::NoSave),
        }
        let slots_at = (rom_pages + ram_pages).next_multiple_of(4);
        let slots = (self.pool.len().saturating_sub(slots_at) / SECTOR).min(SLOTS_MAX);
        if slots < MIN_SLOTS {
            return Err(CacheError::TooLarge);
        }
        self.rom_pages = rom_pages;
        self.ram_pages = ram_pages;
        self.ram_len = ram_len;
        self.slots_at = slots_at;
        self.slots = slots;
        self.hand = 0;
        self.last_page = u32::MAX;
        self.row_page = u32::MAX;
        self.tables.owner = [u16::MAX; SLOTS_MAX];
        self.tables.dirty = [0; SLOTS_MAX.div_ceil(32)];
        self.tables.used = [0; SLOTS_MAX.div_ceil(32)];
        if let Some(map) = self.pool.get_mut(..slots_at) {
            map.fill(NONE);
        }
        Ok(())
    }

    #[no_panic]
    pub(super) fn clear_layout(&mut self) {
        self.tables.rom.len = 0;
        self.tables.rom.extent_count = 0;
        self.last_page = u32::MAX;
        self.row_page = u32::MAX;
        self.rom_pages = 0;
        self.ram_pages = 0;
        self.ram_len = 0;
        self.slots_at = 0;
        self.slots = 0;
        self.tables.dirty = [0; SLOTS_MAX.div_ceil(32)];
    }

    #[no_panic]
    pub(crate) fn rom_len(&self) -> u32 {
        self.tables.rom.len
    }

    #[no_panic]
    pub(crate) fn save_lba(&self, offset: usize) -> Option<u32> {
        self.tables.save.lba((offset / SECTOR) as u32)
    }

    #[no_panic]
    pub(crate) fn loaded(&self) -> bool {
        self.tables.rom.len != 0
    }

    #[no_panic]
    pub(super) fn slots(&self) -> usize {
        self.slots
    }

    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn flush(&mut self) -> bool {
        let mut ok = true;
        for slot in 0..self.slots {
            ok &= self.write_back(slot);
        }
        ok
    }

    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn flush_one(&mut self) -> Option<bool> {
        let slot = (0..self.slots).find(|&slot| self.slot_dirty(slot))?;
        Some(self.write_back(slot))
    }

    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn read_rom(&mut self, addr: u32) -> u8 {
        let page = addr >> 9;
        if page == self.last_page {
            // SAFETY: last_at is the start of a complete resident sector,
            // published below only for an owned slot in the ROM page map.
            // Cache reconfiguration and eviction of that page invalidate
            // last_page before any slot can move or be reused. The masked
            // offset stays within that sector, including a partial EOF page.
            return unsafe {
                *self
                    .pool
                    .get_unchecked(self.last_at + (addr as usize & (SECTOR - 1)))
            };
        }
        // Keep register-heavy map lookup and I/O out of each inlined byte
        // callback. Shared XIP helper must not use another overlay's veneer.
        core::hint::black_box(Self::read_rom_slow as fn(&mut Self, u32) -> u8)(self, addr)
    }

    /// Copy a resident instruction line without fetching or changing cache
    /// ownership. A miss leaves output untouched and the normal byte read runs.
    #[inline(always)]
    #[no_panic]
    pub(crate) fn copy_rom_line(&self, addr: u32, out: &mut [u8; 16]) -> bool {
        let within = addr as usize & (SECTOR - 1);
        if addr >> 9 != self.last_page || within > SECTOR - 16 {
            return false;
        }
        // SAFETY: last_at owns a complete resident sector and all 16 bytes
        // fit inside it. The copy owns its bytes even after sector eviction.
        *out = unsafe {
            *self
                .pool
                .as_ptr()
                .add(self.last_at + within)
                .cast::<[u8; 16]>()
        };
        true
    }

    /// Read both pattern planes. Keep resident rows leaf calls: doing two
    /// independent reads makes the caller save registers for their miss paths.
    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn read_rom_row(&mut self, addr: u32) -> u16 {
        let within = addr as usize & (SECTOR - 1);
        if addr >> 9 == self.row_page && within < SECTOR - 8 {
            // SAFETY: row_at names a complete resident sector, invalidated
            // like last_at. Both offsets are in that sector; the second plane
            // is eight bytes after first.
            return unsafe {
                u16::from(*self.pool.get_unchecked(self.row_at + within))
                    | (u16::from(*self.pool.get_unchecked(self.row_at + within + 8)) << 8)
            };
        }
        core::hint::black_box(Self::read_rom_row_slow as fn(&mut Self, u32) -> u16)(self, addr)
    }

    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    // Hot for both emulators (every miss of the one-sector fast paths), and
    // small: resident RAM code.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    fn read_rom_row_slow(&mut self, addr: u32) -> u16 {
        let low = self.read_rom(addr);
        if addr >> 9 == self.last_page {
            self.row_page = self.last_page;
            self.row_at = self.last_at;
        }
        u16::from(low) | (u16::from(self.read_rom(addr.wrapping_add(8))) << 8)
    }

    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    // Hot for both emulators (every miss of the one-sector fast paths), and
    // small: resident RAM code.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    fn read_rom_slow(&mut self, addr: u32) -> u8 {
        let page = addr >> 9;
        let page_index = page as usize;
        if page_index >= self.rom_pages {
            return 0xff;
        }
        // SAFETY: configure_ram reserves the complete ROM page map before
        // any data slots. Only fill publishes slot indices, all below slots.
        let mut slot = unsafe { *self.pool.get_unchecked(page_index) };
        if slot == NONE {
            // Shared XIP code must not use a veneer in the other overlay.
            let Some(_) = core::hint::black_box(
                Self::fill as fn(&mut Self, usize) -> Option<usize>,
            )(self, page_index) else {
                return 0xff;
            };
            // A failed backing read returns an unowned FF-filled slot. Do
            // not cache it: the next read must retry the backing store.
            slot = unsafe { *self.pool.get_unchecked(page_index) };
            if slot == NONE {
                return 0xff;
            }
        } else {
            set_bit(&mut self.tables.used, usize::from(slot), true);
        }
        self.last_page = page;
        self.last_at = self.slots_at + usize::from(slot) * SECTOR;
        // SAFETY: a published slot owns a complete sector in pool. Masked
        // offset cannot leave it, including a partially populated EOF page.
        unsafe {
            *self
                .pool
                .get_unchecked(self.last_at + (addr as usize & (SECTOR - 1)))
        }
    }

    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn read_ram(&mut self, addr: u32) -> u8 {
        let a = addr as usize;
        if a >= self.ram_len {
            return 0xff;
        }
        self.locate(
            self.rom_pages + a / SECTOR,
            self.rom_pages + self.ram_pages,
            a,
        )
        .and_then(|at| self.pool.get(at).copied())
        .unwrap_or(0xff)
    }

    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    pub(crate) fn write_ram(&mut self, addr: u32, value: u8) -> bool {
        let a = addr as usize;
        if a >= self.ram_len {
            return false;
        }
        let Some(at) = self.locate(
            self.rom_pages + a / SECTOR,
            self.rom_pages + self.ram_pages,
            a,
        ) else {
            return false;
        };
        if let Some(byte) = self.pool.get_mut(at)
            && *byte != value
        {
            *byte = value;
            self.set_dirty((at - self.slots_at) / SECTOR, true);
            return true;
        }
        false
    }

    #[no_panic]
    fn page_lba(&self, page: usize) -> Option<u32> {
        if page < self.rom_pages {
            self.tables.rom.lba(page as u32)
        } else {
            self.tables.save.lba((page - self.rom_pages) as u32)
        }
    }

    #[no_panic]
    fn slot_dirty(&self, slot: usize) -> bool {
        bit(&self.tables.dirty, slot)
    }

    #[no_panic]
    #[allow(dead_code)] // NES will consume this shared cache operation.
    pub(crate) fn dirty(&self) -> bool {
        (0..self.slots).any(|slot| self.slot_dirty(slot))
    }

    #[no_panic]
    fn set_dirty(&mut self, slot: usize, dirty: bool) {
        set_bit(&mut self.tables.dirty, slot, dirty);
    }

    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn write_back(&mut self, slot: usize) -> bool {
        if !self.slot_dirty(slot) {
            return true;
        }
        let page = usize::from(self.tables.owner.get(slot).copied().unwrap_or(u16::MAX));
        let start = self.slots_at + slot * SECTOR;
        let (Some(lba), Some(data)) = (self.page_lba(page), self.pool.get(start..start + SECTOR))
        else {
            return false;
        };
        let written = self.store.write_sectors(lba, data);
        if written {
            self.set_dirty(slot, false);
        }
        written
    }

    #[inline(never)]
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn fill(&mut self, page: usize) -> Option<usize> {
        let lba = self.page_lba(page)?;
        let mut slot = self.hand;
        for _ in 0..2 * self.slots {
            if !bit(&self.tables.used, slot) && !self.slot_dirty(slot) {
                break;
            }
            set_bit(&mut self.tables.used, slot, false);
            slot = if slot + 1 >= self.slots { 0 } else { slot + 1 };
        }
        self.hand = if slot + 1 >= self.slots { 0 } else { slot + 1 };
        let _ = self.write_back(slot);
        self.set_dirty(slot, false);
        let old = usize::from(*self.tables.owner.get(slot)?);
        if old as u32 == self.last_page {
            self.last_page = u32::MAX;
        }
        if old as u32 == self.row_page {
            self.row_page = u32::MAX;
        }
        if old < self.rom_pages + self.ram_pages
            && let Some(entry) = self.pool.get_mut(old)
        {
            *entry = NONE;
        }
        let start = self.slots_at + slot * SECTOR;
        let data = self.pool.get_mut(start..start + SECTOR)?;
        #[cfg(feature = "nes-diagnostics")]
        let t0 = embassy_time::Instant::now();
        let read = self.store.read_sectors(lba, data);
        #[cfg(feature = "nes-diagnostics")]
        crate::nes::diag::card_time(t0.elapsed().as_micros() as u32);
        (self.card_read)(read);
        if !read {
            data.fill(0xff);
            *self.tables.owner.get_mut(slot)? = u16::MAX;
            return Some(slot);
        }
        *self.tables.owner.get_mut(slot)? = page as u16;
        *self.pool.get_mut(page)? = slot as u8;
        Some(slot)
    }

    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn locate(&mut self, page: usize, pages: usize, offset: usize) -> Option<usize> {
        let slot = match self.pool.get(page) {
            Some(&slot) if slot != NONE && page < pages => {
                set_bit(&mut self.tables.used, usize::from(slot), true);
                usize::from(slot)
            }
            Some(_) if page < pages => {
                // GB and NES overwrite each other's RAM code, including lld
                // veneers. Call shared XIP miss handler directly by address.
                core::hint::black_box(Self::fill as fn(&mut Self, usize) -> Option<usize>)(
                    self, page,
                )?
            }
            _ => return None,
        };
        Some(self.slots_at + slot * SECTOR + (offset & (SECTOR - 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameboy::store::{EXTENTS_MAX, Extent, OpenError, RomFolder, RomName};
    extern crate std;
    use std::boxed::Box;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::vec;
    use std::vec::Vec;

    struct FakeStore {
        bytes: Mutex<Vec<u8>>,
        failed_lba: AtomicU32,
        reads: Mutex<Vec<u32>>,
    }

    impl RomStore for FakeStore {
        fn acquire(&self) -> bool {
            true
        }
        fn list(&self, _: RomFolder, _: &mut [RomName]) -> Option<usize> {
            Some(0)
        }
        fn open(&self, _: RomFolder, _: &RomName, _: &mut RomLayout) -> Result<(), OpenError> {
            Err(OpenError::NotFound)
        }
        fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
            self.reads.lock().unwrap().push(lba);
            if self.failed_lba.load(Ordering::Relaxed) == lba {
                return false;
            }
            let bytes = self.bytes.lock().unwrap();
            let start = lba as usize * SECTOR;
            let Some(source) = bytes.get(start..start + out.len()) else {
                return false;
            };
            out.copy_from_slice(source);
            true
        }
        fn write_sectors(&self, lba: u32, data: &[u8]) -> bool {
            let mut bytes = self.bytes.lock().unwrap();
            let start = lba as usize * SECTOR;
            let Some(target) = bytes.get_mut(start..start + data.len()) else {
                return false;
            };
            target.copy_from_slice(data);
            true
        }
        fn open_save(
            &self,
            _: RomFolder,
            _: &RomName,
            _: u32,
            _: &mut RomLayout,
        ) -> Result<(), OpenError> {
            Err(OpenError::NotFound)
        }
    }

    fn make_cache(len: usize) -> (SectorCache, &'static FakeStore) {
        let sectors = len.div_ceil(SECTOR);
        let bytes: Vec<u8> = (0..sectors * SECTOR)
            .map(|i| (i.wrapping_mul(37) + 19) as u8)
            .collect();
        let store = Box::leak(Box::new(FakeStore {
            bytes: Mutex::new(bytes),
            failed_lba: AtomicU32::new(u32::MAX),
            reads: Mutex::new(Vec::new()),
        }));
        let pool_len = sectors.next_multiple_of(4) + MIN_SLOTS * SECTOR;
        let pool = Box::leak(vec![0; pool_len].into_boxed_slice());
        let tables = Box::leak(Box::new(CacheTables::ZERO));
        let mut cache = SectorCache::new(pool, tables, store, |_| {});
        let mut layout = RomLayout {
            len: len as u32,
            extents: [Extent::default(); EXTENTS_MAX],
            extent_count: 1,
        };
        layout.extents[0] = Extent {
            file_sector: 0,
            lba: 0,
            sectors: sectors as u32,
        };
        cache.configure_rom(layout);
        cache.configure_ram(0, None).unwrap();
        (cache, store)
    }

    fn byte(store: &FakeStore, addr: usize) -> u8 {
        store.bytes.lock().unwrap()[addr]
    }

    #[test]
    fn rom_row_reads_both_planes_and_reuses_resident_sector() {
        let (mut cache, store) = make_cache(SECTOR);
        let row = cache.read_rom_row(24);
        assert_eq!(row as u8, byte(store, 24));
        assert_eq!((row >> 8) as u8, byte(store, 32));
        assert_eq!(*store.reads.lock().unwrap(), [0]);

        store.bytes.lock().unwrap()[24] ^= 0xff;
        assert_eq!(cache.read_rom_row(24), row);
        assert_eq!(*store.reads.lock().unwrap(), [0]);
    }

    #[test]
    fn rom_row_falls_back_when_second_plane_crosses_sector() {
        let (mut cache, store) = make_cache(2 * SECTOR);
        let addr = (SECTOR - 8) as u32;
        let row = cache.read_rom_row(addr);
        assert_eq!(row as u8, byte(store, SECTOR - 8));
        assert_eq!((row >> 8) as u8, byte(store, SECTOR));
        assert_eq!(*store.reads.lock().unwrap(), [0, 1]);
    }

    #[test]
    fn rom_row_returns_ff_for_second_plane_past_eof() {
        let (mut cache, store) = make_cache(SECTOR);
        let addr = (SECTOR - 8) as u32;
        let row = cache.read_rom_row(addr);
        assert_eq!(row as u8, byte(store, SECTOR - 8));
        assert_eq!((row >> 8) as u8, 0xff);
        assert_eq!(*store.reads.lock().unwrap(), [0]);
    }

    #[test]
    fn rom_row_retries_after_failed_sector_read() {
        let (mut cache, store) = make_cache(SECTOR);
        store.failed_lba.store(0, Ordering::Relaxed);
        assert_eq!(cache.read_rom_row(24), 0xffff);
        assert_eq!(*store.reads.lock().unwrap(), [0, 0]);
        assert_eq!(cache.last_page, u32::MAX);

        store.failed_lba.store(u32::MAX, Ordering::Relaxed);
        let row = cache.read_rom_row(24);
        assert_eq!(row as u8, byte(store, 24));
        assert_eq!((row >> 8) as u8, byte(store, 32));
        assert_eq!(*store.reads.lock().unwrap(), [0, 0, 0]);
    }

    #[test]
    fn copy_rom_line_miss_leaves_output_and_backing_reads_unchanged() {
        let (cache, store) = make_cache(SECTOR);
        let mut out = [0xa5; 16];
        assert!(!cache.copy_rom_line(0, &mut out));
        assert_eq!(out, [0xa5; 16]);
        assert!(store.reads.lock().unwrap().is_empty());
    }

    #[test]
    fn copy_rom_line_hit_copies_resident_bytes_without_io_or_eviction() {
        let (mut cache, store) = make_cache(2 * SECTOR);
        assert_eq!(cache.read_rom(0), byte(store, 0));
        let page = cache.last_page;
        let reads = store.reads.lock().unwrap().clone();
        let mut out = [0; 16];
        assert!(cache.copy_rom_line(32, &mut out));
        assert_eq!(out, store.bytes.lock().unwrap()[32..48]);
        assert_eq!(cache.last_page, page);
        assert_eq!(*store.reads.lock().unwrap(), reads);
    }

    #[test]
    fn copy_rom_line_rejects_sector_crossing_and_matches_partial_eof_reads() {
        let (mut cache, store) = make_cache(SECTOR + 4);
        assert_eq!(cache.read_rom((SECTOR - 1) as u32), byte(store, SECTOR - 1));
        let mut out = [0x5a; 16];
        assert!(!cache.copy_rom_line((SECTOR - 8) as u32, &mut out));
        assert_eq!(out, [0x5a; 16]);
        assert_eq!(cache.read_rom(SECTOR as u32), byte(store, SECTOR));
        let reads = store.reads.lock().unwrap().clone();
        assert!(cache.copy_rom_line(SECTOR as u32, &mut out));
        for (index, &value) in out.iter().enumerate() {
            assert_eq!(cache.read_rom(SECTOR as u32 + index as u32), value);
        }
        assert_eq!(*store.reads.lock().unwrap(), reads);
    }

    #[test]
    fn copy_rom_line_retry_works_after_failed_sector_read() {
        let (mut cache, store) = make_cache(SECTOR);
        store.failed_lba.store(0, Ordering::Relaxed);
        assert_eq!(cache.read_rom(0), 0xff);
        let mut out = [0x3c; 16];
        assert!(!cache.copy_rom_line(0, &mut out));
        assert_eq!(out, [0x3c; 16]);
        store.failed_lba.store(u32::MAX, Ordering::Relaxed);
        assert_eq!(cache.read_rom(0), byte(store, 0));
        assert!(cache.copy_rom_line(0, &mut out));
        assert_eq!(out, store.bytes.lock().unwrap()[..16]);
        assert_eq!(*store.reads.lock().unwrap(), [0, 0]);
    }

    #[test]
    fn last_page_hit_covers_all_sector_offsets() {
        let (mut cache, store) = make_cache(SECTOR);
        assert_eq!(cache.read_rom(0), byte(store, 0));
        let reads = store.reads.lock().unwrap().len();
        assert_eq!(cache.last_page, 0);
        assert!(cache.last_at + SECTOR <= cache.pool.len());
        for offset in 0..SECTOR {
            assert_eq!(
                cache.read_rom(offset as u32),
                byte(store, offset),
                "offset {offset}"
            );
        }
        assert_eq!(store.reads.lock().unwrap().len(), reads);
    }

    #[test]
    fn row_page_survives_byte_reads_and_is_invalidated_by_eviction() {
        let (mut cache, store) = make_cache(40 * SECTOR);
        let row = |cache: &mut SectorCache, addr: u32| cache.read_rom_row(addr);
        let expect =
            |addr: usize| u16::from(byte(store, addr)) | (u16::from(byte(store, addr + 8)) << 8);
        assert_eq!(row(&mut cache, 16), expect(16));
        assert_eq!(cache.row_page, 0);
        // A byte read elsewhere moves last_page but keeps the row page.
        assert_eq!(cache.read_rom(SECTOR as u32), byte(store, SECTOR));
        assert_eq!(cache.row_page, 0);
        assert_eq!(row(&mut cache, 32), expect(32));
        // Evicting page 0 invalidates the row page, and the next row reads
        // the store again.
        for page in 2..=MIN_SLOTS as u32 + 1 {
            let addr = page * SECTOR as u32;
            assert_eq!(cache.read_rom(addr), byte(store, addr as usize));
        }
        assert_eq!(cache.row_page, u32::MAX);
        assert_eq!(row(&mut cache, 48), expect(48));
    }

    #[test]
    fn last_page_is_invalidated_when_rotating_cache_evicts_it() {
        let (mut cache, store) = make_cache(40 * SECTOR);
        assert_eq!(cache.read_rom(0), byte(store, 0));
        assert_eq!(cache.read_rom(0), byte(store, 0));
        for page in 1..=MIN_SLOTS as u32 {
            let addr = page * SECTOR as u32;
            assert_eq!(cache.read_rom(addr), byte(store, addr as usize));
        }
        assert_eq!(cache.last_page, MIN_SLOTS as u32);
        assert_eq!(cache.read_rom(0), byte(store, 0));
        assert_eq!(cache.last_page, 0);
        assert_eq!(
            store
                .reads
                .lock()
                .unwrap()
                .iter()
                .filter(|&&lba| lba == 0)
                .count(),
            2
        );
    }

    #[test]
    fn failed_fill_returns_ff_without_publishing_fast_page() {
        let (mut cache, store) = make_cache(SECTOR);
        store.failed_lba.store(0, Ordering::Relaxed);
        assert_eq!(cache.read_rom(15), 0xff);
        assert_eq!(cache.last_page, u32::MAX);
        store.failed_lba.store(u32::MAX, Ordering::Relaxed);
        assert_eq!(cache.read_rom(15), byte(store, 15));
        assert_eq!(cache.last_page, 0);
    }

    #[test]
    fn clear_layout_and_ram_reconfigure_invalidate_fast_page() {
        let (mut cache, store) = make_cache(SECTOR);
        assert_eq!(cache.read_rom(3), byte(store, 3));
        assert_eq!(cache.last_page, 0);
        cache.clear_layout();
        assert_eq!(cache.last_page, u32::MAX);
        assert_eq!(cache.read_rom(3), 0xff);

        let mut layout = RomLayout {
            len: SECTOR as u32,
            extents: [Extent::default(); EXTENTS_MAX],
            extent_count: 1,
        };
        layout.extents[0] = Extent {
            file_sector: 0,
            lba: 0,
            sectors: 1,
        };
        cache.configure_rom(layout);
        cache.configure_ram(0, None).unwrap();
        assert_eq!(cache.last_page, u32::MAX);
        assert_eq!(cache.read_rom(3), byte(store, 3));

        store.bytes.lock().unwrap()[3] ^= 0xff;
        cache.configure_ram(0, None).unwrap();
        assert_eq!(cache.last_page, u32::MAX);
        assert_eq!(cache.read_rom(3), byte(store, 3));
    }

    #[test]
    fn partial_eof_sector_and_out_of_rom_page_stay_bounded() {
        let len = SECTOR + 17;
        let (mut cache, store) = make_cache(len);
        for addr in [SECTOR - 1, SECTOR, len - 1, 2 * SECTOR - 1] {
            assert_eq!(cache.read_rom(addr as u32), byte(store, addr));
            assert!(cache.last_at + SECTOR <= cache.pool.len());
        }
        assert_eq!(cache.read_rom((2 * SECTOR) as u32), 0xff);
        assert_eq!(cache.last_page, 1);
        assert_eq!(cache.read_rom((len - 1) as u32), byte(store, len - 1));
    }
}
