<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES larger implementation goals

These goals implement substantial batches from
[the idiomatic Rust plan](nes-rust-refactor-plan.md). Each is a separate goal,
with source changes, validation, artifacts, and a progress entry. They replace
single-mapper starter tasks as the next unit of work. Start with N1. N1 suits
Luna; subsystem ownership and unsafe audits merit a stronger coding model.
No delegation or model switching is implied by this document.

## Shared execution rules

Read AGENTS.md, current source, and the migration plan. Preserve dirty-tree
changes. Before editing, save real starting copies/diffs and command results
under `target/emulators/nes-idiomatic/<goal-id>/`. Record revision, toolchain,
features, artifact hashes, and existing failures. Never manufacture a baseline
by reversing intended edits after implementation.

Implement the whole named batch, update affected callers, and stop at its
boundary. Avoid unrelated fixes, generic cleanup across other emulators, and
algorithm/accuracy changes. Preserve feature coverage, arithmetic widths,
wrapping, callback and bus order, cycle/sample counts, battery semantics,
no_std, allocation-free firmware setup, strip output, and shared memory limits.
Do not remove unsafe attributes used for code placement. A retained low-level
unsafe boundary needs its actual contract; unsafe counts are not a target.

Baseline and final checks:

- `cargo test -p supren-nes --lib`
- `cargo test -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7,mapper9 --lib`
- `cargo check -p supren-nes --all-features --all-targets`
- `cargo check -p supren-games --all-targets`
- Focused formatting and `git diff --check` for edited files.

Add tests only for uncovered behavior, invalid-state handling, or ownership
boundaries; reuse existing tests for mechanical changes. Run relevant existing
ROM/vector/audio/integration harnesses for runtime changes. Save logs with real
exit codes. Never regenerate reference output merely to pass.

Measure component layout where types change. Hot-path representation, dispatch,
or borrow changes require before/after M33 artifacts through
`cargo xtask nes-m33-bench`; preserve runner and ELF provenance. Firmware builds
go through `cargo xtask`. Changes affecting bus/cache access, placement, or
scheduling additionally require matched device evidence before performance
acceptance. Device actions need session authorization; complete independent
work while unavailable and record that gate pending. Reject repeatable speed,
RAM, or stack regressions introduced by the batch. Existing unmeasured XIP and
synchronous-packing changes remain separate inherited risks. Pure naming/cast
cleanup must leave runtime operations intact; do not claim measured speed parity
without measurements.

Append evidence, remaining gates, and exact next action to
`nes-rust-refactor-progress.md`. Report code completion separately from any
pending target/device acceptance. Do not mark full I0-I8 migration complete.

## N1: Clean translated boilerplate across every mapper

Scope: `supren-nes/src/nes_mapper/*.rs` and registration code in
`nes_mapper.rs`. Complete the mechanical pass across the entire mapper set.

Replace redundant callback function/Option casts with direct assignments.
Remove needless parameter/local `mut`, prefix genuinely unused callback
parameters, remove explicit unit return types and redundant reference reborrows,
and use expression returns where conversion cannot change control flow.
Preserve callback signatures, names, table entries, arithmetic/casts that alter
values, loader results, attributes, and registration order. Do not redesign
mapper dispatch or silently remove unsupported/dead-looking mapper modules.
Narrow relevant lint allowances only after proving their modules clean; keep
crate-wide allowances needed by untouched code. Completion includes an inventory
of intentionally retained cases; source search alone cannot prove correctness.

```text
/goal Implement N1 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Clean translated callback and unused-binding boilerplate across every NES mapper, validate default and selected-mapper builds/tests, record evidence, and stop after N1.
```

## N2: Replace anonymous PPU mapping wrappers with named state

Scope: PPU mapping types in `nes.rs`, PPU access/rendering, mapper consumers,
and their tests/diagnostics. Replace `C2RustUnnamed_27`, `C2RustUnnamed_28`,
and `c2rust_unnamed_7.c2rust_unnamed` with one coherent named bank-map state.
Use purpose-based fields for pattern and nametable mappings and update every
caller. Remove obsolete wrapper types without retaining duplicate writable
state or permanent legacy aliases. Preserve exact mapping variants and offset
semantics, including delegated host banks, mapper 5 nametables, MMC2 latches,
mirroring, and CHR RAM writes. Do not redesign registers or render algorithms.
Capture before/after PPU/mapping layout and target output; prove wrapper removal
does not grow state or alter execution. Finish with zero old wrapper references.

