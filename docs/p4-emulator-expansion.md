<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# More emulators on the ESP32-P4 frame

The first targets are **Game Boy Advance** and a **PICO-8 cartridge player**.
Use **CHIP-8** to exercise the shared launcher and input with a small core.
**Master System and Game Gear** are the next console pair. Treat **PC Engine
HuCard, Mega Drive and base SNES** as measured follow-ups.

| System | First useful release | Main feasibility question |
| --- | --- | --- |
| CHIP-8 | Original CHIP-8, on-screen hex keypad, sound and selectable quirks | Small enough to validate the whole launcher path early |
| Master System / Game Gear | Cartridge ROMs, Sega mapper, VDP, PSG, one local player | Z80 and VDP interrupt timing, particularly when moving between SMS and GG |
| GBA | 60 Hz-class play, stereo sound, L/R controls, battery save and RTC | ARM/Thumb bus timing, scanline cost and ROM access with cold caches |
| PICO-8 | Offline `.p8` and `.p8.png` playback, sound and cart data | Dialect fidelity, bounded VM work and garbage collection on busy carts |
| PC Engine | Single-player HuCards, HuC6280, VDC/VCE and PSG | CPU and scanline timing with high-width modes |
| Mega Drive | NTSC cartridge games, three-button pad, SRAM, both sound chips | 68000/Z80 scheduling, VDP DMA and YM2612 budget |
| SNES | NTSC LoROM/HiROM carts without expansion chips, with audio | PPU composition and SPC700/DSP run concurrently with the CPU |

