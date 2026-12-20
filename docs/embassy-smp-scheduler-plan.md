# Embassy SMP Scheduler And Preemption Plan

## Objective

Keep working dual-core SMP worker scheduler. Add two small, core-affine
interrupt executors: medium priority for ADC ring service, high priority for
audio hardware service. Implement and measure ADC first because ADC overruns
remain reproducible under display/game load. Audio moves after ADC validation.

### Current implementation checkpoint

- Workers use explicit `new_for_core`. Raw `Executor::new` creates a private
  affine executor, excluded from worker placement and stealing.
- Affine polling consumes one ready batch. Tasks still need bounded polls.
- ADC service runs on **core 1, SWI_IRQ_0, P1**. Peripheral initialization runs
  in thread mode before interrupt executor start. No audio IRQ executor exists:
  the audio task decodes straight into a 23 ms I2S DMA ring, so the whole
  ring is slack against late polls (Drone City keeps both cores drawing).
- ADC IRQ copies at most one complete 256-sample (512-byte) block per
  activation and publishes it overwrite-latest (`Signal`, own dedicated
  hardware spinlock — not a FIFO; see design correction in
  [ADC validation record](smp-adc-validation.md)). DMA keeps its four-block
  endless ring. Cursor/time checks discard a copy if DMA could have
  overwritten it.
- `ADC_PROCESS` is a `Send` worker task. It averages copied samples, reads
  calibration settings, normalizes, and publishes stick values.
- Nested CPU accounting excludes interrupt executor time from parent worker
  time. Host tests cover nested priorities, tick wrap, and migration.
- RP interrupt pender already routes remote wakes through SIO FIFO tokens.
  Worker wakes still use `SEV`. No BELL change belongs in current slice.
- Reset-time core-0 stack paint and pre-launch core-1 stack paint are enabled.
  Halted-dump high-water capture is documented in [stack budget](stack-budget.md).
  Hardware stack margins and stress acceptance remain unverified.
- Initial user hardware run: approximately 1500 seconds (25 minutes) of shuffle
  audio playback, with no observed issues. Counter values and stack/latency
  measurements were not supplied; full stress gates remain open.
- `cargo xtask test` includes ownership transitions, affine isolation, reverse
  worker startup, duplicate/self wakes, and stealing from a busy worker.

### ADC first slice

ADC DMA needs no per-block rearm. Publishing a ring index alone cannot protect
samples from overwrite during a delayed worker poll. IRQ copies one completed
block into CPU-owned storage. One complete DMA block stays in reserve when
available to absorb late/early service jitter; only excess backlog is skipped.

**Handoff to the worker is overwrite-latest, not a FIFO** (corrected after
initial implementation — see [ADC validation record](smp-adc-validation.md)
for the full reasoning). This device emits stick reports on a fixed 1kHz
cadence; a worker that falls behind must skip straight to the newest sample,
never work through a backlog of increasingly stale ones. A FIFO here would
trade "never miss a block" for "sometimes report stale positions late," which
is backwards for a fixed-rate command stream. The IRQ publishes via
`embassy_sync::signal::Signal` on a dedicated hardware spinlock (not the
shared global one — this is the hottest handoff in the firmware at 1kHz, and
sharing the global lock measurably dragged up unrelated tasks); the worker
always wakes to whatever is freshest. IRQ never awaits anything either way.

CPU page counters:

- `ADC O`: observed DMA loss/resynchronization or rejected overwritten copy.
  It counts detected events, not an exact number of lost samples.
- `ADC S`: excess complete ring blocks skipped while retaining one reserve.
- `ADC H`: a sample overwritten before the worker ever read it — i.e. an
  input sample that got skipped, not lost data needing recovery. Nonzero
  under load is expected and healthy; it's the visible cost of never
  buffering, not a defect to drive to zero.

Only worker reads settings or performs floating-point processing. ADC task and
IRQ priority stay fixed during this comparison; audio moves after ADC validation.

SMP and preemption solve different problems:

