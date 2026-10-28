<!-- This Source Code Form is subject to the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES Rust refactor progress

## Plan replacement: 2026-10-28

Active plan now uses stages I0-I8 in
[nes-rust-refactor-plan.md](nes-rust-refactor-plan.md), superseding the pointer
cleanup objective and earlier R0-R7 execution sequence. New stages are pending;
this update changes documentation only. Existing records below retain historical
checks and decisions, without accepting current device speed or memory layout.
First action: freeze current dirty tree and establish fresh behavior/performance
baseline, including unresolved XIP and synchronous-packing changes recorded in
[nes-pointer-cleanup.md](nes-pointer-cleanup.md). Older model routing and worker
assignments below are historical, not instructions for future execution.

Starting revision: `89379457123c719e8e1bf1a6f59474d68ce278ed`.
Plan: [nes-rust-refactor-plan.md](nes-rust-refactor-plan.md).
Execution started 2026-10-26. The worktree initially contained only the new
untracked plan. No hardware flashing is authorized for this run.

## Routing and current work

Lead: inherited session model, architecture and acceptance.
R0a/R0b workers: `gpt-6-luna`, medium reasoning, isolated context.
Implementation default: `gpt-6.1-sol`, high reasoning after baseline acceptance.
Escalation default: lead or `gpt-6-astra`, high reasoning for bounded reviews.
No price or usage totals are inferred.

| Card | State | Evidence / next action |
| --- | --- | --- |
| R0a | Accepted | Lead verified pinned API has battery only; legacy runner and output tests still use heap loader; copied aliases span ~203 modules |
| R0b | In progress | Core, vector, integration, host and M33 baselines preserved; 82-ROM C baseline blocked on Windows CRT wrapper gap, harness fix underway |
| R1a | Accepted | 46 core tests, 19 NES integration tests, CPU vectors, and M33 digest parity pass; hot code -36 bytes, instruction counts effectively unchanged |
| R1b | In progress | PPU register/scroll and sprite/OAM representations now compile; sprite-zero polling and the planned register/state boundary tests pass. Target layout, hot-code and M33 comparisons remain before acceptance. |
| R1c | Designed | [APU register design](nes-apu-register-design.md); read-only inventory complete; implementation waits for single-writer PPU phase |
| R2a/R2b | Pending | CPU/bus borrowing slice then instructions |
| R3a/R3b/R3c | Pending | Mapper ownership, conversions, measured bus experiment |
| R4 | Pending | PPU execution conversion |
| R5 | Pending | APU execution conversion |
| R6 | Pending | Lifecycle and compatibility removal |
| R7 | Pending | Full checks, ELF/memory audit, matched device evidence |

Mechanical typedef cleanup: replaced the copied `__int*_t`, `__uint*_t`,
`int*_t`, `uint*_t`, `size_t`, and `uintptr_t` aliases with Rust primitives
through the 203 NES source modules that declared them. This preserves the
existing integer widths and removes the duplicated C spelling.
Also replaced fixed-width `core::ffi::c_int`/`c_uint`/`c_schar`/`c_ushort`
references with `i32`/`u32`/`i8`/`u16` in 205 source files.
Removed remaining C offset aliases and copied primitive aliases (including
mapper mirror enum aliases) from the modules that declared them.
`cargo check -p supren-nes --lib` passes after these conversions. Target-sized
or opaque C types and the remaining C ABI boundaries still require staged
migration and review.

## Baseline

Current-source baseline commands and artifacts are being collected. Historical
integration notes record ~30 FPS on Punch-Out, 39,926 bytes NES hot code, and
overlay fixes; these are context, not fresh measurements for this run.
Existing failures will be recorded with actual command results before edits.

- `cargo test -p supren-nes --lib`: exit 0, 40 passed, 1 ignored.
  Log: `target/emulators/nes-rust-refactor-baseline/cargo-test-lib.log`.
  Ignored full CPU vectors require the absent pinned source corpus.
- First `cargo xtask nes-m33-bench --case all --hot`: exit 1 during xtask
  linking, before benchmarking. MSVC reports unresolved `nes_initex` and
  `nes_deinitex` from unused legacy lifecycle functions. This is a baseline
  host-linkage defect. A bounded fix removes implicit application hooks and
  makes the reference runner call its setup/teardown explicitly; review and
  verification are in progress.
- M33 harness had hardcoded Unix venv/executable paths. Worker portability
  patch reviewed; Python syntax check passed. Pinned Unicorn 2.1.2 and
  Capstone 5.0.3 installed in workspace venv. Initial pip certificate failure
  resolved using system certificate trust (`--use-feature=truststore`), with
  TLS verification retained.
- No current raw M33 results or ROM/vector corpus were present initially.
  Synthetic and existing library baselines remain available without ROMs.
- Fixture worker subsequently fetched and verified all 256 pinned CPU vector
  files and 82 suite ROMs using the existing fetch scripts (both exit 0).
  Full debug/release CPU vector baseline is now assigned to that worker.
- Lifecycle fix now makes xtask link on Windows. A second M33 invocation
  successfully built the untouched-core target ELF, then failed because the
  host reference executable was absent. Preserved ELF:
  `target/emulators/nes-rust-refactor-baseline/core-before-registers.elf`.
- Added `cargo xtask nes-build-reference` to build the host runner with release
  optimization and host-compatible panic abort. First attempt exposed another
  baseline portability defect: runner imports Unix libc `stdout`/`stderr` and
  printf-family symbols absent on MSVC. Implementation worker is replacing
  runner-only I/O with Rust std before the CPU/register migration.
- Starting games strip test hit the same pre-fix lifecycle link error.
  Post-fix `cargo test -p supren-games --lib nes::tests::`: 11 passed.
  Generated NROM cached/direct comparison: 1 passed. Logs under baseline
  directory; this does not cover the separate scanline session test or
  commercial corpus yet.
- Full CPU vectors: optimized debug and release each pass all 2,420,000 gating
  cases; 140,000 non-gating probes scored per profile. Log:
  `target/emulators/nes-rust-refactor-baseline/cpu-vectors-before.log`.
- Live plugin scanline/direct parity: 1 passed; post-lifecycle core library:
  40 passed, 1 ignored. Detailed statuses/hashes in baseline `report.md`.
- Rust std I/O runner conversion builds through `cargo xtask nes-build-reference`
  (exit 0). Preserved runner SHA-256:
  `f29e59e58d6bcb3b3c9bdc37acf48dae65477b623e419b7b035db8a8a0e9ecdd`.
  `--sizes`: host `nes_t=10328`, working scanline `1024` bytes.
  Preserved target ELF SHA-256:
  `3ced131a0db4c818e147e1178e88b3d70f909fa7baa163a58dd257a1d5cd6849`.
  Its VM symbol size is `0x6fd8` (28,632) bytes for `Nes<BenchHost>`;
  this is not the production host/session footprint.
- Added explicit `--elf` to the M33 harness so preserved target code can be
  measured while source conversion proceeds; existing builds remain default.
  Windows LLVM installation provides `llvm-symbolizer` rather than
  `llvm-addr2line`; hot-source reporting now supports that fallback.
  Current baseline run uses preserved ELF and preserved runner, not live source.
- M33 baseline completed successfully: all repeated instruction counts and
  host/target frame/state digests agree. Preserved report:
  `target/emulators/nes-rust-refactor-baseline/m33-before-registers.json`.
  Instructions/frame: BG 4,117,892.33; sprites 4,368,698.50; APU 4,169,849.
  Corresponding 1.4-CPI/275-MHz estimates: 20.964/22.241/21.228 ms.
  Measured synthetic hot section is 40,066 bytes, already 66 bytes above the
  historical 40,000 cap on this toolchain. This is an unresolved budget gate,
  not a newly approved cap or a production-overlay size measurement.
- System-ROM C baseline hit the pinned build helper's 180-second timeout.
  A proposed edit to the pinned helper was rejected by source-hash verification
  and is being restored. The unpinned suite caller can apply a longer C-build
  timeout while retaining all frozen source/hash checks and identical compiler
  inputs/flags. No ROM runtime/status limits or expected outputs are changed.

## Inventory decisions

The canonical `nes.rs` holds component state, generated unions and bitfields;
raw C ABI calls couple CPU/PPU/APU/mappers. `Nes<H>` already owns a pinned
context and inline selected mapper storage. Shipping features select mappers
0/1/2/3/4/7/9, while default `mapper-all` preserves broader host coverage.
The legacy reference-runner path and output tests must migrate before removing
heap loader APIs. `instance.rs` does not depend on full-machine save-state
APIs; mapper/state legacy callers still need a complete audit before removal.

R1a design: transparent integer-backed CPU status and controller-button types,
lossless raw bit conversion, safe mask/NZ and serial controller methods. Keep
all current B/U behavior, modulo-eight controller reads, expansion keyboard
behavior and raw serializer semantics. Remove obsolete copied aliases rather
than retaining duplicate representations.

Baseline was released after executable/ELF preservation. R1a implementation is
complete; all copied-alias consumers compile together.

R1a implementation review: integer-backed status/buttons replace four generated
union/bitfield types and their copied aliases. NZ updates are centralized;
controller methods preserve strobe, serial ordering, wrapping and expansion
keyboard behavior. Legacy serializers preserve partial-read mutation behavior.
Core tests: 46 passed, 1 ignored. All 2,420,000 CPU gating vectors pass in both
profiles; 140,000-probe summaries exactly match baseline. Candidate log:
`target/emulators/nes-rust-refactor-baseline/cpu-vectors-r1a.log`.

The pinned CPU vector harness necessarily changed two raw register adapter
expressions to use `CpuStatus::from_bits`/`bits`; no assertions, scoring, probe
membership or oracle data changed. Lead reviewed the exact diff, removed a
stale unsafe comment, and refreshed only its source-harness hash after the
full vector gate passed. All source pins verify. Original harness pin:
`1361f9a17828c598cf983393d3bdacbd2a5c7a02d2d9fa13e0bcb8048f4c2fc5`;
new pin `767471bda3e3078a461be0943b580061ae22276e9ada11032a39d1354370ba61`.
Frozen vendor, expected outputs, vector corpus and corrected C helper remain
unchanged. No verifier bypass is used.

R1a optimized host runner built successfully via xtask and is preserved as
`target/emulators/nes-rust-refactor-baseline/nes_reference-r1a.exe`.
M33 target build also passes; preserved target:
`target/emulators/nes-rust-refactor-baseline/core-r1a.elf`.
Hot section shrank from 40,066 to 40,030 bytes (36 bytes); target VM BSS remains
28,632 bytes. Host `nes_t` remains 10,328 bytes with 1,024-byte working line.
Instruction-count comparison completed (exec session 41086 exit 0); preserved
report `target/emulators/nes-rust-refactor-baseline/m33-r1a.json`. All repeat
counts and host/target digests agree. APU instructions unchanged; BG increases
132/frame (0.00321%), sprites 133/frame (0.00304%). This is effectively equal
work with 36 bytes less code, not a speedup. Host/target full-frame/state
digests match the pre-refactor baseline in all three workloads. `games-r1a.log`
later records the 19-pass integration result; R1a is accepted.
No hardware performance claim is made.

System-ROM baseline run now passes source and ROM pins plus the 600-second
compile timeout, but the Windows link fails because vendored `nes_default.c`
intentionally omits its weak C wrappers under `_MSC_VER`. `nes-suites.py` will
add a Windows-only generated CRT shim for the eleven missing `nes_malloc` /
`nes_free` / memory and file wrappers; no vendor sources, ROM data, compile
flags, status gates or per-ROM timeouts change. Worker is implementing it.

R1a acceptance is complete: `cargo test -p supren-games --lib nes::` passes
19 tests with 4 ROM diagnostics ignored. Log:
`target/emulators/nes-rust-refactor-baseline/games-r1a.log`. The whole-workspace
`cargo xtask fmt` exited successfully; only the expected focused suites and
source-level review remain for each conversion.

R2a source audit: mapper callbacks touch CPU `irq_pending`, `prg_banks`, and
`write_burst`; PPU/orchestration touch NMI state; DMA write processing uses CPU
cycle parity. A bus adapter must not hold a whole-context mutable reference
alongside a mutable CPU reference. Start with safe register/ALU methods with
bus reads/writes outside their borrow, then explicitly separate bus-visible
IRQ/banking/DMA state as mapper/bus interfaces migrate. Do not create apparent
safe signatures backed by overlapping references to the same context.

R1b register and OAM integration: replaced the old PPU control/mask/status/scroll,
v/t, sprite-byte and OAM unions with integer-backed types and one owned 256-byte
OAM store. Removed the affected copied aliases from 201 translated modules;
updated mapper mask readers and kept mapper 96 reading the complete `v` word.
OAM DMA remains a bulk byte copy, state serialization uses the byte view, and
rendering decodes copied four-byte sprite records before mapper callbacks. State
loads use integer locals: byte fields commit before checking the legacy reader
result, while v/t words commit only after a successful read. Added exhaustive
register/sprite decode tests and PPU scroll/status/NMI/increment integration
coverage. `cargo check -p supren-nes --lib` passes; `cargo test -p supren-nes --lib`
passes (53 passed, 1 ignored). The sprite-zero poll test exposed stale boolean-style
PPUDATA increment selection: `PpuControl::address_increment()` returns 1 or 32,
but both read and write paths treated any nonzero value as 32. They now add the
returned increment directly with `u16::wrapping_add`. Focused regression and
full library tests pass; full result log: `target/nes-r1b-test.log`. Target size,
alignment and M33 comparison remain before R1b acceptance.

