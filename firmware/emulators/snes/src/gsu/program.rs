/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The chip's instructions, each with its prefixes and its numbers.

/// Where the numbers 0 to 15 are, after the registers.
pub(super) const NUMBERS: u8 = 16;

/// What an instruction does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Kind {
    /// One that [`Core::step`](super::run::Core) has to do, a byte at a time.
    Other,
    Nothing,
    /// A register's value, or a number, with no flags.
    Move,
    MoveFlags,
    Number,
    Add,
    AddCarry,
    Subtract,
    SubtractCarry,
    Compare,
    And,
    ClearBits,
    Or,
    OtherBits,
    Not,
    Multiply,
    MultiplyPlain,
    MultiplyHigh,
    MultiplyLong,
    Right,
    SignedRight,
    Halve,
    TurnLeft,
    TurnRight,
    Swap,
    SignByte,
    LowByte,
    HighByte,
    Merge,
    Up,
    Down,
    LoadWord,
    LoadByte,
    StoreWord,
    StoreByte,
    StoreAgain,
    LoadAt,
    StoreAt,
    Plot,
    Color,
    ColorFromRom,
    RomByte,
    RomHigh,
    RomLow,
    RomSigned,
    RomBank,
    RamBank,
    Cache,
    // From here on, they jump.
    Jump,
    JumpTo,
    Loop,
    SameSigns,
    OtherSigns,
    NotZero,
    Zero,
    Plus,
    Minus,
    NoCarry,
    Carry,
    NoOverflow,
    Overflow,
}

/// An instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Op {
    pub kind: Kind,
    /// Its registers: the source, the target, and the one in its code, or a number from [`NUMBERS`] on.
    pub from: u8,
    pub to: u8,
    pub n: u8,
    /// A number, an address, or where it jumps to.
    pub value: u16,
    /// How long it is, with its prefixes.
    pub bytes: u8,
}

/// The prefixes before an instruction. A jump leaves them to the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Prefix {
    pub from: u8,
    pub to: u8,
    pub with: bool,
    /// ALT1 and ALT2.
    pub alt: u8,
}

impl Prefix {
    /// All of them in 11 bits.
    pub(super) const fn packed(self) -> u32 {
        self.from as u32 | (self.to as u32) << 4 | (self.with as u32) << 8 | (self.alt as u32) << 9
    }

    pub(super) const fn unpacked(bits: u32) -> Self {
        Self { from: bits as u8 & 15, to: (bits >> 4) as u8 & 15, with: bits & 0x100 != 0, alt: (bits >> 9) as u8 & 3 }
    }

    /// Takes a byte, if it is one.
    pub(super) const fn take(&mut self, byte: u8) -> bool {
        let n = byte & 15;
        match byte {
            0x10..=0x1F if !self.with => self.to = n,
            0x20..=0x2F => (self.from, self.to, self.with) = (n, n, true),
            0x3D..=0x3F => self.alt |= byte - 0x3C,
            0xB0..=0xBF if !self.with => self.from = n,
            _ => return false,
        }
        true
    }
}