- SMP lets ready worker tasks run on either core between polls.
- Interrupt executor bounds latency when both workers are inside long polls.
- Neither provides time slicing. Worker futures must still yield.

## Current Baseline

Current firmware already has:

- One thread-mode worker executor on each RP2350 core.
- Per-worker pinned and migratable queues.
- Wake-time idle-aware placement.
- Work stealing while peer runs long poll.
- Atomic exclusion preventing concurrent polls of one task.
- Boot pinning for sensitive hardware initialization.
- Migratable audio task after audited setup.
- Stable audio under current hardware stress testing.

Plan does not replace those mechanisms unless tests expose defect.

### Current Task Migration Audit

```text
Task                         Current policy
main_loop                    migratable from first poll
cpu_monitor                  migratable from first poll
adc IRQ service              affine on core 1, SWI_IRQ_0, P1
adc processing               migratable from first poll
display                      migratable after display/PIO setup
mcp23017                     migratable after I2C setup
neopixel                     migratable after first PIO write
audio producer               migratable after SD/FAT setup via audited Send wrapper
audio playback               migratable from first poll; complete future is Send
USB / USB mass storage       affine; complete USB/FAT futures are !Send
storage                      affine; sequential-storage future is !Send
RM2 runner / Bluetooth       affine; CYW43 futures are !Send
```

Affine driver owners do not prevent SMP. They reserve only their own polls.
Making them migratable requires splitting driver ownership from migratable
request processing or making upstream futures `Send`; scheduler cannot safely
erase `!Send`.

## Goals

1. Validate bounded ADC ring service under display/game load, then evaluate
   I2S service only after ADC and stack acceptance gates pass.
2. Keep SD, FAT, WAV parsing, UI, USB, and logging in worker context.
3. Preserve exactly one poll owner for each worker task.
4. Keep interrupt tasks core-affine.
5. Make physical core and executor class explicit.
6. Measure interrupt duration, worker starvation, stack use, deadline misses,
   and scheduler overhead.
7. Add further preemptive tasks only after measured benefit.

## Non-Goals

- No general priority scheduler.
- No time slicing.
- No interrupt-task migration.
- No scheduler cancellation API.
- No packed task-state rewrite without failing evidence from current state.
- No new SIO FIFO protocol or BELL optimization without measured wake-path cost.
- No blanket permission to migrate arbitrary `!Send` futures.
- Validate medium ADC service before enabling high audio service.

## Current Architecture: ADC Slice

```text
Core 0 worker <---- placement / stealing ----> Core 1 worker
                                                | ADC_PROCESS
                                                | averages / settings / normalize
                                                ^
                                    overwrite-latest Signal (own spinlock)
                                                |
                                        SWI_IRQ_0, priority P1
                                                | ADC service, core-affine
                                                v
                                        ADC + DMA_CH3 endless ring
```

Core 1 owns ADC initialization and IRQ service. Existing affine hardware tasks
keep their owners. Worker identity uses `new_for_core(core)`; private affine
executors use `raw::Executor::new(context)`. No additional executor-config or
task-policy abstraction is needed for this slice.

`Future: Send` remains default migration requirement. Audited `!Send` migration
stays local to task-specific wrappers with adjacent safety rationale.

Audio sections below describe **future work**, after ADC validation. IRQ number,
core, and priority must be chosen from measured load; `SWI_IRQ_0` already serves
ADC and cannot also be bound to an independent audio executor.

## Audio Split

### Worker Producer

Existing audio producer keeps:

- SD and FAT access.
- WAV parsing and sample conversion.
- Volume scaling.
- Track selection and file operations.
- Filling static audio blocks.

Producer publishes complete blocks through static SPSC queue. Producer never
touches live DMA cursor after service starts.

### Interrupt Service

New `audio_i2s_service_task` does only:

1. Read DMA cursor.
2. Consume at most one bounded block fragment.
3. Copy at most `AUDIO_IRQ_COPY_WORDS` into I2S ring.
4. Advance atomic/SPSC indices.
5. Advance start, drain, or stop state by one non-blocking step.
6. Update atomic counters.
7. Await next timer or producer notification.

