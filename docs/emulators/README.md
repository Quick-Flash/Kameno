<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Emulator host handoff

Start Luna with **GB card G2f** in [gb.md](gb.md#g2f-card).
G2a diagnosis, G2b timer synchronization, G2c LCD/HALT timing, and the single-step
performance fix are complete. G2d verifies all 16 original-C frozen cases and
all 16 corrected-reference cases per Rust profile, with sanitizers and
corruption controls. Full 500,000-case vector runs take about a second per
profile; Mooneye passes 25/25. G2e finds four inherited STOP failures; G2f
repairs those before API/persistence and cleanup work.
See the execution records before
rerunning completed cards.
G1 is complete; do not reimport or regenerate the library. The authoritative
scope and baseline/correction policy are in [the work plan](../emulator-port-plan.md).
The old `emulator-rust-port-plan.md` is a redirect, not another task queue.
NES translation remains
blocked by measured upstream defects; Luna can execute diagnosis card N1 in
[nes.md](nes.md). These are host tasks. No firmware, RGB444, display, or RP2350 work.

## Reproduce preparation

Linux x86_64 little endian; Clang 23.1.1; Rust
`1.96.0-nightly (23903d01c 2026-03-26)` from rustup channel
`nightly-2026-03-27`; C2Rust **0.22.1**. The channel date is one day later
than the compiler commit date shown by `rustc --version`.
Transpiler emits nightly features and host libc declarations. Host `uint_fast16_t`
and `uint_fast32_t` are both 64 bits. Preserve these widths for initial comparison.
Do not replace them with embedded widths during mechanical translation.

```sh
# Explicit network step; existing correct fixtures are reused.
cargo xtask emulator-fetch

# Tool install only if missing. Requires Clang/LLVM development libraries.
cargo install --locked --version 0.22.1 c2rust --root target/emulators/toolchain
export C2RUST="$PWD/target/emulators/toolchain/bin/c2rust"

cargo xtask emulator-check --console gb
cargo xtask emulator-sanitize --console gb
cargo xtask emulator-translate --console gb

cargo xtask emulator-check --console gb --candidate target/emulators/gb-translated/target/debug/gb_reference
cargo xtask emulator-check --console gb --candidate target/emulators/gb-translated/target/release/gb_reference
```

Cargo dependencies for generated probes are pinned in
`tools/emulators/gb.Cargo.lock` and `nes.Cargo.lock`. Probe builds use
`--locked --offline`; install step populates translator dependencies. Missing
cache entries fail rather than quietly changing dependency versions.

`emulator-translate` emits and builds real core + APU + reference runner in
`target/emulators/<console>-translated/`, debug and release. This disposable
proof is not an imported standalone library. GB core still lives inside
generated runner translation unit. G1 separates it into library and host runner.

G1 already created `supren/crates/supren-gb/Cargo.toml` and binary `gb_reference`:

```sh
CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb
```

Command builds library's runner in debug/release and checks both against frozen
fixtures/traces. After the documented timing corrections, all 16 Rust traces
differ from the unmodified C goldens; that old comparison remains red.
G2d provides a separate exact gate without replacing those goldens:

```sh
python -B tools/emulators/test_gb_corrections.py
python -B tools/emulators/gb-corrections.py --candidate target/debug/gb_reference.exe --candidate target/release/gb_reference.exe
python -B tools/emulators/gb-corrections.py --sanitize-references --candidate target/debug/gb_reference.exe --candidate target/release/gb_reference.exe
```

Build both current runners first. This gate verifies original C against all
16 frozen cases, then compares every Rust artifact against an explicit
hardware/test-derived C timing patch. It pins source/patch/header identities,
checks all 16 cases in both profiles, and runs repeatability and corruption
controls. C remains reference-only. Windows sanitizer runs need the Clang ASan
DLL directory on PATH. Exact setup, results and accuracy limits are in
[G2d](gb-g2d-acceptance.md); WSL is not required for host tests.
The NES crate is absent intentionally. `--console nes`
uses `supren/crates/supren-nes/Cargo.toml` and `nes_reference` identically.
This is translation regression acceptance, not complete console compatibility.
The workspace release profile uses `immediate-abort`, which host Rust cannot
link against its prebuilt `core`; override host acceptance to `abort`. This
changes host panic strategy only, not emulator code or fixture expectations.

## Frozen inputs and reports

- `vendor/emulators/walnut/`: unchanged selected upstream files at
  `a42c186917516cc9c80515ceae1121600a071628`.
- `vendor/emulators/nes/`: unchanged `inc/`, `src/`, test runner/unit/stress,
  README and LICENSE at `72326d82d642c78717a111629c8e04dbae39e8d0`.
- `tools/emulators/fixtures.json`: 33 ROMs; URLs, SHA-256, frame limits,
  required/probe membership, pass protocols. Downloads live under `target/`;
  Blargg ROMs are not redistributed in this repository.
- `tools/emulators/expected/`: C-generated per-frame traces, independent acid2
  native pixel expectations and original MIT-licensed images/licenses,
  upstream NES test membership/status.
- `tools/emulators/sources.sha256.json`: frozen source/fixture/golden hashes.
  Checks fail for missing or changed inputs. No baseline-update command exists.
- `target/emulators/<console>/compile_commands.json`: exact C compilation
  database; `build.log`, `sizes.txt`, fixture `.trace` and `.serial` reports.
- `target/emulators/*-results.json`: named C/sanitizer/candidate results.
  Candidate debug/release outputs use separate directories. NES upstream
  checks additionally produce `unit.log` and `unit.csv`.

Runners use zeroed contexts/RAM, upstream post-boot reset (no boot ROM), no input
events, no wall-clock pacing or external RTC updates. Each fixture runs exact
frame count and has 180-second process timeout. A hung core fails. Frame limits
are not instruction/cycle limits; instruction-level instrumentation remains
required before subsystem cleanup and final correctness acceptance.

GB trace fields: frame, PC, AF, BC, DE, HL, SP, CGB mode, double speed, LCD
counter, divider counter, memory hash, frame hash, cumulative PCM hash.
Memory hash covers WRAM, VRAM, HRAM/IO, OAM and harness cartridge RAM.
Frame holds 160×144 little-endian u16 values: native CGB BGR555 palette bits or
DMG shade indices 0–3. Audio is interleaved signed 16-bit stereo at 32768 Hz,
548 samples/channel per frame using bundled APU callback.

NES trace fields: frame, PC, A, X, Y, P, SP, remaining CPU cycle counter,
CPU/SRAM hash, frame hash, cumulative PCM hash, first four SRAM bytes if present.
Frame hashes use upstream 256×240 ARGB8888, little endian; PCM uses upstream
unsigned 8-bit samples. No RGB444 conversion occurs. Hashes use FNV-1a-64;
whole trace files also have SHA-256 pins. No pointers/padding/raw structs appear
in traces. Internal counter fields are not total elapsed emulated cycles.

Every check runs fixture twice, requires identical trace and serial output,
then compares every checkpoint to frozen C trace. Negative control flips CPU
flag in copied first checkpoint and requires same comparator to reject it.
Independent pass protocols are also checked: GB serial `Passed` without
`Failed`; sound tests' A000 RAM signature/status; NES 6000 RAM signature/status;
acid2 exact native pixel comparison. Completing frames alone never passes ROM.

ASan + UBSan use fatal diagnostics. LeakSanitizer is disabled by default because
Codex sandbox cannot provide ptrace access; this does not disable bounds,
use-after-free, alignment, or undefined-behavior checks. Logs retain failures.
`ASAN_OPTIONS` can override default on unrestricted host.

## Source audit and constraints

Walnut core: MIT, with retained Peanut-GB and SameBoy notices. Bundled minigb_apu:
separate MIT license, Alex Baines/Mahyar Koshkouei notices. Core allocates no
heap internally; callback owner provides ROM/cart RAM. APU has explicit context.
Harness uses global callbacks for one deterministic instance per process.

PeakRacing core/test files retain Apache-2.0 notices and root license. No GPL
notices found in selected source scan. Host allocation/file wrappers remain
upstream; context, ROM/CHR/SRAM and mapper allocations require later ownership
cleanup. Save-state/file support is compiled for baseline because disabling
filesystem exposes upstream compile errors. No SDL/RTThread/Arduino frontend
is included. Retain original vendor bytes, including upstream line endings.

Source-local patches: **none**. Selected compiler/config options are in
`check.py` and `nes_conf.h`. GB disables optional compiler arithmetic intrinsics:
C2Rust 0.22.1 emitted 123 integer-type errors with them enabled. Portable path
passes same independent tests. Other Walnut options remain upstream defaults,
including 32-bit DMA and full CGB support. `-fno-strict-aliasing` is explicit.

NES enables sound, expansion audio, SRAM, filesystem, all mapper planes/heavy
mappers, 32-bit pixels, no frame skip/ROM streaming. This matches working broad
host source configuration; it is not embedded memory tuning. Disabling
expansion audio also exposes mapper85 compile error. C2Rust emits dispatcher
file and mapper directory with same module name; preparation restores missing
dispatcher through one explicit generated `include!`. No emulation logic changes.

## Luna prompt

```text
Read AGENTS.md, docs/emulator-port-plan.md, docs/emulators/README.md,
and docs/emulators/gb.md. Execute only card G2f. Stop after its report is complete.
Do not modify frozen vendor sources, fixtures, expected results, or harness
to pass tests. Correct only the scoped STOP/device-transition defects in G2f;
preserve unrelated CPU/PPU/APU behavior and native output precision. Use Rust edition 2024.
No unrelated core fixes/refactoring, baseline regeneration, memory optimization,
firmware integration, RGB444 conversion, UI, or ARM work. Scratch stays under
target/emulators/gb-diagnosis; durable findings go in docs/emulators/gb-g2f-stop-wake.md.
Missing prerequisite or mismatch: report exact command, first checkpoint,
expected/actual state and reduced cause. Never bless current output as expected.
Report changed files, test counts, remaining limitations, and next card status.
```

Do not ask Luna to implement both consoles in one turn. Full acceptance still
needs independent single-step CPU vectors, interrupt/HALT/STOP/DMA/double-speed
tests, cartridge banking/RTC tests, NES mapper1/2/3/4/7 tests, and broader audio
validation. These gates remain mandatory before claiming complete libraries;
G1 established a standalone mechanical port. Current work corrects the reduced
G2 system failures before cleanup or a correction-aware acceptance gate.
