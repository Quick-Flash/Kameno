/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NES battery RAM persistence.

use supren_nes::instance::{Host, Nes};
use supren_no_panic::{no_panic, panic_boundary};

use crate::gameboy::store::{self, OpenError, RomFolder, RomLayout, RomName, RomStore};

#[derive(Clone, Copy, Debug)]
pub(super) enum Error {
    BadName,
    Open,
    Size,
    Fragmented,
    Read,
    Write,
    Core,
}

impl Error {
    #[no_panic]
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::BadName => "Bad save file name",
            Self::Open => "Could not open battery save",
            Self::Size => "Battery save has wrong size",
            Self::Fragmented => "Battery save is fragmented",
            Self::Read => "Battery save read failed",
            Self::Write => "Battery save write failed",
            Self::Core => "Battery RAM access failed",
        }
    }
}

#[no_panic]
fn save_layout(store: &dyn RomStore, name: &RomName, len: usize) -> Result<RomLayout, Error> {
    let mut layout = empty_layout();
    match store::open_rom(store, RomFolder::Nes, name, &mut layout) {
        Ok(()) => {}
        Err(OpenError::NotFound) => {
            store::open_save_file(store, RomFolder::Nes, name, len as u32, &mut layout)
                .map_err(|_| Error::Open)?
        }
        Err(_) => return Err(Error::Open),
    }
    if layout.len as usize != len {
        return Err(Error::Size);
    }
    Ok(layout)
}

#[no_panic]
pub(super) fn load<H: Host>(
    nes: &mut Nes<'_, H>,
    store: &dyn RomStore,
    rom_name: &RomName,
) -> Result<(), Error> {
    let name = rom_name.save_name().ok_or(Error::BadName)?;
    let len = battery_len(nes);
    let layout = save_layout(store, &name, len)?;
    let mut sector = [0; store::SECTOR];
    let mut offset = 0;
    while offset < len {
        let lba = layout
            .lba((offset / store::SECTOR) as u32)
            .ok_or(Error::Fragmented)?;
        let chunk_len = (len - offset).min(store::SECTOR);
        if !store::read_card(store, lba, &mut sector) {
            return Err(Error::Read);
        }
        load_chunk(nes, offset, sector.get(..chunk_len).ok_or(Error::Core)?)?;
        offset += chunk_len;
    }
    finish_load(nes);
    Ok(())
}

#[no_panic]
pub(super) fn save<H: Host>(
    nes: &mut Nes<'_, H>,
    store: &dyn RomStore,
    rom_name: &RomName,
) -> Result<(), Error> {
    let len = battery_len(nes);
    if len == 0 || !nes.battery_dirty() {
        return Ok(());
    }
    let name = rom_name.save_name().ok_or(Error::BadName)?;
    let layout = save_layout(store, &name, len)?;
    let mut sector = [0; store::SECTOR];
    let mut offset = 0;
    while offset < len {
        let lba = layout
            .lba((offset / store::SECTOR) as u32)
            .ok_or(Error::Fragmented)?;
        let chunk_len = (len - offset).min(store::SECTOR);
        save_chunk(nes, offset, sector.get_mut(..chunk_len).ok_or(Error::Core)?)?;
        if !store::write_card(store, lba, &sector) {
            return Err(Error::Write);
        }
        offset += chunk_len;
    }
    mark_saved(nes);
    Ok(())
}

#[panic_boundary(reason = "reads the NES core's cartridge info (expect on a missing header)")]
pub(super) fn battery_len<H: Host>(nes: &Nes<'_, H>) -> usize {
    nes.battery_len()
}

#[panic_boundary(reason = "copies battery RAM into the NES core")]
fn load_chunk<H: Host>(nes: &mut Nes<'_, H>, offset: usize, chunk: &[u8]) -> Result<(), Error> {
    nes.load_battery_chunk(offset, chunk)
        .map_err(|_| Error::Core)
}

#[panic_boundary(reason = "copies battery RAM out of the NES core")]
fn save_chunk<H: Host>(nes: &mut Nes<'_, H>, offset: usize, chunk: &mut [u8]) -> Result<(), Error> {
    nes.save_battery_chunk(offset, chunk)
        .map_err(|_| Error::Core)
}

