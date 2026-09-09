# Embassy SMP Scheduler Plan

## Goals

- Run one normal worker executor on each RP2350 core.
- Let normal migratable tasks run on either core and migrate only between polls.
- Run latency-critical driver work in interrupt executors that preempt normal workers.
- Keep common scheduling path core-local.
- Avoid global ready queue and continuously contended scheduler lock.
- Send cross-core notifications only when work crosses core boundary.
- Preserve exactly one polling owner for every task.
- Support audited core-neutral futures without requiring Rust `Send` at scheduler boundary.

## Target Architecture

```text
Core 0                                      Core 1
+------------------------+                 +------------------------+
| High IRQ Executor      |                 | High IRQ Executor      |
| audio/ADC/critical I/O |                 | critical I/O           |
+------------------------+                 +------------------------+
| Worker Executor        |<--------------->| Worker Executor        |
| normal ready queue     | migration/IPI   | normal ready queue     |
+------------------------+                 +------------------------+
             \                              /
              +---- shared task storage ----+
```

High IRQ executors preempt worker executors. Worker tasks migrate between cores only between polls. Scheduler uses no periodic time slicing.

## Executor Identity

Replace self-discovered executor table with explicit configuration:

```rust
pub enum ExecutorClass {
    Worker,
    Interrupt { priority: u8 },
}

pub struct ExecutorConfig {
    pub core: CoreId,
    pub class: ExecutorClass,
}
```

Use fixed registry:

```text
WORKERS[0]
WORKERS[1]
IRQ_EXECUTORS[0][priority]
IRQ_EXECUTORS[1][priority]
```

Worker scheduler may inspect only `WORKERS`. Interrupt executor drains only its own queue. Executor address and first-poll order must not determine core identity.

## Task Policy

```rust
pub enum TaskPolicy {
    WorkerMigratable,
    WorkerAffine(CoreId),
    InterruptAffine {
        core: CoreId,
        priority: u8,
    },
}
```

Possible later extension:

```rust
InterruptMigratable {
    affinity: CoreMask,
    priority: u8,
}
```

Do not implement interrupt-task migration initially. IRQ ownership transfer requires peripheral quiescence, pending IRQ handoff, waker replacement, and old-core ISR exclusion.

## Task State

Pack scheduler state into one `AtomicU32` where practical:

```text
SPAWNED
QUEUED
RUNNING
NOTIFIED
OWNER_CORE
TASK_CLASS
```

Normal execution:

```text
WAITING(C0)
    | wake
    v
READY(C0, queued in Q0)
    | poll claim
    v
RUNNING(C0)
    | Pending
    v
WAITING(C0)
```

Migration:

```text
READY(C0/Q0)
    | core1 removes queue reference
    | ownership CAS + Release/Acquire
    v
READY(C1/Q1)
```

Only queued tasks migrate. Running tasks never migrate. Wake during `RUNNING` sets `NOTIFIED`; poll completion requeues task on current owner. This prevents simultaneous polling.

Task completion and cancellation must obey same ownership protocol. Current owner performs future drop only after no queued or transferring reference can remain.

## Migration Safety

Arbitrary `!Send` migration is unsound. Exclusive ownership prevents concurrent access but does not fix core-affine pointers, ISR state, peripheral assumptions, or core-local critical sections. Rust `Send` means ownership may safely cross thread or core boundary.

Expose three paths:

```rust
spawn_local(task)                   // !Send allowed, core-affine
spawn_migratable(task)              // Future: Send
unsafe spawn_migratable_unchecked() // audited migration contract
```

Optional project-specific marker:

```rust
pub unsafe trait CoreMigratable {}
```

Marker permits audited `!Send` futures after dependencies become core-neutral. Scheduler protocol proves exclusive access. Marker implementation proves future contents tolerate core transfer.

Audit each migratable driver for:

- Core-local interrupt tokens.
- IRQ and waker routing.
- Pointers into core-local storage.
- Non-atomic state shared with ISR.
- Critical-section assumptions tied to current core.
- Peripheral access that assumes fixed CPU ownership.
- Cancellation and drop behavior after migration.

## Queues And Placement

Each worker owns one normal ready queue. Each interrupt executor owns separate high-priority queue. No interrupt executor may inspect or steal worker work.

Worker placement policy:

1. Keep task on current owner while owner is idle or lightly loaded.
2. Let idle peer steal queued migratable work from busy worker.
3. Never steal affine tasks.
4. Never migrate running tasks.
5. Transfer batches when useful to amortize synchronization and IPI cost.
6. Prefer previous core after wake to preserve cache locality.

Queue links remain intrusive. Every task may occupy at most one queue at once.

## Wake Path

Local wake:

```text
state transition -> local queue push -> SEV/local pend
```

Remote wake:

```text
state transition -> target queue push
empty-to-nonempty -> SIO FIFO/BELL token -> target core pends SWI
```

Send remote IPI only on empty-to-nonempty transition. Coalesce repeated wakes. Partition FIFO token namespace so scheduler tokens cannot collide with unrelated users. Embassy PR #4656 provides useful FIFO-handler injection mechanism.

## Priority Model

Initial priority classes:

```text
P0 highest: audio DMA refill
P1: ADC completion, strict radio timing
Thread mode: USB, display, decoding, storage, UI, telemetry
```

Interrupt task constraints:

- Target poll budget below 10-50 us.
- No filesystem operations.
- No allocation.
- No logging in critical path.
- No blocking DMA waits.
- No floating-point work unless measured and accepted.
- No cross-core lock held across `.await`.
- Move descriptors through static SPSC rings.
- Batch downstream wakes.
- Reserve enough buffers that high-priority consumer never depends immediately on normal producer.

Interrupt executor may preempt worker future at instruction boundary. Embassy futures remain cooperative within same priority level.

