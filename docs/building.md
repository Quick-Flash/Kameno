<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Build and flash Kameno

Run setup from repository root. Firmware targets Waveshare 7B, chip v3.

## Setup (once)

1. Rust: `rustup` (the pinned nightly in `firmware/rust-toolchain.toml` installs
   itself on first build) and `espflash`.
2. Serial access on Linux uses the `dialout` group. Under WSL, share both
   USB ports once with `usbipd bind --busid <id>` from an administrator
   PowerShell. Plug in both ports, then run these commands from the
   repository in WSL.

   ```sh
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(wslpath -w "$(realpath tools/setup/wsl-usb.ps1)")" -Install
   sudo bash tools/setup/install-wsl-serial-rules.sh
   ```

## Task menu

Run `cargo xtask` from repository root with Rust 1.85 or later. Enter one
number or name. Enter 0 to quit. The runner switches to each workspace’s
pinned toolchain. Use `cargo xtask --help` to print the list without waiting.

```sh
cargo xtask pre-commit
cargo xtask build
cargo xtask flash /dev/ttyACM0
cargo xtask monitor /dev/ttyUSB0
cargo xtask upload tcp:192.168.1.20 photo.jpg
cargo xtask app
cargo xtask android release
```

Replace sample ports and address with your frame’s. Paths for uploads
start at repository root. See [companion setup](../companion/README.md)
for sibling zgui checkout, desktop dependencies and Android SDK.

Pre-commit checks staged and unstaged diffs for whitespace errors, checks
xtask formatting, runs Clippy and host tests, builds firmware and rescue,
then packages firmware using espflash. CI and pre-commit fail on Clippy warnings. See pre-commit report in
`xtask/target/pre-commit-clippy.log`. Builds land in `firmware/dist/`.
This command stops on first failed step. It leaves sources and Git index
alone. Run `cargo xtask fmt` separately for in-place Rust formatting.

## Build and flash

```sh
cd firmware
# Set JTAG to your board’s USB-Serial-JTAG port from espflash list-ports.
cargo kameno            # the firmware
cargo rescue            # the rescue app
espflash flash --port "$JTAG" --chip esp32p4 --flash-mode qio --flash-freq 80mhz \
  --partition-table main/partitions.csv --target-app-partition ota_0 \
  target/riscv32imafc-unknown-none-elf/release/kameno-p4
```

Use USB-Serial-JTAG to flash. Monitor CH343 UART for boot messages and panics.
Keep QIO at 80 MHz. Measured GBA speed dropped from 29.8 to 24.6 fps with DIO at 40 MHz.
`KAMENO_BUILD=<n>` sets the build number the frame and the app show.

Run `cargo xtask test-firmware` from repository root for CI host tests.
Use `cargo xtask test` to include full companion tests.

Cargo features for `kameno-app`: `sched-probe` runs the scheduler
measurement probe instead of the app; `update-selftest` uploads the running
(unsigned) image once and checks that it is refused; `gba-jit` runs GBA
games through the ARM/Thumb-to-RISC-V block translator.

Use [partition table](../firmware/main/partitions.csv) for image packaging too.
Kameno runs in 8 MiB `ota_0`. Factory slot holds rescue firmware.

```sh
espflash save-image --chip esp32p4 --flash-mode qio --flash-freq 80mhz \
  --flash-size 32mb --partition-table main/partitions.csv --target-app-partition ota_0 \
  target/riscv32imafc-unknown-none-elf/release/kameno-p4 target/kameno.bin
```
