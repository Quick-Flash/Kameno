/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::{nes::Machine, output::LineJob};

/// Typed host storage borrowed by one NES core. Implementations can use
/// interior mutability for synchronous bus and output operations.
pub trait BusHost {
    fn supports_line_jobs(&self) -> bool {
        false
    }
    fn supports_prefetch(&self) -> bool {
        false
    }
    fn prg_read(&self, offset: u32) -> u8;
    fn ram_read(&self, offset: u16) -> u8;
    fn ram_write(&self, offset: u16, value: u8);
    fn chr_read(&self, offset: u32) -> u8;
    fn chr_read_row(&self, offset: u32) -> u16 {
        u16::from(self.chr_read(offset)) | (u16::from(self.chr_read(offset + 8)) << 8)
    }
    fn chr_write(&self, offset: u32, value: u8);
    fn prg_prefetch(&self, _offset: u32, _out: &mut [u8; 16]) -> bool {
        false
    }
    fn draw_line_job(&self, _y: u16, _job: &LineJob) -> bool {
        false
    }
    /// Where to build line `y`'s job in place, or `None` to build it in the
    /// core and pass it to [`BusHost::draw_line_job`]. A returned slot stays
    /// valid and unread until [`BusHost::commit_line_job`] for `y`.
    fn line_job_slot(&self, _y: u16) -> Option<core::ptr::NonNull<LineJob>> {
        None
    }
    /// The job built in the slot from [`BusHost::line_job_slot`] is done.
    fn commit_line_job(&self, _y: u16) {}
    fn draw_line(&self, _core: &Machine, _y: u16, _indices: &[u8; 256], _mask: u8) {}
    fn audio(&self, _samples: &[u8]) {}
    /// End of each frame, with the core: a runner can read it or stop it.
    fn frame(&self, _core: &mut Machine) {}
}

/// Stands in for the host on a core that has none attached yet (the state
/// `nes_init_in_place` leaves it in, and what the unit tests that build bare
/// cores run on). PRG reads as open bus, CHR and cartridge RAM as zero;
/// writes are dropped.
struct NullHost;

impl BusHost for NullHost {
    fn prg_read(&self, _offset: u32) -> u8 {
        0xff
    }
    fn ram_read(&self, _offset: u16) -> u8 {
        0
    }
    fn ram_write(&self, _offset: u16, _value: u8) {}
    fn chr_read(&self, _offset: u32) -> u8 {
        0
    }
    fn chr_write(&self, _offset: u32, _value: u8) {}
}

static NULL_HOST: NullHost = NullHost;

/// PRG/CHR window origins and typed host storage.
#[derive(Clone, Copy)]
pub struct BusCallbacks<'a> {
    pub host: &'a dyn BusHost,
    pub prg_base: u32,
    pub chr_base: u32,
}

impl<'a> BusCallbacks<'a> {
    pub const fn empty() -> Self {
        Self {
            host: &NULL_HOST,
            prg_base: 0,
            chr_base: 0,
        }
    }
}
