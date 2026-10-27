<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES optimization loop log

Current continuation: [2026-10-27 progress](nes-progress-2026-10-27.md).
Goal remains unmet. Historical iterations below preserve earlier measurements;
current user instruction continues until smooth gameplay and limits routine
hardware checkpoints to worst cases, Punch-Out and Kirby.

## Device baseline (current tree, 40 s, steady windows, first window skipped)

| ROM | FPS | core ms | pixels ms | display ms | deadline misses | dry | overflow | SD reads/errors |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| SMB3 (MMC3) | 51 | 17.4 | 1.41 | 19.3 | 256 | 33 | 0 | 0 / 0 |
| Punch-Out (MMC2) | 45 | 19.6 | 1.42 | 21.5 | 230 | 46 | 0 | 0 / 0 |
| Kirby (MMC3) | 50 | 17.5 | 1.41 | 19.4 | 255 | 35 | 0 | 0 / 0 |
| Mega Man 2 (MMC1) | 54 | 16.1 | 1.41 | 18.0 | 274 | 25 | 0 | 0 / 0 |
| Contra (UxROM) | 55 | 15.8 | 1.41 | 17.7 | 267 | 22 | 0 | 0 / 0 |
| SMB1 (NROM) | 55 | 16.0 | 1.41 | 17.9 | 275 | 23 | 0 | 0 / 0 |

Logs: `target/emulators/dev-base-*.log`. Mean core is above 16.64 ms on SMB3,
Punch-Out and Kirby. Mean core is below 16.64 ms on Mega Man 2, Contra and SMB1,
but every ROM still misses about 230-275 deadlines per window, so the target
(zero misses) is not met on any ROM.

## M33 baseline

| Case | instructions/frame | ramfunc |
| --- | ---: | ---: |
| BG | 3,735,058 | 33,506 B |
| Sprites | 4,027,289 | 33,506 B |
| APU | 3,787,688 | 33,506 B |

Digest `6acbfa65` (state BG `14f877f2`, sprites `c1c82a7c`, APU `78f35010`).

## Iterations

