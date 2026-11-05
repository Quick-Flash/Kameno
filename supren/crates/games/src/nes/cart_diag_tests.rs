/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Frame-exact cache comparison and host-only NES cartridge profiles.
//!
//! Commercial corpus commands use extracted `.nes` files because the ROM
//! library is stored as ZIP archives:
//! `NES_ROMS=/path/game1.nes:/path/game2.nes cargo test -p supren-games
//!   commercial_cache_matches_direct --release -- --ignored --nocapture`

extern crate std;

use core::mem::MaybeUninit;
use std::vec;
use std::{
    boxed::Box,
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    string::ToString,
    sync::Mutex,
    time::Instant,
    vec::Vec,
};

use super::host::PRG_RAM_BYTES;
use crate::gameboy::{
    cart::cache::{CacheTables, SectorCache},
    store::{EXTENTS_MAX, Extent, OpenError, RomFolder, RomLayout, RomName, RomStore, SECTOR},
};
use supren_nes::instance::{Host, HostContext, Nes};

const CACHE_POOL_BYTES: usize = 64 * 1024;
const FRAMES: usize = 3600;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
struct FrameOutput {
    pixels: u64,
    audio: u64,
    lines: u16,
    samples: u16,
    state: u64,
}

#[derive(Clone, Debug)]
struct FrameStats {
    unique_pages: Vec<u32>,
    rom_reads: u32,
    miss_lbas: Vec<u32>,
}

struct ReplayResult {
    output: Vec<FrameOutput>,
    stats: Vec<FrameStats>,
    prg_ram: Vec<u8>,
    chr_ram: Vec<u8>,
    battery: Vec<u8>,
    elapsed: std::time::Duration,
}

struct MemoryStore {
    bytes: &'static [u8],
    lbas: Mutex<Vec<u32>>,
}

impl RomStore for MemoryStore {
    fn acquire(&self) -> bool {
        true
    }

    fn list(&self, _folder: RomFolder, _names: &mut [RomName]) -> Option<usize> {
        Some(0)
    }

    fn open(
        &self,
        _folder: RomFolder,
        _name: &RomName,
        _layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        Err(OpenError::NotFound)
    }

    fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
        self.lbas.lock().unwrap().push(lba);
        let start = lba as usize * SECTOR;
        if start >= self.bytes.len() {
            return false;
        }
        for (index, byte) in out.iter_mut().enumerate() {
            *byte = self.bytes.get(start + index).copied().unwrap_or(0);
        }
        true
    }

    fn write_sectors(&self, _lba: u32, _data: &[u8]) -> bool {
        false
    }

    fn open_save(
        &self,
        _folder: RomFolder,
        _name: &RomName,
        _len: u32,
        _layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        Err(OpenError::NotFound)
    }
}

enum RomBacking {
    Direct(&'static [u8]),
    Cached(SectorCache),
}

struct ReplayHost<const PREFETCH: bool, const LINE_JOBS: bool> {
    backing: RomBacking,
    prg_ram: &'static mut [u8; PRG_RAM_BYTES],
    chr_ram: &'static mut [u8; 8192],
    pixels_hash: u64,
    audio_hash: u64,
    lines: u16,
    samples: u16,
    rom_reads: u32,
    touched: BTreeSet<u32>,
    collect_pages: bool,
    output: Vec<FrameOutput>,
    stats: Vec<FrameStats>,
}

impl<const PREFETCH: bool, const LINE_JOBS: bool> ReplayHost<PREFETCH, LINE_JOBS> {
    fn new(
        backing: RomBacking,
        prg_ram: &'static mut [u8; PRG_RAM_BYTES],
        chr_ram: &'static mut [u8; 8192],
        collect_pages: bool,
    ) -> Self {
        Self {
            backing,
            prg_ram,
            chr_ram,
            pixels_hash: FNV_OFFSET,
            audio_hash: FNV_OFFSET,
            lines: 0,
            samples: 0,
            rom_reads: 0,
            touched: BTreeSet::new(),
            collect_pages,
            output: Vec::new(),
            stats: Vec::new(),
        }
    }

    fn hash(hash: &mut u64, byte: u8) {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }

    fn finish_frame(&mut self, miss_lbas: Vec<u32>, state: u64) {
        self.output.push(FrameOutput {
            pixels: self.pixels_hash,
            audio: self.audio_hash,
            lines: self.lines,
            samples: self.samples,
            state,
        });
        self.stats.push(FrameStats {
            unique_pages: self.touched.iter().copied().collect(),
            rom_reads: self.rom_reads,
            miss_lbas,
        });
        self.pixels_hash = FNV_OFFSET;
        self.audio_hash = FNV_OFFSET;
        self.lines = 0;
        self.samples = 0;
        self.rom_reads = 0;
        self.touched.clear();
    }

