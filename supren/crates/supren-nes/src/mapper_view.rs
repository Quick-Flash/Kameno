/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What a mapper type sees of the machine. A mapper that is a type owns its
//! registers and implements [`MapperHooks`]; each hook gets `&mut self` plus a
//! [`MapperView`] over everything else it may touch. Design:
//! `docs/emulators/nes-mappers.md`.

#[cfg(feature = "mapper-all")]
use crate::bus::BusHost;
use crate::mapper_state::MapperState;
#[cfg(feature = "mapper-all")]
use crate::nes::ApuExp;
use crate::nes::{
    Cartridge, Interrupts, Machine, Mapper, Ppu, PpuBankMap, PpuPatternBank, PrgBank, RomInfo,
};
use crate::nes_mapper::NES_STREAM_ERR_READ;
#[cfg(feature = "mapper-all")]
use crate::registers::PpuAddress;
use crate::registers::PpuMask;

/// The part of the PPU a mapper hook sees: its CHR and nametable bank maps,
/// and its mask and address registers, which a hook only reads.
pub(crate) struct PpuLink<'a> {
    pub banks: &'a mut PpuBankMap,
    pub mask: &'a PpuMask,
    #[cfg(feature = "mapper-all")]
    pub v: &'a PpuAddress,
}

/// What a mapper hook can reach outside the cartridge.
pub(crate) struct MapperLinks<'a> {
    pub irq: &'a mut Interrupts,
    pub ppu: &'a mut Ppu,
    #[cfg(feature = "mapper-all")]
    pub exp_audio: &'a mut ApuExp,
    /// The scanline being emulated.
    #[cfg(feature = "mapper-all")]
    pub scanline: u16,
}

impl MapperLinks<'_> {
    /// The same links, lent for one call.
    #[cfg(any(feature = "mapper-all", test))]
    #[inline(always)]
    pub(crate) fn reborrow(&mut self) -> MapperLinks<'_> {
        MapperLinks {
            irq: &mut *self.irq,
            ppu: &mut *self.ppu,
            #[cfg(feature = "mapper-all")]
            exp_audio: &mut *self.exp_audio,
            #[cfg(feature = "mapper-all")]
            scanline: self.scanline,
        }
    }
}

/// Everything a mapper hook can touch besides its own registers: the loaded
/// ROM's description, the PRG/CHR bank tables, the CPU's IRQ line and the PPU
/// and APU.
pub(crate) struct MapperView<'a> {
    pub rom: &'a RomInfo,
    /// Start of PRG and CHR storage on the bus.
    pub prg_base: u32,
    pub chr_base: u32,
    /// The host's PRG and CHR storage.
    #[cfg(feature = "mapper-all")]
    pub host: &'a dyn BusHost,
    /// The scanline being emulated.
    #[cfg(feature = "mapper-all")]
    pub scanline: u16,
    pub prg_offsets: &'a mut [u32; 4],
    pub chr_offsets: &'a mut [u32; 8],
    /// The CPU's IRQ line (`Interrupts::pending`).
    pub irq_pending: &'a mut u8,
    /// The PRG window's bank kinds; `fetch_base` is the CPU's instruction
    /// fetch cache, which a bank change invalidates.
    pub prg_banks: &'a mut [PrgBank; 4],
    pub fetch_base: &'a mut u16,
    /// CPU writes since the current instruction began.
    pub write_burst: u8,
    pub ppu: PpuLink<'a>,
    // The boards that use these (expansion audio, MMC5's CHR high bits) are
    // not in the firmware's mapper subset.
    #[cfg(feature = "mapper-all")]
    pub exp_audio: &'a mut ApuExp,
    /// `Mapper::mapper_chr_hi`.
    #[cfg(feature = "mapper-all")]
    pub chr_hi: &'a mut u8,
    /// `Mapper::mapper_audio`.
    #[cfg(feature = "mapper-all")]
    pub audio: &'a mut u8,
    /// `Mapper::cpu_clock_armed`: whether the CPU clocks the mapper; a mapper
    /// arms and disarms it as it needs them.
    pub cpu_clock: &'a mut bool,
}

