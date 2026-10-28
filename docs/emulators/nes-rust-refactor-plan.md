<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES idiomatic Rust migration plan

Status: planning, revised 2026-10-28. This plan supersedes the zero-raw-pointer
objective in [nes-pointer-cleanup.md](nes-pointer-cleanup.md) and the previous
version of this plan. Historical progress remains evidence of individual
changes, not acceptance of the current implementation or these new stages.
This revision authorizes planning only; implementation starts separately.

## Objective and constraints

Make `supren/crates/supren-nes` an ordinary, maintainable Rust emulator:
cohesive components, meaningful types, explicit ownership, small interfaces,
safe execution, and readable hardware logic. Reduce unsafe by expressing its
invariants in types and borrowing. Pointer counts are inventory data, never an
acceptance target. A documented low-level boundary may retain unsafe when
removing it would worsen execution time, memory use, or ownership clarity.

Preserve supported mappers, NTSC/PAL timing, undocumented CPU instructions,
bus access order, IRQ/DMA behavior, MMC2 latches, audio samples, battery data,
and resumable scanline/strip output. Preserve hardware wrapping explicitly.
Accuracy fixes and algorithm/dispatch optimizations get separate changes and
evidence; keep frozen reference sources and expected outputs unchanged.

No new firmware heap allocation, heapless collections, full framebuffer,
duplicate ROM/cache, or large construction temporaries. Respect current RAM,
stack, code-placement, and panic-policy constraints. No speed regression is
accepted for readability. Do not trade asynchronous overlap or RAM execution
away to improve an unsafe count. Firmware linkage attributes and shared arena
boundaries remain legitimate low-level concerns.

## Starting evidence and unresolved risks

Current source already contains typed register wrappers, borrowed bus hosts,
bank offsets/enums, inline mapper state, and owned host ROM data. Build on
those changes. Confirm actual source before scheduling each stage; old plans
still describe pointers and unions already removed.

The pointer ledger records moving NES code to XIP Flash, removing the core-1
packer in favor of synchronous packing, and reducing function-level profiling.
It records successful debug linkage but no matched device performance for
those architectural changes. These are unresolved baseline risks. Capture the
current tree and compare against preserved earlier artifacts before claiming
performance preservation. Investigate restoration of overlap, RAM placement,
or diagnostic detail when measurements show a loss; pointer-free source does
not justify accepting a slowdown. Historical FPS and instruction totals are
context only, not current acceptance evidence.

## Target design

- `Nes<H>` orchestrates `Cpu`, `Ppu`, `Apu`, `Cartridge`, `Mapper`, and timing.
  Each component owns canonical state; avoid shadow representations.
- Methods receive the state they need. CPU execution borrows CPU separately
  from its bus; mapper operations receive mapper registers and a narrow view
  of banking, IRQ, or audio state. Avoid pervasive `&mut NesContext` arguments.
- Hardware register wrappers expose masks and bit operations. Use small enums
  for meaningful modes and newtypes for address/bank domains that prevent real
  mistakes. Keep cheap primitives inside tight arithmetic where clearer.
- Mapper modules own named registers and safe operations. Preserve current
  dispatch initially. Compare enum, table, or trait dispatch only in a separate
  measured experiment; avoid cloning CPU/PPU/APU code for every mapper.
- Initialization and lifecycle use explicit valid values and owned storage.
  Ordinary reset, stepping, rendering, and mapper logic are safe Rust.
- No C translation residue: anonymous wrapper fields, redundant casts,
  integer promotion chains, unused `mut`, empty matches, duplicate prefixes,
  or broad lint suppression. Retain intentional layout only with a reason.

## Stages and acceptance

Complete each stage in coherent, reviewable batches. Record accepted work and
remaining gates in [nes-rust-refactor-progress.md](nes-rust-refactor-progress.md).
Existing R0-R7 records remain historical; new work uses I0-I8 identifiers.

### I0: Freeze current behavior, performance, and architecture

Record starting commit plus dirty-tree patch/snapshot, toolchain, feature sets,
ROM/input identities, runner/ELF hashes, and exact commands. Preserve baseline
artifacts outside mutable build outputs. Inventory callers, component sizes,
unsafe operations/contracts, lint allowances, and ownership boundaries.

