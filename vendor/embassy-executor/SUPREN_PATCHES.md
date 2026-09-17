# Supren patches to `embassy-executor`

This is the exact `embassy-executor` **0.10.0** source from crates.io, plus a
small, deliberately-scoped set of hand-applied patches on top. It is **not**
a vendor of upstream git HEAD — that was tried once and reverted after an
unidentified total boot freeze traced to some other change in that snapshot
(see the `cordyceps` version-bump comment in `Cargo.toml` for the one piece
that *was* worth backporting from later upstream work, and why only that
piece).

This file exists so a future version bump doesn't require re-deriving *why*
each change exists by re-reading the whole SMP scheduler rewrite from
scratch. Every patch below also has an inline comment at its exact location
in the source — search for `SUPREN PATCH` (or, in a few spots that predate
that convention, `SUPREN:`) to find every one of them directly:

```sh
grep -rn "SUPREN PATCH\|SUPREN:" vendor/embassy-executor/src/
```

If you're bumping the vendored version, treat this file as the checklist:
diff the new upstream release against the *previous* vendored 0.10.0 tree
(not against this patched copy) to see what upstream itself changed, then
re-apply each item below to the new tree one at a time, checking after each
one that its rationale still applies (upstream may have since fixed the
underlying issue itself, in which case the patch can likely be dropped).
Re-run `cargo xtask build-release`, `cargo xtask clippy`, `cargo xtask test`,
and a real hardware capture (`docs/smp-adc-validation.md`'s methodology)
after every patch you re-apply, not just at the end.

## Why this crate is forked at all

Stock `embassy-executor` 0.10.0 has no concept of "this task must always run
on physical core N" or "let one core steal ready work from a peer stuck in a
long poll" — both are required for this project's SMP model (see
`docs/embassy-smp-scheduler-plan.md`). Those needed changing the run queue's
internal shape, not just adding a new public API on top, so a fork was the
only option once the design was settled.

## Patch inventory, by file

### `src/raw/run_queue.rs` — the core SMP redesign

Stock: one `TransferStack` per executor, drained in full every poll cycle,
with an alternate `SortedList`-based path behind the `scheduler-priority`/
`scheduler-deadline` features (unused by this project, and removed here —
see the `unsafe impl Linked` doc comment).

Patched: **two** stacks per executor —
- `pinned`: still-boot-pinned tasks, this executor's own, never stolen from.
- `local`: migratable tasks, plus a shared `local_batch` that the owning
  executor and a stealing peer can each claim one task at a time from,
  so a long poll on one core can't hide the rest of a batch from the other.

New methods: `enqueue_pinned`/`enqueue_local` (replacing the single
`enqueue`), `dequeue_all_pinned`/`dequeue_one_local` (replacing the single
`dequeue_all`), plus the private `dequeue_all_from` helper and
`definitely_empty`.

`definitely_empty` is itself a **separate, narrower backport**: one
self-contained addition from a post-0.10.0 upstream commit
(`embassy-rs/embassy@a568760`), not the rest of that commit. It exists
because an atomic exclusive-access instruction on RP2350 sets the CPU's
event register as a side effect — without a cheap non-exclusive peek first,
the idle loop's `wfe` never actually sleeps. Measured via this project's own
scheduler-overhead tracing at ~2 million poll/wfe cycles/sec (~30-40%
"overhead") before this specific patch. `cordyceps` was bumped to 0.3.5 in
`Cargo.toml` because `TransferStack::is_empty()` (what `definitely_empty`
calls) was added in that release, not 0.3.4.

`dequeue_one_local`/`dequeue_all_from` also carry this session's RAM-
residency patch (`#[inline(never)] #[unsafe(link_section = ".data.ramfunc")]`)
— see the "RAM residency" section below.

### `src/raw/mod.rs` — the largest diff, several distinct changes

1. **`TaskHeader` gains two new fields**: `pinned: AtomicBool` (defaults
   `true` — every task starts pinned to its boot core; see that field's own
   doc comment for the full race it closes, and
   `embassy_executor::raw::release_boot_pin` for how a task opts out) and
   `poll_state: AtomicU8` (SMP poll ownership: `NOTIFIED` coalesces wakes,
   `RUNNING` prevents a second core from polling the same future
   concurrently). Both are documented at their declaration.

2. **`SyncExecutor` restructured** around the two-stack `RunQueue`: new
   `worker_core: Option<u8>` (`None` = private affine executor, excluded
   from SMP placement/stealing — interrupt executors), plus the
   `IDLE_TABLE`/`IdleSlot` machinery (`idle_slot_for`, `mark_idle`,
   `clear_idle`, `wake_idle`, `set_polling_task`, `placement_target`,
   `record_migration`, `record_steal`) that didn't exist upstream at all —
   this is the cross-core idle/placement/work-stealing coordination layer.
   Each function's own doc comment explains its specific role; the
   `SyncExecutor::poll` doc comment explains the mark-then-recheck sequence
   that closes the missed-wakeup race between "mark idle" and "a peer's
   enqueue".

