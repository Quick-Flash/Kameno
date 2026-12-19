<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno on ESP32-P4 (ESP-IDF build)

ESP-IDF owns boot, FreeRTOS and the drivers; Kameno's Rust runs on top as a
`no_std` static library, with the SMP executor fork running one worker per
core. Plan and measurements: `docs/esp32p4-port-plan.md`.
See the [emulator expansion plan](../docs/p4-emulator-expansion.md) for GBA,
PICO-8 and additional systems.

```
p4/
  build.sh                 build / flash helper
  env.sh                   puts cargo + ESP-IDF on PATH
  firmware/                ESP-IDF project (Kameno, in the ota_0 slot)
    partitions.csv         the flash layout written to the device
    partitions-supren.csv  the same without the rescue slot (Kameno's size check)
    main/                  app_main: starts the executor workers
    components/
      supren_shim/         C glue the Rust platform layer needs; supren_board.h
                           (board-neutral driver API) and PPA helpers
      supren_rust/         runs cargo, links libsupren_p4.a, IRAM fragment
      board_crowpanel7/    CrowPanel Advanced 7" drivers: display, touch,
                           SD, audio, Wi-Fi
    sdkconfig.defaults[.rev1|.rev3|.crowpanel7]
  rescue/                  ESP-IDF project for the rescue app (factory slot):
                           installs a staged update from SD, then boots Kameno
  rust/                    Rust workspace (riscv32imafc, nightly + build-std)
    platform-idf/          executor glue, time driver, critical section,
                           logger, board/audio/sd/wifi/gfx/ota bindings
    supren-p4/             the application (static library)
    supren-rescue/         the rescue app's logic (static library)
    app-image/             ESP-IDF app image checks (host-tested)
    hid-gamepad/           HID gamepad parsing (host-tested)
  tools/                   protocol_ping.py, migrate-ota-layout.sh, WSL USB
```

## Setup (once)

1. Rust: `rustup` (the pinned nightly in `rust/rust-toolchain.toml` installs
   itself on first build).
2. ESP-IDF v6.1.1 in `~/esp/esp-idf-v6.1.1` (`./install.sh esp32p4`), or set
   `IDF_PATH`. On a system without `python3-venv`, create the IDF venv with
   `python3 -m venv --without-pip` and bootstrap pip with `get-pip.py`.
3. Serial access on Linux uses the `dialout` group. Under WSL, share both
   CrowPanel USB ports once with `usbipd bind --busid <id>` from an
   administrator PowerShell. Plug in both ports, then run these commands
   from the repository in WSL.

   ```sh
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(wslpath -w "$(realpath p4/tools/wsl-usb.ps1)")" -Install
   sudo bash p4/tools/install-wsl-serial-rules.sh
   ```

   The Windows watcher starts at login and reattaches the two shared devices.
   The Linux rules assign `/dev/supren-uart0` for flashing and the boot log,
   and `/dev/supren-usb` for the Supren protocol. Pass `-Distribution` to
   the installer if the WSL distro is named something other than Ubuntu.

## Build and flash

```sh
p4/build.sh rev1                       # chip revision v1.x (CrowPanel today)
p4/build.sh rev1 crowpanel7 flash      # build + flash (prefers /dev/supren-uart0)
p4/build.sh rev3                       # chip revision v3.x boards
p4/build.sh auto crowpanel7 flash      # read the chip revision, then build + flash
```

Images for v1.x do not boot on v3.x and vice versa; `auto` asks the chip
(`espflash board-info`). Every build also builds the rescue app for the same
revision, and flashing writes the bootloader, the partition table, the rescue
app (0x10000) and Kameno (`ota_0`, 0xa0000) with esptool. Do not use
`idf.py flash` in `firmware/`: it would write the build-only partition table.

Host tests of the hardware-free crates (any host target):
`cd p4/rust && cargo test -p app-image -p hid-gamepad --target x86_64-unknown-linux-gnu`.

