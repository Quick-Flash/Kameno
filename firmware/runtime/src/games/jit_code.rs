/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Executable PSRAM for the GBA block translator: 1 MiB chunks from the
//! (PSRAM) heap, run from where they are written. Chunks need not be next to
//! each other, so a fragmented heap still yields several megabytes.
//! Publishing syncs the caches for the range (`platform::code::publish`);
//! each core issues `fence.i` once per publication generation before it next
//! runs generated code.

use alloc::alloc::{Layout, alloc, dealloc};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use kameno_gba::jit::JitCtx;
use kameno_gba::jit::code::CodeMemory;

pub const CHUNK: usize = 1 << 20;
/// Code is replaced this much at a time when the arena is full: with a whole
/// chunk, a game that leaves room for only one lost all its code at once.
const RUN: usize = 256 << 10;
const CHUNK_ALIGN: usize = 128;

/// The translator's context, in internal RAM (generated code reaches it on
/// every block exit).
static mut CONTEXT: core::mem::MaybeUninit<JitCtx> = core::mem::MaybeUninit::uninit();

struct Chunk {
    ptr: *mut u8,
}

fn chunk_layout() -> Layout {
    // SAFETY: non-zero size, power-of-two alignment.
    unsafe { Layout::from_size_align_unchecked(CHUNK, CHUNK_ALIGN) }
}

pub struct PsramCode {
    chunks: Vec<Chunk>,
    generation: AtomicU32,
    seen: [AtomicU32; 2],
    /// First word of each block written, by arena offset (`jit-check`).
    #[cfg(feature = "jit-check")]
    firsts: alloc::collections::BTreeMap<usize, u32>,
    #[cfg(feature = "jit-check")]
    runs: u32,
}

// SAFETY: the chunks are owned by this value; the emulator uses it from
// one task at a time and `prepare_execute` fences on whichever core runs.
unsafe impl Send for PsramCode {}

impl PsramCode {
    /// Up to `size` bytes in 1 MiB chunks, leaving at least `reserve` bytes
    /// of PSRAM free; `None` if not even one chunk can be mapped.
    pub fn new(size: usize, reserve: usize) -> Option<Self> {
        let mut chunks = Vec::new();
        while chunks.len() * CHUNK < size && (platform::heap_stats().psram_free as usize) >= CHUNK + reserve {
            // SAFETY: non-zero layout; null is checked.
            let ptr = unsafe { alloc(chunk_layout()) };
            if ptr.is_null() {
                break;
            }
            chunks.push(Chunk { ptr });
        }
        #[cfg(feature = "jit-check")]
        for chunk in &chunks {
            log::info!("jit-check: chunk {:p}..{:p}", chunk.ptr, chunk.ptr.wrapping_add(CHUNK));
        }
        (!chunks.is_empty()).then(|| Self {
            chunks,
            generation: AtomicU32::new(0),
            seen: [AtomicU32::new(0), AtomicU32::new(0)],
            #[cfg(feature = "jit-check")]
            firsts: alloc::collections::BTreeMap::new(),
            #[cfg(feature = "jit-check")]
            runs: 0,
        })
    }

    /// The exec address range of each chunk, for attributing PC samples.
    pub fn exec_ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.chunks.iter().map(|chunk| (chunk.ptr as u32, chunk.ptr as u32 + CHUNK as u32))
    }
}

impl CodeMemory for PsramCode {
    fn capacity(&self) -> usize {
        self.chunks.len() * CHUNK
    }

    fn exec_address(&self, offset: usize) -> u32 {
        self.chunks.get(offset / CHUNK).map_or(0, |chunk| chunk.ptr as u32 + (offset % CHUNK) as u32)
    }

    fn offset_of(&self, exec: u32) -> Option<usize> {
        self.chunks.iter().enumerate().find_map(|(index, chunk)| {
            let offset = exec.wrapping_sub(chunk.ptr as u32) as usize;
            (offset < CHUNK).then_some(index * CHUNK + offset)
        })
    }

