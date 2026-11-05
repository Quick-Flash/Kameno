<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GB/GBC work cards

**G1 and G2a–G2f complete.** Frozen source + real
C2Rust build + differential replay were proven at G1. Current independent
timing fixes pass 25/25 Mooneye cases. Original C passes all 16 frozen traces;
Rust matches all 16 corrected-reference cases in debug/release with sanitizer
verification. Rust versus unmodified C still differs by design; report that
separately. G2f repaired the four G2e STOP failures. Next: behavior-preserving
cleanup, tracked in [cleanup-phase4.md](../cleanup-phase4.md). The instance
API, persistence and firmware integration are done; see "Library design" and
"Gates" at the end of this file.
Read [host contract](README.md) first. No firmware dependency in new core.

## Tested scope

Walnut-CGB `a42c186917516cc9c80515ceae1121600a071628`, bundled minigb_apu
from same commit. Exact selected file inventory/hashes:
`tools/emulators/sources.sha256.json`. Core + APU MIT; retain both licenses,
Peanut-GB and SameBoy attribution in derived files.

Fixture source `retrio/gb-test-roms` commit
`c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15`: 11 CPU individual ROMs,
instruction timing, DMG/CGB sound-register ROMs. Acid2 releases: DMG v1.0,
CGB v1.1; exact artifact hashes in fixture manifest. Reference image revisions:
DMG `8a98ce731f96dde032ffb22ec36dc985d78fdb18`,
CGB `04c6ca40cf75b6a93513fe596de4ab797efaff97`.

Baseline: **16/16 pass**, comprising 14 required cases and two sound probes.
C repeatability, fatal ASan/UBSan, translated Rust debug/release all pass;
all checkpoints match C. These are 16 ROM cases, not 16 individual CPU vectors.
CPU ROMs select CGB-compatible mode; DMG acid2 and DMG sound cover DMG mode.
ROM-only and MBC1 cartridges exercised. Other advertised MBCs/RTC remain
unvalidated, although their logic must remain in mechanical port.

Host `sizeof(gb_s)=50048`, APU context 312 bytes. Harness additionally owns
46080-byte native frame and 131072-byte maximum cartridge-RAM fixture buffer.
These are x86_64 test sizes, not RP2350 budgets. No optimization in G1.

## G1 — import standalone mechanical Rust library

Prerequisite: GB C check and sanitizer command pass; translator available at
recorded version. Scope: `supren/crates/supren-gb/**`, root `Cargo.toml` workspace
membership and `Cargo.lock` only. Harness/vendor/fixtures/goldens remain frozen.

1. Run GB C check, sanitizer and translation commands from README.
2. Inspect `target/emulators/gb-translated/`. C2Rust emits core plus runner in
   `src/tools/emulators/gb_reference.rs`, APU in
   `src/vendor/emulators/walnut/examples/sdl2/minigb_apu/minigb_apu.rs`.
   Generated `lib.rs` currently contains only APU module: copying that file
   alone does **not** create GB library.
3. Create workspace crate `supren-gb`, library `src/lib.rs`, translated core
   `src/core.rs`, APU `src/apu.rs`, host binary `src/bin/gb_reference.rs`.
   Preserve generated structs, unions, bitfields, arithmetic and control flow.
   Initial `c2rust-bitfields = "=0.22.1"` dependency is allowed and required.
4. Move emulation definitions from generated runner module into library.
   Move host-only ROM file loading, `main`, `read_rom`, `read16`, `read32`,
   `read_ram`, `write_ram`, `error`, `serial`, `line`, frame/audio capture and
   trace formatting into binary. Keep same reset, callbacks, zeroed memory,
   fixed RTC, frame pacing and PCM sampling. APU emulation belongs to library.
   Keep initial one-instance callback arrangement; no ownership/API redesign.
   Rust binary calls Rust library's CPU/PPU/APU. No compiled C core, `cc`
   build dependency, or C emulator link fallback.
5. Keep generated nightly features where needed. Relocate crate attributes
   correctly; update generated crate/module names. Keep full upstream MIT
   notices plus project's required source header. Document unsafe/global state
   as translation debt. Do not fix timing or refactor opcodes in this card.
6. Ensure binary accepts `ROM FRAMES [RAW_FRAME_PATH]` and `--sizes`, with
   exact frozen output contract. Keep heap allocation for host ownership.
7. Run `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb`, `cargo xtask fmt`,
   `cargo xtask check-licenses`. Acceptance must show **16 pass in debug and
   16 pass in release**, zero trace mismatches. Source check/sanitizers remain
   **16 pass**. Record evidence under this card.

