<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Human queue

Items from PLAN.md that need the user. Newest summary on top.

## Summary

Stopped 2026-12-10: usage limit reached (not out of work).

**Done (committed locally, not pushed):** steps 0–8 on pure Rust/esp-hal.
- Storage: settings survive a reset.
- USB protocol: ping, settings, ls and start work.
- SD: 4-bit 40 MHz, 14 MB/s.
- Audio: ES8311.
- DMA/PPA: fill 6.4 ms, copy 7.2 ms, scale 3.9 ms.
- Boot crash fixed: core 1's stack overflowed; 64 KB now, 0/25 resets panic.
- Rust `pc-profile` sampler.
- NES 47.9 → 56.2 fps: line ring, SRM awaited instead of spun.
- GBC 59.98 fps.

**Open (next for me):**
- NES still short of 60 fps.
  - The profile's top entry, `atomic_and::<u8>` at 14–18 % per core, is
    probably the idle WFI loop. Disassemble the hot block to confirm.
  - Then look at the remaining ROM memcpy (`0x4fc1a440`).
- SD "no MBR" on some builds: deterministic per layout, no SD error
  logged, and a post-DMA cache invalidate did not fix it. Next: a block-0
  read stress test (sync/async, aligned/unaligned) to see whether a read
  returns before its data lands. Default build is fine (6/6 resets).
- Step 9 remainder: GBA, PICO-8, photos, benchmark mode, full-speed targets.

**Needs you:** the items below (screen/touch check, listen check,
supren-gui, backup copy, git host).

## Open items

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
  Settings won't be saved yet, sound is off, and SD/USB/Wi-Fi aren't
  hooked up yet: those are later steps, not faults.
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
- [ ] **Decide: pull the GBA translator forward?** GBA (Emerald) runs at
  ~30 fps on the interpreter, the same as the ESP-IDF build did without
  its translator. Full speed needs two things, both bigger than step 9
  planned: (1) the block translator (`gba-jit`) ported off ESP-IDF's
  MMU/heap calls to pure Rust (esp-hal leaves PSRAM executable, so it may
  need only a cache sync), and (2) the GBA renderer, which takes ~25 ms a
  frame on its own core. PLAN.md lists the translator under Later. Say
  "do it" and I'll plan both as step 10; otherwise GBA stays at ~30 fps.
