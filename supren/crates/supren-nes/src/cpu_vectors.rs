/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SingleStepTests 65x02 `nes6502` vectors, run through `tools/emulators/nes6502.py`.
//! Compares registers, listed memory, stray writes and the cycle count.
//! Every CPU access goes through the flat test bus, so every case runs. The
//! logged access order is scored against the vectors' cycle list but does not
//! gate: the core does not model one bus access per cycle.

use std::{
    alloc::{alloc_zeroed, Layout},
    boxed::Box,
    format, fs,
    path::PathBuf,
    println,
    string::String,
    time::Instant,
    vec::Vec,
};

use crate::cpu_test_bus::{self, BusAccess, FlatBus};
use crate::nes_cpu::{nes_opcode, nes_t};

const VECTOR_FILE_COUNT: usize = 256;
const VECTORS_PER_FILE: usize = 10_000;

/// Run and scored but not gating. Reasons in docs/emulators/nes-6502-vectors.md:
/// unstable opcodes, and JAM (hardware locks up; vectors record a convention;
/// no game executes them).
const PROBES: [u8; 17] = [
    0x8b, 0xab, 0x9b, 0x93, 0x9f, // unstable
    0x02, 0x12, 0x22, 0x32, 0x42, 0x52, 0x62, 0x72, 0x92, 0xb2, 0xd2, 0xf2, // JAM
];

/// Failure label when P differs only in bit 4 (B, which is not stored on
/// silicon). Still a failure; counted separately for diagnosis.
const B_ONLY: &str = "P bit 4 only";

/// B1c rule: BRK and PHP leave B set in the live P and RTI keeps the pulled
/// bit 4. Software cannot read live B (every push forces it; proof in
/// docs/emulators/nes-6502-vectors.md, B1c), so for these opcodes only live
/// P bit 4 is not compared. The pushed byte is still compared as memory.
const LIVE_B_RULE: [u8; 3] = [0x00, 0x08, 0x40];

#[derive(Default)]
struct State {
    pc: u16,
    s: u8,
    a: u8,
    x: u8,
    y: u8,
    p: u8,
    ram: Vec<(u16, u8)>,
}

#[derive(Default)]
struct Vector {
    name: String,
    initial: State,
    final_state: State,
    /// (address, value, write)
    cycles: Vec<(u16, u8, bool)>,
}

