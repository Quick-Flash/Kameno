# Supren
Supren comes from Esperanto meaning upwards.

Compile with `cargo build --release --target thumbv8m.main-none-eabihf`

Convert the file to uf2 with `picotool uf2 convert .\target\thumbv8m.main-none-eabihf\release\supren -t elf supren.uf2`

Install picotool here https://github.com/raspberrypi/pico-sdk-tools/releases
For the moment Rusts cargo uf2 does not yet work with the rp2350.

TODO:
- [ ] Better build scripts (don't need to specify thumbv8, etc)
- [ ] Show memory usage on compile like PX4/Betaflight
- [ ] Simple UI framework
    - [ ] Use Embedded Graphics Framebuf for better handling of UI
    - [ ] Button navigation
    - [ ] Check boxes
    - [ ] Scrolling menus
    - [ ] Highlighted item
- [ ] ADC support
- [ ] Persistent memory
- [ ] Audio support
- [ ] Dual core support
- [ ] Overclocking support
- [ ] ELRS support
- [ ] CRSF support
- [ ] Calibration wizard (stick middle, and ends, and which switch is mapped to what)
- [ ] Help screen in UI
- [ ] Output mixer
- [ ] ADC filtering
- [ ] USB HID support
- [ ] USB support (for saving and storing your configuration)
- [ ] Make pins non-hardcoded (allow for compile time or runtime changing of pins used for various things)