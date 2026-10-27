<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES performance refresh: 2026-10-26

Source baseline: `86011ad9b066247f826ec50990f8ab52541fe033`. This review adds
measurement hooks only, behind `nes-diagnostics`; core algorithms stay unchanged.
Raw logs, ELF snapshots, hashes, audit scripts and JSON reports live under
`target/emulators/nes-refresh-2026-10-26/`. These local artifacts are not committed.

## Reproduction

```sh
cargo xtask nes-build-reference
python3 tools/emulators/nes-bench.py --candidate current=target/release/nes_reference --frames 6000 --runs 3
cargo xtask nes-m33-bench --case all --hot
cargo xtask build-release
cargo xtask nes-play-device 'Punch-Out!! (USA).nes#profile#input' 40
cargo test -p supren-games --lib --features nes-diagnostics 'nes::'
python3 tools/emulators/nes6502.py test
cargo xtask no-panic
```

Toolchain: rustc `1.96.0-nightly (23903d01c 2026-03-26)`, LLVM 22.1.2,
Unicorn 2.1.2, Capstone 5.0.3, probe-rs 0.31.0. Firmware builds use existing
xtask profiles and bundled linker. M33 harness retains three warmup and six
measured frames, two repetitions of each; host and target frame/state digests
agree for every workload and repetition.

The harness previously rejected the current source because it searched for
removed unmangled C exports. It now finds demangled Rust symbols and records
host executable hash and compiler version. `--hot` attributes all measured
basic blocks through DWARF inline stacks, rather than treating renderer work
inlined into `_start` as harness overhead. Attribution is exclusive by block
start; instruction counts are not cycle timings.

## Synthetic baseline

| Workload | Instructions/frame | SRAM instructions/frame | Estimate at 1.4 CPI / 275 MHz | Host us/frame |
| --- | ---: | ---: | ---: | ---: |
| BG | 5,016,646.67 | 1,803,159.33 | 25.539 ms | 262.49 |
| Sprites | 5,315,358.50 | 1,906,373.50 | 27.060 ms | 275.04 |
| APU | 5,068,416.50 | 1,881,261.50 | 25.803 ms | 267.70 |

Host figures are best of three 6,000-frame runs, including process startup
and output hashing. Deterministic digests repeat. Host timings do not predict
RP2350 frame times.

Compared with the locally preserved preceding M33 report (4,112,891.67 /
4,381,187.50 / 4,164,577.83 instructions), current counts increase
21.97% / 21.32% / 21.70%. Frame/state digests remain equal. This comparison
identifies changed work; without rebuilding both revisions with identical
inputs it does not isolate which refactor caused the increase.

| Workload | PPU/render | CPU/bus | Synthetic host callbacks | APU | Other |
| --- | ---: | ---: | ---: | ---: | ---: |
| BG | 48.5% | 21.6% | 24.7% | 0.8% | 4.4% |
| Sprites | 49.1% | 20.7% | 24.7% | 0.8% | 4.7% |
| APU | 47.9% | 21.4% | 23.8% | 2.4% | 4.4% |

BG's largest attributed function is `nes_draw_background_tile`, 1,277,040
instructions/frame, followed by `nes_render_background_line`, 540,240, and
`nes_read_cpu_inner`, 526,730. Synthetic `BenchHost` computes ROM bytes and
hashes output; its cost must not be mistaken for production SD/cache latency.

Harness hot section is 33,694 bytes. Only about 36–37% of instructions execute
there: renderer/orchestration code has inlined into flash `_start`. This
harness layout is not the firmware overlay layout. CPI estimates exclude XIP
waits, real cache misses, display work and other tasks.

## Production ELF audit

| Image | GB overlay | NES overlay | Shared session reservation |
| --- | ---: | ---: | ---: |
| Shipping release before hooks | 40,140 B | 42,302 B | 171,112 B |
| Probe release before hooks | 40,180 B | 42,306 B | 171,112 B |
| Probe release with hooks | 40,180 B | 42,458 B | 171,112 B |

