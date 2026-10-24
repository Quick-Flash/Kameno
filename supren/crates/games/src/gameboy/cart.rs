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
use supren_no_panic::{no_panic, panic_unproven};

use super::store::{LIST_MAX, RomLayout, RomName, RomStore, SECTOR};

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
/// A frame row: 160 palette indices of 6 bits, four in three bytes.
pub const ROW_BYTES: usize = WIDTH * 6 / 8;
/// Most cache slots the pool can hold (bounded by the whole scratch, so the
/// tables' size does not depend on the pool's, and by the `u8` map).
const SLOTS_MAX: usize = {
    let fit = crate::session_scratch::SESSION_BYTES / SECTOR;
    if fit < NONE as usize {
        fit
    } else {
        NONE as usize - 1
    }
};
const NONE: u8 = u8::MAX;

/// Session buffers kept outside `ActiveGame`. Any byte pattern is valid.
#[repr(C)]
pub struct GbScratch {
    pub frame: Frame,
    pub audio: super::audio::AudioRing,
    tables: CartTables,
}

/// The cartridge's bookkeeping, kept out of `ActiveGame`.
#[repr(C)]
struct CartTables {
    layout: RomLayout,
    /// The battery-save file, which backs the cartridge RAM's pages.
    save: RomLayout,
    /// Page held by each slot (see `CartHost::page_lba`), `u16::MAX` none.
    owner: [u16; SLOTS_MAX],
    /// Slots whose cartridge RAM page differs from the save file.
    dirty: [u32; SLOTS_MAX.div_ceil(32)],
    /// Slots read since the replacement hand last passed them.
    used: [u32; SLOTS_MAX.div_ceil(32)],
    /// The ROM file.
    rom: RomName,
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
                core::ptr::addr_of_mut!((*frame).cgb).write(cgb.cgb_mode);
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
    pub const ZERO: Self = GbScratch {
        frame: Frame(UnsafeCell::new(FrameBytes {
            pixels: [[0; ROW_BYTES]; HEIGHT],
            palettes: [[0; 64]; 2],
            cgb: 0,
        })),
        audio: super::audio::AudioRing::EMPTY,
        tables: CartTables {
            layout: RomLayout {
                len: 0,
                extents: [super::store::Extent {
                    file_sector: 0,
                    lba: 0,
                    sectors: 0,
                }; super::store::EXTENTS_MAX],
                extent_count: 0,
            },
            save: RomLayout {
                len: 0,
                extents: [super::store::Extent {
                    file_sector: 0,
                    lba: 0,
                    sectors: 0,
                }; super::store::EXTENTS_MAX],
                extent_count: 0,
            },
            owner: [0; SLOTS_MAX],
            dirty: [0; SLOTS_MAX.div_ceil(32)],
            used: [0; SLOTS_MAX.div_ceil(32)],
            rom: RomName::EMPTY,
        },
    };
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

/// Fewest cache slots worth running with (16 KiB).
const MIN_SLOTS: usize = 32;

/// A machine built in place in a session, present only when the shared
/// scratch was free. Dropping it gives the scratch back.
pub struct Machine {
    gb: MaybeUninit<Gb<CartHost>>,
    present: bool,
}

impl Machine {
    /// Builds the machine at `this` with a fresh host for `store`, if the
    /// shared scratch is free.
    ///
    /// # Safety
    /// `this` must be valid for writes and aligned, and hold no live value.
    #[no_panic]
    pub unsafe fn init_in_place(this: *mut Self, store: &'static dyn RomStore) {
        let parts = crate::session_scratch::take_gb();
        // SAFETY: per the caller; `Gb::init_in_place` fully initializes the
        // machine before `present` says so.
        unsafe {
            let present = parts.is_some();
            if let Some((scratch, pool)) = parts {
                let gb = core::ptr::addr_of_mut!((*this).gb).cast::<Gb<CartHost>>();
                Gb::init_in_place(gb, CartHost::new(scratch, pool, store));
            }
            core::ptr::addr_of_mut!((*this).present).write(present);
        }
    }

