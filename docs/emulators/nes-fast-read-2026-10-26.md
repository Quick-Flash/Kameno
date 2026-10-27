<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES fast-read and packed-tile results

Baseline and ROM/workload details: [NES performance refresh](nes-performance-2026-10-26.md).
Final source includes the resident-sector read path, bus callback specialization,
byte-row output, bank-base mapping, mapper callback removal for selected builds,
and amortized packed 4-pixel tiles. No mapper support or audio path was removed.

## M33 instruction counts

Counts are exact `instructions_per_frame` from the hot synthetic harness. Frame
and state digests match baseline in all cases.

| Case | Refresh baseline | Final | Reduction |
| --- | ---: | ---: | ---: |
| Background | 5,016,646.67 | 3,881,013 | 22.64% |
| Sprites | 5,315,358.50 | 4,163,391 | 21.67% |
| APU | 5,068,416.50 | 3,933,642.50 | 22.39% |

Final RAM hot section: 33,506 B. Last packed-tile variant saves 3.7% more
instructions than mapper-dispatch stage, with 124 B larger RAM code. Of that
change, TILE_MASKS occupies 64 B; remaining 60 B is machine/layout growth.
Palette broadcast adds 96 B to VM palette state. Byte-row stage had saved 864 B
of VM state, so final retains 768 B of that saving before other layout effects.

## Device results

Matched 40-second runs, 275 MHz. Stage table uses median of first four
pre-transition, no-SD core windows. Leaf-cache delta compares against midpoint
26.404 ms of refresh range 26.295–26.513 ms.

| Stage | FPS | Core median | Core change vs prior | FPS change vs prior |
| --- | ---: | ---: | ---: | ---: |
| Refresh baseline | 34–35 | 26.295–26.513 ms | — | — |
| Leaf cache | 41 | 21.630 ms | −18.1% | +6–7 |
| Byte row | 44 | 20.391 ms | −5.7% | +3 |
| Bank base | 44 | 20.131 ms | −1.3% | 0 |
| PRG feature gate | 45 | 19.762 ms | −1.8% | +1 |
| Amortized packed tile | 46 | 19.178 ms | −3.0% | +1 |

| Workload | Refresh | Final steady | Core time | Display time |
| --- | --- | --- | ---: | ---: |
| Punch-Out!! | 34–35 FPS | 46–47 FPS before transition | 19.036–19.230 ms | 20.952–21.167 ms |
| SMB3 | 36–37 FPS | 49–50 FPS | 17.469–17.847 ms | 19.389–19.768 ms |

Punch-Out final post-transition windows run 45 FPS at 19.691–19.761 ms core.
Punch-Out transition window amortizes 22 us/frame of SD reads (`sd-max` 625 us)
and triggers existing audio queue guard once, dropping 735 samples. Dry events
remain 40–47 per window. SMB3 reports 34–38
dry events per window, no overflow. Neither title meets scheduled frame
completion deadlines in steady windows. Both runs report zero SD errors; these
results show speed gains, not native-rate/audio acceptance.

Compared with PRG feature-gate stage, representative pre-transition steady
Punch-Out core medians fall from 19.762 ms to 19.178 ms (3.0%). Probe NES
overlay grows 492 B (40,212 to 40,704 B). Final shipping NES overlay is
1,786 B smaller than refresh shipping overlay (42,302 B), and remains 516 B
above historical 40,000 B goal.

## Probe layout and artifacts

The 64-byte `TILE_MASKS` object sits inside `.nes_code` at 0x2002e534. Probe
ELF audit finds no direct flash branch targets or foreign overlay branches.
NES overlay has `__aeabi_memset` veneer with three call sites; veneer transfers
to XIP helper. NES overlay has no `__aeabi_memcpy` veneer. These calls remain
part of the measured code path.

Final probe ELF SHA-256:

```text
e349022734ac972508f9f0e5710716429c06ea088b071d5e27f41d09bacb4b12  amortized.elf
```

Shipping release ELF SHA-256:

```text
7b28990c25f73611522dc949296aa8e5948f85ad51b2e30739b917b8462bc5f1  supren
```

Shipping overlay sizes: NES 40,516 B; GB 29,608 B. Release build reports
439.35 KiB RAM. Source hash manifest:
`target/emulators/nes-packed-tile-2026-10-26/source-hashes.sha256`
(SHA-256 `3fcfb51ac148ff6eb559257113b6150b11912b084a23f9c180c4ab923780d6d8`).
Full probe, logs, M33 reports, ROM traces, and audits live under
`target/emulators/nes-packed-tile-2026-10-26/`.

## Gates

- Default and selected `supren-nes --lib`: 57 passed, 1 ignored each.
- NES diagnostic integration: 22 passed, 4 ignored.
- GB sector-cache suite: 5 passed.
- 15 ROMs × 3,600 frames: all current reference traces equal preserved baseline.
- 15 ROMs × 3,600 frames: cached/direct output, RAM, CHR, and battery state equal.
- Pinned 6502 vectors: 2,420,000 gating cases pass in optimized debug and
  release. 140,000 non-gating probes remain separately scored.
- `cargo xtask build-release`: passed.
- `cargo xtask no-panic`: same 13 failing functions as refresh; the only text
  location shift is `instance.rs:286` to `instance.rs:303` for the same caller.
  No new correctness failures. Two `panic_unproven` functions remain provable.

Final trace report: `all15-final.json`; cached/direct report:
`cache-parity.log`; no-panic output: `no-panic.log`.