ABI cleanup slice: converted the internal palette-generation and MMC3 PPU-address
cross-module calls from `extern "C"` declarations to direct Rust module calls;
their definitions no longer use the C ABI or exported C symbols. Other internal
callbacks, public compatibility entry points and actual libc declarations remain
for later plan stages; no claim of complete ABI removal is made.

Follow-up ABI/type cleanup: removed the last `core::ffi::c_ulong` conversion in
mapper 6 IRQ clocking. The widened sum is bounded by `u16::MAX + u16::MAX`, so
the existing threshold comparison is exactly representable as `u32` on all
targets. Converted the internal NES loop calls to CPU reset, opcode execution,
and APU frame stepping from foreign declarations to Rust module calls and made
their implementations crate-private. `cargo test -p supren-nes --lib` passes
(54 passed, 1 ignored), and `cargo check -p supren-nes --lib` succeeds after
these edits. The host reference runner no longer names `core::ffi::c_ulong`;
its decimal-prefix parser uses an explicit target-ABI width constant for
`strtoul` compatibility. The runner parser test passes, as does the selected
mapper build `cargo check -p supren-nes --no-default-features --features mapper0
--lib`. Current inventory still shows approximately 3,150 `extern`
occurrences, primarily mapper callbacks,
exported lifecycle/runner APIs, and repeated `nes_memset` declarations. The
remaining `c_long`/`c_ulong` references are concentrated in FILE compatibility
and host argument parsing, requiring deliberate removal/migration of those
legacy paths rather than blind width substitution.

CPU bus ABI slice: CPU dispatch now calls PPU register read/write, APU register
read/write and APU IRQ state through Rust module functions. Mapper 1 WRAM
protection lookup is also a direct Rust call when mapper 1 is enabled. Removed
the foreign declarations and C ABI from these six implementations while
retaining their RAM-function section placement. Full NES library tests pass
(54 passed, 1 ignored); both mapper 1-only and default mapper-all library
checks pass. The mapper callback table and exported integration entry points
remain C ABI and are separate ownership/lifecycle work.

Mapper mirroring call cleanup: all 117 mapper modules now import and call
`nes_ppu_screen_mirrors` directly as a crate-private Rust function. Removed its
foreign declarations from each mapper and removed the exported C symbol while
retaining the function's RAM placement. `cargo test -p supren-nes --lib` passes
(54 passed, 1 ignored), and mapper 4-only plus default mapper-all library
checks pass. Source search finds no remaining foreign declaration for this
helper; copied fixed-width typedef aliases remain at zero. FILE `c_long` and
mapper callback ABI cleanup remain outstanding.

Mapper ROM loader cleanup: converted the six shared PRG/CHR bank-loading
helpers into crate-private Rust functions and replaced their foreign
declarations with module imports in 196 caller modules. Also converted mapper
register allocation to a Rust call in 139 modules; this resolved an MSVC test
link failure where the foreign name had no matching exported symbol. The
54-test library suite now passes (1 ignored), as do mapper-all and mapper-0
library checks. Source search finds no remaining foreign declarations for
these helpers. Two libc `c_ulong` return types remain in FILE wrappers; the
fixed-width typedef alias search remains clear.

Mapper IRQ and APU DMA call cleanup: changed `nes_cpu_irq` into a crate-private
Rust function and replaced its foreign declarations in 68 mapper modules.
Changed the APU's CPU DMA-read helper to a direct Rust call after the Windows
linker exposed its missing foreign symbol. The complete 54-test NES library
suite passes (1 ignored), and the mapper-all library check succeeds. The
remaining mapper `extern "C"` usage is concentrated in callback tables and
mapper init/deinit/state callbacks. FILE wrappers still carry the final
`c_ulong` signatures; target-sized FILE offsets and the legacy save-state
surface remain to migrate.

Mapper allocation/memory wrappers: `nes_malloc`, `nes_free`, and `nes_memset`
are now crate-private Rust functions, and their declarations were replaced by
direct module imports in 146 source modules. The wrappers retain calls to the
actual allocator/libc routines; only the internal NES ABI layer was removed.
The full library suite passes (54 passed, 1 ignored), as do mapper-all and
mapper-4 library checks. `nes_memcpy` remains an overlay-local foreign-call
candidate and needs separate review because its volatile loop is an explicit
cross-image code-placement safeguard.

Memory copy/compare boundaries: converted the internal `nes_memcpy` and
`nes_memcmp` wrappers into crate-private Rust functions and replaced their
foreign declarations in the four remaining callers. `nes_memcpy` retains its
volatile byte loop and `.nes_ramfunc` placement, preserving the overlay
safeguard; `nes_memcmp` still delegates to libc. Full NES library tests pass
(54 passed, 1 ignored), and the mapper-all library check passes. Actual libc
declarations and the FILE compatibility layer remain external ABI work.

FILE compatibility cleanup: consolidated the copied `_IO_FILE` layouts into a
single opaque `FILE` handle and removed the C2Rust bitfield wrappers from ROM
and state modules. Converted `nes_fopen/read/write/seek/tell/close/remove` to
crate-private Rust wrappers with direct Rust call sites. `fread`/`fwrite` now
use their actual `size_t` return type (`usize`); file offsets use a single
platform-specific `FileOffset` type matching libc `long`, with pointer
differences expressed as `isize`. No `core::ffi::c_long`, `c_ulong`, or copied
`_IO_FILE` type remains in the NES source. Library tests pass (53 passed, 1
ignored), the reference runner binary check passes, and mapper 1-only library
check passes. The underlying libc `extern "C"` declarations remain necessary
for these legacy file APIs until the plan's old ROM/state APIs are removed or
fully migrated.

Legacy lifecycle ABI cleanup: converted `nes_state_save/load` and battery SRAM
save/load to crate-private Rust functions; ROM loading calls the SRAM helpers
directly. The public Rust reference-runner ROM load/unload functions no longer
use C ABI or exported C symbols. The ROM loader now calls CPU/PPU/APU
initialization, mapper setup, and PAL timing setup as direct Rust functions.
Full library tests pass (53 passed, 1 ignored), and checks pass for the
reference-runner binary and mapper-0 library. This removes compatibility
exports while preserving the runner's Rust API; raw libc file functions still
sit below the opaque handle and must be replaced when legacy file-based ROM
and state operations are fully migrated.

State helper ABI cleanup: converted every `nes_state.rs` function from C ABI to
Rust ABI and removed its unmangled C exports. The two mapper users (96 and 168)
now import raw state read/write helpers directly. No `extern "C"`, `no_mangle`,
or C long-width references remain in `nes_state.rs`. Full tests pass (53 passed,
1 ignored), and the mapper-all library check succeeds. Mapper state save/load
callbacks stored in the legacy callback table still use C ABI and require the
mapper ownership migration before that table can be removed.

ROM file helper cleanup: converted `nes_rom_stream_error`, `nes_load_file`, and
`nes_unload_file` from unmangled C exports to crate-private Rust functions;
their only in-crate callers continue to use the same behavior. The full library
suite passes (53 passed, 1 ignored), and the reference-runner binary check
passes. The legacy file-backed ROM loader still depends on libc `FILE` calls,
but no longer exposes these intermediate helpers through C ABI.

Mapper callback ABI slice: changed the callback fields in `nes_mapper_t` to
Rust function pointers and converted callback implementations and registration
casts across 195 mapper modules. Then converted mapper ID init entry points
and central dispatch declarations to direct Rust imports, removing mapper
`no_mangle` exports. Full library tests pass (53 passed, 1 ignored), and
mapper-all plus mapper-1-only checks pass after this dispatch conversion;
mapper-4-only also passed after the callback conversion. Function pointer
size/alignment is unchanged; target overlay disassembly and hot-code budgets
still require measurement before accepting this ABI slice.

Expansion-audio helper cleanup: converted the APU expansion init/write/read/
render helpers to crate-private Rust functions, removed their C exports, and
replaced foreign write/read declarations in seven mapper modules with direct
imports. The full library suite passes (53 passed, 1 ignored), and the
mapper-all library check succeeds. Actual libc functions remain C ABI
boundaries; mapper callback and init dispatch C ABI has been removed.

Mapper dispatch and toolchain cleanup: converted all mapper ID init functions
to Rust ABI and replaced the central mapper init foreign declarations with
feature-gated module imports. Removed the `extern_types` feature from
`supren-nes`; no opaque extern type or generated fixed-width C typedef alias
remains in the crate. The full library suite passes (53 passed, 1 ignored),
and default mapper-all plus mapper-1-only library checks pass. Subsequent ABI
cleanup converted the remaining internal entry points; the libc allocation
declarations are still present for legacy heap-backed core paths.

## Outstanding external evidence

Matched device measurements require an available device and active-session
authorization to flash/control it. Host work proceeds independently.


Internal C ABI cleanup: converted the remaining translated CPU, APU, PPU/render, and ROM helper function definitions to Rust ABI, including the public legacy `nes_init`, `nes_deinit`, and `nes_run` entry points; removed empty C ABI blocks. The source-wide `extern "C"` search now finds only the libc FFI block in `nes_default.rs`. NES library tests pass (53 passed, 1 ignored) and `cargo check -p supren-nes --lib` passes. Existing mapper/style warnings remain. This does not finish the plan's ownership, safe CPU borrowing, benchmark, firmware-size, or target-measurement gates.


Legacy ROM file loader removal: removed the unused `nes_load_file`/`nes_unload_file` path, its trainer-file helper, and their file/legacy SRAM dependencies. Repository search found no callers outside that self-contained legacy path. The owned `Host`/`Nes` ROM path remains and the in-memory ROM loader and its region tests are unchanged. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), and `cargo check -p supren-nes --lib` passes. Legacy state/SRAM file APIs still use libc and remain to be migrated or removed deliberately.


Legacy state/file persistence removal: removed the unused file-based `nes_state` module and its mapper save/load callbacks, reader/writer records, and aliases. The public battery persistence API remains on the owned `Nes` instance as bounded RAM chunks. Removed libc `FILE` declarations, wrappers, opaque `FILE` type, and platform file-offset alias; `nes_default.rs` now declares only the remaining allocation and memory libc functions. Reimplemented `memset` and `memcmp` with Rust operations; the existing volatile in-image `memcpy` loop remains. Library tests pass (53 passed, 1 ignored) and library check passes. Existing state-file save/load compatibility has been deliberately retired per plan stage 6.

Firmware validation after retiring the file state subsystem: `cargo xtask build-debug` completed, including ARM firmware linking and UF2 conversion. Reported FLASH use was 5.64 MB/8 MB and RAM use was 428.69 KB/512 KB; the existing stack report still flags four frames above the 8 KB target. Reference runner check also passes. The only `extern "C"` block now contains `malloc`/`free`; fixed-width C typedef alias search returns no matches.


Translated export cleanup: removed remaining `#[no_mangle]` C-style symbol exports from NES Rust functions while preserving their explicit `.nes_ramfunc.*` section attributes. NES library tests pass (53 passed, 1 ignored), the reference runner checks, and `cargo xtask build-debug` completes through firmware link and UF2 conversion with the same 5.64 MB FLASH, 428.69 KB RAM, and four over-target stack frames. Source inspection shows no `#[no_mangle]` attributes and no generated fixed-width C typedef aliases. `malloc`/`free` are the remaining C ABI boundary.


Owned mapper drop cleanup: implemented `Drop` for pinned `Nes<H>` so successful owned instances invoke their mapper deinitializer. Mapper 1, 4, and 9 deinitializers now leave inline mapper/SRAM/protection storage intact when `owned_storage` is set; legacy heap-backed instances retain their existing frees. Library tests pass (53 passed, 1 ignored), library check passes, and `cargo xtask build-debug` completes through UF2 conversion. Target FLASH/RAM remain 5.64 MB/428.69 KB; four existing stack frames exceed the 8 KB target. `malloc`/`free` remain for legacy heap paths.


Mapper storage naming cleanup: renamed `mapper_state_size` to `mapper_register_size` in the core and owned instance now that the file state serializer is gone. This field records inline/allocated mapper register size for storage setup, not serialized state. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), and the library check passes.


Allocator ABI and C marker type removal: replaced the final libc `malloc`/`free` declarations with a Rust host allocator shim using `std::alloc` and an in-band size header; the `target_os = "none"` shim returns null and performs no allocation, while owned firmware `Nes` instances use inline storage. Replaced all `core::ffi::c_void` opaque pointers with Rust `()` pointers and `c_char` fields/casts with `u8`. Search of `supren-nes/src` now finds no `extern "C"`, `#[no_mangle]`, fixed-width C typedef aliases, or `core::ffi::c_*` spellings. NES tests pass (53 passed, 1 ignored), reference-runner check passes, and `cargo xtask build-debug` completes through UF2 conversion with 5.64 MB FLASH and 428.69 KB RAM (four existing frames exceed 8 KB). Legacy host APIs still allocate; replacing those allocations with caller-owned storage remains part of the broader plan.


