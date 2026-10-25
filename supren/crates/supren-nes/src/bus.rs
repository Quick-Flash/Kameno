/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::ffi::c_void;

/// Mandatory synchronous callbacks for host-owned CPU and PPU cartridge storage.
///
/// Callbacks run serially on the emulation caller. `data` and backing storage
/// must remain valid while any context references this table. PRG and CHR
/// offsets are byte offsets from original ROM/RAM bases; RAM offsets are
/// within `$6000..$7fff`.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct BusVtable {
    pub prg_read: unsafe fn(*mut c_void, u32) -> u8,
    pub ram_read: unsafe fn(*mut c_void, u16) -> u8,
    pub ram_write: unsafe fn(*mut c_void, u16, u8),
    pub chr_read: unsafe fn(*mut c_void, u32) -> u8,
    pub chr_write: unsafe fn(*mut c_void, u32, u8),
}

/// Optional CPU-bus storage for one NES context. A null table uses core-owned
/// contiguous pointers. A present table requires every callback above.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct BusCallbacks {
    pub data: *mut c_void,
    pub table: Option<&'static BusVtable>,
}
