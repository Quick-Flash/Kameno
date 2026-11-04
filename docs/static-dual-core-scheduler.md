<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Fixed-task dual-core executor investigation

Date: 2026-11-03. The compile-time manifest, packed worker backend, and compact
static worker storage are implemented. Hardware and weak-memory acceptance
remain outstanding.
Keep Rust futures, Embassy drivers, integrated timers, and the separate ADC
interrupt executor. This document records the specialized worker backend.
It supplements the historical `embassy-smp-scheduler-plan.md`; source code wins
where that plan's task inventory has become stale.

## Implemented foundation

`task-runtime::define_task_manifest!` now generates permanent application IDs,
descriptors, counts, one ordered telemetry-handle array, and typed one-time
activation functions. `supren/src/task_manifest.rs` declares 16 total identities:
15 workers (including main), one ADC IRQ task, and 13 telemetry rows.
Both boot modes and delayed CYW43 startup use the generated activation functions.
The telemetry count is generated rather than manually set to 12.

For movable entries the macro generates the Embassy task wrapper from a future
constructor and requires its complete future to implement Send. SendSpawner
alone is insufficient: Embassy permits Send arguments to construct a !Send
async future before its first poll, which does not justify later migration.
An activation guard prevents reusing the slot or rewriting its handle after
completion. Declared initial cores and profiles are compile-time metadata;
call sites still choose the executor and the existing boot-pin releases still
control migration. In the first stage the queue backend, pointer-based Embassy
IDs, timer ABI, and trace lookup remained in place. Generated application IDs
were separate from Embassy's pointer IDs, and Embassy's main macro still created
main. No scheduler speedup is claimed for this foundation.

Rust tests run actual Embassy tasks through the generated functions, check
delayed service activation and rejection after completion, and check descriptor
and telemetry ordering. Compile-fail doctests reject a non-Send movable task
and an invalid initial core; a complementary test accepts the non-Send task
on an affine executor. Task IDs are atomically published so startup trace
lookups cannot race a handle's first binding.

## Experimental second stage

Enable `static-scheduler` with `SUPREN_STATIC_SCHEDULER=1` when invoking xtask
build, diagnostics, clippy, or no-panic. On PowerShell, for example:

```powershell
$env:SUPREN_STATIC_SCHEDULER = '1'
cargo xtask build-release
```

The default firmware still uses queues. The second-stage experiment bound each generated
SpawnToken to its permanent ID before publication. Bound worker tasks use
`vendor/embassy-executor/src/raw/static_scheduler.rs`. ADC's private executor
ignores these slots; unbound main retains its existing bootstrap queue.
Existing TaskHeader fields and queue storage were retained in that stage.
ID slots include the ADC hole;
the firmware asserts the entire manifest fits 16 IDs, rather than silently
treating 15 worker identities as 15 densely packed IDs.

Packed workers bypass per-task queued/poll state and queue locks. Two bits
encode readiness and exclusive ownership. A separate live mask prevents
retained wakers from reviving completed futures; post-CAS revalidation covers
retirement ABA. A generated migration capability keeps affine tasks fixed;
an allowed boot release expands eligibility while RUNNING still excludes
concurrent polling. Notification uses a publication DSB on Cortex-M, then
pends the registered workers. No RMW executes on the empty packed-state path.
The compatibility bootstrap still uses the original idle mark/recheck protocol.

The static backend's `tasks_stolen` counter remains zero: it has no destination
queues to steal from. Physical task migrations continue to be counted.
Real-future host coverage includes two worker threads, !Send affinity, reverse
startup, self/duplicate/retained wakes, late activation, progress while a peer
is blocked, concurrent external wakers, fairness on one available core, and
private IRQ executor isolation. `cargo xtask test` runs both queue and packed
backend tests. Host tests do not prove ARM weak-memory or WFE behavior.

The first-stage panic check reported two UI-to-GamesHost proof failures at
`renderer.rs:962` and `renderer.rs:1524` in both firmware configurations. The
new task-runtime helpers passed. Those findings remain open; no attributes
have been weakened to suppress them.

Both queue and bitmap release builds passed. On that second-stage revision the main
RAM reservations are 440.14 KiB (queues) and 438.23 KiB (bitmap), approximately
1.91 KiB less for the experiment. This measures linked RAM, not CPU speed or
stack high-water use. The bitmap wake/claim/finish/notification symbols were
verified at RAM addresses in its matching linker map. An experimental UF2,
ELF, and map are saved under `target/static-scheduler/`; the root `supren.uf2`
was rebuilt with the default queue backend. The bitmap panic check reproduces
the same two UI-to-GamesHost failures in shipping and diagnostics builds.

## Experimental third stage: compact static storage

The same `SUPREN_STATIC_SCHEDULER=1` selection now enables
`task-runtime/static-tasks` and the executor's `scheduler-static-compact`.
The older `scheduler-static` implementation remains available to the vendor's
integration test, while queue firmware remains the application default.

The manifest generates storage sized and aligned from each complete future's
constructor. Its immutable descriptor contains the storage pointer, poll entry,
permanent slot, home core, and migration capability. Both descriptors and the
indexed descriptor/telemetry tables live in flash. Home-core masks are constant;
activation needs only an initialized bit, LIVE publication, and initial readiness.
Future construction and event-driven scheduling still happen at runtime.

Worker RAM retains the future, its integrated timer node, and a last-core byte
(plus alignment and optional Embassy metadata). It no longer contains a reusable
TaskHeader, queue links, mutable poll/executor pointers, or a per-task activation
guard. A shared initialized bitmap prevents reuse, including after completion.
The two worker executors lose their local queues, batches, idle handshakes, and
queue-stealing counters. A minimal pinned queue remains for the ADC IRQ executor.
The queue backend still has its previous layout when the feature is disabled.

Main is now a generated affine service slot. Both backends start it through the
same manifest activation function; the compact backend has no bootstrap queue.
Optional CYW43 startup remains a delayed one-time activation, since hardware
initialization cannot be moved to compile time.

The ordinary Embassy waker vtable carries a tagged descriptor address for static
workers. TaskRef decodes that tag before accessing a header, integrated timer
node, metadata, or current executor. Descriptor/control addresses remain stable
after retirement. The ADC task keeps ordinary TaskStorage and its private queue;
its trace identity is translated to its manifest slot. Dense task IDs replace
the mutable 32-entry telemetry hash table with direct flash-table lookup.
`Spawner::for_current_executor` and `SendSpawner::for_current_executor` resolve
the worker currently polling a migrated task from its last-core byte.

The compact backend supports the stable task-storage API and basic Embassy
tracing. Nightly storage, turbowakers, RTOS tracing, priorities, and deadlines
are rejected at compilation rather than accepted with an incompatible ABI.