NES exceeds the historical 40,000-byte hot-code goal by 2,302 bytes in shipping
release. Linker still checks the full session reservation, not that performance
goal. Both overlay flash load images are separate and fit flash. Audit of the
symbol-bearing probe image finds no direct branches into foreign-image veneers
in either overlay. Shipping release strips symbols; its section sizes and load
layout are checked separately.

NES has one SRAM veneer to flash `__aeabi_uldivmod`, reached from APU code.
This is a real XIP exception. Production cartridge callbacks are in NES SRAM;
SD miss handling remains shared flash code through the existing opaque call
boundary. Indirect calls and lookup data are not certified flash-free by the
direct-branch audit.

Shipping RAM remains 439.34 KiB / 512 KiB. Largest explicit stack reservation
remains 8,448 bytes; this is not a runtime high-water or complete call-chain
bound.

## Frame measurements

Device runs use identical ROM, scripted input and sampling window: sampling
starts after frame 600 and lasts 300 frames. Discard the first five-second
window, which includes ROM initialization. Profiling logs themselves can cause
an outlier at sample completion.

Uninstrumented Punch-Out runs 35–36 FPS in steady five-second windows, with
mean emulator frame spans 25.706–26.564 ms. Audio reports 57–60 dry events per
window, zero overflow and zero SD errors. Cumulative cache reads hold at 569
for most of the run, then reach 579. This rules out SD misses as the steady
bottleneck for that workload; it does not bound other games' miss bursts.

Diagnostic costs have explicit nesting:

- `core`: synchronous scanline stepping, including host callbacks and SD reads.
- `pixels`: packed RGB444 conversion inside core callbacks.
- `audio`: DC rejection and ring enqueue after core finishes; APU synthesis is
  included in `core` instead.
- `sd`: blocking backing-sector reads during gameplay; `sd-max` is largest read
  in the reporting window. Startup reads are excluded from this timing.
- `render`: all synchronous strip rendering, including core and audio enqueue.
- `display`: strip rendering plus exposed DMA/scheduling wait. Subtract
  `render` to estimate exposed wait; do not add overlapped SPI time to core.
- `deadline-misses`: displayed frames completing after scheduled frame start
  plus native frame period; `late-max` records maximum lateness.
- `bins`: display wall-time counts for <=16.64, <=20, <=25, <=33.34, <=50,
  <=100 and >100 ms. These are interval bounds, not exact percentiles.

### Instrumented Punch-Out result

Cached system-clock readback is `0x10736d00` = 275,000,000 Hz. Matching
scripted run reports 34–35 FPS, about 1% below the uninstrumented run; hooks
measure their own overhead too. Six steady windows with no SD reads show:

| Cost | Mean per frame across steady windows |
| --- | ---: |
| Core stepping, inclusive | 26.295–26.513 ms |
| Pixel conversion, nested inside core | 1.389–1.398 ms |
| Audio enqueue, outside core | 0.042–0.043 ms |
| SD backing reads | 0 ms |
| All synchronous strip rendering | 26.499–26.725 ms |
| Display wall time | 28.290–28.525 ms |
| Exposed DMA/scheduling wait (`display - render`) | 1.791–1.805 ms |

All 1,229 displayed frames after the first reporting window miss their
scheduled completion deadline. Of those, 1,219 render in 25–33.34 ms, nine
in <=16.64 ms and one in 16.64–20 ms. Faster frames can still miss due to
already-late scheduled starts. Largest reported lateness is 28.961 ms. One
transition window adds ten SD reads: 29 us/frame amortized, largest read
643 us. Audio dry events remain 57–59 per five-second window; no overflows.

Complete frozen PC histogram was read back over SWD after the run, not
inferred from only the fourteen hottest printed buckets. `Samples` address
`0x200385f0` comes from this ELF's NES overlay end (8-byte aligned) plus
`NesScratch.profiler` offset `0x9958`; DWARF confirms the 4,108-byte layout.
Readback contains 78,665 samples and its bucket sum plus flash/other counts
equals the recorded total. Resolve only `.nes_code` symbols: GB and NES share
addresses. Each bucket is attributed at its 32-byte center, so small functions
and boundaries have sampling uncertainty. Inlined code stays with its outer
machine function, unlike the M33 DWARF instruction attribution.

