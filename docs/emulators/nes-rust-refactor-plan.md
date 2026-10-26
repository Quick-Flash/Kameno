<!-- This Source Code Form is subject to the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES idiomatic Rust refactor

## Objective and scope

Replace the translated implementation in `supren/crates/supren-nes` with
maintainable Rust while preserving emulation behavior, supported mappers, and
the existing firmware integration. This is an incremental migration of the
current core, not a replacement emulator or a new timing model. Performance is
measured separately from readability: accept equivalent machine code for a
useful cleanup, but investigate material execution-time or memory regressions.

The current public `Nes<H>` and `Host` API is the migration boundary. Keep
host and firmware on the same emulation algorithms. Preserve NTSC/PAL timing,
undocumented CPU instructions, mapper side effects, audio, battery persistence,
and resumable scanline execution. Keep frozen vendor sources and expected
results unchanged; report discovered behavioral defects separately.

The latest integration notes record roughly 30 FPS and a 31 ms frame span on
Punch-Out at 275 MHz, with audio underruns. The synthetic M33 baseline estimates
21.1–22.5 ms of work per frame. These are different workloads and measurements;
neither is a substitute for a new comparison on the same ROM and build.

## Target shape

- `Nes<H>` coordinates owned `Cpu`, `Ppu`, `Apu`, cartridge/mapper state,
  timing, and the host. Components have named fields and explicit interfaces.
- Registers use integer-backed newtypes and named masks/accessors where they
  improve meaning. Arithmetic explicitly uses wrapping operations where NES
  hardware wraps. Do not model hardware registers using Rust memory layout.
- Ordinary execution uses safe methods and references to disjoint state.
  Split borrows by subsystem instead of handing every helper mutable access
  to the entire machine. Establish the CPU/bus borrowing shape with a small
  vertical slice before converting all instructions.
- Mapper variants own their registers. Use explicit dispatch appropriate to
  the supported variants; measure enum size and generated dispatch before
  choosing it over the current table. Avoid a generic type per mapper that
  duplicates the complete CPU/PPU/APU implementation.
- Unsafe code is confined to documented in-place initialization, firmware
  overlay/call boundaries, and any measured storage access that needs it.
  Every retained unsafe operation has a local validity and aliasing invariant.
- No new heap allocations, heapless collections, full framebuffer, or second
  ROM/cache allocation. Keep existing strip output and shared session storage.

## 0. Establish the comparison and migration inventory

Record current commands, ROM identities, feature sets, output/state digests,
M33 counts, final firmware code size, session size, and available stack evidence.
Run existing CPU-vector, core, mapper, cached/direct, and strip-integration
checks to establish which pass on the starting revision. Record existing
failures explicitly rather than making the refactor responsible for guessing
their origin.

Inventory translated exports, extern declarations, unions/bitfields, raw
pointer ownership, and callers of legacy loading/state APIs. Distinguish
shipping mapper paths from additional host mappers. Existing historical design
notes contain superseded hazards; use current source and ELF as evidence.

Deliverable: reproducible baseline and a dependency map identifying which
legacy APIs can be removed and which require migration.

## 1. Replace translated register and state representations

Start with CPU status flags and controller state. Introduce named Rust types,
centralize negative/zero flag updates, and replace C integer promotion chains
with explicit `u8`/`u16` operations. Preserve status push/pull semantics and
controller serial behavior exactly. Then replace PPU register/scroll unions
and APU register bitfields in separate changes.

Update all affected mapper and test consumers together. Leave raw-pointer
execution plumbing temporarily in place where required; do not manufacture
overlapping mutable references to make signatures look safe. Avoid retaining
two writable representations of the same register.

Gate: CPU vectors, register/controller edge cases, and existing frame/audio/
state traces. Measure size/alignment changes on target as well as host.

## 2. Convert CPU execution into safe Rust

Implement a small instruction/addressing-mode slice with split CPU and bus
borrows, then migrate the remaining instructions in reviewable groups. Replace
unnecessary C ABI declarations with ordinary module calls. Use named helpers
for addressing, stack operations, flags, and bus-visible read/modify/write
sequences. Preserve cycle accounting, interrupt priority, dummy accesses,
page-cross behavior, DMA, and undocumented instructions.