`task-runtime/tests/static_manifest.rs` runs the generated storage on two genuine
host executors. It covers a non-Send affine future, delayed activation, wrong-core
activation rejection, duplicate/retained/self wakes, one-time retirement, concurrent
poll exclusion, plain main-style activation, and legacy IRQ polling/tracing.
An actual Embassy Timer resumes on core 1 while core 0 is blocked; its task ID
and timer-node address stay unchanged and both current-spawner APIs identify core 1.
`cargo xtask test` runs this test with lifecycle tracing enabled, alongside the
queue and earlier packed-backend tests. Host success does not establish RP2350
sleep/event behavior or ARM weak-memory correctness.

Final third-stage validation passes `cargo xtask test`, Clippy with the feature
enabled and disabled, `unused-deps`, formatting, licenses, and both release builds.
The compact integration test also passed 25 consecutive stress runs. The shipping
and diagnostics panic checks reproduce only the same two UI-to-GamesHost proof
failures listed above; no annotations were weakened. The new task-runtime helpers
passed the applicable proof checks.

Main-RAM high-water reservations (including RAM-resident code, alignment gaps,
and permanent future storage) are:

| Build | Bytes | KiB |
| --- | ---: | ---: |
| Current queue backend | 450748 | 440.18 |
| Earlier second-stage bitmap build | 448748 | 438.23 |
| Current compact backend | 446868 | 436.39 |

The same-source compact-versus-queue saving is 3,880 bytes (3.79 KiB). Compared
with the archived second-stage bitmap image, compact storage saves another
1,880 bytes (1.84 KiB); that comparison spans the stage-three source changes.
These are linked RAM measurements, not stack high-water or CPU-speed results.
The current queue image is 40 bytes larger than the earlier first-stage queue
image after boot/main moved into the generated manifest.

The compact descriptor and telemetry table symbols were verified at flash
addresses, while wake/claim/finish/notification functions remain at RAM addresses.
The mutable pointer registry and trace hash table are absent. Disassembly confirms
the empty claim path returns before an exclusive instruction. This is a code
inspection result, not validation of the physical cores' event/sleep behavior.

Matching UF2/ELF/map files are saved under `target/static-scheduler-stage3/` and
`target/static-scheduler-stage3-queues/`; the root `supren.uf2` and `memory.map`
match the latter, default queue build. The earlier second-stage image remains
under `target/static-scheduler/`. No hardware flashing or timing measurement
was performed. Compact release ELF SHA-256:
`e976bdd4969461e1d239040bd2506bd7e95e8e0c1b73e5df3def4327243ec230`.

## Follow-up optimizations and compile-time experiments

The next experiments are individually selectable so the same source can build
the reference and candidate layouts. Default firmware retains queue scheduling
and static boot storage; telemetry now defaults to the physical two-core capacity.

| Option | Values | Default | Effect |
| --- | --- | --- | --- |
| `SUPREN_TELEMETRY_CORES` | `2`, `4` | `2` | Sizes task counters, snapshots, performance zones, and per-core trace state at compilation |
| `SUPREN_STATIC_SCHEDULER` | `0`, `1` | `0` | Queue or compact worker scheduling |
| `SUPREN_STATIC_NOTIFY` | `generic`, `broadcast` | `generic` | Generic per-worker penders or one RP2350 `DSB; SEV` publication/notification |
| `SUPREN_STATIC_FINISH` | `live`, `direct` | `live` | Reload LIVE at completion, or pass the completed/pending result directly |
| `SUPREN_BOOT_STORAGE` | `static`, `stack` | `static` | Permanent boot future or temporary core-0 startup stack frame |
| `SUPREN_STATIC_TRACE` | `generic`, `context` | `generic` | Ordinary trace callbacks or worker core/handle context from the manifest |
| `SUPREN_TASK_STORAGE` | `image`, `zero` | `image` | Initialized task control images or zero-initializable control/future storage |
| `SUPREN_STATIC_SIGNALS` | `generic`, `fixed` | `generic` | Generic waker-based LED signals or manifest-bound latest-value mailboxes |

The named optimized options select corresponding Cargo features (`static-worker-broadcast`,
`static-direct-finish`, `stack-startup`, `static-trace-context`, `static-zero-init`,
`fixed-task-signals`) through xtask and imply compact scheduling.
Invalid numeric capacities or named experiment values fail the build. `SUPREN_TELEMETRY_CORES` is a numeric build-script
setting with Cargo change tracking, rather than a runtime setting. A manifest's core
count must fit that compiled accounting capacity. Direct Cargo feature builds can
select the same variants; all firmware builds still go through xtask.

The stack option gives boot a permanent identity/control/timer record and a future
constructed in a pinned, temporary stack frame. It runs alongside ordinary worker
tasks until completion. The frame returns before the outer worker loop starts.
The startup descriptor is permanently affine; its pointer is cleared and LIVE retired
before returning or unwinding. Retained timer entries and wakers refer exclusively
to permanent control storage. The generated startup runner requires an explicit unsafe
startup-context contract, preventing an ordinary safe call from reentering polling.
This reduces linked permanent RAM by borrowing the existing core-0 stack during boot;
it does not eliminate startup's peak stack requirement. No stack reservation is reduced.

`tests/startup_storage.rs` exercises an 8 KiB non-Send startup future, real Embassy
timers, interleaved normal tasks, one-time initialization, exactly-once destruction,
and cancellation while a timer is queued. It overwrites the stack after completion
and cancellation, then fires both retained wakers and the old timer before running
another task. Existing concurrent migration tests exercise both completion paths.
`cargo xtask test` runs accounting tests at capacities two and four, plus the compact
and optimized scheduler/startup tests.

The first comparison built four comparable compact images: four-core
static reference, two-core static, two-core optimized notification/completion, and
two-core stack startup. Each uses the same release profile without defmt transport
or diagnostics. That run saved ELF/UF2/logs and CSV/Markdown reports under
`target/scheduler-comparison/`, then restores a two-core default queue image even if
a case fails. RAM high-water and permanent boot storage are measured from each ELF,
so a stale shared linker map cannot corrupt the comparison. A map is archived only
if its allocated sections match that ELF. CPU timing and peak stack still require
device measurements; instruction inspection alone is not a speed benchmark.

Measured follow-up comparison (same source/profile; bytes):

| Configuration | Main RAM reservation | `.data` | `.bss` | Permanent boot storage |
| --- | ---: | ---: | ---: | ---: |
| Four-core, generic notifications, LIVE completion, static boot | 446868 | 120344 | 321940 | 2504 |
| Two-core, generic notifications, LIVE completion, static boot | 446724 | 120072 | 321796 | 2504 |
| Two-core, broadcast notifications, direct completion, static boot | 446724 | 119888 | 321796 | 2504 |
| Two-core, broadcast notifications, direct completion, stack boot | 444100 | 117448 | 321220 | 40 |

