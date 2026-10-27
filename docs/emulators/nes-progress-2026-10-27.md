<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES performance work: 2026-10-27

Goal remains smooth native-speed gameplay. Not achieved. User narrowed routine
hardware checkpoints to worst cases, Punch-Out and Kirby; broad game sweeps
must not run after every optimization. Luna owns tests and measurement review.

## Accepted instruction-fetch cache

CPU owns one 16-byte PRG copy. Hits bypass bank decoding and host callbacks.
Refill attempts copy only already-resident sectors and perform no backing I/O;
failure falls back to the original single-byte read. Bank offset changes clear
the tag. A failed provider also clears the tag before touching its output.
Only the seven selected immutable PRG boards enable this path. RAM execution,
mapper PRG overrides, DMA reads and normal byte fallback remain covered.

Frozen probe ELF: `target/emulators/nes-fetch-cache-2026-10-27/final/`.
ELF hash starts `f279755d`; before/after build source manifests match.

| Hardware checkpoint | Before fetch cache | With fetch cache |
| --- | --- | --- |
| Punch-Out | 50–52 FPS; core about 17–18 ms | 56–58 FPS; core about 15.3–15.9 ms |
| Kirby | about 58 FPS | 59–60 FPS; core about 14.0–14.6 ms |
| SMB3 (completed before scope narrowed) | 58–60 FPS with many missed deadlines | 60 FPS; five of eight windows had zero misses |

Punch-Out still misses deadlines and runs audio dry. Kirby transition windows
also retain dry events. These measurements do not prove stutter-free gameplay.
Telemetry windows are five seconds; SD time is amortized microseconds/frame,
while sd-max is one read's maximum latency.

Fetch validation: focused cache/provider tests, 67 core tests (one ignored),
2.42 million gating CPU vectors in each of debug and release, 43 required
system suites, and 15-ROM trace/cached-direct comparisons already completed.
No-panic still fails on the same 13 existing functions; no new failing function.
Generic M33 BenchHost does not enable resident prefetch and regresses about 3%;
actual cached firmware gains above decide acceptance. NES overlay grows by
1,192 bytes to 41,856 bytes; framebuffer and session reservations remain fixed.

## Rejected experiments

- Direct resident-sector descriptor in CPU bus: under 1% hardware gain and
  extra pointer lifetime/invalidation complexity. Removed.
- 256 decoded-tile entries: no synthetic gain over 64, costs another 4,608
  bytes of ROM cache space. Removed.
- NES final-strip schedule change: no material Punch-Out gain; removed,
  including its UI helper and tests. Original display schedule remains.

## Pixel worker: implemented

New copied line job contains 33 fetched background rows, fine scroll, mask,
32 raw palette indices and prepared sprites. Mapper fetches and hooks stay on
the emulation caller. Sprite overflow and sprite-zero detection stay there too.
The worker builds indexed pixels from the immutable copy and packs RGB444.
The job fits in the existing 256-byte line slot, using a published union tag.
End-strip reader exclusion protects the slot and destination buffer lifetime.

Targeted Punch-Out/Kirby correctness and hardware checks now pass as described
in [SD read-ahead notes](nes-sd-read-ahead-notes-2026-10-27.md). Both reach
60 FPS, but burst-related late frames and some audio gaps remain. Work paused
at user request; read-ahead is the next investigation, not implemented yet.
