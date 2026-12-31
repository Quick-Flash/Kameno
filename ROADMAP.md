<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Open work

## Firmware

- [ ] Add BLE pairing for gamepads and phone setup over C6. Measure input lag with Wi-Fi active. C6 supports BLE only. Bluetooth Classic controllers need USB.
- [ ] Diagnose DSI command failures on two panels. See [board observations](docs/hardware/waveshare7b.md#dsi-command-failures).
- [ ] Sustain SNES 60 Hz through Kirby's SA-1 scenes. Measure consecutive late frames and inspect Mario RPG when `Painter::halve` runs. Extend recordings to bosses, RPG battles, later stages, Zelda rooms and two players. See [timings](docs/emulators/snes.md).
- [ ] Add PS1 multi-disc support (`.m3u` playlist or disc-swap menu: open lid, swap active `.cue`/`.img` in `kameno-ps1`, close lid, share one memory card across discs). See [PS1 notes](docs/emulators/ps1.md).

## Later

1. Dim the screen at night (the clock is there: `firmware/runtime/src/clock.rs`).
2. Keep the score keeper's game across a power cut.
3. A code shown on the frame before `POST /wifi` is accepted: today any
   device on the network can change the frame's Wi-Fi.
4. Battery: tell USB-only (no cell) and charging apart from a full cell,
   e.g. a reading that stays over 4.15 V and never drops; show a plug
   instead of "100%".
5. The frame checks GitHub for updates itself (HTTPS on the device).
6. esp-hal: on chip v3 `set_pad_hold` writes the v1 HP_SYS registers (lost
   in deep sleep); fix it in `vendor/esp-hal` (LP_SYS `pad_rtc_hold_ctrl`)
   and report upstream. `platform::battery` works around it.
7. Port the no-panic prover to RISC-V so it covers the whole firmware.
8. A Rust bootloader, in place of ESP-IDF's.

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

## Setup and recovery

- [ ] **Install the new app** and try Settings, "Frame Wi-Fi".
- [ ] **Update from a phone over USB:** connect an Android phone to the
  frame's USB port (OTG cable), open <https://quick-flash.github.io/Kameno/>
  in Chrome, tap Update frame. Done when the page says "Sent" and the frame
  restarts within about 30 s.
- [ ] **Copy the factory flash backups somewhere safe:** `p4-backup/*.bin`
  (not in git; hashes in `docs/hardware/recovery.md`).