Two-core accounting reduces data/BSS section sizes by 416 bytes, but removes only
144 bytes from the main-RAM high-water reservation because alignment gaps absorb
part of the change. The hot-path variant reduces `.data` another 184 bytes without
changing that high-water mark. Stack startup reduces the permanent boot object by
2,464 bytes; the final linked reservation is 2,768 bytes (2.70 KiB) below the four-core
compact reference, including resulting alignment/layout differences. These numbers
must not be summed with the earlier per-field estimates as independent savings.

The generic notification function occupies 242 bytes in the two-core reference.
The broadcast wrapper and platform hook each occupy 12 bytes; disassembly shows
adjacent `DSB SY; SEV` in the RAM-resident hook. Direct `finish` is 96 bytes versus
100 bytes with a LIVE reload, and its compiled body has no LIVE load. Instruction
and symbol-size changes are evidence of the intended simplification, not measured
CPU cycles. Both startup lifetime/cancellation and optimized concurrent scheduling
tests passed 25 consecutive repetitions after the full host test suite passed.
The stack-startup helper's compiled prologue reserves 2,472 bytes plus 32 bytes
of saved registers (2,504 total); deeper initialization/poll calls add their own
frames. This confirms the future has moved to a temporary stack frame without
establishing whole-boot peak stack. Neither core's stack budget was reduced.

Default and optimized Clippy checks, all four release variants plus default
queue restoration, host tests, dependency checks, formatting, and licenses pass.
The optimized shipping/diagnostics panic checks reproduce the same two
UI-to-GamesHost proof failures; no annotations were weakened. All candidate
ELFs, UF2s, and matching maps were archived in this comparison run. No device
flashing, hardware CPU timing, or weak-memory acceptance was performed.

Remaining candidates, ordered by scope:

1. Worker trace context is implemented as an optional experiment below; hardware
   measurements must determine whether its CPU benefit justifies any extra RAM code.
2. Generate direct per-slot poll dispatch; compare code size and RAM residency against
   indirect dispatch before adopting it.
3. Fixed-recipient LED signals are implemented below. Extend them to other consumers
   only after auditing task identity, cancellation, overwrite policy, and wake frequency.
4. Replace generic timer wakers/list links with indexed deadlines and an active bitmap;
   preserve timer cancellation, migration, and the permanent task identity bridge.
5. Evaluate per-core affine state plus shared movable state if hardware counters show
   contention on the shared packed word; retain fairness across both work classes.
6. Consider profile-exclusive storage overlays only after proving nonoverlapping
   lifetimes. Compile-time knowledge of a slot alone does not prove when hardware
   initialization or runtime boot-mode selection will activate it.
7. Zero-initializable task controls are implemented below. Further separating future
   payloads into a no-init section could also avoid zeroing them at startup; this
   requires proving that no future/control read precedes construction.

## Trace context, zero-initialized storage, and fixed-recipient signals

These three experiments are independent and disabled by default. Their Cargo
features and xtask environment options are listed above.

`static-trace-context` adds one opaque handle pointer to each immutable worker
descriptor in flash. Worker callbacks receive their known physical core, direct
TaskHandle pointer (null for untracked services), and the migration result already
computed by the scheduler. They avoid rediscovering the physical core, looking up
the task ID, and reloading/comparing the handle's previous core. The per-task last
core still exists for current-executor APIs, and the public telemetry core is still
published. Private IRQ tasks retain the standard callback ABI. Both callback paths
use the same accounting operations; sampling remains inside local PRIMASK masking,
and nested ADC time is excluded from its parent's task and scheduler time. Idle
accounting retains the load/store-only path before WFE.

`static-zero-init` encodes the control record's last core as 0 = not yet run,
1 = core 0, 2 = core 1. The ordinary encoding remains 255 = unknown, 0/1 = core.
The zero encoding makes control plus uninitialized future storage eligible for
`.bss` rather than requiring an initialized `.data` image. Activation still sets
the home core before publishing LIVE/readiness. Inactive executor lookup falls
back to the descriptor's home, and migrations, timer nodes, and retained wakers
retain their prior semantics. Moving storage does not eliminate its RAM requirement;
flash image/copying and linked RAM/alignment changes are measured separately.

`fixed-task-signals` replaces only LED_COLOR and LED_BRIGHTNESS with
`FixedSignal<neopixel::Recipient, T>`. The manifest generates the recipient type
and its permanent descriptor. The mailbox stores Option<T> behind the same short
cross-core data lock, with no stored descriptor pointer, Waker, or waiter registration.
An empty-to-full send publishes the value then wakes the permanent slot directly;
further overwrites coalesce while a value remains queued. A pending wait modifies
no mailbox state, so cancellation leaves values intact. This can wake a recipient
that currently awaits another event; an extra poll is allowed. Only the designated
task should await the mailbox, while other tasks may send/take/reset. Default LED
signals retain the generic implementation.

Coverage includes preactivation sends, cancelled waits, multiple mailboxes for one
recipient, core-1 progress while core 0 is blocked, duplicate values, concurrent
producers, and sends after completion. Static trace integration verifies core and
handle identity and migration counts on real host executors. Shared accounting
tests cover nested ADC preemption, migrated polls, and untracked services. Both
last-core encodings are tested by the same timer/migration/lifetime integration.

`cargo xtask scheduler-compare` now builds six variants of the prior optimized
two-core/stack-startup configuration: reference, zero storage only, trace context
only, fixed LED signals only, all three combined, and zero storage plus fixed
signals without specialized tracing. Reports and images go to
`target/scheduler-comparison-next/`, preserving the earlier four-way results.
Reports include main RAM high-water, flash PT_LOAD bytes, initialized task bytes,
task BSS bytes, and deltas from the new reference. The tool validates maps against
each ELF and removes a stale generated map rather than attaching it to a cached
image. For cached byte-identical ELFs it can restore the already validated archived
map to the root, preventing a peer configuration's shared map from surviving
default restoration. It archives/restores default two-core queue firmware after success or a case
error; restoration errors are also reported. No device is contacted.

Use `cargo xtask scheduler-compare --only zero-fixed` to build just the reference
and that named candidate, writing separate `results-zero-fixed.csv`/`.md` reports
without overwriting the complete comparison. The case selector accepts only known
case names, and preserves reference measurements and default restoration.

Measured results from the individual/combined run and the filtered zero-fixed run:

| Case | Main RAM bytes | Flash load bytes | RAM saved vs reference | Flash saved vs reference |
| --- | ---: | ---: | ---: | ---: |
| reference | 444100 | 6471748 | 0 | 0 |
| zero-storage | 443816 | 6429512 | 284 | 42236 |
| trace-context | 444100 | 6472980 | 0 | -1232 |
| fixed-signals | 444076 | 6471900 | 24 | -152 |
| combined | 444600 | 6429584 | -500 | 42164 |
| zero-fixed | 444304 | 6427976 | -204 | 43772 |

