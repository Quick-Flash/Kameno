<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GB cleanup goals for low-cost models

G2f is complete: the core is behaviorally correct for every pinned gate. What
remains is mostly turning C2Rust output into ordinary Rust without changing
behavior. Each goal below is small, mechanical, and checked by a single
oracle that a cheap model cannot talk its way past: **runner output must stay
byte-identical** and every existing gate must keep its exact count.

Goals marked **(strong model)** need design judgment or hardware evidence. Do
not give those to a low-cost model.

## Contract for every goal

Paste this as the prompt, replacing `<ID>`:

```text
Read AGENTS.md and docs/emulators/gb-cleanup-goals.md. Execute only goal <ID>.
Before editing: build the release runner and save its snapshot (section
"Snapshot"). Make only the change the goal describes, in only its listed files.
After editing: run every command in "Gate". All counts must equal the listed
numbers and the snapshot diff must be empty. If anything differs, revert your
change to that file and report the first differing command and output.
Never edit vendor/, tools/emulators/fixtures.json, tools/emulators/expected/,
tools/emulators/sources.sha256.json, tools/emulators/corrections/, or test
expectations. Never delete, ignore or weaken a test. Stop after one goal and
report: changed files, gate output, and before/after counts of the goal metric.
```

Rules the prompt relies on:

- **Behavior-preserving only.** No goal here fixes emulation bugs. A trace
  difference means the refactor is wrong, never that the snapshot is stale.
- **One goal per session, one commit per goal.** Small diffs keep review cheap.
- **Stop on surprise.** If a goal needs a file outside its list, stop and report.
- **Speed must not regress.** Run the benchmark; total must stay within 5% of
  the snapshot run. A slower result is reported, not committed.

## Snapshot

Saves the current runner's full trace for every GB/GBC fixture. This is a scratch equality check, not a new golden; it lives under `target/`.

```sh
CARGO_PROFILE_RELEASE_PANIC=abort cargo build --release -p supren-gb --bin gb_reference
mkdir -p target/emulators/gb-cleanup/before
for rom in target/emulators/fixtures/*.gb target/emulators/fixtures/*.gbc; do
  target/release/gb_reference "$rom" 3000 > "target/emulators/gb-cleanup/before/$(basename "$rom").trace"
done
cp target/release/gb_reference target/emulators/gb-cleanup/before/gb_reference
```

After the change, write the same loop into `target/emulators/gb-cleanup/after/`
and run `diff -r target/emulators/gb-cleanup/before target/emulators/gb-cleanup/after --exclude=gb_reference`.
Empty output is required.

## Gate

Expected counts are from the tree after the CPU rewrite (2026-10-22). Update
this table only when a goal adds tests, and say so in the report.

| Command | Must report |
| --- | --- |
| `cargo test -p supren-gb --lib` | 25 passed, 0 failed, 2 ignored |
| `cargo test -p supren-gb --lib --release` | 25 passed, 0 failed, 2 ignored |
| `python3 tools/emulators/sm83.py test` (after one-time `sm83.py fetch`) | 500,000 pass, both profiles |
| `python3 -B tools/emulators/mooneye.py target/release/gb_reference` | 25/25 |
| `python3 -B tools/emulators/gb-stop-cgb.py test --candidate target/debug/gb_reference --candidate target/release/gb_reference` | 11/11 per profile |
| `python3 -B tools/emulators/gb-corrections.py --candidate target/debug/gb_reference --candidate target/release/gb_reference` | 16/16 per profile |
| snapshot diff | empty |
| `python3 -B tools/emulators/gb-bench.py --candidate before=target/emulators/gb-cleanup/before/gb_reference --candidate after=target/release/gb_reference` | `after` total ≥ 0.95x |
| `python3 -B tools/emulators/gb-state-roundtrip.py --candidate target/release/gb_reference --candidate target/debug/gb_reference` | all round trips match |
| `cargo xtask check-licenses` | pass |

