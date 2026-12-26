/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The chips in cartridges, as the [`Bus`](crate::bus) uses them: which addresses, times and signals
//! are theirs. The SA-1, the DSP-1, the CX4, the S-DD1 and the GSU (Super FX) are here.
//!
//! A chip runs when the main processor uses an address that is its own, and when it could next
//! give an interrupt. It borrows the cartridge's ROM and RAM for that time. A game without a chip
//! has no address or time for one.
//!
//! **Two things keep it from being asked when its answer is known:** memory that it [leaves to the
//! main processor](Chip::left) is read without it, and an SA-1 whose program only waits is not run
//! for reads ([`Chip::waits`]).

use alloc::boxed::Box;

use crate::cartridge::{ChipKind, Map, PAGE_BITS, Video};
use crate::cx4::Cx4;
use crate::dsp1::{Dsp1, Wiring};
use crate::gsu::Gsu;
use crate::sa1::{Sa1, Watched};
use crate::sdd1::Sdd1;

/// A DSP-1 in a LoROM cartridge with more ROM than this is connected in another way.
const DSP_1_LOROM: usize = 0x10_0000;

/// Where the ROM is that the chip leaves to the main processor now. Reading it changes nothing in the
/// chip. Only what a chip is asked ([`Chip::is_plain`] says what is not) can change this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// Whether [`Chip::direct`] counts now.
    pub rom: bool,
    /// The registers that [`Chip::direct`] depends on.
    pub banks: [u8; 4],
}

/// A cartridge's chip.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Chip {
    Sa1(Box<Sa1>),
    /// Without some of its commands.
    Dsp1(Box<Dsp1>, Wiring),
    Cx4(Box<Cx4>),
    Sdd1(Box<Sdd1>),
    Gsu(Box<Gsu>),
}

impl Chip {
    /// The chip as it is turned on, at master clock 0. The header does not say which board a DSP-1 is
    /// on: that is a guess from its map and size.
    pub(crate) fn new(kind: ChipKind, video: Video, map: Map, rom_size: usize) -> Self {
        match kind {
            ChipKind::Sa1 => Self::Sa1(Box::new(Sa1::new(match video {
                Video::Ntsc => crate::sa1::Region::Ntsc,
                Video::Pal => crate::sa1::Region::Pal,
            }))),
            ChipKind::Cx4 => Self::Cx4(Box::new(Cx4::new())),
            ChipKind::Gsu => Self::Gsu(Box::new(Gsu::new(rom_size))),
            ChipKind::Sdd1 => Self::Sdd1(Box::new(Sdd1::new())),
            ChipKind::Dsp1 => Self::Dsp1(
                Box::new(Dsp1::new()),
                match map {
                    Map::LoRom if rom_size > DSP_1_LOROM => Wiring::LargeLoRom,
                    Map::LoRom | Map::SlotLoRom => Wiring::LoRom30,
                    Map::HiRom | Map::ExHiRom => Wiring::HiRom00To1F,
                },
            ),
        }
    }

    /// Translates its programs from now on, into the memory that `code` makes for a number of bytes.
    #[cfg(feature = "jit")]
    pub(crate) fn translate(&mut self, code: impl FnOnce(usize) -> Option<Box<dyn kameno_gba::jit::code::CodeMemory>>) {
        match self {
            Self::Gsu(gsu) => gsu.translate(code),
            Self::Cx4(cx4) => cx4.translate(code),
            Self::Sa1(_) | Self::Dsp1(..) | Self::Sdd1(_) => {}
        }
    }

    /// Whether all of the cartridge is behind it. Otherwise, the rest is as without a chip.
    pub(crate) const fn has_cartridge(&self) -> bool {
        matches!(self, Self::Sa1(_) | Self::Gsu(_))
    }

