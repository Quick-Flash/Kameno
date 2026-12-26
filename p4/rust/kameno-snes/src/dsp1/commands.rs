/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Which commands there are, what is known of each, and how long each one takes.
//!
//! The names and numbers are from fullsnes, "DSP-n/ST010/ST011 - BIOS Functions". Inputs, outputs,
//! equations and cycles are from the SNESdev Wiki, "DSP-1", which has only eight commands.
//!
//! The three for a ground plane ($02, $0A and $06) have their inputs and outputs from SnesLab's
//! "DSP1/Parameter", "DSP1/Raster" and "DSP1/Project". Units and directions are from what Super
//! Mario Kart sends, and the equations are our own: see [`projection`](crate::dsp1::projection).

use crate::dsp1::math;
use crate::dsp1::projection::Projection;

/// How far a command is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Its inputs, outputs and equation are described in public, and it is written from that.
    Described,
    /// Only its name is described, and not its inputs and outputs. It is not answered: see
    /// [`UNANSWERED`](crate::dsp1::UNANSWERED).
    Missing,
}

/// A command that the chip has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// The byte that starts it.
    pub opcode: u8,
    /// What it does, in a few words.
    pub name: &'static str,
    /// How far it is there.
    pub support: Support,
    /// For each 16-bit input, the chip's cycles after it. Empty when the command is missing.
    pub input_cycles: &'static [u16],
    /// For each 16-bit output, the chip's cycles after it. Empty when the command is missing.
    pub output_cycles: &'static [u16],
}

const fn described(
    opcode: u8,
    name: &'static str,
    input_cycles: &'static [u16],
    output_cycles: &'static [u16],
) -> Command {
    Command { opcode, name, support: Support::Described, input_cycles, output_cycles }
}

const fn missing(opcode: u8, name: &'static str) -> Command {
    Command { opcode, name, support: Support::Missing, input_cycles: &[], output_cycles: &[] }
}

/// All commands that are named in public, and how far each one is there. **This is the one place
/// that says what is missing.** Any other byte is not known to be a command, and does nothing.
pub const COMMANDS: [Command; 29] = [
    described(0x00, "multiply", &[12, 4], &[4]),
    described(0x10, "inverse", &[12, 73], &[2, 4]),
    described(0x04, "sine and cosine", &[12, 24], &[3, 4]),
    described(0x08, "a vector's size, squared", &[14, 4, 4], &[2, 4]),
    described(0x18, "compare a vector's size", &[12, 4, 4, 8], &[4]),
    described(0x28, "a vector's size", &[15, 4, 127], &[4]),
    described(0x0C, "rotate in 2D", &[12, 3, 37], &[2, 4]),
    described(0x1C, "rotate in 3D", &[13, 3, 2, 2, 2, 107], &[6, 2, 4]),
    // How long these three take after each value is not known. Short, so that no game is too early.
    described(0x02, "set up the projection", &[4; 7], &[4; 4]),
    described(RASTER, "data of a raster line", &[4], &[4; 4]),
    described(0x06, "project an object", &[4; 3], &[4; 3]),
    missing(0x0E, "coordinates of a point on the screen"),
    missing(0x01, "set attitude A"),
    missing(0x11, "set attitude B"),
    missing(0x21, "set attitude C"),
    missing(0x0D, "global to object coordinates, A"),
    missing(0x1D, "global to object coordinates, B"),
    missing(0x2D, "global to object coordinates, C"),
    missing(0x03, "object to global coordinates, A"),
    missing(0x13, "object to global coordinates, B"),
    missing(0x23, "object to global coordinates, C"),
    missing(0x0B, "inner product with forward attitude A"),
    missing(0x1B, "inner product with forward attitude B"),
    missing(0x2B, "inner product with forward attitude C"),
    missing(0x14, "rotate an angle in 3D"),
    // fullsnes gives these two the names of $00 and $18. How they differ is not known.
    missing(0x20, "multiply"),
    missing(0x38, "compare a vector's size"),
    missing(0x0F, "memory test"),
    missing(0x2F, "ROM version"),
];

/// The test command that sends out the chip's data ROM. **It is never answered,** as that data is
/// the maker's. It is not in [`COMMANDS`], so that nobody adds it by mistake.
pub const DATA_ROM_TEST: u8 = 0x1F;

/// The command that goes on with the next line after its last output, until a game writes
/// [`END_OF_RASTER`] in place of reading that output.
pub(crate) const RASTER: u8 = 0x0A;
/// What ends [`RASTER`]. Super Mario Kart writes it four times: once for each output of a line.
pub(crate) const END_OF_RASTER: u16 = 0x8000;

/// What [`COMMANDS`] says of `opcode`, or `None` when it is not there.
#[must_use]
pub fn command(opcode: u8) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.opcode == opcode)
}

/// Most inputs of a command that is there.
pub(crate) const MOST_INPUTS: usize = 7;
/// Most outputs of a command that is there.
pub(crate) const MOST_OUTPUTS: usize = 4;

/// Works out a command that is there. Outputs that it does not have are 0.
pub(crate) fn run(
    opcode: u8,
    i: &[i16; MOST_INPUTS],
    projection: &mut Projection,
) -> [i16; MOST_OUTPUTS] {
    let pair = |(a, b)| [a, b, 0, 0];
    let three = |[a, b, c]: [i16; 3]| [a, b, c, 0];
    match opcode {
        0x00 => [math::multiply(i[0], i[1]), 0, 0, 0],
        0x10 => pair(math::inverse(i[0], i[1])),
        0x04 => pair(math::triangle(i[0], i[1])),
        0x08 => {
            let size = math::radius([i[0], i[1], i[2]]);
            [size as i16, (size >> 16) as i16, 0, 0]
        }
        0x18 => [math::range([i[0], i[1], i[2]], i[3]), 0, 0, 0],
        0x28 => [math::distance([i[0], i[1], i[2]]), 0, 0, 0],
        0x0C => pair(math::rotate(i[0], i[1], i[2])),
        0x1C => three(math::polar([i[0], i[1], i[2]], [i[3], i[4], i[5]])),
        0x02 => {
            *projection = Projection::new([i[0], i[1], i[2]], i[3], i[4], i[5], i[6]);
            projection.outputs()
        }
        RASTER => projection.line(i[0]),
        0x06 => three(projection.project([i[0], i[1], i[2]])),
        _ => [0; MOST_OUTPUTS],
    }
}

/// The command bytes that a game sent, and how often it was too early. It is for reports, and
/// nothing in the chip depends on it.
///
/// After a missing command, what comes next can be wrong, as nobody knows where that command
/// ends. **Only the first missing command is certain.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandLog {
    /// One bit for each command byte: byte `n` is bit `n % 64` of word `n / 64`. The idle value
    /// ([`IDLE`](crate::dsp1::IDLE)) is not counted.
    pub sent: [u64; 4],
    /// The first missing command, [`DATA_ROM_TEST`] included.
    pub first_missing: Option<u8>,
    /// How many complete values were read or written while the chip was busy, and so did nothing.
    pub too_early: u32,
}

impl CommandLog {

    pub(crate) fn add(&mut self, opcode: u8) {
        self.sent[usize::from(opcode / 64)] |= 1 << (opcode % 64);
    }
}
