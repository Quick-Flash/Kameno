<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES benchmark cartridges

Three computed NROM cartridges exercise steady background work, sprite/DMA/
sprite-zero polling, and all five APU channels with fastest looping DMC.
ROM bytes come from address functions and tiny annotated 6502 programs; core
retains no ROM image or full-frame output cache. Native output and audio feed
32-bit FNV hashes. CPU/audio state digest supplements shared frame image so
host/target agreement establishes workload identity beyond pixels.

Reset fills palette and nametable before enabling rendering/NMI. Background
NMI writes 128 nametable bytes inside vblank. Sprite case initializes all 64
OAM entries, eight per band, performs page-2 DMA each NMI and polls sprite-zero
hit. APU case maintains pulse, triangle, noise and looping DMC activity; its
NMI returns immediately. Every case enables background/sprite rendering.

Lead review fixed sprite main-byte dispatch being shadowed by generic BG range.
Direct computed-ROM byte assertions now cover dispatch, branch destinations,
startup fit and main-loop execution. Unit checks verify render enable, ordered
completion counts, populated CPU page/OAM, sprite polling progress, active APU
length/linear counters, advancing wave phases/noise and looping DMC movement.

Host measurements: best of three runs, 6,000 frames each; timings include
startup, output hashing and computed ROM access. These are host throughput,
not radio frame-time estimates.

| Case | Debug µs/frame | Release µs/frame | Frame/state digest |
| --- | ---: | ---: | --- |
| nes-busy-bg | 583.23 | 195.01 | 6acbfa65 / 95e159a2 |
| nes-busy-spr | 678.75 | 207.20 | 6acbfa65 / 8c4d46a1 |
| nes-busy-apu | 580.31 | 199.18 | 6acbfa65 / b054c921 |

Evidence: `target/emulators/nes-run/d2-host-bench.log`,
`d2-final-tests-release.log` and `d2-final-contract-tests.log`.

```sh
python3 -B tools/emulators/nes/nes-bench.py --candidate debug=target/debug/nes_reference --candidate release=target/release/nes_reference
mkdir -p target/emulators/nes-bench-roms
target/release/nes_reference --export-bench nes-busy-bg target/emulators/nes-bench-roms/nes-busy-bg.nes
target/release/nes_reference --export-bench nes-busy-spr target/emulators/nes-bench-roms/nes-busy-spr.nes
target/release/nes_reference --export-bench nes-busy-apu target/emulators/nes-bench-roms/nes-busy-apu.nes
```

Exported files are 40,976 bytes each. Standard Rust runner and corrected C agree
for ten frames of each exported image; report/hashes and traces live in
`target/emulators/nes-bench-roms/report.json`. These original test images can
be used for subsequent SD/hardware speed checks. Hardware upload commands are
pending firmware integration.