Initial bound:

```rust
const AUDIO_IRQ_PERIOD_US: u64 = 1_000;
const AUDIO_IRQ_COPY_WORDS: usize = 64;
```

44.1 kHz stereo packed into one `u32` consumes about 45 words per millisecond.
64-word service bound provides margin while keeping poll short. Change only from
measurements.

### Forbidden In Interrupt Context

- FAT or SD operations.
- Allocation.
- Formatting or logging.
- Floating-point processing.
- Unbounded loops.
- Busy-waiting for DMA.
- Async mutex shared with worker tasks.
- Waiting for worker result needed to finish current poll.
- Future drop that blocks or spins.

### DMA Stop Refactor

Current `PioI2sRing::stop()` may spin while DMA abort completes. Interrupt task
must use non-blocking state transitions instead:

```rust
fn begin_stop(&mut self);
fn stop_complete(&self) -> bool;
fn finish_stop(&mut self); // valid only after stop_complete()
```

Interrupt task checks completion once per activation. It never clears FIFO,
restarts PIO, or reuses ring until DMA reports idle.

## SPSC Audio Queue

Use fixed static storage. One worker producer, one core-affine interrupt
consumer.

Required properties:

- Producer publishes fully initialized block with Release store.
- Consumer observes published block with Acquire load.
- Consumer releases slot only after final sample copy.
- Producer never overwrites owned consumer slot.
- Queue contains end-of-stream descriptor; no special shared side channel.
- Queue-full behavior remains worker await, never IRQ spin.
- Queue-empty behavior remains silence/underrun accounting, never stale replay.

Start with two slots. Increase only when measured SD latency requires it.

## Worker Scheduler Invariants

Keep current state layout until model tests find defect. Required behavior:

- At most one core polls one task.
- Accepted wake eventually produces poll unless task completes.
- Task occupies at most one intrusive queue link.
- Running task never migrates.
- Affine task never runs on other core.
- Wake during poll records notification and requeues after poll ownership ends.
- Sleeping worker cannot miss empty-to-nonempty transition.
- Interrupt executor cannot steal or receive worker task.

Clarify core fields in code and telemetry:

```text
home_core      affine spawn location
last_core      core that most recently polled task
queued_core    queue currently containing task, valid only while queued
```

Do not overload one `OWNER_CORE` field with all three meanings.

## Wake Path

Worker wakes use `SEV`. RP `InterruptExecutor::start` records physical core in
pender context. Local wake pends NVIC; remote wake uses existing SIO FIFO token
routing. Verify remote timer wake under stress before treating latency gate as
passed. Add directed BELL only if measurements justify replacing current path.

## Stack Rule

### Game storage work before preemption

Game stack reduction uses final-storage construction and reusable game-owned
workspace. Do not reduce chess search depth as a substitute for fixing storage.

- `ActiveGame` now holds initialized/uninitialized session slots. Host installs
  the variant first, then calls `GamePlugin::init_session` at the final payload
  address. Failed construction never exposes or drops an uninitialized game.
- Several large games now override `init_session` (including Hot Wax, chess,
  Celeste, Celeste 2, Cursed Flail, Fissure Blade, and others). Remaining default
  value constructors and nested field constructors still require stack review.
- Hot Wax is first field-wise conversion, including its nested game state.
  Release ARM constructor frame is approximately 23 KiB; table and scratch
  constructors still dominate. This is progress, not the final stack budget.
- Next: initialize remaining large Hot Wax tables/scratch in their fields,
  then convert other large session constructors through the same hook.
- Runtime workspace is separate work: chess still allocates move lists during
  recursive search and moves its position out of stored state. Convert to
  borrowed persistent state and an explicit resumable search workspace.
- Keep current core stacks until constructor and runtime call-chain usage,
  including nested interrupts, has been measured on hardware.