3. **`SyncExecutor::poll` return type changed from `()` to `bool`** —
   returns whether it's safe for the caller to actually `wfe`. See its doc
   comment for the full contract (the caller **must** call `clear_idle()`
   immediately after waking, before polling again). This propagates through
   `Executor::poll` (same return-type change) and both call sites that use
   it (`platform/cortex_m.rs`, and `embassy-rp`'s own `executor.rs` — see
   that crate's own `SUPREN_PATCHES.md`).

4. **`Executor::poll`/`clear_idle`, `wake_task`, `wake_task_no_pend`, and the
   `record_migration`/`record_steal`/`idle_slot_for`/`mark_idle`/
   `clear_idle`/`wake_idle`/`set_polling_task`/`placement_target` cluster**
   all carry this session's RAM-residency patch — see below.

5. **`TaskRef::executor()`: `Ordering::Relaxed` → `Acquire`** (paired with
   the same change in `spawner.rs`'s two `for_current_executor` variants) —
   see that function's own doc comment for why: under SMP, `executor` is
   written with `Release` from whichever core migrates a task, by a
   *different* core than may read it here, so `Relaxed` has no pairing
   guarantee.

### `src/spawner.rs`

`Ordering::Relaxed` → `Acquire` in both `Spawner::for_current_executor` and
`SendSpawner::for_current_executor`, same reasoning and cross-reference as
`TaskRef::executor()` above.

### `src/raw/waker.rs`

`wake()` (the `RawWakerVTable` entry, reached only through indirect
dispatch) carries the RAM-residency patch — see below. No other change.

### `src/platform/cortex_m.rs`

- The stock `__pender` (`#[export_name = "__pender"]`, gated on
  `executor-thread`/`executor-interrupt`) is disabled via `#[cfg(any())]`:
  this project's RP2350 multicore executor setup supplies its own shared
  `__pender` instead (see `embassy-rp`'s `executor.rs`).
- `Executor::new()` now delegates to a new `Executor::new_for_core(core: u8)`,
  threading a physical core identity down into `raw::Executor::new_for_core`
  (a new constructor, `raw/mod.rs`) — this is how a worker executor
  registers which physical core it is for the `IDLE_TABLE`.
- The thread-mode run loop's `poll(); wfe();` became
  `if self.inner.poll() { wfe(); self.inner.clear_idle(); }`, following the
  new `bool`-returning `poll()` contract from `raw/mod.rs` above.
- `InterruptExecutor::on_interrupt` gained a comment noting it's a private
  affine batch with no worker idle registration or stealing — no functional
  change there, `poll()`'s return value isn't used since affine executors
  always return `false`.

### `Cargo.toml`

- `cordyceps` bumped 0.3.4 → 0.3.5 (see `definitely_empty` above).
- Two new `[[test]]` entries (`tests/smp.rs`, `tests/smp_concurrent.rs`,
  both new files added under `tests/`, not modifications of existing ones) —
  host-side coverage for the two-stack run queue: ownership transitions,
  affine isolation, reverse worker startup, duplicate/self wakes, busy-peer
  stealing, and (in `smp_concurrent.rs`) real concurrent multi-thread stress
  on the queue itself.

## RAM residency (`.data.ramfunc`)

Added this session, after measuring (via the RP2350's `XIP_CTRL` hardware
hit/access counters — see `docs/smp-adc-validation.md`) that a comparably
hot, fixed-rate function's poll duration correlated with cross-core XIP
flash-cache contention. The scheduler's own hot path runs far more often
than that one function (every task poll/wake/migration, on both cores), so
the same technique was applied here: `#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]` on every function confirmed (via
`nm`/`llvm-objdump` — not assumed) to be a real, separately-compiled symbol
on that hot path:

- `raw/mod.rs`: `record_migration`, `record_steal`, `idle_slot_for`,
  `mark_idle`, `clear_idle` (both the free function and
  `Executor::clear_idle`), `wake_idle`, `set_polling_task`,
  `placement_target`, `Executor::poll`, `wake_task`, `wake_task_no_pend`.
- `raw/run_queue.rs`: `dequeue_one_local`, `dequeue_all_from`.
- `raw/waker.rs`: `wake` (the vtable entry).

Deliberately **not** patched this way: `SyncExecutor::enqueue`, `run_one`,
`drain_own`, `steal_from_polling_peer`, and the inner `SyncExecutor::poll`
— confirmed via `nm` that these already get folded into `Executor::poll`'s
RAM-resident body through ordinary single-call-site inlining (several are
already `#[inline(always)]`). Marking them explicitly would force them back
out into separate functions, undoing that. If a future upstream change adds
more call sites to any of these, re-check with `nm` before assuming they're
still covered.

## Verification checklist for a version bump

1. `diff -rq` the new upstream release against this project's *unpatched*
   0.10.0 baseline (the crates.io cache, or re-download it) to see what
   changed upstream — some patches above may already be fixed upstream and
   droppable.
2. Re-apply each patch in this file to the new tree, file by file.
3. `cargo xtask build-release` — must succeed with the same
   `RUSTFLAGS`/profile this project always builds with (see the
   `codegen-units = 2` warning in the root `Cargo.toml`'s `[profile.release]`
   — do not "fix" that back to 1).
4. `cargo xtask clippy` — must be 100% clean.
5. `cargo xtask test` — must be 100% clean, including `tests/smp.rs` and
   `tests/smp_concurrent.rs`.
6. Verify RAM placement didn't silently regress:
   `nm target/thumbv8m.main-none-eabihf/probe-release/supren | grep -E "record_migration|idle_slot_for|dequeue_one_local|dequeue_all_from|raw5waker4wake"`
   — every hit should be at a `0x2000xxxx` address, not `0x1000xxxx`.
7. Flash and capture real DIAG telemetry (`docs/smp-adc-validation.md`'s
   methodology) — `scheduler_pm` on both cores is the single most sensitive
   indicator that this patch set is still intact and effective.
