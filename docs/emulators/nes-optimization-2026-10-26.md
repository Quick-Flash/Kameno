<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES cached-read, CPU bus and tile optimization

Baseline: [performance refresh](nes-performance-2026-10-26.md), source
`86011ad9b066247f826ec50990f8ab52541fe033` plus its diagnostic-only hooks.
Artifacts and rejected experiments:
`target/emulators/nes-opt-2026-10-26/`. Toolchain, ROMs, scripted input,
275 MHz clock and measurement options match the refresh. No supported mappers,
audio generation, display quality, frame cadence or session capacity were cut.

## Changes

- `SectorCache::read_rom` specializes the resident-ROM path instead of using
  the generic ROM/RAM locator and checking the result/map repeatedly. Slot
  indices and complete-sector bounds follow existing configuration/publication
  invariants. Failed fills still return FF without publishing a last-page hit;
  the next read retries. Used bits, eviction and reconfiguration invalidation
  retain their existing behavior. Shared flash miss handler keeps the opaque
  call boundary required by the GB/NES overlay arrangement.
- CPU PRG reads use native-width masks and one optional callback match.
  Internal RAM reads use a direct range check instead of the wider I/O match.
  Existing inlining decisions and mapper/I/O callbacks remain intact.
- Full PPU tiles use exact eight-pixel output/opacity arrays and a four-color
  palette window. The private unsafe helper documents `x <= 248` and palette
  offsets 0/4/8/12; both scanline callers already enforce those invariants.
  Pixel loops therefore avoid repeated scanline/palette bounds checks.
  Left-edge clipping runs once after each tile instead of inside every pixel.
  Partial edge tiles keep the existing pixel path. No lookup table or buffer
  was added.

Broadly inlining RAM/PRG CPU decoding was rejected: it saved about 3.8% BG
instructions but grew the synthetic hot section from 33,694 to 58,278 bytes.
Inlining only the RAM wrapper was also rejected: 41,186-byte section and a
sprite instruction regression. The retained CPU change adds only 16 bytes to
the synthetic section and improves all three workloads.

## Instruction and code-size gates

M33 runs retain three warmup frames, six measured frames and repeated counts.
All host/M33 frame and state digests equal the baseline. Counts include the
synthetic host; they are not device cycle timings.

| Workload | Baseline instructions/frame | Bus decoding stage | Bus + tile stage | Total reduction |
| --- | ---: | ---: | ---: | ---: |
| BG | 5,016,646.67 | 4,979,083 | 4,361,157 | 13.07% |
| Sprites | 5,315,358.50 | 5,279,289 | 4,658,971 | 12.35% |
| APU | 5,068,416.50 | 5,031,065.50 | 4,413,139.50 | 12.93% |

Synthetic hot section: 33,694 -> 33,710 bytes. Renderer inlining into the
harness's flash `_start` remains a harness limitation; production sizes are
measured independently.

| Production section | Refresh | Bus/cache stage | Bus + tile stage |
| --- | ---: | ---: | ---: |
| Probe NES overlay | 42,458 B | 42,410 B | 41,690 B |
| Probe GB overlay | 40,180 B | 38,840 B | 38,840 B |
| Shipping NES overlay | 42,302 B | — | 41,534 B |
| Shipping GB overlay | 40,140 B | — | 38,800 B |

NES shipping overlay shrinks 768 bytes. The shared cache specialization also
shrinks GB code by 1,340 bytes. The historical 40,000-byte NES goal remains
exceeded by 1,534 bytes. Shared session reservation remains 171,112 bytes;
shipping memory report is 439.35 KiB RAM. Largest explicit stack reservation
remains 8,448 bytes, not a runtime stack bound.

Probe ELF audits for both retained stages find no direct foreign-image veneer
branches in either overlay. The existing NES APU veneer to flash
`__aeabi_uldivmod` remains; indirect calls and data placement are not certified
flash-free by this audit.

## Device bus/cache stage

Same 40-second scripted Punch-Out workload as the refresh, with the same
sampling schedule and timing hooks. Excluding startup and the scene transition,
core means fall from 26.295–26.513 ms to 25.585–25.885 ms, approximately 2.6%.
Display wall time falls from 28.290–28.525 ms to 27.557–27.878 ms.

