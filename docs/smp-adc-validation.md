# SMP ADC validation record

Status: prior candidate remained stable but missed processing throughput target.
Buffered candidate now shows ADC_PROCESS `x1000` in user hardware report.
**Sustained-load, loss-counter, latency, and stack gates remain pending**.
No debug probes were detected during implementation. Latency and stack margins
remain unmeasured.

## Initial hardware observation

User reports approximately 1500 seconds (25 minutes) running candidate firmware
with audio playing in shuffle, with no observed issues. This provides initial
boot/playback stability evidence. Exact firmware hash, clock preset, other
workloads, and telemetry values were not supplied.

Subsequent user telemetry from the latest-value handoff build: ADC `x1000`,
ADC_PROCESS about `x996`, `O0`, increasing `S`, cumulative `H662`; reported CPU
loads 4.5% ADC and 3.7% processing. Exact counter interval was not supplied.
This fails the required 1000 processed blocks/sec target.

Current candidate replaces overwriting handoff with a four-block FIFO and keeps
one completed DMA block in reserve to absorb service jitter. IRQ rejects/counts
new blocks if FIFO fills. Host simulation covers 10,000 service ticks with
alternating 300-us lateness and three-tick worker stalls, preserving every
queued block in order. User subsequently reports ADC_PROCESS `x1000` on hardware.
Run duration, current O/H counters, and timing measurements were not supplied;
full hardware validation of this revision remains pending.
Normal acquisition latency increases by roughly one block; FIFO adds latency
while worker catches up. Buffering targets throughput, not a guarantee that
worker runs exactly once each millisecond under arbitrary load.

This run does not establish zero ADC overruns or audio underruns from counters,
stack headroom, or latency limits. Full stress workload and two-hour candidate
soak remain pending.

## Builds to compare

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

| Measurement | Baseline | Candidate | Gate |
|---|---|---|---|
| Commit/patch, firmware hash | pending | pending | recorded |
| Clock/profile/hardware | pending | pending | identical |
| Duration / crashes | pending | buffered build duration pending; prior build ~25 min stable | 2 h candidate, zero crashes |
| ADC DMA loss events (`O`) | pending | pending | zero after startup |
| ADC stale-ring blocks (`S`) | pending | pending | rate recorded/explained |
| ADC handoff drops (`H`) | n/a | pending | zero |
| ADC_PROCESS throughput | pending | user reports x1000; duration unspecified | 1000 blocks/sec after startup |
| ADC maximum poll time | pending | pending | <50 us |
| ADC maximum deadline lateness | pending | pending | <250 us |
| ADC processing / MCP / producer rates | pending | pending | <1% regression |
| Display FPS | pending | pending | <1 FPS regression |
| Per-core scheduler overhead | pending | pending | <1 percentage point increase |
| Audio underruns / delayed stops | pending | pending | zero underruns after start |
| Core 0 painted margin | pending | pending | >=8192 bytes |
| Core 1 painted margin | pending | pending | >=8192 bytes |

## Host validation

- `cargo xtask test`: passed, including seven ADC ring/handoff regression tests.
- Stack dump decoder: three tests passed, covering sparse writes, exhausted
  margin, malformed dumps, and unused cores.
- `cargo xtask build-release`: passed; `supren.uf2` generated. Frame report:
  maximum 20736-byte reservation, ten frames above 8192 bytes. Buffered candidate
  static RAM usage: 412.30 KiB of 512 KiB. These are build results, not hardware high-water usage.
- `cargo xtask fmt`: passed; changed-file whitespace check passed.
- Full Clippy stopped at existing `large_enum_variant` in GUI `ConnectOutcome`
  (`supren-gui/src/build_panel/files_panel/protocol.rs:39`). Both firmware
  transport configurations and `supren-core` passed.
- License check failed on unchanged vendored Embassy sources lacking exact
  MPL header. Changed/new Rust sources retain required header.

Remaining hardware measurements and sustained-load validation are pending. Audio executor work stays
behind ADC and stack gates in [SMP plan](embassy-smp-scheduler-plan.md).