Interrupt executor preempts worker on same physical stack. Required budget:

```text
maximum worker poll stack
+ maximum nested hardware ISR stack
+ maximum ADC interrupt poll stack
+ maximum audio interrupt poll stack
+ guard margin
```

ADC executor is already enabled; measured high-water marks remain an open
acceptance gate for this implementation. Keep at
least 8 KiB observed margin during stress run. Any nested priority addition
requires new combined measurement.

## Telemetry

Add counters before behavior change:

- Audio underruns.
- ADC DMA overruns.
- Audio service activations.
- Maximum audio service duration.
- Maximum audio wake-to-poll latency.
- Maximum worker poll duration per task.
- Deadline miss count and maximum lateness.
- Scheduler cycles per core.
- Task migration count.
- Work-steal count.
- Interrupt executor total runtime.
- Worker run counts/rates.
- DMA stop requests and delayed completions.
- Core stack high-water marks.

IRQ path writes atomics only. Worker telemetry formats and displays snapshots.

Counter definitions:

- `Migrate` increments on destination core when task's polling executor differs
  from executor used for its previous poll.
- Task-line `g` shows same migration rate for that task only.
- `Steal` increments on thief core for each task removed from busy peer's
  migratable queue.
- Both values shown on CPU page are rates normalized to one-second report
  window, matching task run counts.
- `Audio U` is cumulative. It increments once per stream when DMA cursor
  reaches or crosses producer cursor.
- `StopD` is cumulative. It increments once per DMA stop operation requiring
  another activation after spin-wait budget expires.
- `ADC Overrun` is cumulative. It increments when DMA overwrites unread ADC
  samples, then consumer resynchronizes to newest complete block.

Initial heavy-load observation:

- About 400 migrations per second into each core.
- About 60-70 stolen tasks per second on each core.
- Audio and display task migrations exceeded logical iteration rates because
  each iteration contains several await boundaries.
- Audio underruns and delayed DMA stops remained zero.
- ADC DMA occasionally overran its four-millisecond ring.

Most migrations were therefore eager wake placement, not work stealing. Worker
placement now retains previous core unless that core is inside another task
poll and peer is idle. This keeps long-poll rescue while reducing cache churn.

Game-entry regression history:

- Earlier recovery changed executor identity and core1 stack size together, so
  historical crash cause remains unisolated.
- Current code uses explicit identity and retains 128 KiB core1 stack, plus a
  compile-time size guard tied to active-game storage.
- Earlier A/B notes were not a recorded hardware acceptance result. Current
  reset/pre-launch painting needs fresh game-entry stress validation.

## Stress Workload

Repeatable hardware test:

1. Continuous 44.1 kHz stereo WAV playback.
2. Rapid track changes every 2-5 seconds.
3. Stick-input screen with worst measured display cost.
4. ADC and MCP tasks at production rates.
5. USB telemetry polling and file listing during playback.
6. RM2/Bluetooth active when hardware present.
7. At least 30 minutes per comparison build; two-hour final soak.

Capture same telemetry for baseline and interrupt-executor firmware.

## Acceptance Gates

Audio interrupt slice lands only if all gates pass:

- Zero crashes during two-hour final soak.
- Zero concurrent-poll invariant violations.
- Zero stale-ring reuse events.
- Audio service maximum poll duration below 50 us.
- Audio wake-to-poll maximum below 250 us under stress.
- Zero audio underruns after initial stream start.
- ADC, MCP, and audio producer rates regress less than 1%.
- Display frame rate regresses less than 1 FPS.
- Scheduler overhead increases less than 1 percentage point per core.
- At least 8 KiB measured stack margin on each core.

If latency improves but another gate fails, fix measured failure before enabling
the next priority executor.

## Implementation Status And Next Steps

### 1. Current instrumentation and scheduler groundwork