    fn reset_playback_stats(&mut self) {
        self.rom_reads = 0;
        self.touched.clear();
    }
}

impl<const PREFETCH: bool, const LINE_JOBS: bool> Host for ReplayHost<PREFETCH, LINE_JOBS> {
    const ROM_PREFETCH: bool = PREFETCH;
    const LINE_JOBS: bool = LINE_JOBS;

    fn draw_line_job(&mut self, y: u16, job: &supren_nes::output::LineJob) -> bool {
        let mut indices = [0; 256];
        supren_nes::nes::render_line_job(job, &mut indices);
        self.draw_line(y, &indices, job.mask);
        true
    }

    fn rom_prefetch(&mut self, offset: u32, out: &mut [u8; 16]) -> bool {
        if !PREFETCH || self.collect_pages {
            return false;
        }
        match &self.backing {
            RomBacking::Cached(cache) => cache.copy_rom_line(offset, out),
            RomBacking::Direct(_) => false,
        }
    }

    fn rom_len(&self) -> u32 {
        match &self.backing {
            RomBacking::Direct(bytes) => bytes.len() as u32,
            RomBacking::Cached(cache) => cache.rom_len(),
        }
    }

    fn rom_read(&mut self, offset: u32) -> u8 {
        self.rom_reads += 1;
        if self.collect_pages {
            self.touched.insert(offset / SECTOR as u32);
        }
        match &mut self.backing {
            RomBacking::Direct(bytes) => bytes.get(offset as usize).copied().unwrap_or(0xff),
            RomBacking::Cached(cache) => cache.read_rom(offset),
        }
    }

    fn rom_read_row(&mut self, offset: u32) -> u16 {
        if self.collect_pages {
            return u16::from(self.rom_read(offset))
                | (u16::from(self.rom_read(offset.wrapping_add(8))) << 8);
        }
        match &mut self.backing {
            RomBacking::Direct(bytes) => {
                u16::from(bytes.get(offset as usize).copied().unwrap_or(0xff))
                    | (u16::from(
                        bytes
                            .get(offset.wrapping_add(8) as usize)
                            .copied()
                            .unwrap_or(0xff),
                    ) << 8)
            }
            RomBacking::Cached(cache) => cache.read_rom_row(offset),
        }
    }

    fn prg_ram_len(&self) -> u32 {
        self.prg_ram.len() as u32
    }

    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.prg_ram
            .get(usize::from(offset))
            .copied()
            .unwrap_or(0xff)
    }

    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        if let Some(byte) = self.prg_ram.get_mut(usize::from(offset)) {
            *byte = value;
        }
    }

    fn chr_ram_len(&self) -> u32 {
        self.chr_ram.len() as u32
    }

    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram.get(offset as usize).copied().unwrap_or(0xff)
    }

    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        if let Some(byte) = self.chr_ram.get_mut(offset as usize) {
            *byte = value;
        }
    }

    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        Self::hash(&mut self.pixels_hash, y as u8);
        Self::hash(&mut self.pixels_hash, (y >> 8) as u8);
        Self::hash(&mut self.pixels_hash, mask);
        for &pixel in indices {
            Self::hash(&mut self.pixels_hash, pixel);
        }
        self.lines += 1;
    }

    fn audio(&mut self, samples: &[u8]) {
        for &sample in samples {
            Self::hash(&mut self.audio_hash, sample);
        }
        self.samples += samples.len() as u16;
    }
}

fn layout(len: usize) -> RomLayout {
    let sectors = len.div_ceil(SECTOR);
    let mut layout = RomLayout {
        len: len as u32,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 1,
    };
    layout.extents[0] = Extent {
        file_sector: 0,
        lba: 0,
        sectors: sectors as u32,
    };
    layout
}

fn run(rom: &'static [u8], cached: bool, frames: usize, collect_pages: bool) -> ReplayResult {
    run_mode(rom, cached, frames, collect_pages, false)
}

fn run_mode(
    rom: &'static [u8],
    cached: bool,
    frames: usize,
    collect_pages: bool,
    line_jobs: bool,
) -> ReplayResult {
    match (cached && !collect_pages, line_jobs) {
        (true, true) => run_inner::<true, true>(rom, cached, frames, collect_pages),
        (true, false) => run_inner::<true, false>(rom, cached, frames, collect_pages),
        (false, true) => run_inner::<false, true>(rom, cached, frames, collect_pages),
        (false, false) => run_inner::<false, false>(rom, cached, frames, collect_pages),
    }
}

