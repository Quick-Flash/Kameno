/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flat 64 KiB memory for single-step CPU vectors. Test builds only.
//!
//! While a bus is active, `nes_cpu.rs` sends every CPU-visible read and
//! write here: `nes_read_cpu_inner`/`nes_write_cpu` (whole map, so no RAM
//! mirroring and no PPU/APU/joypad/mapper side effects) and the direct
//! `cpu_ram` accesses (zero-page pointers, stack). Direct `cpu_ram` writes
//! still land in `cpu_ram` too; nothing reads it while a bus is active.

use core::cell::Cell;
use core::ptr;
use std::{boxed::Box, vec::Vec};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BusAccess {
    pub address: u16,
    pub data: u8,
    pub write: bool,
}

pub(crate) struct FlatBus {
    pub memory: Box<[u8; 65_536]>,
    /// Every access during the current case, in the order the core made it.
    pub accesses: Vec<BusAccess>,
    touched: Vec<u16>,
}

impl FlatBus {
    pub(crate) fn new() -> Self {
        Self {
            memory: Box::new([0; 65_536]),
            accesses: Vec::with_capacity(16),
            touched: Vec::with_capacity(16),
        }
    }

    pub(crate) fn reset_case(&mut self) {
        for address in self.touched.drain(..) {
            self.memory[address as usize] = 0;
        }
        for access in self.accesses.drain(..) {
            if access.write {
                self.memory[access.address as usize] = 0;
            }
        }
    }

    pub(crate) fn initialize(&mut self, address: u16, value: u8) {
        self.memory[address as usize] = value;
        self.touched.push(address);
    }
}

std::thread_local! {
    static ACTIVE_BUS: Cell<*mut FlatBus> = const { Cell::new(ptr::null_mut()) };
}

pub(crate) struct BusGuard(*mut FlatBus);

impl Drop for BusGuard {
    fn drop(&mut self) {
        ACTIVE_BUS.with(|active| active.set(self.0));
    }
}

/// Routes the core's CPU bus on this thread to `bus` until the guard drops.
pub(crate) fn activate(bus: &mut FlatBus) -> BusGuard {
    BusGuard(ACTIVE_BUS.with(|active| active.replace(bus)))
}

pub(crate) fn active() -> bool {
    ACTIVE_BUS.with(|active| !active.get().is_null())
}

fn with_bus<T>(f: impl FnOnce(&mut FlatBus) -> T) -> Option<T> {
    ACTIVE_BUS.with(|active| {
        let bus = active.get();
        if bus.is_null() {
            None
        } else {
            // SAFETY: the guard holds a live, exclusively used FlatBus for
            // the duration of the CPU step; this call is the only borrow.
            Some(f(unsafe { &mut *bus }))
        }
    })
}

/// `Some(value)` when a bus is active.
pub(crate) fn read(address: u16) -> Option<u8> {
    with_bus(|bus| {
        let data = bus.memory[address as usize];
        bus.accesses.push(BusAccess {
            address,
            data,
            write: false,
        });
        data
    })
}

/// Little-endian pointer from zero page, wrapping within page 0.
pub(crate) fn read_zp_pointer(address: u8) -> Option<u16> {
    let low = read(u16::from(address))?;
    let high = read(u16::from(address.wrapping_add(1)))?;
    Some(u16::from(low) | u16::from(high) << 8)
}

/// Stack byte at `$0100 | sp`.
pub(crate) fn read_stack(sp: u8) -> Option<u8> {
    read(0x100 | u16::from(sp))
}

/// `true` when a bus is active and took the write.
pub(crate) fn write(address: u16, data: u8) -> bool {
    with_bus(|bus| {
        bus.memory[address as usize] = data;
        bus.accesses.push(BusAccess {
            address,
            data,
            write: true,
        });
    })
    .is_some()
}

pub(crate) fn write_stack(sp: u8, data: u8) {
    write(0x100 | u16::from(sp), data);
}