```text
/goal Implement N2 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Replace anonymous PPU bank-map wrappers with named canonical state across core, mappers, and tests. Preserve layout/behavior/performance, record evidence, and stop after N2.
```

## N3: Make the complete PRG/CHR bank helper layer safe

Scope: seven bank loading/wrapping helpers in `nes_mapper.rs` plus
`nes_prg_bank_slice`/`nes_prg_bank_byte` in `nes_cpu.rs`, their callers, and
focused tests. Audit actual safety preconditions, make helpers safe where no
caller memory-safety contract is required, and remove newly redundant unsafe
call blocks. Express bank/page bounds through exact-size types, chunk iteration,
or narrow validated indices when needed; preserve existing invalid-input
behavior and bank normalization. Keep return codes and dispatch stable in this
batch. Do not make functions safe by burying old unsafe calls in wrappers.
Do not pull `nes_load_mapper` lifecycle or every callback into this goal.
Test uncovered edge destinations and zero/last bank cases as appropriate.
Complete the layer and consumers with no new hot-path checks or speed cost;
retain documented unsafe only where a measured boundary truly requires it.

```text
/goal Implement N3 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Convert PRG/CHR bank helpers and PRG accessors into audited idiomatic safe APIs, migrate consumers, verify mapping semantics and target cost, record evidence, and stop after N3.
```

## N4: Make initialization and storage lifecycle explicit

Scope: `instance.rs`, core/component construction in `nes.rs`, mapper reset
construction in `nes_mapper.rs`, and required component defaults/callers.
Replace whole-state `mem::zeroed()` assumptions with explicit valid initial
states. Reuse valid existing defaults; give enums and absent callbacks intentional
values. Preserve in-place construction of large state and inspect target stack
and codegen before accepting ordinary constructors. Avoid duplicated zeroed
representations or extra copies. Keep a minimal documented initialization
boundary when required to preserve firmware cost.

Audit `NesStorage::initialize` when already initialized, failure after partial
setup, mapper deinit, caller-owned host lifetime, and exactly-once cleanup.
Choose explicit lifecycle behavior that existing callers can honor, and cover
it with meaningful drop/failure/reinitialization tests. Remove pin-shaped APIs
only if no address invariant requires them and migrate callers together.
Completion includes validated construction/drop paths and a clear accounting
of remaining unsafe; it must not claim arbitrary initialization is safe.

```text
/goal Implement N4 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Replace implicit zero-state construction with explicit valid component initialization and make NES storage failure/reinitialization/drop behavior reliable. Preserve in-place cost, validate ownership and target memory, record evidence, and stop after N4.
```

## N5: Separate CPU execution state from bus access

Scope: CPU execution/addressing helpers, narrowly required bus/component
interfaces, and CPU tests. Establish disjoint CPU/bus borrows through a small
load/store, read-modify-write, and interrupt/DMA slice, then migrate remaining
instructions in coherent groups using the proven interface. Complete the CPU
conversion within this goal. Ordinary instruction helpers should operate on
CPU state and explicit bus services rather than mutable whole-machine state.
Preserve the current opcode dispatch, exact dummy reads/writes, interrupt
priority, page crossings, undocumented instructions, and cycle accounting.
Avoid new per-byte dynamic dispatch or RefCell overhead, allocation, state copies,
and generic per-mapper duplication. Keep the existing test-bus hooks meaningful.
Run the existing full CPU-vector harness documented in nes-6502-vectors.md,
bus/DMA tests, and machine traces in addition to shared checks. Compare target
cost at the initial slice before extending an interface that might regress.

```text
/goal Implement N5 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Complete CPU execution migration to disjoint CPU/bus interfaces using a measured vertical slice first, preserve every bus/cycle effect, run full vector and machine regressions, record evidence, and stop after N5.
```

## N6: Give APU channels and expansion chips narrow interfaces

