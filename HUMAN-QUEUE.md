<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Human queue

Items from PLAN.md that need the user. Newest summary on top.

## Summary

Updated 2026-12-11 (final). **Step 9 stopped per PLAN's rule: the GBA
target has failed on the lead after every cheap fix. Your call:**
- (a) Accept GBA at 59.4-59.6 fps, ~98.7 % in budget, 3-8 underruns per
  BENCH (all during scene loads), tick step 9 and move on; or
- (b) a 120 ms audio buffer (3 underruns, +40 ms audio lag); or
- (c) a longer project: the translator emits ~47 bytes of RISC-V per
  guest instruction and spends ~12k instructions translating a block
  (measured: 0.37 instructions/cycle, so it is CPU work, not stalls).
  Smaller code would speed both translating and running, but that's
  days of work with no sure payoff. Analysed (host dump, 8462 blocks,
  384 bytes each): ~30 % is cold exit stubs (5 per block, ~22 bytes);
  compacting them saves ~18 % of code, est. 10-15 % translation time.
  For scale, 4x more translation time took underruns only 7 -> 3-4, so
  this alone won't reach 0. Tried: shared exit tails (stubs 22 -> 8
  bytes) shrank code 7.4 %, frame log exact on the host, but on the
  board translation time was unchanged, underruns the same (7), and one
  of two runs crashed in translated code. Reverted.
  Also tried: translate a block only on its 3rd/8th/32nd entry (frame
  log exact; 12-40 % fewer blocks). Worst frame 88 -> 73 ms, but
  underruns unchanged (8-9). Reverted.
  Profiled the counted gaps (frames 600-1250): a slow frame is ~40 ms
  translating (the cap), 6-11 ms installing worker blocks, ~2 ms linking,
  ~2 ms interpreting, ~25 ms running new (cold) code; the other core is
  mostly drawing. Skipping drawing while behind, to give the worker that
  core: no change (8-9). Reverted. Found and fixed on the way: a CPU JPEG
  fallback that could only fail and ran the main stack to its limit.
  Translation phases on the board (per 300 frames): decode 31 ms,
  liveness 19, emit 151, finish 311 (compress loop 181), install 77:
  the same shares as on the PC. Skipping compression altogether was
  tried earlier with no underrun gain, so a faster translator won't fix
  the gaps. No internal RAM left (<1 KB) to move its buffers.
- Nothing else in PLAN.md is unblocked: step 9 is the last checklist
  task, and the "Later" list has no tasks yet (no tag, no done-when).
  If you want me to go on meanwhile, name one and I'll write it up as a
  task and start. Scoped 7 (no-panic prover on RISC-V): the P4 firmware
  uses only 10 `#[no_panic]` functions (supren-math, supren-protocol),
  already proven on ARM, and no Kameno P4 path is in panic-policy.toml.
  The port only pays off once you opt P4 code into the policy: your call.
- "Later" list, item by item: 1 (PPA blend, GBA JIT) and 2 (hardware
  JPEG) done; 3 (Wi-Fi/BLE) needs ESP-Hosted C, so your OK; 4 (rescue
  app, OTA) and 6 (replace C) build on 3; 5 (delete ESP-IDF code) waits
  until platform-p4 covers Wi-Fi (3); 7 (RISC-V no-panic prover) covers
  nothing new until you opt P4 code into the policy; 8 (new apps) needs
  your design. None is unblocked.
- Steps 3-8 still work: protocol_ping.py passes over USB (step 6; the
  first request after boot still gets no reply, as known), and today's
  BENCH runs exercise the SMP executor,
  display/touch, SD, saves and audio on every emulator (NES, GBC,
  PICO-8 at 100 % in budget, 0 underruns).
- Verified on the board: background GBA saves (forced test, 19 writes of
  ~1 s each, 0 failures, frames on budget as without saving) and sharp
  scaling (no measurable cost). Save round trip verified too: a test
  build wrote marked copies in the background to a test file and the
  next boot loaded exactly the last one written (same mark and
  checksum). Your real save was not touched; the test left
  `Pokemon - Emerald Version _USA_ Europe_.gba.tst` (128 KiB) beside the
  real save on the card; safe to delete.
  Left for you: whether the picture looks sharp enough.

Earlier 2026-12-11 (newest). **Step 9 (GBA): normal firmware flashed, please try it.**
- GBA saves now write in the background (were a ~1 s stall each, often
  several in a row). Please check a save survives leaving and reloading.
