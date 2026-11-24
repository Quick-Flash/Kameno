<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Supren on ESP32-P4

ESP-IDF owns boot, FreeRTOS and the drivers; Supren's Rust runs on top as a
`no_std` static library, with the SMP executor fork running one worker per
core. Plan and measurements: `docs/esp32p4-port-plan.md`.

```
p4/
  build.sh                 build / flash helper
  env.sh                   puts cargo + ESP-IDF on PATH
  firmware/                ESP-IDF project
    main/                  app_main: starts the executor workers
    components/
      supren_shim/         C glue the Rust platform layer needs; supren_board.h
                           (board-neutral driver API) and PPA helpers
      supren_rust/         runs cargo, links libsupren_p4.a, IRAM fragment
      board_crowpanel7/    CrowPanel Advanced 7" drivers: display, touch,
                           SD, audio, Wi-Fi
    sdkconfig.defaults[.rev1|.rev3|.crowpanel7]
  rust/                    Rust workspace (riscv32imafc, nightly + build-std)
    platform-idf/          executor glue, time driver, critical section,
                           logger, board/audio/sd/wifi/gfx bindings
    supren-p4/             the application (static library)
```

## Setup (once)

1. Rust: `rustup` (the pinned nightly in `rust/rust-toolchain.toml` installs
   itself on first build).
2. ESP-IDF v6.1.1 in `~/esp/esp-idf-v6.1.1` (`./install.sh esp32p4`), or set
   `IDF_PATH`. On a system without `python3-venv`, create the IDF venv with
   `python3 -m venv --without-pip` and bootstrap pip with `get-pip.py`.
3. Serial access: add yourself to `dialout`. Under WSL, attach the board's
   UART port (the CH341 USB-C) with `usbipd attach --wsl --busid <id>`.

## Build and flash

```sh
p4/build.sh rev1                       # chip revision v1.x (CrowPanel today)
p4/build.sh rev1 crowpanel7 flash      # build + flash /dev/ttyUSB0
p4/build.sh rev3                       # chip revision v3.x boards
```

Check the chip revision with `espflash board-info`: images for v1.x do not
boot on v3.x and vice versa.

## Protocol link

The device serves the Supren protocol (`supren-protocol`, as on the RP2350)
on two links:

- **USB:** the OTG USB-C port (J16) enumerates as a CDC-ACM serial device
  when plugged into a PC or phone (the host powers it).
- **TCP port 5155** once Wi-Fi is connected (build-time credentials below).

`tools/protocol_ping.py` checks either: `p4/tools/protocol_ping.py /dev/ttyACM0`
or `p4/tools/protocol_ping.py tcp:<device-ip>`. Implemented so far: Hello and
telemetry; other requests answer `Error(UnknownMessage)`.

Optional Wi-Fi credentials for the bring-up app are read at build time:
`SUPREN_WIFI_SSID=... SUPREN_WIFI_PASSWORD=... p4/build.sh rev1`.
Build with `--features sched-probe` on `supren-p4` to run the scheduler
measurement probe instead of the app.