impl<'a> Cartridge<'a> {
    /// Splits the cartridge into the active mapper's registers and a view of
    /// the rest, so a hook can borrow both.
    #[inline(always)]
    pub(crate) fn mapper_parts<'b>(
        &'b mut self,
        links: MapperLinks<'b>,
    ) -> (&'b mut MapperState, MapperView<'b>) {
        let Mapper {
            state,
            cpu_clock_armed,
            #[cfg(feature = "mapper-all")]
            mapper_chr_hi,
            #[cfg(feature = "mapper-all")]
            mapper_audio,
            ..
        } = &mut self.mapper;
        let view = MapperView {
            rom: &self.rom,
            prg_base: self.bus.prg_base,
            chr_base: self.bus.chr_base,
            #[cfg(feature = "mapper-all")]
            host: self.bus.host,
            #[cfg(feature = "mapper-all")]
            scanline: links.scanline,
            prg_offsets: &mut self.prg_offsets,
            chr_offsets: &mut self.chr_offsets,
            irq_pending: &mut links.irq.pending,
            prg_banks: &mut self.prg_banks,
            fetch_base: &mut self.fetch_base,
            write_burst: self.write_burst,
            ppu: PpuLink {
                banks: &mut links.ppu.banks,
                mask: &links.ppu.mask,
                #[cfg(feature = "mapper-all")]
                v: &links.ppu.v,
            },
            #[cfg(feature = "mapper-all")]
            exp_audio: links.exp_audio,
            #[cfg(feature = "mapper-all")]
            chr_hi: mapper_chr_hi,
            #[cfg(feature = "mapper-all")]
            audio: mapper_audio,
            cpu_clock: cpu_clock_armed,
        };
        (state, view)
    }
}

impl Cartridge<'_> {
    /// Runs the active mapper's `init` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[inline(never)]
    pub(crate) fn mapper_init(&mut self, links: MapperLinks<'_>) {
        let (state, mut view) = self.mapper_parts(links);
        state.init(&mut view)
    }

    /// Runs the active mapper's `vsync` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_vsync(&mut self, links: MapperLinks<'_>) {
        let (state, mut view) = self.mapper_parts(links);
        state.vsync(&mut view)
    }

    /// Runs the active mapper's `hsync` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[inline(never)]
    pub(crate) fn mapper_hsync(&mut self, links: MapperLinks<'_>) {
        let (state, mut view) = self.mapper_parts(links);
        state.hsync(&mut view)
    }

    /// Runs the active mapper's `state_reapply` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(test)]
    #[inline(never)]
    pub(crate) fn mapper_state_reapply(&mut self, links: MapperLinks<'_>) {
        let (state, mut view) = self.mapper_parts(links);
        state.state_reapply(&mut view)
    }

    /// Runs the active mapper's `write` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[inline(never)]
    pub(crate) fn mapper_write(&mut self, links: MapperLinks<'_>, address: u16, data: u8) {
        let (state, mut view) = self.mapper_parts(links);
        state.write(&mut view, address, data)
    }

    /// Runs the active mapper's `apu` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[inline(never)]
    pub(crate) fn mapper_apu(&mut self, links: MapperLinks<'_>, address: u16, data: u8) {
        let (state, mut view) = self.mapper_parts(links);
        state.apu(&mut view, address, data)
    }

    /// Runs the active mapper's `read_apu` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_read_apu(&mut self, links: MapperLinks<'_>, address: u16) -> u8 {
        let (state, mut view) = self.mapper_parts(links);
        state.read_apu(&mut view, address)
    }

    /// Runs the active mapper's `cpu_clock` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[inline(never)]
    pub(crate) fn mapper_cpu_clock(&mut self, links: MapperLinks<'_>, cycles: u16) {
        let (state, mut view) = self.mapper_parts(links);
        state.cpu_clock(&mut view, cycles)
    }

    /// Runs the active mapper's `render_screen` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_render_screen(&mut self, links: MapperLinks<'_>, mode: u8) {
        let (state, mut view) = self.mapper_parts(links);
        state.render_screen(&mut view, mode)
    }

    /// Runs the active mapper's `deinit` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(any(feature = "mapper-all", test))]
    #[inline(never)]
    pub(crate) fn mapper_deinit(&mut self, links: MapperLinks<'_>) {
        #[cfg(test)]
        crate::instance::tests::count_mapper_deinit();
        #[cfg(not(feature = "mapper-all"))]
        let _ = links;
        #[cfg(feature = "mapper-all")]
        {
            let (state, mut view) = self.mapper_parts(links);
            state.deinit(&mut view)
        }
    }

    /// Runs the active mapper's `io_write` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_io_write(&mut self, links: MapperLinks<'_>, address: u16, data: u8) {
        let (state, mut view) = self.mapper_parts(links);
        state.io_write(&mut view, address, data)
    }

    /// Runs the active mapper's `sram` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_sram(&mut self, links: MapperLinks<'_>, address: u16, data: u8) {
        let (state, mut view) = self.mapper_parts(links);
        state.sram(&mut view, address, data)
    }

    /// Runs the active mapper's `read_sram` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    #[cfg(feature = "mapper-all")]
    #[inline(never)]
    pub(crate) fn mapper_read_sram(&mut self, links: MapperLinks<'_>, address: u16) -> Option<u8> {
        let (state, mut view) = self.mapper_parts(links);
        state.read_sram(&mut view, address)
    }

    /// Runs the active mapper's `ppu` hook. Kept out of line: inlined, each
    /// hook site would carry a `match` over every mapper (`docs/ram-code.md`).
    // Runs on every tile fetch for boards that watch the PPU bus (MMC2/MMC4,
    // MMC3's A12); small enough for the NES RAM image.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".nes_ramfunc.hooks.ppu"))]
    #[inline(never)]
    pub(crate) fn mapper_ppu(&mut self, links: MapperLinks<'_>, address: u16) {
        let (state, mut view) = self.mapper_parts(links);
        state.ppu(&mut view, address)
    }
}