    /// Whether it answers at an address. What it says is the same for all of a page of 8 KB, and
    /// never changes.
    pub(crate) fn answers(&self, address: u32) -> bool {
        match self {
            // A window of the RAM, the RAM, and the ROM in its blocks. Everything else is open bus.
            Self::Sa1(_) => match address >> 16 {
                0x00..=0x3F | 0x80..=0xBF => address & 0xFFFF >= 0x6000,
                0x40..=0x4F | 0xC0..=0xFF => true,
                _ => false,
            },
            Self::Dsp1(_, wiring) => wiring.port(address).is_some(),
            Self::Cx4(_) => Cx4::answers(address),
            Self::Sdd1(_) => Sdd1::answers(address),
            Self::Gsu(_) => Gsu::answers(address),
        }
    }

    /// The memory that it leaves to the main processor now.
    pub(crate) fn left(&self) -> Left {
        match self {
            Self::Sa1(sa1) => Left { rom: true, banks: sa1.rom_blocks() },
            Self::Sdd1(sdd1) => Left { rom: true, banks: sdd1.windows() },
            Self::Gsu(gsu) => Left { rom: gsu.leaves_rom(), banks: [0; 4] },
            _ => Left::default(),
        }
    }

    /// Where the page of an address that the chip answers for is in the ROM, while it leaves it to the
    /// main processor. `None` is that the chip always has to be asked.
    pub(crate) fn direct(&self, address: u32, rom: usize) -> Option<u32> {
        match self {
            // The page of the vectors.
            Self::Sa1(_) if address >> PAGE_BITS == 0xFFFF >> PAGE_BITS => None,
            // Then no page has an end of the memory within it.
            Self::Sa1(sa1) if rom.is_multiple_of(1 << PAGE_BITS) => {
                sa1.rom_address(address, rom).map(|at| at as u32)
            }
            Self::Sdd1(sdd1) if rom.is_multiple_of(1 << PAGE_BITS) => Some(sdd1.rom_address(address, rom) as u32),
            Self::Gsu(_) if rom.is_multiple_of(1 << PAGE_BITS) => Gsu::rom_address(address, rom).map(|at| at as u32),
            _ => None,
        }
    }

    /// Whether an address is in the SA-1's ROM, and not one of the four bytes of vectors that it
    /// can replace. That the main processor sees these also as data is the SA-1 module's conclusion.
    fn is_sa1_rom(address: u32) -> bool {
        let rom = address >= 0xC0_0000 || address & 0x40_8000 == 0x8000;
        rom && !matches!(address, 0xFFEA..=0xFFEB | 0xFFEE..=0xFFEF)
    }

    /// What the main processor reads for a byte of a vector, if the chip replaces it.
    pub(crate) fn vector(
        &mut self,
        address: u32,
        clock: u64,
        rom: &[u8],
        ram: &mut [u8],
    ) -> Option<u8> {
        match self {
            Self::Sa1(sa1) => sa1.vector(address, clock, rom, ram),
            _ => None,
        }
    }

    /// Whether it has a register at an address between the console's own ($2200 to $3FFF, and from
    /// $4380 on).
    pub(crate) fn has_register(&self, address: u16) -> bool {
        match self {
            // Its registers and its own RAM.
            Self::Sa1(_) => matches!(address, 0x2200..0x2400 | 0x3000..0x3800),
            Self::Sdd1(_) => Sdd1::has_register(address),
            Self::Gsu(_) => Gsu::has_register(address),
            Self::Dsp1(..) | Self::Cx4(_) => false,
        }
    }

    /// Whether using an address leaves the chip as it is. Then its interrupt, its time and what it
    /// leaves to the main processor do not have to be looked at.
    pub(crate) fn is_plain(&self, address: u32) -> bool {
        match self {
            Self::Sa1(_) => Self::is_sa1_rom(address),
            // Its windows can be somewhere else after this.
            Self::Sdd1(_) => Sdd1::answers(address),
            Self::Gsu(_) => false,
            // They have no interrupt.
            _ => true,
        }
    }

    /// Writes a byte or two if that leaves the chip's program as it is. False if nothing was done.
    pub(crate) fn write_unseen(&mut self, address: u32, value: u16, wide: bool, clock: u64, rom: &[u8], ram: &mut [u8]) -> bool {
        match self {
            Self::Sa1(sa1) => sa1.write_unseen(address, value, wide, clock, rom, ram),
            _ => false,
        }
    }