CHIP-8 and SMS/GG are the strongest early bets based on their scope. The
[Retro-Go P4 GBA port](https://github.com/x213212/gba-p4) reports 50+ fps.
Use it to study bottlenecks, then measure the Rust core on our 1024×600 panel
with audio and Wi-Fi active. Defer CD systems, enhancement chips, link play,
rewind, and 3D systems until there is a measured reason to take them on.
[jgenesis documents the component scope for the later consoles](https://github.com/jsgroth/jgenesis/blob/master/README.md).

## Core and source policy

- Ship the emulation, VM, parser, and cartridge logic in Rust. Keep
  ESP-IDF on the existing driver side of `platform-idf`. Put portable cores
  in independent `no_std` crates, following the existing GB/NES split.
  Permit bounded allocation through `alloc` where needed, especially for
  the VM. C and C++ builds can run as separate host-side test references.
- Prefer a suitable Rust core or import a subset of a C implementation and
  translate it module by module. MIT and BSD code can coexist with MPL-2.0.
  Keep the original notices and applicable license terms, including after
  translation. Record the commit, file list, license and provenance of
  bundled code and test data. Review dependencies and attribution per file,
  especially in multi-source ports. Keep strong-copyleft reference builds
  outside the shipped firmware unless the project explicitly adopts their
  distribution terms. Use open test ROMs, original fixtures and local user
  dumps for compatibility checks.
- Before converting C, freeze passing reference traces and build the C
  harness with sanitizers. Convert a testable subsystem at a time. Check
  initialization, integer widths, wrapping, shifts, aliasing and struct
  layout on 32-bit RISC-V. Use C2Rust for suitable C modules or a guided
  manual translation for macro-heavy C and C++. Compare instruction/event
  traces, frame CRCs and PCM in debug and release before refactoring. Then
  replace raw pointers and C ABI assumptions with Rust ownership and
  document the few remaining unsafe invariants. Follow the existing
  [GB/NES translation workflow](emulator-port-plan.md).

## Work packets and model selection

Start with an inexpensive model for a packet once its inputs and expected
behavior are fixed. Use a stronger model or maintainer for source selection,
architecture and timing decisions, and diagnosis that crosses subsystem
boundaries. Use test commands to generate traces, hashes and benchmarks.
Give the implementer a short summary and the first mismatch, with full
logs on disk for targeted reads.

Before assigning a packet, pin the upstream revision and source paths,
record attribution, and run the reference command successfully. Give the
implementer the files it can edit, the interface it must preserve, the
fixture set, and one exact verification command. Keep large imports in
small commits with one subsystem or behavior per commit. The prepared
[GB/NES handoff](emulator-port-plan.md#host-port-handoff-gate) is the
precedent for reference runs and translation.

| Area | Packets for an inexpensive model | Decision or escalation |
| --- | --- | --- |
| Shared P4 runner | Extension and size fixtures, browser/companion upload routing, library filters, input-map tests, and timing counters with a fixed schema | Define ownership and lifecycle first. Review save durability, cross-core handoff, audio pacing and DMA buffer lifetimes separately. |
| CHIP-8 | Opcode families, fixed quirk profiles, keypad mapping and individual suite fixtures | Choose quirks from the reference suites. Escalate timing behavior that affects the runner interface. |
| GBA | ARM or Thumb opcode groups with vectors, register masks, save-chip command sequences, tile decoding, or one pinned C module with a differential test | Select the core after rev1 measurements. Escalate CPU/bus/IRQ ordering, DMA or PPU timing, clock drift, and PSRAM cache design. |
| PICO-8 | Text cart section parsing, bounded PNG extraction fixtures, fixed-point test cases, individual drawing APIs, and cart-data round trips | Select the VM and set its semantics and resource limits first. Escalate VM/GC behavior, compatibility disagreements, and tick or audio scheduling. |
| SMS / Game Gear | Mapper tables, palette conversion, viewport and input mapping, Z80 vector imports and PSG fixtures | Review CPU/VDP integration, interrupt timing and the rev1 performance results. |
| Later consoles | Adapt a pinned headless probe to the runner and collect the same benchmark fields for each candidate | Decide which console to pursue after comparing measured results. |

Use a short prompt for each packet. A GBA save-chip packet could look
like this after the reference and its fixtures are prepared.

> Implement the Flash ID and reset command sequences for the selected
> chip. Use the pinned source span and the prepared command trace. Edit
> the Flash module and its tests. Run the packet's listed host test in
> debug and release. Return the changed files, test result, and first
> unresolved mismatch, if any.

Allow local fixes when the failure is within the packet. Escalate with the
reproduction command, expected and actual values, and first divergent
event when a fix needs a different interface, contradicts a reference,
or touches timing or ownership in another subsystem. Keep expected
results stable during implementation. Review any deliberate reference
correction in its own change and record the evidence.

Run the packet check automatically before review. Group passing packets
for independent review at subsystem boundaries and rerun the broader
suite there. Keep rev1 timing, visual checks and save/restart trials as
hardware gates. A model's implementation report and a host test cover
their respective scopes. Log device build, flash and measured results
separately.

## Shared P4 integration

1. **Measure the current frame first.** Repeat the GB and NES pacing,
   ghosting and save/restart checks on the rev1 board. Capture emulated
   frames, published frames, scanouts, audio underruns, and p50/p95/p99
   wall time for emulation and composition. Log internal heap, largest
   free PSRAM block, worker stack high-water marks, firmware slot size,
   and SD throughput with the normal UI and Wi-Fi enabled. The existing
   bring-up measured roughly 26 MiB free PSRAM and 434 KiB free internal
   heap with major services running. Re-measure from the shipping build.
   [P4 bring-up and memory measurements](esp32p4-port-plan.md)
2. **Generalize the launcher once.** Replace the NES/GB boolean in
   `sd_probe.rs` with a system ID and one file-type table for detection,
   per-system size limits and capabilities. Apply it to `files.rs`,
   boot discovery, library filters and the companion's upload choices.
   Keep existing `/ROMS` paths and GB/NES save names readable. Give new
   saves system-specific paths or names, with ROM identity where needed
   to avoid collisions. Return load errors to the library and retain the
   running session when the new file fails validation.
3. **Share the existing I/O path.** Give the runner bounded steps to the
   next emulated event, native-resolution frames, bounded PCM, a controller
   snapshot and an explicit persistence interface. Keep emulation and
   SD ownership separate. Use the current framebuffer handoff, PPA scale
   and I²S output. Start GBA at about 2.625×, yielding 630×420 inside the
   640-pixel game area, and PICO-8 at 4×, yielding 512×512. Supply GBA
   shoulder buttons in the margins and bind them on HID pads. Use CHIP-8
   to test a keypad-specific layout. Leave the existing GB and NES cores
   behind adapters until the shared paths are proven.
4. **Keep the clocks independent.** The core advances on emulated time,
   audio uses its own sample accumulator and the renderer presents at
   panel vsync. Match average audio production to the I²S clock with a
   bounded queue and small resampling correction. Keep native refresh
   rates, including GBA's roughly 59.73 Hz and PICO-8's 30/60 Hz modes.
   Repeat a scanout when the rates differ. Track rate-matching repeats
   separately from missed render deadlines. When pausing or switching,
   drain or reset queued audio and clear input edges.
5. **Place memory after profiling.** Keep frames, resident ROM data and
   large VM allocations in PSRAM. Budget scarce internal memory for the
   hottest CPU/bus code, small tables, audio DMA and any proven hot RAM.
   Measure emulation, PPA, SD and scanout together before splitting work
   across cores. Keep CPU timing and state ownership together, and only
   hand off work with clear ownership, as the NES scanline worker does.

## GBA milestones

1. **Choose a core with an early rev1 benchmark.** First try the MIT
   RustBoyAdvance-NG ARM7TDMI and core as a host-only dependency, then
   strip its desktop storage, logging/debug and frontend requirements for
   a RISC-V probe. Check accuracy and missing hardware subsystems,
   including legacy PSG audio. Use the same workloads for a pinned mGBA
   C reference on the host and the Rust timing probe on rev1. If the Rust core needs major
   correctness repair or lacks a viable hot path, prefer a scoped Rust
   translation of selected MPL-2.0 mGBA modules over a whole frontend
   conversion. Pick the base after baseline traces, a `no_std` build,
   and actual device timings. [RustBoyAdvance-NG](https://github.com/michelhe/rustboyadvance-ng)
   · [mGBA](https://github.com/mgba-emu/mgba)
2. **Boot and execute.** Bring up ARM/Thumb dispatch, memory and cycle
   accounting, interrupts, timer and DMA ordering, then enough PPU
   register and scanline behavior for an open homebrew test ROM. Start
   with an optional user-provided BIOS for reference parity. Add a
   documented high-level BIOS implementation for required SWIs only
   after checking boot state and test coverage. Run ARM/Thumb vectors and
   the mGBA suite for bus, I/O, DMA, timers and PPU. Use deterministic
   input and compare state and native frames with mGBA. Prioritize
   affine sprites/backgrounds, windows and blending in the stress set.
   [mGBA test suite](https://github.com/mgba-emu/suite)
3. **Finish cartridges and audio.** Support SRAM, Flash 64/128 KiB,
   EEPROM variants and RTC/GPIO for supported cartridges. Detect save
   hardware with known ROM metadata and an override when detection is
   ambiguous. Test actual save commands, quiet-period flush, leaving the
   game, restart, and an interrupted write with recovery. Support raw
   battery saves where practical and keep RTC metadata explicit.
   Implement Direct Sound FIFO/DMA plus PSG. Test samples, DMA
   refill timing and on-device underruns.
4. **Handle ROMs by size.** Start with resident ROMs within the available
   headroom and cover 16 MiB carts after measuring a full session. The
   current P4 loader caps ROMs at 8 MiB. A 32 MiB GBA ROM cannot safely
   be assumed to fit in a board with 32 MiB total PSRAM. Later add a
   sector-aligned read-through ROM cache through the SD owner. Benchmark
   sequential fetch, random branches, data and DMA reads, and shared SD
   traffic. Keep guest timing deterministic while host cache misses
   suspend work. Preserve the hardware-visible ROM mirrors and address
   rules. Keep oversized carts behind a clear size error until the
   cache passes the same pacing checks. [GBA hardware reference](https://problemkaputt.de/gbatek.htm)
5. **Test with a game running on the frame.** Include a private
   Pokémon GBA save/RTC round trip and a graphics- and DMA-heavy cart,
   alongside reproducible open fixtures. Measure the interpreter before
   adding an instruction decode cache or moving code to IRAM. Count
   actual emulated frames, since panel Hz alone cannot verify game speed.

## GBA status (November 2026)

The core is `p4/rust/kameno-gba`: the RustBoyAdvance-NG ARM7TDMI and video
code (MIT) with a new machine, bus, scheduler, DMA, timers, audio mixer,
cartridge RTC (after mGBA's GPIO state machine, MPL-2.0) and high-level BIOS.
It is `no_std`, has no C, and builds for the host and the P4. Host checks:
the fixture, ten `gba-tests` ROMs, and scripted Emerald runs compared frame
by frame (`tools/emulators/gba`). On the frame, games load from `/ROMS`
(uploaded over USB with `p4/tools/protocol_ping.py … upload` or the Wi-Fi
page), with battery saves, an RTC clock file beside the save, Direct Sound
and PSG audio, and a 900×600 picture with optional translucent controls.
Mosaic (backgrounds and objects) is implemented, with unit tests for the
background blocks; an Emerald save made in game survives a restart
(`tools/emulators/gba/README.md`, "Emerald save round trip").

Emerald on the rev1 board runs at about 36 fps with every frame drawn:

| Work per frame | Time |
| --- | --- |
| CPU, timers, DMA, audio (core A), alone | ~20 ms |
| Same, in real play | ~25–27 ms (IPC 0.69 vs 0.85: L2/PSRAM contention with core B) |
| Drawing one frame (core B) | ~15 ms |
| PPA scale to 900×600 (I/O thread) | ~15 ms, off the executor |

What got it there, measured on the device: idle-loop skipping (68% of the
intro's instructions were a VBlank wait), lazy audio sampling, 32-bit clock
arithmetic, word-based RAM and ROM, instruction fetch fast paths, flags kept
as fields, rendering on the second core from recorded line registers with
dirty-page VRAM hand-off and a palette write log, painter-style composition,
per-frame object line masks, a shared session region in internal RAM for the
running game, the Game Boy frame buffers moved to PSRAM, and a 256 KiB L2.
Tried and measured without gain: IRAM placement of hot code (and IRAM is full
without moving ESP-IDF's own IRAM code to flash), internal IWRAM, removing
mid-frame yields, and runtime-decoded ARM handlers.

Follow-up on the rev1 board with the speaker muted and the audio mixer
running: Emerald reached 42.8–42.9 fps in the gameplay portion of the
scripted run. CPU emulation took 22.8–23.6 ms per frame. The test included
batching instructions while IRQs are masked and cutting scanline
composition work. With the default 256 KiB L2 the largest free internal
heap block was 31 KiB. Reducing L2 to 128 KiB let an early allocation
place the 96 KiB renderer VRAM snapshot in internal RAM, but the same
gameplay ran at about 39.8 fps. The shipping configuration retains the
256 KiB L2.

With the speaker at 5% and the on-screen controls visible and changing,
the interpreter run completed 3,600 frames and returned to the library.
Steady intervals ran at about 37–38 fps, and 673 of the 3,600 frames missed
the renderer handoff.

### Block translator (`kameno-gba` feature `jit`, firmware feature `gba-jit`)

Instruction mix first (`cargo run -p kameno-gba --features insn-trace
--example insn_mix -- ROM [FIRST LAST]`, the P4 benchmark input, after idle
loop skipping). Emerald gameplay, frames 1800-3300, 59.8 M instructions:

| | Gameplay | Intro (300-1500) |
| --- | --- | --- |
| ARM in IWRAM | 50.9% | 40.3% |
| Thumb in ROM | 48.4% | 59.1% |
| Thumb IWRAM, ARM ROM/BIOS | 0.7% | 0.6% |
| Mean basic block (ends at control flow) | 10.0 insns | 7.3 insns |
| Half of instructions in blocks of | ≤ 15 | ≤ 13 |
| Flag writers / written flags dead in block / dead overall | 37% / 65% / 83% | 38% / 56% / 79% |
| Code covering 90% / 99% of instructions | 33 blocks, ~1.1 KB / 354 blocks, ~6 KB | 28 blocks |

The hottest code is the m4a sound mixer, ARM in IWRAM (27% in one block);
20% of ARM instructions are conditional and half of those fail. ARM had to
be in the first version.

Design (`p4/rust/kameno-gba/src/jit/`): blocks end at control flow; all
guest registers live in host registers (r0-r9 in s2-s11, r10-r14 in a3-a7),
the context in s0, the cycles left in s1, and N/Z/C/V in the context (in
internal RAM on the P4). Each block starts with a worst-case cycle check and
otherwise runs a copy that checks the budget before each instruction
(generated on first use), so translated code stops exactly where the
interpreter would: frames, cycle counts and all register state match the
interpreter (`jit_lockstep` and `headless --jit --frame-log`). Costs come
from WAITCNT at translation time; a timing change flushes the cache. Direct
branches are patched to jump block to block; BX, POP {pc}, `mov pc` and
loads into PC look the target up in a 4096-entry hash. IWRAM loads and
stores are inline; EWRAM, ROM (wait state 0) and everything else go through
shared routines and the bus. SWI, PSR transfers, SWP and other rare
instructions leave to the interpreter. The idle-loop skip (`skip_idle_loop`)
runs inside generated code. Code in work RAM is tracked per word (with a
1 KiB page summary checked by translated stores); a write to it invalidates
the blocks covering it, their incoming links are unpatched, and DMA or
interpreter writes are noticed by the bus. Flag liveness looks into the
branch targets. The host build runs generated code in a small RV32IM
emulator, which is how the translator is tested against the interpreter.

On the device the arena is executable PSRAM (`kameno-app/src/jit_code.rs`):
1 MiB allocations, each mapped a second time with execute permission, so a
fragmented heap still gives several megabytes; blocks never cross a chunk.
It takes up to `KAMENO_GBA_JIT_MB` (default 6) while leaving 2 MiB of PSRAM
free, because block metadata grows with the number of blocks (a 5 MiB arena
with 1 MiB left ran the heap out after about 1,500 frames). With Emerald 6.8
MiB is free at the start, and 4 MiB at about 460 bytes per block holds the
gameplay working set; it flushes 4-5 times while the game boots, then not. Logged
during play, free PSRAM falls from 2.8 MiB (after the arena) to about 1.1
MiB as block metadata and the session grow, so 4 MiB is the most this board
gives while the ROM, framebuffers and the rest are resident.

PSRAM during a game: the ROM (16 MiB, one block), three 1024x600 display
framebuffers (3.5 MiB), and before this change the slideshow's three decoded
photos (about 1.2 MiB each). The photos are now freed before a ROM is
allocated (`photo::release_for_game`) and reload when the game ends.

Emerald on the rev1 board, same session, 300-frame averages of emulation
time per frame (`KAMENO_GBA_JIT_AB` alternates 600 interpreted and 600
translated frames from frame 1800):

| | Emulation | RV32 instructions | Cycles |
| --- | --- | --- | --- |
| Interpreter | 30.3-33.2 ms | 7.3-8.3 M | 10.9-12.0 M |
| Translator | 13.4-13.5 ms | 1.88 M | 4.8 M |

A build with no translator measured 24.8-27.4 ms in the same scenes, so the
gain is about 2x against a clean interpreter and 2.4x within one session.
The renderer is now the limit: about half of the translated frames miss the
renderer handoff (150-160 of 300).

Remaining, in order of expected effect:

PC samples (`pc-profile`, now also for sessions started after boot; 250 Hz
per core, both cores, A/B windows of the same run): in translated windows
11.7% of all samples are in generated code (616 of 5,258), about 30% of the
emulator's own time. The rest is Rust (bus helpers, timers, events, audio)
and the display path: overlay compositing (`composite_rgb565_span`),
renderer scanlines, the blit copy and the on-screen controls
(`Canvas::circle`). Faster code fetch could save at most about 4 ms per
frame, so internal RAM for hot blocks is not worth its scarce space yet.

1. Renderer and display path (core B, overlay compositing, PPA scale) for
   drawn 60 fps.
2. The Rust side of emulation: batch entry and exit (about 670 per frame),
   timer and audio events, helpers for I/O.
3. Keep N/Z in a register across a block (compare-and-branch fusion beyond
   the current reuse of the result register), and cheaper multiply timing.
4. An arena built from several PSRAM chunks, so fragmentation cannot shrink
   it; and for 32 MiB ROMs, ROM paging from SD.

## PICO-8 milestones

1. **Prove the VM before porting the full API.** Start with a Rust
   compiler/interpreter experiment against the PICO-8 dialect. Compare
   adapting Piccolo's pure-Rust VM with translating the necessary
   z8lua compiler, numeric and VM pieces from C. Check `no_std`, allocator
   and GC limits, execution fuel, 16.16 wrap/rounding, extended syntax,
   table and string semantics and coroutines. Verify runtime semantics
   alongside the syntax. Use z8lua/FAKE-08 as host references and compare against
   the documented player behavior using original probe carts.
   [PICO-8 manual](https://www.lexaloffle.com/dl/docs/pico-8_manual.html)
   · [Piccolo](https://github.com/kyren/piccolo)
   · [z8lua](https://github.com/samhocevar/z8lua)
2. **Implement the offline player.** Parse text `.p8` first and add
   bounded PNG cartridge extraction and code decompression in Rust
   before release. Bring up `_init`, `_update`/`_update60`, `_draw`,
   `btn`/`btnp`, graphics, palette and draw state, shared sprite/map RAM
   and memory access, then SFX/music and `cartdata`/`dset`/`dget`.
   Use a 128×128 native surface and preserve the guest memory map so
   `peek` and `poke` see graphics changes. Port selected FAKE-08
   algorithms where useful and track their individual provenance.
   Defer the editor, BBS/SPLORE, networking and multi-cart loading.
   [FAKE-08 and component licenses](https://github.com/jtothebell/fake-08/blob/master/LICENSE.MD)
3. **Test behavior and resource limits.** Use cart fixtures for fixed
   point edge cases, memory aliasing, palette swaps, clipping, input
   edges, pattern/audio timing and 256-byte cart-data persistence.
   Compare frame hashes and deterministic PCM against appropriate
   reference workloads. Try permissively licensed real carts at both
   tick rates. Bound decompression, VM heap, API callback work and
   execution per tick. Test malformed PNGs and a runaway cart. The
   frame must remain responsive and allow returning to Games.

## PICO-8 status (November 2026)

`p4/rust/kameno-pico8` is a pure-Rust player: `.p8.png`/`.p8` loading
(both code compression formats), a lexer and parser for PICO-8's Lua
dialect that resolve locals, upvalues and globals at parse time, a
compiler to register bytecode (`compile.rs`), and a bytecode VM with
16.16 fixed-point numbers, metatables, varargs, `goto` and coroutines
(`cocreate`/`coresume`/`costatus`/`yield`; a coroutine is its own register
stack and frames). The heap (tables, closures, captured cells,
coroutines) is mark-and-sweep, collected at any instruction since every
live value is in a register. Then the drawing, map, text, memory and input
API, and the sfx/music synthesizer. `examples/p8run` runs a cart headless
(`--autoplay` plays it, `--exec FRAME:CODE` runs Lua in it, for example
`load_room(3,0)` to jump to Celeste's fourth stage, `--dump` writes frames,
`--audio` writes sound) and reports frame times, collections and heap
calls.

On the frame Celeste runs at its full 30 fps. Each frame runs on the
`offload::DEEP` lane (a 256 KiB PSRAM stack) because natives that call
back into the cart nest the interpreter. A screen task on the other core
zooms the 128x128 screen 4x (exact pixel blocks) into a 512x512 picture,
which the PPA scales to 600x600 ("sharp bilinear": the PPA filters, so
scaling the 128 px screen directly blurs it).

Measured in play (`KAMENO_PICO8_AUTOPLAY=1`, `KAMENO_PICO8_EXEC` for a
stage): stage 1 averages 4.7 ms of cart code per frame; stage 4, the
heaviest (eight falling blocks, each checking every object), 18 ms, worst
about 35 ms on a respawn (the room's objects are rebuilt). On a desktop
the worst stage averages 0.27 ms. What made the difference on the P4:
compiling to bytecode instead of walking the tree (about 2x); reusing
collected tables (every heap call takes a lock shared by both cores; a
collection's frees had cost about 40 ms); inline caches for fields and
globals with names interned at parse time; arithmetic and comparisons in
line, and comparisons fused with their jumps; and calls that no longer
clear and refill the caller's registers.

In a follow-up hardware sweep, autoplay exercised each of the 31 rooms
for 300 frames while the screen and audio mixer remained active and the
speaker was muted. Throughput rounded to 30.00 fps across the rooms, with
no missed screen handoffs or superseded pictures. Room 4 had the slowest
individual compute time at 34.7 ms (31.5 ms in the cart), exceeding the
33.3 ms interval even though throughput recovered and every picture was
presented.

With active controls and the speaker enabled, I2S backpressure alone
produced uneven frame starts. Adding an absolute frame deadline brought
display misses down from about 16% to 2.5% at 25% volume. In the 5% volume
run with ordered picture retention, the emulator ran all 31 rooms at
about 30 fps. Of 9,660 emulated frames (including warmup and tail), the
renderer published 9,654 and the display presented all 9,654. Six frames
ran out of free picture slots, five during room gameplay. The benchmark
stopped and returned to the library with an empty presentation queue.

Not done: P8SCII control codes in `print`, custom sfx instruments, and the
pause menu. The VM still runs about 200 RISC-V instructions per loop
iteration of `x=x+i` (three ops); a leaner dispatch (smaller ops, fewer
loads per op) is the next lever for heavier carts.

## Follow-up consoles and release gates

- **CHIP-8 first through the shared runner.** Add keypad, 60 Hz timers,
  opcode clock and quirk profiles. Pass the opcode, flags, keypad and
  quirk suites. Add SUPER-CHIP only after its scroll and high-resolution
  behavior has fixtures. [Timendus test suite](https://github.com/Timendus/chip8-test-suite)
- **Master System, then Game Gear.** Evaluate BSD-3-Clause Rust iz80
  for Z80 step timing and interleaving, then add memory/port decoding,
  scanline VDP, PSG and cartridge banking. Reuse those components for
  Game Gear, adding its cropped viewport, palette, Start and stereo
  routing. Validate IRQ timing, scrolling, audio and battery SRAM.
  [iz80](https://github.com/ivanizag/iz80)
  · [Z80 single-step vectors](https://github.com/SingleStepTests/z80)
- **Try PC Engine before committing to Mega Drive or SNES.** Run one
  headless core and one representative high-load scene per candidate on
  rev1 with sound. Advance whichever meets the timing and memory
  budget. Scope the first release to ordinary cartridge hardware and
  add special variants only with separate compatibility evidence.
- **Publish device results per system.** As initial targets, game time
  should stay within 0.2% of nominal over ten minutes, with no audio
  underruns or missed presentations attributable to overload in steady
  play. For 60 Hz workloads start with a p99 emulation budget of 12 ms
  and measure the composition critical path separately against the
  16.67 ms panel interval. Run representative games with audio, touch
  or HID, active Wi-Fi and SD traffic. Check clean input on pause and
  resume, no ghosting in scrolling or overlays, stable memory across
  20 launches, and save/restart plus failed-write recovery. Record ROM
  fixture hashes and toolchain, hardware revision, timings and scope.
  Keep failed compatibility cases separate from performance failures.

Start by capturing the rev1 timing baseline, defining the runner
interface and preparing a headless harness. Then assign separate packets
for CHIP-8 opcodes and fixtures, keypad mapping, and file discovery.
Validate the assembled upload-to-exit path on the frame. Prepare the
GBA reference traces and PICO-8 dialect fixtures while the core probes
are underway, then use their results to scope the first port packets.
