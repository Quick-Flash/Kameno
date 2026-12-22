/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Executable code memory. Generated code is written through one view and
//! executed through another (on the ESP32-P4: a data and an executable MMU
//! alias of the same PSRAM pages).

use alloc::vec;
use alloc::vec::Vec;

pub trait CodeMemory {
    /// Usable bytes.
    fn capacity(&self) -> usize;
    /// Address the code at byte `offset` runs at.
    fn exec_address(&self, offset: usize) -> u32;
    /// The offset of an exec address handed out by `exec_address`.
    fn offset_of(&self, exec: u32) -> Option<usize>;
    /// Exec addresses are contiguous within aligned runs of this many bytes
    /// (the arena may be several separately mapped chunks); a block never
    /// crosses a run.
    fn contiguous(&self) -> usize {
        self.capacity()
    }
    /// Copy `words` to byte `offset` (4-byte aligned).
    fn write(&mut self, offset: usize, words: &[u32]);
    /// The word at byte `offset` (as last written).
    fn read(&self, offset: usize) -> u32;
    /// Make `[offset, offset + len)` visible to instruction fetch on every
    /// core before it next executes.
    fn publish(&mut self, offset: usize, len: usize);
    /// Called on the executing core before entering generated code.
    fn prepare_execute(&mut self) {}
    /// Host pointer to the code (for the host emulator).
    fn host_ptr(&mut self) -> *mut u8;
    /// Storage for the translator context in the fastest data memory, if
    /// the host has some (it lives as long as this code memory). Generated
    /// code reads and writes it constantly (flags, cycle state).
    fn context_storage(&mut self) -> Option<core::ptr::NonNull<super::JitCtx>> {
        None
    }
}

/// The translator context: in host-provided fast memory or on the heap.
pub struct Context {
    ptr: core::ptr::NonNull<super::JitCtx>,
    _owned: Option<alloc::boxed::Box<super::JitCtx>>,
}

impl Context {
    pub fn new(code: &mut dyn CodeMemory) -> Self {
        match code.context_storage() {
            Some(ptr) => {
                // SAFETY: the code memory hands out exclusive, aligned storage.
                unsafe { ptr.as_ptr().write(super::JitCtx::new()) };
                Self { ptr, _owned: None }
            }
            None => {
                let mut owned = alloc::boxed::Box::new(super::JitCtx::new());
                let ptr = core::ptr::NonNull::from(&mut *owned);
                Self { ptr, _owned: Some(owned) }
            }
        }
    }
}

impl core::ops::Deref for Context {
    type Target = super::JitCtx;
    fn deref(&self) -> &super::JitCtx {
        // SAFETY: `ptr` is valid for the context's lifetime (see `new`).
        unsafe { self.ptr.as_ref() }
    }
}

impl core::ops::DerefMut for Context {
    fn deref_mut(&mut self) -> &mut super::JitCtx {
        // SAFETY: as in `deref`; `&mut self` makes the access exclusive.
        unsafe { self.ptr.as_mut() }
    }
}

/// Heap code memory for hosts that run generated code in the emulator.
pub struct HeapCode {
    words: Vec<u32>,
    base: u32,
    run: usize,
}

impl HeapCode {
    pub fn new(bytes: usize, base: u32) -> Self {
        Self { words: vec![0; bytes / 4], base, run: bytes }
    }

    /// Code at the address it really has, for a 32-bit host whose emulator
    /// maps all of memory.
    pub fn at_host_address(bytes: usize) -> Self {
        let mut code = Self::new(bytes, 0);
        code.base = code.words.as_ptr() as usize as u32;
        code
    }

    /// Like a chunked device arena: blocks are kept within `run`-byte runs.
    pub fn with_runs(bytes: usize, base: u32, run: usize) -> Self {
        Self { words: vec![0; bytes / 4], base, run }
    }
}

impl CodeMemory for HeapCode {
    fn capacity(&self) -> usize {
        self.words.len() * 4
    }

    fn exec_address(&self, offset: usize) -> u32 {
        self.base.wrapping_add(offset as u32)
    }

    fn offset_of(&self, exec: u32) -> Option<usize> {
        let offset = exec.wrapping_sub(self.base) as usize;
        (offset < self.capacity()).then_some(offset)
    }

    fn contiguous(&self) -> usize {
        self.run
    }

    fn write(&mut self, offset: usize, words: &[u32]) {
        let start = offset / 4;
        self.words[start..start + words.len()].copy_from_slice(words);
    }

    fn read(&self, offset: usize) -> u32 {
        self.words.get(offset / 4).copied().unwrap_or(0)
    }

    fn publish(&mut self, _offset: usize, _len: usize) {}

    fn host_ptr(&mut self) -> *mut u8 {
        self.words.as_mut_ptr().cast()
    }
}
