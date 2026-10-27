<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES CPU/PPU pipeline: design notes

Status: design only. No code. Goal: move frame work to core 1 so core 0 can
run the CPU ahead of rendering, without changing emulated behavior.

## Why the simple split does not work

Rendering a line reads more than VRAM and OAM. It also depends on state that
core 0 owns or changes during the same line:

- CHR reads go through the cartridge callbacks (`nes_capture_host_chr_row`,
  `nes_mapper_ppu_tile_fetch`), so each pattern fetch touches the sector cache.
- Mapper PPU hooks (MMC2 latches, MMC3 A12 counting) run during tile fetches.
  The MMC3 IRQ they raise is an effect on the CPU. Those counters must advance
  in the same order as the CPU's bank writes and PPU fetches.
- CPU writes to VRAM, palette and OAM during line N+1 would change what a
  render of line N reads, unless the render uses a snapshot.

## What a pipelined design has to do

1. Keep A12/IRQ counting and any mapper-visible fetch order on core 0, in the
   same sequence as today. This is the part that cannot move.
2. Snapshot per line the inputs that pixel generation reads: nametable and
   attribute bytes used, palette RAM, OAM, control, mask, scroll latch,
   the CHR bytes for each fetched row (captured on core 0, since reads go
   through callbacks).
3. Run pixel generation (`nes_render_background_line`, sprite prep, and the
   RGB444 pack in `games/src/nes/host.rs`) on core 1 from that snapshot.
4. Keep the display ping-pong: core 1 writes strip rows, DMA sends them.

Snapshot size per line is roughly 1 KB nametable/attribute bytes, 32 palette,
256 OAM, and up to 8 CHR rows of 16 bytes each. Copying that per line is cheap
compared with the CHR callback cost, but the design must be measured.

## Options considered

- Off-core APU synthesis: about 1–3% of frame instructions. Small win; low risk.
- Pixel pack + DMA prep on core 1 from a per-line index buffer: about 8% of core
  time (`pixels` ~1.4 ms). Needs a small ring of index lines (256 B each); the
  strip rows are the display task's buffers, so the handoff must respect them.
- Full CPU/PPU pipeline: largest gain, largest risk. Needs items 1–4 above and
  a parity gate against the reference traces (15-ROM smoke, system suites).

## Recommended order

1. Pixel pack and strip-prep on core 1 (small handoff, measurable on device).
2. Snapshot-based line render on core 1, with A12/IRQ work left on core 0.
3. Re-measure. Only then decide whether the CPU can run ahead.

Parity gates for every stage: nes-suites 43/43, smoke 15/15 with identical
trace and image hashes, nes6502 gating vectors, and device checkpoints.

## Stage 1 finding: display ordering blocks the overlap

`src/tasks/display.rs` joins the DMA send of strip N-1 with the render of
strip N. The send needs its pixels packed before the join starts, and strip
N-1 finishes rendering right at that point. Packing on core 1 therefore has
no window to overlap core 0's CPU work in the current two-buffer ping-pong.

Overlap needs a third strip buffer and sending strip N-2 while strip N-1 is
packed and strip N is rendered. That change is in the shared display loop, so
it changes timing for every page. It is not a NES-only edit. It needs its own
gate on the other pages' device behavior before NES work can build on it.

## Stage 1a: deferred NES line pack (kept, no speed change yet)

`draw_line` now records each line's 240 source indices and a palette snapshot;
`end_strip` packs them. The line copy lives in a `#[panic_unproven]` helper
because LLVM lowers the copy to `__aeabi_memcpy` in another overlay. Gates:
NES tests (debug and release), 6502 vectors, suites 43/43, smoke 15/15 with
identical hashes, no-panic 13 (same functions), release build. Frame timing is
unchanged. This is the data path the core-1 worker needs.

Still needed for overlap: a third strip buffer (pack strip N-1 while strip N
renders), a ring of two strips of pending lines, and the core-1 worker with a
done signal. Those change the shared display loop.

## Stage 1 attempt history (first try, reverted)

Tried: `draw_line` records each line's 240 source indices and palette snapshot
into a per-strip ring; `end_strip` packs the ring into the strip rows. Output
was identical and all NES tests passed after two tests read rows after
`end_strip`. `cargo xtask no-panic` went from 13 to 15 failing functions: two
new "indirect call (unverified)" sites inside `NesHost::draw_line`. Reverted to
keep the gate at 13. Next try: find the call target at the new site first
(`.nes_code` address shifts with each build), or restructure the record so it
does not pull in the call.

## Next (written after steps A and B)

Done in this pass:
- A1: palette snapshots per strip plus a 1-byte palette id per line, KEPT.
- A2: the NES core renders each line into a host-owned ring slot (`Output.line_buffer`), so the index copy is gone, KEPT. `pixels` on device fell from about 0.67 ms to about 0.06 ms.
- B: APU off core 0, REJECTED. The device histogram puts APU at 0.59–0.70% of core samples (about 0.1 ms/frame), under the 0.3 ms threshold.

Measured gap to 16.64 ms core per ROM (device, 40 s, steady windows; core ms and deadline misses per window):

| ROM | core ms | gap to 16.64 | misses/window | dry/window |
| --- | ---: | ---: | ---: | ---: |
| Super Mario Bros. 3 | 16.10 | under by 0.54 | 263 | 36 (palette-step log) |
| Punch-Out!! | 18.46 | over by 1.82 | 235 | 46 |
| Kirby's Adventure | 16.29 | under by 0.35 | 262 | 32 |
| Mega Man 2 | 15.08 | under by 1.56 | 279 | 18 |
| Contra | 14.66 | under by 1.98 | 275 | 15 |
| Super Mario Bros. | 14.89 | under by 1.75 | 282 | 16 |

Core time is now under 16.64 ms on five of six ROMs. Deadline misses (235–282 per window) and dry events (15–46) are not zero on any ROM. Display wall time is about 1.7–2.4 ms above core, so the frame is still bound by the last strip's DMA and the strip-end wait, not by core time.

Stage 3 plan (not started): snapshot-based line render. Core 0 keeps the mapper A12/IRQ counting and the CHR fetch callbacks in their current order. Core 1 renders pixel output from a per-line snapshot of nametable, attribute, palette, OAM, scroll, mask and the CHR rows fetched. Gate: the nes-suites 43/43 and smoke hashes must stay identical.

Display overlap (not started): a third strip buffer. Send strip N-2 while strip N renders and strip N-1 is packed on core 1. This changes the shared display loop for every page, so it needs a device check on NES plus one other page.
