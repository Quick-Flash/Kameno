/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The console: the main processor on its [`Bus`], a frame at a time.

#[cfg(feature = "jit")]
use alloc::boxed::Box;

use crate::bus::Bus;
use crate::bus::wait::Waits;
use crate::cartridge::{Cartridge, Error, Video};
use crate::chip::Chip;
use crate::cpu::Cpu;
use crate::painter::Log;
use crate::sound_side::SoundSide;

/// A console that is on, with a game.
///
/// The same game and buttons always give the same logs and sound.
#[derive(Clone, Debug)]
pub struct Console {
    cpu: Cpu,
    pub(crate) bus: Bus,
    pub(crate) waits: Waits,
    video: Video,
    /// What the last frame already did to the next picture.
    next_log: Log,
}

impl Console {
    /// Turns the console on with a game's file.
    ///
    /// # Errors
    /// The file is no game, or it needs a chip that is not there.
    pub fn load(file: &[u8]) -> Result<Self, Error> {
        let cartridge = Cartridge::load(file)?;
        let video = cartridge.video();
        let (map, size) = (cartridge.map(), cartridge.rom_size());
        let chip = cartridge.chip().map(|kind| Chip::new(kind, video, map, size));
        let bus = Bus::new(cartridge, video, 0, chip);
        Ok(Self { cpu: Cpu::new(), bus, waits: Waits::new(), video, next_log: Log::default() })
    }

    /// Runs until the next picture is finished, at the start of V-blank. The buttons of both pads
    /// are as in [`crate::input::button`]. `log` is for
    /// the [`Painter`](crate::Painter), which draws the picture. What was in it before is gone.
    pub fn run_frame(&mut self, held: [u16; 2], log: &mut Log) {
        log.clear();
        core::mem::swap(log, &mut self.bus.log);
        self.bus.log.take(&mut self.next_log);
        // Only after a step is anything late, and that is from before these buttons.
        self.bus.catch_up();
        self.bus.move_epoch();
        self.bus.pads.set(held);
        let frame = self.bus.frames;
        let rom = self.bus.cartridge.whole_rom();
        self.waits.run(&mut self.cpu, &mut self.bus, &rom, frame);
        self.bus.catch_up();
        core::mem::swap(log, &mut self.bus.log);
        log.split_next(&mut self.next_log);
    }

    /// The sound, and the work for it. **Somebody has to do that work,** at best on another processor core
    /// while the console runs.
    #[must_use]
    pub fn sound_side(&self) -> SoundSide {
        self.bus.sound.side()
    }

    /// Translates what the cartridge's own processor runs from now on. `code` makes the memory for it, of so many bytes,
    /// and is only asked if there is such a processor.
    #[cfg(feature = "jit")]
    pub fn translate(&mut self, code: impl FnOnce(usize) -> Option<Box<dyn kameno_gba::jit::code::CodeMemory>>) {
        if let Some(chip) = &mut self.bus.chip {
            chip.translate(code);
        }
    }

    /// Which console it is.
    #[must_use]
    pub const fn video(&self) -> Video {
        self.video
    }

    /// The game.
    #[must_use]
    pub const fn cartridge(&self) -> &Cartridge {
        &self.bus.cartridge
    }

    /// Puts back what the battery keeps, and says whether it fits.
    pub fn load_battery(&mut self, kept: &[u8]) -> bool {
        self.bus.forget_ram();
        self.bus.cartridge.load_battery(kept)
    }

    /// For tests and tools: the picture chips catch up at each access. The sound side goes cycle by cycle, and each step of the main processor is run. The result is
    /// the same, and it takes much longer.
    pub fn set_exact(&mut self, on: bool) {
        self.waits.off = on;
        self.bus.sound.set_exact(on);
        self.bus.ppu.set_exact(on);
        self.bus.exact = on;
    }

    /// The main memory, for tests and tools.
    #[must_use]
    pub fn main_memory(&self) -> &[u8] {
        self.bus.main_memory()
    }
}
