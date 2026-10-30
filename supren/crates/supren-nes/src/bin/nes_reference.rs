/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::{self, Write};
use std::{cell::RefCell, rc::Rc};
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
    prg_rom: Vec<u8>,
    prg_ram: Vec<u8>,
    chr: Vec<u8>,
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
    use super::{LEGACY_ULONG_MAX, parse_legacy_decimal_prefix};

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
            prg_rom: Vec::new(),
            prg_ram: Vec::new(),
            chr: Vec::new(),
        }
    }
}
static RUNNER_CONFIG: std::sync::OnceLock<RunnerConfig> = std::sync::OnceLock::new();
std::thread_local! {
    static ACTIVE_RUNNER: RefCell<Option<Rc<RefCell<RunnerState>>>> = const { RefCell::new(None) };
}

fn active_runner() -> Rc<RefCell<RunnerState>> {
    ACTIVE_RUNNER
        .with(|active| Rc::clone(active.borrow().as_ref().expect("runner state installed")))
}

struct RunnerBusHost;
impl supren_nes::bus::BusHost for RunnerBusHost {
    fn prg_read(&self, offset: u32) -> u8 {
        runner_prg_read(&mut (), offset)
    }
    fn ram_read(&self, offset: u16) -> u8 {
        runner_ram_read(&mut (), offset)
    }
    fn ram_write(&self, offset: u16, value: u8) {
        runner_ram_write(&mut (), offset, value)
    }
    fn chr_read(&self, offset: u32) -> u8 {
        runner_chr_read(&mut (), offset)
    }
    fn chr_write(&self, offset: u32, value: u8) {
        runner_chr_write(&mut (), offset, value)
    }
}
static RUNNER_CPU_BUS: RunnerBusHost = RunnerBusHost;

fn runner_init_context(nes: &mut nes, state: Rc<RefCell<RunnerState>>) {
    ACTIVE_RUNNER.with(|active| active.replace(Some(state)));
    nes.output = supren_nes::output::OutputCallbacks {
        line_job: None,
        line: Some(runner_line),
        audio: Some(runner_audio),
        frame: Some(runner_frame),
    };
}

fn runner_deinit_context(nes: &mut nes) {
    nes.bus = supren_nes::bus::BusCallbacks {
        host: None,
        prg_base: 0,
        chr_base: 0,
    };
    nes.output = supren_nes::output::OutputCallbacks {
        line_job: None,
        line: None,
        audio: None,
        frame: None,
    };
    ACTIVE_RUNNER.with(|active| active.replace(None));
}

fn runner_prg_read(_data: &mut (), offset: u32) -> u8 {
    let state = active_runner();
    let state = state.borrow();
    state.prg_rom.get(offset as usize).copied().unwrap_or(0)
}

fn runner_ram_read(_data: &mut (), offset: u16) -> u8 {
    let state = active_runner();
    let state = state.borrow();
    state
        .prg_ram
        .get(usize::from(offset & 0x1fff))
        .copied()
        .unwrap_or(0)
}

fn runner_ram_write(_data: &mut (), offset: u16, value: u8) {
    let state = active_runner();
    let mut state = state.borrow_mut();
    if let Some(byte) = state.prg_ram.get_mut(usize::from(offset & 0x1fff)) {
        *byte = value;
    }
}

fn runner_chr_read(_data: &mut (), offset: u32) -> u8 {
    let state = active_runner();
    let state = state.borrow();
    state.chr.get(offset as usize).copied().unwrap_or(0)
}

fn runner_chr_write(_data: &mut (), offset: u32, value: u8) {
    let state = active_runner();
    let mut state = state.borrow_mut();
    if let Some(byte) = state.chr.get_mut(offset as usize) {
        *byte = value;
    }
}