| Device core sample group | Share |
| --- | ---: |
| PPU/render orchestration | 35.05% |
| CPU execution/bus decode | 29.81% |
| Cartridge callbacks, mostly cache hits | 20.42% |
| Pixel output | 5.16% |
| Mapper | 5.05% |
| Flash | 3.10% |
| APU | 0.70% |
| Outside image / audio callback | 0.72% |

`nes_read_cpu_inner` alone accounts for 16.70%; `prg_read` 12.25%, `chr_read`
8.10%, and opcode dispatch 12.97%. Combined CPU/bus plus cartridge callback
cost is about half of sampled core time. This is per-byte/cache-hit overhead,
not SD latency. Audio ring enqueue happens outside this sampling window;
its separate wall timer above covers it.

### MMC3 cross-check: Super Mario Bros. 3

Same instrumented ELF, 40 seconds, `Super Mario Bros. 3 (USA) (Rev 1).nes`,
mapper 4, NTSC, `#profile#input`. After the first window it reports 36–37 FPS:
core 24.480–24.839 ms, pixel conversion 1.380–1.388 ms, ring enqueue
0.039–0.044 ms, display wall time 26.463–26.846 ms, and exposed wait
1.774–1.799 ms. All 1,308 steady displayed frames miss completion deadline;
all fall in the 25–33.34 ms render bin. Maximum lateness is 26.971 ms.

Cumulative SD reads remain 799 throughout steady windows; backing-read time
is zero. Audio dry events are 62–63 per window, with no SD errors or audio
overflow. Full PC histogram contains 73,645 samples: PPU/render 37.95%,
CPU/bus 29.62%, cartridge callbacks 20.73%, pixels 4.20%, mapper 3.05%,
flash 3.11%, APU 0.59%, other/audio callback 0.73%. Symbol aliases and 32-byte
bucket boundaries limit attribution of very small mapper functions.

## Next measured experiments

1. Reduce cached PRG/CHR byte-read and CPU bus-decode overhead. Together these
   paths take about half of sampled core time in both device workloads even
   with no backing reads. Preserve mapper banking/latches and cache semantics;
   compare the same scripted runs and output/state digests.
2. Reduce background tile/scanline work. Synthetic DWARF attribution identifies
   tile expansion as the largest single function; production PPU/orchestration
   is 35–38% of core samples. Keep code-size and output parity gates attached
   to each experiment.
3. Recheck exposed display wait after core improvements. Current ~1.8 ms is
   real but smaller than the ~8–10 ms core deficit against 16.64 ms NTSC.
   Ring resizing or playback-rate changes cannot repair that sustained deficit.

No speed optimization is included in this refresh. Both ROM runs are bounded
scripted workloads; they do not certify worst-case scene transitions, all ROMs,
PAL deadlines, or long-run smoothness. Shipping ELF is byte-identical before
and after these diagnostic-only hooks.

## Validation and open gates

Diagnostic-enabled filtered game tests pass (22 passed, 4 ROM diagnostics
ignored; filter also matches six unrelated cutscene tests). Full pinned CPU
vectors pass 2,420,000 gating cases in both optimized debug and release;
140,000 additional probes are scored separately and retain known failures.

Fresh no-panic run fails 13 functions from ten source locations, in shipping
and diagnostics images. Reports include unresolved indirect NES mapper teardown
(`instance.rs:87`) and the `step_scanline` call boundary (`instance.rs:286`),
with propagation through game/session/UI callers. None of the new timing hooks
is a reported failure. The gate remains failed; these reports are not proof
of newly introduced runtime panics, and no annotations were removed to hide them.

## Artifact identities

```text
5aed221e3c459fee99eb937f64084d008e21810620b02e5494d496b23b76fdcd  firmware-release-before.elf
bad20d6056ce472b8fb925d59299b3f8b9daddd541dc492523f5a0fb3667db46  firmware-probe-before.elf
b5164010146945c9816d85eeac86599354b45ef3a5d42675b481c8e71249d83a  firmware-probe-after.elf
dbd7e7de805eae82a650aeda91f927bc3fedebc9b759a63717709d8e8b7b86c8  m33-current.elf
c731df2e20ab8ef80a375af2b2cdbe4fe9d6e32991770338d7ef39a16cd4aa70  nes_reference
```
