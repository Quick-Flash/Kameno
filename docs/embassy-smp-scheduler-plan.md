# Embassy SMP Scheduler And Preemption Plan

## Objective

Keep working dual-core SMP worker scheduler. Add one small, core-affine
interrupt executor for audio service. Measure result before adding more
priority levels, directed cross-core wakes, or scheduler state machinery.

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
- Migratable audio producer and I2S playback tasks after audited setup.
- Stable audio under current hardware stress testing.

Plan does not replace those mechanisms unless tests expose defect.

## Goals

1. Give I2S ring service bounded wake-to-poll latency under full display and
   application load.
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
- No SIO FIFO protocol while `SEV` or one local SWI meets latency target.
- No blanket permission to migrate arbitrary `!Send` futures.
- No second interrupt executor during first audio experiment.

## Target Architecture: First Slice

```text
Core 0                                      Core 1
+--------------------------------+          +-----------------------------+
| SWI_IRQ_0 Interrupt Executor   |          | Worker Executor             |
| audio_i2s_service_task         |          | migratable + affine queues  |
+--------------------------------+          +-----------------------------+
| Worker Executor                |<-------->|
| migratable + affine queues     | placement/stealing
+--------------------------------+

Worker audio producer
    |
    | static SPSC audio blocks
    v
Core-0 audio I2S service
    |
    | bounded ring writes / DMA state
    v
PIO1 + DMA_CH5
```

Core 0 owns initial interrupt executor because I2S/DMA setup and interrupt
routing already originate there. This avoids cross-core IRQ handoff in first
experiment. Worker tasks remain free to migrate.

## Explicit Executor Identity

Replace address/registration-order core discovery with explicit metadata:

```rust
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ExecutorClass {
    Worker,
    Interrupt { priority: u8 },
}

#[derive(Clone, Copy)]
pub struct ExecutorConfig {
    pub core: u8,
    pub class: ExecutorClass,
}
```

Initial fixed instances:

```text
WORKERS[0]
WORKERS[1]
AUDIO_IRQ_EXECUTOR(core=0, irq=SWI_IRQ_0, priority=P0)
```

Rules:

- Worker placement and stealing inspect `WORKERS` only.
- Interrupt executor drains only its own queue.
- Worker never drains interrupt queue.
- Interrupt executor never drains worker queue.
- Core identity never depends on executor address or startup order.

Identity change must preserve current scheduling behavior before audio moves.

## Task Policies

```rust
pub enum TaskPolicy {
    WorkerMigratable,
    WorkerAffine { core: u8 },
    InterruptAffine { core: u8, priority: u8 },
}
```

Initial assignments:

```text
audio_i2s_service_task  InterruptAffine(core=0, P0)
audio_task              WorkerMigratable after boot setup
display_task            WorkerMigratable after boot setup
adc_task                WorkerMigratable
main_loop_task          WorkerMigratable
USB/RM2/storage         unchanged until separate audits
```

`Future: Send` remains default migration requirement. Audited `!Send` migration
stays local to task-specific wrappers with safety rationale beside wrapper.
Do not add general `spawn_migratable_unchecked()` API yet.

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

First slice keeps current worker wake mechanism.

Interrupt task wake:

```text
timer/producer wake
    -> enqueue interrupt task
    -> pend core-0 SWI_IRQ_0
    -> interrupt executor polls bounded task
```

Directed SIO BELL wake becomes separate optimization only when measurements
show broadcast `SEV` or current pender contributes meaningful overhead or
latency. Prefer RP2350 BELL over tokenized FIFO because BELL is intended for
core notification and does not consume shared FIFO message namespace.

## Stack Rule

Interrupt executor preempts worker on same physical stack. Required budget:

```text
maximum worker poll stack
+ maximum nested hardware ISR stack
+ maximum audio interrupt poll stack
+ guard margin
```

Measure high-water marks on both cores before enabling audio executor. Keep at
least 8 KiB observed margin during stress run. Any nested priority addition
requires new combined measurement.

## Telemetry

Add counters before behavior change:

- Audio underruns.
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

If latency improves but another gate fails, fix measured failure. Do not add
second priority executor or scheduler rewrite.

## Implementation Phases

### Phase 1: Instrument Current Firmware

- Add telemetry listed above.
- Add stack high-water instrumentation.
- Add repeatable stress procedure and capture baseline.
- No scheduling behavior change.

Gate: baseline report checked into `docs/`.

### Phase 2: Explicit Executor Identity

- Add explicit worker core/class configuration.
- Remove address and first-registration identity inference.
- Keep current queues, placement, stealing, and boot pins unchanged.
- Update trace records.

Gate: same stress results within normal run-to-run variance.

### Phase 3: Worker Model Tests

- Extract state transitions into host-testable model where needed.
- Test wake before/during/after poll.
- Test duplicate concurrent wakes.
- Test steal while peer polls.
- Test sleep-entry wake race.
- Test startup-order variation.
- Assert invariants listed above.

Gate: randomized stress model completes without invariant failure.

### Phase 4: Core-0 Interrupt Executor Skeleton

- Bind `SWI_IRQ_0` on core 0.
- Register executor explicitly as `Interrupt { priority: P0 }`.
- Spawn test task that increments counter and immediately awaits.
- Verify worker placement and stealing never inspect IRQ executor.
- Measure empty and active interrupt cost.

Gate: no workload task moved yet; overhead and stack within acceptance limits.

### Phase 5: Non-Blocking Audio Service

- Replace blocking I2S stop with begin/check/finish state machine.
- Add static two-slot SPSC audio queue.
- Split I2S ring maintenance from SD/FAT producer.
- Move only bounded service into interrupt executor.
- Remove logging from service path.

Gate: all audio acceptance gates pass against Phase 1 baseline.

### Phase 6: Decide Next Work From Measurements

Possible outcomes:

- Keep one audio interrupt executor and stop.
- Move minimal ADC DMA bookkeeping into same or separate affine executor if ADC
  latency remains outside budget.
- Add core-1 interrupt executor only when core-1 workload needs preemption.
- Add directed BELL wake only when wake cost remains material.
- Revisit worker ownership state only when tests expose defect or measurable
  atomic cost.

No outcome is automatic.

## Delivery Rules

- One behavior change per commit.
- Firmware builds and boots after every phase.
- Keep rollback through commits; no permanent dual-scheduler feature matrix.
- Safety rationale sits beside every audited `!Send` wrapper.
- Hardware-affine endpoint stays affine unless migration has measured benefit.
- New interrupt task needs written poll bound and forbidden-operation audit.
- Optimization follows measurement.

## First Implementation Slice

Implement Phase 1 only:

1. Audio underrun counter.
2. Per-task maximum poll duration.
3. Migration and steal counters.
4. DMA delayed-stop counter.
5. Core stack high-water marks.
6. Baseline stress report.

Then implement explicit executor identity without changing scheduling behavior.
