# Kameno
Kameno is Esperanto for fireplace or hearth: the spot in a home where people
gather. Kameno is firmware for a touchscreen home screen on ESP32-P4 HMI
panels: a photo frame, music player, game console (NES, Game Boy, GBA, SNES,
PICO-8), recipe helper and board-game score keeper, with an Android
companion app.

[![Watch the tour of Kameno, 2 minutes](docs/tour.jpg)](https://youtu.be/0_JGtj_T5jg)

Kameno began as a fork of [Supren](https://codeberg.org/QuickFlash/Supren),
RC radio transmitter firmware for the RP2350, and keeps its SMP Embassy
executor, protocol, settings system and emulator cores.

## Getting started

Kameno runs on Waveshare ESP32-P4-WIFI6-Touch-LCD-7B (chip v3).
[Build and flash firmware](docs/building.md), [set up your frame](docs/setup.md)
or [install companion](companion/README.md). Each push to `main` builds
a signed [firmware update](docs/updates.md).

## Development

Run `cargo xtask` from repository root. Pick a number or type a task name.
Use `cargo xtask pre-commit` before committing. See [build instructions](docs/building.md)
for prerequisites and direct commands.

## Repository

| Directory | Contents |
| --- | --- |
| [firmware](firmware) | Main and rescue binaries, runtime, UI, hardware drivers and emulator cores |
| [companion](companion) | Android and desktop app |
| [shared](shared) | Protocol, settings model, discovery, video and update format |
| [xtask](xtask) | Numbered task menu and CI commands |
| [tools](tools) | Host utilities, signing, profiling and emulator reference checks |
| [web](web) | USB updater and app download page |
| [vendor](vendor) | Patched Rust dependencies |

[Documentation](docs/README.md) · [Architecture](docs/architecture.md) · [Open work](ROADMAP.md)

Earlier CrowPanel ESP-IDF firmware remains on branch `crowpanel-idf`.

## License
MPL-2.0 (see [LICENSE](LICENSE)); the emulator cores also carry their
original licences (files next to each crate).
