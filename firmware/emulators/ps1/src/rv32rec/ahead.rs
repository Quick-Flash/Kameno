// SPDX-License-Identifier: GPL-3.0-or-later

//! Translation ahead of need. When a game changes screens, it runs hundreds of new blocks in one
//! frame, and translating them then holds it for 0.1 s. But their code is in RAM well before, and
//! the frames that load it are short. So the blocks that a game used are remembered, and translated
//! in the time such frames leave, once their code is in RAM again.

use alloc::alloc::{Layout, alloc_zeroed};
use alloc::boxed::Box;

use crate::regs::psxRegs;
use crate::rv32_gen::{sp_given, sp_hints};

use super::cache::{compile, room_ahead};
use super::{
    CODE_SIZE, RAM_WORDS, REC, REC_DEPTH, REC_T1_FLUSH_FAILS, REC_T1_OFF, find_block, kameno_cycles,
    ram_word,
};

/// Blocks remembered: a game uses 2000 to 5000.
const KNOWN: usize = 8192;
/// Left for blocks that are not remembered.
const SPARE: usize = 768 * 1024;
/// Twice as many, so that a search ends soon.
const SLOTS: usize = 2 * KNOWN;

#[derive(Clone, Copy)]
#[repr(C)]
struct Block {
    /// 0: none.
    pc: u32,
    /// Of its instructions, with their number less 1 in the low 7 bits.
    hash: u32,
    /// Where the translator guessed that its loads and stores go, from the registers it ran with.
    /// A wrong guess makes them slow: with the registers of another time Tekken 3 ran at 11 fps.
    hints: [u32; 4],
}

const NONE: Block = Block { pc: 0, hash: 0, hints: [0; 4] };

#[repr(C)]
struct Known {
    /// In the order in which they first ran.
    blocks: [Block; KNOWN],
    /// Where each is, plus 1, by its hash.
    index: [u16; SLOTS],
}

/// Only while there is a console: a cartridge of 32 MB needs all memory. Without it nothing is
/// remembered.
static mut LIST: Option<Box<Known>> = None;
static mut COUNT: usize = 0;
/// The next one to look at.
static mut AT: usize = 0;
/// Calls of `translate_ahead`, one for each frame.
static mut FRAMES: u32 = 0;
/// A block was added.
static mut LEARNED: bool = false;

unsafe fn known() -> Option<&'static mut Known> {
    // SAFETY: only the emulator's task uses it, one function at a time.
    unsafe { (*(&raw mut LIST)).as_deref_mut() }
}

/// Takes the memory for the list, for a new console.
pub(crate) fn allocate() {
    // SAFETY: the layout has a size, and zero bytes are a `Known`.
    unsafe {
        let list = alloc_zeroed(Layout::new::<Known>()).cast::<Known>();
        LIST = (!list.is_null()).then(|| Box::from_raw(list));
        COUNT = 0;
    }
}

pub(crate) fn release() {
    // SAFETY: the console is gone.
    unsafe {
        LIST = None;
        COUNT = 0;
    }
}

/// The remembered blocks, to be kept for the next time. Of another game or damaged, they only take
/// time: a block is translated from what is in RAM.
pub(crate) fn list() -> &'static mut [u8] {
    // SAFETY: plain integers without padding; the console does not run while its host has this.
    unsafe {
        known().map_or(&mut [], |known| {
            core::slice::from_raw_parts_mut(known.blocks.as_mut_ptr().cast(), size_of::<[Block; KNOWN]>())
        })
    }
}

/// Whether blocks were added since the last call.
pub(crate) fn take_learned() -> bool {
    // SAFETY: as above.
    unsafe { core::mem::take(&mut *(&raw mut LEARNED)) }
}

unsafe fn hash(word: u32, words: u32) -> u32 {
    // SAFETY: the console has its RAM.
    let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
    let mut hash = 0x811c_9dc5u32;
    for i in 0..words {
        // SAFETY: the caller's words are in RAM.
        hash = (hash ^ unsafe { *ram.add((word + i) as usize) })
            .wrapping_mul(0x0100_0193)
            .rotate_left(5);
    }
    hash << 7 | (words - 1)
}

