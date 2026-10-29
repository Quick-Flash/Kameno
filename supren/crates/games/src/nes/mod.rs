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
use supren_nes::instance::{HostContext, Nes};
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
    vm: MaybeUninit<Nes<'static, NesHost>>,
    // Drop VM before initialized host context; reset returns both slots to uninitialized.
    host: MaybeUninit<HostContext<NesHost>>,
    line_ring: MaybeUninit<host::LineRing>,
    cache_tables: CacheTables,
    prg_ram: [u8; PRG_RAM_BYTES],
    chr_ram: [u8; CHR_RAM_BYTES],
    audio_samples: [u8; AUDIO_SAMPLES_MAX],
    audio: AudioRing,
    profiler: diag::Samples,
    roms: [RomName; LIST_MAX],
}

impl NesScratch {
    #[cfg(test)]
    pub(crate) const EMPTY: Self = Self {
        vm: MaybeUninit::uninit(),
        host: MaybeUninit::uninit(),
        line_ring: MaybeUninit::new(host::LineRing::new()),
        cache_tables: CacheTables::ZERO,
        prg_ram: [0; PRG_RAM_BYTES],
        chr_ram: [0; CHR_RAM_BYTES],
        audio_samples: [0; AUDIO_SAMPLES_MAX],
        audio: AudioRing::EMPTY,
        profiler: diag::Samples::EMPTY,
        roms: [RomName::EMPTY; LIST_MAX],
    };

    #[cfg(test)]
    pub(crate) fn new_for_test() -> Self {
        Self::EMPTY
    }

    #[no_panic]
    pub(crate) fn reset(&mut self) {
        self.vm = MaybeUninit::uninit();
        self.host = MaybeUninit::uninit();
        self.line_ring = MaybeUninit::new(host::LineRing::new());
        self.cache_tables = CacheTables::ZERO;
        self.prg_ram.fill(0);
        self.chr_ram.fill(0);
        self.audio_samples.fill(0);
        self.audio = AudioRing::EMPTY;
        self.profiler = diag::Samples::EMPTY;
        self.roms.fill(RomName::EMPTY);
    }
}