Negative savings mean an increase. Both runs produced exactly the same reference
RAM/flash counts. All 42,248 bytes of generated worker storage moved from initialized
data to BSS in every zero-storage variant. Zero storage alone gives the lowest linked
RAM reservation of this set; zero-fixed gives the smallest flash load image. The
specialized trace path removes discovery/lookup work, but adds approximately 1.2 KiB
of initialized code/data. In isolation that fits existing alignment space; in the
combined layout the main-RAM high-water mark increases 500 bytes. Fixed LED mailboxes
save only 24 bytes in isolation. Section ordering, alignment, and LTO make the total
effects non-additive, so no per-field estimate is substituted for the linked result.

These are independently selectable prototypes, not a blanket recommendation to enable
all three. CPU gains, extra fixed-mailbox polls while the receiver awaits another
event, and whole-firmware timing still require hardware measurement. The static trace
hooks/helpers were verified at RAM addresses. ELF symbols confirm worker USB/display
and startup storage reside in BSS with zero storage selected.

The full host suite passes, including two/four-core accounting and all new options.
Fixed-signal, migration/context/timer, and startup lifetime integration binaries each
passed 25 consecutive repetitions. Default/optimized Clippy, dependency checks,
formatting, licenses, and every release variant pass. Shipping and diagnostics panic
checks add no new failures; the same two UI-to-GamesHost proof failures remain.
Default queue ELF/UF2/map files were restored and archived. No hardware flashing or
CPU timing was performed; the existing weak-memory/hardware acceptance remains open.

## Hardware A/B: queue vs compact bitmap (2026-11-03)

First on-device CPU comparison of this backend. Both images were built from the
same tree (`emulation-rebased` after rebasing onto `440c3b2`, rev `4c5ce2f7ff64`
plus uncommitted `.idea`) with the `probe-release` profile and
`board-feather-rp2350,defmt-rtt-transport,diagnostics`. They differ only in
scheduler features:

| Build | Extra features | ELF SHA-256 prefix |
| --- | --- | --- |
| queue (default) | none | `e4537112fdba0fc5` |
| bitmap | `static-scheduler,static-worker-broadcast,static-direct-finish` | `48b7283f85c61de3` |

Both ran at 276 MHz, flashed over SWD on the same radio, one after the other.

### Workload 1: idle main menu, DIAG telemetry

About 4.3 minutes per build. The first nine report windows were discarded, leaving
43–44 windows of 5–6 s. `cpu_pm` and `scheduler_pm` are normalized per window,
so mixed window lengths don't bias them. Values are mean ± standard deviation
across windows, in permille of one core.

| Core | Queue task | Queue scheduler | Bitmap task | Bitmap scheduler |
| --- | ---: | ---: | ---: | ---: |
| 0 | 110.0 | 22.6 ± 1.4 | 100.1 | 11.5 ± 0.6 |
| 1 | 112.2 | 19.2 ± 1.1 | 133.8 | 10.6 ± 0.5 |
| Busy total (task + scheduler) | 264.0 | | 256.0 | |

Per-core busy spread was ±11–25‰ per window. The standard error of the total
difference is about 6‰.

Per-task `cpu_pm` (selected; full logs not retained in repo):

| Task | Queue | Bitmap | Queue migrations/window | Bitmap migrations/window |
| --- | ---: | ---: | ---: | ---: |
| ADC (IRQ executor, unchanged path) | 22.0 | 24.5 | 0 | 0 |
| ADC_PROCESS | 32.2 | 35.6 | 5604 | 1495 |
| MCP23017 | 37.0 | 39.5 | 8262 | 1742 |
| CRSF | 12.9 | 14.4 | 2693 | 157 |
| DISPLAY | 40.0 | 42.0 | 2038 | 657 |
| SD_CARD (core-1 affine) | 18.3 | 19.0 | 0 | 0 |
| USB (core-0 affine) | 49.3 | 49.2 | 0 | 0 |

Health counters stayed at zero in both builds (audio underruns, ADC overrun,
stale and handoff counters). Max lateness improved: CRSF 277 → 168 µs and ADC
44 → 33 µs, but these are single-window maxima.

### Workload 2: Mario title screen, PERF display

`cargo xtask game-play-device Mario 150` with `GAME_PLAY_ELF` pointing at each
image. There was no input, so only about 7 frames are drawn per window. 24 windows per build.

| Build | Display CPU per frame |
| --- | ---: |
| queue | 9,540 ± 163 µs |
| bitmap | 9,489 ± 168 µs |

The difference (0.5%) is within noise.

### Interpretation

- **Scheduler overhead halves, and the result is unambiguous.** It drops from
  22.6 to 11.5‰ on core 0 and from 19.2 to 10.6‰ on core 1, about 20‰ combined.
  That is more than ten standard errors. Fewer exclusive RMWs per poll
  (one CAS plus one `fetch_and`, versus the queue push/pop, `poll_state`, idle
  handshake and placement path) and no `idle_slot_for` calls explain the drop.
- **The end-to-end saving is not established.** Task time rose about 12‰ in
  total, so busy CPU fell only 8‰, which is within noise. Part of the task increase
  is in code the bitmap doesn't touch: ADC runs on the unchanged IRQ executor
  (+11%), and SD_CARD has a fixed affinity (+4%). That pattern matches
  the binary-layout/XIP-cache effects recorded in `smp-adc-validation.md`,
  not a cost of the scheduler itself. Two images, one run each, can't separate
  the two.
- **Load shifted toward core 1** (busy 131 → 144‰ on core 1, 133 → 112‰ on core 0)
  and migrations fell 3–17×. Both cores claim from one word, and core 1
  wins more often at idle. On RP2350 a migration is cheap (no data cache), so
  fewer migrations is not by itself a speedup.
- **Game rendering is unaffected.** Display CPU per frame is identical within noise.

### Hot-path observations from the code

- `claim` and `wake` read `__embassy_static_task_table` (48 B, linked in
  `.rodata` at `0x101f3dd4`) and each task's `StaticTaskDescriptor`. Both are
  plain immutable statics, so they are in flash. Every claim and every wake therefore
  does XIP reads. They usually hit the cache, but the hot metadata on the queue backend
  lived in SRAM, and cross-core XIP contention has measurably hurt hot paths
  here before. Linking the table and descriptors into RAM costs a few hundred bytes and is
  the obvious next experiment.
- Every dormant-to-ready wake notifies *both* workers (pender pair, or
  `DSB; SEV` with `broadcast`). The queue backend woke only the chosen idle
  target. The non-claiming core then runs one empty claim plus the trace
  idle bookkeeping. The idle scheduler numbers above already include this cost.
- All wake/claim/finish traffic from both cores (and IRQ wakes) hits the one
  `STATE` word. At the current wake rates (about 1–3 kHz per task) the
  scheduler numbers show no contention problem. Exclusive-retry counts are
  not instrumented yet.