impl<'a> Machine<'a> {
    /// The cartridge and the rest of the machine its mapper hooks reach.
    #[inline(always)]
    fn mapper_links<'b>(&'b mut self) -> (&'b mut Cartridge<'a>, MapperLinks<'b>) {
        (
            &mut self.cart,
            MapperLinks {
                irq: &mut self.irq,
                ppu: &mut self.ppu,
                #[cfg(feature = "mapper-all")]
                exp_audio: &mut self.apu.exp_audio,
                #[cfg(feature = "mapper-all")]
                scanline: self.scanline,
            },
        )
    }

    #[inline(always)]
    pub(crate) fn mapper_init(&mut self) {
        let (cart, links) = self.mapper_links();
        cart.mapper_init(links)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    pub(crate) fn mapper_vsync(&mut self) {
        let (cart, links) = self.mapper_links();
        cart.mapper_vsync(links)
    }

    #[inline(always)]
    pub(crate) fn mapper_hsync(&mut self) {
        let (cart, links) = self.mapper_links();
        cart.mapper_hsync(links)
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_state_reapply(&mut self) {
        let (cart, links) = self.mapper_links();
        cart.mapper_state_reapply(links)
    }

    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    pub(crate) fn mapper_render_screen(&mut self, mode: u8) {
        let (cart, links) = self.mapper_links();
        cart.mapper_render_screen(links, mode)
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_write(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper_links();
        cart.mapper_write(links, address, data)
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_apu(&mut self, address: u16, data: u8) {
        let (cart, links) = self.mapper_links();
        cart.mapper_apu(links, address, data)
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_cpu_clock(&mut self, cycles: u16) {
        let (cart, links) = self.mapper_links();
        cart.mapper_cpu_clock(links, cycles)
    }

    #[cfg(test)]
    #[cfg(feature = "mapper-all")]
    #[inline(always)]
    pub(crate) fn mapper_read_sram(&mut self, address: u16) -> Option<u8> {
        let (cart, links) = self.mapper_links();
        cart.mapper_read_sram(links, address)
    }

    /// Selects and sets up the ROM's mapper.
    pub(crate) fn load_mapper(&mut self) -> i32 {
        let (cart, links) = self.mapper_links();
        crate::nes_mapper::nes_load_mapper(cart, links)
    }

    /// The active mapper's registers and a view of the rest.
    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_parts<'b>(&'b mut self) -> (&'b mut MapperState, MapperView<'b>) {
        let (cart, links) = self.mapper_links();
        cart.mapper_parts(links)
    }

    #[cfg(any(feature = "mapper-all", test))]
    #[inline(always)]
    pub(crate) fn mapper_deinit(&mut self) {
        let (cart, links) = self.mapper_links();
        cart.mapper_deinit(links)
    }

    #[cfg(test)]
    #[inline(always)]
    pub(crate) fn mapper_ppu(&mut self, address: u16) {
        let (cart, links) = self.mapper_links();
        cart.mapper_ppu(links, address)
    }
}

impl MapperView<'_> {
    #[inline]
    fn prgrom_8k_wrap(&self, mut src: u16) -> u16 {
        let total_8k = self.rom.prg_rom_size.wrapping_mul(2);
        if total_8k == 0 {
            return 0_u16;
        }
        src %= total_8k;
        src
    }

    pub(crate) fn load_prgrom_8k(&mut self, des: u8, mut src: u16) -> i32 {
        src = self.prgrom_8k_wrap(src);
        let offset = 8192_u32 * u32::from(src);
        let mapped = self.prg_base + offset;
        if self.prg_offsets[usize::from(des)] != mapped {
            *self.fetch_base = 0;
        }
        self.prg_offsets[usize::from(des)] = mapped;
        self.prg_banks[usize::from(des)] = PrgBank::Unmapped;
        crate::nes_mapper::NES_STREAM_OK
    }

    pub(crate) fn load_prgrom_16k(&mut self, des: u8, src: u16) -> i32 {
        self.load_prgrom_8k(des.wrapping_mul(2), src.wrapping_mul(2));
        self.load_prgrom_8k(
            des.wrapping_mul(2).wrapping_add(1),
            src.wrapping_mul(2).wrapping_add(1),
        );
        crate::nes_mapper::NES_STREAM_OK
    }

    pub(crate) fn load_prgrom_32k(&mut self, _des: u8, src: u16) -> i32 {
        let mut i: u8 = 0_u8;
        while i < 4 {
            self.load_prgrom_8k(i, src.wrapping_mul(4).wrapping_add(u16::from(i)));
            i = i.wrapping_add(1);
        }
        crate::nes_mapper::NES_STREAM_OK
    }

    pub(crate) fn load_chrrom_1k(&mut self, des: u8, mut src: u16) -> i32 {
        if self.rom.chr_rom_size != 0 {
            let total_1k = self.rom.chr_rom_size.wrapping_mul(8);
            if src >= total_1k {
                src %= total_1k;
            }
        } else {
            src = u16::from(des);
        }
        let offset = 1024_u32 * u32::from(src);
        self.chr_offsets[usize::from(des)] = self.chr_base + offset;
        self.ppu.banks.pattern[usize::from(des)] = PpuPatternBank::Delegated;
        crate::nes_mapper::NES_STREAM_OK
    }

    pub(crate) fn load_chrrom_4k(&mut self, des: u8, mut src: u16) -> i32 {
        if des >= 2 {
            return NES_STREAM_ERR_READ;
        }
        if self.rom.chr_rom_size != 0 {
            let total_4k = self.rom.chr_rom_size.wrapping_mul(2);
            if total_4k == 0 {
                return NES_STREAM_ERR_READ;
            }
            if src >= total_4k {
                src %= total_4k;
            }
        } else {
            src = u16::from(des);
        }
        let mut i: usize = 0_usize;
        while i < 4_usize {
            let slot = usize::from(des) * 4 + i;
            let offset = (u32::from(src) * 4 + i as u32) * 1024;
            // SAFETY: `des < 2` and `i < 4`, so `slot` is in both eight-entry
            // arrays. Keep guard behavior for invalid mapper requests without
            // adding bounds checks to this hot mapping loop.
            unsafe {
                *self.chr_offsets.get_unchecked_mut(slot) = self.chr_base + offset;
                *self.ppu.banks.pattern.get_unchecked_mut(slot) = PpuPatternBank::Delegated;
            }
            i = i.wrapping_add(1);
        }
        crate::nes_mapper::NES_STREAM_OK
    }

    pub(crate) fn load_chrrom_8k(&mut self, des: u8, mut src: u16) -> i32 {
        if self.rom.chr_rom_size != 0 {
            if src >= self.rom.chr_rom_size {
                src %= self.rom.chr_rom_size;
            }
        } else {
            src = u16::from(des);
        }
        let mut i: usize = 0_usize;
        while i < 8_usize {
            let slot = usize::from(des) + i;
            let offset = (u32::from(src) * 8 + i as u32) * 1024;
            self.chr_offsets[slot] = self.chr_base + offset;
            self.ppu.banks.pattern[slot] = PpuPatternBank::Delegated;
            i = i.wrapping_add(1);
        }
        crate::nes_mapper::NES_STREAM_OK
    }

    /// Sets the nametable mirroring (`NES_MIRROR_*`).
    #[inline]
    pub(crate) fn screen_mirrors(&mut self, mirror_type: u32) {
        crate::nes_ppu::nes_ppu_screen_mirrors_parts(self.rom, self.ppu.banks, mirror_type);
    }

    /// Writes the expansion audio chip the board carries.
    #[cfg(feature = "mapper-all")]
    #[inline]
    pub(crate) fn expansion_write(&mut self, address: u16, data: u8) {
        crate::nes_apu::nes_apu_expansion_write_state(*self.audio, self.exp_audio, address, data);
    }

    /// One byte of PRG ROM through the host, or `None` past the end of the
    /// PRG ROM.
    #[cfg(feature = "mapper-all")]
    pub(crate) fn prg_rom_byte(&self, offset: usize) -> Option<u8> {
        let total_len = usize::from(self.rom.prg_rom_size) * 16 * 1024;
        if offset >= total_len {
            return None;
        }
        Some(
            self.host
                .prg_read(self.prg_base.wrapping_add(offset as u32)),
        )
    }

    /// One byte of the PRG bank mapped at CPU window `bank` (0-3), or
    /// `None` when that window is not a readable ROM or buffer bank.
    #[cfg(feature = "mapper-all")]
    pub(crate) fn prg_bank_byte(&self, bank: usize, offset: usize) -> Option<u8> {
        crate::nes_cpu::nes_prg_bank_slice_parts(&self.prg_banks, &[], bank)?
            .get(offset)
            .copied()
    }

    /// Reads the expansion audio chip the board carries.
    #[cfg(feature = "mapper-all")]
    #[inline]
    pub(crate) fn expansion_read(&mut self, address: u16) -> u8 {
        crate::nes_apu::nes_apu_expansion_read_state(*self.audio, self.exp_audio, address)
    }

    /// Raises the CPU's IRQ line.
    #[cfg(feature = "mapper-all")]
    #[inline]
    pub(crate) fn irq(&mut self) {
        *self.irq_pending = 1_u8;
    }
}

/// The hooks a mapper type can implement; a slot a mapper doesn't use keeps
/// its no-op default. Dispatch is the generated enum (`MapperState`), never
/// `dyn`.
pub(crate) trait MapperHooks {
    /// Whether the board has memory at $6000-$7FFF it answers reads from
    /// itself (`read_sram`); otherwise the read goes to the cartridge's RAM.
    #[cfg(feature = "mapper-all")]
    const READS_SRAM: bool = false;

    fn init(&mut self, _v: &mut MapperView<'_>) {}
    #[cfg(feature = "mapper-all")]
    fn vsync(&mut self, _v: &mut MapperView<'_>) {}
    fn hsync(&mut self, _v: &mut MapperView<'_>) {}
    #[cfg(test)]
    fn state_reapply(&mut self, _v: &mut MapperView<'_>) {}
    fn write(&mut self, _v: &mut MapperView<'_>, _address: u16, _data: u8) {}
    fn apu(&mut self, _v: &mut MapperView<'_>, _address: u16, _data: u8) {}
    #[cfg(feature = "mapper-all")]
    fn read_apu(&mut self, _v: &mut MapperView<'_>, _address: u16) -> u8 {
        0
    }
    fn cpu_clock(&mut self, _v: &mut MapperView<'_>, _cycles: u16) {}
    #[cfg(feature = "mapper-all")]
    fn deinit(&mut self, _v: &mut MapperView<'_>) {}
    #[cfg(feature = "mapper-all")]
    fn io_write(&mut self, _v: &mut MapperView<'_>, _address: u16, _data: u8) {}
    #[cfg(feature = "mapper-all")]
    fn sram(&mut self, _v: &mut MapperView<'_>, _address: u16, _data: u8) {}
    #[cfg(feature = "mapper-all")]
    fn read_sram(&mut self, _v: &mut MapperView<'_>, _address: u16) -> u8 {
        0
    }
    fn ppu(&mut self, _v: &mut MapperView<'_>, _address: u16) {}
    #[cfg(feature = "mapper-all")]
    fn render_screen(&mut self, _v: &mut MapperView<'_>, _mode: u8) {}
}
