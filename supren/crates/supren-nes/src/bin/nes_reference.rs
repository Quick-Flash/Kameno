/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::{self, Write};
use supren_nes::nes::{nes, nes_deinit, nes_init, nes_run};
use supren_nes::nes_rom::{nes_load_rom, nes_unload_rom};

#[cfg(any(target_pointer_width = "32", target_os = "windows"))]
const LEGACY_ULONG_MAX: u64 = u32::MAX as u64;
#[cfg(all(target_pointer_width = "64", not(target_os = "windows")))]
const LEGACY_ULONG_MAX: u64 = u64::MAX;

pub const NES_DRAW_SIZE: i32 = NES_WIDTH * NES_HEIGHT;
pub const NES_WIDTH: i32 = 256_i32;
pub const NES_HEIGHT: i32 = 240_i32;
pub const NES_OK: i32 = 0_i32;
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
struct RunnerConfig {
    limit: u32,
    stats: bool,
    raw_dir: Option<std::path::PathBuf>,
    raw_frames: Vec<u32>,
    input_masks: Vec<(u32, u16)>,
}
struct RunnerState {
    frames: u32,
    pcm_hash: u64,
    audio_samples: u64,
    lines: u64,
    frame: Vec<u32>,
    raw_write_failed: bool,
    region: supren_nes::cartridge::Region,
    prg_rom: *mut u8,
    prg_ram: *mut u8,
    chr: *mut u8,
}

/// `strtoul(..., 10)` compatibility for the frame-limit argument: skip leading
/// ASCII whitespace, accept a sign, and parse only the initial decimal run.
fn parse_legacy_decimal_prefix(input: &str) -> u32 {
    let bytes = input.as_bytes();
    let mut index = 0;
    while matches!(
        bytes.get(index),
        Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    ) {
        index += 1;
    }
    let negative = match bytes.get(index) {
        Some(b'+') => {
            index += 1;
            false
        }
        Some(b'-') => {
            index += 1;
            true
        }
        _ => false,
    };
    let max = LEGACY_ULONG_MAX;
    let mut value = 0_u64;
    let mut any_digit = false;
    let mut overflow = false;
    while let Some(byte @ b'0'..=b'9') = bytes.get(index).copied() {
        any_digit = true;
        let digit = u64::from(byte - b'0');
        if value > (max - digit) / 10 {
            overflow = true;
            value = max;
        } else if !overflow {
            value = value * 10 + digit;
        }
        index += 1;
    }
    if !any_digit {
        return 0;
    }
    if overflow {
        return max as u32;
    }
    if negative {
        value = 0_u64.wrapping_sub(value) & max;
    }
    value as u32
}

#[cfg(test)]
mod argument_tests {
    use super::{parse_legacy_decimal_prefix, LEGACY_ULONG_MAX};

    #[test]
    fn decimal_prefix_matches_legacy_sign_whitespace_and_suffix_rules() {
        assert_eq!(parse_legacy_decimal_prefix("  +123frames"), 123);
        assert_eq!(parse_legacy_decimal_prefix("-1"), u32::MAX);
        assert_eq!(parse_legacy_decimal_prefix("frames123"), 0);
        assert_eq!(parse_legacy_decimal_prefix("  -"), 0);
        assert_eq!(parse_legacy_decimal_prefix("4294967296"), {
            if LEGACY_ULONG_MAX == u32::MAX as u64 {
                u32::MAX
            } else {
                0
            }
        });
    }
}
impl RunnerState {
    fn new() -> Self {
        Self {
            frames: 0,
            pcm_hash: 14695981039346656037,
            audio_samples: 0,
            lines: 0,
            frame: vec![0; NES_DRAW_SIZE as usize],
            raw_write_failed: false,
            region: supren_nes::cartridge::Region::Ntsc,
            prg_rom: ::core::ptr::null_mut(),
            prg_ram: ::core::ptr::null_mut(),
            chr: ::core::ptr::null_mut(),
        }
    }
}
static RUNNER_CONFIG: std::sync::OnceLock<RunnerConfig> = std::sync::OnceLock::new();
unsafe fn read_chr_row(data: *mut (), offset: u32) -> u16 {
    u16::from(runner_chr_read(data, offset)) | (u16::from(runner_chr_read(data, offset + 8)) << 8)
}
static RUNNER_CPU_BUS: supren_nes::bus::BusVtable = supren_nes::bus::BusVtable {
    prg_read: runner_prg_read,
    ram_read: runner_ram_read,
    ram_write: runner_ram_write,
    chr_read: runner_chr_read,
    chr_read_row: read_chr_row,
    chr_write: runner_chr_write,
};