### Follow-up: RAM placement and inline cortex-m asm (same day)

Three changes, applied to both backends:

1. **Static descriptors and tables in SRAM.** `TASK` descriptors,
   `__embassy_static_task_table` and `__supren_static_task_handles` get
   `link_section = ".data.static_tasks"` (`task-runtime/src/manifest.rs`).
   These are read on every claim and wake.
2. **Waker vtable and the worker loop in SRAM.** The vendored executor's
   `waker::VTABLE`, `clone` and `drop` now sit next to the already-RAM `wake`.
   embassy-rp's thread executor loop moves from the generic, flash-resident
   `run_with_startup` into a RAM `worker_loop`.
3. **`cortex-m` `inline-asm` feature** (`supren/Cargo.toml`). Without it, every
   `cpsid`/`cpsie`/`mrs primask`/`sev`/`wfe` is an out-of-line 4–6 byte function
   in flash: more than 1,000 call sites, including the RAM-resident trace hooks (four per
   poll), `wake_task`, `AtomicWaker::wake`/`register` and `adc_poll_once`, each
   reached through a long-branch thunk. Firmware-wide, not scheduler-specific.

Linked cost (bitmap build): changes 1 and 2 add 384 B of RAM. Change 3 removes 684 B of
RAM code and adds 12.6 KB of flash text.

Idle-menu DIAG results, same method as above. Total busy is task plus scheduler,
summed over both cores, in permille of one core:

| Build | Scheduler ‰ (c0 / c1) | Task ‰ | Total busy ‰ |
| --- | ---: | ---: | ---: |
| queue, run 1 | 22.6 / 19.2 | 222.2 | 264.0 |
| queue, run 2 (same ELF) | 22.6 / 19.0 | 221.7 | 263.3 |
| queue + 1–2 | 22.6 / 18.2 | 208.7 | 249.5 |
| queue + 1–3 | 19.4 / 15.2 | 213.5 | 248.0 |
| bitmap | 11.5 / 10.6 | 233.9 | 256.0 |
| bitmap + 1–2 | 11.3 / 10.1 | 219.9 | 241.3 |
| **bitmap + 1–3** | **8.6 / 7.6** | 204.0 | **220.2** |

How to read it:

- **Run-to-run noise for one image is under 1‰** of total busy (264.0 vs 263.3).
  **Image-to-image layout noise is much larger.** Single tasks swing ±30% between
  images in code nobody touched (ADC_PROCESS 20.5–35.6‰, USB 42.7–52.2‰),
  which matches the XIP-layout effects in `smp-adc-validation.md`. Treat
  per-change attributions below 10–15‰ of total busy as unresolved.
- **The robust signal is `scheduler_pm`.** It hardly moves with layout. The bitmap
  roughly halves it, and inline asm takes another ~2.5‰ per core off either backend.
- **The bitmap beats the queue at every equal patch level** (−8, −8, −28‰ total).
  Its extra task time (about +11‰ in the first two pairs) is reproducible, not
  layout noise. A plausible but unverified cause is more simultaneous two-core execution,
  and so more shared XIP/SRAM contention, because both workers claim work immediately.
  Instrument the XIP hit counters before acting on that.
- **Best measured image: bitmap + 1–3, at 220.2‰ total busy versus 263.6‰ for the
  original default, which is 16% less busy CPU at idle.** Health counters stayed at zero in every run.
  The `trace` feature is enabled in shipping builds too (the CPU monitor), so
  the cheaper trace hooks are a real saving, not just diagnostics overhead.

Changes 1–3 benefit the default queue firmware as well and carry no protocol risk.
They can ship independently of the backend decision.

### Where the remaining scheduler time goes

Diagnostics builds now print `DIAG wakes core=N cycles=… empty=…` once per
second. `cycles` counts outer worker wake cycles (poll start → idle). `empty` counts
those that polled no task. Nested IRQ executor cycles are excluded. The counters use
plain load/store with a single writer per core, so the pre-WFE path stays RMW-free.

Idle menu, both backends with RAM moves and inline asm:

| Build | Core | Cycles/s | Empty/s | Empty share |
| --- | --- | ---: | ---: | ---: |
| bitmap | 0 | 13,481 | 10,265 | 76% |
| bitmap | 1 | 11,539 | 7,960 | 69% |
| queue | 0 | 12,204 | 8,471 | 69% |
| queue | 1 | 10,569 | 7,388 | 70% |

- At about 9‰ of core 0, scheduler time is ~0.7 µs (~190 cycles) per
  cycle. The cost comes from the number of cycles, not from the claim path.
- Broadcast notification adds only ~1,800 (core 0) and ~600 (core 1) empty
  cycles/s over the queue backend. The rest come from interrupts ending
  WFE and from the pender's SEV, which reaches both cores on RP2350 even when
  the queue backend's idle handshake picks one target.
- An empty cycle only ever runs on a core that was already idle. It counts as
  `scheduler_pm`, but delays task work by at most one ~0.7 µs cycle. About three
  quarters of the remaining scheduler figure therefore isn't lost throughput, and
  further scheduler work has a small ceiling (a few permille per core).
  Targeted wakes (SIO doorbell instead of SEV, skipping notification for
  same-core wakes) would reduce power and accounting noise more than CPU.
- Hardware ISR time is not subtracted from either bucket. An interrupt during a
  poll counts as that task's time, and one between polls counts as scheduler time.
  The time spent inside tasks (~200‰ of ~220‰ busy) is now the larger target.
  At idle: USB ~45–50‰ for ~20 loop iterations/s, MCP23017 ~31–37‰,
  ADC + ADC_PROCESS ~45–55‰, SD_CARD ~18‰ with no playback.

### Contention counters: XIP cache and critical section

Diagnostics builds also print `DIAG contention seq=… cs_acq0/1 cs_spin0/1
xip_hit xip_acc`, as per-window deltas. `cs_*` count outermost
`critical_section` acquisitions and failed spinlock-31 attempts on each core,
via embassy-rp's `cs-stats` feature. `xip_*` are the chip-wide XIP cache
counters, which cover both cores and DMA. One back-to-back pair, idle menu. Device
conditions differed from the runs above (total busy is about 60‰ lower), so compare
only within this pair:

| Build | Scheduler ‰ (c0+c1) | Task ‰ | Total busy ‰ | XIP misses/window | XIP hit | CS acquires/window | CS spins/window |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| queue | 27.7 | 151.4 | 179.1 | 2.77 M | 91.1% | 150 k | 220 k |
| bitmap | 12.3 | 165.5 | 177.9 | 3.26 M | 89.2% | 124 k | 149 k |