Gate: independently built Rust library runs selected DMG/CGB ROMs through thin
host binary, including audio, with exact baseline behavior. This gate does not
claim full console correctness or safe Rust; G2 below validates system behavior.

### G1 execution record

- `cargo xtask emulator-check --console gb`: 16/16 pass.
- `cargo xtask emulator-sanitize --console gb`: 16/16 pass.
- `C2RUST=/tmp/supren-c2rust-tools/bin/c2rust cargo xtask emulator-translate --console gb`: translated core/APU debug and release builds pass.
- `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb`: 16/16 pass in debug and release; zero trace mismatches.
- `cargo xtask fmt` and `cargo xtask check-licenses`: pass.
- Plain `cargo xtask emulator-accept --console gb` fails at release candidate compilation before release fixtures: host `core` uses `unwind`, while workspace release requests `immediate-abort`. The host-only `abort` override above resolves this without changing emulation output.

### Rust no_std checkpoint

After G1, the library was marked `#![no_std]`. Removed unused C host-runtime declarations and replaced the translated `memcpy`/`memset` calls with equivalent `core::ptr` operations. Host runner remains std-based and separate from the library.

- `cargo check -p supren-gb --lib`: passes with `#![no_std]`; normal dependencies contain only Rust `c2rust-bitfields`.
- GB crate contains only Rust source. Target release `rlib` references the Rust audio callbacks, Rust core/bitfield methods, panic hooks, and `__aeabi_memclr*` compiler builtins; no libc functions. The temporary no_std link probe resolves them.
- `cargo check --target thumbv8m.main-none-eabihf -p supren-gb --lib` and `cargo build --target thumbv8m.main-none-eabihf -p supren-gb --lib`: pass. Enabled the dependency's `no_std` feature and made `INT_FAST16_MAX` follow target `c_long` width; x86_64 remains unchanged.
- `python3 tools/emulators/gb-no-std-link.py`: generates temporary bare-metal `no_std` binary referencing `gb_reset`, and links debug/release with Rust `audio_read`/`audio_write` stubs. Link-only; no firmware or device run.
- `cargo test -p supren-gb --lib`: library tests pass. No host ABI size assertion: C layout sizes are host-ABI-specific and must not gate non-Linux hosts.
- `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb`: re-run after conditional JR correction; 16/16 pass in debug and release, zero trace mismatches.
- This proves library compilation only. Firmware link/callback integration, panic policy, and device execution remain pending. G2 and broader acceptance still precede integration.

## G2 — SM83 instruction and system checks (in progress)

Add pinned SM83 single-step vectors and instruction-level test adapter; compare
registers, flags, memory/bus effects, and cycles. Add independent timer,
interrupt, HALT/STOP, DMA, and CGB speed system cases. Do not start CPU refactor
using frame traces alone.

### G2 review findings (historical, before G2a)

These findings preserve the original failed checkpoints. Current results are
in the G2b/G2c/G2d execution records below; this historical 23/25 result is not
the current Mooneye total.

