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
- [ ] **Step 4: look at the screen and touch it** (one check, about a minute).
  Press RESET (or replug) and watch from boot:
  1. Eight vertical color bars, left to right: white, yellow, cyan, green,
     magenta, red, blue, black, with a thin white frame around the edge.
     The bars scroll for about 2 s. Check the colors are in that order
     (if red and blue swap, the RGB order is wrong) and the frame touches
     all four edges.
  2. The backlight dims to about 10 % and back up to full (about 2 s).
     Full brightness should be really bright, and 10 % clearly dim.
  3. The screen goes dark grey. Draw with a finger: white squares
     should appear right under it, including near all four corners (if
     they show up mirrored, touch x/y mirroring is wrong).
  Tell me what you saw, especially anything off.
