<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Human queue

Items from PLAN.md that need the user. Newest summary on top.

## Summary

Paused 2026-12-10: board handed to you for the checks below.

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

**GBA:** the translator now works on pure esp-hal and is on by default:
Emerald emulates at ~60 fps (CrowPanel level). The renderer still drops
about half the frames (as it did on the CrowPanel); that is the next
optimization. Short audio pops remain at scene changes.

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

- [ ] **Copy Emerald to the PC for renderer work.** Put
  `Pokemon - Emerald Version _USA_ Europe_.gba` (from the SD card's /ROMS)
  somewhere on this PC and tell me the path. The GBA renderer (which drops
  about half the frames) can then be profiled and sped up on the PC with
  the existing `render-profile` harness. Not committed to git.
- [ ] **Celeste stage 4: slowdown and audio crackle.** I can't reach stage
  4 myself. When you can, start Celeste, tell me, and play stage 4 for a
  minute while I record the log.
- [ ] **Decide: hardware JPEG decoding now?** Photos take ~1.5 s each to
  decode in software. The P4's hardware decoder needs a new pure-Rust
  driver (esp-hal has none); PLAN.md lists it under Later. Say "do it" to
  pull it forward.

- [ ] **Step 0: pick a git host** and add it as a remote. Skipped for now
  by choice; commits stay local.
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