unsafe fn runner_init_context(nes: *mut nes) {
    let state = Box::new(RunnerState::new());
    (*nes).output = supren_nes::output::OutputCallbacks {
        line_job: None,
        data: Box::into_raw(state) as *mut (),
        line: Some(runner_line),
        line_buffer: None,
        audio: Some(runner_audio),
        frame: Some(runner_frame),
    };
}

unsafe fn runner_deinit_context(nes: *mut nes) {
    let data = (*nes).output.data as *mut RunnerState;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        prg_prefetch: None,
        data: ::core::ptr::null_mut(),
        table: None,
        prg_base: 0,
        chr_base: 0,
    };
    (*nes).output = supren_nes::output::OutputCallbacks {
        line_job: None,
        data: ::core::ptr::null_mut(),
        line: None,
        line_buffer: None,
        audio: None,
        frame: None,
    };
    if !data.is_null() {
        drop(Box::from_raw(data));
    }
}

unsafe fn runner_prg_read(data: *mut (), offset: u32) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_rom.add(offset as usize)
}

unsafe fn runner_ram_read(data: *mut (), offset: u16) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_ram.add((offset & 0x1fff) as usize)
}

unsafe fn runner_ram_write(data: *mut (), offset: u16, value: u8) {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_ram.add((offset & 0x1fff) as usize) = value;
}

unsafe fn runner_chr_read(data: *mut (), offset: u32) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.chr.add(offset as usize)
}

unsafe fn runner_chr_write(data: *mut (), offset: u32, value: u8) {
    let state = &mut *(data as *mut RunnerState);
    *state.chr.add(offset as usize) = value;
}

unsafe fn runner_install_cpu_bus(nes: *mut nes) {
    let state = (*nes).output.data as *mut RunnerState;
    (*state).region = if (*nes).timing.frame_rate == 50 {
        supren_nes::cartridge::Region::Pal
    } else {
        supren_nes::cartridge::Region::Ntsc
    };
    if !matches!((*nes).nes_rom.mapper_number, 0 | 1 | 2 | 3 | 4 | 7 | 9) {
        return;
    }
    (*state).prg_rom = (*nes).nes_rom.prg_rom;
    (*state).prg_ram = (*nes).nes_rom.sram;
    (*state).chr = (*nes).nes_rom.chr_rom;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        prg_prefetch: None,
        data: state as *mut (),
        table: Some(&RUNNER_CPU_BUS),
        prg_base: 0,
        chr_base: 0,
    };
    for bank in &mut (*nes).nes_cpu.prg_banks {
        *bank = ::core::ptr::null_mut();
    }
    for bank in &mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table {
        *bank = ::core::ptr::null_mut();
    }
}

unsafe fn runner_clear_cpu_bus_for_unload(nes: *mut nes) {
    let state = (*nes).output.data as *mut RunnerState;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        prg_prefetch: None,
        data: ::core::ptr::null_mut(),
        table: None,
        prg_base: 0,
        chr_base: 0,
    };
    if !state.is_null() && !(*state).prg_rom.is_null() {
        for (index, bank) in (*nes).nes_cpu.prg_banks.iter_mut().enumerate() {
            *bank = (*state).prg_rom.add((*nes).prg_offsets[index] as usize);
        }
    }
    if !state.is_null() && !(*state).chr.is_null() {
        for (index, bank) in (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .pattern_table
            .iter_mut()
            .enumerate()
        {
            if bank.is_null() {
                *bank = (*state).chr.add((*nes).chr_offsets[index] as usize);
            }
        }
    }
}