Run existing relevant core, vector, mapper, ROM, audio, and games integration
checks. Record failures individually. Capture M33 instruction/state results,
shipping and diagnostics code sections, session RAM, and stack evidence.
Compare matched device workloads for unresolved XIP/packing changes when
hardware is available and device actions are authorized in that session.

Deliverable: reproducible comparison, known-failure list, remaining performance
risks, and dependency map. No historical count becomes a fresh baseline by
copying it into this document.

### I1: Remove translation residue and name actual concepts

Clean representative CPU, PPU, APU, and mapper modules in separate batches.
Replace redundant callback casts with direct assignments; omit explicit `()`
returns; remove unused parameters/locals, empty matches, and needless `mut`.
Use expression returns, ordinary booleans, and explicit wrapping arithmetic
where hardware requires it. Preserve truncation, signedness, and bus effects.

Name anonymous PPU containers and mapper registers by purpose. Rename types
and fields incrementally (`nes_cpu` to `Cpu`, for example); update diagnostics,
callers, and placement rules in the same batch. Narrow crate-wide lint allows
as migrated modules become clean. Do not rewrite arithmetic solely for style.

Gate: relevant existing checks, unchanged behavior, and codegen inspection for
hot rewrites. Naming-only batches need no invented behavioral tests.

### I2: Make ordinary functions and callbacks safe

Audit leaves such as palette generation and PRG slice access, then propagate
safe signatures through mapper loaders, callbacks, CPU/PPU/APU, and orchestration.
An unsafe signature needs an actual caller-enforced memory-safety precondition;
recursive mutation through exclusive references alone does not supply one.

Use safe callback types when implementations uphold safety for every input
allowed by their signature. Where a callback needs a bounded bank or initialized
state, express that requirement in its argument/owner type. Use `if let` for
optional hooks instead of presence tests followed by `expect`. Preserve callback
order and optional-hook semantics; callbacks remain table-dispatched initially.

Gate: no hidden unsafe contract moved behind a safe wrapper. Retained operations
have local validity/aliasing explanations. Signature-only cleanup should retain
machine code; compare target output where hot call boundaries change.

### I3: Establish component ownership with one CPU/bus slice

Separate CPU registers/execution state from bus-visible RAM, PPU/APU, cartridge,
and mapper services. Prototype one load/store instruction, a read/modify/write
instruction, and an interrupt/DMA interaction through disjoint borrows.

Choose the smallest bus interface that preserves exact ordered accesses and
existing host cache behavior. Do not introduce per-byte `RefCell` borrowing,
dynamic dispatch, allocations, or state extraction/reinsertion as a borrow
workaround. Existing host interior mutability remains an audited boundary.

Gate: access-order/vector coverage and equivalent target cost before migrating
remaining instructions in groups. Keep opcode dispatch and cycle model stable.

### I4: Give cartridge and mapper state coherent APIs

Consolidate cartridge metadata, writable storage, bank mappings, mirroring,
battery state, and mapper registers under explicit owners. Migrate mapper 0,
then firmware mappers 1/2/3/4/7/9, then remaining host mappers in bounded groups.
Keep all currently supported variants buildable throughout migration.

Replace C status codes with `Result<(), BankError>` where failure is real;
use `()` where operation cannot fail, and `Option` for meaningful absence.
Use exact-size pages and named bank slots to make bounds structural. Scope
cache views to their eviction lifetime. Remove obsolete ownership flags and
loader adapters only after their final caller is migrated.

Gate: bank switching, bus conflicts, latch/IRQ/protection semantics, battery
round trips, cached/direct parity, two-instance independence, and target cost.
Measure mapper-state layout before adopting any tagged aggregate.

### I5: Make PPU and APU state readable and interfaces narrow

PPU batches: registers/scroll, nametables/banks, background tiles, sprites,
then scanline orchestration. Use named state and array APIs; fixed-size rows,
chunks, zipped iteration, and split borrows replace manual index plumbing where
codegen stays equivalent. Preserve mapper fetch order and scanline approximation.

APU batches: channel/register state, frame/channel stepping, DMC/bus access,
then expansion chips and mixing. Keep canonical integer widths, sample values,
IRQ ordering, and sample counts. Narrow helpers to channel or expansion state.
Do not add new caches, batching, or timing algorithms in these conversions.

