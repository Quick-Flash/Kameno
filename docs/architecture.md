<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Architecture

`firmware/main` boots ESP32-P4. `firmware/rescue` installs signed updates.
Both use [board drivers](../firmware/hardware/esp32p4). The application runs on
esp-hal and Embassy. Boot ROM and the ESP-IDF second-stage bootloader run before Rust.

| Path under `firmware/` | Responsibility |
| --- | --- |
| `runtime/src/lib.rs` | Core startup, tasks and heartbeat |
| `runtime/src/ui` and `ui` | Screen interactions and rendering |
| `runtime/src/games` and `emulators` | Game sessions and independent emulator cores |
| `runtime/src/network` | Wi-Fi, uploads, weather and protocol handlers |
| `runtime/src/storage` | SD card, files and library |
| `runtime/src/media` | Photo viewer, video and music |
| `runtime/src/diagnostics` | Profiling, scheduler probes and benchmarks |
| `main/overlay.x` | Emulator code sharing internal RAM |

[Shared crates](../shared) belong to firmware workspace. Companion uses
its own Rust toolchain and imports these crates by path.
[Patched dependencies](../vendor/README.md) include scheduler and HAL changes.

## Start-up

`kameno-p4` (the binary) owns `main`:

1. `esp_hal::init` at 400 MHz.
2. `platform::init(peripherals)`: logger, PSRAM heap, time driver
   (SYSTIMER alarm0), and `board::install` of the board's peripherals into
   statics.
3. Start core 1 with `CpuControl::start_app_core`, which calls
   `kameno_app::core_entry(1)`; core 0 calls `kameno_app::core_entry(0)`.

## Peripherals behind `init()` calls

`board::install(BoardPins)` moves
the peripherals into a static once at start-up, and each driver's `init()`
takes its part out (a second `init()` of the same driver returns an
error). The I2C bus (GT911, ES8311) stays in a static
blocking mutex shared by its users: `board::with_i2c(|bus| ...)`.

## Modules

| Module | Contents |
|---|---|
| `executor` | SMP executor workers, `__pender`, `idle_us`, `sleeps` |
| `time` | embassy-time driver on SYSTIMER alarm0 |
| `heap` | esp-alloc in PSRAM, `heap_stats()` |
| `logger` | Buffered log lines on UART0 |
| `board` | `Display` (`back_buffer`, async `present`), `FrameBuffer` and its blits, `Touch`, `Blend`, `install`, `with_i2c` |
| `gfx` | `PsramBuf`, `Image`, JPEG decoding (hardware, with a software fallback), PPA scaling and blending |
| `dma` | `DmaCopier`, `RectCopier`, the PPA |
| `jpeg` | The JPEG decode engine |
| `offload` | Runs the closure inline (no threads), with job counters |
| `storage` | `PartitionFlash` (`NorFlash`) for the settings |
| `sd` | `SdCard` (`BlockDevice<512>`): `slot`, then `connect` until a card answers |
| `audio`, `es8311` | The speaker: a looping I2S DMA ring that is never left dry |
| `wifi` | ESP-Hosted host for the C6 over SDIO: station or access point |
| `net` | TCP, DHCP, DNS and network time on smoltcp |
| `ota` | Update slots and the rescue app |
| `battery` | Cell voltage and power-off |
| `gamepad` | USB host on the USB-A port, at full speed (12 Mbit/s): two controllers through a hub, or one directly. BLE is a stub (ROADMAP.md) |