unsafe fn runner_line(data: *mut (), y: u16, indices: &[u8; 256], mask: u8) {
    let state = &mut *(data as *mut RunnerState);
    state.lines += 1;
    let offset = y as usize * NES_WIDTH as usize;
    for (x, index) in indices.iter().enumerate() {
        state.frame[offset + x] = supren_nes::output::rgb(*index, mask, state.region);
    }
}

unsafe fn runner_audio(data: *mut (), samples: &[u8]) {
    let state = &mut *(data as *mut RunnerState);
    state.audio_samples += samples.len() as u64;
    for sample in samples {
        state.pcm_hash = (state.pcm_hash ^ *sample as u64).wrapping_mul(1099511628211);
    }
}

unsafe fn runner_frame(data: *mut (), nes: *mut nes) {
    let state = &mut *(data as *mut RunnerState);
    emit_frame(state, nes, (*nes).nes_rom.sram);
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    if !config.input_masks.is_empty() {
        (*nes).nes_cpu.joypad.buttons =
            supren_nes::registers::ControllerButtons::from_bits(next_buttons(state.frames));
    }
    if state.frames >= config.limit {
        (*nes).nes_quit = 1;
    }
}
fn next_buttons(frame: u32) -> u16 {
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    config
        .input_masks
        .binary_search_by_key(&frame.saturating_add(1), |(frame, _)| *frame)
        .ok()
        .map(|index| config.input_masks[index].1)
        .unwrap_or(0)
}
unsafe fn emit_frame(state: &mut RunnerState, nes: *const nes, sram: *mut u8) {
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    state.frames = state.frames.wrapping_add(1);
    let current_frame = state.frames;
    let mut hash: u64 = 14695981039346656037;
    for pixel in &state.frame {
        let mut shift = 0;
        while shift < 32 {
            hash = (hash ^ ((*pixel >> shift) & 255) as u64).wrapping_mul(1099511628211);
            shift += 8;
        }
    }
    let mut memory: u64 = 14695981039346656037;
    let mut i = 0usize;
    while i < 2048 {
        memory = (memory ^ (*nes).nes_cpu.cpu_ram[i] as u64).wrapping_mul(1099511628211);
        i += 1;
    }
    if !sram.is_null() {
        let mut i = 0usize;
        while i < 8192 {
            memory = (memory ^ *sram.add(i) as u64).wrapping_mul(1099511628211);
            i += 1;
        }
    }
    if config.raw_frames.contains(&current_frame) {
        if let Some(dir) = &config.raw_dir {
            let mut bytes = Vec::with_capacity(NES_DRAW_SIZE as usize * 4);
            for pixel in &state.frame {
                bytes.extend_from_slice(&pixel.to_le_bytes());
            }
            let path = dir.join(format!("frame-{}.argb", current_frame));
            if std::fs::write(path, bytes).is_err() {
                state.raw_write_failed = true;
            }
        }
    }
    let mut out = io::stdout().lock();
    let _ = write!(
        out,
        "{} {:04x} {:02x} {:02x} {:02x} {:02x} {:02x} {} {:016x} {:016x} {:016x}",
        current_frame,
        (*nes).nes_cpu.PC,
        (*nes).nes_cpu.A,
        (*nes).nes_cpu.X,
        (*nes).nes_cpu.Y,
        (*nes).nes_cpu.status.bits(),
        (*nes).nes_cpu.SP,
        (*nes).nes_cpu.cycles,
        memory,
        hash,
        state.pcm_hash,
    );
    if !sram.is_null() {
        let _ = write!(
            out,
            " {:02x}{:02x}{:02x}{:02x}",
            *sram.add(0),
            *sram.add(1),
            *sram.add(2),
            *sram.add(3),
        );
        if *sram.add(1) == 0xde && *sram.add(2) == 0xb0 && *sram.add(3) == 0x61 {
            let mut err = io::stderr().lock();
            let _ = write!(err, "status={} ", *sram.add(0));
            let mut len = 4usize;
            while len < 8192 && *sram.add(len) != 0 {
                len += 1;
            }
            // Test ROM messages may contain arbitrary bytes, so preserve them as bytes.
            let _ = err.write_all(core::slice::from_raw_parts(sram.add(4), len - 4));
            let _ = err.write_all(b"\n");
        }
    }
    let _ = out.write_all(b"\n");
}

