/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Battery saves and save states.
//!
//! Both formats are explicit little-endian fields, never memory images:
//!
//! ```text
//! magic[4] version:u16 rom_id[23] payload... fnv1a64:u64
//! ```
//!
//! `rom_id` is the header title, header checksum, global checksum and image
//! length, so a save only loads into the cartridge that wrote it. The trailing
//! FNV-1a-64 covers every preceding byte.
//!
//! Saving streams through a [`StateSink`], so a file service can write in
//! bounded chunks. Loading takes the complete image and checks length, magic,
//! version, ROM identity, checksum and every enum/bool field before anything in
//! the machine changes; a rejected load leaves the machine untouched.
//!
//! Every public call happens between `step`/`run_frame` calls, which are
//! instruction boundaries, so a snapshot always describes a coherent machine.
//! Host-side output (frame buffers, queued audio) is not machine state: after a
//! load the host should drop queued audio and wait for the next drawn frame.

use crate::apu::{
    Apu, Channel, FrequencySweep, LengthCounter, NoiseChannel, SquareChannel, VolumeEnvelope,
    WaveChannel,
};
use crate::core::{
    Cartridge, CgbState, CoreFlags, Counters, DirectIo, DisplayState, Gb, Host, Mbc, Registers,
};

const STATE_MAGIC: [u8; 4] = *b"SGBS";
const BATTERY_MAGIC: [u8; 4] = *b"SGBB";
/// Save-state format version. Loads reject any other version.
pub const STATE_VERSION: u16 = 2;
/// Battery-save format version. Loads reject any other version.
pub const BATTERY_VERSION: u16 = 1;
const ROM_ID_LEN: usize = 23;
const HEADER_LEN: usize = 4 + 2 + ROM_ID_LEN;
const CHECKSUM_LEN: usize = 8;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Destination for a streamed save. A failed write aborts the save.
pub trait StateSink {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError>;
}

/// Returned by a [`StateSink`] that could not store bytes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SinkError;

/// Why a save or load did not complete.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    /// The sink reported a write failure; the save is incomplete.
    Write,
    /// The image is not exactly the expected length.
    Length,
    /// Not a save of this kind.
    Magic,
    /// Written by an unsupported format version.
    Version,
    /// Written for a different cartridge.
    RomMismatch,
    /// Corrupted: the trailing checksum does not match.
    Checksum,
    /// A field holds a value the machine cannot represent.
    InvalidField,
}

/// A [`StateSink`] over a caller-owned buffer, for bounded saves.
pub struct SliceSink<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> SliceSink<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        SliceSink { buf, len: 0 }
    }

    /// Bytes written so far.
    pub fn written(&self) -> usize {
        self.len
    }
}

impl StateSink for SliceSink<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
        let end = self.len + bytes.len();
        let dest = self.buf.get_mut(self.len..end).ok_or(SinkError)?;
        dest.copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }
    hash
}

/// One pass over the fields: writing, checking, or loading.
trait Codec {
    /// Whether values decoded by `raw` are stored back into fields.
    const STORES: bool;
    /// Encodes or decodes a scalar through a temporary buffer.
    fn raw(&mut self, value: &mut [u8]);
    /// Encodes or decodes a field array in place. The checker only skips it.
    fn block(&mut self, field: &mut [u8]);
    /// Records a decoded value the machine cannot represent.
    fn invalid(&mut self) {}
}

struct Writer<'a, S> {
    sink: &'a mut S,
    hash: u64,
    failed: bool,
}

impl<S: StateSink> Writer<'_, S> {
    fn emit(&mut self, bytes: &[u8]) {
        if self.failed {
            return;
        }
        self.hash = fnv(self.hash, bytes);
        if self.sink.write(bytes).is_err() {
            self.failed = true;
        }
    }
}

impl<S: StateSink> Codec for Writer<'_, S> {
    const STORES: bool = false;
    fn raw(&mut self, value: &mut [u8]) {
        self.emit(value);
    }
    fn block(&mut self, field: &mut [u8]) {
        self.emit(field);
    }
}

/// Counts bytes; used to size saves.
struct Counter(usize);

impl StateSink for Counter {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
        self.0 += bytes.len();
        Ok(())
    }
}

