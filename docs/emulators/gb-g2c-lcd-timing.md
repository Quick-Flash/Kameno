<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# G2c: LCD deadlines and retained line phase

Status: implemented and independently verified on the native Windows host.
Mooneye now passes **25/25**. The strict old-C trace comparator still fails;
its expected data was preserved and its new first differences are recorded
below. This is the G2c execution snapshot. The subsequent
[G2d gate](gb-g2d-acceptance.md) closes scoped correction-aware replay;
broader system coverage and library preparation remain open.

## Scoped implementation

The normal `gb_run_frame`/`__gb_step_cpu_x` path now chooses HALT deadlines
against absolute LCD positions: mode 2 ends at dot 80, the existing fixed mode
3 ends at dot 252, and a line ends at dot 456. A shared helper chooses the next
LCD/serial/timer deadline and converts LCD dots to CPU cycles in double speed.
The wait loop recomputes its next deadline after each event instead of reusing
an interval from the previous LCD mode. Serial/timer selection otherwise uses
the existing rules.

Line transitions retain the remainder after subtracting 456; they no longer
overwrite it with zero. The old duration-based assignments of the next HALT
interval were removed from LCD transition branches. CPU instruction execution,
the APU, framebuffer representation, palette precision, and fixture membership
were not redesigned.