fn runner_install_cpu_bus(nes: &mut nes) {
    let state = active_runner();
    let mut state = state.borrow_mut();
    state.region = if nes.timing.frame_rate == 50 {
        supren_nes::cartridge::Region::Pal
    } else {
        supren_nes::cartridge::Region::Ntsc
    };
    if !matches!(nes.nes_rom.mapper_number, 0 | 1 | 2 | 3 | 4 | 7 | 9) {
        return;
    }
    let prg_len = usize::from(nes.nes_rom.prg_rom_size) * 16 * 1024;
    let prg_start = nes.nes_rom.prg_rom_offset as usize;
    state.prg_rom = nes
        .loaded_rom()
        .get(prg_start..prg_start.saturating_add(prg_len))
        .unwrap_or(&[])
        .to_vec();
    state.prg_ram = nes.nes_rom.sram.to_vec();
    let chr_len = if nes.nes_rom.chr_rom_size == 0 {
        8192
    } else {
        usize::from(nes.nes_rom.chr_rom_size) * 8192
    };
    state.chr = if nes.nes_rom.chr_rom_size == 0 {
        nes.nes_rom.chr_ram.to_vec()
    } else {
        let chr_start = nes.nes_rom.chr_rom_offset as usize;
        nes.loaded_rom()
            .get(chr_start..chr_start.saturating_add(chr_len))
            .unwrap_or(&[])
            .to_vec()
    };
    nes.bus = supren_nes::bus::BusCallbacks {
        host: Some(&RUNNER_CPU_BUS),
        prg_base: 0,
        chr_base: 0,
    };
    for bank in &mut nes.nes_cpu.prg_banks {
        *bank = supren_nes::nes::PrgBank::Unmapped;
    }
    for bank in &mut nes.nes_ppu.banks.pattern {
        *bank = supren_nes::nes::PpuPatternBank::Delegated;
    }
}

fn runner_clear_cpu_bus_for_unload(nes: &mut nes) {
    let state = active_runner();
    let state = state.borrow();
    let has_prg = !state.prg_rom.is_empty();
    let has_chr = !state.chr.is_empty();
    nes.bus = supren_nes::bus::BusCallbacks {
        host: None,
        prg_base: 0,
        chr_base: 0,
    };
    if has_prg {
        for (index, bank) in nes.nes_cpu.prg_banks.iter_mut().enumerate() {
            *bank = supren_nes::nes::PrgBank::Rom((*nes).prg_offsets[index]);
        }
    }
    if has_chr {
        for bank in nes.nes_ppu.banks.pattern.iter_mut() {
            if *bank == supren_nes::nes::PpuPatternBank::Delegated {
                *bank = supren_nes::nes::PpuPatternBank::Storage;
            }
        }
    }
}

fn runner_line(_data: &mut (), y: u16, indices: &[u8; 256], mask: u8) {
    let state = active_runner();
    runner_line_state(&mut state.borrow_mut(), y, indices, mask);
}

fn runner_line_state(state: &mut RunnerState, y: u16, indices: &[u8; 256], mask: u8) {
    state.lines += 1;
    let offset = y as usize * NES_WIDTH as usize;
    for (x, index) in indices.iter().enumerate() {
        state.frame[offset + x] = supren_nes::output::rgb(*index, mask, state.region);
    }
}

fn runner_audio(_data: &mut (), samples: &[u8]) {
    let state = active_runner();
    runner_audio_state(&mut state.borrow_mut(), samples);
}

fn runner_audio_state(state: &mut RunnerState, samples: &[u8]) {
    state.audio_samples += samples.len() as u64;
    for sample in samples {
        state.pcm_hash = (state.pcm_hash ^ *sample as u64).wrapping_mul(1099511628211);
    }
}

