<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Pure Rust emulator port plan

Discussion checkpoint: 2026-10-21. Planning only; no emulator or display changes
have been implemented by this work.

## Direction

- Target GB/GBC and NES on Supren's RP2350; exclude GBA.
- Ship pure Rust, allocation-free where practical, integrated with Embassy and
  the repository's panic policy. C is acceptable as a host-only test reference.
- Start with the Peanut-GB GB/GBC core used by
  [PicoPeanutGB](https://github.com/PicoPlus-devel/pico-peanutGB), including its
  separate audio implementation. Consider InfoNES from
  [pico-infonesPlus](https://github.com/PicoPlus-devel/pico-infonesPlus) for NES.
- Preserve upstream behavior first. Track upstream accuracy failures separately
  from translation regressions. Pin source commits and build configuration.
- Preferred display direction: render directly into packed RGB444, two pixels
  per three bytes. Avoid a permanent RGB565 intermediate/conversion pass.

## Port boundary and initial product scope

Port reusable emulation algorithms, not an upstream handheld firmware/application.
Before translation, inventory each source file and feature as port, replace with
Supren code, or defer. Record dependencies so needed timing or cartridge behavior
is not accidentally removed with a platform feature. Only selected code should
enter the C2Rust compilation database and AI translation queue.

| Port into hardware-independent Rust cores | Implement through Supren Rust adapters |
| --- | --- |
| CPU, memory bus, interrupts, timers, DMA | Embassy scheduling and bounded execution budgets |
| Graphics hardware and palette behavior | Packed RGB444 output, scaling/orientation, display DMA |
| Sound hardware and sample generation | Existing audio output and buffering |
| Cartridge headers, banking/mappers, cartridge RAM/RTC | ROM file selection, loading/access, persistent save files |
| Joypad/controller register behavior | Supren physical controls and input mapping |
| Complete serializable emulation state | Save/load UI, filesystem writes, file naming and recovery |

Do not port upstream Pico SDK startup, clock/board configuration, HDMI/DVI/HSTX,
SPI/I2S/USB/SD drivers, controller discovery, filesystem implementation, menus,
cover art, metadata, bezels, screensavers, or emulator launcher. Keep diagnostic
instrumentation only in the host harness or behind appropriate build features.

Initial scope is ordinary GB/GBC and NES cartridges, one local player, video,
audio, reset/pause/resume, ROM loading, battery saves, and full save-state loading
and saving. Defer NES FDS/NSF, expansion peripherals, link cable/network play,
rewind, cheats, achievements, movie recording, and upstream UI extras. Expansion
audio belongs with particular NES mappers: support it when claiming those
cartridges work, or explicitly defer those mappers. Select and document initial
GB cartridge-controller and NES mapper coverage from intended games before
translation; comprehensive upstream mapper coverage is not an initial requirement.

The core accepts ROM access, controller inputs, and explicit clock/RTC input;
it emits pixels/audio and exposes persistence operations. It owns no filesystem,
hardware handles, global clock, UI, or Embassy executor. ROM access must permit
flash-backed/banked reads rather than requiring the complete file in SRAM.
Adapters validate ROM headers, sizes and supported cartridge features before
activation and return useful unsupported-game errors.

### Persistence requirements

- Battery saves preserve cartridge RAM and applicable RTC state across sessions.
  Track dirty state and define flush points such as pause/quit and explicit save.
  This is distinct from the complete machine snapshot below.
- Full save states resume execution at a defined safe boundary and include CPU,
  memory, graphics, audio, timers, DMA, interrupts, banking and other in-flight
  core state needed for deterministic continuation. Inventory fields explicitly;
  an upstream RAM-save API alone is insufficient. This may require new core work.
- Serialize explicit fields, never raw pointers, struct padding or peripheral
  handles. Include a format version and ROM identity/hash; reject mismatched,
  truncated or unsupported files before mutating the running machine. Derive
  pointers/caches after restore and reset host audio queues as appropriate.
- Use the existing file service, not the small settings flash region. Define a
  recoverable file replacement strategy supported by that service. Bound memory
  use and stream state data where practical rather than duplicating all RAM.
- Verify save/load continuation against uninterrupted execution, battery-save
  round trips, invalid-file rejection, and write failure behavior. A coherent
  snapshot must not race emulation or filesystem activity.

## How far C2Rust could take us

[C2Rust](https://github.com/immunant/c2rust) can potentially translate most of
Peanut-GB's ordinary C implementation mechanically, giving us a runnable Rust
baseline before manually improving ownership, state layout, and interfaces.
This is a feasibility hypothesis, not a measured conversion percentage.

A header implementation is not a barrier: make a small C translation unit that
includes the header with its required implementation/configuration definitions,
and provide a compilation database. Translate the core rather than Pico SDK,
display, filesystem, USB, or menu code. Stub platform attributes and supply host
callbacks. Start with GBC and audio enabled so preprocessing does not omit them.
Keep any other required configurations as explicit build/test cases.

Generated Rust is generally unsafe and C-shaped. It is not automatically
idiomatic, memory-safe, panic-proven, allocation-free, or suitable for no_std.
Expect to replace libc/platform calls, raw pointers, globals, unions/bitfields,
and target-dependent types where necessary. Audit C integer promotions and
host-versus-ARM type widths. Do not assume a host translation is target-portable.
Preprocessing specializes conditional compilation; it does not preserve a
configurable Rust feature implementation for every original macro branch.

C2Rust targets C, not general C++. InfoNES uses .cpp files: inspect each core
file for actual C++ constructs before choosing a route. C-compatible portions
may be adapted into C translation units; real C++ needs manual/AI translation
or a separate approach. Do not assume changing the extension is sufficient.

Run the first experiment under Linux/WSL (C2Rust documents Linux/macOS support).
Capture the toolchain, flags, configuration, generated output, and any source
adaptations. Audit upstream/component licenses and retain their notices:
translation does not erase upstream licensing obligations.

## Verification harness

Create a dedicated host verification package, with the pinned C reference built
only there. Keep the firmware dependency graph free of C and host-only tools.

Expose matching reset, step/run-budget, input, and snapshot operations. Compare
explicit normalized fields and memory, never raw struct bytes or pointer values.
Make ROM contents, RTC/time, input events, and initialization deterministic.
Capture cycles, memory side effects, peripheral state, scanlines, and audio.
Bound execution so HALT, STOP, malformed ROMs, or unsupported opcodes cannot hang
the runner. Check both debug and optimized Rust behavior.

Use [Proptest](https://github.com/proptest-rs/proptest) for structured states,
boundary values, valid operation sequences, shrinking, and saved regressions.
Include arithmetic flags, PC/SP wraparound, bank boundaries, timer overflow,
interrupt transitions, DMA, palette/sprite priority, and audio register sequences.
Use reachable states from deterministic execution as well as constrained synthetic
states. Ensure the C reference is defined for every generated input.

Add [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) for coverage-guided
differential fuzzing and corpus minimization under Linux/WSL. Instrument the C
reference too where feasible; use sanitizers to identify undefined behavior.
Matching the C version is evidence of translation fidelity, not hardware accuracy
or a formal proof of equivalence.

## Independent emulator tests

| System | Tests | Purpose |
| --- | --- | --- |
| GB/GBC | [SingleStepTests SM83](https://github.com/SingleStepTests/sm83) | CPU state and instruction execution |
| GB/GBC | [Mooneye](https://github.com/Gekkio/mooneye-test-suite) | Whole-system timing and hardware behavior |
| NES | [SingleStepTests 65x02](https://github.com/SingleStepTests/65x02) | CPU behavior; select the NES/Ricoh 2A03 variant |
| NES | nestest and blargg CPU/PPU/APU ROMs, indexed by [NESdev](https://www.nesdev.org/wiki/Emulator_tests) | CPU traces and subsystem integration |
| NES | [AccuracyCoin](https://github.com/100thCoin/AccuracyCoin) | Additional timing and hardware edge cases |

Pin test suite revisions and hashes; check redistribution terms before vendoring
assets. Implement suite-specific pass/fail adapters and timeouts. A core that
does not expose bus-cycle events cannot directly satisfy a bus-trace harness
without instrumentation. Record the C reference's baseline first; independent
suite failures inherited by the Rust port are documented accuracy debt.

## AI workflow

Use GPT-6 Luna for small translation/refactoring batches once the harness exists;
this is an intended workflow, not an established capability result. A stronger
model or human reviews the harness, invariants, timing, and difficult mismatches.

Rules: preserve behavior; make wrapping/signedness explicit; keep a C-to-Rust
function map; no speculative fixes; no weakened tests or changed reference output
to pass a case. Each mismatch must report seed/input, first divergent step and
field, before/after state, and one replay command. Persist minimized failures.
Refactor one subsystem at a time, rerunning equivalence checks after each change.

## RGB444 and performance checkpoint

Current buffers are two 240x32 RGB565 strips: 30 KiB total. Native packed RGB444
would use 22.5 KiB, saving 7.5 KiB, with 25% less pixel transfer traffic.
Use paired-pixel operations and preserve neighboring nibbles at odd boundaries.
Test clipping, blending, fills, glyphs, and DMA byte order against a simple pixel
reference. Measure rendering CPU time, SPI time, RAM, and visual quality.
Reduced memory traffic can reduce core/DMA bus contention; CPU gain is unmeasured.

Clock distinction: upstream PicoPeanutGB and pico-infonesPlus normally configure
252 MHz CPU. The [ST7789 fork](https://github.com/superslor/pico-infonesPlus-picogb)
instead documents 292 MHz CPU and about 73 MHz SPI with packed RGB444 and reports
60 FPS. Its row-scatter/pacing technique mitigates visible tearing without TE;
it does not guarantee tear-free output. These are upstream claims, not Supren
measurements. PicoPeanutGB documents glitches in some GBC games.

## First resumption steps

1. Inventory core/platform dependencies, choose initial cartridge/mapper coverage,
   and list persistence fields/APIs. Pin selected Peanut-GB/GBC/audio sources and
   run a C2Rust core-only smoke experiment.
2. Establish a deterministic host C runner and baseline test-suite results.
3. Connect generated Rust to the same runner; add normalized snapshots and
   Proptest comparisons before substantial cleanup.
4. Refactor toward no_std/fixed owned state under differential checks.
5. Measure an early slice on RP2350 before completing UI/audio/storage integration.
6. Handle native RGB444 as its own change, then evaluate the NES translation route.