    /// A machine that is not there (`get` returns `None`).
    #[no_panic]
    pub const fn absent() -> Self {
        Machine {
            gb: MaybeUninit::uninit(),
            present: false,
        }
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
        self.present.then(|| self.gb.as_mut_ptr())
    }
}

impl Drop for Machine {
    #[no_panic]
    fn drop(&mut self) {
        if core::mem::take(&mut self.present) {
            crate::session_scratch::release();
        }
    }
}

pub struct CartHost {
    /// The page map and cache slots (see the module docs).
    pool: &'static mut [u8],
    frame: &'static Frame,
    audio: &'static super::audio::AudioRing,
    store: &'static dyn RomStore,
    tables: &'static mut CartTables,
    /// Pages of ROM, then of cartridge RAM, in the map.
    rom_pages: usize,
    ram_pages: usize,
    ram_len: usize,
    /// Pool offset of the first slot.
    slots_at: usize,
    slots: usize,
    /// Next slot to replace.
    hand: usize,
    /// The ROM page read last (`u32::MAX` none) and its slot's pool
    /// offset: most reads hit it, and skip the map.
    last_page: u32,
    last_at: usize,
    /// Cartridge RAM changed since the last flush.
    pub ram_dirty: bool,
    /// Cartridge RAM changed since the session last cleared this.
    pub ram_written: bool,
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
        tables.layout.len = 0;
        tables.layout.extent_count = 0;
        CartHost {
            pool,
            frame,
            audio,
            store,
            tables,
            rom_pages: 0,
            ram_pages: 0,
            ram_len: 0,
            slots_at: 0,
            slots: 0,
            hand: 0,
            last_page: u32::MAX,
            last_at: 0,
            ram_dirty: false,
            ram_written: false,
        }
    }

    /// Inserts the ROM at `layout`, with no cartridge RAM until
    /// [`CartHost::fit_ram`] (which the header decides). Fails when even the
    /// page map does not fit.
    #[no_panic]
    pub fn load(&mut self, layout: RomLayout, rom: RomName) -> Result<(), FitError> {
        self.tables.layout = layout;
        self.tables.rom = rom;
        self.fit_ram(0, None)
    }

