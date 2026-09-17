# SMP ADC validation record

**Design correction (superseding the throughput target below): the ADC
handoff to `ADC_PROCESS` is overwrite-latest (`embassy_sync::signal::Signal`),
not a FIFO.** This device emits stick reports on a rigid 1kHz cadence — a
worker that falls behind must skip straight to the newest sample, never work
through a backlog of increasingly stale ones. The four-slot FIFO described
below optimized for "process every block" (hence the "1000 blocks/sec, H=0"
target), which is the wrong goal for a fixed-rate command stream: it trades
completeness for latency, exactly backwards. `adc_handoff_drops_total`
counting up under load is now expected and healthy — it's the visible cost of
never buffering, not lost data needing recovery. See `supren/src/tasks/adc.rs`
for the current implementation and reasoning.

Status: FIFO candidate was measured stable but never passed hardware
acceptance gates below. Replaced by the overwrite-latest design, which passes
correctness (never-stale delivery, verified across repeated captures) and
most measured gates — one gate (ADC service max poll duration) still fails
as measured, though it is no longer unexplained: it correlates consistently
with reduced XIP flash-cache hit rate (cross-core contention), recorded as
understood-but-not-eliminated rather than pursued further (see Results).
Stack margins remain unmeasured on hardware.

## Initial hardware observation

User reports approximately 1500 seconds (25 minutes) running candidate firmware
with audio playing in shuffle, with no observed issues. This provides initial
boot/playback stability evidence. Exact firmware hash, clock preset, other
workloads, and telemetry values were not supplied.

Subsequent user telemetry from the latest-value handoff build: ADC `x1000`,
ADC_PROCESS about `x996`, `O0`, increasing `S`, cumulative `H662`; reported CPU
loads 4.5% ADC and 3.7% processing. Exact counter interval was not supplied.
This fails the required 1000 processed blocks/sec target under the old
(FIFO) design's own success criterion — moot now that the target itself has
changed (see design correction above).

## Builds compared (this record)

All four measured on real hardware, same physical device, same general
workload (continuous shuffle playback, ADC/MCP at production rates, periodic
menu navigation). Not a controlled two-hour soak per build — see Procedure
below for what's still outstanding.

1. **Fused baseline** — pre-split single `ADC` task (acquisition + averaging +
   settings + normalize + publish, all inline, no cross-task handoff at all).
   Commit `605d8dec6aab` (cherry-picked diagnostics onto `77b3934`, the
   pre-split-ADC base). `ADC cpu_pm=54` (5.4%). No separate processing task,
   so no handoff cost of any kind — the floor this design's overhead is
   measured against.
2. **Split + 4-slot FIFO** (`heapless::spsc::Queue`) **+ shared
   `CriticalSectionRawMutex`** — the originally-planned design (this doc's
   older sections). `ADC_PROCESS cpu_pm` 55-59, `ADC cpu_pm` 70-81 (both
   varied noticeably run to run). Long-soak (~11 min uptime) showed
   `adc_handoff_drops_total=42` accumulated (genuine permanently-lost
   samples) and `adc_stale_total` climbing steadily throughout — the worker
   chronically falling behind under real sustained load, exactly the failure
   mode the design-correction note above describes.
3. **Split + overwrite-latest (`Signal`) + shared `CriticalSectionRawMutex`**
   — correctness fix, lock choice not yet revisited. `ADC_PROCESS cpu_pm`
   74-75, `ADC cpu_pm` 62-63, `MCP23017 cpu_pm` 79-81 (unrelated task, pulled
   up by shared-lock contention — this is now the single hottest handoff in
   the firmware at 1kHz, two lock acquisitions per block).
   `adc_handoff_drops_total` stayed flat (1) across a 12s window — confirms
   the design fix. Highest CPU cost of the four builds.