/// Minimal reader for the fixed vector schema; panics on anything else.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn peek(&mut self) -> u8 {
        while matches!(self.bytes[self.at], b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
        self.bytes[self.at]
    }

    fn eat(&mut self, byte: u8) {
        let found = self.peek();
        assert_eq!(
            found, byte,
            "vector JSON: expected '{}' at byte {}",
            byte as char, self.at
        );
        self.at += 1;
    }

    fn string(&mut self) -> &'a [u8] {
        self.eat(b'"');
        let start = self.at;
        while self.bytes[self.at] != b'"' {
            assert_ne!(
                self.bytes[self.at], b'\\',
                "vector JSON: escapes not expected"
            );
            self.at += 1;
        }
        self.at += 1;
        &self.bytes[start..self.at - 1]
    }

    fn number(&mut self) -> u32 {
        self.peek();
        let start = self.at;
        let mut value = 0u32;
        while self.bytes[self.at].is_ascii_digit() {
            value = value * 10 + u32::from(self.bytes[self.at] - b'0');
            self.at += 1;
        }
        assert!(
            self.at > start,
            "vector JSON: number expected at byte {start}"
        );
        value
    }

    fn u8(&mut self) -> u8 {
        u8::try_from(self.number()).expect("vector JSON: byte out of range")
    }

    fn u16(&mut self) -> u16 {
        u16::try_from(self.number()).expect("vector JSON: address out of range")
    }

    fn list(&mut self, mut item: impl FnMut(&mut Self)) {
        self.eat(b'[');
        if self.peek() == b']' {
            self.at += 1;
            return;
        }
        loop {
            item(self);
            if self.peek() == b',' {
                self.at += 1;
            } else {
                self.eat(b']');
                return;
            }
        }
    }

    fn object(&mut self, mut field: impl FnMut(&mut Self, &[u8])) {
        self.eat(b'{');
        loop {
            let key = self.string();
            self.eat(b':');
            field(self, key);
            if self.peek() == b',' {
                self.at += 1;
            } else {
                self.eat(b'}');
                return;
            }
        }
    }

    fn state(&mut self, state: &mut State) {
        state.ram.clear();
        self.object(|reader, key| match key {
            b"pc" => state.pc = reader.u16(),
            b"s" => state.s = reader.u8(),
            b"a" => state.a = reader.u8(),
            b"x" => state.x = reader.u8(),
            b"y" => state.y = reader.u8(),
            b"p" => state.p = reader.u8(),
            b"ram" => reader.list(|reader| {
                reader.eat(b'[');
                let address = reader.u16();
                reader.eat(b',');
                let value = reader.u8();
                reader.eat(b']');
                state.ram.push((address, value));
            }),
            other => panic!(
                "vector JSON: unknown state key {}",
                String::from_utf8_lossy(other)
            ),
        });
    }

    fn vector(&mut self, vector: &mut Vector) {
        vector.cycles.clear();
        self.object(|reader, key| match key {
            b"name" => {
                vector.name.clear();
                vector
                    .name
                    .push_str(core::str::from_utf8(reader.string()).unwrap());
            }
            b"initial" => reader.state(&mut vector.initial),
            b"final" => reader.state(&mut vector.final_state),
            b"cycles" => reader.list(|reader| {
                reader.eat(b'[');
                let address = reader.u16();
                reader.eat(b',');
                let value = reader.u8();
                reader.eat(b',');
                let write = match reader.string() {
                    b"read" => false,
                    b"write" => true,
                    other => panic!("vector JSON: cycle type {}", String::from_utf8_lossy(other)),
                };
                reader.eat(b']');
                vector.cycles.push((address, value, write));
            }),
            other => panic!(
                "vector JSON: unknown key {}",
                String::from_utf8_lossy(other)
            ),
        });
    }
}

