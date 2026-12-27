<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# ESP32-P4 v3.2 LLVM tuning, 2026-12-26

Measured with `rdcycle` in internal RAM on the board, nightly-2026-11-23,
release optimization, same RISC-V features as the firmware. Each timing
followed a warm-up call. Test loops used 512 groups of four pseudorandom
u16s, calling SNES `colour::blend::<false>` once, `gauss::interpolate`
once or `brr::decode` three times per group. The combined checksum agreed
across builds for each input. These are isolated loops with synthetic data.
Game frame times were not measured.

Median cycles over 142 runs per variant with the second input (lower wins).

| LLVM tuning | Blend | Gaussian | BRR |
| --- | ---: | ---: | ---: |
| Rocket (current) | 10,188 | 14,356 | 132,199 |
| Rocket, post-RA machine scheduler disabled | 10,302 | 14,353 | 132,254 |
| Rocket, unroll count 4 | 9,447 | 13,589 | 131,915 |
| Rocket, unroll count 2 | 9,734 | 13,841 | 207,099 |
| Syntacore SCR3 RV32 | 9,455 | 13,585 | 132,150 |

First input (138 runs per variant) also favoured SCR3 by 6.3% for blend
and 5.4% for Gaussian. Forcing the post-RA scheduler on with Rocket
changed all three medians by at most 0.1%. SCR3 grew the blend loop from
146 to 500 bytes and Gaussian from 126 to 416. Rocket with
`-Cllvm-args=-unroll-count=4` matched SCR3 on the second input.

Keep Rocket. Full `cargo kameno` with `-Z tune-cpu=syntacore-scr3-rv32`
failed both the overlay size check and the 26,000-byte minimum main stack
check. Rocket linked with 240 bytes spare in the SNES overlay and 484 in
SA-1. Test unrolling only in individual hot loops where space permits.

### Load scheduling after compilation

Tested a temporary post-link pass on the RAM benchmark only. Within a
straight-line sequence it swapped an independent integer operation with
a neighbouring instruction to separate a load from its consumer. Kept
instruction encodings, entry addresses and total bytes fixed. Added a
synthetic palette loop taking 1,792 pixel indices, looking up a colour
in 256 entries and blending it with a fixed colour. Two input seeds,
at least 126 timings per variant per seed, matching combined checksums.

| Palette loop | Median cycles, seed 6991 | Median cycles, seed 9023 |
| --- | ---: | ---: |
| Rocket | 38,122 | 38,217 |
| Rocket, unroll count 4 | 33,743 | 33,818 |
| Same, three swaps | 33,340 | 33,431 |
| SCR3 | 33,473 | 33,561 |
| Same, three swaps | 33,124 | 33,168 |

Each swap moved an independent add between a halfword load and a byte
extension. The swaps saved 1.1–1.2% on top of four-way unrolling on
Rocket. No eligible swaps in stock Rocket's four loops, or in the
original three loops for SCR3 or Rocket with four-way unrolling.

Full Rocket build with global `-Cllvm-args=-unroll-count=4` also failed
the overlay size and 26,000-byte main stack checks.

### Scheduling the SNES DSP

Ran the repository's DSP module and PIE routines in a standalone RAM
benchmark on P4 v3.2. Rocket tuning, same target features as firmware.
Reassembled both control and scheduled Rust assembly with Clang. Each
image was 18,272 bytes. Eight voices played synthetic looping BRR data,
with 16 warm-up samples and 256 timed stereo samples. Two seeds (319,
9023), at least 100 runs per seed and build. Output checksums (rotate
and XOR, reported modulo one billion) matched for each seed across all
three modes and builds.

| DSP path | Median cycle reduction, 34 adjacent swaps | 48 moves, search up to six positions and include branch consumers |
| --- | ---: | ---: |
| Exact steps | 0.23% | 0.94% |
| 8 samples per run | 0.25–0.26% | 0.35–0.36% |
| 64 samples per run | 0.17–0.21% | 0.20–0.24% |

The temporary pass moved independent integer operations between a load
and its consumer within straight-line code. The wider search helped most
on exact steps. These timings exclude the rest of the emulator, PSRAM
traffic and display contention. No change to production builds.

### Wider scheduling in Kameno, Star Fox demo

On ESP32-P4 v3.2, ran Star Fox (USA, Rev 2) from SD without input.
Compared the same Rocket firmware with and without wider scheduling in
SNES code. The temporary pass moved independent integer operations up
to six positions to separate loads from consumers. It replaced 766
straight-line groups in 192 functions, using unique byte matches within
each function. Both images were 4,135,104 bytes. Left SA-1 alone.

Each run covered the first 3,600 frames. Order was stock, scheduled,
scheduled, stock. Matched starts by time since boot. FPS uses the device
timestamps of the first and last 300-frame reports (3,300 intervals).
Emulation time measures `console.run_frame` only. Late means over 16,667 µs.

| Start after boot | Build | Emulated FPS | Mean µs | Worst µs | Late |
| --- | --- | ---: | ---: | ---: | ---: |
| 57 s | Stock | 60.001 | 9,183 | 22,127 | 130 |
| 57 s | Scheduled | 60.001 | 9,177 | 21,954 | 130 |
| 14 s | Stock | 60.001 | 9,172 | 21,971 | 132 |
| 14 s | Scheduled | 60.002 | 9,154 | 21,967 | 131 |

Mean saving about 12 µs (0.13%), comparable to variation between runs.
The UI reported about 38.65 new pictures per second in all four runs
(measured between first and last 300-picture reports). Star Fox repeats
pictures. No measurable FPS gain or consistent improvement in slow frames.
Kept stock scheduling. Only this demo was tested.

A script that cleaned up and rescheduled the assembly of the whole firmware
(fat LTO) saved 926 of 3,581,382 bytes of functions, 112 of them in the SNES
core. It was removed.
