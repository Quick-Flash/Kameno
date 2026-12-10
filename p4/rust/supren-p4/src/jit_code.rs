/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Executable PSRAM for the GBA block translator. The arena is several
//! 1 MiB PSRAM allocations, each mapped a second time with execute
//! permission: generated code is written through the normal (data) mapping
//! and runs from the executable alias. Chunks need not be next to each
//! other, so a fragmented heap still yields several megabytes. Publishing
//! writes the data cache back and invalidates the instruction cache for the
//! range; each core issues `fence.i` once per publication generation before
//! it next runs generated code.

use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use supren_gba::jit::JitCtx;
use supren_gba::jit::code::CodeMemory;

const MMU_PAGE: usize = 0x1_0000;
pub const CHUNK: usize = 1 << 20;
const MALLOC_CAP_8BIT: u32 = 1 << 2;
const MALLOC_CAP_SPIRAM: u32 = 1 << 10;
const MALLOC_CAP_INTERNAL: u32 = 1 << 11;
const MMU_TARGET_PSRAM0: u32 = 1 << 1;
const MMU_MEM_CAP_EXEC: u32 = 1 << 0;
const MMU_MEM_CAP_READ: u32 = 1 << 1;
const ESP_MMU_MMAP_FLAG_PADDR_SHARED: i32 = 1 << 0;
const MSYNC_INVALIDATE: i32 = 1 << 0;
const MSYNC_DIR_C2M: i32 = 1 << 2;
const MSYNC_DIR_M2C: i32 = 1 << 3;
const MSYNC_TYPE_DATA: i32 = 1 << 4;
const MSYNC_TYPE_INST: i32 = 1 << 5;

unsafe extern "C" {
    fn heap_caps_aligned_alloc(alignment: usize, size: usize, caps: u32) -> *mut u8;
    fn heap_caps_free(ptr: *mut c_void);
    fn heap_caps_get_free_size(caps: u32) -> usize;
    fn esp_mmu_vaddr_to_paddr(vaddr: *mut c_void, paddr: *mut u32, target: *mut u32) -> i32;
    fn esp_mmu_map(paddr: u32, size: usize, target: u32, caps: u32, flags: i32, out: *mut *mut c_void) -> i32;
    fn esp_mmu_unmap(ptr: *mut c_void) -> i32;
    fn esp_cache_msync(addr: *mut c_void, size: usize, flags: i32) -> i32;
    fn esp_cache_get_line_size_by_addr(addr: *const c_void) -> usize;
}

struct Chunk {
    write: *mut u8,
    exec: *mut u8,
}

/// One PSRAM allocation and its executable alias.
fn map_chunk() -> Option<Chunk> {
    // SAFETY: plain allocation; checked for null below.
    let write = unsafe { heap_caps_aligned_alloc(MMU_PAGE, CHUNK, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT) };
    if write.is_null() {
        return None;
    }
    let (mut first, mut last, mut target, mut last_target) = (0u32, 0u32, 0u32, 0u32);
    // SAFETY: both addresses lie inside the allocation just made.
    let ok = unsafe {
        esp_mmu_vaddr_to_paddr(write.cast(), &mut first, &mut target) == 0
            && esp_mmu_vaddr_to_paddr(write.add(CHUNK - 1).cast(), &mut last, &mut last_target) == 0
    };
    // The executable alias maps one physical range, so the chunk must be
    // physically contiguous (the PSRAM heap is mapped linearly).
    let contiguous = ok
        && target == MMU_TARGET_PSRAM0
        && last_target == MMU_TARGET_PSRAM0
        && first as usize % MMU_PAGE == 0
        && last.wrapping_sub(first) as usize == CHUNK - 1;
    let mut exec: *mut c_void = core::ptr::null_mut();
    let mapped = contiguous
        // SAFETY: maps the allocation's own physical pages again.
        && unsafe {
            esp_mmu_map(first, CHUNK, MMU_TARGET_PSRAM0, MMU_MEM_CAP_EXEC | MMU_MEM_CAP_READ, ESP_MMU_MMAP_FLAG_PADDR_SHARED, &mut exec)
                == 0
        };
    if !mapped {
        // SAFETY: allocated above and not mapped elsewhere.
        unsafe { heap_caps_free(write.cast()) };
        return None;
    }
    Some(Chunk { write, exec: exec.cast() })
}

pub struct PsramCode {
    chunks: Vec<Chunk>,
    line: usize,
    generation: AtomicU32,
    seen: [AtomicU32; 2],
    /// The translator context in internal RAM (null if none was free).
    context: *mut JitCtx,
}

