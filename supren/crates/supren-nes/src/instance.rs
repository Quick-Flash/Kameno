/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Allocation-free lifecycle for supported cartridge mappers.
use crate::{
    bus::{BusCallbacks, BusHost},
    cartridge::{self, CartridgeInfo, Region},
    nes::{self, FrameStepper, nes as NesContext},
    nes_apu, nes_cpu, nes_mapper, nes_ppu, nes_rom,
};
use core::{cell::RefCell, mem::MaybeUninit};

/// Cartridge storage and synchronous output belonging to one instance.
/// ROM offsets include the file header/trainer. RAM offsets start at zero.
/// Output slices are borrowed only for callback duration.
pub trait Host {
    /// ROM is immutable and resident lines can be copied without backing I/O.
    const ROM_PREFETCH: bool = false;
    /// Accept copied scanline jobs rather than generate pixels on the caller.
    const LINE_JOBS: bool = false;
    fn draw_line_job(&mut self, _y: u16, _job: &crate::output::LineJob) -> bool {
        false
    }
    /// As [`crate::bus::BusHost::line_job_slot`].
    fn line_job_slot(&mut self, _y: u16) -> Option<core::ptr::NonNull<crate::output::LineJob>> {
        None
    }
    /// As [`crate::bus::BusHost::commit_line_job`].
    fn commit_line_job(&mut self, _y: u16) {}

    fn rom_prefetch(&mut self, _offset: u32, _out: &mut [u8; 16]) -> bool {
        false
    }
    fn rom_len(&self) -> u32;
    fn rom_read(&mut self, offset: u32) -> u8;
    /// Fetch both pattern planes in original read order.
    fn rom_read_row(&mut self, offset: u32) -> u16 {
        u16::from(self.rom_read(offset)) | (u16::from(self.rom_read(offset + 8)) << 8)
    }
    fn prg_ram_len(&self) -> u32;
    fn prg_ram_read(&mut self, offset: u16) -> u8;
    fn prg_ram_write(&mut self, offset: u16, value: u8);
    fn chr_ram_len(&self) -> u32;
    fn chr_ram_read(&mut self, offset: u32) -> u8;
    fn chr_ram_write(&mut self, offset: u32, value: u8);
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8);
    fn audio(&mut self, samples: &[u8]);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatteryError {
    LengthMismatch {
        expected: usize,
        actual: usize,
    },
    ChunkTooLarge {
        actual: usize,
    },
    RangeOutOfBounds {
        offset: usize,
        len: usize,
        expected: usize,
    },
    /// The host is already borrowed; nothing in the core does that.
    HostBusy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InitError {
    Header(cartridge::HeaderError),
    UnsupportedMapper(u16),
    UnsupportedBoard,
    InsufficientRam,
    AlreadyInitialized,
}

pub struct HostContext<H> {
    host: RefCell<H>,
    info: core::cell::Cell<Option<CartridgeInfo>>,
    battery_dirty: core::cell::Cell<bool>,
}

impl<H> HostContext<H> {
    pub fn new(host: H) -> Self {
        Self {
            host: RefCell::new(host),
            info: core::cell::Cell::new(None),
            battery_dirty: core::cell::Cell::new(false),
        }
    }
}

impl<H: Host> BusHost for HostContext<H> {
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_supports_line_jobs")
    )]
    fn supports_line_jobs(&self) -> bool {
        H::LINE_JOBS
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_supports_prefetch")
    )]
    fn supports_prefetch(&self) -> bool {
        H::ROM_PREFETCH
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_prg_read")
    )]
    fn prg_read(&self, offset: u32) -> u8 {
        self.host.borrow_mut().rom_read(offset)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_ram_read")
    )]
    fn ram_read(&self, offset: u16) -> u8 {
        self.host.borrow_mut().prg_ram_read(offset)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_ram_write")
    )]
    fn ram_write(&self, offset: u16, value: u8) {
        self.host.borrow_mut().prg_ram_write(offset, value);
        if self
            .info
            .get()
            .is_some_and(|info| usize::from(offset) < info.prg_nvram_bytes)
        {
            self.battery_dirty.set(true);
        }
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_chr_read")
    )]
    fn chr_read(&self, offset: u32) -> u8 {
        let info = self.info.get().expect("cartridge info initialized");
        if info.chr_rom_bytes == 0 {
            self.host.borrow_mut().chr_ram_read(offset)
        } else {
            self.host.borrow_mut().rom_read(offset)
        }
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_chr_read_row")
    )]
    fn chr_read_row(&self, offset: u32) -> u16 {
        let info = self.info.get().expect("cartridge info initialized");
        if info.chr_rom_bytes == 0 {
            let mut host = self.host.borrow_mut();
            u16::from(host.chr_ram_read(offset)) | (u16::from(host.chr_ram_read(offset + 8)) << 8)
        } else {
            self.host.borrow_mut().rom_read_row(offset)
        }
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_chr_write")
    )]
    fn chr_write(&self, offset: u32, value: u8) {
        self.host.borrow_mut().chr_ram_write(offset, value);
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_prg_prefetch")
    )]
    fn prg_prefetch(&self, offset: u32, out: &mut [u8; 16]) -> bool {
        self.host.borrow_mut().rom_prefetch(offset, out)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_draw_line_job")
    )]
    fn draw_line_job(&self, y: u16, job: &crate::output::LineJob) -> bool {
        self.host.borrow_mut().draw_line_job(y, job)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_line_job_slot")
    )]
    fn line_job_slot(&self, y: u16) -> Option<core::ptr::NonNull<crate::output::LineJob>> {
        self.host.borrow_mut().line_job_slot(y)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_commit_line_job")
    )]
    fn commit_line_job(&self, y: u16) {
        self.host.borrow_mut().commit_line_job(y)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_draw_line")
    )]
    fn draw_line(&self, _core: &NesContext<'_>, y: u16, indices: &[u8; 256], mask: u8) {
        self.host.borrow_mut().draw_line(y, indices, mask)
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_audio")
    )]
    fn audio(&self, samples: &[u8]) {
        self.host.borrow_mut().audio(samples);
    }
}

