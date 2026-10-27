/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/// Mandatory synchronous callbacks for host-owned CPU and PPU cartridge storage.
///
/// Callbacks run serially on the emulation caller. `data` and backing storage
/// must remain valid while any context references this table. PRG and CHR
/// offsets include the configured bank bases below; RAM offsets are within
/// `$6000..$7fff`.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct BusVtable {
    pub prg_read: unsafe fn(*mut (), u32) -> u8,
    pub ram_read: unsafe fn(*mut (), u16) -> u8,
    pub ram_write: unsafe fn(*mut (), u16, u8),
    pub chr_read: unsafe fn(*mut (), u32) -> u8,
    /// Fetch pattern planes at offset and offset + 8, in order.
    pub chr_read_row: unsafe fn(*mut (), u32) -> u16,
    pub chr_write: unsafe fn(*mut (), u32, u8),
}

/// Optional CPU-bus storage for one NES context. A null table uses core-owned
/// contiguous pointers. A present table requires every callback above.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct BusCallbacks {
    pub data: *mut (),
    /// Optional read-only copy of one aligned 16-byte ROM line. Returns false
    /// without backing I/O when it is not resident. Only immutable PRG boards
    /// with invalidation through nes_load_prgrom_8k may enable this.
    pub prg_prefetch: Option<unsafe fn(*mut (), u32, &mut [u8; 16]) -> bool>,
    pub table: Option<&'static BusVtable>,
    /// Added when PRG banks are mapped, rather than on every byte read.
    /// Zero for hosts storing PRG separately; file offset for a whole-ROM host.
    pub prg_base: u32,
    /// Same for CHR ROM. Keep zero for CHR RAM or separately stored CHR.
    pub chr_base: u32,
}