- GBA picture sharper: 2x exact pixels, then the PPA scales the rest.
  Tell me if it is still too soft (3x is sharper, costs ~4 ms PPA a frame).
- The BENCH was not repeatable: wall-clock button presses mixed into the
  GBA input script sent each run down its own path. Fixed; on the now
  fixed path GBA is 59.4 fps, 98.7 % in budget, 7-8 underruns: the
  done-when (59.7, 0 underruns) is further off than it looked.
- Still need the board untouched ~4 min per BENCH run.
- **Your choice:** every remaining GBA underrun is a scene-load frame of
  80-110 ms; steady play has none. The audio buffer holds 80 ms. Making
  it 120 ms (fits in RAM) should cover them, but sound would lag the
  picture ~40 ms more. Measured: 120 ms gives 3 underruns (not 0),
  59.55 fps. Say yes/no; it helps but does not finish the job alone.
  More translation in slow frames (32x) did not help (6-9 underruns).
- Clean BENCH of current code (sharp 2x on): GBA 59.42 fps, 98.6-98.9 %
  in budget, 7-8 underruns; sharp scaling costs nothing measurable.

Earlier 2026-12-11 (latest). **Step 9 (GBA): waiting on your ears and the board.**
- "Sounds very bad" after the looped ring: found and fixed. The DMA's
  position register points one chunk ahead of what is playing, so new
  audio overwrote sound being played. Normal firmware with the fix is
  flashed: **please listen again (any emulator, GBA scene changes).**
- GBA underruns: 1-2 per BENCH run (were 2-5); the ring now holds 80 ms
  at 32 kHz (audio latency up ~20 ms), the JIT worker tops audio up
  during scene loads, and slow frames translate more.
- I need the board free (no touching) for ~6 min per BENCH run to
  re-measure with the fix; your touches during the last run spoiled it.

Earlier 2026-12-11 (later). **Working on step 9 (GBA), nothing blocked.**
- GBA pops, second fix: the audio DMA now loops over its ring and never
  stops, so the stream no longer restarts (each restart stopped the I2S
  clocks: the pop you still heard). BENCH GBA: 0-2 catch-ups (were 7-10
  restarts), 2-5 underruns, all quiet fades. **Please listen to GBA scene
  changes again** (normal firmware is flashed).
- Remaining GBA gap to "done": underruns 2-5 instead of 0, from ~85 ms
  scene-load frames (translation). Next: shorten those frames.

Earlier 2026-12-11. Since your answer (option 2) and your three reports
(all local commits):
- Loud pop on underrun: first fix. A nearly empty audio ring gets a 2 ms
  fade to silence instead of running dry.
- Game Boy blur: fixed (exact 4x, square pixels, written by DMA). NES and
  GBA use uneven scales (2.625x, 3.75x); for them I'd suggest "sharp
  bilinear" (whole-number zoom first, then a small smooth step). Say if
  you want it.
- GBA speed: put-off ROM code is translated on the idle core; translator
  and interpreter hot paths run from internal RAM; the JIT emits
  compressed (RVC) and Zb* instructions. BENCH: 59.68 fps, 99.2 % in
  budget, 4-9 underruns (now quiet dips), worst frame 46-85 ms.
- Of the four speed ideas you OK'd: 1 (interpreter in RAM), 3 (RVC/Zb)
  done. 2 (an internal-RAM tier for hot translated code): no RAM left
  for it (the 256 KiB L2 cache is already that tier). 4 (relaxed timing)
  not started: it gives up the exact frame-log checks that make each
  change safe; I'd hold it until a game needs it.

Earlier (2026-12-10 night): GBA 59.7 fps, 99.0 %, 15 underruns; logger
buffered (GBA steady play: 0 gaps); asked options 1/2/3 (you chose 2).

Earlier (2026-12-10 evening):
- Hardware JPEG decoding works (own pure-Rust driver): photos ready in
  ~130 ms instead of ~1.5 s, colours match the software decoder. Two of
  your photos (IMG_1270, IMG_1405) are still skipped as too large
  (decoded size over ~12.6 MP).
- Emerald copied off the card over USB (new `download` command), no card
  handling needed.
- GBA: about 88-96 % of frames drawn now (was ~50 %). The display task
  was spinning on the PPA on the renderer's core; plus two renderers,
  faster text backgrounds and pixel loops.