Retain the existing dispatch initially. Compare a Rust `match` or other dispatch
change as a separate performance experiment after the behavior-preserving
conversion; do not assume that replacing a table improves target execution.

Gate: full existing CPU vectors and independent CPU ROMs, bus access-order
tests, DMA/interrupt tests, and complete-machine digests. Compare target counts
and hot-code size after each major group, not just host throughput.

## 3. Make cartridge and mapper ownership explicit

Replace nullable pointers and callback-presence combinations with explicit
storage/banking state. Migrate mapper 0 first, then firmware mappers 1/2/3/4/7/9,
then the remaining host mapper implementations in bounded groups. Keep every
currently supported mapper available throughout migration using a narrow,
temporary adapter where needed; both environments use the same converted
implementation for a shared mapper.

Represent banks as offsets into host storage where appropriate. Keep latch,
IRQ, write-protection, trainer, and battery behavior explicit. Remove legacy
allocation/free ownership flags only after their last caller is migrated.

Optimize byte access separately: test whether static host dispatch or a
resident-bank/page view reduces per-byte callback cost. Any borrowed cache
view needs a precise eviction lifetime and invalidation rule; never retain a
pointer into a slot across an operation that can replace it. Preserve mapper
read side effects and required synchronous SD miss behavior.

Gate: mapper regressions, all existing cached/direct ROM comparisons, battery
round trips, two-instance independence, and real firmware overlay disassembly.

## 4. Convert the PPU and scanline renderer

Give register, scroll, nametable, OAM, tile, and sprite state meaningful types.
Replace pointer arithmetic with bounded arrays/slices and split state borrows.
Convert register access first, then background tiles, sprite evaluation and
composition, and finally scanline orchestration. Keep the current scanline
approximation and exact CPU/APU/mapper ordering.

Preserve the single working scanline, native palette indices, PPUMASK effects,
MMC2 latch ordering, and strip callback lifetime. Treat tile decoding/caching
or larger batching as separate measured optimizations with invalidation tests.

Gate: existing visual/frame digests, mapper latch cases, strip/direct equality,
and NTSC/PAL state traces. Measure target time and code growth for hot helpers.

## 5. Convert the APU

Use named channel state and register types for pulse, triangle, noise, DMC,
and supported expansion audio. Migrate register access and channel stepping
separately from mixing. Preserve integer widths, wrapping, frame sequencing,
IRQ behavior, DMC bus reads, sample counts, and sample values.

Gate: audio digests and existing APU ROMs, DMC/IRQ regressions, NTSC/PAL sample
counts, and the existing long-duration producer/DAC ring simulation. Continue
to distinguish host audio correctness from device underruns at low FPS.

## 6. Finish orchestration and remove compatibility scaffolding

Move lifecycle, reset, timing, and scanline orchestration onto the owned Rust
types. Remove duplicate aliases, unused translated exports, opaque FILE stubs,
unnecessary `extern "C"` declarations, generated bitfields, and obsolete
loader/state paths after migrating or removing their callers deliberately.
Remove `c2rust-bitfields` and `extern_types` when no longer needed. Replace
crate-wide lint allowances with clean code or narrow, justified exceptions.

Rename modules as their migrations finish rather than doing one large rename
at the start. Update diagnostic symbol grouping and RAM-function placement
alongside renamed functions. Keep battery persistence as the public save API.

Gate: allocation-free in-place firmware initialization, failure/drop paths,
two instances, no_std linkage, selected-mapper and mapper-all builds, and all
existing emulator regressions.

## Validation and acceptance

Each change should convert one coherent piece, use the existing relevant
tests, and add tests only for uncovered semantics or newly introduced ownership
boundaries. Compare traces against the baseline; do not regenerate expected
outputs to conceal differences. A discovered accuracy fix gets its own change
and explicit revised expectation.