    pub(crate) fn sa1(&self) -> Option<&Sa1> {
        match self {
            Self::Sa1(sa1) => Some(sa1),
            _ => None,
        }
    }

    /// The SA-1, if its memory can be read directly at a time.
    pub(crate) fn ready(&self, clock: u64) -> Option<&Sa1> {
        match self {
            Self::Sa1(sa1) if sa1.is_ready(clock) => Some(sa1),
            _ => None,
        }
    }

    /// Whether reading at a time leaves the chip as it is, at any address.
    pub(crate) fn waits(&self, clock: u64) -> bool {
        matches!(self, Self::Sa1(sa1) if sa1.waits(clock))
    }

    /// Time up to which an SA-1 waits or a CX4 is busy (inclusive), or `0`.
    pub(crate) fn waits_until(&self) -> u64 {
        match self {
            Self::Sa1(sa1) => sa1.waits_until(),
            Self::Dsp1(..) | Self::Sdd1(_) => 0,
            Self::Cx4(chip) => chip.still_until(),
            Self::Gsu(gsu) => gsu.waits_until(),
        }
    }

    /// Whether `address` is a readable address of an SA-1 or CX4 whose value stays up to
    /// [`Chip::waits_until`], which is not before `clock`.
    pub(crate) fn is_still_now(&self, address: u32, clock: u64, rom: &[u8], ram: &[u8]) -> bool {
        match self {
            Self::Sa1(sa1) => sa1.waits(clock) && sa1.peek(address, rom, ram).is_some(),
            Self::Dsp1(..) | Self::Sdd1(_) => false,
            Self::Cx4(chip) => clock <= chip.still_until() && Cx4::answers(address),
            Self::Gsu(gsu) => gsu.is_still(address, clock),
        }
    }

    /// Something else changes the cartridge's RAM. Its next event can be earlier then.
    pub(crate) fn forget(&mut self) {
        if let Self::Sa1(sa1) = self {
            sa1.forget();
        }
    }

    /// Adds a byte that the main processor read, for [`Chip::run_ahead`]. `false` is that it cannot be.
    pub(crate) fn watch(&self, watched: &mut Watched, address: u32, value: u8, ram: &[u8]) -> bool {
        matches!(self, Self::Sa1(sa1) if sa1.watch(watched, address, value, ram))
    }

    /// See [`Sa1::read_block`].
    pub(crate) fn read_block(
        &mut self,
        address: u32,
        clock: u64,
        rom: &[u8],
        ram: &mut [u8],
        bytes: &mut [u8],
    ) -> bool {
        match self {
            Self::Sa1(sa1) => sa1.read_block(address, clock, rom, ram, bytes),
            Self::Gsu(gsu) => gsu.read_block(address, clock, rom, ram, bytes),
            _ => false,
        }
    }

