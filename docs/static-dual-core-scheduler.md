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