#[panic_boundary(reason = "tells the NES core its battery RAM was loaded")]
fn finish_load<H: Host>(nes: &mut Nes<'_, H>) {
    nes.finish_battery_load();
}

#[panic_boundary(reason = "tells the NES core its battery RAM was saved")]
fn mark_saved<H: Host>(nes: &mut Nes<'_, H>) {
    nes.mark_battery_saved();
}

#[no_panic]
fn empty_layout() -> RomLayout {
    RomLayout {
        len: 0,
        extents: [store::Extent::default(); store::EXTENTS_MAX],
        extent_count: 0,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use core::mem::MaybeUninit;
    use std::{boxed::Box, sync::Mutex, vec, vec::Vec};
    use supren_nes::instance::{Host, HostContext};

    #[derive(Default)]
    struct State {
        save: Option<Vec<u8>>,
        fail_read: bool,
        fail_write_at: Option<usize>,
        writes: usize,
        opens: usize,
    }

    struct MemoryStore(Mutex<State>);

    impl RomStore for MemoryStore {
        fn acquire(&self) -> bool {
            true
        }
        fn list(&self, _: RomFolder, _: &mut [RomName]) -> Option<usize> {
            Some(0)
        }
        fn open(&self, _: RomFolder, _: &RomName, layout: &mut RomLayout) -> Result<(), OpenError> {
            let mut state = self.0.lock().unwrap();
            state.opens += 1;
            let Some(save) = &state.save else {
                return Err(OpenError::NotFound);
            };
            *layout = layout_for(save.len());
            Ok(())
        }
        fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
            let state = self.0.lock().unwrap();
            if state.fail_read {
                return false;
            }
            let Some(save) = &state.save else {
                return false;
            };
            let start = lba as usize * store::SECTOR;
            let Some(src) = save.get(start..start + out.len()) else {
                return false;
            };
            out.copy_from_slice(src);
            true
        }
        fn write_sectors(&self, lba: u32, data: &[u8]) -> bool {
            let mut state = self.0.lock().unwrap();
            let write_index = state.writes;
            state.writes += 1;
            if state.fail_write_at == Some(write_index) {
                return false;
            }
            let Some(save) = &mut state.save else {
                return false;
            };
            let start = lba as usize * store::SECTOR;
            let Some(dst) = save.get_mut(start..start + data.len()) else {
                return false;
            };
            dst.copy_from_slice(data);
            true
        }
        fn open_save(
            &self,
            _: RomFolder,
            _: &RomName,
            len: u32,
            layout: &mut RomLayout,
        ) -> Result<(), OpenError> {
            let mut state = self.0.lock().unwrap();
            if state.save.is_none() {
                state.save = Some(vec![0; len as usize]);
            }
            *layout = layout_for(state.save.as_ref().unwrap().len());
            Ok(())
        }
    }

    fn layout_for(len: usize) -> RomLayout {
        let mut layout = empty_layout();
        layout.len = len as u32;
        layout.extent_count = 1;
        layout.extents[0] = store::Extent {
            file_sector: 0,
            lba: 0,
            sectors: len.div_ceil(store::SECTOR) as u32,
        };
        layout
    }

    struct TestHost {
        rom: &'static [u8],
        ram: [u8; 8192],
    }
    impl Host for TestHost {
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn rom_read(&mut self, offset: u32) -> u8 {
            self.rom.get(offset as usize).copied().unwrap_or(0)
        }
        fn prg_ram_len(&self) -> u32 {
            self.ram.len() as u32
        }
        fn prg_ram_read(&mut self, offset: u16) -> u8 {
            self.ram[offset as usize]
        }
        fn prg_ram_write(&mut self, offset: u16, value: u8) {
            self.ram[offset as usize] = value;
        }
        fn chr_ram_len(&self) -> u32 {
            8192
        }
        fn chr_ram_read(&mut self, _: u32) -> u8 {
            0
        }
        fn chr_ram_write(&mut self, _: u32, _: u8) {}
        fn draw_line(&mut self, _: u16, _: &[u8; 256], _: u8) {}
        fn audio(&mut self, _: &[u8]) {}
    }

    fn machine() -> &'static mut Nes<'static, TestHost> {
        let mut rom = vec![0u8; 16 + 16 * 1024];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[6] = 2;
        rom[16..24].copy_from_slice(&[0xa9, 0x42, 0x8d, 0x00, 0x60, 0x4c, 0x05, 0x80]);
        for vector in [0x3ffa, 0x3ffc, 0x3ffe] {
            rom[16 + vector + 1] = 0x80;
        }
        let rom = Box::leak(rom.into_boxed_slice());
        let host = TestHost {
            rom,
            ram: [0; 8192],
        };
        let context = Box::leak(Box::new(HostContext::new(host)));
        let slot = Box::leak(Box::new(MaybeUninit::<Nes<'static, TestHost>>::uninit()));
        // SAFETY: leaked slot is fresh uninitialized storage.
        unsafe { Nes::init_in_place(slot, context) }.unwrap()
    }

    fn name() -> RomName {
        RomName::new(b"battery.nes").unwrap()
    }

    #[test]
    fn absent_save_creates_exact_zero_file_and_loads_it() {
        let store = MemoryStore(Mutex::new(State::default()));
        let nes = machine();
        load(nes, &store, &name()).unwrap();
        let state = store.0.lock().unwrap();
        assert_eq!(state.save.as_ref().unwrap().len(), 8192);
        assert!(state.save.as_ref().unwrap().iter().all(|&b| b == 0));
        assert_eq!(state.opens, 1);
        drop(state);
        assert!(!nes.battery_dirty());
    }

    #[test]
    fn exact_save_writes_and_reloads_battery_ram() {
        let store = MemoryStore(Mutex::new(State {
            save: Some(vec![0; 8192]),
            ..State::default()
        }));
        let nes = machine();
        load(nes, &store, &name()).unwrap();
        nes.run_frame();
        assert!(nes.battery_dirty());
        save(nes, &store, &name()).unwrap();
        assert!(!nes.battery_dirty());
        assert_eq!(store.0.lock().unwrap().save.as_ref().unwrap()[0], 0x42);

        let reloaded = machine();
        load(reloaded, &store, &name()).unwrap();
        let mut first = [0];
        reloaded.save_battery_chunk(0, &mut first).unwrap();
        assert_eq!(first[0], 0x42);
    }

    #[test]
    fn wrong_sized_save_is_rejected_without_mutation() {
        for len in [8191, 8193] {
            let store = MemoryStore(Mutex::new(State {
                save: Some(vec![0x5a; len]),
                ..State::default()
            }));
            let before = store.0.lock().unwrap().save.clone();
            let nes = machine();
            assert!(matches!(load(nes, &store, &name()), Err(Error::Size)));
            assert_eq!(store.0.lock().unwrap().save, before);
        }
    }

    #[test]
    fn read_failure_does_not_finish_battery_load() {
        let store = MemoryStore(Mutex::new(State {
            save: Some(vec![0x5a; 8192]),
            fail_read: true,
            ..State::default()
        }));
        let nes = machine();
        nes.run_frame();
        assert!(nes.battery_dirty());
        assert!(matches!(load(nes, &store, &name()), Err(Error::Read)));
        assert!(nes.battery_dirty());
    }

    #[test]
    fn partial_write_failure_keeps_dirty_for_retry() {
        let store = MemoryStore(Mutex::new(State {
            save: Some(vec![0; 8192]),
            fail_write_at: Some(1),
            ..State::default()
        }));
        let nes = machine();
        load(nes, &store, &name()).unwrap();
        nes.run_frame();
        assert!(matches!(save(nes, &store, &name()), Err(Error::Write)));
        assert!(nes.battery_dirty());
        store.0.lock().unwrap().fail_write_at = None;
        save(nes, &store, &name()).unwrap();
        assert!(!nes.battery_dirty());
    }
}