| # | Change | M33 BG / spr / APU vs baseline | ramfunc | Device | Result | Why |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Pack 8-pixel tile row into one u64 store (`nes_draw_background_tile`) | +0.4% / +0.2% / +0.4% | 33,506 B | not run | rejected | Counts increased on all cases; the per-half stores were already cheap. |
| 2 | Blank-tile fast path (`lo \| hi == 0`) in `nes_draw_background_tile` | +1.5% / +1.3% / +1.5% | 33,506 B | not run | rejected | Blank tiles are not common enough in these workloads to pay for the extra branch. |
| 3 | Pixel pack loop in `games/src/nes/host.rs` `draw_line`: iterate `indices[8..248].chunks_exact(2)` instead of indexing per pair | not measured by M33 (firmware-only); tests pass | not changed (no-panic still 13) | SMB3 core 17.4 -> 17.2 ms (3 windows); pixels 1.41 -> 1.42 ms; misses 256 -> 258 | kept | Consistent ~1% core gain; pixel stage itself unchanged, so the saving is elsewhere in the frame. Gates: nes unit tests (debug+release), nes6502 vectors, nes-suites 43/43, smoke 15/15 with identical hashes, no-panic (same 13), build-release all pass. Checkpoint after change: Punch-Out 19.6->19.3, Kirby 17.5->17.3, Mega Man 2 16.1->16.0, Contra 15.8->15.7 ms core; no ROM worse by >1%. SMB1 not rerun. |
| 4 | Two-entry MRU last-page cache in `games/src/gameboy/cache.rs` `read_rom` (code/data bank alternation) | not measured by M33 (host bench does not use SectorCache) | not changed | SMB3 core 17.2 -> 17.0-17.1 ms (~1%); misses 256-261 | rejected, reverted | Gain at the 1% keep threshold; reverted to keep the shared GB/NES cache unchanged. Unit tests passed before revert. |
| 5 | Stage 1a: defer NES line pack to `end_strip` (indices + palette snapshot per line); copy in `#[panic_unproven]` helper | M33 not affected (firmware path); tests and all gates pass; no-panic 13 | not changed | not run (no speed change by itself) | kept | Prerequisite for core-1 pack; overlap needs display change (3rd strip buffer) and core-1 worker. |
| 6 | Core-1 line packer: core 0 records each line (indices + palette copy) and publishes it; core 1 task `tasks/nes_pack.rs` packs lines; `end_strip` waits for the last line. No display-loop change. | M33 not affected (firmware path). Gates: nes tests, 6502 vectors, suites 43/43, smoke 15/15 identical hashes, no-panic 13 (same locations), release build, RAM 439.34 KB. | not changed | core ms before -> after: SMB3 17.2 -> 16.7, Punch-Out 19.6 -> 19.0, Kirby 17.5 -> 16.8, Mega Man 2 16.1 -> 15.6; display wall unchanged (strip-end wait and DMA exposure); misses unchanged within 2 per window. Pixel stage 1.42 -> 0.67 ms (remaining cost is the per-line copy). | kept | Core gain ~3% on every ROM measured; no ROM worse. Next: remove the per-line copy (~0.67 ms) and reduce the strip-end wait. Packer must keep yielding; a spinning packer starved ADC/SD and the ROM never started. |
| 7 | Step A1: palette snapshots per strip (33 slots) and a 1-byte palette id per line instead of a 128-byte copy | host tests and all gates pass (nes unit, 6502, suites 43/43, smoke 15/15 identical, no-panic 13, release build); pack helper for the snapshot is panic_unproven | not changed | core ms: SMB3 16.73 -> 16.50, Punch-Out 19.0 -> 18.7, Kirby 16.85 -> 16.6; pixels 0.67 -> 0.44 ms; misses unchanged | KEPT | ~1.4% core on every ROM measured, none worse. Index copy (240 B/line) is the remaining 0.44 ms. |
| 8 | Step A2: NES core renders each line into a host-owned ring slot (`Output.line_buffer`, `Host::line_buffer`); draw_line skips the copy when indices already sit in the slot | all gates pass: nes unit (debug, release), games nes tests, 6502 vectors, suites 43/43, smoke 15/15 identical hashes, no-panic 13 (same locations), release build | not changed | core ms: SMB3 16.50 -> 16.10, Punch-Out 18.72 -> 18.46, Kirby 16.62 -> 16.29; pixels 0.44 -> 0.06 ms; display SMB3 19.18 -> 18.72; misses SMB3 256 -> 263, Punch-Out 235, Kirby 262 | KEPT | ~1.4-2.4% core on every ROM, none worse. Misses are within noise of the prior window but not improved. |
| 9 | Step B: move APU synthesis to the core-1 packer | not built. Measurement from the device histogram in nes-performance-2026-10-26.md: APU is 0.59% (SMB3) and 0.70% (Punch-Out) of core samples, about 0.1 ms/frame, under the 0.3 ms threshold. | not changed | none (not run) | REJECTED (too small) | Below the decision threshold, so no code was written. Revisit if device APU share rises. |
| 10 | Display: taper the last strips of windows >= 96 rows (32... then 24, 16, 12, 8, 4) in `src/tasks/display.rs`, so each send hides under the next render and the unoverlapped final send is 4 rows | release build, no-panic 13 | not changed | display ms before -> after: Contra 17.3 -> 16.2 (60 fps, dry 0), SMB3 18.72 -> 17.48 (51 -> 56 fps, dry 36 -> 16), Punch-Out 21.1 -> 19.8 (45 -> 49 fps), Kirby 18.9 -> 17.8 (50 -> 55 fps), Mega Man 2 17.7 -> 16.5 (54 -> 59 fps, dry 2), SMB1 17.5 -> 16.5 (55 -> 59 fps, dry 1) | KEPT | Largest single gain so far. Affects every page with a tall dirty window; non-NES pages not checked on device. |
| 11 | Display: also taper the first strips (4, 8, 12, 16, 24) | built | not changed | Contra display 16.2 -> 16.4, SMB3 17.48 -> 17.70 | REJECTED | Frames are render-bound at the start, so extra strips only add overhead. Reverted. |

Iterations 1, 2, 4 and 11 were reverted. Later kept changes supersede the initial baseline above.

## Kept changes

Iterations 3, 5, 6, 7, 8 and 10 remain in the working tree: pixel packing loop,
core-1 packing with direct line buffers and palette snapshots, and tapered
final display strips. Host-CHR capture gated to non-resident banks also remains.
The latest measured display timings are in iteration 10; the initial baseline
table predates these changes.