impl Op {
    /// The one at an address, where these bytes are, after some prefixes. A branch leaves its own.
    pub(super) fn new(at: u16, mut prefix: Prefix, code: [u8; 8]) -> (Self, Prefix) {
        let code = |by: u16| code[usize::from(by & 7)];
        let mut bytes = 0;
        // Nobody needs more prefixes.
        while bytes < 4 && prefix.take(code(bytes)) {
            bytes += 1;
        }
        let Prefix { from, to, alt, .. } = prefix;
        let opcode = code(bytes);
        let byte = |by: u16| code(bytes + by);
        let word = u16::from_le_bytes([byte(1), byte(2)]);
        let n = opcode & 15;
        let number = NUMBERS + n;
        let mut op = Self { kind: Kind::Other, from, to, n, value: 0, bytes: bytes as u8 + 1 };
        let after = at.wrapping_add(bytes + 1);
        // Whether it uses the source, and the target.
        let (mut reads, mut writes) = (true, true);
        macro_rules! plain {
            ($kind:expr) => {{
                (reads, writes) = (false, false);
                $kind
            }};
        }
        op.kind = match (opcode, alt) {
            // More prefixes.
            _ if { prefix }.take(opcode) => plain!(Kind::Other),
            (0x01, _) => plain!(Kind::Nothing),
            (0x02, _) => {
                op.value = after;
                plain!(Kind::Cache)
            }
            (0x03, _) => Kind::Right,
            (0x04, _) => Kind::TurnLeft,
            (0x05..=0x0F, _) => {
                op.bytes += 1;
                op.value = after.wrapping_add(1).wrapping_add_signed((byte(1) as i8).into());
                plain!(match opcode {
                    0x05 => Kind::Jump,
                    0x06 => Kind::SameSigns,
                    0x07 => Kind::OtherSigns,
                    0x08 => Kind::NotZero,
                    0x09 => Kind::Zero,
                    0x0A => Kind::Plus,
                    0x0B => Kind::Minus,
                    0x0C => Kind::NoCarry,
                    0x0D => Kind::Carry,
                    0x0E => Kind::NoOverflow,
                    _ => Kind::Overflow,
                })
            }
            // With that prefix.
            (0x1F, _) if from != 15 => {
                op.n = from;
                plain!(Kind::JumpTo)
            }
            (0x10..=0x1F, _) => {
                op.to = n;
                Kind::Move
            }
            (0x30..=0x3B, 0 | 2) => {
                writes = false;
                Kind::StoreWord
            }
            (0x30..=0x3B, _) => {
                writes = false;
                Kind::StoreByte
            }
            (0x3C, _) => plain!(Kind::Loop),
            (0x40..=0x4B, 0 | 2) => {
                reads = false;
                Kind::LoadWord
            }
            (0x40..=0x4B, _) => {
                reads = false;
                Kind::LoadByte
            }
            (0x4C, 0 | 2) => plain!(Kind::Plot),
            (0x4D, _) => Kind::Swap,
            (0x4E, 0 | 2) => {
                writes = false;
                Kind::Color
            }
            (0x4F, _) => Kind::Not,
            (0x50..=0x5F, _) => {
                op.n = if alt & 2 != 0 { number } else { n };
                if alt & 1 != 0 { Kind::AddCarry } else { Kind::Add }
            }
            (0x60..=0x6F, 0) => Kind::Subtract,
            (0x60..=0x6F, 1) => Kind::SubtractCarry,
            (0x60..=0x6F, 2) => {
                op.n = number;
                Kind::Subtract
            }
            (0x60..=0x6F, _) => {
                writes = false;
                Kind::Compare
            }
            (0x70, _) => {
                reads = false;
                Kind::Merge
            }
            (0x71..=0x7F, _) => {
                op.n = if alt & 2 != 0 { number } else { n };
                if alt & 1 != 0 { Kind::ClearBits } else { Kind::And }
            }
            (0x80..=0x8F, _) => {
                op.n = if alt & 2 != 0 { number } else { n };
                if alt & 1 != 0 { Kind::MultiplyPlain } else { Kind::Multiply }
            }
            (0x90, _) => {
                writes = false;
                Kind::StoreAgain
            }
            (0x91..=0x94, _) => {
                reads = false;
                (op.to, op.value) = (11, after.wrapping_add(n.into()));
                Kind::Number
            }
            (0x95, _) => Kind::SignByte,
            (0x96, _) => if alt & 1 != 0 { Kind::Halve } else { Kind::SignedRight },
            (0x97, _) => Kind::TurnRight,
            (0x98..=0x9D, 0 | 2) => plain!(Kind::JumpTo),
            (0x9E, _) => Kind::LowByte,
            (0x9F, _) => if alt & 1 != 0 { Kind::MultiplyLong } else { Kind::MultiplyHigh },
            (0xA0..=0xAF, 0) => {
                (reads, op.to, op.value) = (false, n, byte(1) as i8 as u16);
                op.bytes += 1;
                Kind::Number
            }
            (0xA0..=0xAF, 2) => {
                (writes, op.from, op.value) = (false, n, u16::from(byte(1)) << 1);
                op.bytes += 1;
                Kind::StoreAt
            }
            (0xA0..=0xAF, _) => {
                (reads, op.to, op.value) = (false, n, u16::from(byte(1)) << 1);
                op.bytes += 1;
                Kind::LoadAt
            }
            // With that prefix.
            (0xB0..=0xBF, _) => {
                op.from = n;
                Kind::MoveFlags
            }
            (0xC0, _) => Kind::HighByte,
            (0xC1..=0xCF, _) => {
                op.n = if alt & 2 != 0 { number } else { n };
                if alt & 1 != 0 { Kind::OtherBits } else { Kind::Or }
            }
            (0xD0..=0xDE, _) => {
                (reads, op.to) = (false, n);
                Kind::Up
            }
            (0xDF, 0 | 1) => plain!(Kind::ColorFromRom),
            (0xDF, _) => {
                writes = false;
                if alt & 1 != 0 { Kind::RomBank } else { Kind::RamBank }
            }
            (0xE0..=0xEE, _) => {
                (reads, op.to) = (false, n);
                Kind::Down
            }
            (0xEF, 0) => Kind::RomByte,
            (0xEF, 1) => Kind::RomHigh,
            (0xEF, 2) => Kind::RomLow,
            (0xEF, _) => Kind::RomSigned,
            (0xFF, 0) => {
                op.bytes += 2;
                op.value = word;
                plain!(Kind::Jump)
            }
            (0xF0..=0xFF, 0) => {
                (reads, op.to, op.value) = (false, n, word);
                op.bytes += 2;
                Kind::Number
            }
            (0xF0..=0xFF, 2) => {
                (writes, op.from, op.value) = (false, n, word);
                op.bytes += 2;
                Kind::StoreAt
            }
            (0xF0..=0xFF, _) => {
                (reads, op.to, op.value) = (false, n, word);
                op.bytes += 2;
                Kind::LoadAt
            }
            _ => plain!(Kind::Other),
        };
        // This reads R15 to get back here.
        if op.kind == Kind::Move && op.from == 15 && op.to != 15 {
            (op.kind, op.value) = (Kind::Number, after);
            reads = false;
        }
        if reads && op.from == 15 || writes && op.to == 15 || op.n == 15 && op.kind.uses_n() {
            op.kind = Kind::Other;
        }
        let is_branch = matches!(opcode, 0x05..=0x0F);
        (op, if is_branch { prefix } else { Prefix::default() })
    }
}

impl Kind {
    pub(super) const fn is_jump(self) -> bool {
        self as u8 >= Self::Jump as u8
    }

    /// Whether it reads the register in its code.
    const fn uses_n(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::AddCarry
                | Self::Subtract
                | Self::SubtractCarry
                | Self::Compare
                | Self::And
                | Self::ClearBits
                | Self::Or
                | Self::OtherBits
                | Self::Multiply
                | Self::MultiplyPlain
        )
    }
}
