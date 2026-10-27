<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES SD burst reduction: next work

Paused at user request. Read-ahead is investigated, not implemented.
Continue from accepted instruction-fetch cache and core-1 pixel jobs.
Routine hardware checkpoints: Punch-Out and Kirby only, per user instruction.

## Current measured state

Both worst-case titles reach 60 FPS. Punch-Out core time is about 13.5–14.4 ms;
Kirby settles near 12.2 ms. Some late frames and audio gaps remain.

Line-job logs: `target/emulators/nes-line-jobs-2026-10-27/final/`.
Frozen tested diagnostic ELF SHA-256:
`28d658b333dbcf0d1c71799aae7f2df8635e8b9f194c18ec047c7452bd0b222d`.

Five-second windows after the first startup/open window:

- Punch-Out: 71 missed deadlines, maximum lateness 3.905 ms, zero audio dry
  or overflow events. Largest cluster coincides with 10 SD reads; some misses
  also occur without SD reads.
- Kirby: 35 missed deadlines, 11 dry counter increments, zero overflow.
  Largest burst: 150 SD reads, maximum frame 24.516 ms and lateness 8.973 ms.
  Later four windows have zero deadline misses. One no-read/no-miss window
  still has two dry counter increments, so SD does not explain every event.
- SD fields are amortized microseconds/frame; sd-max is maximum individual
  read latency. Individual reads in these runs were roughly 0.5–0.7 ms.
  Dry counter increments are not necessarily separate audible episodes;
  inspect mixer counting before interpreting them as such.

## Findings from source

- `games/src/gameboy/cache.rs` uses 512-byte demand-loaded sectors shared by
  NES and GB. Current ROM instruction prefetch copies resident bytes only;
  it does not fetch SD data early.
- `tasks/gb_card.rs` owns the firmware RomStore implementation. SD task lends
  the card exclusively to the emulator session, which runs blocking reads
  with `block_on`. Another core must not access that card concurrently.
- `Store::read_sectors` loops through 512-byte temporary blocks and calls
  `read_raw` once per sector. Passing a larger buffer currently does not
  amortize reads into one multi-block command.
- File mapping uses RomLayout extents. Adjacent file sectors need not have
  adjacent physical LBAs; batching must respect extent boundaries.
- Core-1 pixel jobs carry copied data only. Cache ownership remains on the
  emulation caller. Preserve that separation when adding read-ahead.

## Next investigation and implementation order

1. Profile only Punch-Out/Kirby: cache capacity, repeated versus first-time
   misses, active PRG/CHR working sets, and chronological sector sequences.
   Existing ignored `working_set` / cache diagnostics in
   `games/src/nes/cart_diag_tests.rs` can supply host locality evidence.
2. Determine whether pinning frequently reused ROM pages prevents eviction
   without starving changing banks. Do not pin blindly or assume extra RAM.
3. Queue cache-aware bank/sequential read-ahead, then spend measured spare
   frame time loading a bounded amount before demand. Keep synchronous miss
   fallback and failed-read retry semantics. Do not move a long eager bank
   load into a single frame and create a larger stall.
4. Consider real contiguous multi-block reads after verifying SD driver
   support, alignment, extent boundaries and cache-slot ownership. The
   current RomStore loop needs changing before larger requests help.
5. Background SD on core 1 requires an explicit exclusive-card/request
   ownership redesign; current lending contract forbids simultaneous access.
   Prefer same-caller idle-time prefetch first if frame budget supports it.
6. Compare per-frame maxima, deadline lateness, audio dry/overflow and read
   bursts, not only average FPS. Use the same scripted inputs and frozen ELF.

No SD read-ahead, pinning or batching changes were made yet. Goal remains
unmet: do not describe all gameplay as verified stutter-free.

## Accepted work and validation before pause

Instruction-fetch cache and copied pixel jobs are implemented. Mapper fetch
order, IRQ timing, sprite overflow and sprite-zero status stay on emulation
caller; worker generates pixels and packs RGB444 from immutable snapshots.
The job fits the existing 256-byte ring slot; reader exclusion protects close.

Punch-Out/Kirby each matched reference for 3,600 frames, including per-frame
CPU/PPU state, pixel/audio hashes, RAM and battery data. Targeted pixel,
mapper and publication/lifecycle checks pass. Fetch-cache CPU vector gates
passed 2.42 million cases in debug and release before pixel work.
Shipping release build passes; formatting/LF checks pass. No-panic still
reports the same 13 pre-existing failing functions at 10 locations; no added
failing function. `pack_one` and `NesHost::draw_line_job` prove clean.
`record_job_copy` retains documented unproven memcpy debt.

Current release stack report: start_named 13,568 B, USB dispatch 8,448 B,
SD task 8,256 B. Matched accepted-fetch and pixel-job probe ELFs have identical
largest frames (start_named 13,632 B). Historical 8,448 B maximum came from
older source/profile and cannot establish a pixel-job regression.