Legacy entry point target boundary: gated the heap-backed raw `nes_init`/`nes_deinit`, `nes_run`, and pointer-based ROM load/unload functions to host builds. Embedded firmware uses the owned `Nes` API and inline storage; the target allocator shim is therefore not used by those entry points. The reference runner keeps the raw path on host. Host library tests and reference-runner check pass; the current embedded build succeeds. The full ownership migration and remaining stage 2?5 plan gates are still outstanding.


Final boundary validation for this slice: after cfg-gating heap-backed raw entry points to host builds and narrowing their imports, `cargo xtask build-debug` completed through ARM link and UF2 conversion. FLASH/RAM are 5.64 MB/428.69 KB; the stack report still shows four frames over 8 KB. Host library tests pass (53 passed, 1 ignored), and the reference-runner check passes. A final search of `supren-nes/src` found no C ABI blocks/attributes or C fixed-width, `c_void`, or `c_char` types. Rust host heap usage remains in legacy helpers pending full caller-owned storage migration.

APU register representation slice: replaced the APU status and frame-counter unions/bitfields with named `ApuStatus` and `ApuFrameCounter` one-byte transparent wrappers and explicit accessors. Updated APU register reads/writes and the existing status assertion. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored); `cargo check -p supren-nes --lib` completes successfully. The embedded debug build is in progress. C2Rust bitfield support remains necessary for the other APU channel registers, PPU, ROM headers, and mapper registers; compatibility aliases remain while generated sibling modules refer to shared translated type names. Embedded `cargo xtask build-debug` also passes after this representation change; the report remains 5.64 MB FLASH and 428.69 KB RAM, with four frames above the 8 KB goal. This validates the target build but is not a before/after size comparison.
Pulse APU control register slice: replaced the pulse channel 0 control union/bitfield with the one-byte transparent `PulseControl` wrapper and explicit envelope, volume, length-halt, and duty masks. Both pulse channels now access the named control field directly; byte writes retain the same raw register value. Compatibility aliases remain for generated sibling modules that import shared C2Rust type names. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored); the embedded debug build is running. Embedded `cargo xtask build-debug` passes after this slice, reporting 5.64 MB FLASH and 428.69 KB RAM; four existing stack frames remain above 8 KB.
Noise APU control register slice: replaced the noise channel control0, control2, and control3 unions/bitfields with named one-byte transparent wrappers. Explicit masks preserve volume envelope, constant-volume, length halt, noise period, mode, and length-counter load decoding; raw writes store the original byte. The NES library suite passes (53 passed, 1 ignored), the shipping ARM firmware build passes, and `cargo fmt --all -- --check` is clean after formatting. The generated bitfield dependency remains in use by other APU, PPU, ROM-header, and mapper registers.
Triangle and pulse timer/length register slice: replaced the triangle control0 and control3 unions/bitfields and the shared pulse control3 union/bitfield with named one-byte wrappers. Linear-counter reload, timer-high, and length-table indexes now use explicit masks; both pulse channels share `PulseControl3`. NES library tests pass (53 passed, 1 ignored), the shipping ARM target build succeeds, and the workspace formatting check passes.
Triangle, pulse sweep, and DMC APU control slices: replaced the triangle control0/control3, shared pulse control3, pulse sweep control1, and DMC control0/control1 unions and bitfields with named transparent byte wrappers. Accessors preserve each field's original bit range; register writes keep the full raw byte. NES library tests pass (53 passed, 1 ignored), and the shipping ARM target build passes. Remaining bitfields cover the PPU, ROM headers, mapper registers, noise LFSR representation, and expansion audio.
Noise LFSR representation cleanup: replaced the final C2Rust union/bitfield in `nes.rs` with the directly named `noise_t::lfsr: u16` field and migrated APU/benchmark consumers. This leaves zero `#[bitfield]` attributes in `nes.rs`. NES library tests pass (53 passed, 1 ignored), the shipping ARM target build succeeds, and formatting check passes. The shared bitfield dependency remains needed by ROM-header and mapper register modules. The next plan stage is safe CPU execution migration; callback raw-pointer plumbing and mapper ownership work remain active plan items.
APU translated-register cleanup complete: migrated pulse, triangle, noise, DMC, frame/status, and LFSR state in `nes.rs` away from C2Rust bitfields and overlapping register unions. `nes.rs` now has no `#[bitfield]` attributes. NES library tests pass (53 passed, 1 ignored), and the shipping ARM target build passes. C2Rust bitfield support is still used by ROM headers and mapper register definitions. The CPU is still largely translated raw-pointer execution; plan stage 2 needs a safe CPU/bus vertical slice before the remaining instruction groups.
CPU safe vertical slice: opcode 0x05 (ORA zero-page) now decodes the zero-page address through the existing PC helper, then uses a safe `ZeroPageReadBus` plus disjoint accumulator/status and internal-RAM borrows for the bus read and register update. Test builds route the bus read through the existing flat bus so access traces remain visible. The general raw-pointer interpreter and other opcodes are unchanged. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored); pinned `python tools/emulators/nes6502.py test` passes its 2,420,000 gated cases in both optimized debug and release; shipping ARM build and formatting check pass.
CPU zero-page ORA extension: opcode 0x15 (ORA zero-page,X) now uses the safe zero-page bus/register helper alongside opcode 0x05. `nes_zpx` retains the wrapping index calculation and the same operand-fetch ordering. The NES suite passes (53 passed, 1 ignored), pinned 6502 vectors pass 2,420,000 gated cases in optimized debug and release, and the shipping ARM build and formatting check pass.
CPU safe logical-operation extension: opcodes 0x05/0x15 (ORA), 0x25/0x35 (AND), and 0x45/0x55 (EOR) now share a safe zero-page execution helper with separate CPU register and internal-RAM borrows. The indexed modes retain `nes_zpx` wrapping and cycle counts. NES library tests pass (53 passed, 1 ignored), the pinned CPU vector gate passes all 2,420,000 gated cases in optimized debug and release, and ARM build plus formatting check pass.
CPU logical-operation slice expanded to immediate and absolute modes: ORA (0x09/0x0D), AND (0x29/0x2D), and EOR (0x49/0x4D) now complete the bus read before borrowing CPU registers for a safe `nes_logic_value` update. Address-byte fetches, data-read order, and cycle increments remain in the dispatch path. NES tests pass (53 passed, 1 ignored), pinned CPU vector gate passes 2,420,000 gated cases in optimized debug and release, and ARM build plus formatting check pass.
ABI and generated-cast cleanup: removed the `c2rust-bitfields` dependency after replacing ROM-header and MMC1 bitfields with explicit byte wrappers; removed all generated `pub type` aliases, C ABI items, and integer literal cast chains. Simplified boolean widening chains in the NES, CPU, PPU, and MMC1 code. `cargo check -p supren-nes --lib` and `cargo test -p supren-nes --lib` pass (53 passed, 1 ignored); `cargo fmt --all -- --check` and `git diff --check` pass. The remaining integer conversion chains are nonliteral and need review for intentional truncation. Safe CPU execution migration and remaining ownership/renderer/APU plan gates are still in progress.

CPU ADC/SBC migration: routed binary ADC and SBC across all implemented addressing modes through one explicit accumulator/status update helper after the existing bus read. Zero-page variants use the disjoint CPU-RAM read bus; immediate, absolute, indexed, and indirect variants preserve their prior address generation and bus callback order. Removed the separate unsafe ADC/SBC register-update functions and their stale section attributes. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), ARM target `cargo check` passes, and `cargo xtask build-debug` passed before the final all-mode routing expansion. The pinned CPU-vector script could not run because its checkout at `target/emulators/nes6502-source` is inaccessible (`git` reports permission denied); the attempted xtask command was unsupported. Next: resume safe instruction migration and regain vector-gate access.

Additional literal-cast sweep: expanded the source scan to `usize` and converted the remaining unsuffixed numeric `as usize` casts to typed literals. The subsequent NES library check, workspace format check, and `git diff --check` pass; a combined scan now finds no C ABI/type/bitfield artifacts or numeric-literal integer casts in the NES crate.

CPU compare migration: CMP, CPX, and CPY now share a safe narrow helper that computes the wrapped 8-bit difference, carry, and N/Z flags. All addressing modes keep their existing operand/address generation and bus read order; the duplicated compare wrappers and their per-function RAM-section entries are removed. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), ARM target library check passes, and format/diff checks pass. The final source scan finds no C ABI aliases/types, C2Rust bitfield constructs, numeric literal integer casts, or old compare wrappers. The external CPU-vector runner remains inaccessible at its pinned checkout.

CPU increment/decrement migration: memory INC/DEC and register INX/INY/DEX/DEY now use a shared wrapping byte operation and explicit N/Z updates. Memory forms preserve the original read, dummy write, final write, then flags order. Removed the duplicated unsafe INC/DEC/register wrappers and their individual RAM-section entries. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), ARM target library check passes, and workspace formatting plus diff checks pass. The pinned CPU-vector test remains unrun because its external source checkout is inaccessible.

CPU transfer and flag instruction migration: TXA/TYA/TAX/TAY/TSX/TXS and CLC/SEC/CLD/SED/CLI/SEI/CLV now update CPU fields through safe narrow helpers in the dispatcher. TXS continues to leave N/Z unchanged; all other transfers update N/Z as before. Removed their duplicated unsafe wrappers and function-specific RAM-section attributes. NES library tests pass (53 passed, 1 ignored), the selected-mapper ARM target library check passes, and formatting/diff checks completed. The ignored external CPU vector suite remains unavailable because its pinned checkout cannot be accessed.

CPU stack memory cleanup: replaced raw-pointer arithmetic into the internal-RAM stack page with safe fixed-array indexing for pushes, pulls, BRK/JSR, and RTS/RTI. Stack pointer wrapping and test-bus overrides remain in their original order. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), selected-mapper ARM library check passes, and formatting/diff checks pass. Source scan confirms no remaining raw-pointer stack-page patterns and still finds no C ABI/type aliases, generated bitfields, or numeric literal integer casts.

CPU load/store migration: LDA/LDX/LDY and STA/STX/STY addressing variants now route through typed register-selection helpers. Loads perform the same bus read then update the chosen register and N/Z; stores snapshot the chosen register before the existing bus write and leave flags unchanged. Removed six duplicated unsafe wrappers and their dedicated RAM-section attributes. NES library tests pass (53 passed, 1 ignored), selected-mapper ARM library check passes, and formatting/diff/source scans pass.

CPU branch migration: all eight conditional branch opcodes now use one `nes_branch_if` helper and named `CpuStatus` flags, removing C-style status-bit casts and eight duplicated branch wrappers. The existing branch routine still owns operand dummy reads, PC updates, and page-cross cycle handling. NES library tests pass (53 passed, 1 ignored), selected-mapper ARM library check passes, and format/diff checks pass; final source scans find no C ABI/type aliases, bitfield dependency, numeric literal casts, or old branch wrappers.

BIT and LAX CPU read paths: BIT now updates N/V/Z through a narrow helper with explicit named flags; LAX reads its operand once, then updates A, X, and N/Z through a safe helper. Both retain their original bus read and addressing order. Removed the duplicated raw-pointer result logic. NES library tests pass (53 passed, 1 ignored), selected-mapper ARM library check passes, and format/diff/source scans pass.

Official shift/rotate migration: ASL, ROL, LSR, and ROR accumulator and memory forms now share an explicit byte transformation. Memory forms preserve read plus dummy write, carry update, final write, and N/Z update order; accumulator forms update only A and status. Removed eight duplicate raw-pointer wrappers and dedicated RAM-section attributes. NES library tests pass (53 passed, 1 ignored), selected-mapper ARM check passes, and formatting/diff/source scans pass.

Undocumented combined-shift migration: SLO, RLA, and SRE now share the explicit shift and logic helpers after the existing read/dummy-write sequence. RLA captures incoming carry before setting the outgoing carry; all three write shifted memory before updating A and N/Z. Removed the old SLO/RLA/SRE wrappers. Clean NES library tests pass (53 passed, 1 ignored), selected-mapper ARM library check passes, and format/diff/source scans pass.


Cast cleanup: removed 2,070 Clippy-proven same-type raw-pointer casts and retyped 1,633 representable typed numeric-literal casts to their destination types; left all nonliteral/truncating conversions alone. The NES source scan now finds no numeric-literal integer casts, and the Clippy same-type pointer/integer cast audit reports zero. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), Clippy cast audit passes, `cargo fmt --all -- --check` and `git diff --check` pass. This is readability cleanup and should not change runtime speed; larger ownership, PPU/APU, and mapper idiomatic-Rust migrations remain.


PPU address/register arithmetic migration: PPU memory and register reads/writes now use masked u16/u8 operations instead of C-style i32 promotions; scroll latch transitions use booleans; CHR bank ROM detection returns bool and accepts a usize index. Palette aliases, buffered reads, mapper-4 address notifications, and register access order are preserved. The six remaining generated constant-to-bool expressions in the renderer were replaced with true/false. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), mapper4 ARM `cargo check` passes, formatting and diff checks pass. Raw-pointer ownership in PPU memory mapping remains for the later ownership step.


