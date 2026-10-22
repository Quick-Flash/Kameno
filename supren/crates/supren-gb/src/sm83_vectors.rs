/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::core::IoReg;
use std::{
    boxed::Box,
    fs,
    path::{Path, PathBuf},
    println,
    string::String,
    vec::Vec,
};

use serde::Deserialize;

use crate::{core, sm83_test_bus};

const VECTOR_FILE_COUNT: usize = 500;
const VECTORS_PER_FILE: usize = 1_000;

fn empty_bootrom(_gb: &mut core::gb_s, _address: u32) -> u8 {
    0
}

#[derive(Deserialize)]
struct Vector {
    name: String,
    initial: State,
    #[serde(rename = "final")]
    final_state: State,
    cycles: Vec<Cycle>,
}

#[derive(Deserialize)]
struct State {
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    f: u8,
    h: u8,
    l: u8,
    pc: u16,
    sp: u16,
    #[serde(default)]
    ram: Vec<(u16, u8)>,
}

#[derive(Deserialize)]
struct Cycle(Option<u16>, Option<u8>, String);

fn vector_dir() -> PathBuf {
    let path = std::env::var_os("SUPREN_SM83_VECTOR_DIR")
        .expect("run `python3 tools/emulators/sm83.py fetch` first");
    PathBuf::from(path)
}

fn vector_files(directory: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    files
}

unsafe fn set_registers(gb: &mut core::gb_s, state: &State) {
    gb.cpu_reg.a = state.a;
    gb.cpu_reg.bc.reg = u16::from_be_bytes([state.b, state.c]);
    gb.cpu_reg.de.reg = u16::from_be_bytes([state.d, state.e]);
    gb.cpu_reg.hl.reg = u16::from_be_bytes([state.h, state.l]);
    gb.cpu_reg.f.reg = state.f;
    gb.cpu_reg.pc.reg = state.pc;
    gb.cpu_reg.sp.reg = state.sp;
}

unsafe fn registers_match(gb: &core::gb_s, state: &State) -> bool {
    // SAFETY: the test initializes every compared register before stepping.
    unsafe {
        gb.cpu_reg.a == state.a
            && gb.cpu_reg.bc.reg == u16::from_be_bytes([state.b, state.c])
            && gb.cpu_reg.de.reg == u16::from_be_bytes([state.d, state.e])
            && gb.cpu_reg.hl.reg == u16::from_be_bytes([state.h, state.l])
            && gb.cpu_reg.f.reg == state.f
            && gb.cpu_reg.pc.reg == state.pc
            && gb.cpu_reg.sp.reg == state.sp
    }
}

fn compare_vector(vector: &Vector, gb: &mut core::gb_s, bus: &mut sm83_test_bus::FlatBus) {
    bus.reset_case();
    for &(address, value) in &vector.initial.ram {
        bus.initialize(address, value);
    }

    unsafe {
        core::gb_reset(gb);
        set_registers(gb, &vector.initial);
        gb.counter.div_count = 0;
        gb.counter.lcd_count = 0;
        gb.counter.tima_count = 0;
        gb.counter.serial_count = 0;
        gb.counter.rtc_count = 0;
        gb.counter.lcd_off_count = 0;
        gb.hram_io[core::IO_DIV] = IoReg(0);
        gb.hram_io[core::IO_LCDC] = IoReg(0);
        gb.hram_io[core::IO_TAC] = IoReg(0);
        gb.hram_io[core::IO_IF] = IoReg(0);
        gb.hram_io[core::IO_IE] = IoReg(0);
        gb.cgb.cgbMode = 0;
        gb.cgb.doubleSpeed = 0;
        gb.cgb.doubleSpeedPrep = 0;
        gb.cgb.dmaActive = 0;
        gb.cgb.dmaMode = 0;
        gb.cgb.dmaSize = 0;
        gb.cgb.dmaSource = 0;
        gb.cgb.dmaDest = 0;
        gb.mbc = core::Mbc::RomOnly;
        gb.flags.gb_frame = (false);
        gb.flags.gb_halt = (false);
        gb.flags.gb_ime = (false);
        gb.flags.lcd_blank = (true);

        let _active_bus = sm83_test_bus::activate(bus);
        core::__gb_step_cpu_x(gb);

        assert!(
            registers_match(gb, &vector.final_state),
            "{}: registers differ; actual AF={:02x}{:02x} BC={:04x} DE={:04x} HL={:04x} SP={:04x} PC={:04x}, expected AF={:02x}{:02x} BC={:02x}{:02x} DE={:02x}{:02x} HL={:02x}{:02x} SP={:04x} PC={:04x}",
            vector.name,
            gb.cpu_reg.a,
            gb.cpu_reg.f.reg,
            gb.cpu_reg.bc.reg,
            gb.cpu_reg.de.reg,
            gb.cpu_reg.hl.reg,
            gb.cpu_reg.sp.reg,
            gb.cpu_reg.pc.reg,
            vector.final_state.a,
            vector.final_state.f,
            vector.final_state.b,
            vector.final_state.c,
            vector.final_state.d,
            vector.final_state.e,
            vector.final_state.h,
            vector.final_state.l,
            vector.final_state.sp,
            vector.final_state.pc,
        );

        for &(address, value) in &vector.final_state.ram {
            assert_eq!(
                bus.memory[address as usize], value,
                "{}: memory[0x{address:04x}] differs",
                vector.name,
            );
        }

        let expected_cycles: Vec<_> = vector
            .cycles
            .iter()
            .filter(|cycle| cycle.2 == "r-m" || cycle.2 == "-wm")
            .collect();
        assert_eq!(
            bus.accesses.len(),
            expected_cycles.len(),
            "{}: bus access count differs; actual {:?}, expected {:?}",
            vector.name,
            bus.accesses,
            expected_cycles
                .iter()
                .map(|cycle| (cycle.0, cycle.1, cycle.2.as_str()))
                .collect::<Vec<_>>(),
        );
        for (actual, expected) in bus.accesses.iter().zip(expected_cycles) {
            let expected_write = expected.2 == "-wm";
            assert_eq!(
                actual.write, expected_write,
                "{}: bus direction differs at 0x{:04x}",
                vector.name, actual.address,
            );
            if let Some(address) = expected.0 {
                assert_eq!(
                    actual.address, address,
                    "{}: bus address differs",
                    vector.name,
                );
            }
            if let Some(data) = expected.1 {
                assert_eq!(actual.data, data, "{}: bus data differs", vector.name);
            }
        }

        // RGBDS leaves STOP and HALT elapsed cycles unspecified. Keep state,
        // memory, and bus checks; compare elapsed cycles only when defined.
        if !vector.name.starts_with("10 ") && !vector.name.starts_with("76 ") {
            let elapsed_t_cycles = gb.counter.div_count as usize + gb.hram_io[core::IO_DIV].0 as usize * 256;
            assert_eq!(
                elapsed_t_cycles,
                vector.cycles.len() * 4,
                "{}: elapsed T-cycles differ",
                vector.name,
            );
        }
    }
}