// SAFETY: the mappings are owned by this value; the emulator uses it from
// one task at a time and `prepare_execute` fences on whichever core runs.
unsafe impl Send for PsramCode {}

impl PsramCode {
    /// Up to `size` bytes in 1 MiB chunks, leaving at least `reserve` bytes
    /// of PSRAM free; `None` if not even one chunk can be mapped.
    pub fn new(size: usize, reserve: usize) -> Option<Self> {
        let mut chunks = Vec::new();
        while chunks.len() * CHUNK < size {
            // SAFETY: plain heap statistics call.
            if unsafe { heap_caps_get_free_size(MALLOC_CAP_SPIRAM) } < CHUNK + reserve {
                break;
            }
            match map_chunk() {
                Some(chunk) => chunks.push(chunk),
                None => break,
            }
        }
        let first = chunks.first()?;
        // SAFETY: `write` is a live PSRAM address.
        let line = unsafe { esp_cache_get_line_size_by_addr(first.write.cast()) }.max(4);
        Some(Self {
            chunks,
            line,
            generation: AtomicU32::new(0),
            seen: [AtomicU32::new(0), AtomicU32::new(0)],
            // SAFETY: plain allocation; null is handled by the caller.
            context: unsafe {
                heap_caps_aligned_alloc(8, core::mem::size_of::<JitCtx>(), MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT).cast()
            },
        })
    }

    /// The exec address range of each chunk, for attributing PC samples.
    pub fn exec_ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.chunks.iter().map(|chunk| (chunk.exec as u32, chunk.exec as u32 + CHUNK as u32))
    }
}

impl CodeMemory for PsramCode {
    fn capacity(&self) -> usize {
        self.chunks.len() * CHUNK
    }

    fn exec_address(&self, offset: usize) -> u32 {
        self.chunks.get(offset / CHUNK).map_or(0, |chunk| chunk.exec as u32 + (offset % CHUNK) as u32)
    }

    fn offset_of(&self, exec: u32) -> Option<usize> {
        self.chunks.iter().enumerate().find_map(|(index, chunk)| {
            let offset = exec.wrapping_sub(chunk.exec as u32) as usize;
            (offset < CHUNK).then_some(index * CHUNK + offset)
        })
    }

    fn contiguous(&self) -> usize {
        CHUNK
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
        unsafe { core::ptr::copy_nonoverlapping(words.as_ptr().cast::<u8>(), chunk.write.add(within), bytes) };
    }

    fn read(&self, offset: usize) -> u32 {
        match self.chunks.get(offset / CHUNK) {
            // SAFETY: an aligned word inside one chunk's data mapping.
            Some(chunk) if offset % 4 == 0 => unsafe { chunk.write.add(offset % CHUNK).cast::<u32>().read_volatile() },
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
            let start = within & !(self.line - 1);
            let finish = (within + stop).next_multiple_of(self.line).min(CHUNK);
            // SAFETY: line-aligned ranges inside both mappings of one chunk.
            unsafe {
                esp_cache_msync(chunk.write.add(start).cast(), finish - start, MSYNC_DIR_C2M | MSYNC_TYPE_DATA | MSYNC_INVALIDATE);
                esp_cache_msync(chunk.exec.add(start).cast(), finish - start, MSYNC_DIR_M2C | MSYNC_TYPE_INST);
            }
            offset += stop;
        }
        self.generation.fetch_add(1, Ordering::Release);
    }

    fn prepare_execute(&mut self) {
        let core = usize::from(platform_idf::core_id() & 1);
        let generation = self.generation.load(Ordering::Acquire);
        if self.seen[core].load(Ordering::Relaxed) != generation {
            // fence.i only orders this hart's instruction fetches.
            // SAFETY: an instruction barrier with no other effect.
            unsafe { core::arch::asm!("fence.i") };
            self.seen[core].store(generation, Ordering::Relaxed);
        }
    }

    fn host_ptr(&mut self) -> *mut u8 {
        self.chunks.first().map_or(core::ptr::null_mut(), |chunk| chunk.write)
    }

    fn context_storage(&mut self) -> Option<core::ptr::NonNull<JitCtx>> {
        core::ptr::NonNull::new(self.context)
    }
}

impl Drop for PsramCode {
    fn drop(&mut self) {
        // SAFETY: the emulator that ran this code has stopped.
        unsafe {
            for chunk in &self.chunks {
                esp_mmu_unmap(chunk.exec.cast());
                heap_caps_free(chunk.write.cast());
            }
            if !self.context.is_null() {
                heap_caps_free(self.context.cast());
            }
        }
    }
}