- [x] Worker/audio/ADC telemetry, migration and steal counters.
- [x] Explicit worker identity and private affine executor isolation.
- [x] Nested executor CPU accounting and host tests.
- [x] Core-1 interrupt executor and existing cross-core wake routing.
- [x] Reset/pre-launch stack painting and halted-dump high-water reader.
- [ ] Hardware stack margins and IRQ duration/latency measurements.
- [ ] Baseline/comparison report with recorded hardware results.

### 2. ADC implementation and validation — current slice

Handoff design corrected from a 4-slot FIFO to overwrite-latest (`Signal` on
a dedicated spinlock) after implementation — see
[ADC validation record](smp-adc-validation.md) for why and for the current
measured results. Most gates below are met as measured; poll-duration is not,
and unexplained; stack margins remain uncaptured.

- [x] Move ADC peripheral setup out of IRQ polling.
- [x] Bound service to one complete sample block, retaining one DMA reserve.
- [x] Copy into CPU-owned handoff; publish overwrite-latest, not FIFO.
- [x] Move averaging, settings access, normalization to migratable worker.
- [x] Separate DMA loss, stale-ring drops, and worker-handoff-skip counters.
- [x] Host tests for ring wrap, delayed reads, preemption during copy,
      overwrite-latest handoff, and sequence-gap accounting across wrap.
- [x] Hardware validation using [ADC validation record](smp-adc-validation.md)
      — partial: repeated short captures plus one ~11 min soak, not the full
      two-hour run below.

ADC gates:

- Zero crashes, invalid copied blocks, or concurrent task polls in two-hour soak.
  **Not yet run at full duration** — longest soak so far ~11 minutes, zero
  crashes observed in that window.
- Zero ADC DMA loss events under specified workload after startup. **Met** —
  0 in every capture this session.
- ADC service maximum poll duration below 50 us. **Not met** — measured
  199-371us, unexplained by the documented per-block work alone; needs
  dedicated investigation, not yet done.
- Maximum timer-deadline lateness below 250 us. **Met** — measured 74-124us.
- ~~ADC_PROCESS sustains 1000 blocks/sec after startup with zero handoff
  drops.~~ **Superseded** — wrong target for an overwrite-latest design;
  handoff skips under load are now expected/healthy, not a defect.
- At least 8 KiB observed stack margin on both cores. **Not measured.**
- ADC processing, MCP, audio producer rates regress less than 1%; display less
  than 1 FPS; scheduler overhead less than 1 percentage point per core.
  **Roughly met** by same-session comparison (MCP23017 ended at or better
  than its pre-session baseline) but not isolated from other changes landed
  in the same session, so not a clean measurement.

### 3. Remaining worker model coverage

- [x] Production ownership transitions; wakes before/during/after poll.
- [x] Duplicate wakes and competing-poll notification preservation.
- [x] Affine isolation, reverse startup, boot-pin release, and busy-peer stealing.
- [ ] Sleep-entry wake race.
- [ ] Queue-link, affinity, eventual-poll assertions in randomized stress model.

### 4. Audio only after ADC and stack gates

- [x] Non-blocking DMA stop in existing playback worker: abort once, check
      BUSY once per attempt, sleep 1 ms between attempts, reset PIO after idle.
      No IRQ split introduced; hardware stop/skip/underrun checks remain pending.
- [ ] Static two-slot SPSC producer queue.
- [ ] Bounded I2S service split from worker SD/FAT producer.
- [ ] Remove logging and floating-point work from IRQ path.
- [ ] Repeat stack measurement with combined nested priorities.
- [ ] Pass audio acceptance gates above against recorded baseline.

### 5. Measurement-driven follow-up

Continue large game constructor/runtime stack reductions from frame reports.
Do not reduce chess search depth to hide stack problems. Keep stack sizes until
combined call chains and hardware high-water marks justify changes.

BELL routing, additional IRQ executors, and scheduler-state rewrites require
measured need or failing invariants. No scheduler redesign is pending by default.

## Delivery Rules

- One behavior change per commit; each phase builds and boots.
- No permanent dual-scheduler feature matrix.
- Safety rationale beside audited `!Send` wrappers.
- New interrupt task needs written poll bound and forbidden-operation audit.
- Host tests and build success do not imply hardware acceptance.

