/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NES cartridge host and firmware session storage.

mod battery;
mod host;
mod live;

#[cfg_attr(not(feature = "nes-diagnostics"), path = "diag_off.rs")]
pub mod diag;

pub use host::{mark_line_packer_running, pack_next_line};
pub use live::NesLive;

#[cfg(test)]
mod cart_diag_tests;
#[cfg(test)]
mod tests;

use core::mem::MaybeUninit;
use supren_nes::instance::Nes;
use supren_no_panic::no_panic;

use crate::gameboy::{
    audio::AudioRing,
    cart::cache::CacheTables,
    store::{LIST_MAX, RomName},
};

use host::{AUDIO_SAMPLES_MAX, CHR_RAM_BYTES, NesHost, PRG_RAM_BYTES};

/// Fixed NES session data; page cache occupies remaining shared session bytes.
#[repr(C)]
pub(crate) struct NesScratch {
    vm: MaybeUninit<Nes<NesHost>>,
    cache_tables: CacheTables,
    prg_ram: [u8; PRG_RAM_BYTES],
    chr_ram: [u8; CHR_RAM_BYTES],
    audio_samples: [u8; AUDIO_SAMPLES_MAX],
    audio: AudioRing,
    profiler: diag::Samples,
    roms: [RomName; LIST_MAX],
}

impl NesScratch {
    #[no_panic]
    pub(crate) unsafe fn reset_in_place(destination: *mut NesScratch) {
        // SAFETY: caller owns session scratch and has dropped any pinned VM.
        // Clear large arrays in place; do not place a full scratch temporary
        // on the task stack.
        unsafe {
            core::ptr::addr_of_mut!((*destination).vm).write(MaybeUninit::uninit());
            core::ptr::addr_of_mut!((*destination).cache_tables).write(CacheTables::ZERO);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*destination).prg_ram), 0, 1);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*destination).chr_ram), 0, 1);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*destination).audio_samples), 0, 1);
            core::ptr::write_bytes(core::ptr::addr_of_mut!((*destination).audio), 0, 1);
            core::ptr::addr_of_mut!((*destination).profiler).write(diag::Samples::EMPTY);
            let names = core::ptr::addr_of_mut!((*destination).roms).cast::<RomName>();
            for index in 0..LIST_MAX {
                names.add(index).write(RomName::EMPTY);
            }
        }
    }
}
