/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `diag.rs` hooks without `nes-diagnostics`: no counters or device logs.

use supren_no_panic::no_panic;

pub(crate) struct Samples;

impl Samples {
    pub const EMPTY: Self = Samples;
}

#[derive(Clone, Copy, Default)]
pub(super) struct Request;

#[inline(always)]
#[no_panic]
pub(super) fn starting() {}

#[inline(always)]
#[no_panic]
pub(super) fn parse_request(_name: &mut super::super::gameboy::store::RomName) -> Request {
    Request
}

#[inline(always)]
#[no_panic]
pub(super) fn started(_rom: &str, _mapper: u16, _region: &str, _request: Request) {}

#[inline(always)]
#[no_panic]
pub(super) fn listed(_count: Option<usize>) {}

#[inline(always)]
#[no_panic]
pub(super) fn opened(_rom: &str, _ok: bool, _extents: usize) {}

#[inline(always)]
#[no_panic]
pub(super) fn phase(_rom: &str, _stage: &str) {}

#[inline(always)]
#[no_panic]
#[cfg(target_os = "none")]
pub(super) fn code_loaded(_base: u32) {}

#[inline(always)]
#[no_panic]
pub(super) fn autostart(_rom: &str, _found: Option<usize>) {}

#[inline(always)]
#[no_panic]
pub(super) fn frame_done(_us: u32, _samples: &Samples) {}

#[inline(always)]
#[no_panic]
pub(super) fn joypad() -> Option<u16> {
    None
}

#[inline(always)]
#[no_panic]
pub(super) fn draw_begin(_samples: &mut Samples) -> bool {
    false
}

#[inline(always)]
#[no_panic]
pub(super) fn draw_end(_sampled: bool) {}

#[inline(always)]
#[no_panic]
pub(super) fn stopping() {}

#[inline(always)]
#[no_panic]
pub(super) fn card_read(_ok: bool) {}

#[inline(always)]
#[no_panic]
pub(crate) fn sound_queued(_samples: u32) {}

#[inline(always)]
#[no_panic]
pub(crate) fn sound_dry() {}

#[inline(always)]
#[no_panic]
pub(crate) fn sound_overflow(_samples: u32) {}

#[inline(always)]
#[no_panic]
pub(super) fn error(_rom: &str, _detail: &str) {}

#[inline(always)]
#[no_panic]
pub(super) fn tick(_rom: &str) {}