## Review fixes: USB recovery and input initialization

- CDC file operations carry internal request IDs across dispatcher restarts.
  A late SD reply from a timed-out request cannot satisfy its successor.
  A timeout still does not roll back an SD operation already in progress.
- MSC deadlines apply to individual USB packet waits (five seconds idle),
  never to the full command or an SD transaction. SD multi-block operations
  finish before reset is observed. Transport errors abandon the command and
  wait for BOT reset or a USB reset/deconfiguration before accepting another
  CBW. Reset generations also retain resets arriving during SD work.
  Existing limitations around full stall-based BOT conformance remain.
- ADC handoff remains overwrite-latest on spinlock 0. Worker sequence gaps
  replace the racy producer `signaled()` check; skips become visible on the
  next reception.
- MCP initialization retries the complete configuration ten times, with
  5 ms between failures. Failed primary initialization disables the task;
  failed secondary initialization disables its reads and interrupt waits.

Host regressions compile the production file service, MCP driver, and MSC
transport against controllable peripherals. They cover late replies, each MCP
configuration write failing once, permanent I2C failure, resets during SD
reads/writes, USB errors, reset notifications, and USB inactivity beyond five
seconds without cancellation of an active SD transaction.

Hardware checks still needed: interrupted mass-storage reads/writes followed
by host reset/reconnect, normal CDC file operations, and ADC telemetry under
audio/UI load. No hardware validation claimed for these fixes.


### Audio DMA stop follow-up

Removed the 100,000-iteration busy wait from `PioI2sRing`. Playback requests
abort once through `begin_stop`, then calls `try_finish_stop` with 1 ms async
waits while DMA remains busy. FIFO, shift-state, and PC reset stay after the
idle acknowledgement. The caller retains ring ownership until completion;
there is no timeout path that clears/restarts a still-active DMA ring.

`dma_stop_delays_total` now counts stops needing any async wait, once
per stop. Previously it counted exhaustion of the spin budget, so old/new
totals are not directly comparable. This change bounds stop-path CPU work;
normal playback CPU savings have not been measured.

Hardware validation pending: repeated play/stop, rapid track skips, shuffle
transitions, and underrun recovery. Check audio output, ADC loss counters, and
maximum AUDIO_PLAYBACK poll time. IRQ-service and stack gates remain open.


## RAM reductions: USB, renderer scratch, display cache (2026-09-18)

Stack reservations remain unchanged. Matching release diagnostic builds
(`cargo xtask build-diagnostics`) measured main RAM as follows:

| Stage | Main RAM | Incremental saving |
| --- | ---: | ---: |
| Baseline | 407.76 KiB | — |
| Shared USB task pool | 390.94 KiB | 16.82 KiB |
| Target-sized renderer scratch | 370.30 KiB | 20.64 KiB |
| Right-sized glyph cache | 362.30 KiB | 8.00 KiB |

Total saving: 45.46 KiB. Option 6's `probe-release` profile separately
measured 362.26 KiB / 512 KiB (70.75%). These figures exclude separate SRAM8/9
regions and do not measure live stack usage. Core 0 stack uses remaining main
RAM; core 1's 128 KiB reservation is included in the totals.

- Normal USB and mass-storage boot now spawn the same one-slot Embassy task.
  An exclusive async branch stores either future. Both underlying protocols,
  their initialization delays, and normal-mode task registration stay intact.
  No unsafe overlay or runtime mode switch was introduced.
- Renderer scratch is derived from `size_of::<CommandSink<1400>>()`, the
  largest current production batch. Embedded layout needs 27.36 KiB instead
  of 48 KiB. Every pipeline instantiation checks capacity/alignment at compile
  time. Existing command limits and rendering order remain unchanged.
