<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# RGB444 and Rust emulator port plan

Status: RGB444 software implemented and checked; device validation pending.
GB has been imported as a standalone `no_std` Rust library and compiles/links
in a target probe; firmware integration remains pending. Host preparation exists in
[docs/emulators/README.md](emulators/README.md): pinned sources, runnable C
references, fixtures, sanitizer checks, generated Rust debug/release probes,
and frozen differential traces. **GB card G1 is complete. NES import is
blocked by reproduced source defects; diagnosis cards N1/N2 are ready. GB G2
has 500,000 passing SM83 vectors per profile and 25/25 Mooneye cases. G2a
classified the first events; G2b repaired the timer-sync hang; G2c repaired
LCD/HALT deadlines and retained line phase. Original fixture protocols and
native Acid2 images pass, but all 16 frozen traces now differ at the first
checkpoint. G2d separately verifies original C against all 16 frozen cases
and Rust against all 16 explicit corrected-reference cases per profile, with
sanitizers and corruption controls. The full vector suite takes about a second
per profile. G2e's four STOP failures were repaired by
[G2f](emulators/gb.md#g2f-card). Next bounded work:
[GB cleanup goals](emulators/gb-cleanup-goals.md), behavior-preserving and
gated by byte-identical traces. Host speed (2026-10-22): Rust is about 14%
slower than equally corrected C; the timing corrections themselves cost 2.3x
versus original C.
See the execution records for verified host/compiler scope.** Execute
numbered tasks in order. Record evidence here as each task finishes. Hardware checks can remain
pending when device is unavailable; never report them as passed.

## Objective and boundaries

1. Replace existing RGB565 color pipeline with native RGB444, including
   packed buffers, palettes, color calculations, generated assets, and panel output.
2. Produce standalone Rust GB/GBC and NES libraries with reproducible host tests.
3. Establish console correctness before integrating emulators into Supren.

GB/GBC source: [Walnut-CGB](https://github.com/Mr-PauI/Walnut-CGB), including
separately audited APU. NES source candidate:
[PeakRacing/nes](https://github.com/PeakRacing/nes). Exact revisions, files,
licenses, tested scope, and baseline results are recorded in the console handoffs.
PeakRacing remains provisional until required failures are repaired. Do not substitute another
core silently. InfoNES, Agnes, Anemoia, and Nofrendo are outside this plan.
Rust alternatives (Potatis, rust-nes-emulator-embedded, rib, Pinky,
dustinbowers, Nicolfo) were reviewed on 2026-10-24 in
[NES source candidates](emulators/nes.md#source-candidates-reviewed-2026-10-24):
none replaces PeakRacing; rib is the fallback if N1/N2 repairs fail, Pinky's
PPU suites are test assets, and GPL-3.0 cores serve only as host oracles.

Library work includes CPU, bus, timers, interrupts, DMA, cartridge banking,
native video generation, audio, and explicit persistence state. It excludes panel drivers, scaling,
rotation, DMA output, menus, SD caching policy, and Embassy scheduling.
Native video remains full precision for tests; RGB444 conversion belongs to
Supren rendering/output. Preserve original core storage during initial port.
Do not redesign emulator framebuffer storage to fit hardware during translation.
Initial product scope is ordinary GB/GBC and NES cartridges, one local player,
reset/pause/resume, ROM loading, battery saves, and full save states. Defer FDS,
NSF, link/network play, rewind, cheats, achievements and upstream application
extras. Choose MBC/mapper coverage explicitly; expansion audio must accompany
any mapper whose games require it. Native cartridge/controller behavior stays
in the core; physical controls, files, UI and audio/display devices use Supren.
Do not translate upstream board startup, drivers, menus, artwork or launchers.

Persistence is later integration scope, not part of G2 diagnosis. Battery saves
include cartridge RAM/RTC; full snapshots additionally capture CPU, graphics,
audio, timers, DMA, interrupts and banking at a coherent execution boundary.
Use versioned explicit fields and ROM identity, never pointers/padding. Restore
derived caches and reset host audio queues as appropriate. Reject invalid states
before changing the active machine; verify continuation against uninterrupted
execution. Use Supren's file service, bounded/streamed buffers and recoverable
file replacement, not the settings flash region. Allow flash/banked ROM access
without requiring complete ROMs in SRAM. Final product acceptance includes save
round trips and file-write failures, not just emulation test-ROM passes.

Standalone acceptance in tasks 2-6 is host-only. RGB444 device validation does
not block it. ARM/no_std adaptation, firmware panic proofs, RAM optimization,
and Supren integration belong to task 7 after host correctness is established.

## Host-port handoff gate

Prepared commands and work cards live in [host handoff](emulators/README.md). Do not
give Luna the entire document with an instruction to "port both emulators" and
treat the result as verified. First finish source selection and working host
tests. Use Luna for bounded translation/cleanup tasks whose result is checked
by those tests. Model choice does not replace independent verification.

Preparation inputs and remaining gates are recorded in `docs/emulators/gb.md`
and `docs/emulators/nes.md`. G1 permits mechanical GB library import against
selected passing fixtures. Broader independent coverage and instruction-level
instrumentation remain gates before subsystem cleanup/full correctness claims.
NES has no translation-import permission while required source tests fail.

Required preparation/acceptance inventory:

1. Exact upstream revisions, source files, APU, licenses, compiler defines,
   host ABI, and source-local patches. No unresolved core/APU choice.
2. Named supported models, regions, MBCs/mappers, reset/boot policy, and explicit
   accuracy limits. Distinguish required acceptance tests from accuracy probes;
   record individual known upstream failures. Do not silently weaken required
   tests to match whichever source was selected.
3. Minimal C reference runner executing CPU, PPU, and APU without SDL/windowing.
   Verify repeated runs and sanitizers before using results as an oracle. Run
   selected independent tests on original C before translating it; record
   passing cases, required failures, accuracy-probe failures, and timeouts.
4. Actual fixtures with pinned revisions/hashes, exact pass protocols, cycle
   limits, initialization, inputs, and expected results. Missing required
   fixture must fail. A list of suite repository links is not enough.
5. Proven C2Rust command/toolchain using each actual core's selected defines.
   Translate and execute a small representative path before scheduling the full
   port; record unsupported constructs. Do not infer feasibility from a toy
   function that avoids the source's dispatch, callbacks, or bitfields.
6. Executable host commands for C baseline, Rust debug/release tests, and
   differential replay. Establish result formats before generating Rust. No
   "passes" based only on compilation or a displayed game screenshot.
7. Ordered task cards: exact source/Rust paths, behavior to preserve, fixtures
   exercised, commands, expected test counts, and output/report paths. One
   mechanical translation task per core, then one subsystem per cleanup task.
   Each card identifies its passing prerequisite; no placeholders in a ready card.

Validate harness itself: deliberately perturb a CPU flag, elapsed-cycle value,
or captured frame in a temporary run and verify comparison fails at the changed
checkpoint. Restore perturbation before recording the baseline. This checks
that the runner and comparator are connected, without adding another emulator
framework or a general mutation-testing system.

Important source constraints, checked against upstream documentation:

- [Walnut-CGB](https://github.com/Mr-PauI/Walnut-CGB) requires an external APU
  when sound is enabled; its included example APU needs its own source audit.
  Header translation alone cannot satisfy complete audio acceptance.
- [PeakRacing/nes](https://github.com/PeakRacing/nes) explicitly trades accuracy
  for speed and uses scanline-level PPU rendering. Do not promise that it will
  pass every pixel/cycle-sensitive NES test. Baseline results must establish
  whether selected required scope is viable before Rust translation. A required
  baseline failure needs a source fix or source/scope decision, not a hidden skip.
- [C2Rust](https://github.com/immunant/c2rust) produces unsafe, unidiomatic code
  and preprocesses for the selected platform. Pin host ABI and toolchain;
  generated Rust is a translation checkpoint, not proof of hardware accuracy,
  Rust safety, or portability to ARM.

Luna execution contract after preparation:

```text
Read docs/emulator-port-plan.md and the selected console's prepared handoff.
Execute the next ready task card; keep edits within its listed scope.
Preserve frozen source, fixtures, expected results, and required test membership.
Run listed checks; report commands, counts, and first divergence on failure.
Passing card: record evidence and stop; do not execute another card automatically.
Missing prerequisite or unexplained mismatch: diagnose within current scope;
if source behavior/acceptance must change, report that decision instead of guessing.
Do not optimize memory, alter output precision, add UI, or integrate with Supren.
Do not call a console complete until its host acceptance command passes.
```

Start with GB/GBC preparation and prove this workflow end to end. Then repeat
for NES. Do not expand into a rewrite of every timing subsystem merely because
a source chose an approximation. Unknown timing bugs require a reduced failing
case and reviewed diagnosis before further translation/cleanup work.

## Execution rules for implementer

- Work one numbered task at a time; one subsystem per cleanup change.
- Read repository AGENTS.md and any instructions under directories touched.
- Before editing, list intended files, required behavior, and verification command.
- After editing, record changed files, commands, results, and remaining failures.
- Never replace failing expected results with current output to make tests pass.
- Never skip translation warnings, missing functions, failing tests, or timeouts.
- Keep source fixes, mechanical translation, Rust cleanup, and optimizations separate.
- Preserve third-party notices and licenses. Do not relabel translated source MPL.
  Reconcile vendoring with license checker explicitly; do not disable checker.
- No new emulator framework, shared console abstraction, heapless collection,
  runtime configuration system, or display backend.
- Unknown source behavior: reduce to reproducible test, inspect source and hardware
  documentation, then document decision. Do not invent behavior.
- If gate fails, fix current task or report exact blocker. Do not claim next gate done.

### Baseline fidelity versus intentional corrections

The frozen C baseline measures mechanical fidelity, not final hardware accuracy.
Keep original C, fixture membership and golden traces immutable. A documented
hardware correction can intentionally diverge from it; reverting a correct fix
just to match C is not acceptance. Conversely, better suite totals alone do not
explain every changed checkpoint. G2a first diagnoses the current differences.

Before accepting a divergence, record the first differing event/field, exact
old/new trace values, primary hardware evidence and independent regression,
affected fixtures, and why unrelated state is unchanged. A subsequent scoped
implementation card may introduce a separate machine-readable correction ledger
and comparator tests. It must detect unexpected fields/checkpoints as failures;
blanket case exclusions and replacing goldens with current output are forbidden.
Until that explicit correction-aware gate exists and passes, the old replay
command remains expected to fail and cleanup remains blocked. This policy
qualifies later references to exact C equivalence and unchanged G1 regressions.

Add structured Proptest comparisons before substantial subsystem cleanup:
valid/reachable state generators, integer/bank/timer boundaries, bounded operation
sequences, shrinking and persisted regressions. Compare normalized state and
side effects against C only where behavior is intended to remain equivalent;
use independent oracles for documented corrections. Coverage-guided fuzzing is
later host work, not a prerequisite for the current diagnostic card.

## 1. Native RGB444 throughout existing renderer

Scope: replace existing Supren RGB565 storage and color calculations with RGB444.
Strips, framebuffers, pixel caches, blit data, generated pixel assets, and their
read/write paths must use new representation. Two pixels occupy three bytes.
Storing RGB444 in one u16 per pixel does not satisfy buffer requirement.
No retained RGB565 staging buffers or RGB565-to-RGB444 pass before DMA.
Individual colors and small palette tables use native `Rgb444`/0RGB scalar
values in u16 slots. Pixel arrays stay packed. Color math uses three 4-bit
channels directly. Do not pack tiny scalar lookup tables at the cost of larger
code or slower drawing; measure firmware size and rendering before doing so.
Independent emulator source/reference buffers in later tasks retain native
representation until Supren integration; these are not existing Supren buffers.

Start with these existing files, then inventory all callers:

- `supren/src/driver/pio_spi.rs`: pixel-format command, DMA, FIFO drain.
- `supren/src/tasks/display.rs`: two strip buffers and all pending-send paths.
- `supren/crates/render-engine/src/raw_pixels.rs`: row type and raw pixel access.
- `supren/crates/render-engine/src/strip_buffer.rs`: owned strip storage.
- `supren/crates/render-engine/src/cache.rs`: owned pixel-patch caches.
- `supren/crates/render-engine/src/command.rs`: colors and borrowed blit data.
- Remaining render-engine rasterizers, supren-core UI, games, asset generators,
  and host previews/tests that consume or produce RGB565 pixels.

Steps:

1. Inventory RGB565 storage and assumptions using `rg` for `Rgb565`, `rgb565`,
   `RawU16`, pixel arrays, raw byte access, and two-byte pixel arithmetic.
   Record affected buffers/callers before changing representation. Do not replace
   unrelated u16 arrays or console-native color state by text substitution.
2. Verify exact panel's ST7789 documentation supports packed RGB444 over current
   serial interface. Record datasheet URL, revision/page, COLMOD setting, pair
   ordering, and transfer-boundary rules. Do not copy controller value by guess.
3. Define one packed representation and synchronous host-testable pixel access
   helpers. Pair bytes: `(r0 << 4) | g0`, `(b0 << 4) | r1`,
   `(g1 << 4) | b1`, subject to verified panel ordering. Each component is 4 bits.
   Updating one pixel must preserve neighboring pixel's shared nibble.
   A 240-pixel row occupies 360 bytes; 240x32 strip occupies 11,520 bytes.
   Use exact-size row/pair types and compile-time size invariants where practical.
4. Migrate owned buffers and drawing paths: clears, fills, individual pixels,
   clipping, glyphs, blits, caches, game raw rendering, and asset decoding.
   Quantize existing colors consistently using top four component bits:
   `r4 = r5 >> 1`, `g4 = g6 >> 2`, `b4 = b5 >> 1` for RGB565 input colors.
   Direct rasterization writes packed RGB444; no intermediate RGB565 image.
   For odd-size patches use explicit valid pixel count and deterministic unused
   final nibble. Support odd x positions and widths in drawing/clipping even
   though panel rows contain even pixel counts.
5. Change panel format and every pixel-send path together. DMA consumes packed
   renderer bytes directly. A 240xh strip sends `360*h` bytes. Keep current
   two-buffer ownership and render/send overlap; never overwrite bytes borrowed
   by DMA. Preserve dirty regions, shortened strips, pending final sends,
   command FIFO draining, and SPI clock.
6. Remove obsolete RGB565 buffer APIs, implementations, and comments. Repeat
   inventory search; classify every remaining RGB565 occurrence. No existing
   production color API, palette, calculation, or pixel buffer may remain RGB565.
   Convert baked world color fields and update generators, including defaults,
   without changing geometry. Preserve console-owned indexed/monochrome formats
   and cartridge-visible palette bytes required by existing game behavior.

Tests: known black/white/primary/asymmetric pairs; exhaustive 4-bit component
round trips; source-color quantization against simple reference; even/odd pixel
writes preserving neighbor; odd-width patches; clipped fills/blits; glyphs;
exact buffer size/bounds; shortened strips; multiple dirty regions; final send.
An all-white pair produces `FF FF FF`; red then green produces `F0 00 F0`.
Compare representative rendered scenes against independently quantized RGB565
baseline images. Tests must detect stale nibble and pair-boundary corruption.

Gate: render/core/game host tests, `cargo xtask fmt`, `cargo xtask clippy`,
`cargo xtask build-release`, and `cargo xtask no-panic` pass. Record per-buffer
and total RAM changes. Same even-size pixel array must use 25% fewer bytes;
record aggregate differences separately because metadata/alignment may differ.
On device verify color bars, pair order, text, existing games, partial redraws,
and repeated updates. Record throughput; no promised 60 fps target here.
Host work in task 2 may proceed if only device verification remains pending.

## 2. Freeze source and acceptance scope

Create source inventory before translating either core. For each input record:
repository URL, full commit SHA, source paths, file hashes, license/notices,
local patches, compiler defines, and dependencies. Include Walnut's APU and
every test/reference artifact. Preserve upstream files unchanged; wrappers and
instrumentation patches live separately. Live branch URLs are discovery links,
not reproducible inputs.

Audit actual core files for allocations, global state, bitfields/unions,
unaligned accesses, integer assumptions, host APIs, and platform-specific code.
Measure original state and allocation sizes under selected configuration.
Read source instructions before building. Do not import SDL, Arduino, or device
frontends into libraries.

Write explicit support matrix: GB DMG and CGB models; cartridge controllers;
NES region and mappers; audio channels; reset/boot behavior. Start NES with
NTSC and mapper 0 for bring-up, then validate selected source's common mapper
set (at least 1, 2, 3, 4, 7). Keep unrelated source features unchanged during
translation; expansion beyond acceptance scope is deferred.

Create test manifest containing pinned artifact/hash, console model, mapper,
initialization, input script, cycle limit, pass protocol, and expected result.
Record original pass/fail results. Mark required tests separately from known
upstream inaccuracies. Required CPU, video, audio, DMA/interrupt, and mapper
coverage cannot be waived because source fails it. Severe baseline failures
require source correction or source-choice review before claiming correct core.

Gate: inventory and support/test matrix contain no unspecified required inputs.
Candidate license/provenance and ability to run required baseline tests are
established. No implementation acceptance claim yet.

## 3. Deterministic host reference runners

Build minimal C runner for each pinned original core, with audio enabled.
Use in-memory cartridge data, explicit emulated RTC, fixed initial state,
and input events indexed by emulated cycles. No host sleep or wall-clock input.
Run independent instances sequentially if C source uses global state.

Runner must stop at bounded instruction/frame checkpoints and export explicit
state fields, memory writes, elapsed cycles, native video, and audio output.
Where source only exposes frame execution, add documented test-only instruction
hook rather than redesigning execution. Do not serialize raw structs, padding,
addresses, or function pointers. Compare native colors before display correction.

Each final system test needs finite cycle budget; timeout fails with last PC/state. Harness
reports ROM hash, source revision, configuration, and first mismatch. Large
trace/image dumps appear on failure, not every successful run.

Gate: repeated identical runs produce identical results. Baseline test report
exists. Sanitizers run on supported host build; discovered undefined behavior
gets isolated and fixed explicitly before using affected result as oracle.
Current host preparation has finite frame budgets and process timeouts;
instruction-level bus/cycle tracing remains pending before cleanup cards.
Selected independent tests from task 5 also run here against C. Required
baseline failures are resolved or taken to a source/scope decision before task 4;
matching those failures in Rust will not establish console correctness.

## 4. C2Rust mechanical port

Use [C2Rust](https://github.com/immunant/c2rust) as first-pass translator.
Pin working C2Rust/Clang/Rust versions and invocation. Create minimal C
translation units for core and APU; generate `compile_commands.json` containing
exact chosen includes/defines. Header-only Walnut needs implementation wrapper.

Translate one console at a time: Walnut first, then repeat proven process for
NES. Audit logs and generated symbols against source inventory. A warning about
skipped function is failed translation, not permission to stub behavior.
Unsupported construct: make smallest documented preprocessing change, compare
modified C against original, then translate again. If tool cannot handle core,
record failure and revise conversion method; never silently switch approach.

Keep initial generated code mechanically close to source. No simultaneous
ownership redesign, dispatch optimization, RGB444 conversion, or framebuffer
change. Resolve ABI widths, wrapping operations, bitfields, union accesses,
callback signatures, and alignment deliberately. Do not assume host `long`
matches embedded widths. C2Rust-generated Rust is not automatically safe or no_std.

Produce separate crates `supren-gb` and `supren-nes` under `supren/crates/`.
C source remains host test reference only. Shipping logic must execute Rust;
FFI back into C for CPU/PPU/APU does not satisfy port requirement.
Add repeatable host commands through existing xtask and include mandatory tests
in `cargo xtask test`; avoid a new generic harness framework.

Gate: Rust matches pinned C for deterministic replay cases and all baseline
passing tests. Compare registers, writes, cycle counts, native frames, and
same-algorithm audio exactly. Differences must identify first divergent state,
not merely final frame hash. Run debug and release tests to expose arithmetic
assumptions. Record inherited test failures separately.

## 5. Independent correctness gate

Use independent datasets and emulator references to avoid preserving source
bugs as accepted console behavior:

| Area | Inputs/reference | Required comparison |
| --- | --- | --- |
| GB/GBC instructions | [SM83 SingleStepTests](https://github.com/SingleStepTests/sm83) | Registers, flags, writes, available cycle/bus data |
| GB/GBC timing | [Mooneye](https://github.com/Gekkio/mooneye-test-suite), [Blargg tests](https://github.com/retrio/gb-test-roms) | Test pass protocol within cycle limit |
| GB/GBC graphics | [dmg-acid2](https://github.com/mattcurrie/dmg-acid2), [cgb-acid2](https://github.com/mattcurrie/cgb-acid2) | Native expected image |
| GB/GBC reference | [SameBoy](https://github.com/LIJI32/SameBoy) | Selected state/output checkpoints under matching model |
| NES instructions | [65x02 SingleStepTests](https://github.com/SingleStepTests/65x02) | NES 2A03-compatible vectors; decimal arithmetic disabled |
| NES system | [NES test ROMs](https://github.com/christopherpow/nes-test-roms) | CPU, PPU, APU, interrupt, DMA, mapper test protocols |
| NES reference | [Mesen2](https://github.com/SourMesen/Mesen2) | Selected state/output checkpoints under matching region |

References run on host only. Verify automation/API availability before writing
adapters; pin versions. Do not assume either reference offers drop-in Rust API.
Acquire artifacts reproducibly with hashes and permitted distribution; tests
must not silently skip absent required fixtures or download during execution.

Use suite/model-specific pass conventions, not one guessed serial signature.
Distinguish instruction-only vectors from full-console timing tests. HALT,
STOP, interrupts, DMA, and GBC double-speed require explicit system tests.
Add small cartridge banking tests for every supported MBC/mapper, including
save RAM. Add deterministic APU register sequences covering each channel.

Compare independent audio at hardware event/channel level or with documented
signal metrics when resamplers differ. Never assert identical PCM from different
mixers without matching algorithms. Normalize reset/boot, palette, audio rate,
region, and input timing before cross-emulator output comparisons.

Gate: every required test passes; no new unexplained failures. Document supported
scope and remaining inaccuracies plainly. Fix inherited bugs separately, with
independent regression proving correction. A matching C port with failing required
console tests remains incomplete. Commercial-game screenshots alone are insufficient.

## 6. Rust library cleanup and standalone acceptance

Refactor one subsystem at a time, rerunning equivalence and independent tests.
Replace C runtime assumptions and global mutable state with explicit ownership.
Keep unsafe only where needed with documented invariant. Validate cartridge
lengths/bank offsets at boundaries; truncated/invalid images return errors rather
than reading outside storage. Fuzz those parsers and bank operations with bounded
execution; do not fuzz unbounded frame loops.

Core API needs only initialization/reset, cartridge access, buttons, bounded
execution, native video/audio collection, and cartridge RAM access. Test-only
state inspection may expose more. No speculative plugin system or shared CPU trait.
Core owns no panel, filesystem, timer service, thread, or executor.

Gate: each Rust crate executes without C emulation routines and passes required
host suites in debug/release. Native video and audio remain part of emulation;
Supren presentation does not. Document allocations, peak host buffers, unsafe
invariants, and remaining C-runtime/platform assumptions; no embedded RAM target
or ARM compatibility claimed yet. Keep host runner code outside the core API.
Report results for GB, GBC, and NES separately. Both libraries must pass standalone
gate before Supren emulator integration starts.

## 7. Later target preparation and integration checkpoint

After task 6, integrate core crates into the firmware. The GB library already
builds as `#![no_std]` for `thumbv8m.main-none-eabihf`; verify firmware callbacks,
panic-policy coverage, and host equivalence after integration. Library compile
success alone does not prove Rust safety, target execution, timing, or adequate
RAM.

Then inspect existing game rendering, audio, input, and storage interfaces
and write small integration tasks against those interfaces. Use existing Supren
render path. Measure RAM and RP2350 execution time before choosing optimizations.
Do not implement alternative emulator strip/DMA output, shrink caches, remove
features, or change scheduling as part of tasks 2-6.

## Completion record

For each task append: status, source/tool revisions, changed files, exact commands,
test totals (pass/fail/timeout), output artifact paths, and unresolved issues.
Durable evidence belongs in repository or reproducible output location; `/tmp`
alone is not retained evidence. Next task starts from this record, not chat history.

Task 1 implementation record (2026-10-21):

Original-to-final size comparison: clean export of RGB565 revision
`475218bdd3c31c575fa92383873b9d435b731561`, built with
`cargo xtask build-release`, versus current RGB444 firmware. Same installed
toolchain, release profile, and firmware features; baseline uses independent
build directory. These totals include image conversion, unlike intermediate
packed-buffer-only comparisons below. Values are bytes.

| Measurement | Original RGB565 | Current RGB444 | Change |
| --- | ---: | ---: | ---: |
| Menu artwork | 153,600 | 115,200 | -38,400 (25%) |
| Executable `.text` | 1,443,908 | 1,446,004 | +2,096 |
| Read-only `.rodata` | 4,542,228 | 4,503,208 | -39,020 |
| Initialized RAM `.data` | 248,504 | 248,632 | +128 |
| Zero-initialized RAM `.bss` | 135,720 | 128,024 | -7,696 |
| Flash-backed ELF load bytes | 6,240,176 | 6,203,380 | -36,796 |
| Application flash address span, including alignment | 6,241,320 | 6,204,456 | -36,864 (36 KiB) |
| UF2 file | 12,483,072 | 12,409,344 | -73,728 (72 KiB) |

Verified all menu pixels against original RGB565 bytes using top-four-bit
quantization. Current ELF contains exactly one complete 115,200-byte RGB444
image and no complete original RGB565 image. Intermediate packed-buffer-only
ELF already contains that converted asset, so its comparison cannot show image
saving again. UF2 uses 512-byte records for 256-byte payload blocks; its file
size is not the application flash payload size.

- PixelRow now stores 120 three-byte pairs (360 bytes). Two 240x32 DMA strips
  use 23,040 bytes total, saving 7,680 bytes. Renderer writes packed bytes
  directly. Follow-up completed native RGB444 scalar API, palettes, and math.
- `render-engine/src/color.rs` defines `Rgb444` (0RGB scalar, 4-bit channels)
  and `Palette16` (16 native 0RGB colors in 32 bytes). All production drawing types use
  `Rgb444`; RGB565 expansion/quantization adapters are removed.
- PICO-8/TIC-80 and Hot Wax display palettes use native RGB444 scalar entries.
  TIC-80's two expanded palette caches (64 bytes total) become one 32-byte palette;
  cartridge-visible RGB888 bytes remain for correct peek/poke behavior.
  UI blend tables shrink from 128 to 48 bytes. Ink interpolation, Snake
  gradients, fog, menu shading, and color helpers operate on native channels.
- Converted 129,915 generated scene color fields, verifying geometry unchanged.
  Rust/Python scene generators and host previews now emit/read RGB444 too.
  Checked Python RGB888 truncation across all byte levels and shading across
  all 4,096 native colors; generator sky/cloud defaults are native too.
- Compared with packed-buffer-only release: `.data` decreases 216 bytes, but
  section alignment absorbs reduction, leaving linked main RAM at 373.02 KiB.
  `.text` increases 7,544 bytes and `.rodata` increases 20 bytes. Pixel arrays
  remain 12-bit packed; individual colors and small palettes occupy u16 slots.
- Size investigation initially found 33,216 additional `.text` bytes with
  packed palettes. Direct native 0RGB palette loads recover 25,672 bytes of
  code for eight additional bytes per 16-color palette; no RGB565 conversion
  or pixel staging buffer is reintroduced. Linked `.data` grows only eight
  bytes compared with packed-palette native build. No compiler flags changed.
- Remaining growth includes changed LTO inlining outside palette decoding.
  For example, unchanged `postcard::de::from_bytes::<HardwareSettings>` grows
  from 3,074 to 4,406 bytes while helper calls decrease from 31 to 15.
  Display-task polling and other draw/protocol specializations also change.
  Baseline ELF is stripped, so matching other old function extents uses
  disassembly anchors; these are diagnostic estimates, not an exact full
  symbol-by-symbol accounting of remaining 7,544 bytes.
- Rejected packed-palette call-boundary changes: sharing color resolver alone
  removes 22,040 bytes, but a mixed host render workload showed slower drawing
  with the tested shared resolver variants. Sharing larger `fill_run` raised
  host median from 50,736 to 63,347 microseconds. These trials are reverted.
- Retained scalar RGB444 palette: same workload median 48,372 microseconds
  versus 50,736 before optimization (about 4.7% faster on this host). Seven
  samples of 1,500 mixed frames cover sprites, text, rectangles, clipping, and
  both palette banks; every variant produced checksum `33ec6489`.
  Reproduce current workload with
  `cargo test -p supren-games --release --test rgb444_render_bench -- --ignored --nocapture`.
  Host timing does not establish RP2350 speed; no debug probe was connected.
- Native build changed LTO decisions in Checkmate's animation path. Added
  explicit call boundary around board copy to prevent temporary storage from
  combining into an 8,512-byte frame; largest reported reservation is 7,936.
- Updated raw game/UI writers, blending, glyph drawing, blits, patch cache,
  owned/borrowed framebuffer targets, and host drawing fixtures. Glyph masks,
  console-indexed sprites, monochrome artwork, and depth buffers retain their
  own non-RGB565 formats.
- Converted menu artwork 153,600 -> 115,200 bytes and five Block Dude sprites
  512 -> 384 bytes each; independently checked against quantized HEAD assets.
- Removed lcd-async dependencies after replacing its RGB565 framebuffer adapter.
- ST7789V v1.2, section 8.8.41, page 102 specifies 4-line serial RGB444 and
  COLMOD 0x03: [datasheet](https://files.seeedstudio.com/wiki/Grove-1.2inch-ips-display/ST7789V_SPEC_V1.2.pdf).
  Pair order is RG/BR/GB. Full-width rows/strips always finish complete pairs;
  existing command drain and DMA ownership remain in place.
- Regression coverage includes exhaustive 4,096-color scalar/palette/packed
  round trips, neighbor nibble preservation, clipped fills, odd-size packed
  blits, source golden checksums, independent legacy Ink quantization oracle,
  full-frame versus strip comparisons, and dual-core versus single-core output.
- Device checks remain pending: exact module behavior, colors/text/games,
  partial redraws, tearing, and throughput. No device flash performed.

Software validation:

| Command | Result |
| --- | --- |
| `cargo xtask fmt` | Passed |
| `cargo xtask clippy` | Passed, both firmware feature sets and host crates |
| `cargo xtask test` | Passed; games 1,773, core 166, render 51 unit tests; existing ignored tests remain ignored |
| `cargo xtask build-release` | Passed; 373.02 KiB linked main RAM; largest explicit stack frame 7,936 bytes |
| `cargo xtask no-panic` | Passed, shipping and diagnostics proofs |
| `cargo xtask unused-deps` | Passed, 14 members / 15 builds |
| `cargo xtask check-licenses` | Passed |

Host test isolation: ordinary Drone City session draws use single-core path
under cfg(test), matching prepare(); dedicated dual-core test owns shared job
slot. Prevents concurrent host sessions from corrupting that test's offers.
Clippy also required equivalent match-guard form for existing ELRS FocusTrigger
branch in already-touched renderer file.

Next action at that preparation checkpoint: [GB card G2](emulators/gb.md), independent SM83
single-step vectors and instruction adapter review. G1 imported the standalone
mechanical Rust GB library. Preparation selected/pinned both cores and Walnut APU, preserved
licenses, added 33 independent fixtures and frozen C traces, and proved actual
C2Rust output builds/runs in debug/release. GB selected fixtures: 16/16 pass,
including clean ASan/UBSan and exact Rust replay. NES: 16/17 independent ROMs
pass; required SYA/SXA case fails, and mapper158 write-storm has undefined
behavior. [NES diagnosis cards N1/N2](emulators/nes.md) precede source repair
and NES import. Source defects remain failures, not skipped acceptance tests.

Instruction-level tracing, broader hardware tests, MBC/mapper acceptance, safe
per-instance APIs and full standalone completeness remain pending. Current
frame-based probes authorize bounded mechanical import, not subsystem cleanup
or whole-console correctness claims. Task 1 device validation stays separate.