4. **Split + overwrite-latest + dedicated `SpinlockRawMutex<0>`** (current) —
   same correctness, own hardware spinlock instead of the shared global one.
   `ADC_PROCESS cpu_pm` 64-65, `ADC cpu_pm` 66, `MCP23017 cpu_pm` 58-59 (at or
   better than build 2's original 59-60 baseline), `SD_CARD cpu_pm` 95.
   `adc_handoff_drops_total` climbs slowly under load (~1 every 3s) —
   expected. This is the current shipped design.

## Builds to compare (original slice, retained for reference)

1. Baseline: pre-split ADC IRQ implementation, with same stack painting enabled
   for comparable stack capture. Save exact commit/patch and ELF.
2. Candidate: bounded ADC IRQ copy + reserve block + four-slot worker FIFO; current tree.

Keep CPU clock preset, settings, firmware profile, SD card, WAV files, USB host
polling rate, and connected hardware identical. Reboot before each run; retain
ELF, map, firmware hash, telemetry snapshots, and raw stack dumps with results.
Do not compare a debug baseline against a release candidate.

## Procedure

1. Cold boot. Enter/exit every game; exercise largest constructors and chess
   search at existing depth. Record crashes and game-entry delays.
2. Play continuous 44.1 kHz stereo WAV. Change tracks every 2–5 seconds.
3. Run stick-input screen with worst display load; exercise all stick axes.
4. Repeat with demanding games while ADC/MCP remain at production rates.
5. Poll USB task telemetry continuously; list SD files during playback.
6. Enable RM2/Bluetooth when connected; note absent hardware explicitly.
7. Run at least 30 minutes per comparison build; run candidate two-hour soak.
8. Capture CPU page/task telemetry throughout, retaining maximum ADC poll time
   and deadline lateness across report windows. Counters/maxima reset with CPU
   reports; an end-of-run screenshot alone does not capture worst latency.
9. Capture `ADC O/S/H` and audio counters from CPU page. These health counters
   are not added to USB protocol by this slice. Log start/end values and time.
10. Halt both cores without resetting. Follow [stack capture](stack-budget.md)
    for both stack dumps and retain decoder output. Halt only after runtime
    measurements; debugger stops themselves cause deadlines/overrun events.

ADC service uses P1 on core 1. Measure timer-driven remote wake routing under
same workload. `max_lateness_ticks` measures periodic deadline lateness, while
`max_poll_ticks` excludes nested executor time. Neither is a complete measurement
of hardware ISR entry/exit overhead. Use debugger/trace capture for full ISR cost
if task measurements approach acceptance limits.

ADC integer divider is 186 at 48 MHz: each four-channel block takes about
997.33 us, slightly less than 1000 us service interval. Small stale-block counts
can therefore occur even without worker stalls. Track rate and compare builds;
DMA loss and handoff drops remain separate. Timeout uses actual divider period,
not nominal four milliseconds, to detect complete DMA laps.

## Results

Numbers below are from build 4 (current: overwrite-latest + dedicated
spinlock), several repeated ~10-35s captures plus one ~11 minute soak, same
device, not a full controlled two-hour run.

| Measurement | Baseline (build 1) | Candidate (build 4) | Gate | Status |
|---|---|---|---|---|
| Commit/patch, firmware hash | `605d8dec6aab` | `6f2255e31e74` + uncommitted adc.rs changes | recorded | done, dirty tree not yet committed |
| Clock/profile/hardware | 276MHz, release, board-feather-rp2350 | same | identical | done |
| Duration / crashes | short capture only | longest single soak ~11 min; zero crashes observed | 2h candidate, zero crashes | **not met** — no 2h soak run yet |
| ADC DMA loss events (`O`, `adc_overruns_total`) | n/a | 0 in every capture this session | zero after startup | **met** |
| ADC stale-ring blocks (`S`, `adc_stale_total`) | n/a | climbs steadily under load (~2.7/sec in the 11-min soak) | rate recorded/explained | recorded; not yet explained/bounded |
| ADC handoff drops (`H`, `adc_handoff_drops_total`) | n/a | climbs slowly under load (~1/3s) | **superseded** — expected/healthy now, not a zero-target | met by new definition |
| ADC_PROCESS throughput | n/a (no separate task) | not tracked as a target anymore (see design correction) | **superseded** | n/a |
| ADC maximum poll time | n/a | 199-371us across samples this session | <50us | **not met**, correlates with XIP flash-cache contention — see note below |
| ADC maximum deadline lateness | n/a | 74-124us across samples | <250us | **met** |
| ADC processing / MCP / producer rates | ADC=54 (fused) | ADC_PROCESS=64-65, ADC=66, MCP23017=58-59 (≥ original 59-60) | <1% regression | roughly met; not isolated from other same-session changes |
| Display FPS | n/a | no regression observed (steady 45fps in strip-render log where captured) | <1 FPS regression | met, qualitative only |
| Per-core scheduler overhead | core0=57pm core1=41pm (first-ever capture) | core0=58-59pm core1=38pm | <1pp increase | met, within noise |
| Audio underruns / delayed stops | pre-existing nonzero rate before any ADC work | ~0.4/sec, no clear change tied to ADC work specifically | zero after start | **not met**, but appears pre-existing/unrelated to this slice |
| Core 0 painted margin | pending | **not measured** | >=8192 bytes | **pending** |
| Core 1 painted margin | pending | **not measured** | >=8192 bytes | **pending** |

**On the failing poll-duration gate**: `ADC` task's `max_poll_us` measured
199-371us, well over the 50us target. Component-part estimate (256
`read_volatile`s + `select_block`/`copy_is_valid` bookkeeping) suggested this
should cost low single-digit microseconds, not hundreds — so the gap wasn't
obviously explained by the documented per-block work alone.

Follow-up investigation added temporary instrumentation directly in
`adc_task` (a sub-span timing breakdown, plus reading the RP2350's
`XIP_CTRL` hardware hit/access counters — shared by both cores and every bus
master — around each poll) to test whether the rare spikes correlate with
lower XIP flash-cache hit rate, i.e. cross-core flash-cache contention,
rather than being a per-iteration structural cost — the same class of
RP2350 XIP-cache-layout effect this project has hit before, where a
page-scoped code change regressed CPU on a logically-unrelated page due to
shared flash-cache contention. Real hardware data confirmed the correlation
consistently across multiple captures: average hit rate ran ~97%, but the
single worst poll in each 1000-iteration window consistently showed a lower
hit rate (87-93%) than the window average — exactly the iterations producing
the reported 199-371us spikes. This is a real, repeated, quantitatively
consistent correlation, not a one-off; it is not a rigorously isolated proof
of causation (no controlled experiment forcing contention on and off), but
it is a plausible and sufficient explanation for the gate failure. The
instrumentation was temporary (added specifically for this investigation)
and has been removed from `adc.rs` now that the correlation is recorded
here; it was never meant to ship.

Given the shared XIP cache is hardware, not something this task can fix in
isolation (short of restructuring what runs on the other core, or accepting
occasional flash-fetch stalls as a fact of this platform), this gate is
being recorded as **understood but not eliminated** rather than pursued
further this session.

## Host validation

- `cargo xtask test`: full workspace suite passes, including ADC ring/handoff
  regression tests in `supren-core` and the rewritten `audio_service.rs`
  integration test (covers the lock-free `PLAYBACK_REQUESTS`/`REPLIES`
  rewrite done alongside this work).
- `adc_ring.rs`'s stall test was rewritten to match the overwrite-latest
  design: `jitter_and_three_tick_worker_stalls_never_overrun_and_worker_always_advances`
  now drives a real `embassy_sync::signal::Signal` (mirroring production's
  `SAMPLE_BLOCK`) instead of a standalone bounded `Channel`, and asserts the
  overwrite-latest properties that actually matter — no ring overrun, the
  worker never rewinds to an older block than one it already saw, and
  skipping (`adc_handoff_drops_total`'s analogue) actually occurs under the
  stall pattern. The old FIFO-full-rejection test
  (`full_handoff_rejects_new_block_without_replacing_pending_blocks`) and the
  now-dead `HANDOFF_BLOCKS` constant it depended on were removed — there is
  no "rejects new block" case for a design that always overwrites by
  definition.
- `cargo xtask build-release`: passed for every build variant in this record;
  `supren.uf2` generated each time.
- `cargo xtask fmt` / `clippy`: clean on every variant (no `adc.rs`-related
  warnings) as each change landed.
- License check: unchanged from prior record — vendored Embassy sources still
  lack exact MPL header (pre-existing, unrelated).

Remaining hardware measurements — full 2h soak, stack margins on both cores,
and root-causing the poll-duration gate — are pending. Audio I2S interrupt
service work stays behind those gates per the [SMP plan](embassy-smp-scheduler-plan.md),
unstarted this session.