Build the debug runner too (`cargo build -p supren-gb --bin gb_reference`)
before the stop-cgb and corrections gates.

## Goals, in order

Each line gives: what to change, files, and the metric that must move.

### Finish the in-progress CPU rewrite

- **C0. Land the CPU rewrite.** The uncommitted `cpu.rs` rewrite (10k → 1k
  lines) passed on 2026-10-22: unit tests 25/25 (both profiles), 500,000
  vectors (both), Mooneye 25/25, STOP/KEY1 11/11 per profile, corrected
  replay 16/16 per profile, traces identical to `HEAD`, 14% faster.
  Remaining: the "Entries 0..256 / 256..512" comment sits on `OP_CYCLES`
  (256 entries, no CB half); delete it there, since `CYCLES` already documents
  its layout. Then run `cargo xtask clippy` and `check-licenses`, and commit.
  Files: `cpu.rs`.

### Translator leftovers (cheap, low risk)

- **C1. Drop unused nightly features.** Remove
  `#![feature(extern_types, label_break_value, raw_ref_op)]` from `lib.rs` one
  feature at a time; none is used. Files: `lib.rs`. Metric: feature count 3 → 0.
- **C2. Replace `false_0`/`true_0`.** Use `false`/`true` and delete the
  constants. Patterns like `(false_0 != 0) as bool` become `false`. Files:
  every module that uses them. Metric: `grep -c false_0\|true_0` → 0.
- **C3. Remove blanket lint allows.** Delete `unused_mut` and
  `unused_assignments` from `lib.rs`, then fix every warning by removing the
  `mut` or the dead initial value. One lint per goal run. Files: `lib.rs` plus
  warned modules. Metric: allows removed, `cargo clippy -p supren-gb` no new
  warnings.
- **C4. Integer-promotion casts, one file per run.** Rewrite C promotion
  chains such as `(x as i32 & 0x7) as u8` → `x & 0x7`,
  `(a as i32 + 8) as u8` → `a + 8` (or `wrapping_add` where the original could
  wrap; keep wrap semantics exactly). Order: `timing.rs`, `peripherals.rs`,
  `machine.rs`, `cartridge.rs`, `cpu.rs`, `lcd.rs`, `bus.rs`, `apu.rs`.
  Metric: `grep -oE ' as (u|i)(8|16|32|64|size)' <file> | wc -l` decreases;
  report before/after (current: timing 22, peripherals 49, machine 51,
  cartridge 11, cpu 152, lcd 372, bus 478, apu 302).

### Data layout (medium, still mechanical)

- **C5. Register unions → plain fields.** Replace `PcRegister`, `SpRegister`,
  `BcRegister`, `DeRegister`, `HlRegister` unions with `u16` fields plus
  `#[inline]` accessors for the byte halves (`b()`, `set_b()`, …). Removes
  `unsafe` union reads. Files: `core.rs` and every user. Metric: union count in
  `core.rs` 7 → 2; `unsafe` count drops.
- **C6. Flags bitfield → `u8` F register.** Replace `FlagsRegister`/`FlagBits`
  with one `f: u8` and `const` masks `Z=0x80 N=0x40 H=0x20 C=0x10`; low nibble
  stays zero. Files: `core.rs`, `cpu.rs`, users. Metric: union count → 1.
- **C7. RTC union → array.** `cart_rtc` becomes `[u8; 5]` with named index
  consts (sec, min, hour, day-low, day-high). Files: `core.rs`, `bus.rs`,
  `machine.rs`. Metric: union count → 0.
- **C8. Remaining bitfields → `bool`, drop dependency.** `DirectIo`,
  `DisplayState` fields become plain `bool`/`u8`. Remove
  `#[macro_use] extern crate c2rust_bitfields` and the `c2rust-bitfields`
  dependency. Run `cargo xtask unused-deps`. Metric: dependency removed.
- **C9. C enum constants → Rust enums.** `gb_error_e`, `gb_init_error_e`,
  `gb_serial_rx_ret_e` become `#[repr(u32)] enum`s; callers match on variants.
  Files: `core.rs`, `machine.rs`, `bus.rs`, `bin/gb_reference.rs`. Metric: no
  `pub type .*_e = u32`.