/// Owns emulator state and borrows caller-owned host context. Host owns writable
/// cartridge backing; no ROM copy.
pub struct Nes<'a, H: Host> {
    core: NesContext<'a>,
    context: &'a HostContext<H>,
    stepper: FrameStepper,
}

/// Owns caller-provided storage and drops initialized instance in place.
pub struct NesStorage<'a, H: Host> {
    value: MaybeUninit<Nes<'a, H>>,
    initialized: bool,
}

impl<'a, H: Host> NesStorage<'a, H> {
    pub const fn new() -> Self {
        Self {
            value: MaybeUninit::uninit(),
            initialized: false,
        }
    }

    pub fn initialize<'slot>(
        &'slot mut self,
        context: &'a HostContext<H>,
    ) -> Result<&'slot mut Nes<'a, H>, InitError> {
        if self.initialized {
            return Err(InitError::AlreadyInitialized);
        }
        // SAFETY: `initialized` tracks whether value contains a live Nes. It is
        // false here and init_in_place leaves storage uninitialized on Err.
        let instance = unsafe { Nes::init_in_place(&mut self.value, context)? };
        self.initialized = true;
        Ok(instance)
    }

    /// Drop current machine and leave this storage ready for another initialize.
    pub fn deinitialize(&mut self) {
        if self.initialized {
            self.initialized = false;
            // SAFETY: initialized tracks the live value owned by this storage.
            unsafe { self.value.assume_init_drop() };
        }
    }

    /// Replace current machine, dropping it before validating the new cartridge.
    pub fn reinitialize<'slot>(
        &'slot mut self,
        context: &'a HostContext<H>,
    ) -> Result<&'slot mut Nes<'a, H>, InitError> {
        self.deinitialize();
        self.initialize(context)
    }
}

impl<H: Host> Drop for NesStorage<'_, H> {
    fn drop(&mut self) {
        self.deinitialize();
    }
}

impl<H: Host> Drop for Nes<'_, H> {
    fn drop(&mut self) {
        unsafe {
            if let Some(deinit) = self.core.nes_mapper.mapper_deinit.take() {
                deinit.call(&mut self.core);
            }
        }
    }
}

struct NesInitGuard<'a, H: Host> {
    instance: *mut Nes<'a, H>,
    armed: bool,
}

impl<H: Host> Drop for NesInitGuard<'_, H> {
    fn drop(&mut self) {
        if self.armed {
            // SAFETY: guard is created only after all Nes fields are initialized
            // and disarmed only after setup succeeds.
            unsafe { core::ptr::drop_in_place(self.instance) };
        }
    }
}