fn run_inner<const PREFETCH: bool, const LINE_JOBS: bool>(
    rom: &'static [u8],
    cached: bool,
    frames: usize,
    collect_pages: bool,
) -> ReplayResult {
    let store: &'static MemoryStore = Box::leak(Box::new(MemoryStore {
        bytes: rom,
        lbas: Mutex::new(Vec::new()),
    }));
    let backing = if cached {
        let pool = Box::leak(vec![0; CACHE_POOL_BYTES].into_boxed_slice());
        let tables = Box::leak(Box::new(CacheTables::ZERO));
        let mut cache = SectorCache::new(pool, tables, store, |_| {});
        cache.configure_rom(layout(rom.len()));
        cache.configure_ram(0, None).unwrap();
        RomBacking::Cached(cache)
    } else {
        RomBacking::Direct(rom)
    };
    let prg_ram = Box::leak(Box::new([0u8; PRG_RAM_BYTES]));
    let chr_ram = Box::leak(Box::new([0u8; 8192]));
    let host = ReplayHost::<PREFETCH, LINE_JOBS>::new(backing, prg_ram, chr_ram, collect_pages);
    let context = HostContext::new(host);
    let mut slot = Box::new(MaybeUninit::<Nes<'_, ReplayHost<PREFETCH, LINE_JOBS>>>::uninit());
    let vm = unsafe { Nes::init_in_place(&mut slot, &context) }.expect("initialize ROM");
    // Cartridge parsing and mapper bank setup can touch the whole image; keep
    // that transition separate from steady frame-cache measurements.
    vm.host_mut().reset_playback_stats();
    let started = Instant::now();
    let mut last_lba_index = store.lbas.lock().unwrap().len();
    for frame in 0..frames {
        // Reproducible input cadence: cycle A/B/Start/directions every 120f.
        let button = match (frame / 120) % 8 {
            0 => 1 << 0,
            1 => 1 << 1,
            2 => 1 << 2,
            3 => 1 << 3,
            4 => 1 << 4,
            5 => 1 << 5,
            6 => 1 << 6,
            _ => 1 << 7,
        };
        vm.set_buttons(button);
        vm.run_frame();
        let state = state_checksum(vm.context());
        let lbas = store.lbas.lock().unwrap();
        let current_lbas = lbas.len();
        let miss_lbas = lbas[last_lba_index..current_lbas].to_vec();
        last_lba_index = current_lbas;
        vm.host_mut().finish_frame(miss_lbas, state);
    }
    let elapsed = started.elapsed();
    let battery_len = vm.battery_len();
    let mut battery = vec![0; battery_len];
    let mut offset = 0;
    while offset < battery_len {
        let end = (offset + SECTOR).min(battery_len);
        vm.save_battery_chunk(offset, &mut battery[offset..end])
            .expect("read battery chunk");
        offset = end;
    }
    let vm_ref = &*vm;
    let host = vm_ref.host();
    let result = ReplayResult {
        output: host.output.clone(),
        stats: host.stats.clone(),
        prg_ram: host.prg_ram.to_vec(),
        chr_ram: host.chr_ram.to_vec(),
        battery,
        elapsed,
    };
    drop(host);
    let _ = vm;
    unsafe { slot.assume_init_drop() };
    result
}

fn state_checksum(context: &supren_nes::nes::Machine) -> u64 {
    let mut hash = FNV_OFFSET;
    let cpu = &context.cpu;
    for byte in [
        cpu.a,
        cpu.x,
        cpu.y,
        cpu.sp,
        cpu.pc as u8,
        (cpu.pc >> 8) as u8,
        cpu.status.bits(),
        context.irq.counter,
        context.irq.nmi,
        context.irq.nmi_delay,
        context.irq.pending,
        cpu.opcode,
        context.cart.write_burst,
        cpu.cycles as u8,
        (cpu.cycles >> 8) as u8,
    ] {
        ReplayHost::<false, false>::hash(&mut hash, byte);
    }
    for &byte in &context.cpu_ram {
        ReplayHost::<false, false>::hash(&mut hash, byte);
    }
    let ppu = &context.ppu;
    for byte in [
        ppu.control.bits(),
        ppu.mask.bits(),
        ppu.status.bits(),
        ppu.oam_addr,
        ppu.v.bits() as u8,
        (ppu.v.bits() >> 8) as u8,
        ppu.t.bits() as u8,
        (ppu.t.bits() >> 8) as u8,
        ppu.buffer,
    ] {
        ReplayHost::<false, false>::hash(&mut hash, byte);
    }
    for &byte in ppu.oam.bytes() {
        ReplayHost::<false, false>::hash(&mut hash, byte);
    }
    for offset in context
        .cart
        .prg_offsets
        .into_iter()
        .chain(context.cart.chr_offsets)
    {
        for byte in offset.to_le_bytes() {
            ReplayHost::<false, false>::hash(&mut hash, byte);
        }
    }
    hash
}