#[test]
#[ignore = "run through python3 tools/emulators/sm83.py test"]
fn all_single_step_vectors() {
    let directory = vector_dir();
    let files = vector_files(&directory);
    assert_eq!(
        files.len(),
        VECTOR_FILE_COUNT,
        "missing or extra opcode files"
    );

    let mut gb: Box<core::gb_s> = unsafe { Box::new(std::mem::zeroed()) };
    gb.gb_bootrom_read = Some(empty_bootrom);
    let mut bus = sm83_test_bus::FlatBus::new();
    let mut count = 0;
    for path in files {
        let contents =
            fs::read(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let vectors: Vec<Vector> = serde_json::from_slice(&contents)
            .unwrap_or_else(|error| panic!("parse {}: {error}", path.display()));
        assert_eq!(vectors.len(), VECTORS_PER_FILE, "{}", path.display());
        for vector in &vectors {
            compare_vector(vector, &mut gb, &mut bus);
            count += 1;
        }
    }
    assert_eq!(count, VECTOR_FILE_COUNT * VECTORS_PER_FILE);
    println!("SM83 vectors passed: {count}");
}

static ROM_AT_ZERO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn rom_at_zero(_gb: &mut core::gb_s, address: u32) -> u8 {
    if address == 0 {
        ROM_AT_ZERO.load(std::sync::atomic::Ordering::Relaxed)
    } else {
        0
    }
}

/// Mapped-bus check of the 16-bit read at `0xFFFF`, using SM83 vectors as the
/// expected source. Each case that begins at PC `0xFFFF` with both bytes in its
/// initial RAM must read `ram[0x0000] << 8 | ram[0xFFFF]`.
#[test]
#[ignore = "requires SUPREN_SM83_VECTOR_DIR; run through tools/emulators/sm83.py"]
fn mapped_read16_at_ffff_matches_vectors() {
    let directory = vector_dir();
    let mut checked = 0usize;
    for file in vector_files(&directory) {
        let text = std::fs::read_to_string(&file).expect("read vector file");
        let vectors: Vec<Vector> = serde_json::from_str(&text).expect("parse vector file");
        for vector in vectors {
            if vector.initial.pc != 0xffff {
                continue;
            }
            let ram = &vector.initial.ram;
            let byte_at = |address: u16| ram.iter().find(|(a, _)| *a == address).map(|(_, v)| *v);
            let (Some(zero), Some(last)) = (byte_at(0x0000), byte_at(0xffff)) else {
                continue;
            };
            ROM_AT_ZERO.store(zero, std::sync::atomic::Ordering::Relaxed);
            let mut gb: std::boxed::Box<core::gb_s> =
                std::boxed::Box::new(unsafe { std::mem::zeroed() });
            gb.gb_rom_read = Some(rom_at_zero);
            gb.set_boot(1);
            gb.set_interrupt_enable(last);
            // SAFETY: this test owns the mapped machine exclusively.
            let value = unsafe { core::__gb_read16(&mut gb, 0xffff) };
            let expected = u16::from(zero) << 8 | u16::from(last);
            assert_eq!(value, expected, "vector {} in {}", vector.name, file.display());
            checked += 1;
        }
    }
    assert!(checked > 0, "no FFFF vector cases were checked");
    std::eprintln!("mapped 16-bit FFFF reads checked against vectors: {checked}");
}