fn json_numbers(values: &[u32]) -> String {
    values
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn report_stats(state: &RunnerState, core: &nes, rom_stats: Option<&RomPageStats>) {
    if RUNNER_CONFIG
        .get()
        .expect("runner config initialized")
        .stats
    {
        let timing = &core.timing;
        let rom_fields = rom_stats
            .map(|stats| format!(
                ",\"rom_page_size_bytes\":512,\"rom_page_reads_per_frame\":[{}],\"rom_unique_pages_per_frame\":[{}],\"rom_rolling_60_frame_unique_pages\":[{}]",
                json_numbers(&stats.frame_reads),
                json_numbers(&stats.frame_unique_pages),
                json_numbers(&stats.rolling_unique_pages),
            ))
            .unwrap_or_default();
        eprintln!("NES_STATS {{\"frames\":{},\"lines\":{},\"audio_samples\":{},\"region\":\"{}\",\"samples_per_frame\":{},\"cpu_clock\":{},\"line_clocks\":{},\"remainder_add\":{},\"remainder_mod\":{},\"vblank_lines\":{}{}}}",
            state.frames, state.lines, state.audio_samples,
            if timing.frame_rate == 50 { "pal" } else { "ntsc" }, timing.samples_per_frame,
            timing.cpu_clock, timing.line_clocks, timing.remainder_add, timing.remainder_mod, timing.vblank_lines,
            rom_fields);
    }
}

struct OwnedRunnerHost<'a> {
    rom: &'a [u8],
    ram: [u8; 8192],
    chr_ram: [u8; 8192],
    output: RunnerState,
    rom_stats: Option<RomPageStats>,
}

struct RomPageStats {
    seen_this_frame: Vec<bool>,
    current_pages: Vec<usize>,
    current_reads: u32,
    frame_reads: Vec<u32>,
    frame_unique_pages: Vec<u32>,
    rolling_unique_pages: Vec<u32>,
    window: std::collections::VecDeque<Vec<usize>>,
    page_window_counts: Vec<u8>,
    window_unique_pages: usize,
}
impl RomPageStats {
    const PAGE_SIZE: usize = 512;
    const WINDOW_FRAMES: usize = 60;

    fn new(rom_len: usize) -> Self {
        let page_count = rom_len.div_ceil(Self::PAGE_SIZE);
        Self {
            seen_this_frame: vec![false; page_count],
            current_pages: Vec::new(),
            current_reads: 0,
            frame_reads: Vec::new(),
            frame_unique_pages: Vec::new(),
            rolling_unique_pages: Vec::new(),
            window: std::collections::VecDeque::new(),
            page_window_counts: vec![0; page_count],
            window_unique_pages: 0,
        }
    }

    fn read(&mut self, offset: u32) {
        self.current_reads = self.current_reads.saturating_add(1);
        let page = offset as usize / Self::PAGE_SIZE;
        if !self.seen_this_frame[page] {
            self.seen_this_frame[page] = true;
            self.current_pages.push(page);
        }
    }

