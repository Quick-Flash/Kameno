/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What the chip unpacks: the bits of tiles, each guessed from those around it.
//!
//! A bit's context is made of bits before it in the same plane. Each context has a guess, and a state that says
//! how sure it is. Codes say how many times in a row the guesses of all contexts with states of the same
//! size are right, and whether the one after that is wrong.

/// How many bits a code has after its first one, how the state goes on after a run without a wrong guess, and
/// after a wrong guess.
const STATES: [[u8; 3]; 33] = [
    [0, 25, 25], [0, 2, 1], [0, 3, 1], [0, 4, 2], [0, 5, 3], [1, 6, 4], [1, 7, 5], [1, 8, 6], [1, 9, 7],
    [2, 10, 8], [2, 11, 9], [2, 12, 10], [2, 13, 11], [3, 14, 12], [3, 15, 13], [3, 16, 14], [3, 17, 15],
    [4, 18, 16], [4, 19, 17], [5, 20, 18], [5, 21, 19], [6, 22, 20], [6, 23, 21], [7, 24, 22], [7, 24, 23],
    [0, 26, 1], [1, 27, 2], [2, 28, 4], [3, 29, 8], [4, 30, 12], [5, 31, 16], [6, 32, 18], [7, 24, 22],
];

/// The same for each state twice, with 0 and 1 as the guess in the lowest bit. The size is in the second byte, and the
/// two next ones are above it.
static NEXT: [u32; 66] = {
    let mut next = [0; 66];
    let mut at = 0;
    while at < 66 {
        let [size, right, wrong] = STATES[at / 2];
        let guess = at as u32 & 1;
        // Only the first two states change their guess.
        let other = if at < 4 { guess ^ 1 } else { guess };
        next[at] = guess | (size as u32) << 8 | (right as u32 * 2 + guess) << 16 | (wrong as u32 * 2 + other) << 24;
        at += 1;
    }
    next
};

/// Seven bits the other way around.
static REVERSED: [u8; 128] = {
    let mut reversed = [0; 128];
    let mut at = 0;
    while at < 128 {
        reversed[at] = (at as u8).reverse_bits() >> 1;
        at += 1;
    }
    reversed
};

/// The run ends without a wrong guess.
const RIGHT: u8 = 0x80;

/// A run of guesses that is unpacked, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Unpacker {
    /// The next byte in the ROM, and what was read before it: the next bit is the highest.
    at: usize,
    bits: u32,
    has: u32,
    /// How many planes tiles have. 0 is that a byte has all bits of a pixel.
    planes: u8,
    /// Which bits before one make its context.
    masks: [u32; 2],
    /// Of [`NEXT`], for each context. Every second plane has the second half.
    states: [u32; 32],
    /// What is left of the runs of each size.
    runs: [u8; 8],
    before: [u32; 8],
    plane: usize,
    row: u8,
    /// The second byte of a row, if only the first was asked for.
    second: Option<u8>,
}

impl Default for Unpacker {
    fn default() -> Self {
        Self {
            at: 0,
            bits: 0,
            has: 0,
            planes: 0,
            masks: [0; 2],
            states: [NEXT[0]; 32],
            runs: [0; 8],
            before: [0; 8],
            plane: 0,
            row: 0,
            second: None,
        }
    }
}

impl Unpacker {
    pub(super) fn new(rom: &[u8], at: usize) -> Self {
        let head = rom.get(at).copied().unwrap_or(0);
        let masks = [[0x1C0, 1], [0x180, 1], [0x0C0, 1], [0x180, 3]][usize::from(head >> 4 & 3)];
        Self {
            at: at + 1,
            bits: u32::from(head) << 28,
            has: 4,
            planes: [2, 8, 4, 0][usize::from(head >> 6)],
            masks,
            ..Self::default()
        }
    }

    pub(super) fn take(&mut self, rom: &[u8], out: &mut [u8]) {
        let masks = self.masks;
        if self.planes == 0 {
            for out in out {
                *out = (0..8).fold(0, |byte, plane| {
                    let after = self.bit(rom, masks, self.before[plane], (plane & 1) << 4);
                    self.before[plane] = after;
                    byte | (after as u8 & 1) << plane
                });
            }
            return;
        }
        let mut out = out.iter_mut();
        if let Some(second) = self.second.take_if(|_| out.len() != 0)
            && let Some(out) = out.next()
        {
            *out = second;
        }
        while let Some(first) = out.next() {
            let planes = [self.plane & 7, (self.plane + 1) & 7];
            let [mut even, mut odd] = planes.map(|plane| self.before[plane]);
            if !self.skip_empty(masks, even, odd) {
                for _ in 0..8 {
                    even = self.bit(rom, masks, even, 0);
                    odd = self.bit(rom, masks, odd, 16);
                }
            } else {
                (even, odd) = (even << 8, odd << 8);
            }
            (self.before[planes[0]], self.before[planes[1]]) = (even, odd);
            *first = even as u8;
            let second = odd as u8;
            match out.next() {
                Some(out) => *out = second,
                None => self.second = Some(second),
            }
            self.row += 1;
            if self.row == 8 {
                self.row = 0;
                self.plane = (self.plane + 2) & usize::from(self.planes - 1);
            }
        }
    }