- Display glyph cache retains 32 slots but reserves 72 ink offsets per glyph
  instead of 200. Exhaustive sweeps of all glyphs in actual small, large, and
  medium UI fonts measured peaks of 20, 68, and 32. Tests cover cache misses,
  hits, and unsupported-character fallback against uncached drawing.
  Display task pool shrank from 76.23 to 68.23 KiB.

Validation: full `cargo xtask test`, `cargo xtask clippy`, and release RTT
diagnostic builds passed. Option 6 was exercised with a no-op probe runner;
no device was flashed. Hardware checks remain: normal USB, mass-storage
boot/read/write/reset, and UI/game rendering.


### Audio DMA ring alignment

The 512-word I2S ring uses a 2,048-byte DMA wrap. Its old 8,192-byte
alignment padded the Rust type to 8 KiB. Matching alignment to the wrap
boundary reduces storage to 2 KiB without changing samples or buffering time.
Compile-time checks require power-of-two bytes, matching alignment, and no
struct padding.

Matching release diagnostic builds: 362.30 -> 356.30 KiB main RAM
(69.59%), exactly 6 KiB saved. Linker map confirms the ring occupies 2,048
bytes at an address divisible by 2,048. User reports continued hardware
operation after this change.

### Unused CYW43 Wi-Fi queue storage

RM2 uses Bluetooth and discards the network device. The local CYW43 0.7.0
patch reduces Wi-Fi RX/TX queues from four slots each to one each, the minimum
accepted by the channel. Ethernet RX remains nonblocking when full; Bluetooth
retains its independent four RX/four TX buffers and unchanged transport code.
Patch provenance and upgrade checks: [CYW43 patch notes](../vendor/cyw43/KAMENO_PATCHES.md).

`CYW43_STATE` shrank from 21,000 to 11,880 bytes, saving 8.91 KiB directly.
Matching release diagnostic builds report main RAM falling from 356.30 to
346.30 KiB (67.64% of 512 KiB), including linker-layout savings. Core stack
reservations remain unchanged.

Validation: `cargo xtask test`, `cargo xtask build-diagnostics`, and
`cargo xtask clippy` passed. New host regressions exercise network queue
saturation/recycling and Bluetooth TX capacity/HCI bytes while Wi-Fi RX is
full. RM2 detection, advertising, sustained Bluetooth operation, and startup
without a module still require hardware validation. Firmware was not flashed.

### Hot Wax initialization framebuffer reuse

Circle-table generation now borrows the session's existing 8 KiB indexed
framebuffer instead of reserving a second static framebuffer and spinlock.
The in-place constructor initializes that field before borrowing it; restart
also reuses it. Table generation still calls the same circle rasterizer and
clears the framebuffer before returning. Normal drawing repaints it afterward.

Matching release diagnostic builds: 346.30 -> 338.30 KiB main RAM
(66.07%), exactly 8 KiB saved. Linker map contains no `CIRCLE_FB`; display
future storage and core stack reservations remain unchanged. The host
regression checks all 32 radii against rasterized pixels and verifies that
reusing a dirty framebuffer leaves it cleared. `cargo xtask test`,
`cargo xtask build-diagnostics`, and `cargo xtask clippy` passed. Hardware
entry/restart/exit validation remains pending; firmware was not flashed.

### Compact Hot Wax circle half-widths

The 33×33 circle table now stores `u8` half-widths instead of `i32`.
Generation guarantees 0..=32; rendering widens each value to `i32` before
coordinate arithmetic. Circle generation, table dimensions, and game behavior
are unchanged. The exhaustive raster comparison checks every used radius/row.

Release diagnostic linker map: display task storage fell from 68.23 to
65.04 KiB, saving 3,264 bytes after alignment. Current main RAM is 329.46 KiB
(64.35%). The preceding map already included other RAM changes since the
338.30 KiB measurement above, so that entire difference is not attributable
to this table change. Core stack reservations remain unchanged.

Validation: `cargo xtask test`, `cargo xtask build-diagnostics`, and
`cargo xtask clippy` passed. Hot Wax lighting/gameplay checks remain pending
on hardware; firmware was not flashed.