    fn finish_frame(&mut self) {
        self.frame_reads.push(self.current_reads);
        self.frame_unique_pages
            .push(self.current_pages.len() as u32);
        if self.window.len() == Self::WINDOW_FRAMES {
            for page in self.window.pop_front().unwrap() {
                let count = &mut self.page_window_counts[page];
                *count -= 1;
                if *count == 0 {
                    self.window_unique_pages -= 1;
                }
            }
        }
        for &page in &self.current_pages {
            let count = &mut self.page_window_counts[page];
            if *count == 0 {
                self.window_unique_pages += 1;
            }
            *count += 1;
            self.seen_this_frame[page] = false;
        }
        self.window
            .push_back(std::mem::take(&mut self.current_pages));
        self.rolling_unique_pages
            .push(self.window_unique_pages as u32);
        self.current_reads = 0;
    }

    fn reset(&mut self) {
        self.seen_this_frame.fill(false);
        self.current_pages.clear();
        self.current_reads = 0;
        self.frame_reads.clear();
        self.frame_unique_pages.clear();
        self.rolling_unique_pages.clear();
        self.window.clear();
        self.page_window_counts.fill(0);
        self.window_unique_pages = 0;
    }
}

impl supren_nes::Host for OwnedRunnerHost<'_> {
    fn rom_len(&self) -> u32 {
        self.rom.len() as u32
    }
    fn rom_read(&mut self, offset: u32) -> u8 {
        if let Some(stats) = &mut self.rom_stats {
            stats.read(offset);
        }
        self.rom[offset as usize]
    }
    fn prg_ram_len(&self) -> u32 {
        8192
    }
    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.ram[offset as usize]
    }
    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        self.ram[offset as usize] = value;
    }
    fn chr_ram_len(&self) -> u32 {
        8192
    }
    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram[offset as usize]
    }
    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        self.chr_ram[offset as usize] = value;
    }
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        unsafe {
            runner_line(
                (&mut self.output as *mut RunnerState).cast(),
                y,
                indices,
                mask,
            );
        }
    }
    fn audio(&mut self, samples: &[u8]) {
        unsafe {
            runner_audio((&mut self.output as *mut RunnerState).cast(), samples);
        }
    }
}
fn run_owned(rom: &[u8]) -> Result<i32, supren_nes::InitError> {
    let host = OwnedRunnerHost {
        rom,
        ram: [0; 8192],
        chr_ram: [0; 8192],
        output: RunnerState::new(),
        rom_stats: RUNNER_CONFIG
            .get()
            .expect("runner config initialized")
            .stats
            .then(|| RomPageStats::new(rom.len())),
    };
    let mut slot = Box::<supren_nes::Nes<OwnedRunnerHost<'_>>>::new_uninit();
    let mut vm = unsafe { supren_nes::Nes::init_in_place(slot.as_mut_ptr(), host)? };
    let region = vm.cartridge().region;
    vm.as_mut().host_mut().output.region = region;
    if let Some(stats) = &mut vm.as_mut().host_mut().rom_stats {
        stats.reset();
    }
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    for _ in 0..config.limit.max(1) {
        vm.as_mut().run_frame();
        let (context, host) = vm.as_mut().context_and_host();
        if let Some(stats) = &mut host.rom_stats {
            stats.finish_frame();
        }
        unsafe {
            emit_frame(&mut host.output, context, host.ram.as_mut_ptr());
        }
        let frame = host.output.frames;
        if !config.input_masks.is_empty() {
            vm.as_mut().set_buttons(next_buttons(frame));
        }
    }
    report_stats(
        &vm.host().output,
        vm.context(),
        vm.host().rom_stats.as_ref(),
    );
    let failed = vm.host().output.raw_write_failed;
    unsafe {
        ::core::ptr::drop_in_place(slot.as_mut_ptr());
    }
    if failed {
        eprintln!("failed to write raw frame capture");
        Ok(2)
    } else {
        Ok(0)
    }
}

