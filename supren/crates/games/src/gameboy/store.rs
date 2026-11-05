/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card access for Game Boy sessions. The firmware implements
//! [`RomStore`] and registers it once with [`set_rom_store`]; host tests
//! register an in-memory card.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use supren_no_panic::{no_panic, panic_boundary};

/// Longest ROM file name, in bytes, that the browser lists.
pub const NAME_MAX: usize = 100;
/// ROM files listed from `/GB`.
pub const LIST_MAX: usize = 48;
/// Separate runs of card sectors a ROM file may occupy.
pub const EXTENTS_MAX: usize = 32;
pub const SECTOR: usize = 512;

/// Directory owned by the shared cartridge card service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomFolder {
    GameBoy,
    Nes,
}

impl RomFolder {
    #[no_panic]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GameBoy => "GB",
            Self::Nes => "NES",
        }
    }

    #[no_panic]
    pub fn accepts_rom(self, name: &[u8]) -> bool {
        let has_extension = |extension: &[u8]| {
            name.len() > extension.len()
                && name
                    .get(name.len() - extension.len()..)
                    .is_some_and(|suffix| suffix.eq_ignore_ascii_case(extension))
        };
        match self {
            Self::GameBoy => has_extension(b".gb") || has_extension(b".gbc"),
            Self::Nes => has_extension(b".nes"),
        }
    }
}

/// A file name in `/GB`, UTF-8.
#[derive(Clone, Copy)]
pub struct RomName {
    pub bytes: [u8; NAME_MAX],
    pub len: u8,
}

struct RomRequestSlot {
    ready: AtomicBool,
    folder: UnsafeCell<RomFolder>,
    name: UnsafeCell<RomName>,
}
// SAFETY: `ready` release/acquire handoff grants one side access to the
// request fields at a time.
unsafe impl Sync for RomRequestSlot {}

static ROM_REQUEST: RomRequestSlot = RomRequestSlot {
    ready: AtomicBool::new(false),
    folder: UnsafeCell::new(RomFolder::GameBoy),
    name: UnsafeCell::new(RomName::EMPTY),
};

/// Queues a ROM file to open when selected game session next runs.
#[no_panic]
pub fn request_rom(folder: RomFolder, name: &[u8]) -> bool {
    let Some(name) = RomName::new(name) else {
        return false;
    };
    if ROM_REQUEST.ready.load(Ordering::Acquire) {
        return false;
    }
    // SAFETY: `ready` is false, so no session is reading these fields.
    unsafe {
        *ROM_REQUEST.folder.get() = folder;
        *ROM_REQUEST.name.get() = name;
    }
    ROM_REQUEST.ready.store(true, Ordering::Release);
    true
}

/// Takes pending request for `folder`; requests for another game stay queued.
#[no_panic]
pub fn take_rom_request(folder: RomFolder) -> Option<RomName> {
    if !ROM_REQUEST.ready.load(Ordering::Acquire) {
        return None;
    }
    // SAFETY: `ready` is true, so the writer has completed both fields.
    unsafe {
        if *ROM_REQUEST.folder.get() != folder {
            return None;
        }
        let name = *ROM_REQUEST.name.get();
        ROM_REQUEST.ready.store(false, Ordering::Release);
        Some(name)
    }
}

impl RomName {
    pub const EMPTY: Self = RomName {
        bytes: [0; NAME_MAX],
        len: 0,
    };

    #[no_panic]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..usize::from(self.len)).unwrap_or(&[])
    }

    /// The name as text; invalid UTF-8 shows as empty.
    #[no_panic]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }

    /// Builds a name; `None` when `name` is longer than [`NAME_MAX`].
    #[no_panic]
    pub fn new(name: &[u8]) -> Option<Self> {
        let mut out = Self::EMPTY;
        out.bytes.get_mut(..name.len())?.copy_from_slice(name);
        out.len = name.len() as u8;
        Some(out)
    }

    /// The battery-save file for this ROM: the name with its extension
    /// replaced by `.sav`.
    #[no_panic]
    pub fn save_name(&self) -> Option<Self> {
        let name = self.as_bytes();
        let stem = match name.iter().rposition(|&b| b == b'.') {
            Some(dot) => name.get(..dot)?,
            None => name,
        };
        let mut out = Self::EMPTY;
        out.bytes.get_mut(..stem.len())?.copy_from_slice(stem);
        out.bytes
            .get_mut(stem.len()..stem.len() + 4)?
            .copy_from_slice(b".sav");
        out.len = (stem.len() + 4) as u8;
        Some(out)
    }
}

/// `sectors` card sectors from `lba` hold the file's sectors from
/// `file_sector`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Extent {
    pub file_sector: u32,
    pub lba: u32,
    pub sectors: u32,
}

/// Where a ROM file sits on the card.
#[derive(Clone, Copy)]
pub struct RomLayout {
    pub len: u32,
    pub extents: [Extent; EXTENTS_MAX],
    pub extent_count: usize,
}

impl RomLayout {
    /// The card sector holding file sector `sector`.
    #[no_panic]
    pub fn lba(&self, sector: u32) -> Option<u32> {
        self.extents
            .get(..self.extent_count)?
            .iter()
            .find(|e| sector >= e.file_sector && sector - e.file_sector < e.sectors)
            .map(|e| e.lba + (sector - e.file_sector))
    }
}

/// Why a ROM could not be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    NotFound,
    /// The file is split into more than [`EXTENTS_MAX`] runs of sectors.
    Fragmented,
    Io,
}

