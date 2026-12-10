# Kameno
Kameno is Esperanto for fireplace or hearth: the spot in a home where people
gather. Kameno is firmware for a touchscreen home screen (a photo frame, game
console, recipe helper and more) on ESP32-P4 HMI panels.

Kameno is a fork of [Supren](https://codeberg.org/QuickFlash/Supren), RC radio
transmitter firmware for the RP2350. It keeps Supren's SMP Embassy scheduler,
protocol, settings system, render, game and emulator crates, and build
discipline.

**Current plan: [PLAN.md](PLAN.md)**

## Status
- `p4/`: the ESP32-P4 build. Today ESP-IDF (C) owns boot and drivers, with
  the Rust app on top (see `p4/README.md` and `docs/esp32p4-port-plan.md`).
- Next: a mostly pure-Rust build (esp-hal + Embassy) for chip revision v3 boards,
  starting with the Waveshare ESP32-P4-WIFI6-Touch-LCD-7B. Small ESP C
  libraries are acceptable where they save a large Rust port (for example
  Wi-Fi/BLE via the ESP32-C6).
- Branch `crowpanel-idf`: the frozen ESP-IDF build for the Elecrow CrowPanel
  Advanced 7" (chip revision v1.3).
- The RP2350 radio code below is inherited from Supren and will be pruned.

# Inherited from Supren (RP2350 radio)


## Requirements
- Rust nightly (required for `build-std` and immediate-abort panic profiles)
  - `thumbv8m.main-none-eabihf` target installed
- elf2uf2-rs
  - Install elf2uf2-rs the repo lives at https://github.com/JoNil/elf2uf2-rs
  - This is still a WIP tool and we are using a specific commit, TODO when it has a new release move to the release version
  - `cargo install elf2uf2-rs --git https://github.com/JoNil/elf2uf2-rs --rev f14bf2d981772cd9fbe5bac33b685719caac1add --force`
- probe-rs 0.31.0
  - Version 0.32.x loses SWD partway through flashing current 2+ MiB RP235x
    image. Keep this pin until regression is fixed upstream.
  - `cargo install probe-rs-tools --version 0.31.0 --locked`
- `llvm-tools` rustup component (for `cargo xtask no-panic`)
  - `rustup component add llvm-tools`
  - Only `llvm-objdump` is used; DWARF is read in-process
  - `cargo xtask no-panic --verbose` lists proven functions and full names, `--upgrades` lists `#[panic_unproven]` candidates
- imagemagick (optional)
  - used to turn PNG into raw files, run the below example command
  - `convert quetzalcoatlus.png -depth 1 gray:quetzalcoatlus.raw`

## Hardware
- Adafruit RP2350 Feather
- ST7789 240×320 RGB TFT display
- 2x MCP23017 i2c expanders
- NeoPixel status LED
- DFPlayer Mini audio module
- USB CDC serial

Detailed controller wiring plan: [docs/hardware-wiring.md](docs/hardware-wiring.md).

## Building
- Built using cargo xtask
  - `cargo xtask` Opens a menu that gives you a few build options
  - You can skip the menu by doing something like `cargo xtask build-release`
  - `cargo xtask stack-high-water STACK_DUMP [STACK_DUMP ...]` checks stack dumps using Rust host tooling. Capture instructions and limits: [stack budget](docs/stack-budget.md).
  - `cargo xtask run-probe-debug` builds and flashes debug firmware, then shows
    defmt RTT output through probe-rs 0.31.0.
  - `cargo xtask run-probe-release` performs the same flow using optimized
    firmware with symbols retained for defmt and backtraces.

### Linux and Windows Cargo configuration

Keep the same `.cargo/config.toml` on both systems. Embedded linker flags and
probe runner use a [Cargo target cfg section](https://doc.rust-lang.org/cargo/reference/config.html#target):

```toml
[target.'cfg(all(target_arch = "arm", target_os = "none", target_abi = "eabihf"))']
```

This matches the firmware target while excluding native host tools. It avoids
Cargo-version differences in resolving the dotted `thumbv8m.main-none-eabihf`
name: the tested older versions apply the unquoted table, whereas the tested
newer nightly applies the quoted table. This is the upstream
[dotted-target configuration regression (#17529)](https://github.com/rust-lang/cargo/issues/17529),
following a fix for [quoted target lookup (#15901)](https://github.com/rust-lang/cargo/issues/15901).
Do not switch the configuration when switching operating systems.

Verified against actual compiler invocations on Windows Cargo 1.97/1.101 nightly
and Ubuntu Cargo 1.94 stable/1.98 nightly: embedded linker flags are present,
native host builds do not receive them, and there are no target-table warnings.
The stable Cargo probe verifies configuration only; building Supren still needs
nightly. If nightly is not the default, use `cargo +nightly xtask build-release`.

### Debug Probe flashing

Use probe-rs 0.31.0 for RP235x flashing. Version 0.32.x consistently loses SWD
partway through current firmware image. xtask checks exact version before
building or touching target flash and prints installation command on mismatch.

Install required version:

```sh
cargo install probe-rs-tools --version 0.31.0 --locked
```

Do not upgrade probe-rs independently without retesting a full release flash.

### TODO:
- [ ] Better build scripts (don't need to specify thumbv8, etc)
  - [x] Make the buildscripts less hardcoded
  - [x] xtask to simplify building
  - [x] Combine building and running picotool
  - [ ] Automatically flash if possible
    - [x] Automatically copy the .uf2 file
    - [x] Automatically flash via debugger probe
  - [x] Show memory usage on compile like PX4/Betaflight
    - [x] Use less hardcoding for the PERSISTENT_FLASH estimated size (look in storage.rs)
- [x] Buttons and switch support
- [x] mcp23017 support
- [x] button/switch mapping
- [x] Make pins non-hardcoded (allow for compile time or runtime changing of pins used for various things)
- [ ] Simple ci/cd
  - [ ] Setup forgejo actions self hosted on a dedicated pc (raspi or something) https://docs.codeberg.org/ci/actions/
  - [ ] Automatically run unit tests and build before accepting merges
  - [ ] Cargo nexttest for faster testing
- [ ] Simple UI framework
    - [x] Use Embedded Graphics Framebuf for better display performance
      - [x] Don't use framebuf as it actually runs slower and uses much more RAM
    - [ ] Button navigation
    - [ ] Check boxes
    - [ ] Scrolling pages
    - [ ] Highlighted item
    - [ ] Proportional fonts
    - [ ] Pop ups
- [ ] UI
    - [ ] Setup wizard (stick calibration, etc)
    - [ ] Help menu
    - [ ] Bootup Screen
    - [ ] Model select
    - [ ] Mixer menu
    - [ ] Global settings
    - [ ] Stick display
    - [ ] Battery Voltage
- [ ] ADC support
    - [ ] Stick support
    - [ ] Battery support
- [ ] Persistent memory
  - [x] A way to store and read global and profile settings
  - [x] A way to show the memory we will be using to store profiles
  - [x] Compile time errors if that memory usage is too high
- [ ] Audio support (DF Player)
  - [x] DF Player support
  - [ ] Audio system for sounds, etc 
- [x] Dual core support
- [x] Overclocking support
- [ ] ELRS support
- [ ] CRSF support
- [ ] Calibration wizard (stick middle, and ends, and which switch is mapped to what)
  - [ ] Calibration button wizard
  - [ ] Calibration stick wizard
- [ ] Output mixer
- [ ] ADC filtering
- [ ] USB
  - [ ] USB HID support
  - [x] USB CDC support
  - [x] Serial Protocol
  - [ ] UI for updating/changing settings
    - [ ] Make the GUI more pretty/useful
- [ ] Remove clone from embedded code (ensure it can't compile if it is ever used again)
- [ ] Games
  - [ ] Count games persistent memory size in our persistent flash storage size
  - [ ] multiplayer via bluetooth
  - [ ] tetris
    - [x] base implementation
    - [ ] multiplayer modes
  - [ ] snake
    - [x] base implementation
    - [ ] make animation smooth
    - [ ] multiplayer modes
  - [ ] uncle worm
    - [x] base implementation
    - [ ] better main screen
    - [ ] multiplayer 
  - [ ] 2048
    - [x] base implementation
    - [ ] better use deadspace
  - [ ] Block-dude
    - [x] original 11 levels
    - [ ] additional bonus levels
    - [ ] Speedrunner high scores
  - [ ] chess
    - [ ] base implementation
    - [ ] multiplayer
    - [ ] AI with different levels
    - [ ] puzzles
  - [ ] checkers
    - [ ] base implementation
    - [ ] multiplayer
    - [ ] AI with different layers
  - [ ] minesweeper
  - [ ] arduventure
  - [ ] ardynia
  - [ ] mystic balloon
  - [ ] dark & under 1/2
  - [ ] pong
  - [ ] picross
  - [ ] sudoku
  - [ ] breakout
  - [ ] sokoban
  - [ ] farkle
  - [ ] samegame
  - [ ] knight move
  - [ ] arduman
  - [ ] micro city
  - [ ] Dazzle Dash
  - [ ] Celeste pico 8 port