/// Decodes a payload whose length has already been checked.
struct Reader<'a> {
    data: &'a [u8],
}

impl Reader<'_> {
    fn take(&mut self, len: usize) -> &[u8] {
        let (head, rest) = self.data.split_at(len.min(self.data.len()));
        self.data = rest;
        head
    }
}

impl Codec for Reader<'_> {
    const STORES: bool = true;
    fn raw(&mut self, value: &mut [u8]) {
        let src = self.take(value.len());
        value[..src.len()].copy_from_slice(src);
    }
    fn block(&mut self, field: &mut [u8]) {
        self.raw(field);
    }
}

/// Decodes a payload without storing anything, recording invalid values.
struct Checker<'a> {
    reader: Reader<'a>,
    invalid: bool,
}

impl Codec for Checker<'_> {
    const STORES: bool = false;
    fn raw(&mut self, value: &mut [u8]) {
        self.reader.raw(value);
    }
    fn block(&mut self, field: &mut [u8]) {
        self.reader.take(field.len());
    }
    fn invalid(&mut self) {
        self.invalid = true;
    }
}

fn u8_field<C: Codec>(c: &mut C, value: &mut u8) {
    let mut bytes = [*value];
    c.raw(&mut bytes);
    if C::STORES {
        *value = bytes[0];
    }
}

fn bounded_u8_field<C: Codec>(c: &mut C, value: &mut u8, max: u8) {
    let mut bytes = [*value];
    c.raw(&mut bytes);
    if bytes[0] > max {
        c.invalid();
    }
    if C::STORES {
        *value = bytes[0];
    }
}

fn u16_field<C: Codec>(c: &mut C, value: &mut u16) {
    let mut bytes = value.to_le_bytes();
    c.raw(&mut bytes);
    if C::STORES {
        *value = u16::from_le_bytes(bytes);
    }
}

fn u32_field<C: Codec>(c: &mut C, value: &mut u32) {
    let mut bytes = value.to_le_bytes();
    c.raw(&mut bytes);
    if C::STORES {
        *value = u32::from_le_bytes(bytes);
    }
}

fn i32_field<C: Codec>(c: &mut C, value: &mut i32) {
    let mut bytes = value.to_le_bytes();
    c.raw(&mut bytes);
    if C::STORES {
        *value = i32::from_le_bytes(bytes);
    }
}

fn bool_field<C: Codec>(c: &mut C, value: &mut bool) {
    let mut bytes = [u8::from(*value)];
    c.raw(&mut bytes);
    if bytes[0] > 1 {
        c.invalid();
    }
    if C::STORES {
        *value = bytes[0] == 1;
    }
}

fn mbc_field<C: Codec>(c: &mut C, value: &mut Mbc) {
    let mut bytes = [match *value {
        Mbc::RomOnly => 0,
        Mbc::Mbc1 => 1,
        Mbc::Mbc2 => 2,
        Mbc::Mbc3 => 3,
        Mbc::Mbc5 => 4,
    }];
    c.raw(&mut bytes);
    let decoded = match bytes[0] {
        0 => Mbc::RomOnly,
        1 => Mbc::Mbc1,
        2 => Mbc::Mbc2,
        3 => Mbc::Mbc3,
        4 => Mbc::Mbc5,
        _ => {
            c.invalid();
            return;
        }
    };
    if C::STORES {
        *value = decoded;
    }
}