Primary expectations come from the pinned
[Pan Docs rendering description](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Rendering.md)
and the original Mooneye
[IME=0](https://github.com/Gekkio/mooneye-test-suite/blob/443f6e1f2a8d83ad9da051cbb960311c5aaaea66/acceptance/halt_ime0_nointr_timing.s)
and [IME=1](https://github.com/Gekkio/mooneye-test-suite/blob/443f6e1f2a8d83ad9da051cbb960311c5aaaea66/acceptance/halt_ime1_timing2-GS.s)
timing tests. This preserves the imported fixed-172-dot mode-3 approximation;
it does not claim variable sprite/window/FIFO timing accuracy.

## Before/after evidence

Three new ordinary mapped-bus tests all failed before the change. They now
cover 18 normal-speed HALT states, 18 double-speed states, and 12 instruction
line-crossing states. They use the production scheduler, not the flat-memory
instruction adapter. Examples:

| Initial state | Independent expectation | Before | After |
| --- | --- | --- | --- |
| HALT, LY143, mode2, dot0, normal speed | 456 CPU cycles, VBlank, dot0 | 516 cycles, dot60 | 456 cycles, dot0 |
| HALT, LY0, mode2, dot0, double speed | 131328 CPU cycles to VBlank; divider modulo65536=256 | divider modulo65536=11158 | 256 |
| NOP, LY142, mode0, dot453, normal speed | LY143, dot1 | dot0 | dot1 |
| NOP, LY153, mode1, dot455, double speed | LY0, dot1 | dot0 | dot1 |

The original nine-state scratch probe was rerun: all nine divider values and
VBlank phases now match their existing 456-dot expectations. No expected value
was derived from the new output.

## Commands and actual results

Environment: Rust `1.96.0-nightly (23903d01c 2026-03-26)` from the local
`nightly-2026-03-27-x86_64-pc-windows-msvc` toolchain, edition 2024. Compiler/cache
setup is in the G2a report. No WSL, ARM, firmware, or hardware run was needed.

```powershell
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '3'
$env:CARGO_PROFILE_TEST_DEBUG_ASSERTIONS = 'true'
cargo test -p supren-gb --lib --locked --offline
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
cargo test -p supren-gb --lib --release --locked --offline
python -B tools/emulators/sm83.py test
cargo build -p supren-gb --bin gb_reference --locked --offline
cargo build -p supren-gb --bin gb_reference --release --locked --offline
python -B tools/emulators/mooneye.py target/release/gb_reference.exe
python -B tools/emulators/check.py emulator-check --console gb --candidate target/debug/gb_reference.exe
python -B tools/emulators/check.py emulator-check --console gb --candidate target/release/gb_reference.exe
cargo check -p supren-gb --all-targets --locked --offline
cargo fmt -p supren-gb -- --check
```

- Ordinary tests: **8 passed, 0 failed, 1 ignored per profile**. The vector
  test was run separately and was not waived.
- Pinned vectors: **500,000/500,000 pass per profile**, 1.05 seconds debug and
  1.04 seconds release, excluding compilation. Every existing comparison remains.
- Mooneye: **25/25 pass**, including both original HALT failures, with unchanged
  600-frame limits, serial pass bytes, input hashes and membership. No timeout.
- Original fixture protocols: **14/14 required and 2/2 optional pass**.
- Acid2: **60/60 frame hashes match per ROM**, and both final native image
  files exactly match the existing expected byte streams.
- All-target compilation, formatting, frozen-source hashes, and diff checks
  pass. Existing translation-era warnings remain.

Artifacts: `target/emulators/gb-diagnosis/g2c-*`, ordinary candidate JSON and
trace files under `target/emulators`, and preserved pre-G2c candidate artifacts
under `target/emulators/gb-diagnosis/g2c-before-*`.

## Strict replay is still red, with a bounded first cause

Both profiles now report **0/14 required and 0/2 optional exact frozen traces**
matching. Every first failed frame is checkpoint 1. This is not reported as a
pass or hidden by fixture exclusions. The old C scheduler discarded elapsed
dots in every program; fixing that changes frame sampling times generally.
For example, `gb-timing` checkpoint1 changes divider phase 240 to128 and CPU
register positions while retaining the frame and PCM hashes. `dmg-acid2`
checkpoint1 changes divider phase 0 to128 and memory hash while retaining all
recorded CPU registers and the native image.

Scratch C/Rust traces were captured for the first frame of **all 16 fixtures**.
All 32 instrumented executions reproduce their respective original runner
frame output, so the logger has not replaced the failure. Every case's first
instruction-state difference is **only the LCD remainder**:

| Cases | Step / interrupted or executed PC | Prior phase and consumed cycles | C after / Rust after |
| --- | --- | --- | --- |
| Eleven CPU ROMs plus `gb-timing` | 227 / `0209` | LY3 dot452 + 12 T-cycles | LY4 dot0 / LY4 dot8 |
| Both Acid2 ROMs | 40 / `4804` | LY0 dot448 + 12 T-cycles | LY1 dot0 / LY1 dot4 |
| Both optional sound ROMs | 56 / `2157` | LY0 dot448 + 12 T-cycles | LY1 dot0 / LY1 dot4 |

At that first event the recorded CPU registers, IME, timer/divider, IF/IE,
LY/STAT and DMA register still agree. The independent remainder equation is
`old_phase + elapsed_dots - 456`. Later native frame samples can occur at
different instruction positions as a consequence. This identifies a justified
first event; it does not independently bless every subsequent memory hash or
substitute these observations for a correction-aware regression oracle.

Reproduce the event captures after the diagnostic C/Rust runners are built:

```powershell
python -B target/emulators/gb-diagnosis/prepare_g2c_capture.py
python -B target/emulators/gb-diagnosis/prepare_diff.py
cargo build --release --offline --manifest-path target/emulators/gb-diagnosis/diff-rust/Cargo.toml --target-dir target/emulators/gb-diagnosis/diff-build
python -B target/emulators/gb-diagnosis/capture_g2c.py
```

`g2c-differential/first-differences.json` and its per-case logs are the event
evidence. No goldens, frozen C/APU sources, or acceptance comparators changed.

## Limits and next card

Only the normal runner path is accepted by this evidence. Imported alternate
dualfetch entry points are not newly validated. Double-speed unit checks verify
the modeled conversion, not a dedicated CGB hardware-ROM suite. Disabled-LCD
HALT wake behavior, broader timer/serial coincidences, variable PPU timing,
and other cartridge/persistence coverage remain outside this narrow correction.

Next is G2d: build a correction-aware regression gate grounded in independently
derived expected state, retaining the original C reference and goldens. It must
reject unexpected CPU, RAM, native pixel, audio, and clock changes, not merely
ignore the fields or cases affected here. The complete objective is still
unproven; idiomatic cleanup and firmware integration remain gated.