Use `cargo test -p supren-nes --lib`, applicable existing emulator xtasks,
targeted games integration tests, and `cargo xtask nes-m33-bench` as appropriate.
Build the optimized host runner with `cargo xtask nes-build-reference`.
For a stable comparison while source edits continue, preserve its executable
and the target ELF, then use `cargo xtask nes-m33-bench --elf <saved-elf>
--candidate <saved-runner>`. The report records both the ELF hash and whether
the build was skipped. Default M33 invocation still builds the current source.
Run firmware builds through xtask. At subsystem milestones run broader tests,
lint, dependency, license, and panic-policy checks. The current core does not
automatically become panic-policy checked because it was rewritten: audit
`panic-policy.toml` and make any coverage expansion an explicit work item.
Follow checked-path annotation requirements for integration changes.

Preserve SRAM code overlays and the opaque shared-call boundaries that prevent
cross-image veneers. Inspect the final shipping and diagnostics ELFs, including
lookup data and compiler-generated helpers. The integration record reports NES
hot code at 39,926 bytes against a 40,000-byte cap; measure current output and
resolve any required budget change explicitly rather than silently exceeding it.
Check full session RAM and stack effects, not only component `size_of` values.

Final acceptance requires the full repository checks, with any pre-existing
failures clearly recorded, plus matched device runs for the same ROMs, inputs,
clock, and diagnostics settings. Report FPS, frame-time distribution, deadline
misses, cache I/O, and audio health. An idiomatic core is complete when the
translated scaffolding is gone and behavior is preserved; smooth native-rate
play remains a separate measured performance goal.

## First implementation slice

Complete stage 0, then convert CPU status storage/accessors and negative/zero
updates across the CPU and their consumers. Keep instruction dispatch, bus
callbacks, timing, and overlay boundaries unchanged. This establishes the
register conventions and comparison process before the ownership migration.

## Delegated execution and model routing

Executing this plan authorizes subagents and model overrides for the bounded
tasks below. The lead owns architecture, integration, acceptance, and the
progress ledger. Workers implement task cards; they do not redefine scope or
accept their own results. Model names below are available-session defaults,
not a price guarantee. Check available models at run start and record the
actual mapping. If a tier is unavailable, use an available suitable model and
record the fallback; do not change user configuration to enable one.

| Tier | Default model | Appropriate work |
| --- | --- | --- |
| Small bounded worker | `gpt-6-luna`, medium reasoning | Source inventory, baseline command execution, mechanical conversions following an accepted pattern, simple mapper conversions, documentation and lint cleanup |
| Implementation worker | `gpt-6.1-sol`, high reasoning | CPU instruction groups, component migrations with established interfaces, mapper groups, regression diagnosis |
| Architecture/review | Lead session model; `gpt-6-astra` high reasoning for difficult bounded reviews | Borrowing and ownership design, unsafe invariants, cache lifetime changes, interrupt/timing coupling, overlay faults, unresolved semantic differences |

Use the least expensive suitable available tier, accounting for retries and
review cost. Do not send all implementation to the strongest model or all
emulator semantics to the smallest one. Escalate a task after two unsuccessful
bounded attempts, or immediately when its interface/invariant is unclear.
Do not repeatedly rerun expensive suites while the same known failure remains.

### Work queue and dependencies

| Card | Work and prerequisite | Routing and acceptance owner |
| --- | --- | --- |
| R0a | Inventory APIs, generated constructs, callers, feature coverage; no prerequisite | Small worker; lead verifies source conclusions |
| R0b | Capture existing tests, benchmark artifacts and build/memory evidence; no prerequisite | Small worker; lead checks baseline failures and provenance |
| R1a | Design and convert CPU status/controller representation; R0 | Lead specifies representation; implementation worker converts; lead reviews |
| R1b | PPU register representations; R1a conventions | Implementation worker; lead reviews bit/scroll semantics |
| R1c | APU register representations; R1a conventions | Implementation worker; lead reviews integer semantics |
| R2a | Prove CPU/bus split-borrow design with a small instruction slice; R1a | Lead implements or assigns architecture tier; lead accepts before fan-out |
| R2b | Convert remaining instructions in groups; R2a | Implementation worker; small worker only for demonstrated repetitive patterns |
| R3a | Design mapper/storage ownership and convert mapper 0; R0 and stable CPU/bus interface | Lead/architecture tier establishes contract |
| R3b | Convert firmware mappers then host mappers in separate groups; R3a | Small worker for simple bank-switch mappers; implementation worker for latch/IRQ/audio mappers; lead accepts |
| R3c | Experiment with reducing cartridge read dispatch; R3a and matched baseline | Implementation worker; architecture review of cache lifetimes; lead accepts measured result |
| R4 | PPU register access, tiles, sprites, orchestration as separate cards; R1b and stable bus/mapper interface | Implementation worker; architecture review of timing/latches |
| R5 | APU channels, DMC and mixing as separate cards; R1c and stable bus interface | Implementation worker; architecture review of DMC/IRQ coupling |
| R6 | Lifecycle conversion and legacy removal; R2–R5 complete | Lead handles ownership changes; small worker handles approved cleanup |
| R7 | Final regressions, ELF/memory audit and matched device evidence; R6 | Small worker collects evidence; lead resolves and accepts results |