    /// See [`Gsu::block_mut`].
    pub(crate) fn block_mut<'a>(&self, address: u32, ram: &'a mut [u8], count: usize) -> Option<&'a mut [u8]> {
        match self {
            Self::Gsu(gsu) => gsu.block_mut(address, ram, count),
            _ => None,
        }
    }

    /// See [`Sdd1::begin`].
    pub(crate) fn begin_dma(&mut self, channel: usize, address: u32, rom: &[u8]) -> bool {
        match self {
            Self::Sdd1(sdd1) => sdd1.begin(channel, address, rom),
            _ => false,
        }
    }

    /// See [`Sdd1::unpack`].
    pub(crate) fn unpack(&mut self, rom: &[u8], bytes: &mut [u8]) {
        if let Self::Sdd1(sdd1) = self {
            sdd1.unpack(rom, bytes);
        }
    }

    /// See [`Sa1::run_ahead`].
    pub(crate) fn run_ahead(
        &mut self,
        watched: &Watched,
        clock: u64,
        rom: &[u8],
        ram: &mut [u8],
    ) -> u64 {
        match self {
            Self::Sa1(sa1) => sa1.run_ahead(watched, clock, rom, ram),
            _ => 0,
        }
    }

    /// Whether an address is ROM that the main processor can read without changing anything, and that
    /// stays the same until it or DMA writes to the chip.
    pub(crate) fn is_still(&self, address: u32, rom: &[u8]) -> bool {
        match self {
            Self::Sa1(sa1) => {
                Self::is_sa1_rom(address) && sa1.rom_address(address, rom.len()).is_some()
            }
            // Only the main processor gives it to the chip.
            Self::Gsu(gsu) => gsu.leaves_rom() && Gsu::rom_address(address, rom.len()).is_some(),
            Self::Sdd1(_) => Sdd1::answers(address),
            _ => false,
        }
    }

    /// Reads a byte at a time, if something is there.
    pub(crate) fn read(
        &mut self,
        address: u32,
        clock: u64,
        rom: &[u8],
        ram: &mut [u8],
        exact: bool,
    ) -> Option<u8> {
        match self {
            Self::Sa1(sa1) if sa1.waits(clock) => sa1.peek(address, rom, ram),
            // Only its blocks matter for the ROM, and only the main processor changes them.
            Self::Sa1(sa1) if Self::is_sa1_rom(address) => {
                sa1.rom_address(address, rom.len()).and_then(|at| rom.get(at).copied())
            }
            Self::Sa1(sa1) if exact => sa1.read(address, clock, rom, ram),
            Self::Sa1(sa1) => sa1.poll(address, sa1.about(clock), rom, ram),
            Self::Dsp1(dsp, wiring) => wiring.port(address).map(|port| dsp.read(port, clock)),
            Self::Cx4(chip) => Some(chip.read(address, clock)),
            Self::Sdd1(sdd1) => sdd1.read(address, rom),
            Self::Gsu(gsu) => gsu.read(address, clock, rom, ram),
        }
    }

    /// Writes a byte at a time.
    pub(crate) fn write(
        &mut self,
        address: u32,
        value: u8,
        clock: u64,
        rom: &[u8],
        ram: &mut [u8],
        exact: bool,
    ) {
        match self {
            Self::Sa1(sa1) => {
                let mut clock = clock;
                if !exact {
                    sa1.turn_back(clock);
                    clock = sa1.about(clock);
                }
                sa1.write(address, value, clock, rom, ram);
            }
            Self::Dsp1(dsp, wiring) => {
                if let Some(port) = wiring.port(address) {
                    dsp.write(port, value, clock);
                }
            }
            Self::Cx4(chip) => chip.write(address, value, clock, rom),
            Self::Sdd1(sdd1) => sdd1.write(address, value),
            Self::Gsu(gsu) => gsu.write(address, value, clock, rom, ram),
        }
    }

    /// Runs at least up to a time, when something of it could be due.
    pub(crate) fn turn(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        match self {
            Self::Sa1(sa1) => sa1.turn(clock, rom, ram),
            Self::Dsp1(dsp, _) => dsp.run_to(clock),
            Self::Gsu(gsu) => gsu.turn(clock, rom, ram),
            Self::Cx4(_) | Self::Sdd1(_) => {}
        }
    }

    /// Runs exactly to a time.
    pub(crate) fn run_to(&mut self, clock: u64, rom: &[u8], ram: &mut [u8]) {
        match self {
            Self::Sa1(sa1) => sa1.run_to(clock, rom, ram),
            Self::Dsp1(dsp, _) => dsp.run_to(clock),
            Self::Gsu(gsu) => gsu.turn(clock, rom, ram),
            Self::Cx4(_) | Self::Sdd1(_) => {}
        }
    }

    /// Whether it asks for an interrupt.
    pub(crate) fn irq(&self) -> bool {
        match self {
            Self::Sa1(sa1) => sa1.irq(),
            Self::Gsu(gsu) => gsu.irq(),
            _ => false,
        }
    }

    /// When that can next change by itself. It can be too early, and is never too late.
    pub(crate) fn next_event(&self) -> Option<u64> {
        match self {
            Self::Sa1(sa1) => sa1.next_event(),
            Self::Gsu(gsu) => gsu.next_event(),
            _ => None,
        }
    }
}