## Required Fork Changes

Current fork already provides per-executor queues, atomic poll exclusion, wake-time placement, stealing, and interrupt executor support. Required changes:

1. Replace dynamic executor discovery with explicit core and class registration.
2. Split worker polling from interrupt polling.
3. Restrict placement and stealing to worker executors.
4. Add directed local and cross-core pender implementations.
5. Replace boot-pin boolean with explicit task policy and owner.
6. Consolidate poll ownership and notification state where possible.
7. Make tracing record physical core, executor class, priority, and task.
8. Define cancellation, completion, and drop ownership transitions.
9. Add migration-safe spawning APIs.
10. Add host-side concurrency model tests and hardware latency metrics.

Primary files:

- `vendor/embassy-executor/src/raw/mod.rs`
- `vendor/embassy-executor/src/raw/run_queue.rs`
- `vendor/embassy-executor/src/platform/cortex_m.rs`
- `supren/crates/task-runtime/src/macros.rs`
- `supren/crates/task-runtime/src/trace.rs`
- `supren/src/boards/feather_rp2350.rs`

## Validation

Host-side scheduler model must exercise randomized operation ordering:

- Wake before, during, and after poll.
- Wake during migration.
- Concurrent duplicate wakes.
- Steal while source core polls another task.
- Cancellation before and during migration.
- Completion with pending wake.
- Remote wake while target enters sleep.
- Queue empty-to-nonempty races.
- Executor startup-order variation.

Required invariants:

- At most one core polls one task.
- Every accepted wake eventually causes poll unless task completes or cancels.
- Task exists in at most one queue.
- Running task never migrates.
- Affine task never changes owner.
- Drop occurs once under exclusive ownership.
- Interrupt executor never runs worker task.
- Worker executor never runs interrupt task.

Hardware telemetry:

- Audio underrun count.
- Wake-to-poll latency by priority.
- Maximum poll duration by task.
- Deadline miss count and maximum lateness.
- Scheduler cycles per core.
- Cross-core wake count.
- Migration and steal count.
- IRQ executor runtime and maximum uninterrupted duration.
- Core stack high-water marks.

## Implementation Plan

### Phase 1: Baseline Metrics

Estimated work: 1-2 days.

- Record current audio underruns, latency, maximum poll duration, migrations, and scheduler cost.
- Create repeatable audio/display/storage stress workload.
- Keep current scheduler available behind feature flag for comparison.

### Phase 2: Explicit Executor Identity

Estimated work: 2-4 days.

- Add `CoreId`, `ExecutorClass`, and explicit registration.
- Remove first-observed-address core assignment.
- Update tracing and diagnostics.
- Preserve current scheduling behavior.

### Phase 3: Separate Poll Paths

Estimated work: 2-3 days.

- Add `poll_worker()` with placement, idle tracking, and stealing.
- Add `poll_interrupt()` that drains only own queue.
- Prevent interrupt executors from entering worker registry.
- Add executor-class assertions and tests.

### Phase 4: Ownership State Machine

Estimated work: 4-7 days.

- Introduce explicit task owner and policy.
- Combine queued, running, and notified transitions.
- Implement ownership transfer with Release/Acquire ordering.
- Define cancellation, completion, and drop transitions.
- Build randomized host-side interleaving tests.

### Phase 5: Directed Cross-Core Wake

Estimated work: 3-5 days.

- Integrate RP2350 SIO FIFO or BELL handler.
- Define scheduler token namespace.
- Pend target-core SWI.
- Coalesce remote wakes on queue transition.
- Test sleep-entry and remote-wake races.

### Phase 6: Audio Priority Proof

Estimated work: 3-5 days.

- Add one high-priority interrupt executor.
- Split audio path into tiny DMA service and normal decode/storage producer.
- Connect both sides through static SPSC descriptor ring.
- Measure underruns, IRQ runtime, worker starvation, and stack use.

### Phase 7: Dual-Core Priority Layer

Estimated work: 3-5 days.

- Add high-priority executor on each core.
- Assign hardware IRQ ownership explicitly.
- Audit shared locks for priority inversion and cross-core safety.
- Add physical-core and priority tracing.

### Phase 8: Worker Migration

Estimated work: 3-5 days.

- Enable sticky owner placement.
- Add idle-peer batch stealing.
- Start with Rust `Send` tasks only.
- Measure migration benefit against atomic and cache cost.

### Phase 9: Core-Neutral Driver Audit

Estimated work: 1-2 weeks.

- Remove core-local waker and interrupt assumptions.
- Route peripheral events to current task owner where migration has value.
- Replace local-only shared state with atomics or cross-core-safe locks.
- Implement `CoreMigratable` only for individually proven futures.
- Keep hardware endpoint tasks affine until migration provides measured benefit.

### Phase 10: Optimization

Estimated work: 3-5 days.

- Remove redundant atomic operations using measured traces and proven invariants.
- Tune steal batch size and IPI coalescing.
- Reduce task-header size.
- Re-run stress workload and compare against Phase 1 baseline.

## Delivery Gates

Each phase must keep firmware buildable and preserve rollback path.

1. Executor identity lands without behavior change.
2. Interrupt polling isolation lands before any interrupt task starts.
3. Ownership model passes host stress tests before worker migration enables.
4. Audio priority proof shows lower worst-case latency without worker starvation.
5. Dual-core migration enables only after directed wake path proves reliable.
6. `CoreMigratable` implementations require written safety rationale beside implementation.

Expected total work: 4-7 weeks for robust scheduler plus driver conversion. First meaningful audio preemption proof: roughly two weeks including scheduler foundation.

Best first implementation slice: explicit executor classes, separate poll paths, then one audio SWI executor. This removes current architectural blocker while limiting initial migration risk.
