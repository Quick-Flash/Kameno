<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# KAMENO PLAN: Waveshare ESP32-P4 7B, pure Rust

Written 2026-12-10. This is the working plan; update it as steps finish.

## Goal

Bring Kameno up on the **Waveshare ESP32-P4-WIFI6-Touch-LCD-7B** (ESP32-P4
chip revision v3) as a **pure-Rust** firmware (esp-hal + Embassy), and get the
basic functions working: both cores, display, touch, settings that persist,
the USB protocol, SD, audio, then the apps (photos, emulators, games).

## Where we start

- `p4/` is the Phase 0 spike (`docs/esp32p4-port-plan.md`). ESP-IDF (C,
  FreeRTOS) owns boot and the drivers. The Rust app is a `no_std` static
  library on top, running the SMP executor fork.
- That spike targets the Elecrow CrowPanel 7" with v1.3 silicon. esp-hal will
  never support v1.3 (esp-hal #3962). v3 silicon removes that blocker.
- The C boundary is already narrow. About 1,500 lines of C sit behind
  `p4/firmware/components/supren_shim/include/supren_board.h`, with Rust
  bindings in `p4/rust/platform-idf/src/board.rs`. Everything above it is
  Rust: `supren-p4`, `frame-ui`, the emulators, protocol and settings.
- `spikes/p4-hello` is an esp-hal 1.2.2 template that has not run on hardware.

## Decisions

1. **CrowPanel:** branch `crowpanel-idf` keeps the working ESP-IDF build,
   frozen. What happens to it long term is decided later. `main` does not
   need to keep it building.
2. **Wi-Fi/BLE:** not needed for the first milestones. When they come, a
   minimal amount of ESP C library code (for example ESP-Hosted for the
   ESP32-C6) is acceptable to ship it sooner than a pure-Rust port.
3. **Repository:** all of this work happens in this repository (Kameno),
   on `main`.
4. **Names:** crate, component and file names still say `supren`
   (`supren-p4`, `supren_shim`, `supren_p4.signed.bin`, `SUPREN.BIN`). They
   are renamed during the restructure below. Shared crates
   (`supren-protocol`, `supren-core`, ...) keep their names for now.

## What replaces the C layer

| Part | Pure-Rust status | Plan |
|---|---|---|
| GPIO, UART, I2C, LEDC (backlight), SYSTIMER | In esp-hal | Use directly |
| PSRAM, flash storage | esp-hal, `esp-storage` | `sequential-storage` unchanged |
| MIPI-DSI display | In esp-hal, partial | Known gaps (RGB666/YUV422, non-burst, APLL clock) don't matter: we need RGB565 burst mode |
| Touch (GT911) | Small I2C driver | Write it (~100 lines) |
| Audio (ES8311 codec + I2S) | Codec over I2C + I2S | Confirm esp-hal I2S works on P4 |
| SD card | SDMMC host unconfirmed | Fallback: SPI-mode SD with `vendor/sdspi` |
| USB protocol link | USB OTG HS unconfirmed | Start on the built-in USB-Serial-JTAG |
| Wi-Fi/BLE (ESP32-C6) | No Rust version | Later: ESP-Hosted C with a small adapter to run under Embassy, plus an SDIO host driver |
| Hardware JPEG, PPA (2D scale/blit) | No driver | Later: register-level drivers. Software decode and scaling until then |
| Rescue app, OTA | IDF-based | Later |

## Steps

Each step ends with a milestone checked on the board.

### 0. Housekeeping
- [x] Commit the spike work, move the repo to `~/dev/Kameno`, rename to Kameno.
- [x] Freeze the CrowPanel build on `crowpanel-idf`.
- [ ] Pick a git host and push.
- [ ] Install `espflash`.
- [ ] `espflash board-info`: confirm the board reports chip revision v3.x.
- [ ] Back up the full factory flash into `p4-backup/` (as was done for the CrowPanel).

### 1. Board facts
- [ ] Collect into `ref/waveshare7b/`: the BSP component
  `waveshare/esp32_p4_wifi6_touch_lcd_7b`, the schematic, the wiki pinout.
- [ ] Write a pin table in `docs/` covering:
  - the panel controller, its init sequence, DSI lanes, lane rate and timing
  - backlight control (PWM or an I2C expander)
  - GT911 pins and address
  - ES8311 and ES7210 addresses, I2S pins including MCLK, amp enable
  - SD pins
  - the C6's SDIO and enable pins
- Community configs suggest display reset GPIO33, amp enable GPIO53,
  I2S MCLK GPIO13. Check against the schematic before trusting them.

### 2. First boot
- [ ] Update `spikes/p4-hello` to current esp-hal and flash it.
- [ ] UART log, timer, both cores running.
- [ ] Check esp-hal's P4 support for SDMMC, I2S and USB OTG. This settles
  the fallbacks in the table above.

**Milestone:** log lines from both cores over UART.

### 3. Executor and platform layer (`platform-p4`, replaces `platform-idf`)
- [ ] `__pender` and cross-core wake through esp-hal software interrupts
  (in place of FreeRTOS task notifications; like SEV on the RP2350).
- [ ] embassy-time driver on SYSTIMER, esp-hal critical section, `mcycle`
  cycle counter, heap in PSRAM.
- [ ] Keep the module interface of `board.rs` so `supren-p4` barely changes.
- [ ] Drop the `offload` FreeRTOS thread. Use async DMA drivers, or a
  dedicated executor where blocking can't be avoided.

**Milestone:** `sched_probe` matches or beats the FreeRTOS numbers:
0.3–0.6 % idle overhead per core, wake latency 6 µs same-core, 13 µs cross-core.

### 4. Display, touch, backlight
- [ ] Two or three RGB565 frame buffers in PSRAM, panel init over DSI,
  page flip on vsync.
- [ ] GT911 driver.

**Milestone:** the `frame-ui` settings screen works by touch.

### 5. Storage and settings
- [ ] `sequential-storage` on a flash partition through `esp-storage`.
- [ ] `esp-bootloader-esp-idf` so the standard bootloader and `espflash`
  partition tables keep working.

**Milestone:** a setting survives a reboot.

### 6. USB protocol
- [ ] Protocol over USB-Serial-JTAG. Move to OTG HS later if it's worth it.

**Milestone:** `p4/tools/protocol_ping.py` and `supren-gui` load settings.

### 7. SD card
- [ ] SDMMC host if esp-hal has it, otherwise SPI mode with `sdspi`.
  The `embedded-fatfs` stack stays the same.

**Milestone:** list `/PHOTOS` and `/ROMS`.

### 8. Audio
- [ ] ES8311 setup over I2C, I2S playback, amp enable.

**Milestone:** the boot chime plays.

### 9. Apps
- [ ] Game Boy and NES with software scaling.
- [ ] Photos with software JPEG decode (PNG already works).

**Milestone:** basic functionality done.

### Later, roughly by value
1. PPA driver (register level); GBA JIT.
2. Hardware JPEG driver.
3. Wi-Fi/BLE: ESP-Hosted (C) under Embassy over a Rust SDIO host. Brings
   back wireless upload, the companion app, BLE gamepads and OTA.
4. Rescue app and OTA in Rust.
5. Prune the inherited RP2350 radio code; rename the remaining `supren`
   crates and files.
6. Port the no-panic prover to RISC-V so it covers the whole firmware.
7. New apps: recipe helper and more.

## Sources

- esp-hal: <https://github.com/esp-rs/esp-hal>
- esp-hal MIPI-DSI gaps: <https://github.com/esp-rs/esp-hal/issues/6769>
- Waveshare 7B docs: <https://docs.waveshare.com/ESP32-P4-WIFI6-Touch-LCD-7B>
- Waveshare 7B BSP: <https://components.espressif.com/components/waveshare/esp32_p4_wifi6_touch_lcd_7b>
- Phase 0 results: `docs/esp32p4-port-plan.md`