impl Known {
    /// Where the index has the block, or where it would.
    fn slot(&self, pc: u32, hash: u32) -> usize {
        let mut slot = ((pc ^ hash).wrapping_mul(0x9e37_79b9) >> 18) as usize % SLOTS;
        // Half of the slots are free.
        loop {
            let at = self.index[slot] as usize;
            if at == 0 || self.blocks[at - 1].pc == pc && self.blocks[at - 1].hash == hash {
                return slot;
            }
            slot = (slot + 1) % SLOTS;
        }
    }
}

/// The host filled the list, or there is none.
pub(crate) fn listed(filled: bool) {
    // SAFETY: as in `list`.
    unsafe {
        let Some(known) = known() else { return };
        if !filled {
            known.blocks.fill(NONE);
        }
        known.index.fill(0);
        COUNT = known.blocks.iter().position(|block| block.pc == 0).unwrap_or(KNOWN);
        for i in 0..COUNT {
            let slot = known.slot(known.blocks[i].pc, known.blocks[i].hash);
            known.index[slot] = i as u16 + 1;
        }
        AT = 0;
        LEARNED = false;
    }
}

/// Remembers a block that was translated.
pub(super) unsafe fn remember(pc: u32, word: u32, words: u32) {
    if words == 0 || words > 128 || (word + words) as usize > RAM_WORDS {
        return;
    }
    // SAFETY: only the emulator's task translates.
    unsafe {
        let Some(known) = known() else { return };
        let block = Block { pc, hash: hash(word, words), hints: sp_hints };
        let mut slot = known.slot(pc, block.hash);
        let at = known.index[slot] as usize;
        if at != 0 {
            // A menu and the game itself may use it on other memory: the last one counts.
            let hints = &mut known.blocks[at - 1].hints;
            LEARNED |= *hints != block.hints;
            *hints = block.hints;
            return;
        }
        if COUNT == KNOWN {
            known.blocks.fill(NONE);
            known.index.fill(0);
            COUNT = 0;
            AT = 0;
            slot = known.slot(pc, block.hash);
        }
        known.blocks[COUNT] = block;
        COUNT += 1;
        known.index[slot] = COUNT as u16;
        LEARNED = true;
    }
}

/// Translates remembered blocks that are in RAM, for `idle` cycles or until each was looked at. Without
/// idle time it looks at a few, and takes up to `least` for those: some games have none left while
/// they load.
pub(crate) unsafe fn translate_ahead(idle: u32, least: u32) {
    const FEW: usize = 256;
    // SAFETY: as above, and the console does not run.
    unsafe {
        let start = kameno_cycles();
        let rec = &*(&raw const REC);
        if REC_DEPTH != 0 || rec.enabled == 0 {
            return;
        }
        // Blocks whose addresses are not as expected are translated again, and with too many of them
        // none gets fast loads and stores. With all translated ahead, only time tells how many that is:
        // Tony Hawk's Pro Skater 2 went from 60 to 9 fps.
        FRAMES = FRAMES.wrapping_add(1);
        if FRAMES.is_multiple_of(60) && REC_T1_OFF == 0 {
            REC_T1_FLUSH_FAILS = 0;
        }
        let Some(known) = known() else { return };
        let mut translated = false;
        for i in 0..COUNT {
            if i % 16 == 0 || translated {
                let passed = kameno_cycles().wrapping_sub(start);
                if passed >= idle && (i >= FEW || passed >= least) {
                    return;
                }
            }
            if rec.failed != 0 || rec.used as usize > CODE_SIZE - SPARE {
                return;
            }
            translated = false;
            let Block { pc, hash: remembered, hints } = known.blocks[AT];
            AT = (AT + 1) % COUNT;
            let Some(word) = ram_word(pc) else { continue };
            let words = remembered % 128 + 1;
            if pc == 0
                || pc % 4 != 0
                || (word + words) as usize > RAM_WORDS
                || !find_block(pc).is_null()
                || hash(word, words) != remembered
            {
                continue;
            }
            if !room_ahead() {
                return;
            }
            sp_given = true;
            sp_hints = hints;
            compile(pc, word);
            sp_given = false;
            translated = true;
        }
    }
}
