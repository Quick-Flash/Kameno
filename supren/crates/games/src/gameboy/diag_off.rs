/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `diag.rs`'s hooks without the `gb-diagnostics` feature: nothing logged,
//! counted, scripted or sampled.

use supren_no_panic::no_panic;

use super::store::RomName;

#[derive(Clone, Copy, Default)]
pub(super) struct Request;

#[inline(always)]
#[no_panic]
pub(super) fn parse_request(_name: &mut RomName) -> Request {
    Request
}
#[inline(always)]
#[no_panic]
pub(super) fn frame_done(_us: u32) {}
#[inline(always)]
#[no_panic]
pub(super) fn dropped(_frames: u32) {}
#[inline(always)]
#[no_panic]
pub(super) fn drawn() {}
#[inline(always)]
#[no_panic]
pub(super) fn beam_gave_up() {}
#[inline(always)]
#[no_panic]
pub(super) fn sound_dry() {}
#[inline(always)]
#[no_panic]
pub(super) fn sound_overflow(_frames: u32) {}
#[inline(always)]
#[no_panic]
pub(super) fn sound_queued(_frames: u32) {}
#[inline(always)]
#[no_panic]
pub(super) fn card_read(_ok: bool) {}
#[inline(always)]
#[no_panic]
pub(super) fn joypad(_frame: u32) -> Option<u8> {
    None
}
#[inline(always)]
#[no_panic]
pub(super) fn starting() {}
#[inline(always)]
#[no_panic]
pub(super) fn started(_rom: &str, _ram_len: usize, _frame: u32, _request: Request) {}
#[inline(always)]
#[no_panic]
pub(super) fn listed(_count: Option<usize>) {}
#[inline(always)]
#[no_panic]
pub(super) fn opened(_rom: &str, _ok: bool, _extents: usize) {}
#[inline(always)]
#[no_panic]
pub(super) fn autostart(_rom: &str, _found: Option<usize>) {}
#[inline(always)]
#[no_panic]
pub(super) fn tick(_rom: &str, _frame: u32) {}
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
#[inline(always)]
#[no_panic]
pub(crate) fn code_loaded(_base: u32) {}
#[inline(always)]
#[no_panic]
pub(super) fn frame_begin() -> bool {
    false
}
#[inline(always)]
#[no_panic]
pub(super) fn frame_end(_profiling: bool) {}
