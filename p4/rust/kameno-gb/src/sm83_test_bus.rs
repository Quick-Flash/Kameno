/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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
    pub accesses: Vec<BusAccess>,
    touched: Vec<u16>,
}

impl FlatBus {
    pub(crate) fn new() -> Self {
        Self {
            memory: Box::new([0; 65_536]),
            accesses: Vec::with_capacity(8),
            touched: Vec::with_capacity(16),
        }
    }

    pub(crate) fn reset_case(&mut self) {
        for address in self.touched.drain(..) {
            self.memory[address as usize] = 0;
        }
        self.accesses.clear();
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

pub(crate) fn activate(bus: &mut FlatBus) -> BusGuard {
    let previous = ACTIVE_BUS.with(|active| active.replace(bus));
    BusGuard(previous)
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
            // The guard borrows the stack-owned bus for the duration of the CPU step.
            // SAFETY: bus is a live pointer to the caller's stack-owned FlatBus; this call holds the only borrow.
            Some(unsafe { f(&mut *bus) })
        }
    })
}

pub(crate) fn read8(address: u16) -> Option<u8> {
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

fn read_bytes(address: u16, count: u8) -> Option<u32> {
    with_bus(|bus| {
        let mut value = 0;
        for offset in 0..count {
            let current = address.wrapping_add(offset as u16);
            let data = bus.memory[current as usize];
            bus.accesses.push(BusAccess {
                address: current,
                data,
                write: false,
            });
            value |= (data as u32) << (offset * 8);
        }
        value
    })
}

pub(crate) fn read16(address: u16) -> Option<u16> {
    read_bytes(address, 2).map(|value| value as u16)
}

pub(crate) fn read32(address: u16) -> Option<u32> {
    read_bytes(address, 4)
}

pub(crate) fn write8(address: u16, data: u8) -> bool {
    with_bus(|bus| {
        bus.memory[address as usize] = data;
        bus.touched.push(address);
        bus.accesses.push(BusAccess {
            address,
            data,
            write: true,
        });
    })
    .is_some()
}

fn write_bytes(address: u16, value: u32, count: u8) -> bool {
    with_bus(|bus| {
        for offset in 0..count {
            let current = address.wrapping_add(offset as u16);
            let data = (value >> (offset * 8)) as u8;
            bus.memory[current as usize] = data;
            bus.touched.push(current);
            bus.accesses.push(BusAccess {
                address: current,
                data,
                write: true,
            });
        }
    })
    .is_some()
}

pub(crate) fn write16(address: u16, value: u16) -> bool {
    write_bytes(address, value as u32, 2)
}

pub(crate) fn write32(address: u16, value: u32) -> bool {
    write_bytes(address, value, 4)
}
