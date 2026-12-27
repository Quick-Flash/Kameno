/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The chip's instructions, as [`Cx4::run_page`](super::Cx4) wants them: once for each word of a page.
//!
//! Most instructions come twice, with a place and with a number of 8 bits. Here the numbers are places too,
//! from [`SMALL`] on, so that both are the same.

use super::name::*;

/// Where the numbers 0 to 255 are among the places.
pub(super) const SMALL: usize = 0x100;

/// What an instruction does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Kind {
    Nothing,
    /// To another word of the page: always, or when a flag is set.
    Jump,
    JumpZero,
    JumpCarry,
    JumpNegative,
    /// Calls and jumps to other pages. The second number has the flag and what it is.
    Far,
    /// Leaves out the next one if a flag is as wanted.
    Skip,
    Return,
    Finish,
    NextInCartridge,
    FromCartridge,
    CompareFrom,
    Compare,
    SignByte,
    SignWord,
    Load,
    /// To the place that is the second number.
    Move,
    MovePage,
    PageLow,
    PageHigh,
    Read,
    ReadNear,
    Write,
    WriteNear,
    TableAt,
    Table,
    Add,
    SubtractFrom,
    Subtract,
    Multiply,
    SameBits,
    OtherBits,
    And,
    Or,
    Right,
    SignedRight,
    Turn,
    Left,
    Store,
    Swap,
}

/// An instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Op {
    pub kind: Kind,
    /// By how much A moves to the left first, or something else that a kind needs.
    pub by: u8,
    /// A place, or a number that is none.
    pub place: u16,
}

impl Op {
    pub(super) const NOTHING: Self = Self { kind: Kind::Nothing, by: 0, place: 0 };

    pub(super) const fn new(opcode: u16) -> Self {
        // Most have a place or a number in the low byte, and something else in the two bits above.
        let (low, choice) = (opcode & 0xFF, (opcode >> 8 & 3) as u8);
        let is_number = opcode & 0x400 != 0;
        let place = if is_number { SMALL as u16 + low } else { low & 0x7F };
        let moved = [0, 1, 8, 16][choice as usize];
        let (kind, by, place) = match opcode >> 10 {
            group @ (0x02..=0x05 | 0x0A..=0x0D) => {
                let flag = (group & 7) as u8 - 2;
                let is_call = opcode >> 13 & 1 != 0;
                match (is_call || choice & 2 != 0, flag) {
                    (true, _) => (Kind::Far, flag | (is_call as u8) << 2 | (choice & 2) << 2, low),
                    (_, 0) => (Kind::Jump, 0, low),
                    (_, 1) => (Kind::JumpZero, 0, low),
                    (_, 2) => (Kind::JumpCarry, 0, low),
                    _ => (Kind::JumpNegative, 0, low),
                }
            }
            0x09 => (Kind::Skip, choice, low & 1),
            0x0F => (Kind::Return, 0, 0),
            0x10 => (Kind::NextInCartridge, 0, 0),
            0x12 | 0x13 => (Kind::CompareFrom, moved, place),
            0x14 | 0x15 => (Kind::Compare, moved, place),
            0x16 => match choice {
                1 => (Kind::SignByte, 0, 0),
                2 => (Kind::SignWord, 0, 0),
                _ => (Kind::Nothing, 0, 0),
            },
            0x18 if opcode == 0x612E => (Kind::FromCartridge, 0, 0),
            0x18 | 0x19 => match choice {
                0 => (Kind::Load, 0, place),
                1 => (Kind::Move, CARTRIDGE_DATA as u8, place),
                2 => (Kind::Move, CARTRIDGE_AT as u8, place),
                _ => (Kind::MovePage, 0, place),
            },
            // The three bytes of what moves between the chip and its RAM.
            0x1A..=0x1B | 0x3A..=0x3B if choice == 3 => (Kind::Nothing, 0, 0),
            0x1A => (Kind::Read, choice * 8, place),
            0x1B => (Kind::ReadNear, choice * 8, low),
            0x3A => (Kind::Write, choice * 8, place),
            0x3B => (Kind::WriteNear, choice * 8, low),
            0x1C => (Kind::TableAt, 0, place),
            0x1D => (Kind::Table, 0, opcode & 0x3FF),
            0x1E | 0x1F if choice & 1 == 0 => (Kind::PageLow, 0, place),
            0x1E | 0x1F => (Kind::PageHigh, 0, place),
            0x20 | 0x21 => (Kind::Add, moved, place),
            0x22 | 0x23 => (Kind::SubtractFrom, moved, place),
            0x24 | 0x25 => (Kind::Subtract, moved, place),
            0x26 | 0x27 => (Kind::Multiply, 0, place),
            // fullsnes has the opposite of an exclusive or, and then that itself.
            0x28 | 0x29 => (Kind::SameBits, moved, place),
            0x2A | 0x2B => (Kind::OtherBits, moved, place),
            0x2C | 0x2D => (Kind::And, moved, place),
            0x2E | 0x2F => (Kind::Or, moved, place),
            0x30 | 0x31 => (Kind::Right, 0, place),
            0x32 | 0x33 => (Kind::SignedRight, 0, place),
            0x34 | 0x35 => (Kind::Turn, 0, place),
            0x36 | 0x37 => (Kind::Left, 0, place),
            // The numbers that never change are no places to write to, and neither is what has no meaning.
            0x38 if is_place(low) => (Kind::Store, 0, place),
            0x3C if is_place(low) => (Kind::Swap, 0, place),
            0x3C => (Kind::Load, 0, place),
            0x3F => (Kind::Finish, 0, 0),
            _ => (Kind::Nothing, 0, 0),
        };
        Self { kind, by, place }
    }
}

const fn is_place(name: u16) -> bool {
    matches!(
        name as usize,
        A | PRODUCT_HIGH | PRODUCT_LOW | CARTRIDGE_DATA | ROM_DATA | RAM_DATA | CARTRIDGE_AT | RAM_AT | R..=0x6F
    )
}