fn generated_nrom() -> &'static [u8] {
    let mut rom = vec![0u8; 16 + 32 * 1024 + 8 * 1024];
    rom[..4].copy_from_slice(b"NES\x1a");
    rom[4] = 2;
    rom[5] = 1;
    rom[16..19].copy_from_slice(&[0x4c, 0x00, 0x80]); // JMP $8000
    for vector in [0x7ffa, 0x7ffc, 0x7ffe] {
        rom[16 + vector + 1] = 0x80;
    }
    Box::leak(rom.into_boxed_slice())
}

fn rom_paths() -> Vec<PathBuf> {
    if let Ok(paths) = std::env::var("NES_ROMS") {
        return std::env::split_paths(&paths).collect();
    }
    if let Ok(dir) = std::env::var("NES_ROM_DIR") {
        let mut found = Vec::new();
        collect_roms(Path::new(&dir), &mut found);
        found.sort();
        assert!(
            !found.is_empty(),
            "NES_ROM_DIR has no extracted .nes files; library archives are ZIP files"
        );
        return found;
    }
    panic!("set NES_ROMS to colon-separated paths or NES_ROM_DIR to extracted ROM folder");
}

fn profile_rom_paths() -> Vec<PathBuf> {
    if let Ok(path) = std::env::var("NES_ROM") {
        return vec![PathBuf::from(path)];
    }
    rom_paths()
}

fn collect_roms(path: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(path).expect("read NES_ROM_DIR") {
        let entry = entry.expect("read ROM directory entry");
        let path = entry.path();
        if path.is_dir() {
            collect_roms(&path, found);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("nes"))
        {
            found.push(path);
        }
    }
}

fn percentile(values: &[u32], percentile: usize) -> u32 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let index = sorted
        .len()
        .saturating_mul(percentile)
        .div_ceil(100)
        .saturating_sub(1);
    sorted.get(index).copied().unwrap_or(0)
}

fn rolling_unique_60(stats: &[FrameStats]) -> Vec<u32> {
    let mut counts = std::collections::BTreeMap::<u32, u8>::new();
    let mut rolling = Vec::new();
    for (index, frame) in stats.iter().enumerate() {
        for &page in &frame.unique_pages {
            *counts.entry(page).or_default() += 1;
        }
        if index >= 60 {
            for &page in &stats[index - 60].unique_pages {
                if let Some(count) = counts.get_mut(&page) {
                    *count -= 1;
                    if *count == 0 {
                        counts.remove(&page);
                    }
                }
            }
        }
        if index >= 59 {
            rolling.push(counts.len() as u32);
        }
    }
    rolling
}

#[test]
fn cache_matches_direct_on_generated_nrom() {
    let rom = generated_nrom();
    let direct = run(rom, false, 60, false);
    let cached = run(rom, true, 60, false);
    assert_eq!(direct.output, cached.output);
    assert_eq!(direct.prg_ram, cached.prg_ram);
    assert_eq!(direct.chr_ram, cached.chr_ram);
    assert!(
        direct
            .output
            .iter()
            .all(|f| f.lines == 240 && f.samples == 735)
    );
}

/// Commercial corpus run: set `NES_ROMS` to approved, extracted games.
/// Executes the same 3,600-frame input sequence through direct and cached ROM
/// reads, then compares every frame's full-line and audio hashes plus RAM.
#[test]
#[ignore = "set NES_ROMS to extracted commercial ROM paths; 3,600 frames each"]
fn commercial_cache_matches_direct() {
    for path in rom_paths() {
        let name = path.display().to_string();
        let rom = Box::leak(fs::read(&path).expect("read ROM").into_boxed_slice());
        let direct = run(rom, false, FRAMES, false);
        let cached = run(rom, true, FRAMES, false);
        assert_eq!(direct.output, cached.output, "frame output for {name}");
        assert_eq!(direct.prg_ram, cached.prg_ram, "PRG RAM for {name}");
        assert_eq!(direct.chr_ram, cached.chr_ram, "CHR RAM for {name}");
        assert_eq!(direct.battery, cached.battery, "battery payload for {name}");
        std::println!(
            "{name}: {FRAMES} frames equal, {:.1} us/frame direct {:.1} us/frame cached",
            direct.elapsed.as_secs_f64() * 1e6 / FRAMES as f64,
            cached.elapsed.as_secs_f64() * 1e6 / FRAMES as f64
        );
    }
}