Gate: existing video/audio/state traces, NTSC/PAL, mapper latch and DMC/IRQ
cases, strip/direct equality, target instructions, and memory measurements.

### I6: Replace zeroed construction and simplify lifecycle

Introduce explicit constructors/defaults for valid component states, including
mapper callbacks and enums. Preserve field-wise or equivalent in-place setup
for large state. Inspect target stack/codegen before accepting constructors;
`Default` alone does not guarantee cheap construction.

Audit `NesStorage` reinitialization, partial failure, cleanup, and exactly-once
drop. Return ordinary references where pinning protects no invariant; migrate
callers together and retain actual address/lifetime guarantees of shared storage.
Keep narrowly documented `MaybeUninit` initialization/destruction where needed.

Gate: meaningful failure/reinitialization/drop tests, two instances, no new
allocation, and measured target stack/session size.

### I7: Finish module/API migration and retire compatibility code

Move finished components into focused modules; separate emulator state from
host runners, diagnostics, cartridge parsing, and output adapters. Reduce public
internals once callers use intentional APIs. Remove translated aliases, obsolete
loaders, redundant reborrows, unnecessary layout constraints, and stale docs.
Finish narrowing lint allowances; each remaining allowance needs a concrete use.
Keep shared arena/linker machinery isolated in integration modules.

Gate: firmware-selected features and mapper-all, host tooling and games callers,
no_std linkage, coherent public API, and reviewed remaining unsafe inventory.

### I8: Final behavior and performance acceptance

Run full repository checks and compare final artifacts to I0 plus any unresolved
pre-pointer-cleanup performance baseline. Document pre-existing failures rather
than silently waiving them. Final acceptance includes matched device evidence;
unavailable hardware leaves that gate pending, while independent work continues.

Completion means named owned components, narrow interfaces, safe ordinary
execution, explicit construction/lifecycle, translated scaffolding removed, and
preserved behavior, speed, RAM, stack, and supported features. No pointer-count
or unsafe-count target substitutes for those requirements.

## Measurement rules and execution record

Use existing commands from current xtask/harness documentation. Core entry
points include `cargo test -p supren-nes --lib`, `cargo xtask nes-build-reference`,
and `cargo xtask nes-m33-bench`. The M33 tool supports preserved artifacts via
`--elf <saved-elf> --candidate <saved-runner>`; confirm current CLI before use.
Run firmware builds through `cargo xtask`. At milestones include relevant games
checks, release linkage, formatting, Clippy, unused dependencies, licenses, and
panic-policy checks. Expand panic-policy coverage only as an explicit work item.

Compare matching toolchain, optimization/features, ROMs/inputs, frame windows,
clock, cache setup, and diagnostics. M33 instruction counts measure synthetic
work; they do not measure Flash contention, SD misses, or lost core overlap.
Hot-path changes need target assembly or counts; bus, placement, scheduling, or
cache changes need matched device evidence. Record code/RAM/stack deltas even
when execution time is unchanged. No arbitrary slowdown allowance: investigate
repeatable regressions; acceptance needs unchanged or better cost within stated
measurement uncertainty. Rework or defer changes that fail this gate.

Device reports include core/display/frame timings and distributions, FPS,
deadline misses, audio dry/overflow counters, SD errors, and cache activity.
Behavioral traces include video, audio, and state; never regenerate expectations
merely to pass. Add tests for uncovered semantics and ownership boundaries,
using existing tests for mechanical cleanup.

For each batch record stage, files, baseline provenance, checks/results,
performance and memory deltas, unresolved risks, and next action. Preserve
historical evidence; supersede stale status explicitly. Shared component/API
changes have one writer. This document sets no model-routing or delegation
policy; follow active session instructions. Hardware flashing/control needs
active-session authorization. Continue routine implementation decisions without
stage-by-stage approval when execution is requested.

First implementation batch: I0 inventory/baseline, then I1 callback assignment
and empty-match cleanup plus I2 safe leaf helpers. Establish component borrowing
in I3 before broad CPU or mapper architectural migration.

Bounded starter tasks: [Luna mapper-registration goals](nes-luna-starter-goal.md)
split mechanical I1 work into four single-file edits and one combined validation
task, without accepting broader I0/I8 gates.

Larger execution batches: [NES implementation goals N1-N6](nes-idiomatic-goals.md).