- Celeste stage 4: fixed (picture scale the PPA refused; 30 fps now).

**Done (committed locally, not pushed):** steps 0–9 on pure Rust/esp-hal
(no FreeRTOS, no ESP-IDF in the firmware, no new C).
- Storage/settings, USB protocol, SD (14 MB/s), ES8311 audio.
- DMA/PPA blits.
- Benchmark mode, verified on the board.
- Emulators at full speed with sound, 60 s of scripted gameplay each:
  NES 60.00 fps, GBC 59.98, PICO-8 30.00; all frames in budget; 0
  underruns.
- Fixed on the way:
  - core-1 stack overflow;
  - esp-hal SD cache bug ("no MBR");
  - esp-hal I2S stream stall;
  - flash in DIO 40 MHz → QIO 80 MHz;
  - NES CPU-scaling fallback;
  - saves stalling games;
  - slideshow delaying game start.

**GBA:** the translator works on pure esp-hal and is on by default:
Emerald emulates at ~60 fps (CrowPanel level) and ~85-90 % of frames are
drawn. Short audio pops remain at scene changes.

**Found in your testing, fixed (2026-12-10):** no chime and a dim screen
(an old benchmark build had saved volume 0 / backlight 5; reset to 25 / 80
over USB); no photos (a hidden game preloaded at boot held the slideshow's
memory; games now load only when started); taps all landing top-left
(touch read one byte late). Log confirms chime, photos, and taps landing
across the screen; NES ~59-60 fps while played.

**Blocked on you:** the checks below.

**Notes:** always flash with `--flash-mode qio --flash-freq 80mhz` (the
cargo runner does). Profile with `--features pc-profile` (add `bench` for
gameplay); per-task CPU with `p4/tools/protocol_ping.py <port> tasks`.

## Open items

- [ ] **Step 11: update the frame from your phone** (a few minutes).
  Connect an Android phone to the frame's **USB** port (USB-C OTG cable),
  open <https://quick-flash.github.io/Kameno/> in Chrome, tap **Update
  frame** and pick the Espressif device. Done when the page says "Sent"
  and the frame restarts within about 30 s with the photo frame back. If
  it fails, tell me the page's last line.
- [ ] **Copy the factory flash backup somewhere safe.**
  `p4-backup/waveshare7b-factory.bin` (32 MB, not in git). See
  `p4-backup/README.md` for its hash and how to restore it.
- [ ] **Step 4: look at the screen and touch it** (a few minutes).
  The board runs the real Kameno app now (on bare esp-hal). Press RESET
  (or replug) and check:
  1. The Kameno home screen appears and looks right: colours natural (if
     reds look blue, the RGB order is wrong), nothing shifted or cut off at
     the edges, no flicker or tearing.
  2. Tap around: buttons react where your finger is, including near all
     four corners (if taps land mirrored, touch x/y mirroring is wrong).
  3. Open settings and move the backlight setting: the screen should go
     clearly dim at the low end and very bright at the top.
  Optional, a quicker visual test pattern: in `p4/rust`, run
  `cargo build -p kameno-p4 --release -Zbuild-std=core,alloc --features bringup`
  and flash it. It shows colour bars (white, yellow, cyan, green, magenta,
  red, blue, black from left to right), sweeps the backlight, then paints
  squares where you touch.
  Tell me what you saw, especially anything off.
- [ ] **Step 6: `supren-gui` loads settings over USB.** Plug the "USB"
  Type-C (USB-Serial-JTAG, VID 303A PID 1001) into the PC, start
  `supren-gui`, and check that the settings page loads and a change sticks
  (`protocol_ping.py` already does this from a script).
- [ ] **Step 8: listen.** Power-cycle the board: a short chime should play
  at boot. Then start a game (Games → Pokemon Crystal) and check that the
  sound is clean, without crackles.
- [ ] **NES picture check.** Start Super Mario Bros. 3 (Games → NES) and
  play for a minute: the picture should be clean, without torn or garbled
  lines. It now runs at 60 fps; the scanline hand-off was rewritten for it.
- [ ] **Photos check.** Let the slideshow run through a few photos from
  /PHOTOS: colours right, not stretched, transitions clean.
- [ ] **GBA full speed (no action needed unless you object).** I'm porting
  the block translator off ESP-IDF now (PSRAM runs code under esp-hal; a
  two-instruction test passes, Emerald still crashes in it). Say so if
  you'd rather I left GBA at ~30 fps.
