<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Human queue

What needs the user: hands, eyes or a decision. Updated 2026-12-22.

## Check on a frame

- [ ] **Emerald, start of a battle:** walk into a few wild battles. Is the
  swirl smooth now, also in a new area?
- [ ] **GBA:** play with the on-screen buttons. Is scrolling smooth, also
  while you press buttons, and the picture as sharp as before?
- [ ] **Clock:** Settings, "Clock on photos" and the time zone. Is the time
  right, and readable over your photos? It hides while the photo controls
  are up.
- [ ] **Weather:** Settings, "Weather on photos", Place: type your town or
  ZIP code, Save. The row names the place found; the weather shows in the
  lower right corner within seconds.
- [ ] **SD card:** start without one; the photo screen asks for it. Put it
  in: photos come up within a few seconds, music shortly after.
- [ ] **Touch, after the screens were reworked:** photos (swipe, tap for the
  controls, long press for Home), sliders, Music, Scores, Recipes, Games,
  and a game with on-screen controls (NES, GB, GBA, PICO-8).
- [ ] **Recipe browsing:** photo tiles, tap one for the quick look, swipe to
  the next, tap its picture for full screen, Cook this.
- [ ] **Recipes:** tick, run two timers (hear the beep), Back/Next,
  Half/Double; write one on the frame; change one in the app.
- [ ] **Playlists and albums:** switch from the photo controls and Home;
  shuffle; restart and check they come back.
- [ ] **Sound and picture in games:** no crackle; a GBA save survives
  leaving and reloading.
- [ ] **PICO-8:** play some of the 31 carts: smooth, and picture and sound
  as they should be (only timing was measured on the frame).
- [ ] **Battery:** with a cell, the level reads sensibly and drops.
- [ ] **Controller:** Settings, Controller: every button lights its cell;
  change one, restart, and check it stayed. Unplug while holding a direction:
  the game must let go. If you have them, try a Nintendo Pro Controller and an
  Xbox controller: neither has been tried on the frame.

## Do

- [ ] **Install the new app** and try Settings, "Frame Wi-Fi".
- [ ] **Update from a phone over USB:** connect an Android phone to the
  frame's USB port (OTG cable), open <https://quick-flash.github.io/Kameno/>
  in Chrome, tap Update frame. Done when the page says "Sent" and the frame
  restarts within about 30 s.
- [ ] **Copy the factory flash backups somewhere safe:** `p4-backup/*.bin`
  (not in git; hashes in `p4-backup/README.md`).
