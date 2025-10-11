Compile with `cargo build --release --target thumbv8m.main-none-eabihf`

Convert the file to uf2 with `picotool uf2 convert .\target\thumbv8m.main-none-eabihf\release\supren -t elf supren.uf2`

Install picotool here https://github.com/raspberrypi/pico-sdk-tools/releases
For the moment Rusts cargo uf2 does not yet work with the rp2350.