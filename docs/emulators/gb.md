<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GB/GBC work cards

**G1 complete.** Frozen source + real C2Rust build + differential replay proven.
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

### G2 review findings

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

## Later cards (not ready)

After G2 acceptance: CPU cleanup, then bus/timers/interrupts/DMA, cartridge
controllers/RTC, PPU, APU, each as separate card with dedicated independent tests
and unchanged G1 regression command. Define exact file scope/checks when each
card becomes ready. Add safe per-instance API after mechanical equivalence;
host standalone completeness precedes no_std/ARM/Supren work.
