<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GBA performance

[Reproduce benchmarks](../../tools/emulators/gba/README.md).

## Large cartridges load again (2027-01-01)

Since the firmware runs from PSRAM (5 MB), games of 16 and 32 MB did not start: about 19.5 MB is
free, 15 of it in one piece.

- 16 MB: paged with LZ4 when it does not fit in one piece. Emerald packs to 8 MB, loads in 5 s and
  runs at full speed.
- 32 MB: pages are packed with deflate. Red Rescue Team takes 12 MB, not the 16.5 of LZ4. Packing
  makes it load in 25 s. The PS1 list of blocks (224 KB) is on the heap now, only while
  a PS1 game runs.
- Code arena for Red Rescue Team: 1 MiB is left. The Tiny Woods replay still ran at full speed over
  16,200 frames: no frame undrawn, no sound gaps after the first 300. The longest frame, when new
  code is translated, was 75 ms.
- The packer's state starts on the stack: it runs on the deep stack (`offload::DEEP`), as on core
  0's it crashed.

## Red Rescue Team at full speed (2026-12-23)

The game counted 60 fps but showed about 36 pictures a second, then 53 with
the first two changes below. Now about 98 % of the different pictures of the
Tiny Woods battles are shown (`tools/emulators/gba/README.md`).

- It keeps windows and an alpha blend on over the whole screen, which took
  the slow line compositor: 24.6 ms a picture. `cover_scanline` draws front
  to back and keeps a second layer only where the blend needs it.