These cards refine the stages above; they do not require converting every PPU
or APU register before CPU work starts. Reassess dependencies against the
actual code before scheduling each card.

### Safe concurrency and handoffs

Use at most three workers plus the lead, subject to session limits. Start
with parallel read-only inventory and baseline collection. Parallelize edits
only when file ownership and interfaces are disjoint. Shared `nes.rs`, CPU,
mapper interfaces, manifests, linker sections, and diagnostic wiring each
have one writer at a time. The lead serializes common-type changes before
dispatching their consumers. A worker must not revert another worker's work.

Run one firmware build/link or benchmark producer at a time when they share
output paths. Integrate and validate a coherent card before assigning dependent
work. Use isolated worktrees only when they actually reduce interference and
the session permits their creation.

Each assignment includes:

- Card ID, exact objective, prerequisite revision/state, and owned files.
- Accepted type/interface pattern, behavior invariants, and forbidden changes.
- Required focused checks and artifact paths; baseline failures to distinguish.
- Completion report: changed files, actual model, commands and exit statuses,
  evidence locations, performance/size changes if measured, remaining risks.

Give workers a concise self-contained handoff rather than the full conversation
when possible. The lead reads each diff and checks evidence before marking
the card accepted. Unsafe, timing, cache, and overlay changes require explicit
lead review even if all tests pass. Additional independent review is warranted
for those changes; routine renames do not require a second expensive agent.

### Durable progress and completion

At execution start create `docs/emulators/nes-rust-refactor-progress.md` with
the starting revision, model mapping, baseline failures, and a card table.
Track pending/in-progress/review/accepted/blocked states, dependencies, files,
actual checks, artifact paths and next action. Update it after each accepted
card and before a context handoff. Keep detailed logs in `target/` and summarize
their provenance in the ledger. Record model/usage data only when exposed by
the tools; do not invent cost or token totals.

Continue through accepted cards without requesting routine approval between
stages. Follow actual environment permission boundaries. Hardware validation
requires an available device and authorization to flash/control it; prepare
host artifacts and complete independent work while that evidence is unavailable.
Do not label unavailable device checks as passed, silently waive failing gates,
or mark the entire goal complete with required cards outstanding. If progress
requires user input, state the exact missing dependency and the remaining work.

### Ready-to-run goal

> Complete the NES idiomatic Rust refactor in
> `docs/emulators/nes-rust-refactor-plan.md`, including its delegated execution
> policy and validation gates. You are authorized to delegate bounded tasks
> to subagents, select the specified model tiers with available-model fallbacks,
> and integrate their work. Prefer cheaper models for well-specified mechanical
> work; retain architecture, unsafe/timing review, and final acceptance with the
> lead. Establish the baseline, maintain the progress ledger, and execute all
> stages rather than stopping after the first cleanup. Preserve supported
> behavior, mapper coverage, audio, no_std/in-place ownership, RAM limits, strip
> rendering, and overlay safety. Measure performance and memory as prescribed;
> do not claim that readability alone improves FPS or weaken tests to finish.
> Continue autonomously through routine implementation decisions and checks.
> Do not flash hardware without authorization in the active session. Finish
> with reviewed code, updated documentation, validation evidence, and a clear
> account of performance and any externally blocked checks. Mark the goal
> complete only when its required acceptance gates are satisfied.
