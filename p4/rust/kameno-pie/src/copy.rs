// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `memcpy`, `memmove` and `memset` a word at a time. The chip's ROM has byte
//! loops, 4 to 10 times slower.
//!
//! Every access is volatile, or the compiler would turn these loops into
//! calls to the very functions they are.

const WORD: usize = 4;
/// Words copied at a time.
const RUN: usize = 8;

/// # Safety
///
/// As `memmove`, and `to` must not lie inside `from..from + len` past `from`
/// itself.
#[inline(always)]
unsafe fn forward(mut to: *mut u8, mut from: *const u8, mut len: usize) {
    // SAFETY: every byte written is one of the `len`. So is every byte read,
    // or it shares a word with one. A word is written only after all of
    // `from` that it covers was read.
    unsafe {
        if len >= 4 * WORD {
            while !to.addr().is_multiple_of(WORD) {
                to.write_volatile(from.read_volatile());
                (to, from, len) = (to.add(1), from.add(1), len - 1);
            }
            let (mut out, off) = (to.cast::<u32>(), from.addr() % WORD);
            let mut words = from.sub(off).cast::<u32>();
            let count = len / WORD;
            if off == 0 {
                for _ in 0..count / RUN {
                    let run: [u32; RUN] = [
                        words.read_volatile(),
                        words.add(1).read_volatile(),
                        words.add(2).read_volatile(),
                        words.add(3).read_volatile(),
                        words.add(4).read_volatile(),
                        words.add(5).read_volatile(),
                        words.add(6).read_volatile(),
                        words.add(7).read_volatile(),
                    ];
                    out.write_volatile(run[0]);
                    out.add(1).write_volatile(run[1]);
                    out.add(2).write_volatile(run[2]);
                    out.add(3).write_volatile(run[3]);
                    out.add(4).write_volatile(run[4]);
                    out.add(5).write_volatile(run[5]);
                    out.add(6).write_volatile(run[6]);
                    out.add(7).write_volatile(run[7]);
                    (out, words) = (out.add(RUN), words.add(RUN));
                }
                for _ in 0..count % RUN {
                    out.write_volatile(words.read_volatile());
                    (out, words) = (out.add(1), words.add(1));
                }
            } else {
                // Each word from the two it lies across.
                let (down, up) = (off as u32 * 8, 32 - off as u32 * 8);
                let mut low = words.read_volatile();
                for _ in 0..count {
                    words = words.add(1);
                    let high = words.read_volatile();
                    out.write_volatile(low >> down | high << up);
                    out = out.add(1);
                    low = high;
                }
            }
            (to, from, len) = (to.add(count * WORD), from.add(count * WORD), len % WORD);
        }
        for at in 0..len {
            to.add(at).write_volatile(from.add(at).read_volatile());
        }
    }
}

/// # Safety
///
/// As C's `memcpy`.
#[inline(always)]
pub unsafe fn copy(to: *mut u8, from: *const u8, len: usize) {
    // SAFETY: the ranges do not overlap.
    unsafe { forward(to, from, len) }
}

/// # Safety
///
/// As C's `memmove`.
#[inline(always)]
pub unsafe fn copy_overlapping(to: *mut u8, from: *const u8, mut len: usize) {
    if to.addr().wrapping_sub(from.addr()) >= len {
        // SAFETY: `to` is before `from`, or past its end.
        return unsafe { forward(to, from, len) };
    }
    // SAFETY: from the last byte to the first, so nothing is overwritten
    // before it is read; whole words only where both are aligned.
    unsafe {
        let aligned = to.addr() % WORD == from.addr() % WORD;
        while len > 0 && !(aligned && to.add(len).addr().is_multiple_of(WORD)) {
            len -= 1;
            to.add(len).write_volatile(from.add(len).read_volatile());
        }
        while len >= WORD {
            len -= WORD;
            to.add(len).cast::<u32>().write_volatile(from.add(len).cast::<u32>().read_volatile());
        }
        while len > 0 {
            len -= 1;
            to.add(len).write_volatile(from.add(len).read_volatile());
        }
    }
}

/// # Safety
///
/// As C's `memset`.
#[inline(always)]
pub unsafe fn set(mut to: *mut u8, value: u8, mut len: usize) {
    // SAFETY: every byte written is one of the `len`.
    unsafe {
        if len >= 4 * WORD {
            while !to.addr().is_multiple_of(WORD) {
                to.write_volatile(value);
                (to, len) = (to.add(1), len - 1);
            }
            let (word, mut out) = (u32::from(value) * 0x0101_0101, to.cast::<u32>());
            for _ in 0..len / WORD / RUN {
                out.write_volatile(word);
                out.add(1).write_volatile(word);
                out.add(2).write_volatile(word);
                out.add(3).write_volatile(word);
                out.add(4).write_volatile(word);
                out.add(5).write_volatile(word);
                out.add(6).write_volatile(word);
                out.add(7).write_volatile(word);
                out = out.add(RUN);
            }
            for _ in 0..len / WORD % RUN {
                out.write_volatile(word);
                out = out.add(1);
            }
            (to, len) = (out.cast(), len % WORD);
        }
        for at in 0..len {
            to.add(at).write_volatile(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All alignments and overlaps, every length up to 100.
    #[test]
    fn as_the_standard_library() {
        #[repr(align(4))]
        struct Bytes([u8; 256]);
        let fresh = || Bytes(core::array::from_fn(|i| i as u8 ^ 0x5a));
        for len in 0..100 {
            for to in 40..120usize {
                for from in 72..80usize {
                    let (mut ours, mut std) = (fresh(), fresh());
                    std.0.copy_within(from..from + len, to);
                    let base = ours.0.as_mut_ptr();
                    // SAFETY: both ranges are inside the array.
                    unsafe { copy_overlapping(base.add(to), base.add(from), len) };
                    assert_eq!(ours.0, std.0, "move {from} to {to}, {len}");
                    let source = fresh();
                    ours = fresh();
                    // SAFETY: as above, from another array.
                    unsafe { copy(ours.0.as_mut_ptr().add(to), source.0.as_ptr().add(from), len) };
                    assert_eq!(ours.0, std.0, "copy {from} to {to}, {len}");
                }
                let (mut ours, mut std) = (fresh(), fresh());
                std.0[to..to + len].fill(0xc3);
                // SAFETY: inside the array.
                unsafe { set(ours.0.as_mut_ptr().add(to), 0xc3, len) };
                assert_eq!(ours.0, std.0, "set {to}, {len}");
            }
        }
    }
}