Scope: `nes_apu.rs`, APU state in `nes.rs`, and necessary mapper/CPU audio
consumers. Move channel-specific logic onto coherent named channel/chip state.
Replace whole-machine arguments in envelope, sweep, sequencing, and synthesis
helpers with actual state and timing inputs. Keep DMC bus reads/IRQ publication
at explicit orchestration boundaries. Expansion chip helpers receive their
own state and outputs without unrelated machine access. Remove redundant
unsafe signatures where the resulting operations are safe; preserve actual
low-level contracts. Keep integer widths, sample values/counts, mixing order,
PAL/NTSC clocks, DMC ordering, and mapper audio register semantics. Preserve
current struct layout unless measured evidence supports a change. Complete
native channel and expansion-chip interface conversions, without new audio
algorithms or moving synthesis between cores. Validate existing audio/state
traces and DMC/IRQ tests plus before/after APU target cost.

```text
/goal Implement N6 in docs/emulators/nes-idiomatic-goals.md under its shared rules. Refactor NES APU channels and expansion chips to coherent owned state and narrow safe helper interfaces, preserve audio/bus behavior and speed, validate traces and target cost, record evidence, and stop after N6.
```

N1-N3 can precede lifecycle or execution architecture work. N4-N6 each require
one owner for shared type/interface changes; run them sequentially in one tree.
Treat each as implementation work, not a request to produce another plan.
## N4: Make initialization and storage lifecycle explicit

N4 is split into N4a-N4c so each change has one clear invariant owner. Complete them in order. Each subgoal follows shared execution rules above and records evidence separately under `target/emulators/nes-idiomatic/N4a/`, `N4b/`, or `N4c/`. The original combined `/goal` below remains a parent summary; send one subgoal at a time to a coding model.

### N4a: Construct NES state explicitly in place

Scope: `nes.rs`, component default implementations required by construction, and constructor tests. Inventory every field in `NesContext`, CPU, PPU, APU, mapper state, callbacks, and host-only fields. Give enums, optional callbacks, owners, and bank maps intentional valid initial values. Prefer existing `Default` implementations when they preserve in-place layout and cost. Avoid a large temporary or duplicate writable representation. If the target needs byte clearing, isolate it behind one documented in-place boundary that enumerates which fields require explicit nonzero-valid initialization; do not make a broad claim that arbitrary zeroed Rust state is valid. Keep host-only and `no_std` construction aligned. Capture layout, target stack/codegen, release ELF, and memory before/after.

```text
/goal Implement N4a from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Audit NES core/component fields, replace implicit whole-state zero construction with explicit valid in-place initialization, preserve allocation-free firmware cost, test constructor invariants, and stop after N4a.
```

### N4b: Make storage initialization and host ownership explicit

Scope: `instance.rs`, direct initialization callers, and lifecycle tests. Define what repeated initialization returns, what state remains after each preflight/setup failure, and how a caller retries or reuses storage. Ensure failed setup leaves storage valid for retry or explicitly unusable by type/state. Ensure initialized storage drops exactly once and caller-owned `HostContext` outlives the emulator. Audit whether `Nes` has any self-reference or address-sensitive state; use ordinary references and remove `Pin` only when the audit proves it unnecessary, migrating every caller in this batch. Test repeated initialize, retry after failure, host drop order, two instances, and successful drop. Keep existing borrowed-storage, no-allocation, and shared-arena contracts.

```text
/goal Implement N4b from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Define safe NesStorage repeat/failure/retry/drop behavior and HostContext lifetime, audit self-references before removing unnecessary Pin APIs, migrate all callers, add lifecycle tests, and stop after N4b.
```

### N4c: Make mapper setup and teardown exactly once

Scope: mapper reset/registration in `nes_mapper.rs`, mapper deinit integration in `instance.rs`, and focused mapper tests. Give absent callbacks and mapper state intentional reset values without stack copies. Audit every mapper that installs `mapper_deinit`, including setup failure and reset/reload behavior. Ensure replacing active mapper state runs teardown once before reset; ensure failed partial initialization tears down once; ensure final drop does not repeat teardown. Preserve mapper registration, initialization order, and bank setup. Keep any unsafe callback invocation at a narrow documented boundary.

