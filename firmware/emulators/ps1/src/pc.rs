// SPDX-License-Identifier: GPL-3.0-or-later

//! On a PC the disc is read at once, by a function the host gives.

use alloc::boxed::Box;
use core::cell::RefCell;

/// Fills the buffer from the image at the offset; false if it cannot.
type Reader = Box<dyn FnMut(u64, &mut [u8]) -> bool>;

struct Global(RefCell<Option<Reader>>);
// SAFETY: only the thread that runs the machine uses it.
unsafe impl Sync for Global {}

static READER: Global = Global(RefCell::new(None));

pub fn set_reader(reader: Reader) {
    *READER.0.borrow_mut() = Some(reader);
}

pub fn read(offset: u64, into: &mut [u8]) -> bool {
    READER
        .0
        .borrow_mut()
        .as_mut()
        .is_some_and(|reader| reader(offset, into))
}