- **The bitmap's extra task time matches extra XIP misses.** Misses rise 18%
  (about 80 k/s). At an estimated ~40 core cycles per 8-byte line fill (QMI at
  138 MHz, quad continuous read; not measured), that is roughly 3 M cycles/s,
  about 11‰ of one core. That is the size of the reproducible task-time increase.
  A plausible mechanism, not yet isolated: the bitmap runs more work on the idle peer
  *concurrently* with the waking core (core 1 busy rises, core 0 falls), so the
  two instruction streams evict each other from the shared XIP cache.
- **The bitmap's net CPU benefit is now uncertain.** Total busy changed by −8, −8,
  −28 and −1‰ across four image pairs. The scheduler reduction itself
  (−15 to −20‰) is robust. Treat the end-to-end gain as unproven until a
  layout-controlled repeat settles it.
- **Critical-section contention is small.** It takes about 20–25 k acquisitions/s and
  25–37 k failed attempts/s. At about 10 cycles per failed attempt, that is ~1‰ in
  total, so it isn't worth redesigning.
- **XIP misses are the largest lever found so far.** About 0.5 M misses/s chip-wide,
  at the same estimate, is around 7% of one core spent stalled on flash. Attributing
  misses per task (sample the counters in the trace begin/end hooks) would show
  which task code to move into RAM.

### Local-wake: skip the peer event when this core will claim the task

Cargo feature `static-local-wake` (supren), which enables
`scheduler-static-local-wake` in the executor. Changes:

- `wake`: on the dormant-to-ready edge, read `__embassy_static_local_worker()`
  (core id, bit 7 set when IPSR is nonzero, in RAM). In thread mode, if the
  task is allowed on this core (home mask or MOVABLE), send no event. The waker
  is running inside this core's claim loop, which reclaims before reaching WFE.
  Handler-mode wakes still send DSB + SEV. Whether an exception return sets
  the event register before a racing WFE is deliberately not relied on (not
  verified from Arm documentation in this session).
- `finish`: a wake that arrived during the task's own poll sends no event.
  The finishing worker loops straight back into `claim`, and it may run that task.
- `DIAG local_wake` reports skipped/sent notifications per core. These are statistics only
  (plain load/store). The `finish` skips are not counted.
- Not valid together with `stack-startup` (compile error): the temporary startup
  scope's wait loop has not been shown to reclaim locally woken tasks.

Idle menu, run in the same session as the contention pair above. Layout control: a 2 KiB
`.text` pad relinked all hot task code, as with the padded pair:

| Layout | Bitmap busy ‰ | + local-wake ‰ | Δ | XIP misses/window bitmap → local-wake |
| --- | ---: | ---: | ---: | ---: |
| original | 177.9 | 166.5 | −11.4 | 3.26 M → 2.68 M |
| padded | 176.9 | 163.7 | −13.2 | 3.29 M → 2.70 M |
| (queue reference, original) | 179.1 | | | 2.77 M |

- The padding moved the bitmap by only 1‰, and local-wake gained 11–13‰ in both
  layouts, with XIP misses down about 18% each time, back to or below the queue's level.
  This supports the concurrent-thrash explanation for the bitmap's earlier extra
  task time.
- Only 5–7% of `wake` notifications are skipped (about 700 of 15,500 per window
  on core 0). Most wakes come from interrupts. The uncounted `finish` skips may
  contribute more.
- Net against the queue backend in the same session: 179.1 → 166.5/163.7‰,
  about 7–9% less busy CPU at idle.
- Latency trade-off, not yet measured: a locally woken task now waits for the
  current poll on this core to end instead of running on the idle peer. Check
  `max_late_us` under load (display polls reach ~2 ms) before adopting.

### Heavy workload: Game Boy emulation with input (2026-11-04)

`GB_SHOW_DIAG=1 GB_PLAY_ELF=<elf> cargo xtask gb-play-device "Super Mario Bros
Deluxe.gbc#input" 180`: GBC emulation with scripted Start/A/Right input.
`GB_PLAY_ELF` and `GB_SHOW_DIAG` are new harness options. On an autostart miss,
`gb-diagnostics` builds also print `gb-play available <name>` for each ROM (shown with
`GB_VERBOSE=1`). Three images, identical except for scheduler features:
`diagnostics,gb-diagnostics`, plus nothing (queue), bitmap
(`static-scheduler,static-worker-broadcast,static-direct-finish`), or bitmap +
`static-local-wake`. 31–32 DIAG windows each.

| Build | Scheduler ‰ (c0 + c1) | Task ‰ | Total busy ‰ | Emu avg/frame | Median XIP misses/window |
| --- | ---: | ---: | ---: | ---: | ---: |
| queue | 26.1 | 592.0 | 618.1 | 5,212 µs | 3.87 M |
| bitmap | 12.1 | 606.1 | 618.3 | 5,188 µs | 4.30 M |
| bitmap + local-wake | 10.8 | 598.6 | 609.4 | 5,206 µs | 4.04 M |

All three: 59 fps emulated, 60 drawn, 0 dropped, 0 audio dry/overflow, 239 SD misses.
Each run has one window with a negative XIP delta (the counters appear
to be reset around ROM start), so medians are used.

- Scheduler time halves again (26 → 12 → 11‰). As at idle, the bitmap
  gives the saving back as task time, with +11% XIP misses. Local-wake recovers part
  of it (+4% misses, −9‰ total). That one image pair isn't layout-controlled,
  so treat −9‰ as within the ±10–15‰ image noise band.
- Under this load the end-to-end result is flat to slightly positive. Frame time is
  dominated by EMU (~323‰) and DISPLAY (~144‰), which no scheduler change affects.
- Steady-state lateness (windows ≥ 5) is the same across backends: ADC mean 30–38 µs
  (worst 45–132 µs, single-window maxima), and ADC_PROCESS/MCP23017 0. The
  local-wake latency risk (waiting behind a ~2 ms poll on the same core) did not
  show up here.
- **Independent of scheduler: CRSF runs ~3.3 ms late in every window during
  GB play** (worst 3.7–3.8 ms, plus ~10 ms around ROM load), on all three
  backends. That is the RC link's 1 kHz frame task, so it deserves its own
  investigation if the radio is meant to stay usable while a game runs.

### Adoption status

Not yet a default-switch candidate. Remaining before flipping the default:

1. Repeat each build at least three times, and add one layout-perturbed control (for example,
   the queue build with a padding change), to separate scheduler effect from
   XIP layout noise in task time.
2. A heavy workload with input (an emulator or a scrolling game), plus the
   `smp-adc-validation.md` procedure, including a two-hour soak.
3. The RAM-resident table/descriptor experiment above.
4. Weak-memory/RP2350 event acceptance (unchanged from below).

## Design rationale and remaining acceptance

Generate permanent task identities, execution capabilities, telemetry bindings,
and storage descriptors from one application manifest. Prototype one shared
32-bit word holding a ready bit and a running bit for each worker task. Keep
activation, lifetime, and boot-affinity masks separate and explicit.

