/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flat 64 KiB memory for single-step CPU vectors. Test builds only.
//!
//! While a bus is active, `nes_cpu.rs` sends CPU-visible reads/writes here.
//! Direct internal stack accesses use the stack hooks; all zero-page pointer
//! accesses use the same CPU RAM bus path as ordinary internal RAM.

use core::cell::RefCell;
use std::rc::Rc;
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
    static ACTIVE_BUS: RefCell<Option<Rc<RefCell<FlatBus>>>> = const { RefCell::new(None) };
}

pub(crate) struct BusGuard(Option<Rc<RefCell<FlatBus>>>);

impl Drop for BusGuard {
    fn drop(&mut self) {
        ACTIVE_BUS.with(|active| *active.borrow_mut() = self.0.take());
    }
}

/// Routes the core's CPU bus on this thread to `bus` until the guard drops.
pub(crate) fn activate(bus: &Rc<RefCell<FlatBus>>) -> BusGuard {
    BusGuard(ACTIVE_BUS.with(|active| active.replace(Some(Rc::clone(bus)))))
}

pub(crate) fn active() -> bool {
    ACTIVE_BUS.with(|active| active.borrow().is_some())
}

fn with_bus<T>(f: impl FnOnce(&mut FlatBus) -> T) -> Option<T> {
    ACTIVE_BUS.with(|active| {
        let bus = Rc::clone(active.borrow().as_ref()?);
        let mut bus = bus.try_borrow_mut().ok()?;
        Some(f(&mut bus))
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
