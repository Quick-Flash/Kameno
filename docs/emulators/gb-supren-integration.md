<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Plan: Game Boy in the Supren games catalog

Status (2026-10-23): the **Game Boy** entry plays `.gb`/`.gbc` files from the
SD card's `/GB` folder at full speed with sound, battery saves and the MBC3
clock (see "Game Boy entry" below). Phases 2–5 are implemented in the shape
described there, which differs from the plans further down where noted. This
is work-plan task 7 (S4/S5 in [gb-cleanup-goals.md](gb-cleanup-goals.md)).

## Game Boy entry (implemented)

Files: `supren-games/src/gameboy/` (`store.rs` card interface, `cart.rs` host
and page cache, `runner.rs` emulation pacing, `audio.rs` sound, `mod.rs`
session), `supren-games/src/session_scratch.rs`, firmware
`tasks/gb_card.rs` (card lending, `RomStore`) and `tasks/emu.rs`
(emulation task).

- **Memory.** Release RAM is 440.3 KB against 371.8 KB before any emulator
  work (commit `a1fc0d0`; RAM sections of the release ELF, `.gb_code`
  counted once since it overlaps `.gb_session`). 64 KB of that is a chosen
  ROM cache extension (`GB_CACHE_EXTRA`, 2026-10-24): in play, Pokémon
  Puzzle Challenge reads ~75 KB of distinct ROM a second, twice the cache
  the drone sim's scratch alone leaves, so it missed ~29 sectors a frame
  (~19 ms of card time) and could not hold full speed; with the extension
  it misses under one a frame. The other titles gain little past 32 KB.
  Copying ROMs to flash instead was rejected (load time, 2 MB of flash).
  The remaining +2.9 KB: ~1.3 KB because the machine (50,352 B on target,
  ~49 KB of it WRAM and VRAM) makes `ActiveGame` larger than Balmung
  (49,288 B), the largest game before; ~0.5 KB of statics (the card's
  `SharedCard` slot, the USB start argument, the emulation task's
  telemetry, counters); the rest alignment. Otherwise the Game Boy adds
  no buffers of its own:
  - `GameBoyLive` (in `ActiveGame`) is the 50,352 B machine plus 208 B
    (50,560 B on target); the ROM list, the cartridge tables and the ROM
    name live in the shared scratch.
  - The shared session buffers (`session_scratch`: the drone sim's
    105.6 KB scratch plus `GB_CACHE_EXTRA`) hold, while a Game Boy machine
    exists: the emulator's hot code (`.gb_ramfunc`,
    38.5 KB), copied there from flash when the machine is built and linked
    to run there (memory.x: `.gb_code` overlaps `.gb_session`); one frame
    of 6-bit palette indices (17 KB); the 8 KB sound ring; the cartridge
    tables; and the pool (~104 KB) for the page map and cache slots.
  - Cartridge RAM is not held whole: its 512-byte pages go through the same
    cache, backed by the `.sav` file's own sectors on the card (created or
    grown to size once through FAT, then read and written raw). Changed
    pages are written at save points (and when evicted, only if every
    slot holds one).
    Games touch most of their RAM only while saving, so 32 KB-RAM carts
    (Pokémon, Link's Awakening DX, Mario Tennis) keep ~195 cache slots
    instead of ~140. Host check: all 25 titles below match direct ROM and
    RAM access frame for frame over 3600 frames, and the save file ends up
    identical to the directly emulated RAM.
  - PC-sampling buckets (4 KB) exist only in the device-tool build
    (`gb-diagnostics` feature), handed to the runner by the firmware.
- **ROM streaming.** Entering takes the SD card from `sd_card_task`, which
  parks until it is returned (music stops; USB file operations and music
  reads fail meanwhile). Opening a ROM reads one byte per cluster through
  FAT and records which card block each read loaded, giving up to 32 runs of
  sectors without filesystem internals; the first sector is checked raw
  against FAT. A cache miss reads that 512-byte sector synchronously
  (`block_on`; card delays poll the clock while lent, since
  `embassy_time::Timer` needs the executor). Slots are replaced by clock
  (second chance): a slot is marked when a read moves onto its page, and
  the replacement hand clears marks until it finds an unmarked slot; it
  also passes over changed RAM pages (unless every slot holds one), since
  writing one back mid-frame stalled Super Mario Land 2 for 168 ms. Over
  the 25 titles (host, the ~40 KB pool before `GB_CACHE_EXTRA`, 2400
  frames without input) that misses 23% less than first in, first out
  (3,384 against 4,419), mostly by keeping bank 0; random replacement
  missed more than FIFO in 24 of 25. The largest bursts are pages a scene
  touches for the first time, which no policy or size avoids: Oracle of
  Ages needs 44 in one frame with the extension too.
- **Emulation task and picture.** `emu_task` (shared with the NES) runs the machine at
  59.73 Hz on whichever core is free, overlapping the display's SPI
  transfers (~13.5 ms per 240×216 picture). PPU and display share the one
  frame line by line (`beam.rs`): the display draws the frame being
  written, waiting for lines not yet written; the emulator waits before
  overwriting a line the display has not read. Waits are bounded (10 ms
  display, 2 ms emulator) and give up for the rest of the frame after one
  timeout, so a stall shows a mixed frame rather than freezing. 1.5×
  (240×216), CGB colours from the palettes at line 0.
- **Sound.** After each frame the runner renders the APU's 549 stereo samples
  (32,768 Hz) into a 2048-frame ring; a voice in the game-audio mixer
  resamples to 44.1 kHz (linear) and holds the ring near 900 frames by
  reading up to 1% faster or slower. A frame's sound is left out when the
  ring already holds more than 900 + 274 frames: after a card stall the
  voice runs dry and refills while the runner catches up, and queuing the
  catch-up frames' sound overflowed the ring and played it late. In steady
  state a frame arrives with ~626 queued, so none is left out.
- **Saves.** `<rom>.sav` in `/GB`: cartridge RAM as other emulators write
  it, then for MBC3+timer carts the 48-byte RTC footer VBA-M and mGBA use
  (Unix time written as 0). Written once RAM has been unchanged for 60
  frames, one page per tick (the runner pauses for a single card write
  each time, so a large save does not freeze the game), and whole before
  listing ROMs and on leaving.
- **Controls.** D-pad, A, B, Start as labelled; Select is `back`; center
  saves and returns to the games list (entering again resumes).
- **Tools.** `cargo xtask gb-upload <files>` copies files to `/GB` through
  mass-storage mode. `cargo xtask gb-play-device "<rom>[#profile][#input]"
  [secs]` flashes the probe build, starts the ROM over USB (`StartGame` with
  an argument) and prints `gb-play` lines every 5 s; `#profile` adds PC
  samples from 10 s in, `#input` plays the host tests' scripted buttons.
  Everything the tool relies on (the `gb-play` lines and their counters, the
  sampler and its `SysTick` handler, the scripted buttons) is in
  `gameboy/diag.rs`, compiled only with the games crate's `gb-diagnostics`
  feature, which the firmware's probe build enables; shipping builds get
  the empty hooks in `diag_off.rs`. Host measurements of a ROM file
  (`render_share`, `working_set`, `miss_bursts`, `host_speed`,
  `pc_histogram`, all ignored) are in `gameboy/cart_diag_tests.rs`.

### Device results (2026-10-24, 275 MHz)

All 25 Mario, Pokémon and Zelda titles on the card, 40 s each from power-on
with scripted input (`cargo xtask gb-play-device "<rom>#input"`: Start,
then A, every two seconds, Right in alternate 10-second spells, as the
host tests), so each reaches gameplay. emu = emulated frames/s; drawn =
pictures/s; avg/max = µs per emulated frame (budget 16,742); drop = frames
skipped to keep time; beam = waits that gave up; sd = card reads per
minute; dry/ovf = sound ring under/overflows; skip = frames whose sound was
left out after a stall; saves = autosave card writes, and the longest the
runner waited for one (µs).

| ROM | emu | drawn | avg | max | drop | beam | sd/min | dry | ovf | skip | saves | save max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dr Mario | 59 | 60 | 3,908 | 8,800 | 0 | 0 | 14 | 0 | 0 | 0 | 0 | 0 |
| Mario Golf | 59 | 60 | 6,508 | 21,435 | 0 | 3 | 390 | 2 | 0 | 0 | 0 | 0 |
| Mario Tennis | 59 | 60 | 7,765 | 24,055 | 0 | 4 | 214 | 2 | 0 | 1 | 0 | 0 |
| Mario and Yoshi | 59 | 60 | 4,590 | 8,561 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| Mario's Picross | 59 | 60 | 6,980 | 14,497 | 0 | 3 | 128 | 0 | 0 | 0 | 0 | 0 |
| Pokémon Red | 59 | 60 | 7,133 | 13,882 | 0 | 2 | 152 | 0 | 0 | 0 | 12 | 1,233 |
| Pokémon Blue | 59 | 60 | 7,134 | 14,269 | 0 | 2 | 154 | 0 | 0 | 0 | 12 | 3,566 |
| Pokémon Yellow | 59 | 60 | 6,561 | 14,160 | 0 | 1 | 208 | 0 | 0 | 0 | 10 | 4,886 |
| Pokémon Gold | 59 | 60 | 6,974 | 13,584 | 0 | 0 | 51 | 0 | 0 | 0 | 13 | 6,635 |
| Pokémon Silver | 59 | 60 | 6,976 | 13,719 | 0 | 0 | 51 | 0 | 0 | 0 | 13 | 8,703 |
| Pokémon Crystal | 59 | 60 | 6,831 | 15,195 | 0 | 1 | 112 | 0 | 0 | 0 | 0 | 0 |
| Pokémon Pinball | 59 | 60 | 8,761 | 20,452 | 0 | 1 | 362 | 0 | 0 | 0 | 0 | 0 |
| Pokémon Trading Card Game | 59 | 60 | 5,187 | 23,532 | 0 | 5 | 216 | 1 | 0 | 0 | 14 | 7,525 |
| Pokémon Puzzle Challenge | 59 | 60 | 8,965 | 54,533 | 2 | 2 | 729 | 4 | 0 | 3 | 20 | 16,551 |
| Super Mario Land | 59 | 60 | 4,531 | 10,944 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| Super Mario Land 2 | 59 | 60 | 6,055 | 17,794 | 0 | 1 | 177 | 0 | 0 | 0 | 0 | 0 |
| Wario Land (SML3) | 59 | 60 | 6,882 | 14,996 | 0 | 0 | 318 | 0 | 0 | 0 | 0 | 0 |
| Super Mario Bros. Deluxe | 59 | 60 | 5,170 | 16,217 | 0 | 1 | 244 | 0 | 0 | 0 | 0 | 0 |
| Wario Land II | 59 | 60 | 5,681 | 29,147 | 1 | 1 | 30 | 2 | 0 | 1 | 3 | 4,447 |
| Wario Land 3 | 59 | 60 | 11,845 | 17,051 | 0 | 1 | 46 | 0 | 0 | 0 | 3 | 4,430 |
| Wario Blast | 59 | 60 | 9,729 | 20,488 | 0 | 2 | 148 | 0 | 0 | 0 | 0 | 0 |
| Zelda: Link's Awakening | 59 | 60 | 4,170 | 15,873 | 0 | 1 | 6 | 0 | 0 | 0 | 0 | 0 |
| Zelda: Link's Awakening DX | 59 | 60 | 5,913 | 26,745 | 0 | 1 | 290 | 2 | 0 | 0 | 0 | 0 |
| Zelda: Oracle of Ages | 59 | 60 | 5,670 | 35,693 | 0 | 2 | 254 | 5 | 0 | 3 | 0 | 0 |
| Zelda: Oracle of Seasons | 59 | 60 | 7,082 | 26,726 | 0 | 4 | 904 | 3 | 0 | 0 | 0 | 0 |

All 25 hold full speed; the heaviest, Wario Land 3, averages 71% of the
frame budget. Three frames were dropped in all 25 runs (Pokémon Puzzle
Challenge 2, Wario Land II 1) and no sound overflowed. Autosaves ran in 9
titles, one card write per tick, the runner never waiting more than
16.6 ms for one. The long frames are card reads when a scene first loads
its pages: at most 54.5 ms (Puzzle Challenge's opening scenes) and
35.7 ms (Oracle of Ages), 29.2 ms or less in the other 23. A read costs
~532 µs: ~246 µs of transfer at 17.2 MHz (275 MHz / 16; requests of 20
and 25 MHz, the only faster settings, leave the card unable to list
files), ~250 µs waiting for the card to have the block ready (the
driver's byte polls fill this wait; fewer polls would not make the block
come sooner), ~35 µs for the command. Removing the 50 µs poll backoff
while the card is lent took a read from 602 µs, by noticing the block
sooner. The runner catches up with back-to-back frames, which shows as a
brief hitch and costs at most one frame of sound. These pages are read
for the first time, so neither the replacement policy nor a larger cache
removes them, and they are scattered, so multi-block reads would not
either.

Where they fall: the runner logs every frame over 20 ms (`gb-play slow
frame`, with its card reads, whether the LCD was off and whether the
picture was one colour), and since the emulation is frame-exact with the
host and the input is the same function of the frame number, those frames
can be rendered on the host. In a 40 s input run of the seven titles with
the longest frames, every one fell at boot (the first ~20 frames), on a
blank or LCD-off screen (fades, transitions), on a menu before play
(Link's Awakening DX's name entry, Oracle of Seasons' file select, Mario
Tennis' practice menu: 22 ms there with no card reads), or as a round
loads (Puzzle Challenge's 54.8 ms, as the board appears at 0:00).

### Performance work (accuracy-preserving)

Every change keeps `gb_reference` output (registers, DIV, memory, frame and
sound hashes per frame) identical on all 4,563 test ROMs, and the hardware
suites at the same 1,686/3,728 per test.

- Quiet budget: between events (timer edge, LCD mode end, frame-sequencer
  clock, serial, RTC) instructions only add their cycles to a pending
  count, applied when something reads the counters. Serial transfers that
  wait on an external clock no longer force the slow path. Writes to
  scroll, window, palette and bank registers (FF42/43, FF47-4B, FF4F,
  FF68-6B, FF70) neither flush nor end the budget: raster effects write
  them every line (Pokémon Puzzle Challenge: 2,347 → 610 events a frame).
- Idle loops: a taken JR NZ/Z closing `CP (HL)`, `LDH A,(n); AND A/CP d8` or
  `LD A,(nn); AND A` on WRAM, HRAM, STAT or LY runs the remaining
  iterations up to the budget at once. STAT and LY can change at an event
  between the loop's read and its jump, so for them the skip first checks
  that reading again leaves A and F unchanged.
- Rendering: tiles decoded 32 bits at a time into padded line buffers,
  windows over the background skip the hidden background, the sprite loop
  hoists its per-line checks; rows are packed straight into the frame.
- ROM reads: the last page's slot is remembered (most fetches hit it).
- Hot paths in RAM (`.gb_ramfunc`), checked for veneers back into flash.

Pokémon Puzzle Challenge went from 45 fps (21.3 ms a frame) to full speed
(10.9 ms over 35 s, its later scenes included); Wario Land 3
15.3 → 13.1 ms; Super Mario Bros. Deluxe 10.6 → 8.5 ms.

## Phases

Each phase ends with something runnable and a pass/fail check.

### Phase 0 — headless device benchmark (decides the rest)

Run `supren-gb` on the device with no UI, on a small public ROM linked into
flash (for example cgb-acid2, a Blargg CPU test, and one public-domain
homebrew game). Report µs per emulated frame, per core, at 150 and 275 MHz,
for a DMG ROM and a CGB ROM in double speed. Also report RAM and stack use and
whether the build passes `cargo xtask no-panic` with the crate linked.

- Implemented: `supren_gb::bench` (generated busy-loop cartridges, DMG and CGB
  double speed, LCD on, no HALT) and the **GB Bench** entry in the games list
  (`supren-games/src/gb_bench.rs`; removed 2026-10-24 with
  `cargo xtask gb-bench-device`, once real ROMs ran from the card and
  `gb-play-device` measured them; the bench cartridges remain for the
  page-cache test). It builds `Gb` in place in the shared
  `ActiveGame` slot, so it adds no RAM beyond the hot code. Each case runs 600
  timed frames, then 300 frames with per-zone DWT cycle counts. The screen
  shows % of real time, avg/min/max µs per frame, frames over the 16,742 µs
  budget, the digest, and the zone split (`cpu`, `tmr` timer, `apu`, `dma`,
  `lcd` = peripheral/LCD stepping, `drw` = scanline render). Zones are
  exclusive and include profiler overhead, so read them as proportions.
  Confirm restarts, cancel quits.
- Host digests at frame 120 (`cargo test -p supren-games gb_bench --
  --nocapture`): `dmg-busy` `b8a57e14`, `cgb-busy-ds` `2dd60514` (the digest
  hashes the last frame as packed for the display, so it changed with the
  in-place row packing, 2026-10-24; before that `295eb614` / `a4686714`, and
  over `BenchRom`'s line hash `d1d569cf` / `f959e407`). A different device digest means the target
  executed differently, which matters more than speed. The per-zone profile
  went with `BenchRom`; the PC sampler remains.
- **Device results, 2026-10-23, 275 MHz, GB Bench entry in the games list**
  (one emulated frame per UI tick, busy-loop cartridges, LCD on):

  | Build | dmg-busy | cgb-busy-ds |
  | --- | --- | --- |
  | Emulator code in flash | 52% of real time (~32 ms/frame) | 28% (~59 ms/frame) |
  | Hot emulator code in RAM (`.data.ramfunc`, +18 KB RAM) | 60% (~28 ms/frame) | 32% (~52 ms/frame) |
  | Same, profiling build (zones: cpu 41, tmr ~12, apu 8, lcd 30, drw 9 / cpu 43, tmr 9, apu ~12, lcd 31, drw 5) | 69% | 36% |

  XIP misses were ~15% of the cost; the rest is emulation work. Full speed
  needs ~1.7× (DMG) and ~3.1× (CGB double speed) more.
- Gate: numbers recorded in this doc. Decision:
  - < 8 ms/frame at the default clock: proceed as designed.
  - 8–16 ms: proceed, plan Phase 1 work before shipping, default to 275 MHz.
  - > 16 ms: Phase 1 is required before anything user-facing.

### Phase 1 — performance (only as much as Phase 0 says)

Progress (2026-10-23; host µs/frame on the bench cartridges, dmg-busy /
cgb-busy-ds; every step keeps all 4,552 local test ROM traces identical):

| Step | dmg-busy | cgb-busy-ds |
| --- | --- | --- |
| Before S6 | 320 | 613 |
| S6 timer batching + idle OAM DMA skip | 216 | 391 |
| Quiet-cycle fast path (no timer/LCD/RTC event this instruction) | 177 | 307 |
| Frame-sequencer edge in the budget, idle wave skips the APU | 156 | 273 |
| Inline DMA idle check and `tick_cpu_bus` | 150 | 260 |
| Inline `step`/`step_cpu_x` into `run_frame`, outline the event path | 129 | 215 |
| ROM/WRAM/HRAM read and VRAM/WRAM/HRAM write fast paths | 113 | 182 |
| Background and window rendered per tile | 113 | 172 |
| All of the above, re-measured on an idle host | 110 | 168 |
| `run_frame` defers quiet cycles (`quiet_pending`), applied in one go | 101 | 151 |
| DMA idle proven by the quiet budget, per-tile decode table, inline ROM opcode fetch, STOP checks hoisted out of the instruction loop | 83 | 131 |

Device, 275 MHz, `gb-bench-v4.uf2` (deferral included): dmg-busy 150% (cpu 69,
lcd 6, drw 21), cgb-busy-ds 84% (cpu 77, lcd 3, drw 17).

**Cortex-M33 instruction counts.** Without a board, the bench cartridges run
as a bare-metal `thumbv8m.main-none-eabihf` image (firmware profile, RAM code
at its real addresses) in Unicorn's Cortex-M33 model, counting executed
instructions per basic block. Digests match the host. Against the device
timings above this is ~1.4 cycles per instruction, so instruction counts are a
usable proxy; real time is ≤ ~3.3M instructions per frame (4.6M cycles at
275 MHz). XIP flash effects are not modelled: the `CYCLES` table and the
benchmark ROM are read from flash on the device.

| Step | dmg-busy | cgb-busy-ds |
| --- | --- | --- |
| v4 (device 150% / 84%) | 2.24M | 3.90M |
| DMA idle check from the quiet budget | 2.09M | 3.61M |
| Tile rows decoded through a 2-bit table | 1.97M | 3.54M |
| ROM opcode fetch inlined in the dispatch loop | 1.83M | 3.25M |
| STOP/speed-switch checks once per instruction run (device: both > 100%, DMG ~200%) | 1.75M | 3.09M |
| `cpu_bus_timing` check dropped from fetches, operand bytes use the inline fetch, CGB priority written in the pixel loop | 1.72M | 2.98M |
| One `execute::<OP>` copy per opcode (operand fields fold; +7.5 KB RAM code) | 1.60M | 2.75M |
| Instruction cycles constant per opcode (no `CYCLES` load, which on the device came from flash) | 1.54M | 2.62M |

At ~1.4 cycles per instruction the last row is ~7.8 ms (DMG) and ~13.3 ms
(CGB double speed) per frame at 275 MHz, about 210% and 125% of real time.
Host: 70.5 / 108 µs per frame. GB Bench also logs each case's results and the
sampler's hottest addresses as `gb-bench ...` lines on the debug console.

Device measurement (2026-10-23, `cargo xtask gb-bench-device`): dmg-busy
220.9% (7.58 ms/frame), cgb-busy-ds 131.9% (12.69 ms). The command builds the
RTT release firmware, flashes it with probe-rs (settings flash untouched), opens
GB Bench with the USB `StartGame` request and prints only the `gb-bench` lines,
with each PC-sample bucket mapped to its innermost inlined function and line.
A run takes ~1:45 when only the emulator changed.

Middle rows were partly measured with test runs in the background, so treat
single steps as approximate; the first and last rows are clean.

`Gb` is now `repr(C)` with the small hot fields first. On x86 that changes
nothing; on Cortex-M33 it keeps them within one-instruction `ldr` offsets
(they were at ~49 KB, behind WRAM and VRAM). `read`/`write` stay out of line
on the device: inlining them everywhere cost 16 KB more RAM.

Device, 275 MHz, `gb-bench-v3.uf2` (everything above except deferral):
dmg-busy 125% of real time (cpu 57, tmr 0, apu 1, dma 0, lcd 24, drw 15),
cgb-busy-ds 68% (cpu 63, lcd 24, drw 11). Double speed runs twice the
instructions per frame, so CPU and per-instruction peripheral time double
while scanline rendering does not.

Inside `run_frame`, a quiet instruction only moves its cycles from the budget
to `Counters::quiet_pending`; `flush_quiet` applies them before anything can
observe the counters (full peripheral path, mapped reads and writes, timer
catch-up, HALT's event scan, STOP idling, the end of `run_frame`, saves).
Odd cycle counts take the eager path so halved double-speed clocks sum
exactly. The public `step`/`step_cpu_x` stay eager. A unit test compares
batched frames with single steps by full save state, and removing the
mapped-write flush makes 15 of the 42 core ROM traces differ, so the trace
gate sees this class of mistake.

The quiet-cycle budget (`Counters::quiet_cycles`) is derived state: any write
to FF00–FF7F, a timer catch-up, HALT, an RTC write, `set_rtc` or a state or
battery load sets it to zero, and the next instruction takes the full path,
which recomputes it.

Ordered by expected payoff:

1. **S6, batch peripheral catch-up.** The timing corrections cost 2.3× on the
   host because timers and the LCD advance per M-cycle. Advance to the next
   event deadline instead. The trace snapshot must stay identical.
2. **Hot code in RAM.** Put the CPU dispatch loop and bus read/write in RAM
   (`.data` section) so the emulator does not fight the rest of the firmware
   for the 16 KiB XIP cache. Earlier work showed XIP layout alone moves CPU
   load a lot; measure an unrelated page too.
3. **Run the emulator on its own task.** Keep emulation off the display task so
   rendering and emulation overlap across the two cores.
4. **Fallbacks:** render every other frame (emulation still runs every frame),
   or DMG-only at first.

Gate: target ≤ 12 ms/frame worst case on the chosen clock, measured on the
Phase 0 ROM set.

HALT hang, fixed 2026-10-23: HALT with nothing able to wake it (LCD off and
only VBlank enabled, or waiting for a joypad interrupt) looped inside
`advance_peripherals` forever, so `run_frame` never returned and the device
session would freeze (`gambatte/jpadirq_1.gbc`, wilbertpol `logic-analysis`
read/write timing, Space Marauder, Burai Senshi Color). The halt loop now also
returns at every frame end, and a step that finds the CPU still halted with
nothing pending keeps halting instead of clearing HALT (this replaces the old
"wake at VBlank when IE = 0" shortcut). 101 of the 4552 test traces change;
hardware-suite results are identical per test, the halt ROMs whose names give
the expected output now match it (`*_cgb_blank` is blank), and the
corrections, STOP, DMA, round-trip and SM83 gates still pass.

### Phase 2 — a GB session in the catalog (picture, no sound, built-in ROM)

- `GameId::GameBoy` in `define_games!`, implemented by `GbLive: GamePlugin`.
- **Memory (tight).** Only ~135 KB of RAM is free. `GbLive` holds
  `Gb<CartHost>` (50 KB), a frame and cart RAM. Ways to keep it small:
  store the frame as one byte per pixel (the PPU's palette index, 23,040 B)
  and convert to RGB444 while drawing strips, instead of a packed RGB444 frame
  (34,560 B); cap cart RAM at 32 KiB (8 KiB covers most games). That is
  roughly 50 + 23 + 32 ≈ 105 KB, so `ActiveGame` grows from 57 KiB to ~105 KB
  (+48 KB, leaving ~87 KB free). A dedicated static would cost the same RAM
  permanently. Recommendation: grow `ActiveGame`; measure free RAM after
  Phase 2 before raising the cart RAM cap.
- **In-place construction.** `Gb::new` returns 50 KB by value, and
  `SESSION_ENTRY_STACK_BYTES` defaults to twice the session size. Add an
  in-place initializer to `supren-gb` (zero the memory, write the host) and
  use it from `GamePlugin::init_session`; override the stack constant.
- **Video.** `Host::draw_line` stores each line's palette indices; `draw_raw`
  converts through the CGB palette RAM (BGR555 → RGB444) or a selectable
  4-color DMG palette. `draw_raw`
  scales to 240×216 (nearest neighbor, rows and columns repeat in a 2-1
  pattern), centered at y = 52, black letterbox. Offer 1× (160×144) as an
  option for pixel-exact viewing.
- **Pacing.** `tick(now_ms)` uses the existing `frame_clock::due_frames` at
  59.73 Hz, at most a few catch-up frames.
- **Input** (see [game-input.md](../game-input.md)): d-pad → d-pad, A → A,
  B → B, start → Start, Select → `back` (or `x`; decide). Open the system menu
  with the existing center+start combo, so no GB button is lost.
- ROM: the Phase 0 built-in ROM, so storage is not needed yet.
- Gate: on device, cgb-acid2 and dmg-acid2 look right on the panel, the session
  enters and exits cleanly, and `active_game_size_is_known_and_bounded` and the
  stack-budget report pass at the new limits.

### Phase 3 — sound

- **Sample rate.** Make the APU rate a parameter (host fixtures keep 32,768 Hz
  so their PCM hashes do not move); the device uses 44,100 Hz, which avoids a
  resampler.
- **Path.** Per emulated frame the session pushes ~739 stereo samples into a
  single-producer single-consumer ring; the audio task mixes that ring into the
  I2S ring like SD music. Follow the existing "never buffer stale input, skip to
  latest" lesson only for input; audio needs a small buffer (2–3 frames).
- **Clock drift.** Video is paced by the frame clock, audio by the I2S clock.
  Keep the ring near half full by dropping or repeating one sample when it
  drifts, rather than letting it underrun.
- Gate: Blargg sound singles still pass on host; on device, a music-heavy
  homebrew plays 10 minutes with no audible underruns (underrun counter = 0).

### Phase 4 — ROMs from the SD card

- **Browser.** Entering Game Boy lists `/gb/*.gb` and `/gb/*.gbc` (file-service
  List exists), showing the header title. USB mass storage is how users copy
  ROMs on.
- **Storage — decision needed.** Two options:
  1. **Flash cart slot (recommended).** A new `memory.x` region (1 MiB, or
     2 MiB if firmware shrinks) holds the selected ROM. Loading copies the file
     from SD into the slot once, with a progress bar; a header + hash record
     skips the copy when the same ROM is already there. `rom_read` is then an
     XIP slice read: fast, cached, no RAM. Cost: flash is ~2.0 MiB free, so a
     1 MiB slot is safe and 2 MiB (Pokémon Gold/Silver/Crystal, Wario Land 3) is
     tight. Flash writes while the other core executes from XIP need the same
     pause/resume handling `storage.rs` uses; verify it for long erase runs.
  2. **SD streaming with a RAM bank cache.** Bank 0 (16 KiB) resident plus
     LRU 16 KiB banks in the leftover RAM (~6–8 banks). No flash use, any ROM
     size, but a cache miss costs milliseconds of SD reads, and games like
     Pokémon switch banks constantly. Likely to stutter.
- **New SD operations.** Generic file open/read-chunk/close for import (the
  playback protocol is music-specific).
- Gate: import 512 KiB and 1 MiB ROMs; second entry skips the copy; a corrupt or
  truncated file is rejected with a message, never a panic.

### Phase 5 — battery saves, save states, RTC

- **Battery saves** to `/gb/saves/<title>.sav` using the S2 format
  (`save_battery`/`load_battery`). Write on pause, on exit, and every few
  seconds while cart RAM is dirty (the host's `cart_ram_write` sets a flag).
- **Safe replacement.** New SD write operation: write `name.tmp`, then rename
  over `name`; a failed write leaves the old save. Report failures in the UI.
- **Save states**, a few slots per game in `/gb/states/`, from the pause menu
  (`save_state`/`load_state`, ~70 KiB each). Drop queued audio after a load.
- **RTC (MBC3).** Supren has no wall clock, so store the RTC with the save and
  advance it by elapsed play time only, or by uptime between saves if a time
  source appears later. `tick_rtc` is still a no-op today.
- **Larger cart RAM.** 32 KiB covers Mario, Zelda and Pokémon; 64–128 KiB MBC5
  carts are rare. Reject them with a message at first.
- Gate: power-cycle during and after a save keeps either the old or new save,
  never a broken one; state round trip continues identically (the host
  round-trip test already covers the core).

### Phase 6 — robustness and the panic policy

- The `games` crate is under the panic policy; `GbLive` methods get
  `#[no_panic]` where possible and `#[panic_unproven(reason)]` where they call
  into `supren-gb`. Add `supren-gb` to `panic-policy.toml` as tracked debt.
- A panic on device resets the console, so arbitrary ROM bytes must never
  panic: fuzz `init` and the bus with random headers and bank writes (host),
  then remove the panic sites the fuzzer finds.
- Gate: `cargo xtask no-panic` passes; fuzzer runs clean for a fixed budget.

### Phase 7 — polish and device validation

- Options page: scale (1.5× / 1×), DMG palette, frame-skip, clock suggestion.
- Diagnostics: emulator µs/frame and audio ring level on the existing overlay.
- Device test list: acid2 tests, the public coverage ROMs that pass on host,
  and a few legally owned cart dumps (Mario, Zelda, Pokémon) for long sessions.
  Record speed per title here.

## Decisions

Decided 2026-10-23:

1. **ROM storage: stream from the SD card** (no flash slot). Host measurement
   (`rom_read` replayed through an LRU, 60 s with a scripted joypad, bank 0
   always resident) shows whole 16 KiB banks thrash: Link's Awakening DX still
   misses ~600 banks/s with 12 cached banks. 512-byte pages (one SD sector)
   work: with a 48 KiB page cache, steady misses are ~4/s (Pokémon Red 2/s,
   LA DX 4/s, Oracle of Seasons 10/s, SMB Deluxe 8/s) and the worst single
   frame is 25–30 sectors (area loads). 2 KiB pages need 64–80 KiB for the
   same effect. A miss must be served while the CPU is mid-instruction, so the
   SD read has to complete synchronously from the emulator's point of view.
2. **ROM upload: USB mass-storage mode** (exists). Copy new files to `/gb`;
   no in-place rewrites.
3. **Select button: `back`.**
4. Memory placement and first-build scope: still open; RAM is the limit
   (machine 50 KB + frame 23 KB + cart RAM up to 32 KB + 64 KiB ROM cache).

Commercial ROM sweep (host, 4412 No-Intro zips, 60 s each, scripted
Start/A/d-pad): 4293 run, 107 rejected at init (bad header checksums, MBC7,
camera, HuC, pirate mappers), 4 too short (boot ROMs). It found and fixed an
MBC3 RTC register index past the 5 registers (banks 0x0D–0x0F, a device
panic) and the LCD-off HALT hang below. Mario, Zelda and Pokémon titles reach
gameplay with correct pictures.

## Order and rough size

Phase 0 is small and should come first; its result can change Phases 1–2. The
large items are Phase 1 (if needed), Phase 3's audio path, and Phase 4's flash
copy. Phases 5–7 are independent of each other once Phase 4 is in.