This removes intrusive worker queues, shared batch locks, destination selection,
and queue stealing. Both workers claim eligible tasks from the same state.
Runtime work remains: initialize futures, publish events, claim ownership, poll,
and handle completion. Peripheral event timing cannot be compiled in advance.

The candidate has a hard capacity of 16 manifest identities per word. The current
profile union uses all 16 IDs, including the ADC hole. A generated assertion rejects a
larger manifest; do not silently introduce a software-emulated 64-bit atomic.
One word is a hypothesis to benchmark, since unrelated tasks now contend on
the same exclusive-access location.

## Source audit

Before the manifest change, the normal profile in `supren/src/runtime/radio_profile.rs` started ten tracked
core-0 tasks, plus ADC, ADC_PROCESS, and SD_CARD on core 1. That is 13 telemetry
handles, while `TOTAL_TASKS` in `platform/rp2350.rs` was 12. The CPU monitor took
only the first `TASKS` linker handles, omitting one according to linker order.
The generated count and single ordered handle array fix this inconsistency.

`main` and the optional CYW43 runner are additional executor tasks. Mass-storage
mode reuses the USB and storage pools and adds FILE_OP_STUB. Across both modes
there are 15 distinct worker task identities plus the separate ADC IRQ task.
The optional runner is activated by RM2 after asynchronous discovery/init, so
"compile-time known tasks" must mean permanent slots with one-time activation,
not a requirement that every future be initialized before either worker runs.

| Worker identity | Initial core | Current migration behavior |
| --- | --- | --- |
| main | 0 | Remains pinned; returns after boot/status work |
| CPU_MONITOR | 0 | Releases immediately |
| DISPLAY | 0 | Releases at start of task implementation |
| MCP23017 | 0 | Explicit release after initial setup |
| NEOPIXEL | 0 | Explicit release after initial write |
| EMU | 0 | Complete future is Send, but no release call exists |
| AUDIO | 0 | Explicit release after setup |
| USB / USB_MSC_CDC | 0 | Remains pinned; !Send |
| STORAGE | 0 | Remains pinned; !Send |
| CRSF | 0 | Releases at start of task implementation |
| RM2_BLUETOOTH | 0 | Remains pinned; !Send |
| ADC_PROCESS | 1 | Releases at start of task implementation |
| SD_CARD | 1 | No release call; retain current affinity pending Send audit |
| CYW43 runner | 0 | Optional delayed activation; !Send |
| FILE_OP_STUB | 0 | Mass-storage mode only; no release call |

ADC remains core-1 affine at SWI_IRQ_0/P1, outside the packed worker state.
Raster and CRSF interrupt behavior also remain outside this experiment.
EMU's implementation differs from its migration comment. A later, separate
change can release its pin after checking shared runner initialization.

## Compile-time structure

The manifest should generate these distinct counts: worker slot count, IRQ
task count, telemetry row count, and profile activation masks. A single total
must not ambiguously represent all four. Optional tasks retain permanent IDs.

Generate a read-only descriptor per slot with a storage/control pointer,
poll entry point, initial core, execution class, and optional telemetry handle.
Generate initial-core masks, allowed-core masks, and dense telemetry mappings.
Names and poll entry points belong in flash where practical; only the common
hot scheduler body needs deliberate RAM placement.

The third stage supplies the custom static-storage adapter described above.
The constraint that motivated it was: do not promise immutable poll entries through the existing
upstream task macro without implementing the adapter. It hides its pool inside
the generated function, and initializes the poll pointer at activation. Start
with one-time bindings from existing SpawnTokens; eliminate those RAM bindings
only after a custom task macro or exposed static descriptors are implemented.
This allows an incremental backend without simultaneously replacing the task
macro, waker ABI, and timer integration.

For movable tasks, generated registration must require the complete future to
implement Send, as current audited wrappers already do. Changing an eligibility
mask does not make a !Send future movable. Most runtime tasks do not need a
general Spawner: RM2 can receive a typed, one-shot CYW43 activation capability.
The slot and storage exist permanently even if hardware never becomes ready.

## Packed worker protocol

For slot i, bit i is READY and bit i+16 is RUNNING in one AtomicU32.

| RUNNING | READY | Meaning |
| --- | --- | --- |
| 0 | 0 | Sleeping, inactive, or retired; consult lifetime mask |
| 0 | 1 | Ready to claim if live and allowed on this core |
| 1 | 0 | Exclusively owned by one worker |
| 1 | 1 | Exclusively owned, with another poll requested |

There is no separate RUN_QUEUED flag. A wake during a poll leaves READY set,
but RUNNING excludes the task from both workers' candidate sets. Membership
and ownership change together in the same atomic modification order.

Illustrative operations, not drop-in production Rust:

```text
wake(i):
    old = state.fetch_or(ready_bit(i), AcqRel)
    if old had neither ready_bit(i) nor running_bit(i):
        publish_then_sev()

claim(core):
    observed = state.load(Acquire)
    candidates = low16(observed & ~(observed >> 16))
                 & live.load(Acquire) & allowed(core)
    if candidates is empty: return EMPTY
    i = rotate_select(candidates, local_cursor)
    desired = (observed & ~ready_bit(i)) | running_bit(i)
    if compare_exchange_weak(observed, desired, AcqRel, Acquire) fails:
        retry from a new snapshot
    recheck live[i] after successfully acquiring ownership
    if retired: release ownership without polling
    otherwise poll the initialized future

finish_pending(i):
    old = state.fetch_and(~running_bit(i), AcqRel)
    if old had ready_bit(i): publish_then_sev()

finish_ready(i):
    clear live[i] while still owning RUNNING
    drop the future while ownership is retained
    atomically clear running_bit(i) and ready_bit(i)
```

`live` is a small separate mask: inactive -> active -> retired, at most once
per slot. Never reuse a retired slot in this design. Wake-after-retirement
may leave an irrelevant READY bit; live filtering and the post-claim check
must prevent future access. An early live check in wake is an optional fast
path, not the lifetime guarantee.

The post-claim lifetime check matters because a worker may retain a stale
candidate snapshot across a complete poll, retirement, and a late wake. The
packed word can return to its old value (ABA). A successful CAS alone therefore
does not prove the future is still live. Acquire ownership, then revalidate.

Activation must initialize future storage/control records before publishing
live and initial readiness, with release/acquire synchronization. It must
explicitly notify workers even if some stale bit was already set. It need not
support allocating another slot or respawning. Inactive future storage must
never be touched by polling or destruction.

Releasing a boot pin only expands allowed cores. Represent this by one released
mask plus generated initial-core/capability masks. Publish the expansion and
notify workers. The currently executing poll retains RUNNING until it returns,
so release cannot migrate a future halfway through a poll. Preserve existing
release locations in the first firmware comparison.

## Memory ordering and sleep