/// Every field of the machine, in format order. The destructuring patterns list
/// every field without `..`, so adding a field to any of these structs fails to
/// compile until the save format handles it.
fn visit_machine<H, C: Codec>(gb: &mut Gb<H>, c: &mut C) {
    let Gb {
        host: _,
        flags,
        cart,
        cpu_reg,
        counter,
        wram,
        vram,
        oam,
        io,
        display,
        cgb,
        direct,
        apu,
    } = gb;

    let CoreFlags {
        gb_halt,
        gb_ime,
        gb_frame,
        lcd_blank,
        cpu_locked,
    } = flags;
    let Cartridge {
        mbc,
        has_ram,
        rom_bank_mask,
        ram_banks,
        rom_bank_reg,
        ram_bank_reg,
        ram_enabled,
        mode_select,
        is_mbc3,
        rtc_latched,
        rtc_real,
    } = cart;
    // The format keeps the MBC3 flag with the core flags.
    for value in [gb_halt, gb_ime, gb_frame, lcd_blank, is_mbc3, cpu_locked] {
        bool_field(c, value);
    }

    mbc_field(c, mbc);
    bool_field(c, has_ram);
    u16_field(c, rom_bank_mask);
    u8_field(c, ram_banks);
    u16_field(c, rom_bank_reg);
    u8_field(c, ram_bank_reg);
    bool_field(c, ram_enabled);
    bool_field(c, mode_select);
    c.block(rtc_latched);
    c.block(rtc_real);

    let Registers {
        f,
        a,
        bc,
        de,
        hl,
        sp,
        pc,
    } = cpu_reg;
    u8_field(c, f);
    u8_field(c, a);
    for value in [bc, de, hl, sp, pc] {
        u16_field(c, value);
    }

    let Counters {
        lcd_count,
        div_count,
        tima_count,
        tima_reload_delay,
        tima_reload_cycle,
        ime_enable_delay,
        stop_requested,
        stop_state,
        speed_switch_remaining,
        cpu_bus_timing,
        cpu_bus_cycles,
        cpu_timer_cycles,
        oam_dma_active,
        oam_dma_source,
        oam_dma_pending_source,
        oam_dma_delay,
        oam_dma_restart_delay,
        oam_dma_cycle,
        oam_dma_bus_read,
        oam_dma_index,
        serial_count,
        rtc_count,
        lcd_off_count,
        quiet_cycles,
        quiet_pending,
    } = counter;
    // Derived from the other fields; not saved (saves flush pending cycles
    // first). Restored machines take the full path once, which recomputes it.
    if C::STORES {
        *quiet_cycles = 0;
        *quiet_pending = 0;
    }
    for value in [lcd_count, div_count, tima_count] {
        u32_field(c, value);
    }
    for value in [tima_reload_delay, tima_reload_cycle, ime_enable_delay] {
        u8_field(c, value);
    }
    bool_field(c, stop_requested);
    u8_field(c, stop_state);
    u32_field(c, speed_switch_remaining);
    u8_field(c, cpu_bus_timing);
    u32_field(c, cpu_bus_cycles);
    u32_field(c, cpu_timer_cycles);
    bool_field(c, oam_dma_active);
    for value in [
        oam_dma_source,
        oam_dma_pending_source,
        oam_dma_delay,
        oam_dma_restart_delay,
        oam_dma_cycle,
        oam_dma_bus_read,
    ] {
        u8_field(c, value);
    }
    for value in [oam_dma_index, serial_count, rtc_count, lcd_off_count] {
        u32_field(c, value);
    }

    c.block(wram);
    c.block(vram);
    c.block(oam);
    // The I/O window and HRAM, 256 bytes in address order. Addresses the core
    // doesn't store (APU, CGB, unused) are written as zero and ignored on load.
    // `Io::reg_mut` is the only decode, so a new register must be added there.
    for offset in 0..=255u8 {
        match io.reg_mut(offset) {
            Some(value) => u8_field(c, value),
            None => u8_field(c, &mut 0),
        }
    }

    let DisplayState {
        bg_palette,
        sp_palette,
        window_clear,
        window_y,
        frame_skip_count,
        interlace_count,
    } = display;
    c.block(bg_palette);
    c.block(sp_palette);
    u8_field(c, window_clear);
    u8_field(c, window_y);
    bool_field(c, frame_skip_count);
    bool_field(c, interlace_count);

    let CgbState {
        cgb_mode,
        double_speed,
        double_speed_prep,
        wram_bank,
        wram_bank_offset,
        vram_bank,
        vram_bank_offset,
        fix_palette,
        oam_palette,
        bg_palette,
        oam_palette_id,
        bg_palette_id,
        oam_palette_inc,
        bg_palette_inc,
        dma_active,
        dma_mode,
        dma_size,
        dma_source,
        dma_dest,
    } = cgb;
    bool_field(c, cgb_mode);
    u8_field(c, double_speed);
    bool_field(c, double_speed_prep);
    u8_field(c, wram_bank);
    u16_field(c, wram_bank_offset);
    u8_field(c, vram_bank);
    u16_field(c, vram_bank_offset);
    for value in fix_palette.iter_mut() {
        u16_field(c, value);
    }
    c.block(oam_palette);
    c.block(bg_palette);
    u8_field(c, oam_palette_id);
    u8_field(c, bg_palette_id);
    bool_field(c, oam_palette_inc);
    bool_field(c, bg_palette_inc);
    bool_field(c, dma_active);
    bool_field(c, dma_mode);
    u8_field(c, dma_size);
    u16_field(c, dma_source);
    u16_field(c, dma_dest);

    let DirectIo {
        interlace,
        frame_skip,
        joypad,
    } = direct;
    bool_field(c, interlace);
    bool_field(c, frame_skip);
    u8_field(c, joypad);

    let Apu {
        channels,
        volume_left,
        volume_right,
        audio_mem,
        frame_step,
        cgb_mode,
    } = apu;
    bounded_u8_field(c, frame_step, 7);
    bool_field(c, cgb_mode);
    for channel in channels.iter_mut() {
        visit_channel(channel, c);
    }
    i32_field(c, volume_left);
    i32_field(c, volume_right);
    c.block(audio_mem);
}