Backing-sector reads remain zero in those steady windows; a later transition
reads ten sectors, largest 568 us. Audio dry events remain 59–60 per window,
and every steady frame still misses the native deadline. This is a modest
cache-hit/bus gain, not a smoothness pass.

## Device bus + tile stage: Punch-Out

Final matched run reaches 37–38 FPS versus 34–35 FPS in the instrumented
refresh. Core means across no-read windows are 23.504–24.304 ms versus
26.295–26.513 ms. Most windows before the final scene state are
23.504–23.787 ms: about 10% less core time. Display wall means are
25.455–26.255 ms versus 28.290–28.525 ms; exposed wait remains about 1.75 ms.
Pixel conversion remains about 1.39 ms. No SD errors occur.

All 1,353 frames after the startup reporting window still miss their scheduled
completion deadline. One transition performs ten backing reads (largest
608 us). Audio dry events continue, and that transition triggers the existing
`push_nes` queue guard once, dropping 735 samples. The producer rejects a
frame when queued samples are already at least 1,120, even before the physical
2,048-sample ring is full. This policy was not changed by this optimization.
The event is a real failed audio gate, not a clean playback result.

Complete final PC histogram contains 70,582 samples over the same 300-frame
window: CPU/bus 29.60%, cartridge callbacks 19.69%, PPU/render 34.80%, mapper
5.63%, pixels 5.57%, flash 3.15%, APU 0.83%, other/audio 0.72%. Resolve only
NES-section symbols at each 32-byte bucket center, as in the refresh. CPU/bus
plus cached callbacks remain about half the sampled core cost. This does not
imply equal absolute time: the measured total core time is lower.

A paired host benchmark (best of three 6,000-frame runs per case) improves
6–7%, with equal synthetic digests. Host throughput is supporting evidence;
matched device results determine the retained gain.

## Device bus + tile stage: SMB3

Same final ELF, mapper 4, NTSC, 40 seconds of the matched scripted workload.
Steady throughput improves from 36–37 FPS to 40–41 FPS. Core means are about
22.0–22.4 ms versus 24.5–24.8 ms; display wall time is about 23.9–24.3 ms
versus 26.5–26.8 ms. Pixel conversion remains about 1.39 ms, and exposed
DMA/scheduling wait about 1.75 ms. Steady backing reads remain zero.

Native completion deadlines still fail. Audio dry events remain, though fewer
than the refresh; no SD errors or audio overflow are observed in this run.
Both titles therefore demonstrate useful performance gains, not native-rate
or long-run audio acceptance.

## Validation

- Core library: 57 passed, one external-vector test ignored in the normal run.
  Includes exhaustive bitplane/clipping coverage and a new exact right-edge
  tile/neighbor-preservation case for the unsafe tile-window invariant.
- Pinned CPU vectors: all 2,420,000 gating cases pass in optimized debug and
  release; 140,000 known non-gating probes remain separately scored.
- Diagnostic integration filter: 22 passed, four ROM diagnostics ignored
  (filter also includes six cutscene tests).
- Shared GB filter: 13 passed, six diagnostics ignored, including cache
  eviction, failed-read retry, reconfiguration, EOF and GB bench-ROM parity.
- Fifteen approved ROMs, 3,600 scripted frames each: final reference-runner
  traces exactly equal the preserved pre-optimization executable. Separate
  final cached/direct integration run also passes output/audio/RAM/CHR/battery
  equality for all fifteen ROMs.
- Shipping release build passes. Fresh no-panic run still fails the same
  thirteen functions as the refresh; failed function sets were compared, not
  just counts. No annotations were relaxed and no new failure is hidden.

## Artifact identities

```text
63140a1748420a5e7e7465ab6079bc66f4ca3324e572fd797c817fb7847503d5  probe-bus.elf
46911190ce9b883b666d770342cbf3d4d31aebdfc454fc97b07a8a7e9f57af8c  probe-ppu.elf
194e0a38dccf99b473cd4f4037f63bb98a00d7c53569f7f7d4fa289f8467b22b  release-final.elf
9a2698ea15bf213ebb04411cc51785150e98a995ae9b9d05deb195386c279713  m33-ppu.elf
```
