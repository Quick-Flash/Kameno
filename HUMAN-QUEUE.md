<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Human queue

Items from PLAN.md that need the user. Newest summary on top.

## Summary

(Run in progress.)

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
