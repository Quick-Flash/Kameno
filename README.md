# Supren
Supren comes from Esperanto meaning upwards.


## Requirements
- Rust
  - `thumbv8m.main-none-eabihf` target installed
- picotool
  - Install picotool here https://github.com/raspberrypi/pico-sdk-tools/releases
  - NOTE: Rusts cargo uf2 tool does not yet work with the rp2350.
  - TODO: Checkout https://crates.io/crates/elf2uf2-rs, it looks like it may support the rp2350 now and would simplify things
- imagemagick (optional)
  - used to turn PNG into raw files, run the below command
  - `convert quetzalcoatlus.png -depth 1 gray:quetzalcoatlus.raw`

## Hardware
- Adafruit RP2350 Feather
- SH1108 128*160 display
- 2x MCP23017 i2c expanders

## Building
- Built using cargo xtask
  - `cargo xtask` Opens a menu that gives you a few build options
  - You can skip the menu by doing something like `cargo xtask build-release`

### TODO:
- [ ] Better build scripts (don't need to specify thumbv8, etc)
  - [ ] Make the buildscripts less hardcoded
  - [x] xtask to simplify building
  - [x] Combine building and running picotool
  - [ ] Automatically flash if possible
    - [x] Automatically copy the .uf2 file
    - [ ] Automatically flash via debugger probe
  - [x] Show memory usage on compile like PX4/Betaflight
    - [ ] Use less hardcoding for the PERSISTENT_FLASH estimated size (look in storage.rs)
- [x] Buttons and switch support
- [x] mcp23017 support
- [x] button/switch mapping
- [ ] Make pins non-hardcoded (allow for compile time or runtime changing of pins used for various things)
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
- [x] Dual core support
- [x] Overclocking support
- [ ] ELRS support
- [ ] CRSF support
- [ ] Calibration wizard (stick middle, and ends, and which switch is mapped to what)
- [ ] Output mixer
- [ ] ADC filtering
- [ ] USB HID support
- [ ] USB support (for saving and storing your configuration)
