<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# SNES: even pictures at 60 Hz, 2026-12-27

From `firmware/`, run `cargo run --release --target x86_64-unknown-linux-gnu -p kameno-snes --example snes_headless -- ROM FRAMES` for host playback.

Averages of 60 fps hid what was seen: in Star Fox, one picture in seven came
a refresh late and a later one early. Now each picture's frame number is
compared with the panel's count of refreshes. Two causes, both fixed:

- The panel ran at 60.38 Hz and the games at 60.00, so a picture stayed twice
  every 2.6 seconds, in all emulators. Four more blank lines make it 60.007 Hz
  (`firmware/hardware/esp32p4/src/display.rs`).
- Pictures were shown as soon as they were ready. Now they come a fixed number
  of refreshes after their frame (`firmware/emulators/snes/src/cadence.rs`). A late one
  makes the next ones wait as long. After 30 seconds without need, they come
  a refresh earlier again.

Late pictures in recorded play and demos, on the frame:

| Game | Before | After | Pictures after |
| --- | ---: | ---: | ---: |
| Star Fox | 1,478 | 4 | 10,200 |
| Yoshi's Island | 542 | 10 | 9,900 |
| Kirby Super Star | 153 | 33 | 11,400 |
| Doom | 64 | 6 | 9,300 |
| Super Mario RPG | | 11 | 13,500 |
| Street Fighter Alpha 2 | | 5 | 6,300 |
| Mega Man X2 | | 5 | 6,300 |
| Mega Man X | | 1 | 9,900 |
| Zelda | | 1 | 10,200 |
| Mario World, Mario Kart, Donkey Kong, Contra, Mega Man X3 | | 0 | 44,400 |

- `scan::rounds` for the SA-1 is in internal RAM now (`overlay.x`): 0.8% less
  time for Kirby's game, and 306 long frames instead of 317.

### Kirby's slow scenes, the same day

In its worst frames (5,279 to 5,294 of the demo) the game takes 5.9% fewer
instructions, with the same pictures and clocks. All 14 games on the frame:
72 of 132,300 pictures late, 21 of them in Kirby (12,000), and no gap in the
sound after a game's start (there were 8 in one scene).

- The loops of both processors read an instruction with one check instead of
  two, and calls within a bank stay in the loop: 4.0%. The overlays have 125
  and 66 KB for that, which the main stack gives (26.6 KB left, 18.7 used).
- `scan::rounds` wanted clocks for the longest round there can be, so the last
  rounds of each turn were single steps: 84 of 131 calls did nothing. Now it
  works a round out and keeps it if it ends in time: 2.0%.
- The painter's core takes over the sound when the ring is below three
  quarters, not half (`EmulatorAudio::is_behind`).

What is left are runs of 5 to 30 frames that take 17 to 19 ms. Tried and not
kept:

- Longer turns of the SA-1 (`TURN_AHEAD`, `MOST_BEHIND`): nothing.
- Finding a wait one round earlier: 1.1%, but the main processor's waits then
  end at other clocks, and Yoshi's Island takes another course.
- Kirby's loop for sprites ($00ACEF) done at once, as the sort is: 1.7% fewer
  instructions, but nothing on the frame. The SA-1's turns are too short: most
  end within a few rounds. The same holds for its other loops, so only
  translating its code would bring much more.