- **C10. Remove needless `unsafe`, one module per run.** After C5–C8 most
  functions have no unsafe operation. Remove `unsafe` from each such `fn`,
  then add `#![deny(unsafe_op_in_unsafe_fn)]` in `lib.rs`. Any remaining
  `unsafe` gets a `// SAFETY:` comment. Metric: per-file `unsafe` count
  (current: cpu 55, core 17, bus 11, timing 10, machine 9, system 5, lcd 3,
  cartridge 3, peripherals 2).

### Naming (large but mechanical; one module per run)

- **C11. Rust naming.** Rename C identifiers to snake_case/CamelCase, one
  module per run: `__gb_read` → `read`, `gb_s` → `Gb`, `count_s` →
  `Counters`, `cpu_registers_s` → `Registers`, `cgbMode` → `cgb_mode`, … Turn
  free functions taking `&mut gb_s` into `impl Gb` methods in the same run.
  After the last module, drop `non_snake_case`, `non_camel_case_types`,
  `non_upper_case_globals` from `lib.rs`. Use rust-analyzer rename (LSP) where
  available, not text replacement. Metric: allows removed.
- **C12. Remove `dead_code` allow.** Delete leftovers rustc reports (keep
  anything the runner, tests, or planned API uses; list removals in the
  report). Metric: allow removed.

### Tests a cheap model can add

- **T1. Cartridge header bounds.** Unit tests: ROM shorter than header, ROM
  smaller than its declared bank count, unknown MBC byte, RAM-size byte out of
  range. Expected result: an init error, never a panic or out-of-bounds read.
  If the current code panics or reads out of bounds, stop and report it as a
  finding; do not fix it in the same run. Files: `system_tests.rs`.
- **T2. MBC bank-switch tables.** For MBC1/3/5: write bank registers, read
  `0x4000`, check the selected bank offset, including bank-0 aliasing and
  masks. Same stop rule as T1.

## Strong-model / human goals (not for low-cost runs)

- **S1. Safe instance API.** Replace the `Option<fn>` callbacks and the
  runner's `static mut` ROM/RAM/video with explicit ownership. Must allow two
  independent instances (for later link cable) and a ROM source that is not a
  host slice (SD/flash on device). Needs an API decision.
  **Done (2026-10-22).** Decision: `Gb<H: Host>` owns its host. `Host` is a
  trait: `rom_read` and `rom_len` are required; cartridge RAM, errors, boot
  ROM, line output (`draws_lines`/`draw_line`, which receives the CGB palette
  state) and serial default to the old "callback absent" behavior. Static
  dispatch, so calls inline (host benchmark ~3% faster than `fn` pointers,
  identical traces). `Gb::new(host)` replaces `mem::zeroed`; `init()` takes
  the image size from the host. Two instances are two `Gb` values (tested in
  `two_instances_own_independent_state`); the `no_std` ARM probe uses a ROM
  computed per address. Open for firmware (S4): `Gb::new` is not `const`, so a
  static placement needs a const constructor or in-place init.
- **S2. Persistence.** Battery saves (cart RAM + RTC) and versioned save states
  at an instruction boundary, per the work plan's persistence rules.
  **Done (2026-10-22), library side.** `state.rs`: `save_state`/`load_state`
  (full machine plus cartridge RAM) and `save_battery`/`load_battery` (cartridge
  RAM, RTC registers and RTC sub-second counter). Format: magic, `u16` version,
  ROM identity (title, header and global checksums, image length), explicit
  little-endian fields, FNV-1a-64 trailer. Saves stream through `StateSink`;
  loads take the whole image and check length, magic, version, ROM, checksum
  and every bool/enum before any field changes (rejections leave the machine
  untouched, unit-tested per error). Field lists destructure each struct
  without `..`, so a new field fails to compile until the format covers it.
  Continuation: `gb-state-roundtrip.py` restores at four frames on 42 ROMs in
  both profiles and requires the uninterrupted trace; dropping one register
  is detected. Open for firmware (S4): file service, recoverable replacement
  and write-failure recovery around `StateSink`; RTC wall-clock advance on
  load (`tick_rtc` is still a no-op). MBC2 internal RAM is not saved, but the
  bus never reaches it either: `init` clears `cart_ram` when the header
  declares no RAM, which MBC2 headers do. That is an inherited emulation gap
  (MBC2 RAM unusable), not data a save loses.
