<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# UI redesign

Mockups for moving the radio UI to themes, shared widgets and Terminus
fonts. Every render is exactly what the 240×320 RGB444 panel would show:
4-bit colour channels, hard-edged corners, real bitmap fonts.

## Canvases (private, on the owner's claude.ai account)

- UI screens: https://claude.ai/artifact/Q9hhq9a5ZvVXKvyobhnHmh
  (main, settings, games, sticks, CPU, music; three themes; startup screen)
- ELRS page: https://claude.ai/artifact/1jTcEJoCahc6VAPg4BSbfm
  (connected, armed, no receiver, no module, module settings, edit, bind)

## Renders

`renders/terminus/<screen>-<theme>.png`. Re-render from the repo root:

```sh
python3 -I docs/ui-redesign/sim/ui_sim.py
```

## Gallery

`gallery/` builds one HTML page (published at
https://claude.ai/artifact/7huHXp1Wk16y2cXNXaPBGV) from the firmware's own
screen dumps, so it cannot drift from the real UI, plus startup animation
ideas and logo studies (`gallery/startup.js`, drawn at panel resolution and
snapped to RGB444). See `gallery/build.py` for how to rebuild it.

## Fonts

`assets/fonts/terminus/` holds Terminus 4.49.1 (SIL OFL, `OFL.TXT`),
trimmed to ASCII 32–126. Mapping from today's fonts:

| Today | Terminus | Use |
|---|---|---|
| 6×10 | ter-u12n (6×12) | small labels |
| 9×15 | ter-u16n (8×16) | body rows |
| 9×15B | ter-u16b (8×16 bold) | headers |
| 10×20 | ter-u20b (10×20 bold) | big values |

## Themes

Colours are native RGB444 (one hex digit per channel). Roles:

| Role | tokyo | paper | oled |
|---|---|---|---|
| canvas | 000 | EDC | 000 |
| surface | 113 | FFE | 111 |
| raised | 224 | FFF | 222 |
| line | 335 | DCB | 333 |
| text | BBE | 322 | EEE |
| muted | 78A | 654 | 999 |
| accent | 69E | 36B | 0CA |
| onAccent | 001 | FFF | 000 |
| good | 8B5 | 362 | 4D6 |
| warn | D95 | 850 | FB2 |
| bad | E67 | B22 | F56 |
| corner radius | 5 | 4 | 0 |

Tokyo was dimmed one step after it looked too bright on the panel.

## Lists

- The focused item has an accent outline and is one step larger (rows
  grow 4 px and go bold; tiles keep their size and use the body font).
- Holding Center or B fills it with the accent; it opens on release.
- The header is the list's Back item.
- Bounded numbers in settings get a full-width bar under the name.
- Music marks the playing track with a play triangle and accent text.

## Plan

1. Save mockups and simulator here (done).
2. Terminus fonts: build-time BDF conversion, font struct carrying its
   own metrics instead of hardcoded `*_CHAR_W` constants.
3. `Theme` struct and global setting; colours only, layout unchanged.
4. Shared widgets (header, footer, card, list row, value row, meter,
   chip, modal), strip-renderer friendly, CPU cost measured.
5. Rewrite pages one at a time: CPU, settings, games, sticks, main.
6. New ELRS page (needs module data over CRSF).
7. Startup screen, logo and quetzalcoatlus art.

Check each step on the radio, including CPU on an unrelated page.