Background tile expansion now writes through fixed-size output and opacity arrays rather than raw pointer arithmetic. The helper accepts explicit palette/mask/data borrows, decodes the eight pixels with u8 bit operations, and applies left-edge clipping during the same writes. The line renderer and MMC2 host test pass the existing 256-pixel array directly. `cargo test -p supren-nes --lib` passes (53 passed, 1 ignored), mapper4 ARM `cargo check` passes, and format/diff checks pass. This begins the renderer slice migration; nametable/CHR pointers and sprite composition remain.


Background renderer safe-write extension: converted the single-pixel background writer to the same explicit palette, mask, opacity-array, and fixed 256-pixel output borrows as the tile expander. Both background raster helpers now avoid raw output/opacity pointer arithmetic and C-style per-bit integer promotions. Existing NES tests pass (53 passed, 1 ignored), mapper4 ARM check passes, and formatting/diff checks pass.


Background pixel writer migration: both background tile and single-pixel writes now take fixed-size output/opacity arrays plus explicit palette/mask borrows; the helper functions are safe Rust and no longer use raw output pointers. Added an exhaustive bitplane/clipping test over every low/high tile-byte pair. `cargo test -p supren-nes --lib` passes (54 passed, 1 ignored); mapper4 ARM check and format/diff checks pass. Runtime performance of the new loop is not yet compared on M33.


Background scanline arithmetic migration: replaced i32 promotion chains in tile/attribute addressing, ExRAM bank selection, bitplane decoding, and fine-scroll loops with u8/u16/usize operations and explicit wrapping. The scanline traversal retains the existing nametable split and MMC2 mapper callback/read order. NES tests pass (54 passed, 1 ignored), mapper4 ARM check, formatting, and diff checks pass.


Background scanline conversion: the renderer now keeps scroll-bit positions, tile traversal, ExRAM bank math, nametable offsets, pattern addresses, and attribute palette extraction in u8/u16/usize types. Signed decrement loops were replaced with bounded unsigned loops, preserving bit order and the two-table fine-scroll split. Removed i32 promotion checks from the adjacent mapper tile-range and extended CHR tile offset helpers. Existing exhaustive tile-bitplane/clipping and MMC2 ordering tests pass (54 passed, 1 ignored); mapper4 ARM check, format/diff checks pass.


Sprite evaluation arithmetic migration: sprite height, OAM Y-range checks, vertical flip row selection, tile addressing, and pattern-row offsets now use u8/u16/usize values directly. Removed the corresponding i32 promotions while preserving the eight-sprite limit, overflow flag, pattern-table selection, CHR row reads, and mapper notification ordering. NES tests pass (54 passed, 1 ignored), mapper4 ARM check and format/diff checks pass.


Sprite composition migration: the renderer now takes explicit sprite-line, palette, opacity, status, and fixed output-array references; it is a safe function with no raw sprite/output pointer arithmetic. Pixel order, left-edge masks, behind-background priority, and sprite-zero-hit rules use native u8/bool operations. Added composition and left-edge collision tests. NES tests pass (56 passed, 1 ignored), mapper4 ARM check, formatting, and diff checks pass.

Scanline orchestration cleanup: visible-line and vblank timing no longer widen u8/u16 values through signed i32 promotion chains; remainder wrapping, line-split subtraction, PPU address masks, and frame-divisor checks now use native-width operations. The no-background path fills the fixed draw/opacity arrays directly. Sprite-line entries now store the shared typed `Sprite` record instead of a duplicate translated record. `cargo test -p supren-nes --lib` passes (56 passed, 1 ignored), mapper4 ARM check, formatting, and diff checks pass. Mapper ownership, broader PPU state ownership, APU migration, and remaining compatibility cleanup are still outstanding.

Palette generation cleanup: replaced both signed countdown/index promotion loops with slice iteration and native `usize` indexing, and made palette widening explicit with `u32::from`. Palette masking, mirroring of universal background entries, and output values are preserved. `cargo test -p supren-nes --lib` passes (56 passed, 1 ignored); format and diff checks pass.

PPU address field widths: `PpuAddress` getters and setters for coarse X/Y, nametable, and fine Y now use `u8`, matching their 5/2/3-bit values. Updated scroll/register writes and rendering callers to operate directly on those values, removing four narrowing casts from the background renderer and several scanline casts. Exhaustive all-address-word getter tests and setter truncation/preservation tests pass as part of `cargo test -p supren-nes --lib` (56 passed, 1 ignored); mapper4 ARM check, format, and diff checks pass.

CHR and renderer index conversions: replaced casts from byte-sized mapper slots, pattern IDs, row offsets, and nametable selectors with `usize::from`/`u32::from` in host CHR reads, background rendering, and sprite pattern lookup. The existing NES library suite passes (56 passed, 1 ignored), mapper4 ARM check passes, and formatting/diff checks pass.

VRC6 state naming: replaced the last two anonymous `C2RustUnnamed` APU channel record names in `nes.rs` with `Vrc6SawChannel` and `Vrc6PulseChannel`, retaining their fields and layout. NES tests pass (56 passed, 1 ignored), mapper4 ARM check and formatting/diff checks pass. Other translated unions/records remain and are still part of the migration.

Timing constant cleanup: PAL and NTSC samples-per-frame values are now stored directly as their `u16` values (882 and 735), avoiding the translated `i32 -> u32 -> u16` conversion chain. Controller expansion keyboard state now uses `u8::from(bool)`. The NES tests pass (56 passed, 1 ignored), mapper4 ARM check and format/diff checks pass.

Mapper bank arithmetic cleanup: PRG 8 KiB wrapping and 16/32 KiB bank expansion now use native `u16` wrapping/multiplication and comparisons. CHR 1/4/8 KiB bank selection now uses native `u16` modulo and explicit `From` conversions for size/index arithmetic, removing signed `i32` promotion chains. NES tests pass (56 passed, 1 ignored), mapper4 ARM check and format/diff checks pass.

Mapper dispatch and NROM cleanup: mapper selection now matches the stored `u16` mapper number directly. Mapper 0 SRAM checks use the native byte value, PRG mirroring uses `wrapping_sub` rather than an i32-to-u16 chain, and pointer conversions use `cast`. Host-only allocation imports are cfg-gated. NES tests pass (56 passed, 1 ignored); mapper0 ARM check, formatting, and diff checks pass.

MMC1 conversion cleanup: removed signed i32 promotion chains from PRG bank wrap, control-register dispatch, address decoding, write filtering, and serial shift-register updates. These now use native u8/u16 comparisons, masks, wrapping, and boolean completion state. The mapper1 ARM build passes; the full NES library tests pass (56 passed, 1 ignored), and formatting/diff checks pass.

UxROM/CNROM and MMC3 arithmetic cleanup: mappers 2 and 3 now use wrapping subtraction for the last PRG bank and native u8/u16 masks and modulo for bank writes. Mapper 4 now uses boolean mode flags, native u16 bank modulo/wrapping, direct register/address matches, native IRQ/status comparisons, and explicit byte conversions. NES tests pass (56 passed, 1 ignored); mapper4 ARM check, formatting, and diff checks pass.

MMC5 PRG and fill-table conversion cleanup: PRG modes now use native u8 masks and u16 bank-count modulo instead of signed promotion/cast chains. Fill nametable tile and attribute regions are initialized with slice fills, and nametable mapping uses native `usize` iteration and direct byte-field decoding. The NES library tests pass (56 passed, 1 ignored); formatting and diff checks pass. MMC5 remains host-only and still has substantial register and CHR arithmetic to migrate.

MMC5 CHR banking cleanup: sprite and background CHR modes now use byte wrapping for hardware bank-base multiplication, u16 modulo for the bank count, and bounded u8 loops for slots. Removed signed i32 arithmetic and cast chains from both CHR mapping paths. NES tests pass (56 passed, 1 ignored), formatting and diff checks pass. MMC5 register dispatch and scanline/IRQ logic still contain translated conversions.

MMC5 register/APU cleanup: init bank counts now use native-width multiplication with an explicit u8 bound; APU register dispatch uses direct u16 matches and ranges, native masks/index conversions, and byte extraction from the multiply result. Scanline flags and rendering mode checks use native u8/bool values. `cargo test -p supren-nes --lib` passes (56 passed, 1 ignored), formatting, and diff checks pass. A few casts remain for function/API boundaries and other mapper/APU files still need migration.

Simple mapper conversion follow-up: mappers 7, 70, and 71 now use direct u8 masks/boolean conversions, native address/range checks, and native u16 bank arithmetic. Removed their translated integer-promotion chains. The NES library suite passes (56 passed, 1 ignored) and mapper7's thumbv8m library check passes. A broader target check that also built the host-only `nes_reference` binary failed due to its no_std/std environment errors, so it is not evidence against these mapper edits. Diff check passes.

Mapper 6 and MMC2 conversion: mapper 6 now uses native register matching, bank arithmetic, bit masks, pointer offsets, IRQ counter wrapping, and overflow detection. Mapper 10 (MMC2) now uses direct u16 address decoding/ranges, native masks, bank arithmetic, and latch comparisons. NES tests pass (56 passed, 1 ignored), the mapper-all thumbv8m library check passes, and diff check passes. Mapper 10 remains host-only under the current feature arrangement.

MMC2/MMC3 mapper 9 cleanup: mapper 9 PRG bank counts and fixed banks now use native u16 wrapping/modulo, while register decoding, CHR latches, mirroring, and PPU address matching use u8/u16 operations. Removed the signed i32 promotion chains from this host mapper. NES library tests pass (56 passed, 1 ignored), mapper-all ARM library check and diff check pass. Mapper 9 is host-only in the current feature matrix.

Small mapper arithmetic cleanup: mappers 8 and 11 now use native byte masks and u16 bank counts/modulo. Mapper 12 now uses native mode bits, bank modulo, mirroring booleans, and IRQ state checks; mapper 13's CHR RAM mapping now uses bounded usize iteration and native bank masking. NES library tests pass (56 passed, 1 ignored), mapper-all ARM library check and diff check pass. A handful of allocation-boundary casts remain in mapper 13; further mapper migrations are still needed.

Mapper 15/16 arithmetic cleanup: mapper 15 register decoding, PRG bank composition, and mirroring use native u8/u16 operations. Mapper 16's EEPROM bit shifting/state, address decode, register masks, and IRQ countdown now use native integer widths. Mapper 13's CHR RAM sizing constants are usize. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes. Allocation/API boundary casts and large remaining mapper/APU conversions are outstanding.