## Next candidates

- Tile-row cache: decode each BG tile's 8 rows once per tile row instead of per
  scanline, keyed on pattern/bank/palette and invalidated on CHR bank, palette
  or mapper change. Largest remaining cost in `nes_draw_background_tile`
  (about 70% of BG instructions). Structural; needs parity gates and review.
- Cartridge PRG/CHR callback cost (about 20% of device core samples): batch
  reads per cache sector instead of per byte.
- Per-frame `nes_render_background_line` setup (attribute and pattern-bank
  lookups) could be hoisted out of the tile loop.

## 2026-10-27 continuation

Goal remains zero stutters across SMB3, Punch-Out, Kirby, Mega Man 2, Contra
and SMB1. Mean FPS alone does not prove it; check frame deadlines, audio dry
and overflow counters, SD errors and gameplay transitions.

Candidates under measurement:

- Fetch both CHR pattern planes through one `BusVtable.chr_read_row` callback.
  Byte reads retain their original order and occur before mapper tile hooks.
- Stop MMC3 CPU callbacks after its A12 low filter saturates, and while A12
  is high. Falling edges rearm the callback; state reapply derives its state.
- Close a lifetime race in the core-1 packer: unpublish the active ring and
  wait for the reader before resetting strip memory. Synchronous fallback
  never publishes its ring. Reader acquisition excludes concurrent packers.

Frozen A/B images and logs: `target/emulators/nes-row-read-2026-10-27/`.
`NES_PLAY_ELF=<saved.elf> cargo xtask nes-play-device '<rom>#profile#input' 40`
runs an exact saved image without rebuilding firmware. Without `NES_PLAY_ELF`,
the command builds current sources as before.

Fresh pre-candidate Punch-Out baseline, after initial window:
50–51 FPS / 17.884–18.002 ms core / 19.305–19.415 ms display in early
no-SD windows; later no-SD windows 49 FPS / 18.683–18.743 ms core /
20.099–20.152 ms display. Dry 35–41 per window, overflow 0, SD errors 0;
246–256 missed deadlines per window. Baseline ELF:
`target/emulators/nes-current-2026-10-27/baseline-punch.elf`.
Candidate acceptance remains pending hardware comparisons and parity gates.

Validation so far: 15/15 ROM traces matched saved reference across 3,600 frames
per ROM; 43/43 required system suites passed. No-panic reports the same 13
existing failing functions. Three deterministic ring lifecycle tests pass.
Four paired-cache tests cover resident data, crossing sectors, EOF and retry.

First combined-row implementation is not a performance win: exact snapshot
M33 comparison is BG 3,733,701 → 3,770,755, sprites 4,013,029 → 4,052,671,
APU 3,786,330 → 3,823,385 instructions/frame (about 1% regression).
Punch-Out also failed to improve. Comparing against older dispatch results
would falsely report a gain; use `m33-pre-row/results.json` and
`m33-current/results.json` in the dated artifact directory.

Revised candidate gives `SectorCache::read_rom_row` a leaf resident path with
two loads and a separate opaque slow helper. Its device result is pending.
The generic synthetic Host does not use SectorCache; retain the bus change
only if cached firmware measurements justify its cost.

Revised paired-cache path is retained after matched Punch-Out windows: early
no-SD core 17.624–17.742 ms / display 19.091–19.209 ms, about 1.5–2% faster
than the frozen pre-row image. Later no-SD core 18.293–18.311 ms / display
19.750–19.754 ms. Dry 33–39 per five-second window; overflow 0, SD errors 0;
250–259 missed deadlines per window. It is not stutter-free. Leaf ELF and log
are in `nes-row-read-2026-10-27/leaf/`. SMB3 reaches 57 FPS with the candidate;
exact frozen pre-row SMB3 comparison is running.

Next candidate, not yet accepted: direct CPU PRG reads from the current
resident sector. `CacheTables` owns the canonical `RomWindow` in an
`UnsafeCell`, so moving the host cannot move its descriptor. Eviction and
cache reconfiguration invalidate its page before storage reuse. An optional
pointer in the CPU bus allows matching-page reads to bypass callbacks.
Misses use the host. PPU still uses the paired callback. Snapshots and upcoming
results: `target/emulators/nes-direct-window-2026-10-27/`.