/// The firmware's SD card, used by one Game Boy session at a time. Every
/// call except [`RomStore::acquire`] blocks and is valid only while the
/// session holds the card (after `acquire` returned true, before
/// [`release_card`]).
pub trait RomStore: Sync {
    /// Asks for the card (setting [`CARD_WANTED`]). Returns at once; true
    /// once it is this session's.
    fn acquire(&self) -> bool;
    /// Fills `names` with the `.gb`/`.gbc` files in `/GB`; returns the
    /// count, or `None` when the folder cannot be read.
    fn list(&self, folder: RomFolder, names: &mut [RomName]) -> Option<usize>;
    /// Maps ROM file `name` in `/GB` to its card sectors.
    fn open(
        &self,
        folder: RomFolder,
        name: &RomName,
        layout: &mut RomLayout,
    ) -> Result<(), OpenError>;
    /// Reads `out.len() / 512` card sectors from `lba`.
    fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool;
    /// Writes `data.len() / 512` card sectors from `lba`.
    fn write_sectors(&self, lba: u32, data: &[u8]) -> bool;
    /// Maps save file `name` in `/GB` to its card sectors, first creating
    /// it, or extending it with zeros, to at least `len` bytes. Its contents
    /// are then read and written through those sectors only.
    fn open_save(
        &self,
        folder: RomFolder,
        name: &RomName,
        len: u32,
        layout: &mut RomLayout,
    ) -> Result<(), OpenError>;
}

/// Set while a session wants the card; the firmware lends it until this
/// clears.
pub static CARD_WANTED: AtomicBool = AtomicBool::new(false);

/// Hands the card back to the firmware.
#[no_panic]
pub fn release_card() {
    CARD_WANTED.store(false, Ordering::Release);
}

static STORE: AtomicPtr<&'static dyn RomStore> = AtomicPtr::new(core::ptr::null_mut());

/// Registers the card; later calls replace it.
#[no_panic]
pub fn set_rom_store(store: &'static &'static dyn RomStore) {
    STORE.store(core::ptr::from_ref(store).cast_mut(), Ordering::Release);
}

#[no_panic]
pub fn rom_store() -> Option<&'static dyn RomStore> {
    let store = STORE.load(Ordering::Acquire);
    // SAFETY: only `set_rom_store` writes non-null values, from a
    // `&'static &'static dyn RomStore`.
    unsafe { store.as_ref() }.copied()
}

/// The card calls below are the only places a session reaches the firmware's
/// SD stack (`embedded-fatfs`, `sdspi`) through the `dyn` store. Each is a
/// panic boundary so the session logic around it stays proven; card I/O
/// happens at menu time and when saving, never per frame.
#[panic_boundary(reason = "asks the firmware's card service for the card (dyn call)")]
pub fn acquire_card(store: &dyn RomStore) -> bool {
    store.acquire()
}

#[panic_boundary(reason = "lists a folder through the firmware's SD card stack (dyn call)")]
pub fn list_roms(store: &dyn RomStore, folder: RomFolder, names: &mut [RomName]) -> Option<usize> {
    store.list(folder, names)
}

#[panic_boundary(reason = "maps a file through the firmware's SD card stack (dyn call)")]
pub fn open_rom(
    store: &dyn RomStore,
    folder: RomFolder,
    name: &RomName,
    layout: &mut RomLayout,
) -> Result<(), OpenError> {
    store.open(folder, name, layout)
}

#[panic_boundary(
    reason = "creates or maps a save file through the firmware's SD card stack (dyn call)"
)]
pub fn open_save_file(
    store: &dyn RomStore,
    folder: RomFolder,
    name: &RomName,
    len: u32,
    layout: &mut RomLayout,
) -> Result<(), OpenError> {
    store.open_save(folder, name, len, layout)
}

#[panic_boundary(reason = "reads sectors through the firmware's SD card stack (dyn call)")]
pub fn read_card(store: &dyn RomStore, lba: u32, out: &mut [u8]) -> bool {
    store.read_sectors(lba, out)
}

#[panic_boundary(reason = "writes sectors through the firmware's SD card stack (dyn call)")]
pub fn write_card(store: &dyn RomStore, lba: u32, data: &[u8]) -> bool {
    store.write_sectors(lba, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_share_one_card_service() {
        assert_eq!(RomFolder::GameBoy.name(), "GB");
        assert_eq!(RomFolder::Nes.name(), "NES");
        assert!(RomFolder::GameBoy.accepts_rom(b"game.GBC"));
        assert!(!RomFolder::GameBoy.accepts_rom(b"game.nes"));
        assert!(RomFolder::Nes.accepts_rom(b"game.NES"));
        assert!(!RomFolder::Nes.accepts_rom(b"game.gb"));
    }

    #[test]
    fn save_name_replaces_the_extension() {
        let name = RomName::new(b"Pokemon Red.gb").unwrap();
        assert_eq!(name.save_name().unwrap().as_str(), "Pokemon Red.sav");
        let bare = RomName::new(b"tetris").unwrap();
        assert_eq!(bare.save_name().unwrap().as_str(), "tetris.sav");
    }

    #[test]
    fn layout_maps_sectors_through_extents() {
        let mut layout = RomLayout {
            len: 0,
            extents: [Extent::default(); EXTENTS_MAX],
            extent_count: 2,
        };
        layout.extents[0] = Extent {
            file_sector: 0,
            lba: 1000,
            sectors: 8,
        };
        layout.extents[1] = Extent {
            file_sector: 8,
            lba: 5000,
            sectors: 8,
        };
        assert_eq!(layout.lba(0), Some(1000));
        assert_eq!(layout.lba(7), Some(1007));
        assert_eq!(layout.lba(8), Some(5000));
        assert_eq!(layout.lba(15), Some(5007));
        assert_eq!(layout.lba(16), None);
    }
}