impl<'a, H: Host> Nes<'a, H> {
    /// Initialize caller-owned uninitialized storage without a large stack temporary.
    ///
    /// # Safety
    /// `slot` must not contain a live `Nes`. On error, slot contains no live
    /// value and may be initialized again. Prefer `NesStorage` when available.
    pub unsafe fn init_in_place<'slot>(
        slot: &'slot mut MaybeUninit<Self>,
        context: &'a HostContext<H>,
    ) -> Result<&'slot mut Self, InitError> {
        let mut host = context.host.borrow_mut();
        let mut header = [0u8; 16];
        if host.rom_len() < 16 {
            return Err(InitError::Header(cartridge::HeaderError::HeaderTooShort));
        }
        for (i, byte) in header.iter_mut().enumerate() {
            *byte = host.rom_read(i as u32);
        }
        let info = cartridge::parse(&header, host.rom_len() as usize).map_err(InitError::Header)?;
        Self::validate(&info, &host)?;
        context.info.set(Some(info));
        context.battery_dirty.set(false);
        let destination = slot.as_mut_ptr();
        // SAFETY: this function's contract requires fresh uninitialized storage.
        unsafe {
            nes::nes_init_in_place(core::ptr::addr_of_mut!((*destination).core));
            core::ptr::addr_of_mut!((*destination).context).write(context);
            core::ptr::addr_of_mut!((*destination).stepper).write(FrameStepper::new(0));
        }
        // SAFETY: every Nes field is initialized above.
        let instance = unsafe { &mut *destination };
        let mut guard = NesInitGuard {
            instance: destination,
            armed: true,
        };
        drop(host);
        // On Err or unwind, guard drops constructed state and any installed
        // mapper teardown. Storage is uninitialized again before returning.
        unsafe { Self::initialize(instance)? };
        guard.armed = false;
        Ok(instance)
    }

    fn validate(info: &CartridgeInfo, host: &H) -> Result<(), InitError> {
        if !mapper_enabled(info.mapper) {
            return Err(InitError::UnsupportedMapper(info.mapper));
        }
        let submapper_ok =
            info.submapper == 0 || matches!((info.mapper, info.submapper), (1, 5) | (2, 2));
        // Existing bank algorithms use 16 KiB PRG / 8 KiB CHR units; MMC3
        // stores counts in u16 after multiplication by two/eight respectively.
        // The host exposes one flat 8 KiB PRG window; mixed RAM kinds need a
        // board-specific split that this instance API does not model.
        if !submapper_ok
            || !info.prg_rom_bytes.is_multiple_of(16384)
            || !info.chr_rom_bytes.is_multiple_of(8192)
            || info.prg_rom_bytes / 16384 > 32767
            || info.chr_rom_bytes / 8192 > 8191
            || (info.mapper == 9 && info.prg_rom_bytes < 32768)
            || (info.prg_ram_bytes != 0 && info.prg_nvram_bytes != 0)
            || info.prg_ram_bytes.saturating_add(info.prg_nvram_bytes) > 8192
            || info.chr_ram_bytes.saturating_add(info.chr_nvram_bytes)
                > crate::cartridge::CHR_RAM_MAX
            || info.chr_nvram_bytes != 0
        {
            return Err(InitError::UnsupportedBoard);
        }
        // Preserve core's existing 8 KiB PRG window, including legacy iNES
        // compatibility RAM when header omits a capacity declaration; CHR RAM
        // is the board's (at least 8 KiB).
        let chr_ram = info.chr_ram_bytes.max(8192);
        if host.prg_ram_len() < 8192
            || (info.chr_rom_bytes == 0 && (host.chr_ram_len() as usize) < chr_ram)
        {
            return Err(InitError::InsufficientRam);
        }
        Ok(())
    }

    unsafe fn initialize(slot: &mut Self) -> Result<(), InitError> {
        unsafe {
            let context = slot.context;
            let core = &mut slot.core;
            let info = context.info.get().expect("cartridge info initialized");
            nes::nes_timing_set_ntsc(core);
            if info.region == Region::Pal {
                nes::nes_timing_set_pal(core);
            }
            core.owned_storage = true;
            core.bus = BusCallbacks {
                host: Some(context),
                prg_base: info.prg_rom_offset as u32,
                chr_base: if info.chr_rom_bytes == 0 {
                    0
                } else {
                    info.chr_rom_offset as u32
                },
            };
            core.nes_rom.prg_rom_size = (info.prg_rom_bytes / 16384) as u16;
            core.nes_rom.chr_rom_size = (info.chr_rom_bytes / 8192) as u16;
            core.nes_rom.mapper_number = info.mapper;
            core.nes_rom.mirroring_type = (info.mirroring == cartridge::Mirroring::Vertical) as u8;
            core.nes_rom.four_screen = info.four_screen as u8;
            core.nes_rom.save_ram = info.battery as u8;
            nes_cpu::nes_cpu_init(core);
            // Same PRG-then-CHR CRC as legacy lookup, fetched through paged Host.
            let mut crc = 0xffff_ffff;
            for (offset, len) in [
                (info.prg_rom_offset, info.prg_rom_bytes),
                (info.chr_rom_offset, info.chr_rom_bytes),
            ] {
                for i in 0..len {
                    let byte = context.host.borrow_mut().rom_read((offset + i) as u32);
                    crc = nes_rom::nes_crc32_update(crc, &[byte]);
                }
            }
            nes_rom::nes_romdb_apply(core, crc ^ 0xffff_ffff);
            let mapper = core.nes_rom.mapper_number;
            let mut info = info;
            info.mapper = mapper;
            info.region = if core.timing.frame_rate == 50 {
                Region::Pal
            } else {
                Region::Ntsc
            };
            context.info.set(Some(info));
            Self::validate(&info, &context.host.borrow())?;
            if !mapper_enabled(mapper) {
                return Err(InitError::UnsupportedMapper(mapper));
            }
            if mapper == 9 && info.prg_rom_bytes < 32768 {
                return Err(InitError::UnsupportedBoard);
            }
            nes_apu::nes_apu_init(core);
            nes_ppu::nes_ppu_init(core);
            if nes_mapper::nes_load_mapper(core) != 0 {
                return Err(InitError::UnsupportedMapper(mapper));
            }
            match mapper {
                _ => {}
            }
            if let Some(init) = core.nes_mapper.mapper_init {
                init.call(core);
            }
            nes_rom::nes_rom_apply_mirror_override(core);
            Self::apply_trainer(context);
            nes_cpu::nes_cpu_reset(core);
            Ok(())
        }
    }

    /// Execute through next visible line. True means frame finished, including blanking.
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.step_scanline")
    )]
    pub fn step_scanline(&mut self) -> bool {
        unsafe { nes::step_scanline(&mut self.core, &mut self.stepper) }
    }
    /// Finish current frame, or execute one complete frame when at boundary.
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.run_frame")
    )]
    pub fn run_frame(&mut self) {
        while !self.step_scanline() {}
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.set_buttons")
    )]
    pub fn set_buttons(&mut self, buttons: u16) {
        self.core.nes_cpu.joypad.buttons = crate::registers::ControllerButtons::from_bits(buttons);
    }
    /// Read-only trace access to the emulator core.
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.context")
    )]
    pub fn context(&self) -> &NesContext<'a> {
        &self.core
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host")
    )]
    pub fn host(&self) -> core::cell::Ref<'_, H> {
        self.context.host.borrow()
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.host_mut")
    )]
    pub fn host_mut(&mut self) -> core::cell::RefMut<'_, H> {
        self.context.host.borrow_mut()
    }
    /// Borrow disjoint fields for trace/output reporting between steps.
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.context_and_host")
    )]
    pub fn context_and_host(&mut self) -> (&NesContext<'a>, core::cell::RefMut<'_, H>) {
        (&self.core, self.context.host.borrow_mut())
    }
    #[cfg_attr(
        target_os = "none",
        unsafe(link_section = ".nes_ramfunc.instance.cartridge")
    )]
    pub fn cartridge(&self) -> CartridgeInfo {
        self.cartridge_info().expect("cartridge info initialized")
    }

    /// The loaded cartridge's header info; `None` only before init finishes.
    pub fn cartridge_info(&self) -> Option<CartridgeInfo> {
        self.context.info.get()
    }

    /// Number of raw PRG NVRAM bytes in conventional `.sav` data.
    pub fn battery_len(&self) -> usize {
        self.context
            .info
            .get()
            .map_or(0, |info| info.prg_nvram_bytes)
    }

    /// Whether emulation wrote battery-backed PRG RAM since last load/save mark.
    pub fn battery_dirty(&self) -> bool {
        self.context.battery_dirty.get()
    }

    /// Copy raw battery bytes out. Host convenience; firmware should use
    /// `save_battery_chunk` with its bounded sector buffer. Caller marks saved
    /// only after durable write.
    pub fn save_battery(&mut self, bytes: &mut [u8]) -> Result<(), BatteryError> {
        let expected = self
            .context
            .info
            .get()
            .expect("cartridge info initialized")
            .prg_nvram_bytes;
        if bytes.len() != expected {
            return Err(BatteryError::LengthMismatch {
                expected,
                actual: bytes.len(),
            });
        }
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = self.context.host.borrow_mut().prg_ram_read(offset as u16);
        }
        Ok(())
    }

    /// Copy one raw PRG NVRAM range. Firmware sector buffers must be at most 512 bytes.
    pub fn save_battery_chunk(
        &mut self,
        offset: usize,
        bytes: &mut [u8],
    ) -> Result<(), BatteryError> {
        Self::validate_battery_chunk(self.battery_len(), offset, bytes.len())?;
        let mut host = self
            .context
            .host
            .try_borrow_mut()
            .map_err(|_| BatteryError::HostBusy)?;
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = host.prg_ram_read((offset + index) as u16);
        }
        Ok(())
    }

    /// Load exact raw battery bytes. Host convenience; firmware should use
    /// `load_battery_chunk` and call `finish_battery_load` after every exact-size
    /// file chunk succeeds. A rejected length leaves PRG RAM and dirty state untouched.
    pub fn load_battery(&mut self, bytes: &[u8]) -> Result<(), BatteryError> {
        let expected = self
            .context
            .info
            .get()
            .expect("cartridge info initialized")
            .prg_nvram_bytes;
        if bytes.len() != expected {
            return Err(BatteryError::LengthMismatch {
                expected,
                actual: bytes.len(),
            });
        }
        for (offset, byte) in bytes.iter().copied().enumerate() {
            self.context
                .host
                .borrow_mut()
                .prg_ram_write(offset as u16, byte);
        }
        Self::finish_battery_load_inner(self.context);
        Ok(())
    }

    /// Load one raw PRG NVRAM range into an unpublished instance. Caller must
    /// drop instance if any file read fails, and finish only after validating
    /// exact file size and loading every chunk.
    pub fn load_battery_chunk(&mut self, offset: usize, bytes: &[u8]) -> Result<(), BatteryError> {
        Self::validate_battery_chunk(self.battery_len(), offset, bytes.len())?;
        let mut host = self
            .context
            .host
            .try_borrow_mut()
            .map_err(|_| BatteryError::HostBusy)?;
        for (index, byte) in bytes.iter().copied().enumerate() {
            host.prg_ram_write((offset + index) as u16, byte);
        }
        Ok(())
    }

    /// Complete chunked load after every file chunk read succeeds. Applies
    /// trainer after battery data, matching cartridge initialization order.
    pub fn finish_battery_load(&mut self) {
        Self::finish_battery_load_inner(self.context);
    }

    fn finish_battery_load_inner(context: &HostContext<H>) {
        Self::apply_trainer(context);
        let info = context.info.get().expect("cartridge info initialized");
        context
            .battery_dirty
            .set(info.trainer_offset.is_some() && info.prg_nvram_bytes > 0x1000);
    }

    fn validate_battery_chunk(
        expected: usize,
        offset: usize,
        len: usize,
    ) -> Result<(), BatteryError> {
        if len > 512 {
            return Err(BatteryError::ChunkTooLarge { actual: len });
        }
        match offset.checked_add(len) {
            Some(end) if end <= expected => Ok(()),
            _ => Err(BatteryError::RangeOutOfBounds {
                offset,
                len,
                expected,
            }),
        }
    }

    /// Call only after caller has durably written bytes from `save_battery`.
    pub fn mark_battery_saved(&mut self) {
        self.context.battery_dirty.set(false);
    }

    fn apply_trainer(context: &HostContext<H>) {
        if let Some(offset) = context
            .info
            .get()
            .expect("cartridge info initialized")
            .trainer_offset
        {
            for i in 0..512 {
                let value = context.host.borrow_mut().rom_read((offset + i) as u32);
                context
                    .host
                    .borrow_mut()
                    .prg_ram_write(0x1000 + i as u16, value);
            }
        }
    }
}

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.instance.mapper_enabled")
)]
fn mapper_enabled(mapper: u16) -> bool {
    match mapper {
        #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
        0 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
        1 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
        2 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
        3 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
        4 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
        7 => true,
        #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
        9 => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "mapper_tests.rs"]
mod mapper_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use core::cell::Cell;

    // Exercise Host::LINE_JOBS independently of legacy output callbacks.
    struct JobHost<const ACCEPT: bool>(crate::bench::BenchHost);

    impl<const ACCEPT: bool> Host for JobHost<ACCEPT> {
        const LINE_JOBS: bool = true;
        fn rom_len(&self) -> u32 {
            self.0.rom_len()
        }
        fn rom_read(&mut self, offset: u32) -> u8 {
            self.0.rom_read(offset)
        }
        fn prg_ram_len(&self) -> u32 {
            self.0.prg_ram_len()
        }
        fn prg_ram_read(&mut self, offset: u16) -> u8 {
            self.0.prg_ram_read(offset)
        }
        fn prg_ram_write(&mut self, offset: u16, value: u8) {
            self.0.prg_ram_write(offset, value);
        }
        fn chr_ram_len(&self) -> u32 {
            self.0.chr_ram_len()
        }
        fn chr_ram_read(&mut self, offset: u32) -> u8 {
            self.0.chr_ram_read(offset)
        }
        fn chr_ram_write(&mut self, offset: u32, value: u8) {
            self.0.chr_ram_write(offset, value);
        }
        fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
            self.0.draw_line(y, indices, mask);
        }
        fn draw_line_job(&mut self, y: u16, job: &crate::output::LineJob) -> bool {
            if ACCEPT {
                let mut indices = [0; 256];
                nes::render_line_job(job, &mut indices);
                self.0.draw_line(y, &indices, job.mask);
            }
            ACCEPT
        }
        fn audio(&mut self, samples: &[u8]) {
            self.0.audio(samples);
        }
    }

    fn compare_line_jobs<const ACCEPT: bool>() {
        use crate::bench::{BenchCase, BenchHost};
        for case in BenchCase::ALL {
            let indexed_host = HostContext::new(BenchHost::new(case));
            let job_host = HostContext::new(JobHost::<ACCEPT>(BenchHost::new(case)));
            let mut indexed_slot = NesStorage::new();
            let mut job_slot = NesStorage::new();
            let mut indexed = indexed_slot.initialize(&indexed_host).unwrap();
            let mut jobs = job_slot.initialize(&job_host).unwrap();
            jobs.core.nes_draw_data.fill(0xa5);
            for frame in 0..6 {
                // Bench ROM initializes uniform colors, which hide missing tiles.
                let palette = core::array::from_fn(|index| (index as u8 * 3 + 1) & 63);
                indexed.core.nes_ppu.palette_indexes = palette;
                jobs.core.nes_ppu.palette_indexes = palette;
                indexed.run_frame();
                jobs.run_frame();
                assert_eq!(
                    jobs.host().0.digest(),
                    indexed.host().digest(),
                    "{case:?} frame {frame}"
                );
                if ACCEPT {
                    assert_eq!(jobs.core.nes_draw_data, [0xa5; 256]);
                } else {
                    assert_eq!(jobs.core.nes_draw_data, indexed.core.nes_draw_data);
                }
                assert_eq!(jobs.host().0.lines, indexed.host().lines);
                assert_eq!(jobs.host().0.audio_hash, indexed.host().audio_hash);
                assert_eq!(jobs.context().nes_cpu.PC, indexed.context().nes_cpu.PC);
                assert_eq!(
                    jobs.context().nes_ppu.status.bits(),
                    indexed.context().nes_ppu.status.bits()
                );
            }
        }
    }

    #[test]
    fn host_line_jobs_match_indexed_output() {
        compare_line_jobs::<true>();
    }

    #[test]
    fn rejected_host_line_jobs_match_indexed_output() {
        compare_line_jobs::<false>();
    }

    struct TestHost<'a> {
        rom: &'a [u8],
        prg: [u8; 8192],
        chr: [u8; 8192],
        lines: usize,
        audio: usize,
        marker: u8,
        ram_limit: u32,
        rom_reads: usize,
        rom_row_reads: usize,
        panic_on_rom_read: Option<usize>,
        dropped: Option<&'a Cell<usize>>,
    }
    impl<'a> TestHost<'a> {
        fn new(rom: &'a [u8], marker: u8) -> Self {
            Self {
                rom,
                prg: [0; 8192],
                chr: [0; 8192],
                lines: 0,
                audio: 0,
                marker,
                ram_limit: 8192,
                rom_reads: 0,
                rom_row_reads: 0,
                panic_on_rom_read: None,
                dropped: None,
            }
        }
    }
    impl Drop for TestHost<'_> {
        fn drop(&mut self) {
            if let Some(count) = self.dropped {
                count.set(count.get() + 1);
            }
        }
    }
    impl Host for TestHost<'_> {
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn rom_read(&mut self, offset: u32) -> u8 {
            self.rom_reads += 1;
            if self.panic_on_rom_read == Some(self.rom_reads) {
                panic!("test host ROM read failure");
            }
            self.rom[offset as usize]
        }
        fn rom_read_row(&mut self, offset: u32) -> u16 {
            self.rom_row_reads += 1;
            u16::from(self.rom_read(offset)) | (u16::from(self.rom_read(offset + 8)) << 8)
        }
        fn prg_ram_len(&self) -> u32 {
            self.ram_limit
        }
        fn prg_ram_read(&mut self, offset: u16) -> u8 {
            self.prg[offset as usize]
        }
        fn prg_ram_write(&mut self, offset: u16, value: u8) {
            self.prg[offset as usize] = value;
        }
        fn chr_ram_len(&self) -> u32 {
            8192
        }
        fn chr_ram_read(&mut self, offset: u32) -> u8 {
            self.chr[offset as usize]
        }
        fn chr_ram_write(&mut self, offset: u32, value: u8) {
            self.chr[offset as usize] = value;
        }
        fn draw_line(&mut self, y: u16, _: &[u8; 256], _: u8) {
            assert_eq!(y as usize, self.lines % 240);
            self.lines += 1;
        }
        fn audio(&mut self, samples: &[u8]) {
            self.audio += samples.len();
        }
    }
    fn image(mapper: u16, chr_ram: bool) -> Vec<u8> {
        let mut rom = vec![0; 16 + 32768 + if chr_ram { 0 } else { 8192 }];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 2;
        rom[5] = (!chr_ram) as u8;
        rom[6] = (mapper as u8 & 15) << 4;
        rom[7] = mapper as u8 & 0xf0;
        rom[16..19].copy_from_slice(&[0x4c, 0, 0x80]);
        for bank in 0..4 {
            for vector in [0x1ffa, 0x1ffc, 0x1ffe] {
                rom[16 + bank * 8192 + vector + 1] = 0x80;
            }
        }
        rom
    }
    #[test]
    fn chr_rom_rows_use_host_row_reader() {
        let mut rom = image(0, false);
        let offset = 16 + 32768;
        rom[offset] = 0x18;
        rom[offset + 8] = 0x42;
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        let vm = slot.initialize(&context).unwrap();
        let before = vm.host().rom_row_reads;
        assert_eq!(context.chr_read_row(offset as u32), 0x4218);
        assert_eq!(vm.host().rom_row_reads, before + 1);
    }

    fn init_error(host: impl Host) -> Option<InitError> {
        let context = HostContext::new(host);
        let mut storage = NesStorage::new();
        storage.initialize(&context).err()
    }
    static DEINIT_CALLS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    pub(crate) unsafe fn count_mapper_deinit(_core: &mut NesContext<'_>) {
        DEINIT_CALLS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
    #[test]
    fn selected_mappers_initialize_run_and_drop() {
        for mapper in [0, 1, 2, 3, 4, 7, 9] {
            if !mapper_enabled(mapper) {
                continue;
            }
            let rom = image(mapper, false);
            let drops = Cell::new(0);
            let mut host = TestHost::new(&rom, mapper as u8);
            host.dropped = Some(&drops);
            let context = HostContext::new(host);
            let mut slot = NesStorage::new();
            {
                let mut vm = slot.initialize(&context).unwrap();
                assert!(vm.context().loaded_rom().is_empty());
                assert_eq!(vm.context().nes_rom.chr_ram, [0; 0x2000]);
                assert_eq!(vm.context().nes_rom.sram, [0; 0x2000]);
                vm.run_frame();
                assert_eq!(vm.host().lines, 240);
                assert_eq!(vm.host().audio, 735);
                assert_eq!(vm.host().marker, mapper as u8);
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                if mapper == 4 {
                    let core = &mut vm.core;
                    unsafe { core.nes_mapper.mapper_apu.unwrap().call(core, 0x5010, 0x8c) };
                    // SAFETY: mapper 4 is loaded.
                    let state = unsafe { core.nes_mapper.state.mapper4_ref() };
                    assert_eq!(state.prot_ram_enabled, 1);
                }
            }
            drop(slot);
            // VM borrows its host; only the caller-owned context drops it.
            assert_eq!(drops.get(), 0);
            drop(context);
            assert_eq!(drops.get(), 1);
        }
    }
    #[test]
    fn two_owned_instances_keep_host_memory_and_partial_frame_separate() {
        if !mapper_enabled(0) {
            return;
        }
        let rom = image(0, true);
        let first_context = HostContext::new(TestHost::new(&rom, 1));
        let second_context = HostContext::new(TestHost::new(&rom, 2));
        let mut first = NesStorage::new();
        let mut second = NesStorage::new();
        {
            let mut a = first.initialize(&first_context).unwrap();
            let mut b = second.initialize(&second_context).unwrap();
            a.host_mut().prg_ram_write(7, 0x42);
            a.host_mut().chr_ram_write(9, 0xa5);
            for _ in 0..17 {
                assert!(!a.step_scanline());
            }
            b.run_frame();
            a.run_frame();
            assert_eq!(a.host().lines, 240);
            assert_eq!(b.host().lines, 240);
            assert_eq!(a.host().prg[7], 0x42);
            assert_eq!(b.host().prg[7], 0);
            assert_eq!(a.host().chr[9], 0xa5);
            assert_eq!(b.host().chr[9], 0);
        }
    }
    #[test]
    fn rejected_initialization_consumes_host_once() {
        let rom = image(255, false);
        let drops = Cell::new(0);
        let mut host = TestHost::new(&rom, 0);
        host.dropped = Some(&drops);
        let error = init_error(host);
        assert_eq!(error, Some(InitError::UnsupportedMapper(255)));
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn storage_requires_explicit_reinitialize_and_resets_machine_state() {
        if !mapper_enabled(0) {
            return;
        }
        let rom = image(0, true);
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut storage = NesStorage::new();
        {
            let vm = storage.initialize(&context).unwrap();
            vm.set_buttons(0xffff);
            assert_eq!(vm.context().nes_cpu.joypad.buttons.bits(), 0xffff);
        }
        assert_eq!(
            storage.initialize(&context).err(),
            Some(InitError::AlreadyInitialized)
        );
        {
            let vm = storage.reinitialize(&context).unwrap();
            assert_eq!(vm.context().nes_cpu.joypad.buttons.bits(), 0);
        }
        storage.deinitialize();
        storage.deinitialize();
        assert!(!storage.initialized);
    }

    #[test]
    fn partial_initialization_unwinds_and_allows_retry() {
        use std::panic::{AssertUnwindSafe, catch_unwind};

        DEINIT_CALLS.store(0, core::sync::atomic::Ordering::Relaxed);
        let rom = image(0, false);
        let drops = Cell::new(0);
        let mut host = TestHost::new(&rom, 0);
        host.dropped = Some(&drops);
        host.panic_on_rom_read = Some(16 + 32);
        let context = HostContext::new(host);
        let mut storage = NesStorage::new();

        let failed = catch_unwind(AssertUnwindSafe(|| {
            let _ = storage.initialize(&context);
        }));
        assert!(failed.is_err(), "ROM read panic did not trigger");
        assert!(!storage.initialized);

        context.host.borrow_mut().panic_on_rom_read = None;
        {
            let vm = storage.initialize(&context).unwrap();
            assert_eq!(vm.cartridge().mapper, 0);
            vm.core.nes_mapper.mapper_deinit = Some(crate::hooks::DeinitHook::TestCount);
        }
        storage.deinitialize();
        storage.deinitialize();
        drop(storage);
        assert_eq!(DEINIT_CALLS.load(core::sync::atomic::Ordering::Relaxed), 1);
        assert_eq!(drops.get(), 0);
        drop(context);
        assert_eq!(drops.get(), 1);
    }
    #[test]
    fn trainer_and_ram_capacity_are_checked_before_running() {
        if !mapper_enabled(0) {
            return;
        }
        let original = image(0, false);
        let mut rom = Vec::with_capacity(original.len() + 512);
        rom.extend_from_slice(&original[..16]);
        rom[6] |= 4;
        rom.extend((0..512).map(|i| i as u8));
        rom.extend_from_slice(&original[16..]);
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        {
            let vm = slot.initialize(&context).unwrap();
            assert!(core::ptr::eq(vm.context, &context));
            for i in 0..512 {
                assert_eq!(vm.host().prg[0x1000 + i], i as u8);
            }
        }
        let mut host = TestHost::new(&rom, 0);
        host.ram_limit = 0;
        assert_eq!(init_error(host), Some(InitError::InsufficientRam));
        // Firmware capacity is the NES session's storage in games/src/nes/live.rs.
        // Host mapper-all state embeds RAM for every mapper, unlike firmware's feature set.
    }

    #[test]
    fn battery_round_trip_checks_lengths_and_tracks_dirty_state() {
        if !mapper_enabled(0) {
            return;
        }
        let mut rom = image(0, false);
        rom[6] |= 2;
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        {
            let mut vm = slot.initialize(&context).unwrap();
            assert_eq!(vm.battery_len(), 8192);
            assert!(!vm.battery_dirty());
            for offset in 0..8192u16 {
                vm.host_mut().prg_ram_write(offset, offset as u8 ^ 0xa5);
            }
            let mut saved = [0; 8192];
            vm.save_battery(&mut saved).unwrap();

            for offset in 0..8192u16 {
                vm.host_mut().prg_ram_write(offset, 0);
            }
            vm.load_battery(&saved).unwrap();
            assert!(!vm.battery_dirty());
            assert_eq!(vm.host().prg, saved);

            let before = vm.host().prg;
            let too_short = [0x33; 8191];
            assert_eq!(
                vm.load_battery(&too_short),
                Err(BatteryError::LengthMismatch {
                    expected: 8192,
                    actual: 8191
                })
            );
            assert_eq!(vm.host().prg, before);
            let too_long = [0x44; 8193];
            assert_eq!(
                vm.load_battery(&too_long),
                Err(BatteryError::LengthMismatch {
                    expected: 8192,
                    actual: 8193
                })
            );
            assert_eq!(vm.host().prg, before);

            BusHost::ram_write(&context, 23, 0);
            assert!(vm.battery_dirty());
            assert_eq!(
                vm.load_battery(&too_short),
                Err(BatteryError::LengthMismatch {
                    expected: 8192,
                    actual: 8191
                })
            );
            assert!(vm.battery_dirty());
            BusHost::ram_write(&context, 42, 0x7c);
            assert!(vm.battery_dirty());
            vm.save_battery(&mut saved).unwrap();
            assert_eq!(saved[42], 0x7c);
            vm.mark_battery_saved();
            assert!(!vm.battery_dirty());
        }
    }

    #[test]
    fn battery_chunks_round_trip_with_bounded_buffer() {
        if !mapper_enabled(0) {
            return;
        }
        let mut rom = image(0, false);
        rom[6] |= 2;
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        {
            let mut vm = slot.initialize(&context).unwrap();
            for offset in 0..8192u16 {
                vm.host_mut().prg_ram_write(offset, offset as u8 ^ 0x5a);
            }
            let mut stored = [0; 8192];
            let mut chunk = [0; 512];
            let chunk_len = chunk.len();
            for offset in (0..8192).step_by(chunk_len) {
                vm.save_battery_chunk(offset, &mut chunk).unwrap();
                stored[offset..offset + chunk_len].copy_from_slice(&chunk);
            }

            vm.host_mut().prg = [0; 8192];
            for offset in (0..8192).step_by(chunk_len) {
                chunk.copy_from_slice(&stored[offset..offset + chunk_len]);
                vm.load_battery_chunk(offset, &chunk).unwrap();
            }
            vm.finish_battery_load();
            assert_eq!(vm.host().prg, stored);

            let oversized = [0; 513];
            assert_eq!(
                vm.load_battery_chunk(0, &oversized),
                Err(BatteryError::ChunkTooLarge { actual: 513 })
            );
            let one = [0x99];
            assert_eq!(
                vm.load_battery_chunk(8192, &one),
                Err(BatteryError::RangeOutOfBounds {
                    offset: 8192,
                    len: 1,
                    expected: 8192
                })
            );
            assert_eq!(vm.host().prg, stored);
        }
    }

    #[test]
    fn battery_load_applies_trainer_after_saved_ram() {
        if !mapper_enabled(0) {
            return;
        }
        let original = image(0, false);
        let mut rom = Vec::with_capacity(original.len() + 512);
        rom.extend_from_slice(&original[..16]);
        rom[6] |= 0x06;
        rom.extend((0..512).map(|i| (i as u8).wrapping_add(1)));
        rom.extend_from_slice(&original[16..]);
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        {
            let mut vm = slot.initialize(&context).unwrap();
            let saved = [0x44; 8192];
            vm.load_battery(&saved).unwrap();
            assert_eq!(vm.host().prg[0x0fff], 0x44);
            for i in 0..512 {
                assert_eq!(vm.host().prg[0x1000 + i], (i as u8).wrapping_add(1));
            }
            assert!(vm.battery_dirty());
        }
    }

    #[test]
    fn mixed_volatile_and_battery_prg_ram_layout_is_rejected() {
        if !mapper_enabled(0) {
            return;
        }
        let mut rom = image(0, false);
        rom[7] = 0x08;
        rom[10] = 0x11;
        let info = cartridge::parse(&rom[..16], rom.len()).unwrap();
        assert_eq!(info.prg_ram_bytes, 128);
        assert_eq!(info.prg_nvram_bytes, 128);

        assert_eq!(
            init_error(TestHost::new(&rom, 0)),
            Some(InitError::UnsupportedBoard)
        );
    }

    #[test]
    fn disabled_mapper_and_unknown_submapper_are_rejected() {
        let mut rom = image(2, false);
        if mapper_enabled(2) {
            rom[7] |= 8;
            rom[8] = 3 << 4;
            assert_eq!(
                init_error(TestHost::new(&rom, 0)),
                Some(InitError::UnsupportedBoard)
            );
        }
        for mapper in [0, 1, 2, 3, 4, 7, 9] {
            if mapper_enabled(mapper) {
                continue;
            }
            let rom = image(mapper, false);
            assert_eq!(
                init_error(TestHost::new(&rom, 0)),
                Some(InitError::UnsupportedMapper(mapper))
            );
        }
    }
    #[test]
    fn pal_ten_frames_execute_hardware_cycle_budget_and_audio_count() {
        if !mapper_enabled(0) {
            return;
        }
        let mut rom = image(0, false);
        rom[9] = 1;
        let context = HostContext::new(TestHost::new(&rom, 0));
        let mut slot = NesStorage::new();
        {
            let mut vm = slot.initialize(&context).unwrap();
            assert_eq!(vm.cartridge().region, Region::Pal);
            let initial_cycles = vm.context().nes_cpu.cycles as usize;
            vm.host_mut().rom_reads = 0;
            for _ in 0..10 {
                vm.run_frame();
            }
            // JMP $8000 consumes exactly three PRG reads and three CPU cycles.
            // Hardware PAL budget: 10 * 312 * 341 / (16/5) = 332475 cycles.
            assert_eq!(
                vm.host().rom_reads + initial_cycles,
                332475 + vm.context().nes_cpu.cycles as usize
            );
            assert_eq!(vm.host().lines, 2400);
            assert_eq!(vm.host().audio, 8820);
            assert_eq!(vm.stepper.dot_remainder, 0);
        }
    }
}