fn vector_files() -> Vec<PathBuf> {
    let directory = PathBuf::from(
        std::env::var_os("SUPREN_NES6502_VECTOR_DIR")
            .expect("run `python3 tools/emulators/nes6502.py fetch` first"),
    );
    let mut files: Vec<_> = fs::read_dir(&directory)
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

/// Every address the case names (RAM lists and bus cycles), sorted, unique.
fn listed_addresses(vector: &Vector, out: &mut Vec<u16>) {
    out.clear();
    out.extend(vector.initial.ram.iter().map(|&(address, _)| address));
    out.extend(vector.final_state.ram.iter().map(|&(address, _)| address));
    out.extend(vector.cycles.iter().map(|&(address, _, _)| address));
    out.sort_unstable();
    out.dedup();
}

/// Initial memory value at `address` (unlisted cells are zero).
fn initial_byte(vector: &Vector, address: u16) -> u8 {
    vector
        .initial
        .ram
        .iter()
        .find(|&&(listed, _)| listed == address)
        .map_or(0, |&(_, value)| value)
}

/// 93 (zp),Y, 9B/9F abs,Y: does base + Y cross a page?
fn sha_page_cross(vector: &Vector, opcode: u8) -> bool {
    let pc = vector.initial.pc;
    let operand = initial_byte(vector, pc.wrapping_add(1));
    let base = if opcode == 0x93 {
        u16::from(initial_byte(vector, u16::from(operand)))
            | u16::from(initial_byte(vector, u16::from(operand.wrapping_add(1)))) << 8
    } else {
        u16::from(operand) | u16::from(initial_byte(vector, pc.wrapping_add(2))) << 8
    };
    (base & 0xff) + u16::from(vector.initial.y) > 0xff
}

fn state_text(state: &State) -> String {
    format!(
        "PC={:04x} S={:02x} A={:02x} X={:02x} Y={:02x} P={:02x} ram={:x?}",
        state.pc, state.s, state.a, state.x, state.y, state.p, state.ram
    )
}

/// Runs one case; returns the first difference, or whether the case passed
/// only through the live-B rule.
fn run_case(
    vector: &Vector,
    nes: &mut nes_t,
    bus: &mut FlatBus,
    listed: &[u16],
    live_b_rule: bool,
) -> Result<bool, String> {
    bus.reset_case();
    for &(address, value) in &vector.initial.ram {
        bus.initialize(address, value);
    }
    let initial = &vector.initial;
    let cpu = &mut nes.nes_cpu;
    cpu.PC = initial.pc;
    cpu.SP = initial.s;
    cpu.A = initial.a;
    cpu.X = initial.x;
    cpu.Y = initial.y;
    cpu.c2rust_unnamed.P = initial.p;
    cpu.cycles = 0;
    cpu.irq_nmi = 0;
    cpu.irq_nmi_delay = 0;
    cpu.irq_pending = 0;
    nes.nes_apu.irq_line = 0;

    // One instruction: the loop runs while 1 > cycles, then subtracts 1.
    {
        let _active = cpu_test_bus::activate(bus);
        // SAFETY: nes is a zeroed, fully owned context; every CPU access goes
        // to the active flat bus.
        unsafe { nes_opcode(nes, 1) };
    }
    let elapsed = usize::from(nes.nes_cpu.cycles.wrapping_add(1));

    let expected = &vector.final_state;
    // SAFETY: P is a plain byte view of the flag union.
    let p = unsafe { nes.nes_cpu.c2rust_unnamed.P };
    let cpu = &nes.nes_cpu;
    let actual = State {
        pc: cpu.PC,
        s: cpu.SP,
        a: cpu.A,
        x: cpu.X,
        y: cpu.Y,
        p,
        ram: expected
            .ram
            .iter()
            .map(|&(address, _)| (address, bus.memory[address as usize]))
            .collect(),
    };
    let mut problems = Vec::new();
    let b_only = actual.p != expected.p;
    if (
        actual.pc,
        actual.s,
        actual.a,
        actual.x,
        actual.y,
        actual.p & !0x10,
    ) != (
        expected.pc,
        expected.s,
        expected.a,
        expected.x,
        expected.y,
        expected.p & !0x10,
    ) {
        problems.push("registers");
    } else if b_only && !live_b_rule {
        problems.push(B_ONLY);
    }
    if actual.ram != expected.ram {
        problems.push("memory");
    }
    if elapsed != vector.cycles.len() {
        problems.push("cycles");
    }
    let stray_bus: Vec<_> = bus
        .accesses
        .iter()
        .filter(|access| access.write && listed.binary_search(&access.address).is_err())
        .map(|access| access.address)
        .collect();
    if !stray_bus.is_empty() {
        problems.push("stray write");
    }
    if problems.is_empty() {
        return Ok(b_only);
    }
    Err(format!(
        "{} [{}]\n    initial  {}\n    expected {} cycles={}\n    actual   {} cycles={}{}",
        vector.name,
        problems.join(", "),
        state_text(initial),
        state_text(expected),
        vector.cycles.len(),
        state_text(&actual),
        elapsed,
        if stray_bus.is_empty() {
            String::new()
        } else {
            format!(" stray writes={stray_bus:x?}")
        },
    ))
}

#[derive(Default)]
struct Score {
    run: usize,
    passed: usize,
    b_only: usize,
    /// Passed only because live P bit 4 is not compared (LIVE_B_RULE).
    live_b: usize,
    /// Logged bus accesses equal the vectors' cycle list exactly.
    bus_order: usize,
    /// 93/9B/9F only: page-crossing cases, and failures that do not cross.
    crossing: usize,
    failed_not_crossing: usize,
    first_failure: Option<String>,
}

fn same_bus_order(accesses: &[BusAccess], cycles: &[(u16, u8, bool)]) -> bool {
    accesses.len() == cycles.len()
        && accesses
            .iter()
            .zip(cycles)
            .all(|(access, &(address, data, write))| {
                (access.address, access.data, access.write) == (address, data, write)
            })
}

#[test]
#[ignore = "run through python3 tools/emulators/nes6502.py test"]
fn all_single_step_vectors() {
    let started = Instant::now();
    let files = vector_files();
    assert_eq!(
        files.len(),
        VECTOR_FILE_COUNT,
        "missing or extra opcode files"
    );

    // SAFETY: nes_t is plain C data (integers, nullable pointers, Option fn
    // pointers); all-zero is the state the C harness starts from.
    let mut nes: Box<nes_t> = unsafe {
        let layout = Layout::new::<nes_t>();
        let pointer = alloc_zeroed(layout).cast::<nes_t>();
        assert!(!pointer.is_null());
        Box::from_raw(pointer)
    };
    let mut bus = Box::new(FlatBus::new());

    let mut vector = Vector::default();
    let mut listed = Vec::new();
    let mut scores: Vec<(u8, Score)> = Vec::with_capacity(VECTOR_FILE_COUNT);
    for path in &files {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let opcode = u8::from_str_radix(stem, 16).unwrap_or_else(|_| panic!("file name {stem}"));
        let contents =
            fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let mut reader = Reader {
            bytes: &contents,
            at: 0,
        };
        let mut score = Score::default();
        let mut count = 0;
        reader.list(|reader| {
            reader.vector(&mut vector);
            count += 1;
            listed_addresses(&vector, &mut listed);
            score.run += 1;
            let sha = matches!(opcode, 0x93 | 0x9b | 0x9f);
            let crossing = sha && sha_page_cross(&vector, opcode);
            score.crossing += usize::from(crossing);
            let result = run_case(
                &vector,
                &mut nes,
                &mut bus,
                &listed,
                LIVE_B_RULE.contains(&opcode),
            );
            score.bus_order += usize::from(same_bus_order(&bus.accesses, &vector.cycles));
            match result {
                Ok(live_b) => {
                    score.passed += 1;
                    score.live_b += usize::from(live_b);
                }
                Err(text) => {
                    score.b_only += usize::from(text.contains(&format!("[{B_ONLY}]")));
                    score.failed_not_crossing += usize::from(sha && !crossing);
                    score.first_failure.get_or_insert(text);
                }
            }
        });
        assert_eq!(count, VECTORS_PER_FILE, "{}", path.display());
        scores.push((opcode, score));
    }

    let mut totals = [[0usize; 4]; 2]; // [gating, probe] x [run, passed, failed, bus order]
    for (opcode, score) in &scores {
        let probe = PROBES.contains(opcode);
        let failed = score.run - score.passed;
        let row = &mut totals[usize::from(probe)];
        row[0] += score.run;
        row[1] += score.passed;
        row[2] += failed;
        row[3] += score.bus_order;
        if LIVE_B_RULE.contains(opcode) {
            println!(
                "RULE  {opcode:02x}: run {} passed {}, live P bit 4 not compared in {}",
                score.run, score.passed, score.live_b
            );
        }
        if failed != 0 || probe {
            println!(
                "{} {opcode:02x}: run {} passed {} failed {} (P bit 4 only {}) bus order {}{}",
                if probe { "PROBE" } else { "FAIL " },
                score.run,
                score.passed,
                failed,
                score.b_only,
                score.bus_order,
                if matches!(opcode, 0x93 | 0x9b | 0x9f) {
                    format!(
                        " page-crossing {} failed without crossing {}",
                        score.crossing, score.failed_not_crossing
                    )
                } else {
                    String::new()
                },
            );
            if let Some(text) = &score.first_failure {
                println!("    first failure: {text}");
            }
        }
    }
    let [gating, probe] = totals;
    println!(
        "nes6502 gating: run {} passed {} failed {} bus order {}",
        gating[0], gating[1], gating[2], gating[3]
    );
    println!(
        "nes6502 probes: run {} passed {} failed {} bus order {}",
        probe[0], probe[1], probe[2], probe[3]
    );
    println!(
        "nes6502 test body: {:.2} s",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(
        gating[0] + probe[0],
        VECTOR_FILE_COUNT * VECTORS_PER_FILE,
        "cases not run"
    );
    assert_eq!(gating[2], 0, "non-probe vector failures");
}