- [SingleStepTests/sm83](https://github.com/SingleStepTests/sm83) `v1` at
  `f9c30210245dd691661db39f5ace022c465ecc2f` contains 244 legal base + 256 CB
  opcode files, 1,000 cases per file (500,000 total). Cases carry initial/final registers and sparse
  RAM, plus M-state bus samples. Dataset assumes flat 64 KiB RAM with no memory
  mapping; README says data derives from Ares and may contain errors. README
  says to ignore IME/IE for this vector format. Repository advertises MIT.
  Individual fixture hashes are not pinned in this workspace yet.
- Translated core exposes `__gb_step_cpu_x`, but it steps through Walnut's
  mapped ROM/VRAM/WRAM/I/O/MBC bus and peripheral timing. `gb_run_frame` repeats
  that step until frame completion. Neither is a flat-memory instruction
  adapter, and current core exposes no per-M-state bus trace callback.
- Test adapter runs translated `__gb_step_cpu_x` against flat 64 KiB memory and
  compares registers, sparse RAM, bus reads/writes, and defined elapsed cycles.
  It does not replace production bus behavior. The vector gate is pinned by
  source revision/tree, 500 files, 1,000 cases per file, and 500,000 total.
- First vector run exposed missing untaken `JR cc` displacement reads. Rust now
  fetches displacement for all four conditional JR opcodes; branch target and
  taken-cycle increment remain conditional. RGBDS defines the instruction as
  two bytes, 2 M-cycles untaken / 3 taken. Frozen C remains unchanged.
- Vectors then exposed duplicate `[HL]` reads in `ADD`, `ADC`, `SUB`, `SBC`, and
  `CP`; Rust now reads the operand once and reuses it for result and flags.
- Vectors exposed untaken conditional `JP`/`CALL` skipping both immediate-byte
  reads. Rust now reads both bytes unconditionally; branch, stack writes, and
  extra taken cycles remain conditional. Frozen C remains unchanged.
- RGBDS marks HALT and STOP cycle counts unspecified (`Cycles: -`). The adapter
  skips elapsed-cycle comparison for these two opcodes; register, memory, and
  bus checks stay active. No fixture data or expected results changed.
- `CARGO_PROFILE_TEST_OPT_LEVEL=3 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true
  python3 tools/emulators/sm83.py test`: 500,000/500,000 pass in debug-assertion
  test profile and 500,000/500,000 pass in release. The environment override
  avoids the default test profile's multi-minute runtime; it changes code
  optimization only, not assertions or test logic.
- `cargo test -p supren-gb --lib` passes with one ignored vector test. Removed
  Linux-only x86_64 C-layout size assertion; host ABI measurement must not gate
  tests on other platforms.
- After JR correction, `cargo check --target thumbv8m.main-none-eabihf -p
  supren-gb --lib` and `python3 tools/emulators/gb-no-std-link.py` pass; probe
  links debug and release.
- Reduced cause: `JR NZ` (`0x20`) with Z set skipped `__gb_read` for its operand,
  then advanced PC. Frozen Walnut C `__gb_step_cpu_x` at `vendor/emulators/walnut/walnut_cgb.h:8223` has same branch. RGBDS specifies this as a two-byte instruction, so Rust now reads its signed displacement on both taken and untaken paths. The same correction applies to `JR Z`, `JR NC`, and `JR C`; cycles and PC update remain conditional. Frozen C stays unchanged as original baseline.
- Direct temporary C probe of that exact initial state, linked against the frozen
  header, reports `reads=1 072f pc=0731`; C baseline reproduces original Rust
  result and fails that vector bus checkpoint too. Probe lived in `/tmp`; no
  baseline source, harness, or fixture changed.
- G2 remains open for system-level timer, interrupt, HALT/STOP wake, DMA, and
  CGB double-speed checks. The single-step opcode vectors do not validate these
  interactions, so CPU cleanup and idiomatic refactor stay gated.
- Rust `__gb_write` now resets `counter.div_count` when software writes DIV,
  matching DIV's reset semantics. This does not repair the failed Mooneye timer
  checkpoints; `tima_count` remains a separate interval counter.
- Independent system ROMs: Mooneye Test Suite snapshot
  `mts-20240926-1737-443f6e1`, archive SHA-256
  `e5b1ed3d928d879263f5b852e4ba20514550d5bc7559775b140e8df4ab4dd4b3`;
  upstream suite is MIT-licensed. `python3 tools/emulators/mooneye.py
  target/emulators/gb-rust/release/gb_reference` checks 25 pinned timer,
  interrupt/HALT, and OAM DMA ROMs using
  the suite's serial pass/fail protocol. The script uses a separate cache and
  does not modify existing fixtures, expected results, or `check.py`.
- Current Mooneye result: **23/25 pass** in Rust release, **7/25** in frozen C.
  Rust passes all four timer clock rates, all DIV-trigger variants, rapid TAC
  toggling, TIMA overflow and reload-window writes, interrupt-entry timing,
  three HALT checks, and all five selected OAM DMA cases.
  `sources-GS` now passes after fixing DMG DMA source
  mirroring for pages E0-FF (E0→C0, FE→DE, FF→DF).
  Rust still fails `halt_ime0_nointr_timing` and `halt_ime1_timing2-GS`.
- Rust DIV writes reset visible DIV and divider phase, clear coarse timer phase,
  and apply falling-edge increment to TIMA. TAC writes apply a falling-edge
  increment when changing the selected timer signal. The write takes effect
  after two T-cycles in the final M-cycle; this phase passes `rapid_toggle`.
  `div_write` and rate tests also pass where frozen C fails. FF46 now retains
  the full written source page; Walnut's modulo
  `0xF1` truncated valid register values. Pan Docs describes timer behavior at
  [Timer and Divider Registers](https://gbdev.io/pandocs/Timer_and_Divider_Registers.html).
- Rust now clocks TIMA from falling edges of selected DIV bits and holds TIMA at
  `00` for four T-cycles before reloading TMA and requesting the timer interrupt.
  A direct unit test checks overflow, the four-cycle window, reload value, and
  interrupt request. `tima_reload`, `tima_write_reloading`, and
  `tma_write_reloading` pass. CPU bus accesses now advance DMA at each access,
  and timer state catches up at timer-register reads and writes. Same-T-cycle
  reload state handles writes on the reload edge.
- `intr_timing` verifies interrupt handling consumes five M-cycles. Rust now
  charges those 20 T-cycles when servicing an interrupt; this passes that ROM.
  EI now enables IME after the following instruction; DI cancels pending EI,
  while RETI enables IME immediately. `reti_intr_timing` and `halt_ime0_ei`
  pass. Two HALT timing ROMs still fail. In `halt_ime0_nointr_timing`, DIV
  samples are `D=0x41, E=0x41`; expected `D=0x11, E=0x12`. HALT wakes on VBlank,
  but elapsed CPU divider cycles disagree with required timing.
- Frozen G1 regression currently differs at four debug checkpoints:
  `gb-cpu-02` checkpoint 24 (expected `A=0d60, div=232,
  RAM=daa4dcdbf5349bd2`; actual `A=2640, div=224,
  RAM=e5b442d9d487ee78`), `gb-timing` checkpoint 23 (expected
  `PC=c2e0, HL=dff1, lcd=0, div=196, RAM=7cecc2bdceca378c`; actual
  `PC=c2d7, AF=0080, BC=00ff, DE=c877, HL=9000, div=72,
  RAM=79ea41a851e1bc1e`), and Acid2 timing at checkpoint 9/14. Both Acid2
  frame hashes still match frozen values. Remaining CPU and sound fixtures pass.
  G1 regression is not green while these timing differences remain unresolved.
- OAM DMA now has per-T-cycle transfer state, CPU bus blocking outside HRAM,
  delayed start/restart, and mapped byte reads through `__gb_read`. All five
  selected Mooneye DMA tests pass. Frozen C source and all fixtures remain
  unchanged.
- Latest `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept
  --console gb` run still has four
  frozen trace mismatches: `gb-cpu-02` checkpoint 24, `gb-timing` checkpoint
  23, `dmg-acid2` checkpoint 9, and `cgb-acid2` checkpoint 14. CPU and sound
  pass; both Acid2 frame hashes still match. This is a regression against G1's
  recorded 16/16 gate and blocks idiomatic CPU cleanup.
- Mooneye snapshot contains no dedicated CGB double-speed acceptance ROM in the
  selected system groups. CGB double-speed behavior remains unvalidated.
  Idiomatic Rust cleanup remains gated on resolving G2 system checks and frozen
  G1 timer trace.

<a id="g2a-card"></a>
## G2a -- reconcile timing divergences (diagnosis complete; G2 still failing)

Goal: explain the current four frozen-trace differences and reduce the two
remaining Mooneye HALT failures. This card diagnoses; it does not fix the core
or change acceptance. Read the authoritative plan's baseline/correction policy.

Edit scope: `docs/emulators/gb-g2-diagnosis.md` and this card's execution record.
Scratch runners, copied/instrumented source and reduced probes may live only
under `target/emulators/gb-diagnosis/`. Do not edit production Rust, vendor C,
fixture manifests, goldens, harness logic or dependency manifests. Do not commit
build outputs. Do not spawn agents unless the user separately authorizes it.

Run on Linux/WSL from the repository root; use the recorded toolchain/cache.
Inspect scripts before invoking them. `sm83.py fetch` and `mooneye.py` can fetch
inputs; the latter fetches automatically when its pinned archive is absent.
Use existing verified caches when present. Missing prerequisites are reported,
never bypassed or replaced with invented test results.

1. Record HEAD, tool versions, clean/dirty state and available fixture caches.
2. Run `cargo xtask emulator-check --console gb` and
   `cargo xtask emulator-sanitize --console gb`: recorded C baseline is 16/16.
3. Run `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb`.
   Expected nonzero result: four documented cases differ. The current driver
   stops after debug failures, before building release. Independently run
   `CARGO_PROFILE_RELEASE_PANIC=abort cargo build --locked --offline
   --manifest-path supren/crates/supren-gb/Cargo.toml
   --target-dir target/emulators/gb-rust --bin gb_reference --release`, then
   `cargo xtask emulator-check --console gb --candidate
   target/emulators/gb-rust/release/gb_reference`. Do not claim a profile passed
   because it compiled. Preserve both reports and exact commands.
4. Run `CARGO_PROFILE_TEST_OPT_LEVEL=3 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true
   python3 tools/emulators/sm83.py test` with pinned vectors present. Recorded
   result is 500,000 cases per profile. Report any new failure before proceeding.
5. Run `python3 tools/emulators/mooneye.py
   target/emulators/gb-rust/release/gb_reference` after building that candidate.
   Recorded result is 23/25, failing `halt_ime0_nointr_timing` and
   `halt_ime1_timing2-GS`. Report actual totals, including timeouts.
6. Using scratch instrumentation, identify the earliest causal timing/bus event
   behind each changed frozen case, not just its first per-frame hash mismatch.
   Capture exact old/new fields and determine whether each difference is an
   independently justified correction, a real regression, or still unexplained.
   Reduce HALT failures to event sequences covering IME, pending interrupts,
   wake/service timing, divider and LCD progression. Cite primary hardware/test
   sources used; distinguish observed data from proposed explanations.

Deliverable: diagnosis report with reproducible commands, source/test revisions,
actual debug/release totals, failure artifacts, per-case causal evidence and
minimal proposed next fixes. If C is not a valid oracle for a changed behavior,
say why and identify the independent expected result. Include a proposed narrow
correction ledger contract; do not implement it in this card.

Gate: every current difference has a supported explanation or an explicitly
bounded unresolved cause with its reproducer. Propose the next single scoped
fix/verification card and stop. Passing this diagnostic gate does not make G2
green, waive a HALT failure, or authorize CPU cleanup. If prerequisites cannot
be reproduced, report the exact blocker and completed analysis instead.

### G2a execution record

The initial WSL attempt ran zero emulator tests because its Rust, Clang,
C2Rust, and pinned-cache prerequisites were missing. A Windows continuation
used the exact recorded Rust compiler commit on the MSVC host, but Windows
Clang was 23.1.2 and the recorded Linux C2Rust environment was unavailable.
The candidate passes 10/14 required traces in both debug and release, with the
same four first-checkpoint mismatches; both optional sound probes pass. The C
reference and sanitizer trace comparisons are blocked by Windows CRLF output
versus frozen LF output. Mooneye passes 23/25, with the two recorded HALT ROMs
still failing. SM83 passes 500,000/500,000 in both profiles, taking about 37.5
minutes debug and 43.4 minutes release on this host. The first checkpoints and
exact commands are recorded in [the G2a diagnosis report](gb-g2-diagnosis.md).

The later edition-2024 request was applied to `supren-gb` and its Rust link-probe
template. All 15 first-party workspace members now use 2024. Both ordinary
unit-test profiles pass; the rebuilt runners reproduce all 98 saved artifacts
exactly, and Mooneye remains 23/25. The 500,000-vector gate was not rerun after
these syntax-only changes.

G2a scratch probes now reduce the HALT failures to LCD scheduling: a minimal
LY143/mode2 HALT advances 516 instead of 456 T-cycles; complete halted lines
take 540, and visible-line resets discard phase remainders. The IME=1 ROM
misses VBlank in its first busy-wait round before reaching the later HALT
rounds. Detailed states, primary sources, and reproducers are in the report.
Subsequent scratch C/Rust instruction traces locate the first events of all
four differences. `gb-cpu-02` and both Acid2 ROMs first differ on delayed EI
and then on the correct 20-T-cycle interrupt-entry cost. All 60 Acid2 frame
hashes and final native images still match. Later exact LCD phase values remain
bounded by the demonstrated scheduler defects, not accepted as corrected
goldens. `gb-timing` first changes with divider-edge timer behavior, then
demonstrates a genuine read/write-strobe regression: its timer synchronization
loop cannot finish, and the ROM never emits `Passed` within 600 frames.

The eight-byte synchronization probe fails at all four divider phases in Rust;
C exits within the author's four-iteration bound. The Rust bus writes TIMA at
T11 and samples the following read at T12, creating a 13-T-cycle interval in a
loop that requires a 12-T-cycle window. Separate reduced IRQ/EI/divider-edge
probes retain seven independently justified checkpoints. Frozen C Mooneye was
rerun at 7/25; Rust remains 23/25. No core behavior was fixed in G2a.

G2a completed its diagnostic scope. The subsequent G2b and performance records
below supersede its proposed-next-card status. The diagnostic observations and
unchanged frozen inputs remain the basis for subsequent corrections.

## G2b -- timer IO strobe alignment (complete)

Timer reads now sample at the modeled TIMA write strobe, leaving the final
timer cycle for instruction completion. Four independent synchronization-loop
tests fail before the fix and pass afterward; the complete `gb-timing` ROM now
emits `Passed`. Both ordinary profiles pass five tests, full SM83 passes
500,000 cases per profile, and Mooneye retains 23/25. All 14 required fixture
pass protocols and both optional sound protocols pass. Exact frozen replay
still rejects four cases: 10/14 required traces and both optional traces pass
(12/16 total). No correction ledger or new goldens were introduced. Details:
[G2b evidence](gb-g2b-timer-strobes.md).

## H1 -- single-step HALT performance (complete)

The former flat-memory adapter clocked `INT_FAST16_MAX` peripheral ticks for
each of its 1,000 HALT cases, causing almost all of the 81-minute runtime. A
test-only instruction-boundary correction preserves every defined comparison
and every case, while production and mapped-bus tests retain their scheduler.
The full current-edition suite now passes in 1.14 seconds debug and 1.09 seconds
release, excluding compilation. All 98 saved post-G2b production artifacts
match exactly. This supersedes the earlier parallelization proposal; see
[performance evidence](gb-sm83-performance.md).

<a id="g2c-card"></a>
## G2c -- LCD/HALT deadlines and line phase (complete)

Goal: repair the two reduced LCD-timing defects from G2a, without a PPU rewrite.
Edit scope: LCD event scheduling in `supren/crates/supren-gb/src/core.rs`, focused
tests of the mapped core, this execution record, and
`docs/emulators/gb-g2c-lcd-timing.md`. Scratch stays under
`target/emulators/gb-diagnosis/`. Keep frozen sources, fixtures, expected
results, acceptance logic, native pixel/audio precision, CPU instruction
semantics and APU behavior unchanged. No storage/memory redesign, UI, firmware,
RGB444, ARM work or idiomatic cleanup.

1. Reproduce the G2a nine-state HALT probe and two original Mooneye failures.
   Preserve independent expected 456-dot lines and 80/252/456 modeled mode
   boundaries; do not turn observed buggy output into expected data.
2. Use absolute LCD mode/line boundaries when choosing HALT deadlines. Preserve
   already elapsed line remainders at line transitions. Test normal-speed
   deadlines, boundary-adjacent states, and the modeled CGB double-speed
   conversion without claiming absent hardware-ROM coverage.
3. Add mapped-core regressions for the reduced late-VBlank cases and retained
   line phase. Keep ordinary tests exercising the production scheduler; do not
   activate the flat-memory instruction adapter to make them pass.
4. Run ordinary tests and all 500,000 pinned vectors in debug/release, then all
   25 pinned Mooneye ROMs. Target 25/25; any residual failure requires exact
   first-event evidence, not a reduced pass requirement. Recheck original
   fixture protocols and native Acid2 images, retaining the existing 600-frame
   limits and required/probe membership.
5. Capture strict frozen replay reports in both profiles. Classify new fields
   against the independent timing expectations and existing diagnosed changes.
   Never revert justified corrections or regenerate goldens just to get green
   replay. Correction-aware acceptance remains a separate next card.

Deliverable: exact commands, source/test versions, before/after states, actual
counts, native-output evidence, bounded remaining accuracy limits, and the
single next card status. Follow the work plan's correction policy. G2 is not
complete until required independent tests and correction-aware replay pass.

Execution: [G2c report](gb-g2c-lcd-timing.md). Ordinary tests pass 8/8 per
profile, vectors pass 500,000/500,000 per profile in 1.05/1.04 seconds, and
Mooneye passes 25/25. All 14 required fixture protocols and two optional
protocols pass. Both Acid2 ROMs retain all 60 original frame hashes and their
final native image bytes. Strict frozen replay fails all 16 cases at checkpoint
1; the first instruction-state difference in every case is a retained LCD
line remainder. This is recorded evidence, not permission to waive replay.

<a id="g2d-card"></a>
## G2d -- correction-aware acceptance (complete)

Goal: retain an exact original-C baseline and add independently justified
acceptance for the scoped timer, interrupt and LCD corrections. Original
goldens, frozen sources, fixture membership and native output precision remain
immutable. Do not capture current Rust output as new expected data or ignore
changed fields/cases. No new emulation corrections, refactoring, firmware,
RGB444, UI, memory optimization or ARM work in this card.

1. Establish exact original-C replay on the native host. Resolve Windows text
   translation through a test-only binary-output entry wrapper; do not normalize
   expected files or change the frozen runner. Keep wrapper/build evidence in
   `target/emulators/gb-diagnosis/` until reviewed for durable tooling.
2. Derive correction expectations from the reduced independent models and
   primary hardware evidence in G2a/G2b/G2c. Any corrected reference must have
   explicit reviewed changes and pinned input identities. Porting the Rust
   implementation back into a reference is not an independent oracle.
3. Define a narrow regression gate that retains full CPU, RAM, native pixel,
   audio and clock checks. Prove its negative controls reject corrupt output,
   missing cases, and mismatched source/oracle identities. Preserve the original
   frozen replay alongside it and report both results.
4. Run ordinary tests, both vector profiles, all 25 Mooneye ROMs, original
   protocols and Acid2 images. Report exact commands, actual counts and remaining
   mismatches in `docs/emulators/gb-g2d-acceptance.md`. If an independent expected
   state cannot be established, leave the gate red and identify the first
   checkpoint and reduced cause. Broader accuracy/API work stays gated.

Execution: [G2d report](gb-g2d-acceptance.md). Original C passes 16/16 frozen
cases; Rust matches 16/16 corrected-reference cases per profile, with ordinary
and fatal ASan/UBSan C builds. Thirteen comparator/input tests reject output,
membership, profile and identity corruption. Ordinary Rust tests remain 8/8
per profile, vectors 500,000/500,000 per profile, Mooneye 25/25. No golden or
frozen harness changes. G2d closes the scoped replay gate, not all remaining
system coverage or the complete library objective.

<a id="g2e-card"></a>
## G2e -- STOP and CGB system coverage (diagnosis complete)

Prerequisite: G2d exact corrected replay, both vector profiles and all 25
Mooneye cases pass. Goal: close the explicitly missing STOP/wake and CGB speed
test inventory before beginning CPU/ownership cleanup. Read primary hardware
documentation and inspect the selected core's behavior before changing it.

1. Record supported STOP/wake and KEY1/speed-switch behavior, including PC,
   divider, CPU/LCD clock domains and interrupt/input conditions. Distinguish
   independent hardware requirements from approximations retained by the source.
2. Add focused mapped-bus tests derived from that evidence. Existing flat-memory
   STOP vectors leave elapsed time undefined and cannot prove system wake or
   speed-switch timing. Existing G2c speed tests prove line-clock conversion,
   not the complete STOP/KEY1 interaction.
3. For any failure, capture exact command, first event, expected/actual state
   and reduced cause in `docs/emulators/gb-g2e-system-coverage.md`; scratch stays
   under `target/emulators/gb-diagnosis/`. Define a bounded correction card
   before changing production behavior. Do not silently downgrade required
   coverage or extend the correction ledger merely to bless observed results.
4. Preserve G2d, all 25 Mooneye cases and both full vector profiles. Do not
   modify frozen sources, fixtures, goldens or original harness. No firmware,
   ARM, RGB444, UI, persistence redesign or unrelated core cleanup in this card.

Execution: [G2e report](gb-g2e-system-coverage.md). Seven mapped-bus scratch
tests run: 3 pass and 4 fail. Both armed CGB directions miss STOP padding;
DMG STOP fails to reset DIV and fails to suspend execution. Frozen C reproduces
all four failures. No core behavior changed. Source claims about speed-switch
pause timing need a stronger oracle before selecting a constant. Existing
G2d/vector/Mooneye gates remain passing; the four new system failures stay open.

<a id="g2f-card"></a>
## G2f -- STOP device transition and wake (complete)

Goal: repair the four reduced G2e failures and establish bounded STOP/wake
behavior for the standalone library. Scope: normal active dispatch and its
device-step/frame boundary in `core.rs`, focused durable mapped-bus tests,
and `docs/emulators/gb-g2f-stop-wake.md`. Keep APU algorithms/native output,
frozen sources, fixtures, expected results and the old comparator unchanged.
No general CPU refactor, UI, firmware, RGB444, ARM or memory optimization.

1. Preserve the G2e seven-state reproducer and primary-source identities.
   Establish normal selected-joypad wake, two-byte STOP without pending
   interrupts/held input, divider reset/freeze, and KEY1 arm clearing/speed
   toggling. Explicitly test reset and reentry.
2. Model stopped execution as a device state, with bounded stepping/frame calls
   and explicit input-driven wake. Do not simulate an idle STOP by repeatedly
   executing subsequent opcodes or advancing the CPU divider. Keep normal
   instruction execution and unrelated peripherals unchanged.
3. Preserve all 500,000 pinned instruction-vector comparisons, including STOP's
   existing PC/register/memory/bus observations. The flat-memory instruction
   boundary lacks the mapped joypad/KEY1/clock environment; make the device
   transition boundary explicit instead of skipping cases, ignoring PC or
   inventing new expected results. Explain that distinction with independent
   mapped tests, not a test-only substitute for CPU semantics.
4. Obtain primary hardware/test evidence for the normal CGB speed-switch pause
   before claiming transition timing is accurate. Record unresolved revision
   or interrupt/glitch conditions explicitly; do not select either conflicting
   G2e delay constant merely because it passes current frame fixtures.
5. Run ordinary tests and both full vector profiles, all 25 pinned Mooneye
   cases and the complete ordinary/sanitized G2d gate. Promote the reduced
   failures and wake cases into durable regressions. Any newly affected legacy
   checkpoint needs a first-event diagnosis; no regenerated goldens or blanket
   ledger exceptions. Report actual counts, changed files and remaining limits.

Execution: [G2f report](gb-g2f-stop-wake.md). The device STOP model passes the
mapped regressions, 500,000 vectors per profile, Mooneye 25/25, the CGB-C
hardware STOP/KEY1 gate 11/11 per profile, and the corrected replay gate 16/16
per profile. The reference's STOP correction is reviewed in the timing patch
ledger, and the device step no longer writes JOYP.

Cleanup is tracked in [cleanup-phase4.md](../cleanup-phase4.md). Link-cable multiplayer
is feasible but is not implemented or accepted; the instance API should permit
separate emulator states and an eventual externally synchronized serial link.

## Later cards

Cleanup is in [cleanup-phase4.md](../cleanup-phase4.md), which carries the
GB snapshot gate. The existing no_std and ARM link probes are preliminary
evidence, not outstanding import tasks.

## Library design

- **Instance API.** `Gb<H: Host>` owns its host. `Host` is a trait:
  `rom_read` and `rom_len` are required; cartridge RAM, errors, boot ROM, line
  output (`draws_lines`/`draw_line`, which receives the CGB palette state) and
  serial default to "callback absent". Static dispatch, so calls inline (about
  3% faster than `fn` pointers, identical traces). Two instances are two `Gb`
  values.
- **Persistence.** `state.rs`: `save_state`/`load_state` (full machine plus
  cartridge RAM) and `save_battery`/`load_battery` (cartridge RAM, RTC
  registers and sub-second counter). Format: magic, `u16` version, ROM
  identity (title, header and global checksums, length), explicit
  little-endian fields, FNV-1a-64 trailer. Saves stream through `StateSink`;
  loads check length, magic, version, ROM, checksum and every bool/enum before
  any field changes. Field lists destructure each struct without `..`, so a
  new field fails to compile until the format covers it.
  `gb-state-roundtrip.py` restores at four frames on 42 ROMs in both profiles
  and requires the uninterrupted trace. MBC2 internal RAM is not saved, but
  `init` clears `cart_ram` for MBC2 headers (no declared RAM), so it is also
  unusable: an inherited emulation gap, not lost save data.
- **Speed (host, 2026-10-22, Ryzen 9 7900X, release).** The timing corrections
  cost about 2.3x versus the original C (the original is fast because it is
  inaccurate; comparing Rust against it compares different emulators). Rust is
  about 14% slower than equally corrected C (7.61 s vs 6.70 s over six
  fixtures x 6000 frames), with identical traces. The host runs 50-160x faster
  than real time, which says little about the RP2350 (XIP cache dominates);
  measure on the device. The next lever is batching timer/LCD catch-up to
  event deadlines with identical traces. `tools/emulators/gb-bench.py
  --candidate NAME=PATH ...` reproduces it (first candidate is the baseline;
  the stock runners hash about 230 KB per frame, which compresses ratios).

## Gates

Run these for any `supren-gb` change. Build the debug runner too
(`cargo build -p supren-gb --bin gb_reference`) before the stop-cgb and
corrections gates.

| Command | Must report |
| --- | --- |
| `cargo test -p supren-gb --lib` and `--lib --release` | 0 failed |
| `python3 tools/emulators/sm83.py test` (after one-time `sm83.py fetch`) | 500,000 pass, both profiles |
| `python3 -B tools/emulators/mooneye.py target/release/gb_reference` | 25/25 |
| `python3 -B tools/emulators/gb-stop-cgb.py test --candidate target/debug/gb_reference --candidate target/release/gb_reference` | 11/11 per profile |
| `python3 -B tools/emulators/gb-corrections.py --candidate target/debug/gb_reference --candidate target/release/gb_reference` | 16/16 per profile |
| `python3 -B tools/emulators/gb-state-roundtrip.py --candidate target/release/gb_reference --candidate target/debug/gb_reference` | all round trips match |
| `python3 -B tools/emulators/gb-bench.py --candidate before=... --candidate after=target/release/gb_reference` | `after` total >= 0.95x |
| GB snapshot ([cleanup-phase4.md](../cleanup-phase4.md#gates)) | diff empty |
