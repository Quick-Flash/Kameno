/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Allocation-free sector cache for ROM bytes and save-backed RAM bytes.

use supren_no_panic::{no_panic, panic_unproven};

use super::super::store::{RomLayout, RomStore, SECTOR};

const NONE: u8 = u8::MAX;
/// Bound tables by available session scratch and the one-byte page map.
const SLOTS_MAX: usize = {
    let fit = crate::session_scratch::SESSION_BYTES / SECTOR;
    if fit < NONE as usize {
        fit
    } else {
        NONE as usize - 1
    }
};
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
            return self
                .pool
                .get(self.last_at + (addr as usize & (SECTOR - 1)))
                .copied()
                .unwrap_or(0xff);
        }
        let Some(at) = self.locate(page as usize, self.rom_pages, addr as usize) else {
            return 0xff;
        };
        if self
            .pool
            .get(page as usize)
            .is_some_and(|&slot| slot != NONE)
        {
            self.last_page = page;
            self.last_at = at - (addr as usize & (SECTOR - 1));
        }
        self.pool.get(at).copied().unwrap_or(0xff)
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
        if old < self.rom_pages + self.ram_pages
            && let Some(entry) = self.pool.get_mut(old)
        {
            *entry = NONE;
        }
        let start = self.slots_at + slot * SECTOR;
        let data = self.pool.get_mut(start..start + SECTOR)?;
        let read = self.store.read_sectors(lba, data);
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
            Some(_) if page < pages => self.fill(page)?,
            _ => return None,
        };
        Some(self.slots_at + slot * SECTOR + (offset & (SECTOR - 1)))
    }
}