The ownership CAS needs acquire semantics before accessing the future.
Releasing RUNNING needs release semantics to publish its writes to a later
owner. End every reference into future storage, including the mutable Pin used
for polling, before releasing RUNNING. Later tracing must not retain such a
reference while another core may acquire the task. Wake publication must also
synchronize with a poll consuming that wake.
Initially use AcqRel RMWs, Acquire observations, and explicit publication rules
for lifetime/affinity masks. Any weakening requires a separate proof.

For the first backend, issue SEV whenever a dormant task becomes runnable and
when a pending wake becomes runnable at poll completion. Broadcast is already
what the current worker pender does at the hardware level. Its `wake_idle`
function selects whether to call that broadcast; it does not target one core's
event register. Eliminating idle flags trades simpler correctness for potentially
more peer wakeups. Count empty wakeups before deciding whether to reintroduce
an idle handshake.

`publish_then_sev` is a required architectural operation, not just a Rust
release store followed by arbitrary inline assembly. Verify the Cortex-M33 and
RP2350 publication/barrier requirements so an event cannot be consumed before
the relevant SRAM publication becomes observable. The eventual Rust
implementation and assembly sequence need validation against those requirements.

The worker finds no eligible work using loads, then executes WFE, then rechecks.
An event arriving between the last check and WFE must remain latched. Never
clear an event after that check without rechecking readiness. Do not use a
SEV/WFE/WFE sequence detached from the condition check. Do not attempt an atomic
RMW on an empty worker state: the existing fork documents RP2350 exclusive
operations causing idle spinning. Trace idle accounting must also preserve its
current load/store-only behavior before sleep.

Extra wakeups and spurious CAS failures are allowed. Polling a future twice
concurrently, losing a pending notification, and sleeping indefinitely with
eligible work are not allowed. SEV is a notification, not a memory barrier.

## Fairness and use of both cores

Maintain one plain local rotating cursor per worker, advancing on successful
claims. Use all eligible tasks at the same priority in the initial candidate.
Measure skew: fair task selection does not guarantee equal worker utilization
or guarantee the waking core's peer gets first claim. Current tests explicitly
protect against core 0 claiming peer work before core 1 gets a chance.

The current queue-ownership-specific tests need behavior-level equivalents:
eligible tasks make progress during a long peer poll, core-affine work stays
affine, and sustained mixed loads avoid starvation. Do not quietly drop a
core-balance requirement just because a shared queue has no destination owner.

If shared-state contention or core-0 dominance defeats this candidate, evaluate
preferred-core masks or per-core packed words. Per-core words restore placement
and transfer complexity; they are a fallback to measure, not a free improvement.
Do not use padding based on desktop cache-line folklore: SRAM bus/bank traffic,
exclusive retries, and XIP contention are the relevant hardware measurements.

No worker scheduler preempts a long poll. Keep ADC IRQ preemption and bounds on
worker polls. A static priority for ADC_PROCESS would be a later semantic change
with an explicit starvation policy, not an incidental compile-time optimization.

## ABI and timer compatibility

Keep the standard Waker/TaskRef conversion and integrated TimerQueueItem bridge
initially. A waker cannot simply become an integer task ID while the current
timer bridge casts it to a TaskHeader pointer. Keep stable control-record
addresses even for retired futures. Do not reclaim boot storage in this slice.

Retain current executor-pointer APIs in the compatibility backend. Audit
TaskRef::executor, Spawner::for_current_executor, trace executor IDs, and
wake_task_no_pend before deleting the pointer. Shared worker ownership does not
give these APIs a new meaning automatically. External timer/dependency users
must be checked in addition to direct firmware call sites.

ADC continues through the current affine queue and interrupt pender. Worker
state is not touched by ADC's own scheduling, although the IRQ may wake a worker
consumer through its normal waker. Affine executors must not claim worker bits.

## Required validation

Actual Rust integration tests cover concurrent claims and wakes, retirement
with retained wakers, delayed activation, affinity expansion and permanent
affinity, notification, and fairness. Those passing host tests do not establish
ARM weak-memory correctness. Further testing must cover the implementation's
atomic orderings; RP2350 measurements must verify event/barrier behavior,
interrupt interaction, idle sleep, and core utilization. No CPU performance
or hardware acceptance result is claimed by this document.

## Incremental implementation and acceptance

1. Generate the manifest and distinct counts; correct telemetry sizing and
   retain existing queues. Check normal and mass-storage mode row coverage.
2. Introduce a feature-selected worker backend using existing TaskStorage,
   wakers, timers, tracing, and the ADC executor. Bind each reserved slot once.
3. Port ownership, affinity, delayed activation, retained-waker, self-wake,
   sleep-race, and long-peer-poll tests to the new backend. Add weak-memory
   coverage before claiming memory-order correctness.
4. Run `cargo xtask test`, firmware clippy, release/diagnostics builds, and the
   applicable panic-policy checks for changed paths. Inspect disassembly for
   hot-path RAM placement, barriers, and idle exclusive-access regressions.
5. Compare hardware builds using `smp-adc-validation.md` workloads. Keep clocks,
   workload, peripherals, and diagnostics identical. Retain exact ELF/map/hash.
6. The third-stage experimental feature now removes unused headers/bindings and
   replaces trace hash lookups with direct manifest associations. Retain the
   default queue backend until hardware acceptance. Measure RAM after adding all
   required descriptors and masks; removed field sizes alone overstate savings.

Capture per-core scheduler cycles, poll/wake counts, wake-to-poll latency,
empty wakeups, exclusive retry counts, task starvation/max poll gaps, ADC
lateness/loss, audio underruns, USB responsiveness, and linked code/data RAM.
Separate lightweight release counters from expensive diagnostics so the
instrumentation does not dominate or change the claimed result.

The existing October 30 map has approximately 4,178 bytes of contiguous
RAM-resident executor code from placement_target through the queue consumers,
and 256 bytes for TRACE_TASKS. These are opportunities, not promised savings.
The earlier 20-50% scheduler-CPU estimate remains an unmeasured hypothesis.
Do not translate fewer source-level atomics into a firmware speedup claim.

Acceptance requires no correctness/timing regressions and a measured benefit
that justifies maintaining the backend. A booting prototype is insufficient.
Startup-future reclamation, timer redesign, fixed-recipient synchronization,
stack shrinking, and new task priorities are independent later experiments.

## Primary references

- [Rust atomic operations and ordering](https://doc.rust-lang.org/core/sync/atomic/type.AtomicU32.html).
- [Arm event register and WFE behavior](https://support.arm.com/documentation/ka001269/latest/).
- [RP2350 hardware reference](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf).
- Repository implementation: `vendor/embassy-executor/SUPREN_PATCHES.md`,
  `src/raw/mod.rs`, and `src/raw/run_queue.rs`; `vendor/embassy-rp/src/executor.rs`;
  `supren/src/runtime/radio_profile.rs`; `supren/crates/task-runtime/src/trace.rs`.