unsafe fn run_rom(args: &[String]) -> i32 {
    if args.len() == 2 && args[1] == "--sizes" {
        println!(
            "nes={} framebuffer={}",
            core::mem::size_of::<nes>(),
            core::mem::size_of::<[u8; 256]>(),
        );
        return 0;
    }
    if args.len() != 3 {
        return 2;
    }
    let rom = match std::fs::read(&args[1]) {
        Ok(rom) if rom.len() >= 16 => rom,
        _ => return 2,
    };
    let bytes = rom.as_slice();
    let info = match supren_nes::cartridge::parse(bytes, bytes.len()) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("invalid cartridge: {error:?}");
            return 2;
        }
    };
    if matches!(info.mapper, 0 | 1 | 2 | 3 | 4 | 7 | 9) {
        match run_owned(bytes) {
            Ok(status) => {
                return status;
            }
            Err(supren_nes::InitError::UnsupportedMapper(mapper))
                if !matches!(mapper, 0 | 1 | 2 | 3 | 4 | 7 | 9) => {}
            Err(error) => {
                eprintln!("cannot initialize cartridge: {error:?}");
                return 2;
            }
        }
    }
    let nes: *mut nes = nes_init();
    if nes.is_null() {
        return 2_i32;
    }
    runner_init_context(nes);
    if nes_load_rom(nes, rom.as_ptr()) != NES_OK {
        runner_deinit_context(nes);
        nes_deinit(nes);
        return 2_i32;
    }
    runner_install_cpu_bus(nes);
    nes_run(nes);
    let raw_write_failed = !(*nes).output.data.is_null()
        && (*((*nes).output.data as *const RunnerState)).raw_write_failed;
    report_stats(&*((*nes).output.data as *const RunnerState), &*nes, None);
    runner_clear_cpu_bus_for_unload(nes);
    nes_unload_rom(nes);
    runner_deinit_context(nes);
    nes_deinit(nes);
    if raw_write_failed {
        eprintln!("failed to write raw frame capture");
        return 2_i32;
    }
    return 0_i32;
}
pub fn main() {
    let original_args: Vec<String> = ::std::env::args().collect();
    if matches!(
        original_args.get(1).map(String::as_str),
        Some("--bench" | "--export-bench")
    ) {
        if original_args.len() != 4 {
            eprintln!("usage: nes_reference --bench NAME FRAMES | --export-bench NAME OUTPUT.nes");
            ::std::process::exit(2);
        }
        let Some(case) = supren_nes::bench::BenchCase::parse(&original_args[2]) else {
            eprintln!("unknown bench case: {}", original_args[2]);
            ::std::process::exit(2);
        };
        if original_args[1] == "--export-bench" {
            let mut host = supren_nes::bench::BenchHost::new(case);
            let bytes: Vec<u8> = (0..supren_nes::Host::rom_len(&host))
                .map(|offset| supren_nes::Host::rom_read(&mut host, offset))
                .collect();
            if let Err(error) = std::fs::write(&original_args[3], bytes) {
                eprintln!("cannot export benchmark ROM: {error}");
                ::std::process::exit(2);
            }
            return;
        }
        let frames = match original_args[3].parse::<u32>() {
            Ok(frames) if frames > 0 => frames,
            _ => {
                eprintln!("bench frame count must be positive");
                ::std::process::exit(2);
            }
        };
        let mut slot = Box::<supren_nes::Nes<supren_nes::bench::BenchHost>>::new_uninit();
        let mut vm = match unsafe {
            supren_nes::Nes::init_in_place(
                slot.as_mut_ptr(),
                supren_nes::bench::BenchHost::new(case),
            )
        } {
            Ok(vm) => vm,
            Err(error) => {
                eprintln!("cannot initialize benchmark: {error:?}");
                ::std::process::exit(2);
            }
        };
        for _ in 0..frames {
            vm.as_mut().run_frame();
        }
        println!(
            "digest={:08x} state={:08x}",
            vm.host().digest(),
            supren_nes::bench::state_digest(vm.as_ref().get_ref())
        );
        unsafe { ::core::ptr::drop_in_place(slot.as_mut_ptr()) };
        return;
    }
    let mut args: Vec<String> = vec![original_args[0].clone()];
    let mut raw_dir = None;
    let mut raw_frames = Vec::new();
    let mut input_masks = Vec::new();
    let mut saw_raw = false;
    let mut saw_at = false;
    let mut saw_input = false;
    let mut stats = false;
    let mut i = 1;
    while i < original_args.len() {
        match original_args[i].as_str() {
            "--stats" => {
                if stats {
                    eprintln!("--stats may appear once");
                    ::std::process::exit(2);
                }
                stats = true;
            }
            "--raw" => {
                if saw_raw || original_args.get(i + 1).is_none() {
                    eprintln!("--raw requires one directory and may appear once");
                    ::std::process::exit(2);
                }
                saw_raw = true;
                i += 1;
                raw_dir = Some(std::path::PathBuf::from(&original_args[i]));
            }
            "--at" => {
                if saw_at || original_args.get(i + 1).is_none() {
                    eprintln!(
                        "--at requires comma-separated positive frame numbers and may appear once"
                    );
                    ::std::process::exit(2);
                }
                saw_at = true;
                i += 1;
                let parsed: Result<Vec<u32>, _> = original_args[i]
                    .split(',')
                    .map(|s| s.parse::<u32>().ok().filter(|frame| *frame > 0).ok_or(()))
                    .collect();
                match parsed {
                    Ok(capture_frames) if !capture_frames.is_empty() => raw_frames = capture_frames,
                    _ => {
                        eprintln!("invalid --at frame list");
                        ::std::process::exit(2);
                    }
                }
            }
            "--input" => {
                if saw_input || original_args.get(i + 1).is_none() {
                    eprintln!("--input requires one script path and may appear once");
                    ::std::process::exit(2);
                }
                saw_input = true;
                i += 1;
                let script = match std::fs::read_to_string(&original_args[i]) {
                    Ok(script) => script,
                    Err(error) => {
                        eprintln!("cannot read input script: {error}");
                        ::std::process::exit(2);
                    }
                };
                let mut previous_frame = None;
                for line in script.lines() {
                    let fields: Vec<&str> = line.split_whitespace().collect();
                    if fields.len() != 2 {
                        eprintln!("malformed input script line: {line}");
                        ::std::process::exit(2);
                    }
                    let frame = match fields[0].parse::<u32>() {
                        Ok(frame) => frame,
                        Err(_) => {
                            eprintln!("invalid frame in input script: {}", fields[0]);
                            ::std::process::exit(2);
                        }
                    };
                    let mask = match u16::from_str_radix(fields[1].trim_start_matches("0x"), 16) {
                        Ok(mask) => mask,
                        Err(_) => {
                            eprintln!("invalid mask in input script: {}", fields[1]);
                            ::std::process::exit(2);
                        }
                    };
                    if previous_frame
                        .map(|previous| frame <= previous)
                        .unwrap_or(false)
                    {
                        eprintln!("input script frames must be strictly increasing");
                        ::std::process::exit(2);
                    }
                    previous_frame = Some(frame);
                    input_masks.push((frame, mask));
                }
                if input_masks.is_empty() {
                    eprintln!("input script is empty");
                    ::std::process::exit(2);
                }
            }
            _ => args.push(original_args[i].clone()),
        }
        i += 1;
    }
    if saw_raw != saw_at {
        eprintln!("--raw and --at must be supplied together");
        ::std::process::exit(2);
    }
    let limit = args
        .get(2)
        .map_or(0, |arg| parse_legacy_decimal_prefix(arg));
    let _ = RUNNER_CONFIG.set(RunnerConfig {
        limit,
        stats,
        raw_dir,
        raw_frames,
        input_masks,
    });
    unsafe {
        std::process::exit(run_rom(&args));
    }
}