    /// Takes a row that is empty, below empty ones, from its runs at once, if they are long enough.
    #[inline(always)]
    fn skip_empty(&mut self, [high, low]: [u32; 2], even: u32, odd: u32) -> bool {
        let states = [self.states[0], self.states[16]];
        // The bits that a context can have, also when they move up.
        if (even | odd) & (high | low | 0xFF) != 0 || (states[0] | states[1]) & 1 != 0 {
            return false;
        }
        let [first, second] = states.map(|state| (state >> 8 & 7) as usize);
        let left = |run: u8| run & !RIGHT;
        if first == second {
            if left(self.runs[first]) <= 16 {
                return false;
            }
            self.runs[first] -= 16;
        } else {
            if left(self.runs[first]) <= 8 || left(self.runs[second]) <= 8 {
                return false;
            }
            self.runs[first] -= 8;
            self.runs[second] -= 8;
        }
        true
    }

    /// The bits of a plane with one more. `half` is where its contexts are.
    #[inline(always)]
    fn bit(&mut self, rom: &[u8], [high, low]: [u32; 2], before: u32, half: usize) -> u32 {
        let context = (half | ((before & high) >> 5 | before & low) as usize) & 31;
        let state = self.states[context];
        let run = &mut self.runs[(state >> 8 & 7) as usize];
        // Mostly it is within a run.
        if *run & !RIGHT > 1 {
            *run -= 1;
            return before << 1 | state & 1;
        }
        before << 1 | self.end_run(rom, context)
    }

    /// The last bit of a run, or the first one of the next.
    #[inline(never)]
    fn end_run(&mut self, rom: &[u8], context: usize) -> u32 {
        let state = self.states[context & 31];
        let size = state >> 8 & 7;
        let mut run = self.runs[size as usize];
        if run & !RIGHT == 0 {
            run = self.code(rom, size);
        } else {
            run -= 1;
        }
        self.runs[size as usize] = run;
        if run & !RIGHT != 0 {
            return state & 1;
        }
        let is_wrong = run == 0;
        let next = if is_wrong { state >> 24 } else { state >> 16 & 0xFF };
        self.states[context & 31] = NEXT.get(next as usize).copied().unwrap_or(0);
        state & 1 ^ u32::from(is_wrong)
    }

    /// The next run: how many guesses come after the first, the last of which is wrong if there is no [`RIGHT`].
    #[inline(always)]
    fn code(&mut self, rom: &[u8], size: u32) -> u8 {
        while self.has <= 24 {
            self.bits |= u32::from(rom.get(self.at).copied().unwrap_or(0)) << (24 - self.has);
            self.at += 1;
            self.has += 8;
        }
        let is_whole = self.bits >> 31 == 0;
        let used = if is_whole { 1 } else { 1 + size };
        // The bits after the first one, of which the first is the lowest here.
        let count = u32::from(REVERSED[(self.bits >> 24 & 0x7F) as usize]) & ((1 << size) - 1);
        self.bits <<= used;
        self.has -= used;
        let most = (1 << size) - 1;
        if is_whole { RIGHT + most as u8 } else { (most - count) as u8 }
    }
}

#[cfg(test)]
mod tests {
    use alloc::{vec, vec::Vec};

    use super::{RIGHT, Unpacker};

    /// The first of each size in the list that fullsnes has for a code's bits.
    #[test]
    fn runs_are_as_in_the_list() {
        // All seven bits, and the list's entry.
        let list = [(0x00, 128), (0x01, 64), (0x02, 96), (0x04, 112), (0x0F, 8), (0x10, 124), (0x40, 127), (0x7F, 1), (0x5B, 19)];
        for (bits, run) in list {
            let mut unpacker = Unpacker { bits: 1 << 31 | bits << 24, has: 8, ..Unpacker::default() };
            assert_eq!(unpacker.code(&[], 7), run - 1, "{bits:02x}");
        }
        // Shorter ones have ones after them in the list.
        for (size, bits, run) in [(0, 0, 1), (1, 0, 2), (1, 1, 1), (2, 0b01, 2), (2, 0b10, 3), (3, 0b100, 7)] {
            let mut unpacker = Unpacker { bits: 1 << 31 | bits << (31 - size), has: 8, ..Unpacker::default() };
            assert_eq!(unpacker.code(&[], size), run - 1, "{size} {bits:b}");
            assert_eq!(unpacker.has, 32 - size - 1);
        }
        let mut unpacker = Unpacker { bits: 0, has: 8, ..Unpacker::default() };
        assert_eq!(unpacker.code(&[], 3), RIGHT + 7);
    }

    /// With only zeros, all guesses are right.
    #[test]
    fn empty_tiles_and_any_pieces_of_a_dma() {
        let mut out = vec![0xFF; 64];
        Unpacker::new(&[0], 0).take(&[0; 16], &mut out);
        assert_eq!(out, [0; 64]);

        let rom: Vec<u8> = (0..400u32).map(|at| (at * at * 7 + at / 3) as u8).collect();
        for head in [0x00, 0x50, 0xA0, 0xF0] {
            let mut rom = rom.clone();
            rom[0] = head;
            let mut whole = [0; 200];
            Unpacker::new(&rom, 0).take(&rom, &mut whole);
            assert!(whole.iter().any(|&byte| byte != 0));
            let mut parts = [0; 200];
            let mut unpacker = Unpacker::new(&rom, 0);
            for part in parts.chunks_mut(7) {
                unpacker.take(&rom, part);
            }
            assert_eq!(parts, whole, "{head:02x}");
        }
    }
}