- **S3. Accuracy work.** STOP speed-switch timing on other CGB revisions,
  interrupt/DMA/double-speed coverage, broader audio validation. Each needs a
  primary hardware source.
- **S4. Firmware integration.** Panic policy coverage, RGB444 output, input,
  RP2350 RAM/cycle budget, on-device runs.
- **S5. Performance on target.** Measure on RP2350 before optimizing; host
  numbers below say little about XIP/flash-cache behavior.
- **S6. Batch peripheral catch-up.** See the speed check below: the timing
  corrections cost 2.3x. Profile, then batch timer/LCD advancement to event
  deadlines with identical traces.

## Host speed check (2026-10-22)

Ryzen 9 7900X, Linux, release builds, best of 3 runs × 6000 frames on six
pinned fixtures. C uses the project flags (`clang -O2 -fno-strict-aliasing`).
Rust uses the workspace release profile (opt 3, fat LTO) with `panic=abort`.

The stock runners hash about 230 KB per frame (video, WRAM, VRAM, IO, OAM and
128 KB cart RAM) with byte-serial FNV. That costs about 180 µs/frame and hides
core differences, so this run used scratch runner copies that hash and print
only the last frame. Their final-frame trace still checks identity.

| Runner | Total | vs original C | µs/frame (range) |
| --- | --- | --- | --- |
| Original C (frozen Walnut, no timing fixes) | 2.92 s | 1.00x | 46–121 |
| Corrected C (`corrections/gb-timing.patch`) | 6.70 s | 0.44x | 109–284 |
| Rust `HEAD` (610c9c7) | 8.82 s | 0.33x | 131–379 |
| Rust + uncommitted CPU rewrite | 7.61 s | 0.38x | 106–336 |

Findings:

- **The timing corrections cost about 2.3x**, in C as much as in Rust. The
  original core is fast because it is inaccurate. Comparing Rust against the
  original C is comparing different emulators; the traces differ.
- **Rust is about 14% slower than equally accurate C** (7.61 s vs 6.70 s).
  Corrected C, Rust `HEAD` and Rust wip produce identical final-frame traces
  on all six ROMs, and the hashed full-trace run showed `HEAD` == wip on every
  frame. Equal behavior, so the gap is code quality, not work done.
- **The CPU rewrite is a 14% speedup** over `HEAD` (8.82 s → 7.61 s), with
  identical traces.
- Real-time budget is 16.74 ms/frame. The host runs 50–160× faster than real
  time. That says little about the RP2350: a Cortex-M33 at the firmware clock
  is likely one to two orders of magnitude slower per core than this host, and XIP
  cache behavior dominates there. Worst-case CPU-heavy frames may be tight.
  Measure on the device (S5) before choosing optimizations.

Where the speed goes next: the 2.3x correction cost is the biggest single
lever (likely per-M-cycle timer/LCD catch-up). Finding and batching it without
changing traces is a strong-model goal (**S6. Batch peripheral catch-up**:
profile first, keep every gate and the snapshot identical). Cleanup goals
C4–C10 may recover part of the 14% gap; the benchmark gate stops them from
losing more.

Reproduce: `tools/emulators/gb-bench.py --candidate NAME=PATH ...` (first
candidate is the baseline). With the stock runners the ratios are compressed
by hashing; for core-only numbers, build copies whose frame loop does
`if frame < frames { continue; }` before the frame/memory hashing (C: same
line before `uint64_t hash`).