```text
/goal Implement N4c from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Make mapper reset/deinit lifecycle explicit and exactly-once across reload, setup failure, and final drop, preserve registration order and target cost, add focused tests, and stop after N4c.
```

### N5: Separate CPU execution state from bus access

N5 is also split into bounded slices. Complete N5a first, then use its measured interface for N5b-N5d. Keep one owner for the shared CPU/bus interface. Every slice preserves the existing opcode dispatch and exact bus/cycle semantics.

- **N5a: prove the CPU/bus interface.** Migrate one ordinary load/store instruction, one read-modify-write instruction, and one interrupt/DMA path to disjoint CPU and bus borrows. Keep test-bus hooks useful. Measure target instructions and stack before extending the interface.
- **N5b: migrate read/write and addressing helpers.** Move the remaining ordinary opcode helpers in coherent groups; preserve dummy accesses, page crossing, and wrapping.
- **N5c: migrate interrupts, DMA, and undocumented instructions.** Keep interrupt priority and exact access sequence; preserve all unofficial opcodes.
- **N5d: finish orchestration and retire whole-machine CPU APIs.** Remove compatibility helpers only after all callers use the disjoint interface.

```text
/goal Implement N5a from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Prove a disjoint CPU/bus interface with one load/store, one read-modify-write, and one interrupt/DMA slice; preserve exact bus effects, test hooks, and cycles; measure target cost and stop after N5a.
```

```text
/goal Implement N5b from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Migrate ordinary NES CPU read/write and addressing helpers in measured groups to the N5a disjoint interface, preserve exact bus order and cycle behavior, validate vectors/traces and target cost, and stop after N5b.
```

```text
/goal Implement N5c from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Migrate NES interrupt, DMA, and undocumented-opcode paths to the N5a disjoint CPU/bus interface, preserve priority and every bus/cycle effect, run vector/DMA regressions, and stop after N5c.
```

```text
/goal Implement N5d from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Finish CPU orchestration on disjoint state and bus interfaces, remove obsolete whole-machine CPU helpers, run the complete vector and machine trace suite, record target cost, and stop after N5d.
```

### N6: Give APU channels and expansion chips narrow interfaces

N6 is split into channel state, sequencing, and expansion chips. Preserve sample values/counts, integer widths, mixer order, PAL/NTSC clocks, DMC bus reads, IRQ ordering, and mapper audio semantics.

- **N6a: name channel state and register ownership.** Introduce cohesive pulse, triangle, noise, and DMC state types while preserving layout unless target measurements support a change. Migrate register writes without changing synthesis.
- **N6b: narrow channel stepping and mixing.** Move envelope, sweep, sequencing, and synthesis helpers onto channel state plus timing; keep DMC memory reads and IRQ publication at explicit orchestration boundaries. Compare audio traces and target cost.
- **N6c: narrow expansion-chip APIs.** Give mapper audio chips their own state and output interfaces; remove unrelated whole-machine access while preserving writes, mixing order, and mapper dispatch.
- **N6d: finish APU orchestration and retire broad helpers.** Remove obsolete whole-machine APU APIs after callers migrate; validate full audio/state traces and target cost.

```text
/goal Implement N6a from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Give pulse, triangle, noise, and DMC registers cohesive named state without changing synthesis or target layout, add state/layout checks where needed, and stop after N6a.
```

```text
/goal Implement N6b from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Move NES channel sequencing, envelope, sweep, and synthesis onto narrow channel/timing interfaces; keep DMC bus and IRQ orchestration explicit, preserve audio traces, measure target cost, and stop after N6b.
```

```text
/goal Implement N6c from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Move NES mapper expansion-audio helpers to narrow chip-state/output interfaces, preserve register writes and mixer order, validate audio/state traces and target cost, and stop after N6c.
```

```text
/goal Implement N6d from docs/emulators/nes-idiomatic-goals.md under shared execution rules. Finish narrow APU orchestration, remove obsolete whole-machine audio helpers, run full audio and DMC/IRQ regressions, record target cost and remaining unsafe contracts, and stop after N6d.
```

N1-N3 remain complete. N4a-N4c, N5a-N5d, and N6a-N6d are implementation goals, not permission to skip intermediate measurement or combine unrelated slices. Continue to N7/N8 only after these stages and their gates pass.