    /// Lays out the pool for `ram_len` bytes of cartridge RAM backed by the
    /// save file at `save` (at least `ram_len` long), emptying the cache.
    #[no_panic]
    pub fn fit_ram(&mut self, ram_len: usize, save: Option<RomLayout>) -> Result<(), FitError> {
        let rom_pages = (self.tables.layout.len as usize).div_ceil(SECTOR);
        let ram_pages = ram_len.div_ceil(SECTOR);
        match save {
            Some(save) if save.len as usize >= ram_len => self.tables.save = save,
            None if ram_len == 0 => self.tables.save.extent_count = 0,
            _ => return Err(FitError::NoSave),
        }
        let slots_at = (rom_pages + ram_pages).next_multiple_of(4);
        let slots = (self.pool.len().saturating_sub(slots_at) / SECTOR).min(SLOTS_MAX);
        if slots < MIN_SLOTS {
            return Err(FitError::TooLarge);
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

    /// The loaded ROM file; empty when none is.
    #[no_panic]
    pub fn rom(&self) -> &RomName {
        &self.tables.rom
    }

    /// The save file's card sector holding byte `offset`.
    #[no_panic]
    pub fn save_lba(&self, offset: usize) -> Option<u32> {
        self.tables.save.lba((offset / SECTOR) as u32)
    }

    /// Whether a ROM is loaded (the list has not borrowed the pool since).
    #[no_panic]
    pub fn loaded(&self) -> bool {
        self.tables.layout.len != 0
    }

    /// The ROM list written by [`CartHost::names_mut`]; `None` while a ROM
    /// is loaded.
    #[no_panic]
    pub fn names(&self) -> Option<&[RomName; LIST_MAX]> {
        let bytes = self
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
        self.tables.layout.len = 0;
        self.tables.rom = RomName::EMPTY;
        // Every page reads as unmapped until the next `load`.
        self.last_page = u32::MAX;
        self.rom_pages = 0;
        self.ram_pages = 0;
        self.ram_len = 0;
        self.slots_at = 0;
        self.slots = 0;
        self.tables.dirty = [0; SLOTS_MAX.div_ceil(32)];
        let bytes = self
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

    /// The card sector of page `page`: ROM pages first, then the cartridge
    /// RAM's, in the save file.
    #[no_panic]
    fn page_lba(&self, page: usize) -> Option<u32> {
        if page < self.rom_pages {
            self.tables.layout.lba(page as u32)
        } else {
            self.tables.save.lba((page - self.rom_pages) as u32)
        }
    }

    #[no_panic]
    fn slot_dirty(&self, slot: usize) -> bool {
        bit(&self.tables.dirty, slot)
    }

    #[no_panic]
    fn set_dirty(&mut self, slot: usize, dirty: bool) {
        set_bit(&mut self.tables.dirty, slot, dirty);
    }

    /// Writes slot `slot`'s changed RAM page back to the save file.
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

    /// Writes every changed cartridge RAM page to the save file; true when
    /// all reached it.
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    pub fn flush(&mut self) -> bool {
        let mut ok = true;
        for slot in 0..self.slots {
            ok &= self.write_back(slot);
        }
        if ok {
            self.ram_dirty = false;
        }
        ok
    }

    /// Writes one changed cartridge RAM page to the save file: whether it
    /// reached it, or `None` when no page has changed.
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    pub fn flush_one(&mut self) -> Option<bool> {
        let slot = (0..self.slots).find(|&slot| self.slot_dirty(slot))?;
        Some(self.write_back(slot))
    }

    /// Loads page `page` into the next slot, first writing back the RAM page
    /// it replaces if changed; returns the slot.
    #[inline(never)]
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn fill(&mut self, page: usize) -> Option<usize> {
        let lba = self.page_lba(page)?;
        // Clock: the hand passes over slots read since it last came by,
        // clearing their mark, and takes the first unmarked one. Pages used
        // all the time (bank 0) stay; a sweep through other banks replaces
        // its own pages first. Changed RAM pages are passed over too, unless
        // every slot holds one: writing one back here stalls the frame
        // (card writes can take over 100 ms), and saving writes them anyway.
        let mut slot = self.hand;
        for _ in 0..2 * self.slots {
            if !bit(&self.tables.used, slot) && !self.slot_dirty(slot) {
                break;
            }
            set_bit(&mut self.tables.used, slot, false);
            slot = if slot + 1 >= self.slots { 0 } else { slot + 1 };
        }
        self.hand = if slot + 1 >= self.slots { 0 } else { slot + 1 };
        // A failed write-back loses that page's changes.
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
        super::diag::card_read(read);
        if !read {
            // The page reads as 0xFF until read again.
            data.fill(0xff);
            *self.tables.owner.get_mut(slot)? = u16::MAX;
            return Some(slot);
        }
        *self.tables.owner.get_mut(slot)? = page as u16;
        *self.pool.get_mut(page)? = slot as u8;
        Some(slot)
    }

    /// Pool offset of byte `offset` of page `page` (`page < pages`), loading
    /// the page on a miss.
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

impl Host for CartHost {
    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn rom_read(&mut self, addr: u32) -> u8 {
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
        // Pages whose read failed stay out of the map, and so out of here.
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

    #[inline(always)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn rom_read16(&mut self, addr: u32) -> u16 {
        u16::from(self.rom_read(addr)) | u16::from(self.rom_read(addr.wrapping_add(1))) << 8
    }

    #[no_panic]
    fn rom_len(&self) -> u32 {
        self.tables.layout.len
    }

    // Rare next to ROM reads; kept out of the many instruction copies.
    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn cart_ram_read(&mut self, addr: u32) -> u8 {
        let a = addr as usize;
        if a >= self.ram_len {
            return 0xff;
        }
        let at = self.locate(
            self.rom_pages + a / SECTOR,
            self.rom_pages + self.ram_pages,
            a,
        );
        at.and_then(|at| self.pool.get(at).copied()).unwrap_or(0xff)
    }

    // Rare next to ROM reads; kept out of the many instruction copies.
    #[inline(never)]
    #[panic_unproven(reason = "a miss calls the firmware's RomStore, outside the panic policy")]
    fn cart_ram_write(&mut self, addr: u32, value: u8) {
        let a = addr as usize;
        if a >= self.ram_len {
            return;
        }
        let Some(at) = self.locate(
            self.rom_pages + a / SECTOR,
            self.rom_pages + self.ram_pages,
            a,
        ) else {
            return;
        };
        if let Some(byte) = self.pool.get_mut(at)
            && *byte != value
        {
            *byte = value;
            self.set_dirty((at - self.slots_at) / SECTOR, true);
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

    /// The device's pool size: what the shared buffers leave after
    /// `GbScratch` and ~39 KB of hot code.
    const TEST_POOL: usize =
        crate::session_scratch::SESSION_BYTES - core::mem::size_of::<GbScratch>() - 39 * 1024;

    /// A card holding one ROM split into two runs of sectors, second half
    /// first.
    struct MemCard {
        bytes: std::sync::Mutex<Vec<u8>>,
    }

    impl RomStore for MemCard {
        fn acquire(&self) -> bool {
            true
        }
        fn list(&self, _names: &mut [RomName]) -> Option<usize> {
            Some(0)
        }
        fn open(&self, _name: &RomName, _layout: &mut RomLayout) -> Result<(), OpenError> {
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
        let scratch: &'static mut GbScratch = Box::leak(Box::new(GbScratch::ZERO));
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
            .open_save(&RomName::EMPTY, ram_len as u32, &mut save)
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