fn visit_channel<C: Codec>(channel: &mut Channel, c: &mut C) {
    let Channel {
        enabled,
        powered,
        on_left,
        on_right,
        volume,
        volume_init,
        freq,
        freq_counter,
        freq_inc,
        val,
        len,
        env,
        sweep,
        square,
        wave,
        noise,
    } = channel;
    for value in [enabled, powered, on_left, on_right] {
        bool_field(c, value);
    }
    u8_field(c, volume);
    u8_field(c, volume_init);
    u16_field(c, freq);
    u32_field(c, freq_counter);
    u32_field(c, freq_inc);
    i32_field(c, val);

    let LengthCounter { enabled, counter } = len;
    bool_field(c, enabled);
    u32_field(c, counter);

    let VolumeEnvelope {
        step,
        up,
        counter,
        inc,
    } = env;
    u8_field(c, step);
    bool_field(c, up);
    u32_field(c, counter);
    u32_field(c, inc);

    let FrequencySweep {
        rate,
        shift,
        down,
        freq,
        counter,
        enabled,
        negate_used,
    } = sweep;
    u8_field(c, rate);
    u8_field(c, shift);
    bool_field(c, down);
    u16_field(c, freq);
    u32_field(c, counter);
    bool_field(c, enabled);
    bool_field(c, negate_used);

    let SquareChannel { duty, duty_counter } = square;
    u8_field(c, duty);
    u8_field(c, duty_counter);

    let WaveChannel {
        sample,
        position,
        timer,
        read_window,
    } = wave;
    u8_field(c, sample);
    bounded_u8_field(c, position, 31);
    u16_field(c, timer);
    bounded_u8_field(c, read_window, 2);

    let NoiseChannel {
        lfsr_reg,
        lfsr_wide,
        lfsr_div,
    } = noise;
    u16_field(c, lfsr_reg);
    bool_field(c, lfsr_wide);
    u8_field(c, lfsr_div);
}

/// The two save formats.
#[derive(Copy, Clone)]
enum Kind {
    State,
    Battery,
}

impl Kind {
    fn magic(self) -> [u8; 4] {
        match self {
            Kind::State => STATE_MAGIC,
            Kind::Battery => BATTERY_MAGIC,
        }
    }

    fn version(self) -> u16 {
        match self {
            Kind::State => STATE_VERSION,
            Kind::Battery => BATTERY_VERSION,
        }
    }
}

/// Real-time clock state kept with battery saves.
fn visit_rtc<H, C: Codec>(gb: &mut Gb<H>, c: &mut C) {
    c.block(&mut gb.cart.rtc_real);
    c.block(&mut gb.cart.rtc_latched);
    u32_field(c, &mut gb.counter.rtc_count);
}

impl<H: Host> Gb<H> {
    /// Title, header checksum, global checksum and image length.
    fn rom_id(&mut self) -> [u8; ROM_ID_LEN] {
        let mut id = [0u8; ROM_ID_LEN];
        for (slot, addr) in id[..16].iter_mut().zip(0x134u32..=0x143) {
            *slot = self.host.rom_read(addr);
        }
        id[16] = self.host.rom_read(0x14d);
        id[17] = self.host.rom_read(0x14e);
        id[18] = self.host.rom_read(0x14f);
        id[19..].copy_from_slice(&self.host.rom_len().to_le_bytes());
        id
    }