fn runner_frame(_data: &mut (), nes: &mut nes) {
    let state = active_runner();
    let mut state = state.borrow_mut();
    emit_frame(&mut state, nes);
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
fn emit_frame(state: &mut RunnerState, nes: &nes) {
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
        memory = (memory ^ nes.cpu_ram[i] as u64).wrapping_mul(1099511628211);
        i += 1;
    }
    if !state.prg_ram.is_empty() {
        let mut i = 0usize;
        while i < state.prg_ram.len() {
            memory = (memory ^ state.prg_ram[i] as u64).wrapping_mul(1099511628211);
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
        nes.nes_cpu.PC,
        nes.nes_cpu.A,
        nes.nes_cpu.X,
        nes.nes_cpu.Y,
        nes.nes_cpu.status.bits(),
        nes.nes_cpu.SP,
        nes.nes_cpu.cycles,
        memory,
        hash,
        state.pcm_hash,
    );
    if state.prg_ram.len() >= 4 {
        let _ = write!(
            out,
            " {:02x}{:02x}{:02x}{:02x}",
            state.prg_ram[0], state.prg_ram[1], state.prg_ram[2], state.prg_ram[3],
        );
        if state.prg_ram[1] == 0xde && state.prg_ram[2] == 0xb0 && state.prg_ram[3] == 0x61 {
            let mut err = io::stderr().lock();
            let _ = write!(err, "status={} ", state.prg_ram[0]);
            let mut len = 4usize;
            while len < state.prg_ram.len() && state.prg_ram[len] != 0 {
                len += 1;
            }
            // Test ROM messages may contain arbitrary bytes, so preserve them as bytes.
            let _ = err.write_all(&state.prg_ram[4..len]);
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
        eprintln!(
            "NES_STATS {{\"frames\":{},\"lines\":{},\"audio_samples\":{},\"region\":\"{}\",\"samples_per_frame\":{},\"cpu_clock\":{},\"line_clocks\":{},\"remainder_add\":{},\"remainder_mod\":{},\"vblank_lines\":{}{}}}",
            state.frames,
            state.lines,
            state.audio_samples,
            if timing.frame_rate == 50 {
                "pal"
            } else {
                "ntsc"
            },
            timing.samples_per_frame,
            timing.cpu_clock,
            timing.line_clocks,
            timing.remainder_add,
            timing.remainder_mod,
            timing.vblank_lines,
            rom_fields
        );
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
        runner_line_state(&mut self.output, y, indices, mask);
    }
    fn audio(&mut self, samples: &[u8]) {
        runner_audio_state(&mut self.output, samples);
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
    let host_context = supren_nes::instance::HostContext::new(host);
    let mut slot = Box::<supren_nes::Nes<'_, OwnedRunnerHost<'_>>>::new_uninit();
    let failed = {
        let vm = unsafe { supren_nes::Nes::init_in_place(&mut slot, &host_context) }?;
        let region = vm.cartridge().region;
        vm.host_mut().output.region = region;
        if let Some(stats) = &mut vm.host_mut().rom_stats {
            stats.reset();
        }
        let config = RUNNER_CONFIG.get().expect("runner config initialized");
        for _ in 0..config.limit.max(1) {
            vm.run_frame();
            let (context, mut host) = vm.context_and_host();
            if let Some(stats) = &mut host.rom_stats {
                stats.finish_frame();
            }
            host.output.prg_ram = host.ram.to_vec();
            emit_frame(&mut host.output, context);
            let frame = host.output.frames;
            drop(host);
            if !config.input_masks.is_empty() {
                vm.set_buttons(next_buttons(frame));
            }
        }
        report_stats(
            &vm.host().output,
            vm.context(),
            vm.host().rom_stats.as_ref(),
        );
        let failed = vm.host().output.raw_write_failed;
        failed
    };
    unsafe { slot.assume_init_drop() };
    if failed {
        eprintln!("failed to write raw frame capture");
        Ok(2)
    } else {
        Ok(0)
    }
}

unsafe fn run_rom(args: &[String]) -> i32 {
    unsafe {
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
        let mut nes = nes_init();
        let state = Rc::new(RefCell::new(RunnerState::new()));
        runner_init_context(&mut nes, Rc::clone(&state));
        if nes_load_rom(&mut nes, &rom) != NES_OK {
            runner_deinit_context(&mut nes);
            nes_deinit(nes);
            return 2_i32;
        }
        runner_install_cpu_bus(&mut nes);
        nes_run(&mut nes);
        let raw_write_failed = state.borrow().raw_write_failed;
        report_stats(&state.borrow(), &nes, None);
        runner_clear_cpu_bus_for_unload(&mut nes);
        nes_unload_rom(&mut nes);
        runner_deinit_context(&mut nes);
        nes_deinit(nes);
        if raw_write_failed {
            eprintln!("failed to write raw frame capture");
            return 2_i32;
        }
        return 0_i32;
    }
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
        let host_context =
            supren_nes::instance::HostContext::new(supren_nes::bench::BenchHost::new(case));
        let mut slot = Box::<supren_nes::Nes<'_, supren_nes::bench::BenchHost>>::new_uninit();
        {
            let vm = match unsafe { supren_nes::Nes::init_in_place(&mut slot, &host_context) } {
                Ok(vm) => vm,
                Err(error) => {
                    eprintln!("cannot initialize benchmark: {error:?}");
                    ::std::process::exit(2);
                }
            };
            for _ in 0..frames {
                vm.run_frame();
            }
            println!(
                "digest={:08x} state={:08x}",
                vm.host().digest(),
                supren_nes::bench::state_digest(vm)
            );
        }
        unsafe { slot.assume_init_drop() };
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