#[test]
#[ignore = "set NES_ROMS to extracted Punch-Out!! and Kirby's Adventure ROMs"]
fn line_jobs_match_direct_for_punch_and_kirby() {
    let paths = rom_paths();
    for needle in ["punch", "kirby"] {
        let path = paths
            .iter()
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.to_ascii_lowercase().contains(needle))
            })
            .unwrap_or_else(|| panic!("NES_ROMS lacks {needle} ROM"));
        let name = path.display().to_string();
        let rom = Box::leak(fs::read(path).expect("read ROM").into_boxed_slice());
        let direct = run_mode(rom, false, FRAMES, false, false);
        let jobs = run_mode(rom, true, FRAMES, false, true);
        assert_eq!(direct.output, jobs.output, "frame output for {name}");
        assert_eq!(direct.prg_ram, jobs.prg_ram, "PRG RAM for {name}");
        assert_eq!(direct.chr_ram, jobs.chr_ram, "CHR RAM for {name}");
        assert_eq!(direct.battery, jobs.battery, "battery payload for {name}");
        std::println!(
            "{name}: line-job output equal over {FRAMES} frames, {:.1} us/frame direct {:.1} us/frame line-job",
            direct.elapsed.as_secs_f64() * 1e6 / FRAMES as f64,
            jobs.elapsed.as_secs_f64() * 1e6 / FRAMES as f64
        );
    }
}

/// Cache/ROM locality profile. `NES_ROM=/path/game.nes cargo test -p
/// supren-games nes::cart_diag_tests::working_set --release -- --ignored --nocapture`
#[test]
#[ignore = "set NES_ROM to one extracted ROM"]
fn working_set() {
    for path in profile_rom_paths() {
        let name = path.display().to_string();
        let rom = Box::leak(fs::read(&path).expect("read ROM").into_boxed_slice());
        let run = run(rom, true, FRAMES, true);
        let per_frame: Vec<u32> = run
            .stats
            .iter()
            .map(|f| f.unique_pages.len() as u32)
            .collect();
        let reads_per_frame: Vec<u32> = run.stats.iter().map(|f| f.rom_reads).collect();
        let rolling = rolling_unique_60(&run.stats);
        std::println!(
            "{name}: unique ROM pages/frame p50={} p95={} max={}; reads/frame p50={} p95={} max={}; rolling 60f p50={} p95={} max={}",
            percentile(&per_frame, 50),
            percentile(&per_frame, 95),
            per_frame.iter().copied().max().unwrap_or(0),
            percentile(&reads_per_frame, 50),
            percentile(&reads_per_frame, 95),
            reads_per_frame.iter().copied().max().unwrap_or(0),
            percentile(&rolling, 50),
            percentile(&rolling, 95),
            rolling.iter().copied().max().unwrap_or(0)
        );
    }
}

/// Per-frame cache miss burst profile for one extracted ROM.
#[test]
#[ignore = "set NES_ROM to one extracted ROM"]
fn miss_bursts() {
    for path in profile_rom_paths() {
        let name = path.display().to_string();
        let rom = Box::leak(fs::read(&path).expect("read ROM").into_boxed_slice());
        let run = run(rom, true, FRAMES, false);
        let misses: Vec<usize> = run.stats.iter().map(|f| f.miss_lbas.len()).collect();
        let total: usize = misses.iter().sum();
        let sequential: usize = run
            .stats
            .iter()
            .flat_map(|f| f.miss_lbas.windows(2))
            .filter(|w| w[1] == w[0] + 1)
            .count();
        let crowded = misses.iter().filter(|&&n| n >= 20).count();
        std::println!(
            "{name}: misses total {total} max {} frames>=20 {crowded} sequential {sequential}",
            misses.iter().copied().max().unwrap_or(0)
        );
    }
}

/// End-to-end host replay average. Instrumentation keeps page sets disabled.
#[test]
#[ignore = "set NES_ROM to one extracted ROM"]
fn host_speed() {
    for path in profile_rom_paths() {
        let name = path.display().to_string();
        let rom = Box::leak(fs::read(&path).expect("read ROM").into_boxed_slice());
        let run = run(rom, true, FRAMES, false);
        std::println!(
            "{name}: {:.1} us/frame through 64 KiB SectorCache; {} sectors read",
            run.elapsed.as_secs_f64() * 1e6 / FRAMES as f64,
            run.stats.iter().map(|f| f.miss_lbas.len()).sum::<usize>()
        );
    }
}