    fn cart_ram_len(&mut self) -> u32 {
        if !self.cart.has_ram {
            0
        } else {
            self.save_size()
        }
    }

    /// Streams magic, version, ROM identity, the payload and the checksum.
    fn write_save<S: StateSink>(&mut self, sink: &mut S, kind: Kind) -> Result<(), StateError> {
        self.flush_quiet();
        let id = self.rom_id();
        let mut w = Writer {
            sink,
            hash: FNV_OFFSET,
            failed: false,
        };
        w.emit(&kind.magic());
        w.emit(&kind.version().to_le_bytes());
        w.emit(&id);
        match kind {
            Kind::State => self.state_payload(&mut w),
            Kind::Battery => self.battery_payload(&mut w),
        }
        let hash = w.hash;
        w.emit(&hash.to_le_bytes());
        if w.failed {
            Err(StateError::Write)
        } else {
            Ok(())
        }
    }

    /// Checks header, length and checksum; returns the payload.
    fn check_save<'a>(&mut self, data: &'a [u8], kind: Kind) -> Result<&'a [u8], StateError> {
        let header = data.get(..HEADER_LEN).ok_or(StateError::Length)?;
        if header[..4] != kind.magic() {
            return Err(StateError::Magic);
        }
        if u16::from_le_bytes([header[4], header[5]]) != kind.version() {
            return Err(StateError::Version);
        }
        if header[6..] != self.rom_id() {
            return Err(StateError::RomMismatch);
        }
        let mut count = Counter(0);
        // Counting cannot fail.
        let _ = self.write_save(&mut count, kind);
        if data.len() != count.0 {
            return Err(StateError::Length);
        }
        let (body, stored) = data.split_at(data.len() - CHECKSUM_LEN);
        let mut stored_hash = [0u8; CHECKSUM_LEN];
        stored_hash.copy_from_slice(stored);
        if fnv(FNV_OFFSET, body) != u64::from_le_bytes(stored_hash) {
            return Err(StateError::Checksum);
        }
        Ok(&body[HEADER_LEN..])
    }

    fn state_payload<C: Codec>(&mut self, c: &mut C) {
        visit_machine(self, c);
        for addr in 0..self.cart_ram_len() {
            let mut byte = [self.host.cart_ram_read(addr)];
            c.raw(&mut byte);
            if C::STORES {
                self.host.cart_ram_write(addr, byte[0]);
            }
        }
    }

    fn battery_payload<C: Codec>(&mut self, c: &mut C) {
        let mut len = self.cart_ram_len();
        u32_field(c, &mut len);
        for addr in 0..self.cart_ram_len() {
            let mut byte = [self.host.cart_ram_read(addr)];
            c.raw(&mut byte);
            if C::STORES {
                self.host.cart_ram_write(addr, byte[0]);
            }
        }
        visit_rtc(self, c);
    }

    /// Exact size of a save state for the loaded cartridge.
    pub fn state_len(&mut self) -> usize {
        let mut count = Counter(0);
        // Counting cannot fail.
        let _ = self.write_save(&mut count, Kind::State);
        count.0
    }

    /// Writes a full snapshot: CPU, memory, video, audio, timers, DMA,
    /// interrupts, banking, RTC and cartridge RAM. Call between `step` or
    /// `run_frame` calls. The machine is not modified, even on failure.
    pub fn save_state<S: StateSink>(&mut self, sink: &mut S) -> Result<(), StateError> {
        self.write_save(sink, Kind::State)
    }

    /// Restores a snapshot written by [`Gb::save_state`] for this cartridge.
    /// `init` must already have run for the same ROM. Every check runs before
    /// the first field changes; on error the machine is untouched.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        let payload = self.check_save(data, Kind::State)?;
        let mut checker = Checker {
            reader: Reader { data: payload },
            invalid: false,
        };
        self.state_payload(&mut checker);
        if checker.invalid {
            return Err(StateError::InvalidField);
        }
        self.state_payload(&mut Reader { data: payload });
        Ok(())
    }

    /// Exact size of a battery save for the loaded cartridge.
    pub fn battery_len(&mut self) -> usize {
        let mut count = Counter(0);
        let _ = self.write_save(&mut count, Kind::Battery);
        count.0
    }

    /// Writes cartridge RAM and the RTC registers.
    pub fn save_battery<S: StateSink>(&mut self, sink: &mut S) -> Result<(), StateError> {
        self.write_save(sink, Kind::Battery)
    }

    /// Restores a battery save for this cartridge, typically right after
    /// `init`. On error neither cartridge RAM nor the RTC changes.
    pub fn load_battery(&mut self, data: &[u8]) -> Result<(), StateError> {
        let payload = self.check_save(data, Kind::Battery)?;
        let ram_len = payload
            .get(..4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if ram_len != Some(self.cart_ram_len()) {
            return Err(StateError::Length);
        }
        self.battery_payload(&mut Reader { data: payload });
        self.counter.quiet_cycles = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::GbInitError;
    use std::vec::Vec;

    impl StateSink for Vec<u8> {
        fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
            self.extend_from_slice(bytes);
            Ok(())
        }
    }

    /// MBC3 + timer + RAM + battery, 32 KiB ROM, 8 KiB RAM, NOPs everywhere.
    struct Cart {
        rom: Vec<u8>,
        ram: Vec<u8>,
    }

    impl Cart {
        fn new(title: u8) -> Self {
            let mut rom = std::vec![0u8; 0x8000];
            rom[0x134] = title;
            rom[0x147] = 0x10;
            rom[0x148] = 0x00;
            rom[0x149] = 0x02;
            let mut checksum: u8 = 0;
            for &byte in &rom[0x134..=0x14c] {
                checksum = checksum.wrapping_sub(byte).wrapping_sub(1);
            }
            rom[0x14d] = checksum;
            Cart {
                rom,
                ram: std::vec![0u8; 0x2000],
            }
        }
    }

    impl Host for Cart {
        fn rom_read(&mut self, addr: u32) -> u8 {
            self.rom.get(addr as usize).copied().unwrap_or(0)
        }
        fn rom_len(&self) -> u32 {
            self.rom.len() as u32
        }
        fn cart_ram_read(&mut self, addr: u32) -> u8 {
            self.ram[addr as usize]
        }
        fn cart_ram_write(&mut self, addr: u32, value: u8) {
            self.ram[addr as usize] = value;
        }
    }

    fn machine(title: u8) -> std::boxed::Box<Gb<Cart>> {
        let mut gb = std::boxed::Box::new(Gb::new(Cart::new(title)));
        assert_eq!(gb.init(), GbInitError::NoError);
        gb
    }

    fn saved(gb: &mut Gb<Cart>) -> Vec<u8> {
        let mut out = Vec::new();
        gb.save_state(&mut out).expect("save");
        out
    }

    /// Advances the machine and changes memory, registers and cartridge RAM.
    fn disturb(gb: &mut Gb<Cart>, seed: u8) {
        for _ in 0..50 {
            gb.step();
        }
        gb.wram[0x123] = seed;
        gb.cpu_reg.a = seed;
        gb.cart.rtc_real[0] = seed;
        gb.host.ram[0x10] = seed;
    }

    fn reseal(data: &mut [u8]) {
        let body = data.len() - CHECKSUM_LEN;
        let hash = fnv(FNV_OFFSET, &data[..body]);
        data[body..].copy_from_slice(&hash.to_le_bytes());
    }

    #[test]
    fn state_round_trip_restores_every_field_and_cartridge_ram() {
        let mut gb = machine(b'A');
        disturb(&mut gb, 0x11);
        let snapshot = saved(&mut gb);
        assert_eq!(snapshot.len(), gb.state_len());
        disturb(&mut gb, 0x22);
        assert_ne!(saved(&mut gb), snapshot);
        gb.load_state(&snapshot).expect("load");
        assert_eq!(saved(&mut gb), snapshot);
        assert_eq!(gb.host.ram[0x10], 0x11);
    }

    #[test]
    fn rejected_loads_leave_the_machine_untouched() {
        let mut gb = machine(b'A');
        disturb(&mut gb, 0x11);
        let good = saved(&mut gb);
        disturb(&mut gb, 0x22);
        let before = saved(&mut gb);

        let mut cases: Vec<(Vec<u8>, StateError)> = Vec::new();
        let mut magic = good.clone();
        magic[0] ^= 1;
        cases.push((magic, StateError::Magic));
        let mut version = good.clone();
        version[4] = 1;
        cases.push((version, StateError::Version));
        cases.push((good[..good.len() - 1].to_vec(), StateError::Length));
        let mut longer = good.clone();
        longer.push(0);
        cases.push((longer, StateError::Length));
        cases.push((good[..HEADER_LEN - 1].to_vec(), StateError::Length));
        let mut corrupt = good.clone();
        corrupt[HEADER_LEN + 100] ^= 0x40;
        cases.push((corrupt, StateError::Checksum));
        let mut bad_bool = good.clone();
        bad_bool[HEADER_LEN] = 2; // flags.gb_halt
        reseal(&mut bad_bool);
        cases.push((bad_bool, StateError::InvalidField));
        let mut bad_mbc = good.clone();
        bad_mbc[HEADER_LEN + 5] = 9; // mbc
        reseal(&mut bad_mbc);
        cases.push((bad_mbc, StateError::InvalidField));

        for (data, error) in cases {
            assert_eq!(gb.load_state(&data), Err(error));
            assert_eq!(saved(&mut gb), before, "{error:?} changed the machine");
        }

        let mut other = machine(b'B');
        assert_eq!(other.load_state(&good), Err(StateError::RomMismatch));
    }

    #[test]
    fn save_reports_a_sink_failure_without_changing_the_machine() {
        let mut gb = machine(b'A');
        disturb(&mut gb, 0x11);
        let before = saved(&mut gb);
        let mut small = std::vec![0u8; before.len() - 1];
        let mut sink = SliceSink::new(&mut small);
        assert_eq!(gb.save_state(&mut sink), Err(StateError::Write));
        assert_eq!(saved(&mut gb), before);

        let mut exact = std::vec![0u8; before.len()];
        let mut sink = SliceSink::new(&mut exact);
        gb.save_state(&mut sink).expect("save into exact buffer");
        assert_eq!(sink.written(), before.len());
        assert_eq!(exact, before);
    }

    #[test]
    fn battery_round_trip_restores_ram_and_rtc() {
        let mut gb = machine(b'A');
        gb.host
            .ram
            .iter_mut()
            .enumerate()
            .for_each(|(i, b)| *b = i as u8);
        gb.cart.rtc_real = [1, 2, 3, 4, 5];
        gb.cart.rtc_latched = [6, 7, 8, 9, 10];
        gb.counter.rtc_count = 12345;
        let mut battery = Vec::new();
        gb.save_battery(&mut battery).expect("save battery");
        assert_eq!(battery.len(), gb.battery_len());

        let mut fresh = machine(b'A');
        fresh.load_battery(&battery).expect("load battery");
        assert_eq!(fresh.host.ram, gb.host.ram);
        assert_eq!(fresh.cart.rtc_real, [1, 2, 3, 4, 5]);
        assert_eq!(fresh.cart.rtc_latched, [6, 7, 8, 9, 10]);
        assert_eq!(fresh.counter.rtc_count, 12345);
    }

    #[test]
    fn battery_rejects_other_cartridges_and_corruption() {
        let mut gb = machine(b'A');
        gb.host.ram[0] = 0x5a;
        let mut battery = Vec::new();
        gb.save_battery(&mut battery).expect("save battery");

        let mut other = machine(b'B');
        assert_eq!(other.load_battery(&battery), Err(StateError::RomMismatch));
        assert_eq!(other.host.ram[0], 0);

        let mut corrupt = battery.clone();
        corrupt[HEADER_LEN + 4] ^= 1;
        let mut fresh = machine(b'A');
        assert_eq!(fresh.load_battery(&corrupt), Err(StateError::Checksum));
        assert_eq!(fresh.host.ram[0], 0);
        assert_eq!(
            fresh.load_battery(&battery[..battery.len() - 1]),
            Err(StateError::Length)
        );
        assert_eq!(fresh.load_state(&battery), Err(StateError::Magic));
    }
}