Mapper 17/18 conversion: both mappers now use native-width PRG/CHR bank counts and modulo, direct address/mode decoding, nibble masks, and IRQ counter operations. Mapper 17 register writes/readback also avoid signed promotions. The NES suite passes (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes. Remaining translated casts across other mappers and APU code are substantial.

VRC4/mapper 21 conversion: address decoding, PRG bank mapping, CHR nibble writes, IRQ latch setup, and cycle accumulation now use direct native-width operations. This removes signed and unsigned C integer promotion chains from the mapper 21 path. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check and diff check pass. The following mapper 22/23 paths and other translated code remain.

VRC2 mapper 22/23 conversion: native u16 register masks and bank modulo replace C integer promotions; mapper 23 also uses native IRQ accumulation and VRC2/VRC4 address selection. CHR nibble decoding now uses byte masks and native indexes. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes. Broad mapper and APU cleanup remains.

VRC6/VRC4 mapper 24/25 conversion: native u8/u16 masks, bank arithmetic, address decoding, CHR register mapping, and IRQ cycle accumulation replaced the translated integer-promotion chains. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes. The remaining translated mapper/APU implementation is still extensive.

Mapper 26 and 28 conversion: mapper 26's VRC6B address-line swap, PRG/CHR mapping, and IRQ arithmetic now use native-width operations. Mapper 28 PRG mode, outer/inner bank composition, CHR bank selection, and mirroring now use byte masks and native modulo. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes.

Mapper 30/31 cleanup: mapper 30 CHR RAM sizing and bank mapping use usize, byte masks, and native PRG bank modulo. Mapper 31 page selection and APU address filtering use u32/u16 widths directly, bounded loops, and pointer `add` for its fixed bank buffer. NES tests pass (56 passed, 1 ignored), mapper-all ARM library check passes, and diff check passes. Mapper 30 retains an allocator-interface cast; broad remaining mapper/APU work remains.

Mapper 32–38 arithmetic cleanup: mappers 32–34 and 36–38 now use native-width bank modulo/masks, address matching, mirroring, and mapper register checks instead of C2Rust integer-promotion chains. Formatting and diff checks pass; `cargo test -p supren-nes --lib` passes (56 passed, 1 ignored), and the ARM library check passes. Mapper 35 is absent from this source set. Existing warnings remain in unrelated translated APU/mapper files, with two target-only unused imports.

Mapper 40–48 follow-up: mappers 40–42, 46, and 48 now use native byte/word bank math, shifts, masks, and wrapping IRQ accumulation in place of the audited signed-promotion casts. Formatting, host library tests (56 passed, 1 ignored), ARM library check, and diff check pass. Mapper 43/45/47 still contain substantial translated promotion chains, as do later mappers and the CPU/PPU/APU core.

Mapper 44/45 conversion: removed signed C promotion chains from bank selection, modulo, mirroring, IRQ visibility/state, and mapper 45 APU address masking. The NES library tests pass (56 passed, 1 ignored), ARM library check passes, and diff check passes. Many later mapper files and translated core paths remain.

Mapper 47/49 and 57–62 cleanup: converted bank-mode shifts, IRQ/render visibility checks, mirroring, and bank calculations to native u8/u16 operations across these mapper modules. Formatting and the host NES library check pass; a fresh test and target-check run is still needed for this group. Additional translated arithmetic remains across other mapper modules and the emulator core.

Follow-up verification and small mappers: host tests (56 passed, 1 ignored), ARM library check, and diff check pass for the prior mapper group. Also converted small mappers 101, 107, 111, and 113 to native checks/shifts/masks. `cargo fmt --all`, host library tests (56 passed, 1 ignored), ARM library check, and diff check pass. A source search finds no `extern "C"`, `__int*`, or `C2RustUnnamed` declarations under `supren-nes/src`; the larger plan remains incomplete, including 1,277 `as i32` mapper occurrences at the preceding inventory and substantial raw-pointer translated core code.

Mapper 64/66–69 cleanup: migrated bank modulo and mapping, mapper register shifts/masks, IRQ countdown/wrapping, and mapper 68 nametable pointer offsets to native-width Rust operations. Formatting, host NES tests (56 passed, 1 ignored), ARM library check, and diff check pass. Mapper 69 is a substantial conversion and remains partially translated; broader mapper/core work remains.

Mapper 69 continued: its bank mapping, register decoding, IRQ counter, and looping index now use native-width expressions; together with the prior mapper 64/66–68 work, the target and host checks pass. Remaining casts in mapper 69 are now primarily ABI/allocation constants and pointer-offset adaptation. NES suite remains 56 passed, 1 ignored; ARM library check and diff check pass.

Mappers 72–79: converted mapper 72 bank masks, mapper 73 IRQ latch/countdown, mapper 74 MMC3 bank/IRQ arithmetic, mapper 75 register composition, mapper 76 mode checks, mapper 77 bank/pointer access, mapper 78 write masks, and mapper 79 bank selection to native Rust operations. Formatting and host library check pass; final tests and ARM check are pending for this batch.

Mappers 72–79 validation complete: NES library suite passes (56 passed, 1 ignored), ARM library check passes, `git diff --check` is clean, and a focused search finds no `as i32` conversions in these eight mapper files. These conversions remain elsewhere in the mapper set and core.

MMC3-derived mappers 114/115/116/118: removed signed integer promotion chains from PRG/CHR modulo and mode selection, mirroring and IRQ checks; mapper 116 also uses named array indexes instead of a casted raw pointer for register bank reads. Host tests (56 passed, 1 ignored), ARM library check, and diff check pass; focused search finds no `as i32` in these four files. Broad mapper/core conversions remain.



Mappers 105, 117, 119, and 121 arithmetic cleanup: removed C-style signed promotion from MMC1-derived PRG selection and serial shifting, MMC3-derived bank mapping and IRQ checks, and pointer offset and visibility logic. Mappers 117/119/121 now use native booleans for rendering/mirroring conditions; mapper 119 CHR RAM uses pointer dd. cargo fmt --all, NES library tests (56 passed, 1 ignored), ARM library check, and diff check pass. Other mapper conversions and broader emulator ownership/core cleanup remain.

Mappers 132, 133, 137, and 139: replaced signed promotion in bank selection, register inversion, mirroring, and CHR bank sequence calculations with byte/word operations. This advances the remaining mapper arithmetic audit beyond the prior batch. Host NES library tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 176 continued: converted PRG/CHR bank masks, base-bit composition, bank wrapping, mirroring selection, IRQ checks and countdown to native integer widths; CHR RAM bank pointer now uses dd. Only the allocator size cast remains as s i32 in this mapper. NES library tests pass (56 passed, 1 ignored), ARM library check passes, and diff check is clean.

Mapper 90 arithmetic cleanup: converted PRG/CHR bank composition, multiplier reads, register decoding and IRQ prescaler/counter state to native u8/u16 operations; removed all s i32 casts from this mapper. NES library tests pass (56 passed, 1 ignored), ARM library check passes, and diff check is clean.

Mapper 249 arithmetic cleanup: converted PRG and CHR permutation, MMC3 bank selection/modulo, mirroring and IRQ checks to native u16/u8 operations. The mapper no longer has s i32 casts. NES library tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 52 arithmetic cleanup: removed signed promotion chains from bank-mode selection, outer-bank offsets and bounds, PRG/CHR bank composition, mirroring, and IRQ visibility/counter checks. Mapper 52 now has no s i32 casts. NES library tests (56 passed, 1 ignored), ARM library check, formatting, and diff check pass.

Mapper 189 arithmetic cleanup: native-width bank modulo, mode checks, mirroring, expansion-register bit folding, and IRQ visibility/countdown replace C signed promotion chains. Mapper 189 now has no s i32 conversions. NES library tests (56 passed, 1 ignored), ARM library check, formatting and diff check pass.

Mapper 196 cleanup: native u8/u16 bank modulo, selector decoding, mirroring and IRQ/render checks replace C promotion chains. Mapper 196 now contains no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 250 cleanup: converted PRG/CHR bank arithmetic, mapper-specific address decode, mirroring, and IRQ checks to native u8/u16 operations. Mapper 250 no longer contains s i32 casts. NES library tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 205 arithmetic cleanup: replaced signed promotion in outer-bank selection/bounds, PRG/CHR mapping, mirroring and IRQ visibility/countdown with native byte/word operations. Mapper 205 now has no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 194 arithmetic cleanup: native u8/u16 bank selection and modulo, four-screen mirroring, and IRQ/render checks replace signed promotions. Mapper 194 now has no s i32 casts. NES tests (56 passed, 1 ignored), ARM library check, formatting, and diff check pass.

Mapper 197 arithmetic cleanup: native bank-mode selection, bank modulo, mirroring, and IRQ/render checks replace signed integer promotions. Mapper 197 now has no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 215 arithmetic cleanup: converted PRG/CHR outer-bank arithmetic, mapper mode/mirroring checks, and IRQ/render visibility to native-width operations. Mapper 215 now has no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 158 arithmetic cleanup: replaced signed promotion in PRG/CHR bank modulo, MMC3 mode checks, mirroring, and IRQ counters with native u8 operations. Mapper 158 no longer contains s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 251 arithmetic cleanup: converted PRG/CHR bank composition, MMC3 mode selection, mirroring, and IRQ/render checks to native-width operations. Mapper 251 now has no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 191 arithmetic cleanup: converted PRG/CHR bank modulo and mode selection plus mirroring/IRQ checks to native byte/word operations. The renderer's split CHR-ROM/CHR-RAM bank choice remains intact. Mapper 191 has no s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 65 arithmetic cleanup: PRG bank counts, address matching, CHR writes, and reload register bit composition now use native u16/u8 operations; removed translated integer promotions while retaining the signed IRQ countdown field and threshold. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 19 arithmetic cleanup: converted PRG/CHR modulo, address/register decoding, CHR RAM enable selection, IRQ register composition, and IRQ threshold/counting to native u8/u16 arithmetic. Mapper 19 no longer contains s i32 casts. NES tests pass (56 passed, 1 ignored), ARM library check passes, formatting and diff check pass.

Mapper 198 CHR-ROM bank selection now uses u16 modulo with the existing zero-count early return preserving defined behavior. Formatting, NES library tests (56 passed, 1 ignored), ARM library check, and diff check pass. Its remaining i32 conversions are mostly boolean/mask promotions plus the allocator boundary; broader mapper and core migration remains.


Mapper arithmetic follow-up: mapper 159 now uses native bank modulo, byte shifts, direct boolean checks, and u16 IRQ/latch arithmetic, removing all its s i32 casts. Mappers 165 and 187 now use native bank modulo, shift and slot arithmetic, and register bit selection. Host NES tests (56 passed, 1 ignored), ARM library check, formatting, and diff check pass. Boolean/mirroring and IRQ promotion cleanup remains in 165/187; many other mapper and core conversions remain.


Mapper 83 PRG/CHR bank mapping, controller XOR, IRQ latch composition, and countdown now use native u16/u8 arithmetic; mappers 165 and 187 no longer contain s i32 conversions after their mirroring and IRQ checks were converted to booleans. Formatting, NES library tests (56 passed, 1 ignored), ARM library check, and diff check pass. Additional mapper and translated core conversions remain.


Mappers 192 and 195 now use native-width PRG/CHR modulo and bit selection, with boolean mirroring and IRQ/render checks. Both modules contain no s i32 conversions. Formatting, NES library tests (56 passed, 1 ignored), ARM library check, and diff check pass. Remaining mapper and core translation work is substantial.


Mappers 228 and 254 no longer contain s i32 casts. Mapper 228 uses native address bitfields and bank arithmetic; mapper 254 uses u16 PRG modulo, usize CHR indexing, and boolean mirroring/IRQ checks. Formatting, host NES tests (56 passed, 1 ignored), ARM library check, and diff check pass. The mapper directory has 454 remaining s i32 occurrences, with anonymous C-translated register names also still present in core and mapper state.


## I1-Luna-01: mapper callback registration cleanup (2026-10-28)

L1-L4 source review: mapper0, mapper2, mapper3, and mapper7 only simplify two
callback assignments per module and rename/remove `mut` on unused callback
parameters. Empty mapper0 write callback, mapper3 zero-CHR guard/modulo, mapper2
and mapper7 bank masks/loaders, mapper7 mirroring selection/order, callback
signatures, and unsafe qualifiers remain unchanged. L1-L4 selected-feature
checks passed before and after their edits. Review diffs and current copies are
in `target/emulators/nes-idiomatic-i1-luna/L5/`. The requested per-task
pre-edit snapshots were not saved at edit time; comparison copies were
reconstructed by reverse-applying only the task edits to current files, based
on the complete pre-edit file outputs recorded in the conversation. Their
provenance and this limitation are recorded in `snapshot-provenance.txt`.

Combined validation: `cargo check -p supren-nes --all-features --all-targets`
passed; `cargo check -p supren-nes --no-default-features --features
mapper0,mapper2,mapper3,mapper7 --lib` passed. `cargo test -p supren-nes --lib`
failed: 64 passed, 5 failed, 1 ignored. Failures: `instance::tests::trainer_and_ram_capacity_are_checked_before_running` (assertion `size_of::<Nes>() < 30 * 1024` failed; actual size was not printed), `instance::tests::selected_mappers_initialize_run_and_drop` (observed 0, expected 1), `instance::mapper_tests::mmc3_prg_chr_modes_mirroring_and_a12_irq_tables` (3 vs 0), `registers::tests::register_storage_has_integer_size_and_alignment` (2124 vs 2128), and `nes_ppu::host_chr_tests::ppudata_buffers_chr_reads_blocks_rom_writes_and_keeps_nametable_io` (0 vs 154). Exact output and exit statuses are in `checks.log`. No matching pre-edit library-test result exists in L1-L4 records, so these failures are unclassified; they are not asserted to be pre-existing or caused by this mechanical batch. Scoped `git diff --check` passed. No performance claim made.

Batch status: not accepted; library-test gate remains outstanding pending baseline diagnosis. I0-I8 overall acceptance remains pending.


## I1-Luna-01 follow-up: library regression gate repaired (2026-10-28)

Reproduced all five failures before editing; actual pre-edit copies, baseline,
incremental review diffs, and final logs are in
`target/emulators/nes-test-repair/`. Changes affect tests only:

- Host lifetime: VM storage borrows `HostContext`; assert host stays alive after
  VM storage drop and drops exactly once when caller drops context.
- MMC3 IRQ/filter: read live embedded mapper registers after each edge/clock;
  previous test copied the register block once and read its stale snapshot.
- PPU host CHR: install delegated mappings with the real CHR bank loader;
  previously the fixture set host/offset but left mapping tagged as storage.
- CPU layout: assert fixed-width bank enum size/alignment and bank offset;
  CPU is 2124 bytes at alignment 4, with no pointer-width-dependent bank array.
- Trainer/RAM capacity: retain trainer and insufficient-RAM assertions and check
  the caller context is borrowed. Remove obsolete host-wide 30 KiB assertion:
  mapper-all embeds mapper memory, unlike selected firmware state. Firmware
  scratch capacity remains enforced by existing `NesScratch < SESSION_BYTES`
  compile-time assertion in games/session_scratch.rs; host size is not a valid
  substitute for that target memory budget.

`cargo test -p supren-nes --lib`: 69 passed, 0 failed, 1 ignored, exit 0.
Selected mapper0/1/2/3/4/7/9 library tests: 69 passed, 0 failed, 1 ignored, exit 0.
`cargo check -p supren-nes --all-features --all-targets` and
`cargo check -p supren-games --all-targets`: exit 0. This clears the library-test
failure recorded by L5. No emulator runtime implementation changed; hardware
performance and I0-I8 acceptance remain pending. The ignored full CPU-vector
harness was not run for these fixture/layout repairs.

Larger next batches are defined in [nes-idiomatic-goals.md](nes-idiomatic-goals.md).


## N1: translated mapper boilerplate cleanup (2026-10-28)

Completed mapper-wide mechanical cleanup in `nes_mapper.rs` and 191 mapper
modules. Replaced 603 redundant callback function/`Option` cast pairs with
direct `Some(callback)` assignments; applied compiler-suggested unused/mut
binding fixes, removed explicit `-> ()`, simplified two redundant dereferences,
and converted needless tail `return` statements in four files. Did not alter
callback signatures, mapper tables/order, loader results, mapper algorithms,
or dispatch design. No lint allowances narrowed because crate-wide allowances
still cover untouched NES code. Remaining unsafe function-pointer declarations
are required by existing callback signatures; remaining casts are not redundant
function/`Option` pairs. Full inventory and replay audit are in
`target/emulators/nes-idiomatic/N1/`.

Baseline and final `cargo test -p supren-nes --lib`: 69 passed, 0 failed,
1 ignored. Selected mapper-feature tests: same result. NES all-features/all-targets
check, games all-targets check, rustfmt, and `git diff --check` pass. Forced
`unused_mut`/`unused_variables` compiler lint has no findings in mapper scope;
findings remain in untouched NES files. Clippy baseline is blocked by three
pre-existing `clippy::bad_bit_mask` errors; no Clippy-clean claim. Final mapper
files match deterministic replay of the allowed mechanical edits, and retain LF
line endings. This cleanup is source-level only; no timing or performance
measurement was made. N1 is complete. Next: N2 named PPU mapping state.


## N2: named PPU bank map (2026-10-28)

Replaced `C2RustUnnamed_27`/`C2RustUnnamed_28` and nested PPU access with one
`PpuBankMap` carrying purpose-named `pattern` and `nametable` arrays. Updated
core PPU reads/writes/rendering, every mapper consumer, mapper tests, and the
reference runner. Kept `PpuPatternBank`/`PpuNameBank` variants, payloads, reprs,
array lengths, offsets, operation order, and dispatch unchanged. No duplicate
state or compatibility alias remains. Search found no old PPU wrapper/type or
`pattern_table`/`name_table` identifiers in NES Rust sources; unrelated
`nes_rom` header field `c2rust_unnamed_7` is not PPU mapping state.

Measured old and new layout: `PpuBankMap` 40 bytes, align 4; `nes_ppu` 6,372
bytes, align 4; map offset 6,332. Added a layout regression test for these
values. Old-state probe and all snapshots/logs are in
`target/emulators/nes-idiomatic/N2/`.

Before and after RP2350 release ELFs are both 6,321,204 bytes and have identical
SHA-256 `CCD97F91E1706A459539C36145BF2CD99450DD33D5C6C6DAD0DC0087D59BE9B0`.
`cargo xtask build-release` passes; flash/RAM reports remain 6.02 MiB / 440.19
KiB. Exact target binary identity proves no generated instruction, layout, or
runtime change. M33 workload simulation was attempted but its existing harness
fails to compile against current `Nes::init_in_place` API (`tools/emulators/m33-bench/src/main.rs:149`); no separate timing run. This is recorded in
`bench-before.log`.

Baseline tests: 69 passed, 0 failed, 1 ignored. Final NES library and selected
mapper tests: each 70 passed, 0 failed, 1 ignored. NES all-features/all-targets
and games all-targets checks, focused rustfmt, and `git diff --check` pass.
Logs and exact commands are in `validation-final.log`, `baseline.log`, and
`build-after-xtask.log`. No algorithm or output change; existing mapper/PPU
regressions remain covered. N2 complete. Next: N3 safe PRG/CHR bank helpers.


## N3: safe PRG/CHR bank helpers (2026-10-28)

Removed unjustified unsafe APIs from `nes_prgrom_8k_wrap`, the six PRG/CHR
bank loaders, `nes_prg_bank_slice`, and `nes_prg_bank_byte`. The accessors use
only checked ROM slices, array lookup, and checked Mapper 31 ranges. Migrated
CPU reads/DMA and mapper 13/93/96/235 callers, removing their redundant unsafe
call blocks. Mapper 77/78 already called accessors directly. Kept loader return
codes, wrapping, zero-bank behavior, and invalid destination behavior. CHR
4 KiB loader retains one documented internal `get_unchecked_mut` block: its
existing `des < 2` error guard and `i < 4` loop prove both eight-slot indices;
retaining it avoids new checks in this hot mapping loop. No unsafe declarations
remain on the nine helper APIs. `nes_load_mapper` and its lifecycle remain out
of scope.

Added focused coverage for PRG/CHR last-bank and zero-bank mapping, 4 KiB CHR
invalid destination preserving state, ROM/Mapper 31 PRG slice boundaries,
unmapped/invalid banks, and byte offsets at and beyond the last byte. Existing
mapper mapping, CPU, and DMA tests also pass.

Baseline full/selected NES suites: each 70 passed, 0 failed, 1 ignored. Final
full and selected suites: each 72 passed, 0 failed, 1 ignored. NES
all-features/all-targets, games all-targets, focused formatting, and diff checks
pass. `cargo xtask build-release` passes; before/after RP2350 ELFs are each
6,321,204 bytes with identical SHA-256
`ccd97f91e1706a459539c36145bf2cd99450dd33d5c6c6dad0dc0087d59be9b0`. Flash/RAM
reports remain 6.02 MiB / 440.19 KiB. Exact firmware image identity confirms
no target instruction or memory-cost change; no separate frame timing was run.
The M33 simulation harness remains incompatible with current initialization
API, as documented in N2 evidence. N3 artifacts, real pre-edit snapshots,
source diff inventory, and command logs are under
`target/emulators/nes-idiomatic/N3/`. N3 complete. Next: N4 explicit
initialization and storage lifecycle.

## NES goal split (2026-10-28)

Expanded the implementation roadmap in `nes-idiomatic-goals.md`: N4 now has
construction, storage ownership, and mapper lifecycle subgoals; N5 has one
measured interface slice followed by ordinary instructions, interrupt/DMA, and
API retirement; N6 has channel state, stepping/mixing, expansion chips, and
orchestration. Each subgoal includes a copyable `/goal` prompt and inherits the
shared baselining, behavior, memory, and target-cost rules.

## N4: explicit initialization, storage lifecycle, mapper teardown (2026-10-28)

Completed N4a-N4c. `nes_init_in_place` initializes one context in final storage
and writes intentional values for bank enums, callbacks, host ROM owner, and
mapper battery enum. `LineJob` and callback containers have explicit empty
constructors. Host `nes_init` uses `Box::new_uninit`; no stack-sized machine
temporary. Remaining byte initialization stays behind one documented unsafe
core boundary; remaining core and mapper fields are integer arrays or
integer-backed wrappers. Mapper 5 and 176 registers reset in place.

`NesStorage` rejects accidental repeated initialize, exposes explicit
reinitialize/deinitialize, and drops initialized state once. `Nes::init_in_place`
documents its fresh-slot contract and uses a drop guard so setup errors or
unwind tear down installed mapper and leave slot retryable. `Nes` borrows a
caller-owned `HostContext`; tests check host remains alive through VM teardown.
Audit found no self-reference or address-sensitive state, so `Pin` was removed
from NES APIs and callers. Mapper reload takes and invokes old deinit before
reset; final `Nes::drop` takes it once. Tests cover callbacks/banks, repeat init,
reinitialize reset state, failure/retry, teardown count, host drop order,
selected mapper run/drop, and two independent instances.

Updated M33 bench harness to own `HostContext` in static storage and use current
in-place API. Preflight smoke passes all workloads with stable repeat results.
`target/emulators/nes-idiomatic/N4/m33-bench-preflight.json` records ELF hash
`60bb1a9f...6b98c5`, 35,378-byte RAM function section, frame digests
`6acbfa65`, and estimated 23.528/25.366/23.778 ms per frame. Harness labels
this PREFLIGHT ONLY; full RAM placement acceptance remains pending.

Validation: full NES library passes 75, 0 failed, 1 ignored; selected mapper
suite passes 13, 0 failed, 63 filtered. NES all-features/all-targets check,
games all-targets check, formatting, `git diff --check`, and
`cargo xtask build-release` pass. Existing `unused_parens` warning at
`nes_mapper163.rs:127` remains. Target ELF grew 32 bytes (6,321,204 to
6,321,236); UF2 stayed 12,631,552 bytes. Flash/RAM stayed 6.02 MiB / 440.19
KiB. Baseline and final max stack frame both 10,496 bytes, 2,304 bytes over the
8,192-byte goal. Final ELF SHA-256 is
`F859CC1C3AFE9B915E94F5359E6CAB88D8B3D194FAA5ADF2E21A7CD1540EEAB4`.
Build logs, both ELFs/UF2s, source copies, and M33 report are under
`target/emulators/nes-idiomatic/N4/`.

N4 complete. Next: N5a CPU/bus interface proof; capture baseline before
editing. Keep M33 full-placement gate and inherited stack overrun visible.

## N5 progress: CPU/bus split and value helpers (2026-10-28)

Started N5a-N5b. Added a `CpuBus` slice over CPU internal RAM and migrated
zero-page ORA, ASL, LDA, and STA through split CPU-register/RAM borrows. NMI
stack pushes use the same split state and preserve high-byte, low-byte, status
write order and stack wrapping. Mapper IRQ notification now writes the CPU IRQ
pending field directly. Added exact bus-order tests for zero-page ASL and NMI
stack state. This remains a narrow internal-RAM bus; mapped PPU/APU/mapper/ROM
access still uses whole-machine helpers. Do not treat CPU migration as complete.

N5b work separates operand reads from CPU value updates for arithmetic,
comparison, loads/stores, BIT/LAX, and several immediate undocumented
operations. Removed obsolete whole-machine wrappers where opcode dispatch now
performs the bus access first. Opcode dispatch and cycle additions remain in
place. General addressing, RMW, DMA source reads, interrupts beyond NMI stack
state, and broad CPU read/write APIs remain for later N5 work.

N5c safety/interface slice: CPU read/write and read-word bus helpers, PRG
prefetch miss, DMA page copy, address calculation, RMW, stack/control-flow,
undocumented-store, reset, NMI, and opcode dispatch helpers are safe functions.
No `unsafe fn` remains in `nes_cpu.rs` or `cpu_vectors.rs`. Explicit unsafe
blocks now sit at PPU methods and installed mapper callbacks; each states its
precondition. DMA helper's checked source/destination slices need no unsafe
wrapper. NMI stack state and zero-page ASL retain disjoint CPU-field/RAM borrows.
This does not yet migrate execution to a disjoint mapped bus: bus functions
still take `&mut nes`, and mapper callback APIs still receive `&mut nes`.

Addressing follow-up routes zero-page indirect pointer bytes in IZX, IZY, and
IZY2 through `CpuRamBus`. Low/high reads remain ordered; high-byte address
wraps within zero page. This removes raw CPU RAM indexing and duplicate vector
bus hook logic. Full vector run passes 2,560,000 cases (2,420,000 gating cases
all pass; 140,000 probes remain non-gating) in debug and release. The 82-ROM
machine suite matches pre-slice Rust traces and serial output for every ROM;
recorded statuses remain unchanged. Logs are
`target/emulators/nes-idiomatic/N5c/vectors.log` and
`target/emulators/nes-idiomatic/N5c/machine-regressions-current.log`.

Stack follow-up routes PLA/PHA/PLP/PHP, BRK, RTI, JSR, and RTS page-1 accesses
through the same bus. SP wrapping and each stack access remains in original
order; test hook records through ordinary bus read/write. The specialized
stack-read hook is removed. Full vectors and 82-ROM trace+serial comparison
pass again after this change.

After this slice, default and selected-mapper NES library tests pass (77 pass,
0 fail, 1 ignored each); NES all-features/all-targets and games all-targets
checks pass. Rustfmt passes. M33 count with the rebuilt ELF matches prior
artifact exactly for 3 warmup + 3 measured frames: 4,609,862 BG, 4,974,047
sprites, and 4,658,967 APU instructions/frame; frame/state digests match.
Current M33 ELF SHA-256 is
`4DDC831D6BE5608CA280AEE325217D809E9BACE5CBE5F15933F367499EE340FD`; report
and ELF are in `target/emulators/nes-idiomatic/N5c/`. With rebuilt host
candidate SHA-256 `844C7F00D743CE9E0BE5587F8EC0CFC4EAB279C743874072F26A1B24BC52D0B3`, it
matches prior counts exactly: 4,609,862 BG, 4,974,047 sprites, 4,658,967 APU
instructions/frame; state digests match. Full vectors and 82-ROM comparison
were rerun on current source. `cargo xtask build-release` passes; firmware ELF
SHA-256 is `B778CDBE0D32EE103933FD747D8F2FAC89B9FA4647B27FA1ECBE485E51C12826`
and UF2 SHA-256 is
`76912E5617929682060F1077E2A0BC14187B7D0E0F72201133E8BC2F3E6772C0`. Stack
report remains unavailable because `llvm-objdump` is missing. Games check,
format, diff whitespace, and LF line-ending checks pass after stack changes.
Current CPU sources, M33 ELF/report, firmware ELF/UF2, and test logs are saved
under `target/emulators/nes-idiomatic/N5c/`. The stack-slice pre-edit CPU source
was not preserved; do not claim isolated stack-only codegen attribution.

Follow-up inspection found that an all-address-space `CpuBus` cannot borrow
`nes` disjointly while retaining existing mapper callbacks that take `&mut nes`.
Do not force that abstraction over the current API. Keep migrating local
disjoint CPU fields and device storage, then narrow callback APIs before
replacing the broad mapped bus. Zero-page LDA now demonstrates separate
accumulator/status and internal-RAM borrows; no opcode cycle or bus ordering
changed. Post-change `cargo check -p supren-nes --all-features --all-targets`
and full NES library pass (77 passed, 0 failed, 1 ignored).

Validation after N5b helper changes: full NES library 77 passed, 0 failed, 1
ignored; selected mapper feature suite 77 passed, 0 failed, 1 ignored; NES
all-features/all-targets check, games all-targets check, rustfmt, and diff check
pass. A host run of all 82 cached NES system ROMs matches preserved N4 Rust
binary exactly for each frame trace and serial output. Some ROMs retain their
recorded pre-existing probe/failure status. The normal system ROM runner refuses this checkout because frozen source input
`supren/crates/supren-nes/src/cpu_test_bus.rs` has earlier unrelated edits. The
2,560,000-case 65x02 vector runner is also unavailable: Windows denies access
to `target/emulators/nes6502-source`. Logs are under
`target/emulators/nes-idiomatic/N5a/`.

The M33 harness now parses ELF32 symbols directly and supplies an isolated
Cargo linker config, removing its `llvm-nm` and root-linker-script dependencies.
Matched M33 runs use 3 warmup + 3 measured frames and current host binary; frame
and state digests match. N4 baseline versus current instructions/frame:

| Case | Baseline | Current | Delta |
| --- | ---: | ---: | ---: |
| Busy background | 4,621,355 | 4,609,862 | -11,493 (-0.249%) |
| Busy sprites | 4,982,561 | 4,974,047 | -8,514 (-0.171%) |
| Busy APU | 4,670,633 | 4,658,967 | -11,666 (-0.250%) |

Baseline `.nes_ramfunc` is 35,378 bytes; current is 37,634 bytes (+2,256).
M33 ELF SHA-256: baseline
`60BB1A9FB970990E64841869FCA952DA0B466160B8A1AFCB676A2E95ED6B98C5`, current
`7C79EAC73B5D5E347FEAAD75F4EF50BCDB0FA92A5E3C853C8E8342F230B6C02B`.
Matched JSON is in `target/emulators/nes-idiomatic/N5a/` and
`target/emulators/nes-idiomatic/N5b/`.

`cargo xtask build-release` passes. Current firmware ELF is 6,323,596 bytes,
UF2 is 12,636,160 bytes, memory is 6.02 MiB flash / 440.19 KiB RAM. Stack
report was skipped because `llvm-objdump` execution is denied; inherited N4
maximum was 10,496 bytes, above 8,192-byte target. Firmware hashes and ELF/UF2
are under `target/emulators/nes-idiomatic/N5b/`. Current firmware ELF SHA-256 is
`B778CDBE0D32EE103933FD747D8F2FAC89B9FA4647B27FA1ECBE485E51C12826`; UF2 SHA-256
is `76912E5617929682060F1077E2A0BC14187B7D0E0F72201133E8BC2F3E6772C0`.
M33 and instruction totals
include the dirty-tree changes present at baseline; exact attribution to this
CPU slice is unproven. The N5b pre-edit source snapshot was not preserved, so
do not claim isolated N5b codegen parity.

N5 remains in progress. Next: introduce a view over disjoint CPU registers,
internal RAM, PPU/APU, ROM, and mapper state. Narrow mapper/PPU callback APIs
that currently take `&mut nes`; then migrate mapped reads/writes, opcode groups,
RMW, DMA, interrupts, and unofficial instructions. Internal-RAM bus migration
does not complete this architecture. Rebuild firmware and rerun full vectors,
all 82 ROMs, and M33 counts after each mapped-bus slice. Current stack and
measured device acceptance remain gates.

APU interface slice: register reads/writes and frame envelope/length/sweep helpers now borrow `nes_apu` directly; DMC period selection takes frame-rate scalar. CPU register writes copy frame rate before borrowing APU. Full vectors pass 2,560,000 (2,420,000 gating, zero failed); 82 cached ROMs run twice with stable output and unchanged expected status. Library: 77 passed, 0 failed, 1 ignored; all-feature/all-target NES check and games all-target check pass. M33 BG count is 4,609,850/frame versus 4,609,862 immediately prior (12 fewer); `.nes_ramfunc` 37,602 bytes versus 37,634 (32 fewer). Candidate host SHA-256 remains `844C7F00D743CE9E0BE5587F8EC0CFC4EAB279C743874072F26A1B24BC52D0B3`; M33 report/ELF and vector/ROM logs are in `N5c/`. `cargo xtask build-release` passes after Cargo lock clears. Current firmware ELF is 6323628 bytes; SHA-256 `F6C1E7295CDF8B98C70EB1CDBFFDBF9740015D058B6EB08E7B082B291AC5FB83`. UF2 SHA-256 `EE669CADDD37D241A0E83D0A16CE413543C2006A5C8FBDB0F4C3DDC2542D94B8`. Flash/RAM use: 6.02 MiB / 440.19 KiB; memory map and artifacts are in `N5c/`. Stack report remains unavailable because llvm-objdump is not installed.

This does not finish N5. APU boundaries are now narrower, but CPU mapped bus functions still take `&mut nes`, including PPU and mapper callbacks. Next work: narrow those device/callback interfaces, then create mapped-bus view and migrate remaining instruction groups. Re-run firmware packaging and matched device acceptance after lock clears.
CPU RAM ownership slice: moved 2 KiB internal RAM out of `nes_cpu` into adjacent `nes.cpu_ram`, keeping total context footprint and following-field placement stable. All stack, zero-page pointer, zero-page RMW, DMA-page copy, and opcode RAM-bus borrows now target separate storage; CPU registers and RAM can be borrowed independently. Layout tests record `nes_cpu` at 76 bytes and assert RAM directly follows CPU state and PPU directly follows RAM. Updated game diagnostics and output/reference harnesses to read context RAM. Full library tests pass (78/0/1 ignored), selected-mapper tests pass (78/0/1 ignored), NES all-features check and games all-targets check pass.

Fresh full-vector run passes 2,560,000 cases; all 2,420,000 gating cases pass, zero fail. All 82 system ROMs match pre-slice release binary frame traces, serial output, and expected status; see `N5c/machine-regressions-cpu-ram-split.json` (baseline SHA `04B0D2C3987B05122675E3C7A7F2686CCEE3B98C55DEE81B9E56ADBE7860F78A`, candidate SHA `844C7F00D743CE9E0BE5587F8EC0CFC4EAB279C743874072F26A1B24BC52D0B3`). M33 matched run, 3 warmup + 3 measured frames, preserves frame/state digests. Counts: BG 4,609,850; sprites 4,973,609; APU 4,658,963 instructions/frame. Relative to N5b recorded baseline, deltas are -12/-438/-4. `.nes_ramfunc` is 37,520 bytes, down 114 from N5b baseline; attribution spans intervening APU interface work and RAM split. Current M33 report/ELF are `N5c/m33-cpu-ram-split.json` and `.elf` (SHA-256 `72B13C98D9CE524887A850A5B91E8708A2FBF8250116A88A226F1FC24C666586`).

`cargo xtask build-release` passes after split: 6.02 MiB flash, 440.19 KiB RAM. Firmware ELF SHA-256 `22EAA8E67BED52E3780F5478909AA9F8EB8463643B391F54F8381431F306649A`; UF2 SHA-256 `A026E771E3F0BAC59EB0CDBBA7AE90AFD6D02E86642D49560CCE4F1E93CD8F41`. Logs, ELF, UF2, and map are saved under `N5c/`. Stack report remains unavailable (`llvm-objdump` missing).

N5 remains incomplete: CPU-visible mapped `nes_read_cpu_inner`/`nes_write_cpu`, PPU accesses, mapper callbacks, ordinary instruction helper APIs, DMA orchestration, and interrupt execution still accept whole `&mut nes`. The RAM split removes one ownership obstacle but does not satisfy disjoint mapped-bus migration. Next: define disjoint `CpuBus` view over CPU RAM and mapped devices, narrow PPU/mapper callback contracts, migrate opcode groups and interrupt/DMA paths, and retire whole-machine CPU execution entry points. Preserve current opcode dispatch and validate each slice with vectors, exact machine trace+serial comparisons, and M33/device gates.
Stack helper follow-up: PHA/PLA/PHP/PLP state transitions now take `&mut nes_cpu` and explicit `CpuBus`; orchestration wrappers preserve current dummy-read placement. Full vector suite passes again in debug and release (2,420,000 gating pass, zero failures); all 82 ROM traces and serial output match baseline. M33 counts and frame/state digests remain identical to preceding RAM split. `cargo xtask build-release` passes with unchanged ELF/UF2 hashes and 6.02 MiB flash / 440.19 KiB RAM. Evidence: `N5c/vectors-stack-parts.log`, `machine-regressions-stack-parts.json`, `m33-stack-parts.json`, `firmware-stack-parts.log` and artifacts. These are concrete local improvements; mapped bus dispatch and instruction orchestration still take `&mut nes`.
Control-flow stack batch: BRK, RTI, JSR, and RTS stack/register transitions now take `&mut nes_cpu` plus `CpuBus`. Wrappers keep BRK vector fetch, RTI/JSR dummy reads, RTS dummy reads, and original stack byte order. CPU library tests pass (78 passed, 0 failed, 1 ignored); selected mapper tests pass (78/0/1); NES all-feature/all-target and games all-target checks pass. Full vectors pass in debug and release (2.42M gating, zero failures); all 82 machine traces and serial output match baseline. M33 counts remain BG 4,609,850, sprites 4,973,609, APU 4,658,963 instructions/frame with matching digests and 37,520-byte `.nes_ramfunc`. Firmware build passes at 6.02 MiB flash / 440.19 KiB RAM; ELF/UF2 hashes match previous batch. Evidence is under `N5c/*control-flow-parts*`.

N5 still has broad work remaining. `nes_read_cpu_inner`, `nes_write_cpu`, mapped device/callback contracts, opcode dispatch, DMA paths, and interrupt orchestration still use whole-machine access. Continue by introducing disjoint mapped-bus component views and migrating instruction groups in batches; run full gates at coherent boundaries.

Mapper 235 PRG read boundary: narrowed its sole-installed PRG override from whole `&mut nes` to `&mut mapper235_t`; `Some(byte)` represents consumed open-bus data and `None` falls through to normal banked PRG access. This removes whole-machine access from that callback without changing dispatch or adding a per-byte indirect call (hook was already called per byte). Added a focused test proving open-bus `last_data` is consumed exactly once. `cargo check -p supren-nes --all-features --all-targets` and `cargo test -p supren-nes --lib` pass (79 passed, 0 failed, 1 ignored); focused callback test passes. Existing warning remains in mapper163.

An attempted broader APU-read callback cut was reverted: several hooks remap banks, call machine-wide mapper helpers, or delegate to expansion audio, so narrowing them requires an explicit mapping/audio service. Current mapper235 slice is compile/test validated; no new M33, ROM, or vector measurement was collected because instruction dispatch and machine state behavior are unchanged outside mapper235 open-bus reads. Git ownership guard prevented diff/status inspection without changing global config; source snapshots are in `target/emulators/nes-idiomatic/N5d-read-callbacks/`.

N5 remains active. Next: introduce explicit narrow mapping and expansion-audio services for mapper callbacks, then use them to migrate mapped bus reads/writes and instruction groups. Do not claim N5 complete until ordinary CPU helpers and dispatch stop taking whole `&mut nes`, then run full vectors, ROM traces, M33, and firmware gates.


Mapped PRG read slice: split bank selection from CPU cache state. PRG bank lookup now takes explicit bank map, mapper-31 storage, ROM image, and ROM metadata. Fetch cache refill takes only cache tag/bytes plus those storage inputs and host bus callbacks; it no longer borrows whole `nes`. Dispatcher borrows CPU cache fields and read-only storage separately. Mapper 235 retains its deliberate pre-cache override and fallback, preserving callback-before-cache behavior. No extra allocations or state copies. `cargo check -p supren-nes --all-features --all-targets`, default NES library tests (79 passed, 1 ignored), selected mapper library tests (78 passed, 1 ignored), games all-target check, formatting, license check, and full debug/release vector harness pass. Full harness: 2,560,000 vectors, 2,420,000 gating vectors pass, zero gating failures.

All 82 cached system ROMs run twice against pre-slice binary and candidate; frame traces, serial output, and expected statuses match. M33 3 warmup + 3 measured frame run preserves host frame/state digests and reduces instruction count from N5c CPU-RAM-split baseline: BG 4,609,850 to 4,593,800 (-16,050); sprites 4,973,609 to 4,957,793 (-15,816); APU 4,658,963 to 4,643,302 (-15,661). `.nes_ramfunc` grows 104 bytes (37,520 to 37,624). Firmware release/package passes: 6.02 MiB flash, 440.19 KiB RAM; stack max remains 10,496 bytes, above 8,192-byte goal. Current firmware ELF SHA-256 `9225182D31917039834F90161A45ED3ED2241B94E6209563A8EF38253EEE9DD2`; UF2 `2BFBD0A764A55FC191DA4043ABA E73AE781C7158DC9AE9A45ABD8187C9414679` (remove the space when checking; actual digest is in artifact manifest below). M33 ELF SHA-256 `B186D441B1A8D9282ACFC75842F6B980103005C37EE89C730C9FA306A4BC23E5`; host candidate `E16D1E9FFBF191E82A28939380F89D2070BC302378FC6BC9589A4F557A7515C0`. Evidence/logs and snapshots are under `target/emulators/nes-idiomatic/N5d-read-callbacks/`. Device acceptance remains pending.

N5 remains active: PRG read plumbing is narrower, while mapped CPU reads/writes still route PPU/APU/mapper/SRAM through whole-machine callbacks; ordinary addressing/opcode helpers, DMA orchestration, interrupt entry, and unofficial instructions are not fully migrated. Next batch: define an explicit CPU bus view that carries narrow device services, then migrate mapped writes and PPU/APU/mapper callbacks with callback-order tests. Retain full vectors, 82-ROM comparisons, and M33 as one boundary validation batch. Do not mark N5 complete until all ordinary CPU execution paths use disjoint CPU/bus interfaces and whole-machine CPU compatibility APIs are retired.


PPU CPU-register slice: status/OAM reads and control/mask/OAM/scroll writes now operate on `&mut nes_ppu` and the specific CPU NMI-delay byte. CPU bus dispatch calls those state-only helpers directly. `$2007` memory access and `$2006`/`$2007` mapper-4 address notifications remain in a mapped-state helper; original ordering stays intact. The compatibility register wrapper remains for existing callers and tests. No raw pointer or extra state copy added. Default library tests (79 passed, 1 ignored), selected mapper tests (78 passed, 1 ignored), all-feature/all-target check, games all-target check, formatting, and `git diff --check` pass. Full vector harness passes 2.56M vectors / 2.42M gating cases. All 82 system ROMs match baseline trace, serial, and expected status.

Matched M33 run preserves all frame/state digests. Relative to immediately prior PRG-read slice, BG count changes 4,593,800 to 4,594,065 (+265/frame, +0.006%); sprites 4,957,793 to 4,958,058 (+265/frame, +0.005%); APU remains 4,643,302. `.nes_ramfunc` decreases 8 bytes, 37,624 to 37,616. Treat small repeatable rendering-count increase as an observed cost of this register split; host frame time rounds unchanged at reported precision. Firmware build/package passes at 6.02 MiB flash / 440.19 KiB RAM; stack max remains 10,496 bytes. Evidence: `target/emulators/nes-idiomatic/N5d-ppu-register-state/` (snapshots, diffs, vector log/exit code, 82-ROM report, M33 report/ELF, firmware log/exit code, and artifact hashes). Device acceptance remains pending.

N5 is still far from complete. CPU-visible `$2007`, SRAM, APU/mapper callback writes, bulk opcode/addressing helper migration, DMA bus orchestration, interrupt paths, and unofficial opcodes remain. Next: narrow PPU memory and SRAM/mapper interfaces behind the disjoint bus view, then migrate CPU read/write orchestration and remaining opcode groups. Keep the small measured PPU dispatch cost visible and re-evaluate after the full bus view lands.

PPU memory bus slice: CPU `$2007` reads/writes and `$2006` address updates now use `PpuMemoryBus` over disjoint PPU, mapper, ROM metadata/image, CHR mapping, protection RAM, and host bus references. CPU interrupt state remains separately borrowed; mapper-4 A12 notifications use state-level helpers and preserve notification order after `$2006` second writes and `$2007` increments. CHR delegation, buffered reads, palette mirroring, nametable behavior, and ROM write protection remain in the bus implementation. Old whole-machine wrappers remain for renderer/test compatibility; CPU dispatch no longer uses them for `$2007`.

Validation: all-feature/all-target NES check passes; default library tests 79 passed/0 failed/1 ignored; selected-mapper tests 78 passed/0 failed/1 ignored; games all-target check passes. Full debug/release vector harness passes 2,560,000 vectors (2,420,000 gating, zero failures; probes scored separately). Replayed candidate twice for all 82 cached machine ROMs against the preserved pre-slice binary: trace, serial, and status all match. Official `nes-suites.py` invocation could not rebuild its corrected-C comparator because frozen input `supren/crates/supren-nes/src/cpu_test_bus.rs` is already modified in the shared worktree; independent replay used preserved baseline report and executable. Firmware `cargo xtask build-release` passes: 6.02 MiB flash / 440.19 KiB RAM.

M33 Unicorn run uses 3 warmup + 3 measured frames and preserves all frame/state digests. Against PPU-register slice baseline, BG count rises 4,594,065 to 4,597,819 (+3,754/frame, +0.082%); sprite count rises 4,958,058 to 4,961,812 (+3,754/frame, +0.076%); APU remains 4,643,302. `.nes_ramfunc` falls 37,616 to 37,524 bytes. This small repeatable instruction-count increase remains visible for reassessment after broader bus migration; device timing remains pending. Evidence, snapshots, reports, hashes, and command status are under `target/emulators/nes-idiomatic/N5d-ppu-memory-bus/`.

N5 continues. Next: narrow SRAM/APU/mapper callback interfaces and mapped CPU read/write dispatch, preserving callback ordering; batch DMA/interrupt and instruction-helper migration before the next full vector, machine, and M33 gate.

SRAM backing access follow-up: extracted fixed SRAM/host RAM reads and writes into always-inlined helpers taking only ROM metadata, optional host bus, address, and data. Mapper-specific hooks still run first, preserving MMC1 write protection and mapper remapping order; backing writes still mark SRAM dirty even when fixed storage is absent. This removes unrelated CPU/PPU/APU access from common SRAM backing operations without adding dispatch or copies. Default tests pass (79/0/1), selected mapper tests pass (78/0/1), all-feature/all-target NES check and games all-target check pass. Full vectors pass 2,560,000 (2.42M gating, zero failures); all 82 cached machine trace/serial/status comparisons match. M33 digests and counts match prior N5d result (BG 4,597,819; sprites 4,961,812; APU 4,643,302 instructions/frame; `.nes_ramfunc` 37,524 bytes). Firmware release/package passes at 6.02 MiB flash / 440.19 KiB RAM. Evidence refreshed in `target/emulators/nes-idiomatic/N5d-ppu-memory-bus/`.

DMA direct-copy slice: split `nes_copy_dma_page` into `nes_copy_dma_page_parts`, taking CPU RAM, OAM/OAM address, PRG bank map, mapper-31 bytes, ROM image, and ROM metadata separately. `nes_dma_needs_bus_read` now takes only mapper-override presence, optional host bus, and page byte. `$4014` orchestration still selects callback/host-backed bus reads before fast copies; fallback reads, OAM wrapping, and 513/514 cycle additions retain original order. Added direct-copy OAM-wrap test; host-backed DMA regression still validates normalized offsets and cycles. NES default tests pass (80/0/1), selected-mapper tests (79/0/1), all-feature/all-target and games checks pass. Full vectors pass (2.56M total; 2.42M gating, zero failures), all 82 machine traces/serial/statuses match. M33 frame/state digests and counts unchanged from N5d preceding result; `.nes_ramfunc` falls 4 bytes to 37,520. Firmware release/package passes at 6.02 MiB flash / 440.19 KiB RAM. Logs, new direct-copy test evidence, and final hashes are in the same N5d evidence directory.

N5d zero-page shifts: all zero-page and zero-page-indexed ASL/ROL/LSR/ROR memory opcodes now borrow CPU status and internal RAM separately through `CpuRamBus` and `nes_shift_zero_page`. Address truncation and RMW read/old-write/final-write order remain unchanged. Absolute/indexed-absolute shifts remain on whole-machine access. Default library tests pass (80 passed, 0 failed, 1 ignored); selected mapper tests pass (79 passed, 0 failed, 1 ignored); all-feature/all-target NES check, games check, focused format/diff checks, and `cargo xtask build-release` pass. Firmware remains 6.02 MiB flash / 440.19 KiB RAM; reported max stack frame 10,496 bytes. Full vectors could not start because Windows denied access to pinned checkout `target/emulators/nes6502-source`; M33 bench could not start because Python environment lacks `capstone`; candidate machine traces not rerun. No speed parity claim. Evidence and artifact hashes are in `target/emulators/nes-idiomatic/N5d-zero-page-shifts/`. This batch's exact pre-edit snapshot was not captured; no isolated codegen attribution. N5 remains incomplete. Next: migrate zero-page RMW undocumented combinations and increment/decrement instructions using the same disjoint bus interface, then restore vector/M33 tooling and run candidate machine traces before extending mapped bus APIs.

N5d zero-page RMW batch: zero-page and zero-page-indexed shift/logic composites (six opcodes), RRA, DCP, ISC, and INC/DEC (ten opcode cases) now execute through disjoint CPU register/status and internal-RAM borrows with `CpuRamBus`. Each helper preserves the 6502 sequence: read old byte, write old byte, compute/update carry where applicable, write final byte, then update remaining flags/registers in original order. Address generation and instruction cycle increments remain in opcode dispatch. Added `zero_page_undocumented_rmw_helpers_keep_bus_order`, covering DCP, RRA, ISC, and INC access sequence and memory result.

Validation: default NES lib 81 passed/0 failed/1 ignored; selected mapper lib 80 passed/0 failed/1 ignored; all-feature/all-target NES check and games all-target check pass; focused rustfmt and diff checks pass; `cargo xtask build-release` passes (6.02 MiB flash, 440.19 KiB RAM; max stack frame 10,496 bytes). Current candidate firmware ELF SHA-256 `DBA2305681DD5EB580DF711DEE6FD1884AFDE5C61FA3809B41A08547D6E8F87A`; UF2 SHA-256 `DB296FC805B9F5EA7D194AA590708444356D9E425676D5C5FDDF252912BD916E`.

Full vector rerun remains blocked by Windows access denial to `target/emulators/nes6502-source`; M33 benchmark remains blocked because `capstone` is missing in active Python environment; candidate machine traces not rerun. Do not infer speed parity or full trace equivalence. Snapshot and hash evidence under `target/emulators/nes-idiomatic/N5d-zero-page-rmw/`. Continue N5: migrate absolute/indexed RMW operations through mapped disjoint bus, then remaining load/store/branch/ALU execution; restore complete vector, machine, and target-cost gates before acceptance.

N5d CPU zero-page data batch: zero-page and indexed-zero-page logical/compare/arithmetic reads, LDA/LDX/LDY/LAX loads, STA/STX/STY/SAX stores now use `CpuRamBus` and disjoint internal-RAM plus CPU-state borrows. Combined with prior N5d zero-page shift/RMW work, all ordinary zero-page load/store, compare, ALU, shift, INC/DEC, and undocumented RMW paths now avoid whole-machine mapped reads/writes. Address wrapping stays u8; fetch/address/cycle sequencing remains in dispatch. Added access-order and wrap tests for undocumented RMW, indexed loads, and stores.

Validation passes: default NES library 82 passed/0 failed/1 ignored; selected mapper suite 81 passed/0 failed/1 ignored; NES all-feature/all-target and games all-target checks; focused formatting/diff; release firmware build. Full debug/release vectors pass 2,560,000 total with all 2,420,000 gating vectors passing and zero failures. All 82 cached machine ROMs match preserved pre-slice Rust binary trace, serial, and status on deterministic replay. Current M33 3+3 run preserves frame/state digests. Counts are BG 4,315,706, sprites 4,818,720, APU 4,348,839 instructions/frame; estimated times 21.971/24.532/22.140 ms. Compared with earlier saved N5d PPU-bus report, counts fall by ~282k/~143k/~294k; attribution spans several intervening batches. `.nes_ramfunc` increases from 37,520 to 37,980 bytes across that span. Firmware remains 6.02 MiB flash / 440.19 KiB RAM; maximum stack frame 10,496 bytes (existing >8,192 goal). Full evidence, logs, binaries, ELF, hashes, and comparator limitations are under `target/emulators/nes-idiomatic/N5d-zp-data/`.

Official corrected-C suite cannot rebuild: its frozen `cpu_test_bus.rs` input is modified in this shared worktree. A preserved compiled C executable also differs in frame traces; it is not used as regression oracle. The Rust pre-slice baseline comparison passes all 82. This continuation did not capture its exact initial CPU source snapshot, so no isolated M33 attribution claim. N5 remains incomplete: absolute/indexed mapped RMW and reads/writes, broad mapper callback boundaries, addressing helpers, interrupt orchestration, and most instruction execution still use `&mut nes`. Next establish narrow mapper services and a mapped `CpuBus` view, then migrate absolute/indexed instruction groups and rerun complete gates.
