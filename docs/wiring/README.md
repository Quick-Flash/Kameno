<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Wiring figures

The PNG images in this directory are derivative works of board artwork from
the [Adafruit Fritzing parts library](https://github.com/adafruit/Fritzing-Library)
(commit `c7bbe2d58a78ebc7b3499351c0f77356cd701c96`) by Adafruit Industries,
used under [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/).
Supren modified them by adding wiring, pin and GPIO annotations. The modified
images are released under CC BY-SA 3.0. This license applies to the images
only; the rest of the repository stays under MPL-2.0.

| Image | Original parts |
| --- | --- |
| `feather-pinout.png` | Adafruit Feather RP2350 |
| `hstx-audio-rm2.png` | Adafruit FPC Breakout - Pi 5 DSI - RP2350 HSTX, Adafruit Audio BFF |
| `display-elrs-sticks.png` | Adafruit Feather RP2350, Adafruit 2.0 inch 240x320 IPS TFT |
| `i2c-bus.png` | Adafruit Feather RP2350, Adafruit MCP23017 STEMMA QT, Adafruit ADS7830 8-Channel 8-Bit ADC |
| `board-backs.png` | none (all drawn by Supren) |

The RM2 breakout and the board backs (MCP23017, RM2, Feather) are Supren's
own drawings, made from the manufacturers' published layouts and product
photos; no photo is copied. The ExpressLRS receiver and stick boxes are plain
outlines because those parts vary.

Regenerate after a wiring change (needs network once and `rsvg-convert`):

```sh
python3 tools/docs/wiring_diagrams.py
```

Pin assignments come from `supren/src/boards/feather_rp2350.rs`; keep the
script, these images and `docs/hardware-wiring.md` in step with it.