    fn contiguous(&self) -> usize {
        RUN
    }

    fn write(&mut self, offset: usize, words: &[u32]) {
        let bytes = words.len() * 4;
        let Some(chunk) = self.chunks.get(offset / CHUNK) else { return };
        let within = offset % CHUNK;
        if offset % 4 != 0 || within + bytes > CHUNK {
            return;
        }
        // SAFETY: bounds checked within one chunk; nothing runs from the
        // range being written (blocks are immutable once published, and
        // link sites are only patched between runs).
        unsafe { core::ptr::copy_nonoverlapping(words.as_ptr().cast::<u8>(), chunk.ptr.add(within), bytes) };
        #[cfg(feature = "jit-check")]
        {
            // A new block (or routine) starts here and drops the blocks it
            // replaces; a one-word write patches a link inside a block.
            if words.len() > 1 {
                self.firsts.retain(|&o, _| o < offset || o >= offset + bytes);
                self.firsts.insert(offset, words.first().copied().unwrap_or(0));
            } else if let Some(first) = self.firsts.get_mut(&offset) {
                *first = words.first().copied().unwrap_or(0);
            }
        }
    }

    fn read(&self, offset: usize) -> u32 {
        match self.chunks.get(offset / CHUNK) {
            // SAFETY: an aligned word inside one chunk's data mapping.
            Some(chunk) if offset % 4 == 0 => unsafe { chunk.ptr.add(offset % CHUNK).cast::<u32>().read_volatile() },
            _ => 0,
        }
    }

    fn publish(&mut self, offset: usize, len: usize) {
        let mut offset = offset;
        let end = offset + len;
        // Routines published at startup may span chunk boundaries.
        while offset < end {
            let Some(chunk) = self.chunks.get(offset / CHUNK) else { break };
            let within = offset % CHUNK;
            let stop = (end - offset).min(CHUNK - within);
            // SAFETY: `within + stop <= CHUNK`.
            platform::code::publish(unsafe { chunk.ptr.add(within) }, stop);
            offset += stop;
        }
        self.generation.fetch_add(1, Ordering::Release);
    }

    fn prepare_execute(&mut self) {
        #[cfg(feature = "jit-check")]
        {
            self.runs = self.runs.wrapping_add(1);
            if self.runs % 256 == 0 {
                for (&offset, &expected) in &self.firsts {
                    let found = self.read(offset);
                    if found != expected {
                        log::error!(
                            "jit-check: arena offset {:#x} (exec {:#x}) holds {:#010x}, wrote {:#010x}; run {}",
                            offset, self.exec_address(offset), found, expected, self.runs
                        );
                        panic!("jit-check: arena overwritten");
                    }
                }
            }
        }
        let core = usize::from(platform::core_id() & 1);
        let generation = self.generation.load(Ordering::Acquire);
        if self.seen[core].load(Ordering::Relaxed) != generation {
            // fence.i only orders this hart's instruction fetches.
            // SAFETY: an instruction barrier with no other effect.
            unsafe { core::arch::asm!("fence.i") };
            self.seen[core].store(generation, Ordering::Relaxed);
        }
    }

    fn host_ptr(&mut self) -> *mut u8 {
        self.chunks.first().map_or(core::ptr::null_mut(), |chunk| chunk.ptr)
    }

    fn context_storage(&mut self) -> Option<core::ptr::NonNull<JitCtx>> {
        // One emulator runs at a time, so one context serves every arena.
        core::ptr::NonNull::new(core::ptr::addr_of_mut!(CONTEXT).cast())
    }
}

impl Drop for PsramCode {
    fn drop(&mut self) {
        for chunk in &self.chunks {
            // SAFETY: allocated in `new` with the same layout; the emulator
            // that ran this code has stopped.
            unsafe { dealloc(chunk.ptr, chunk_layout()) };
        }
    }
}
