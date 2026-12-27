/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A loop that looks for the largest entry of a table, done at once.
//!
//! Kirby Super Star sorts its objects with this one in each frame: up to 61 rounds of 61 entries, on the SA-1. An
//! entry is passed when one of three other tables has bit 15 set, or the second of them bit 14. Of two that are the
//! same, the one with the larger entry in a fifth table counts. The rounds only write two words of the direct page,
//! always the same ones, so the last ones are enough. It is known by its instructions, whatever the tables are.

use crate::cpu::stretch::Memory;

/// The bytes of the loop.
pub(super) const LEN: usize = 58;

/// The registers after some rounds. The loop goes on at its beginning, or is over.
pub(super) struct Rounds {
    pub a: u32,
    pub x: u32,
    pub y: u32,
    pub left: i32,
    pub overflow: bool,
    /// X less the end of the tables: the flags are those of this comparison.
    pub compared: u32,
    pub is_over: bool,
}

/// The rounds that start and end while there are clocks `left`. All registers have 16 bits. `direct` is where the
/// direct page is, and the clocks of the two bytes of an instruction for it. `None` if this is not the loop, or if there
/// is no such round.
#[inline(never)]
pub(super) fn rounds<T: Memory>(
    memory: &mut T,
    code: &[u8],
    bank: u32,
    [mut a, mut x, mut y]: [u32; 3],
    (d, direct): (u32, i32),
    fetch: i32,
    mut left: i32,
) -> Option<Rounds> {
    const CODE: [(usize, &[u8]); 14] = [
        (0, &[0x3C]),                         // BIT first,X
        (3, &[0x30, 0x2E, 0x3C]),             // BMI next; BIT second,X
        (8, &[0x30, 0x29, 0x70, 0x27, 0x3C]), // BMI next; BVS next; BIT third,X
        (15, &[0x30, 0x22, 0xDD]),            // BMI next; CMP table,X
        (20, &[0x90, 0x19, 0xF0, 0x02, 0x80, 0x19]), // BCC larger; BEQ same; BRA next
        (26, &[0x85]),                        // same: STA kept_a
        (28, &[0x84]),                        // STY kept_y
        (30, &[0x98, 0x30, 0x0E, 0xB9]),      // TYA; BMI larger; LDA other,Y
        (36, &[0xDD]),                        // CMP other,X
        (39, &[0x90, 0x06, 0xA5]),            // BCC larger; LDA kept_a
        (43, &[0xA4]),                        // LDY kept_y
        (45, &[0x80, 0x04, 0xBD]),            // BRA next; larger: LDA table,X
        (50, &[0x9B, 0xE8, 0xE8, 0xE0]),      // TXY; next: INX; INX; CPX #end
        (56, &[0x90, 0xC6]),                  // BCC to the beginning
    ];
    let idle = T::IDLE as i32;
    if !CODE.iter().all(|&(at, bytes)| code.get(at..at + bytes.len()) == Some(bytes)) {
        return None;
    }
    // The same table or place twice.
    if code[18..20] != code[48..50] || code[34..36] != code[37..39] || code[27] != code[42] || code[29] != code[44] {
        return None;
    }
    let word = |at: usize| u32::from(code[at]) | u32::from(code[at + 1]) << 8;
    let end = word(54);
    // Y is that of an entry, or $FFFF.
    if x >= end || (end..0x8000).contains(&y) {
        return None;
    }
    // All tables are in one part of the memory.
    let places = [1, 6, 13, 18, 34].map(word);
    let start = places.iter().fold(u32::MAX, |least, &place| least.min(place));
    let last = places.iter().fold(0, |most, &place| most.max(place));
    let (all, cost) = memory.table(bank + start, (last - start + end) as usize + 1)?;
    let [first, second, third, table, other] = places.map(|place| place - start);
    let [kept_a, kept_y] = [27, 29].map(|at| (d + u32::from(code[at])) & 0xFFFF);
    if kept_a.abs_diff(kept_y) < 2 {
        return None;
    }
    let low = memory.low(kept_a)?.max(memory.low(kept_y)?);
    let entry = |table: u32, x: u32| {
        let at = (table + x) as usize;
        let bytes = all.get(at..at + 2)?;
        Some(u32::from(bytes[0]) | u32::from(bytes[1]) << 8)
    };

    let read = 3 * fetch + idle + cost;
    let (passed, taken) = (2 * fetch, 2 * fetch + idle);
    let next = 2 * (fetch + idle) + 3 * fetch + taken;
    let direct = direct + low;

    let (mut overflow, mut some) = (false, false);
    let mut is_over = false;
    let mut kept = None;
    while !is_over {
        // The clocks up to the end of the round, and the last value that was tested.
        let mut took = read + taken;
        let mut tested = entry(first, x)?;
        let (mut largest, mut same) = ((a, y), kept);
        'round: {
            if tested & 0x8000 != 0 {
                break 'round;
            }
            took += read + passed;
            tested = entry(second, x)?;
            if tested & 0x8000 != 0 {
                break 'round;
            }
            took += passed;
            if tested & 0x4000 != 0 {
                break 'round;
            }
            took += read + passed;
            tested = entry(third, x)?;
            if tested & 0x8000 != 0 {
                break 'round;
            }
            took += read + passed;
            let value = entry(table, x)?;
            let is_larger = if value != a {
                value > a
            } else {
                same = Some((a, y));
                took += passed + taken + 2 * direct + fetch + idle;
                // Without a largest one so far, or if that is not as far up in the other table.
                y & 0x8000 != 0 || {
                    took += passed + 2 * read;
                    entry(other, y)? < entry(other, x)?
                }
            };
            if is_larger {
                took += read + fetch + idle;
                largest = (value, x);
            } else {
                took += 2 * passed + if value == a { 2 * direct - passed } else { 0 };
            }
        }
        let ends = x + 2 >= end;
        took += next - if ends { idle } else { 0 };
        // One that does not end before the clocks do is for single steps.
        if took >= left {
            break;
        }
        left -= took;
        ((a, y), kept, is_over) = (largest, same, ends);
        overflow = tested & 0x4000 != 0;
        x += 2;
        some = true;
    }
    if let Some((a, y)) = kept {
        // Their clocks are counted.
        let _ = (memory.write_low(kept_a, a, true, 0), memory.write_low(kept_y, y, true, 0));
    }
    some.then_some(Rounds { a, x, y, left, overflow, compared: x.wrapping_sub(end) & 0xFFFF, is_over })
}