Cargo features for `supren-p4` go through `SUPREN_P4_FEATURES` (comma-separated):
`sched-probe` runs the scheduler measurement probe instead of the app;
`update-selftest` uploads the running (unsigned) image once and checks that
it is refused.
`gba-jit` runs GBA games through the ARM/Thumb-to-RISC-V block translator
(see `docs/p4-emulator-expansion.md`); `SUPREN_GBA_JIT_MB` sets the largest
code arena tried (default 8), `SUPREN_GBA_JIT_AB` alternates interpreted and
translated 600-frame windows from frame 1800 for measurements.

## Firmware updates

Kameno runs from `ota_0`; the rescue app in the `factory` slot installs
updates. Upload `supren_p4.signed.bin` from a build for this chip revision
on the upload page (`curl --data-binary @supren_p4.signed.bin
'http://<frame>/upload?name=supren.bin'` works too). Kameno checks it while it is written to
`/UPDATE/SUPREN.BIN` (ESP32-P4 image, chip revision range, appended
SHA-256, Ed25519 signature), marks it `PENDING` and restarts into the rescue app. The rescue
app checks the file again, writes `ota_0`, verifies the written slot against
the file's digest, and boots it; Kameno then removes the staged image. A
rejected or interrupted install leaves the running Kameno in place, and a
power cut while writing resumes on the next boot (at most 3 attempts).

Signing: `build.sh` appends a signature to every build
(`supren_p4.signed.bin`) with the key in `~/.config/supren/p4-update.key`
(or `$SUPREN_UPDATE_KEY`). Make the key once with
`cd p4/rust && cargo run -p update-sign --target <host triple> -- keygen`;
it writes the public key into `app-image/src/update_key.rs`, which the
firmware and rescue app compile in. Keep the private key out of the
repository; a frame only accepts files signed with the key it was built
with. This is an app-level signature, not Secure Boot (which would burn
eFuses).

Boards flashed before this layout (Supren in `factory`, settings at
0x710000) move over once with `p4/tools/migrate-ota-layout.sh rev1`, which
copies the settings.

## Protocol link

The device serves the Supren protocol (`supren-protocol`, as on the RP2350)
on two links:

- **USB:** the OTG USB-C port (J16) enumerates as a CDC-ACM serial device
  when plugged into a PC or phone (the host powers it).
- **TCP port 5155** once Wi-Fi is connected (build-time credentials below);
  the upload page is then on the frame's LAN address too.

The OTG port enumerates as `Kameno` (Espressif's TinyUSB VID/PID
303a:4001), which `supren-gui` finds next to the RP2350's port.

`tools/protocol_ping.py` checks either link: `p4/tools/protocol_ping.py /dev/ttyACM0`
or `p4/tools/protocol_ping.py tcp:<device-ip>`; add `ls /PHOTOS` to list a
directory, `settings` to run the GUI's settings load (schema, values,
profiles), or `settings slide_seconds=12` to also set, sync and read back.
The frame serves Hello, telemetry, settings (schema, get/set, instances,
defaults, sync, reset), subscriptions, and SD file list, create-directory,
rename and delete requests. The Supren GUI dashboard also receives per-task
statistics. The P4 samples Embassy poll time once per second and reports the
last core to poll each task, cumulative poll counts and the longest poll in
the sample. Poll times include any FreeRTOS preemption during a poll.
Deadline counters are untracked and sent as zero.

Without Wi-Fi credentials, join `Kameno` with password
`kameno-photos` and open `http://192.168.4.1/`. If your phone asks about
the lack of internet access, choose to stay connected. Use the regular
browser if the Wi-Fi sign-in window cannot open the file picker.

Optional Wi-Fi credentials for the bring-up app are read at build time:
`SUPREN_WIFI_SSID=... SUPREN_WIFI_PASSWORD=... p4/build.sh rev1`.
