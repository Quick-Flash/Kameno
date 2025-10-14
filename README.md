# Supren
Supren comes from Esperanto meaning upwards.


## Requirements
- Rust
  - `thumbv8m.main-none-eabihf` target installed
- picotool
  - Install picotool here https://github.com/raspberrypi/pico-sdk-tools/releases
  - `For the moment Rusts cargo uf2 does not yet work with the rp2350.`

## Hardware
- Adafruit RP2350 Feather
- SH1108 128*160 display

## Building
- Built using cargo xtask
  - `cargo xtask` Prints help info
  - `cargo xtask build-release` Builds the target in release and runs picotool to make a uf2 file
  - `cargo xtask build-debug` Builds the target in debug and runs picotool to make a uf2 file
  - `cargo xtask build-release-deploy` Builds the target in release, runs picotool to make a uf2 file and copies that to the RP2350
  - `cargo xtask build-debug-deploy` Builds the target in debug, runs picotool to make a uf2 file and copies that to the RP2350
  - `cargo xtask deploy` Copies the supren.uf2 to the rp2350

TODO:
- [ ] Better build scripts (don't need to specify thumbv8, etc)
  - [ ] Make the buildscripts less hardcoded
  - [x] xtask to simplify building
  - [x] Combine building and running picotool
  - [ ] Automatically flash if possible
  - [x] Show memory usage on compile like PX4/Betaflight
- [ ] Make pins non-hardcoded (allow for compile time or runtime changing of pins used for various things)
- [ ] Simple ci/cd
  - [ ] Setup forgejo actions self hosted on a dedicated pc (raspi or something) https://docs.codeberg.org/ci/actions/
  - [ ] Automatically run unit tests and build before accepting merges
  - [ ] Cargo nexttest for faster testing
- [ ] Simple UI framework
    - [ ] Use Embedded Graphics Framebuf for better display performance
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
- [ ] Audio support
- [ ] Dual core support
- [ ] Overclocking support
- [ ] ELRS support
- [ ] CRSF support
- [ ] Calibration wizard (stick middle, and ends, and which switch is mapped to what)
- [ ] Output mixer
- [ ] ADC filtering
- [ ] USB HID support
- [ ] USB support (for saving and storing your configuration)
