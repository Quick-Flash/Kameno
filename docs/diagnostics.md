# Runtime diagnostics v1

Opt-in five-second defmt report for comparing firmware under the same workload.
Normal builds omit the diagnostic accumulator and reporter. Existing CPU tracing
remains unchanged. There are no new per-poll counters, timers, or SD logging calls.

## Capture

Run `cargo xtask` and select **Diagnostics: flash release + capture RTT**, or:

```powershell
cargo xtask diagnostics
```

This builds release diagnostic firmware, flashes through the existing probe-rs
setup, and starts RTT capture. No environment variables required.

Option 6 prints linked memory usage and function stack-frame report before
flashing and entering RTT capture. RAM usage includes reserved core 1 stack
and static task storage; remaining RAM must also cover core 0 runtime stack.
This report does not measure stack high-water usage.

Build without flashing:

```powershell
cargo xtask build-diagnostics
```

For existing USB defmt capture, use `cargo xtask build-diagnostics-usb` instead.
Both build commands also appear in the interactive menu. Keep the matching ELF
for decoding. These commands do not change environment settings or enable
diagnostics for subsequent ordinary builds. Legacy environment opt-in remains
supported; unset `SUPREN_DIAGNOSTICS` if previously set before a normal build.

Copy complete `DIAG begin` through `DIAG end` groups for 30-60 seconds. Capture
another 30-60 seconds after stopping audio. Note actions and keep clock, SD card,
track, UI page, and USB polling workload consistent. No firmware edits needed to
repeat a capture. New registered tasks appear automatically.

## Fields

Every line carries a sequence number. A complete group contains one begin, build,
health, end, one row per core and task, plus USB transport status when applicable.
Missing rows or sequence gaps indicate incomplete capture; do not treat them as
zero activity. Build reports revision, dirty state, Cargo profile, optimization
level and actual system clock. Dirty state does not uniquely identify patches;
retain the source diff when comparing dirty builds.

- `window_us`: actual elapsed sampling window, not assumed exactly five seconds.
- `cpu_pm`, `task_pm`, `scheduler_pm`: permille of ONE core. Divide by 10 for
  percent; 1000 means one full core. Task CPU spans both cores. Core rows describe
  each physical core. Values are not clamped, so accounting anomalies stay visible.
- `iterations`: completed logical task iterations during window, **not** executor
  polls. Rate = iterations * 1,000,000 / window_us.
- `max_poll_us`: longest recorded exclusive task poll. Nested executor time is
  excluded; other interrupt work can still be attributed to interrupted task.
- `missed`, `max_late_us`: periodic-task deadline misses and maximum lateness.
  Event-driven tasks have no periodic deadline.
- `migrations`: task migrations during window.
- `adc_handoff_drops_total` (`ADC H`): overwritten sample blocks, counted
  from sequence gaps when ADC_PROCESS receives its next block. Pending
  overwrites appear on that next reception; DMA/ring losses stay separate.
- Health fields ending `_total`: lifetime counters; subtract adjacent reports for
  interval losses. Do not compare totals across reboots.
- `emit_wall_us`: output duration including deliberate pacing and scheduling
  delays. It is NOT reporter CPU time. Reporter work appears in CPU_MONITOR and
  transport-task accounting in subsequent samples.

Task runtime is collected when tasks publish existing statistics. Long or stuck
polls can delay their attribution; these are diagnostic estimates, not a hardware
idle counter. Core residual time must not be interpreted as precisely measured
sleep time.

## Perf zones

Task rows show which task is busy; zones show where inside it. Add a zone at
the top of any synchronous scope in any crate that depends on `task-runtime`:

```rust
fn render_rows(&self, /* ... */) {
    task_runtime::perf_zone!("ink_render");
    // ...
}
```

Zones compile only into `diagnostics` builds; normal builds expand the macro to
nothing. Each zone registers itself through the `.perf_zones` linker section, so
new zones appear in the report automatically.

```
DIAG zone seq=.. name=ink_render core=1 count=480 avg_ns=3100 max_ns=4800 pm=74
```

- `count`: zone runs during window, per physical core.
- `avg_ns`, `max_ns`: per-run time from the core's DWT cycle counter (5 ns
  resolution at 200 MHz). Max resets each report.
- `pm`: permille of ONE core, same scale as task and core rows.
- Rows appear only for cores where the zone ran.

Rules:

- Times are inclusive: nested zones and preempting interrupts count too.
- The guard is `!Send`, so a zone held across `.await` in a `Send` task fails
  to compile. Never span an await; suspended time and core migration would
  corrupt the measurement.
- Cost is roughly 20-30 cycles per run. Fine for code running up to tens of
  thousands of times per second; not for per-pixel loops.
- Start coarse and narrow down. Instrumentation shifts code layout and XIP
  cache behavior, so confirm small wins against an unrelated page too.

### Spans and values

Zones measure CPU inside synchronous code. For waits (I/O latency, queue
round trips) use a span, which measures wall-clock time and may cross
`.await`:

```rust
task_runtime::perf_span!("sd_read_rtt"); // times rest of scope in µs
task_runtime::perf_value!("audio_ring_frames", used); // records a number
```

```
DIAG span seq=.. name=sd_read_rtt count=2070 avg_us=640 min_us=410 max_us=21000 hist=[1900, 120, 30, 12, 5, 2, 1]
DIAG value seq=.. name=audio_ring_frames count=3000 avg=380 min=12 max=511
```

- `hist`: span counts below 1, 2, 4, 8, 16, 32 ms, then everything above.
- Values report count/avg/min/max per window; a window `min` is a
  low-water mark. Counting events: record `1` and read `count`.
- The value expression is not evaluated in normal builds.

To find which part of an async call chain uses CPU (not time spent waiting),
wrap a future: `task_runtime::perf_poll!("name", future).await`. It reports
as a zone: `count` is polls, `avg_ns` CPU per poll, `pm` its total share. Like
all zones it includes interrupts that preempt it (e.g. the ADC interrupt
executor on core 1), so treat small shares as upper bounds.

Current probes (audio path): `sd_read_rtt` (request to reply, including
time queued behind file ops), `sd_read_pcm` (SD work alone), `sd_open_rtt`,
`sd_file_op`, `sd_music_list`, `audio_ring_wait` (audio task waiting for
room in the full I2S ring), `audio_ring_frames` (audio queued in the ring
before each write; the minimum is the low-water mark), `audio_underruns`
(per window),
`wav_data_offset_mod512` (recorded per track open; 0 means sector-aligned PCM,
read with multi-block SD commands).

## Observer cost and transport

Aggregation reuses raw counters at existing 1 Hz sampling point, before UI
normalization. No second consumer resets counters. Storage is fixed-size, scales
with registered task count, and uses no heap allocation. Integer scaling occurs
once per report. Rows yield through a 1 ms timer to avoid one long printing poll.

Diagnostic RTT builds force `disable-blocking-mode`, even when probe-rs requests
blocking mode. A full RTT buffer can lose encoded bytes; sequence and row counts
help identify incomplete reports. Upstream RTT does not expose a drop count.
USB logger never waits for queue space, drops oversized frames whole, and reports
`usb_dropped_frames_total` for reentrant-frame drops, logger overflow, or full
queue (not end-to-end USB packet loss).

Some overhead remains from aggregation, encoding, interrupts and host transport.
Compare CPU_MONITOR and total loads with diagnostics disabled under identical
conditions before relying on small differences. No hardware overhead figure has
been established yet.

This first version does not instrument SD token polls, per-sector latency, queue
wait durations or buffer watermarks. Use task/core rows and health counters to
select the next narrow measurement rather than adding timing to every await.