- Code arena: 2 MiB, not 1, and 256 KiB is evicted at a time, not all of it.
- The 2x enlargement moved from the display task (17-18 ms a picture with
  the PPA's part, 3 of them spinning on the DMA) to the renderer, which
  hands rows to the DMA as it draws (`dma::Doubler`): 8-10 ms.
- Two render tasks: a frame can start on the other core while the one before
  is still drawn (`Pictures::publish_in_order`).
- `pc-profile` halted at boot: its 16 KB of sample buffers left core 0 a
  14 KB stack, and 22 are used. They are 4 KB now. Check `.stack` with
  `llvm-size -A` before trusting such a build: below 24 KB it can freeze.

## Other GBA games at full speed (2026-12-23)

Board, scripted input, before and after (ms of emulation a frame; 16.74 is
full speed):

| Game | Before | After | Cause |
| --- | ---: | ---: | --- |
| Golden Sun | 37-70 | 9-13 | writes next to its code in work RAM dropped all translations |
| Final Fantasy VI Advance | 20.5 | 15.5-17 | DMA to display registers on every line, 225 BIOS copies a frame, slow lines |
| Advance Wars | 17.4 | 15.5 | wait loop that calls a function; button register polled 1,500 times a frame |

- Final Fantasy VI still runs at 57-59 fps in its heaviest scene.
- WarioWare: single frames of 23-42 ms when a microgame loads.
- Sonic Advance and Wario Land 4 were fine already. (So were the Zeldas, it
  said here; they weren't: see 2026-12-24.)
- 16 MB games did not load after a few others: each network connection put an
  80 KB buffer in the middle of the hole they need. `firmware/hardware/esp32p4/src/net.rs`
  keeps its sockets and queues from the start now.
- `call_firmware`, `dma_registers` and `dma_bulk` keep every cycle, picture
  and sound sample as before in eight games of 1,200-3,900 frames.

## Slow GBA games, and the restart in Famicom Mini (2026-12-24)

- The frame restarted about 35 s into both Famicom Mini games: a game slower
  than real time never waits for its sound, so its task never gave the core
  back and the watchdog fired. `play_frame` yields then, and the executor's
  `poll` returns after each round, so a core with work all the time still
  shows it is alive.
- Timers whose overflow nobody sees no longer stop the translated code: a
  sound timer without a DMA behind it, and a timer another one counts.
- Mario Golf patches its own code in work RAM all the time. Earlier
  translations are kept and put back when the code is the same again
  (`Version` in `jit/runtime.rs`; 14.8 MB translated became 0.8 MB). Links to
  blocks in work RAM have their own list, so a patch no longer looks through
  all links.
- Code in work RAM reads work RAM inline. The Classic NES and Famicom Mini
  games use mirrored addresses there on purpose (0x02f0_xxxx, 0x0318_xxxx), so
  a fast path has to mask addresses, not compare them.
- Halfwords in video memory are read and written at once, not as two bytes.
- Board, controls shown, budget 16.7 ms a frame: Mario Golf up to 24.7 ms, now
  up to 13.2; Famicom Mini 11 19.0, now 14.0; Famicom Mini 21 18.8, now 14.7.

## Title screens of Pokemon Ruby and Sapphire (2026-12-24)

- Drawing the title took 38.7 ms a picture, so 37 % were skipped; now 22.0 ms
  and 1 %. Video modes 1 and 2 (backgrounds that turn and scale) still drew
  every layer in full, then mixed them. They go through the front-to-back paths
  of mode 0 now (`affine_bg_behind` in `render/text.rs`), and such a background
  that is neither turned nor scaled is read a tile at a time.
- `affine_bg_behind` stays out of line: inlined, it made mode 0 10 % slower.
- Bench builds count their button script from each game's start. Before, only
  the first game after a reset was played, the others stayed at their titles.

## Super Mario Advance 4 and Mario Kart (2026-12-24)

- Super Mario Advance 4 stood still for a second before its menu: it follows
  an empty pointer and has the BIOS copy 18,000 words a frame from nowhere to
  nowhere, each through the whole bus. `copy_firmware` counts their time now.
  Its flash routines also set up an unused timer around every byte: a timer
  that is off and stays off costs nothing. 18.6 ms a frame, now 7.4, and 1.4 s
  of silence is gone.
- Mario Kart draws a turning background, turned objects and see-through layers
  at once. All of these are faster, for every game:
  - The pixels of a background or object that are on its map come from one
    division a line (`within` in `render/text.rs`), not a test at each.
  - Objects that are not turned are drawn a tile at a time.
  - Which pixels show an object, or are in the object window, are bits
    (`obj_shown`, `obj_window`): the line of objects is never cleared, and
    composing visits only pixels with an object.
- Both cores share emulating, drawing and the display, so a picture is skipped
  when these three need over 33 ms together, not when drawing alone does.
- One way to draw slowly is left, `layer_scanline`: for horizontal mosaic, and
  for the tests, which compare the fast paths with it.
- The full-screen pictures of modes 3 to 5 go through the fast path too: the
  intro of Advance Wars skipped 45 of 300 pictures, now 15.
- Final Fantasy VI writes line registers by DMA from work RAM on every line,
  3000 units a frame. `dma_registers` counts their time once: up to 17.2 ms a
  frame, now 15.9.
- Tried on the board, without gain: the text background loop in internal RAM
  (0 %), and the backgrounds' 64 KB of video memory in internal RAM (2.4 %).
- The same source can draw 6 % slower on the board after an unrelated change,
  with equal instruction counts: only where the code lands differs.

### Whole lines on the vector unit (2026-12-25)

Count pictures by "new pictures presented", not by 300 less "not drawn": one
drawn too late never reaches the panel. By that, in play with the controls
shown, before and after: Final Fantasy VI 46 and 58 a second, Mario Kart 46
and 59.7.

- `kameno-pie` has the pixel loops on the P4's vector instructions (PIE), each
  with a plain twin for the PC and the tests; `bench` builds compare them on
  both cores at boot. The compiler knows neither the instructions nor the
  registers: they are numbers in `asm!`, each block loads all it uses, and no
  interrupt handler may use them. The numbers are those of chip v3; Espressif's
  `xespv2p2-valid.s` (in its LLVM) is right, its `.td` also lists older ones.
- `compose_scanline` lays a line's layers back to front, eight pixels at a
  time, with windows as masks. It replaces both former fast paths.
- The display's blends start from the interrupt that ends the scale, and its
  task goes before others (`make_urgent`): 9.7 ms a picture, was 11.3.
- `memcpy`, `memmove` and `memset` were the ROM's byte loops. `mem.x` points
  them at `firmware/hardware/esp32p4/src/mem.rs`.
- `dma::Paced`: the picture scaler's DMA made cache misses take three times as
  long (650 cycles, 210 without). It now leaves gaps while a GBA game shows:
  emulation 17.0 ms, now 16.2, no gaps in the sound, and a picture takes 14 ms
  to display instead of 10. At a lower rate it would not fit a frame.
- Emulation runs at 3 to 4 cycles an instruction, all of it waiting for
  memory, half for translated code. Drawing runs at 2, from the pipeline.
- The cores have the bit manipulation (Zba, Zbb, Zbs) and small code (Zcb)
  instructions, but the target does not say so. With them on
  (`.cargo/config.toml`), scheduled for an in-order core, and as one codegen
  unit: drawing 8 % faster, 50 KB less code, and 10 KB more stack for core 0.
- `compose_scanline` keeps the layer under each pixel only from the first
  effect to the last, and never for see-through objects alone: one object
  shows at a pixel, so what it covers is a plain background. A fade of all
  layers is done once, on the finished line.
- Objects mark their pixels by priority as they are drawn; sorting them for
  each line took a third of its time.
- When both renderers are busy the emulator waits for one, up to 15 ms into
  its frame, before it gives up on a picture.
- The display shows the oldest picture it has not shown, not the newest: of
  two done at nearly the same time the first was lost. One done after a later
  one is now counted as superseded too.
- Mario Kart's missed pictures were in its "Choose a game" menu (23 ms to
  draw), not in the races: turned objects took about 45 instructions a pixel,
  most of them moving values between registers and the stack. Their loop is
  now a function of its own (`AffineRow::draw`). With a shorter tile fetch,
  Mario Kart draws 5 % faster. All 32 games, 38 s each: 8 pictures of 64,200
  frames not drawn and 28 late (before: 13 and 138).
- Four functions a GBA game runs for each line, sound sample and block
  change still ran from PSRAM: `rwtext_hook.x` puts them in internal RAM
  (5 KB). Emulation takes 2 to 4 % less time in most of the 32 games, more
  in none. Core 0's stack: 18.8 of 32.7 KB used.
- Updates over Wi-Fi, tried on the frame: a damaged file is refused, a signed
  one is sent in 5 s and running 45 s after the start.
- The emulators' futures were inlined into one task: 20 KB of stack for each
  poll. `poll_apart` gives each a frame of its own: at most 18.3 KB of core 0's
  stack is used, was 22.3.
- Without gain: a higher bus priority for the caches (AXI QoS); vectors for
  the coordinates of turned backgrounds, which wait for memory; not drawing
  what is behind a background that covers the line, which is rare. The
  caches' autoload, which would fetch the next line ahead, faults within
  seconds.
- A PICO-8 cart that makes many tables (Brutal Pico Race, two players) ran
  out of memory after about 100 s: each collected table kept its storage for
  the next one in its slot. A slot now keeps at most 16 values. Peak in the
  same race: 22 MB before, 4.9 MB now.
- The clock and the weather over videos too: 4.7 ms for each picture. Making
  a new minute's clock took up to 127 ms at once, which held up three
  pictures; it now takes 46 ms, in parts of 2 ms while a video waits for its
  next picture. No picture late in 40 s with a new clock every 5 s.
