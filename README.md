# Kameno
Kameno is Esperanto for fireplace or hearth: the spot in a home where people
gather. Kameno is firmware for a touchscreen home screen on ESP32-P4 HMI
panels: a photo frame, music player, game console (NES, Game Boy, GBA,
PICO-8), recipe helper and board-game score keeper, with an Android
companion app.

[![Watch the tour of Kameno, 2 minutes](docs/tour.jpg)](https://youtu.be/0_JGtj_T5jg)

Kameno began as a fork of [Supren](https://codeberg.org/QuickFlash/Supren),
RC radio transmitter firmware for the RP2350, and keeps its SMP Embassy
executor, protocol, settings system and emulator cores.

**Current plan: [PLAN.md](PLAN.md)**

## Status
- `p4/`: the ESP32-P4 build, pure Rust on esp-hal and Embassy, for the
  Waveshare ESP32-P4-WIFI6-Touch-LCD-7B (chip v3). Build and flash:
  [p4/README.md](p4/README.md).
- `p4/companion/`: the Android app: find the frame, send photos, games,
  music and recipes, change settings, set its Wi-Fi, update it.
- Branch `crowpanel-idf`: the frozen ESP-IDF build for the Elecrow CrowPanel
  Advanced 7" (chip v1.3).

Releases: each commit on `main` builds a signed update (GitHub releases),
which the companion app installs over Wi-Fi.

## License
MPL-2.0 (see [LICENSE](LICENSE)); the emulator cores also carry their
original licences (files next to each crate).
