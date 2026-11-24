<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# ESP32-P4 port plan

Goal: fork Supren into touchscreen "smart screen" firmware for ESP32-P4 HMI
panels: a photo frame and a game console emulator, with room for more apps.
Radio-transmitter features are out of scope. Keep:

- the SMP Embassy scheduler (executor fork, cross-core placement, stealing,
  telemetry);
- the USB protocol, the settings and entity system, and `supren-gui`;
- the render, games and emulator crates;
- the build discipline: panic policy, no unused dependencies, licence headers.

Status: **Phase 0 (spike) in progress** on branch `esp32p4-spike`
(2026-11-24). Code lives in `p4/` (see `p4/README.md`).

## Phase 0 results (CrowPanel 7", chip v1.3, ESP-IDF v6.1.1)

| Step | Result |
|---|---|
| Toolchain | ESP-IDF v6.1.1; Rust nightly-2026-11-23 with `build-std` (Rust's prebuilt `compiler_builtins` has C objects tagged soft-float, which the ilp32f link rejects). |
| IDF + Rust link | `no_std` staticlib built by cargo from CMake (`components/supren_rust`); the fork's `.data.ramfunc` sections are moved to IRAM by a linker fragment. |
| Executor on both cores | **Pass.** Idle overhead 0.3–0.6 % per core at ~170 wakes/s; wake latency ~6 µs same-core, ~13 µs cross-core; two CPU-bound tasks spread one per core (~500 polls/s each vs 251 on one core). Under full load wakes wait for the current cooperative poll (2–4 ms with 2 ms polls), as on the RP2350. Tasks must call `release_boot_pin()` to migrate, as in the RP2350 firmware. |
| Display | **Pass.** EK79007 via `esp_lcd` MIPI-DSI, two PSRAM frame buffers, page flip on present. **61 fps** after retiming to PLL_F160M/3 (53.3 MHz) with Espressif's EK79007 timing; Elecrow's timing ran at 56 Hz. CPU fills of PSRAM are slow (18 ms full screen through the cache); PPA hardware fill takes 3.6 ms. |
| Touch | **Pass.** GT911 needs the driver's address-select reset (`driver_data`), with 0x14 as fallback. |
| Audio | Driver runs (I2S1 → NS4168, amp enable active-low); boot chime synthesized with `supren-math`, unchanged. Audible output not yet confirmed. |
| SD | **Pass.** 32 GB SDHC, 1-bit SDMMC slot 0 at 20 MHz (D1/D3 pins are touch RST/INT): raw reads 2.2 MB/s. Same `embedded-fatfs` stack and revision as the RP2350 firmware: MBR + FAT mount, directory listing, file create/write. SDMMC slots 0 (card) and 1 (C6) share one host controller without conflict. |
| Wi-Fi (C6) | **Pass.** `esp_hosted` 2.12.13 + `esp_wifi_remote` over 4-bit SDIO slot 1, matching Elecrow's C6 firmware (network_adapter v2.12.3; updatable from the P4 via host-driven OTA). Link up in ~3 s, scan finds networks. ESP-Hosted's boot-time mempool must prefer PSRAM, or IDF's sleep-retention init runs out of internal RAM. Connect path (build-time credentials) not yet exercised. |
| Memory | With display, Wi-Fi and SD running: 434 KiB internal heap free (of 572), ~26 MiB PSRAM free. |
| Photo frame | **Pass.** Hardware JPEG decode (baseline only): 1600x1200 decodes in ~75 ms after an 82 ms SD read. The PPA scales once to screen size; the panel is redrawn only when the photo changes. Per-frame PPA rescaling of a 1600x1200 source cost 78 ms; a 1:1 PPA copy still 26 ms, so the PPA is for one-off scaling, not per-frame compositing. |
| Game Boy | `supren-gb` builds unchanged for RISC-V (its `.gb_ramfunc` hot loop goes to IRAM); ROM from `/ROMS` into PSRAM, frames triple-buffered to the renderer, PPA 4x scale, audio-paced at 32768 Hz. Awaiting a ROM on the card for the hardware test. |
| Controllers | `hid-gamepad` crate (8 host tests): HID report-descriptor parser and gamepad decoder for USB HID and BLE HID-over-GATT, mapped to Supren's `RawButtons` and the GB joypad. **BLE through the C6 works**: NimBLE on the P4, controller on the C6 (firmware 2.12.3) via ESP-Hosted VHCI; the host must call `esp_hosted_bt_controller_init/enable` first or every HCI command times out. Scans for HID advertisers (gamepad appearance or HID service) and connects via `esp_hidh`; awaiting a pad for the end-to-end test. **The CrowPanel's OTG port does not supply VBUS** (J16 VBUS only feeds the board through D007/D008), so USB pads need a powered hub or OTG Y-cable. |
| Protocol | `supren-protocol` (unchanged) over USB CDC-ACM on the OTG HS port (TinyUSB; the PC powers VBUS) and over TCP port 5155 once Wi-Fi has an address (lwIP listener in the shim, one client): `Hello`, `GetAllTelemetry` (uptime, rendered frames, per-core load; RP2350 telemetry IDs) and `FileList` (SD directories, paged; the SD task owns the non-`Sync` FAT filesystem and answers between slideshow steps, like the RP2350 `sd_service`). Other requests return `Error(UnknownMessage)` for now. Enumerates on boot; `p4/tools/protocol_ping.py` exercises either link; host-side test pending. |
| Photo viewer | **60 fps horizontal swipes** (drag follows the finger, release past 1/3 or a flick slides on, otherwise springs back; idle auto-slide). Gallery keeps previous/current/next pre-scaled 1024x600 in PSRAM. Per frame: one contiguous AXI-DMA copy of the larger photo part (64 KB transfers: a single 1.2 MB transfer needs a descriptor block internal RAM often cannot supply), then the remaining strip (at most half the width) on two copier tasks; offsets step in 32 px so DMA stays cache-line aligned; triple buffering composes while the previous frame waits for vsync. Measured: CPU PSRAM copies are bandwidth-bound (27 ms/frame on one core, no faster on two); DMA 8.9 ms with 128-byte bursts. Compose avg 14.5 ms, slides 60 fps. |
| Phone upload | No app needed: with no Wi-Fi credentials the device runs access point `Supren-Frame` (password `supren-photos`); its browser page at 192.168.4.1 POSTs each picked JPEG raw to `/upload`, streamed to the SD owner into `/PHOTOS`, and the viewer jumps to it. HTTP server in Rust over lwIP. Awaiting a phone test. |
| Blocking calls | Long blocking IDF calls (SD transfers, JPEG decode, PPA scaling) run on a FreeRTOS I/O thread created from Rust (`offload`), so executor workers keep polling; before this a ~300 ms photo load stalled every task on its core. Lessons: lwIP's `O_NONBLOCK` under IDF is newlib's 0x4000 (a blocking `accept` froze core 0); two tasks waiting on one embassy channel wake each other forever (39k wakes/s). |
| C6 resilience | The C6 does not reset with the P4 and wedged after many resets (power cycle needed). ESP-Hosted's default then rebooted the P4 every ~15 s. Now `CONFIG_ESP_HOSTED_TRANSPORT_RESTART_ON_FAILURE=n`, and Wi-Fi/BLE init run on a separate offload lane (`offload::NET`), so a missing C6 never blocks SD/JPEG work or core 0: verified with the C6 wedged, viewer at 60 fps, renderer up at 4.2 s, Wi-Fi init fails cleanly. |
| Settings screen | Touch screen (status -> settings -> photos): brightness, seconds per photo, start screen; writes via the registry (`update_and_queue_*`), redraws when the GUI changes settings. Hand-drawn with embedded-graphics, not yet `render-engine`. |
| Settings | **Pass.** Supren's own settings registry: `extend_registry!` on `supren_core::settings` (as the RP2350 board does) plus P4 `HardwareSettings` (`slide_seconds`, `start_in_photos`), schema hash `f18143d5`. The RP2350 `tasks/storage.rs` is ported to `supren-p4/src/tasks/storage.rs` with the same API (the macro-generated code calls it) over `sequential-storage` on the 64 KiB `storage` partition; `settings_state.rs` copied unchanged. Stale layouts reset to defaults (verified across reboots). Protocol settings requests (Hello, GetSchema, GetAllSettings, Describe, Get/Read/Set/SetInstance/Reset/SetMultiple, Sync, ResetAll) go through `supren_protocol::session` with a P4 `AppDispatch`; backlight and slide time apply live. Boot config, game data and subscriptions not ported. Host-side test pending (needs the OTG port on a PC or the AP). |
| Portability | Unchanged Supren crates compile for `riscv32imafc`: `supren-protocol`, `supren-core`, `supren-games`, `supren-render`, `supren-math`, `supren-gb`, `supren-nes` (libraries). `task-runtime` gained an `arch` module: ARM keeps DWT/PRIMASK; other targets use `__supren_cycle_count` / `__supren_local_irq_save/restore` hooks (implemented in `platform-idf`). Its host tests pass and the ARM build is unchanged. |
| C6 reset | The C6 keeps running across P4 resets; `esp_hosted_bt_controller_init/enable` then fail as already done, which is harmless. |

## Decisions so far

1. **Develop on the board we have**: Elecrow CrowPanel Advanced 7"
   (DHE04107D, board V1.x), which has **ESP32-P4 chip revision v1.3**.
2. **ESP-IDF is the base layer**, because it supports both v1.x and v3.x
   silicon. esp-hal supports only v3.0+ and will not take v1.3 support
   (esp-hal #3962).
3. **Rust on top, as a `no_std` static library** linked into an ESP-IDF
   (CMake) project. We do not use the `std` esp-idf-hal stack. This keeps
   Supren's `no_std` crates, `build-std` with immediate-abort panics, and a
   path for the panic prover. The same Rust code can later move to
   bare-metal esp-hal. Rust reaches IDF through a small hand-written C shim
   plus bindgen for the APIs we use.
4. **The executor fork runs on FreeRTOS**: one executor thread per core, each
   a FreeRTOS task pinned to its core. An idle executor blocks on a task
   notification instead of WFE. The fork's placement, stealing and telemetry
   are unchanged.
5. **Board-agnostic by construction**: all board pins, panel init and codec
   choice live in one board module, chosen at build time. Target boards:
   CrowPanel 7" (now); Waveshare ESP32-P4-WIFI6-Touch-LCD-7B or another v3
   board (next); Espressif P4X-Function-EV-Board (guaranteed v3.1+, optional).
6. **Two firmware builds per board**: `rev1` (`CONFIG_ESP32P4_SELECTS_REV_LESS_V3`)
   and `rev3`. xtask reads the chip revision before flashing and picks the
   matching image.
7. **Later, optional**: once v3 boards are the norm, move the base layer to
   bare-metal esp-hal + Embassy, keeping IDF C components only where Rust
   drivers are missing.
8. **Emulator input comes from an external controller** over USB (host
   HID) or Bluetooth (BLE HID via the C6). Touch is for menus only.

## Silicon notes

Gate 1 result: `espflash board-info` reports `esp32p4 (revision v1.3)`, 40 MHz
crystal, 16 MB flash. Espressif has declared v1.3 EOL, and v3.x needs
firmware rebuilt for it (`ESP32-P4NRW32` → `ESP32-P4NRW32X`; both revisions
are on the market under the same part number).

| | v1.3 | v3.x |
|---|---|---|
| HP CPU | 360 MHz | 400 MHz (+11%, same 6.92 CoreMark/MHz) |
| PSRAM clock | 200 MHz | 250 MHz (up to +25% bandwidth) |
| ISA | Zc | Zc + Zb (bit manipulation) |
| 2D-DMA | 3 M2P / 2 P2M | 4 M2P / 3 P2M, longer GDMA bursts |
| Caches, L2MEM | same | same |

Chip top marking, manufacturing-code line: `XEXX` = v1.3, `XFXX` = v3.0,
`XGXX` = v3.1, `XHXX`/`XJXX` = v3.2. Neither board revision nor SKU says
which silicon a panel has. Only the marking or `espflash board-info` does.

Factory flash backup: `~/dev/p4-backup/crowpanel7-factory-v1.3.bin` (16 MB,
SHA-256 `52ab7c2c…d099`). Restore with
`espflash write-bin --chip esp32p4 --port /dev/ttyUSB0 0 <file>`.

## CrowPanel 7" hardware

Confirmed from Elecrow's ESP-IDF examples (`example/V1.2/idf-code`) and the
V1.2 Eagle schematic, and on hardware where noted in Phase 0 results.

| Block | Part / interface | Pins |
|---|---|---|
| SoC | ESP32-P4NRW32 v1.3, 16 MB flash, 32 MB hex PSRAM at 200 MHz | |
| Display | EK79007, 7" 1024×600 IPS, MIPI-DSI 2 lanes at 900 Mb/s (dedicated pads) | backlight PWM IO31; LDO3 2.5 V (D-PHY), LDO4 3.3 V |
| Touch | GT911 on I2C1 (shared with the Crowtail I2C port), address 0x5D or 0x14 | SDA 45, SCL 46, RST 40, INT 42 |
| Audio out | I2S1 to the amplifier (Elecrow code: NS4168; schematic: NS4263B) | LRCLK 21, BCLK 22, DATA 23, amp enable 30 (active low) |
| Mic | PDM | CLK 24, DATA 26 |
| SD | SDMMC slot 0, 1-bit only | CLK 43, CMD 44, D0 39 |
| Wi-Fi/BLE | ESP32-C6-MINI-1, ESP-Hosted over SDIO slot 1, 4-bit, 40 MHz | CLK 18, CMD 19, D0-D3 17/16/15/14, C6 reset 54 |
| USB | J1: CH341 UART bridge (1a86:7522), flashing and console. J16: P4 USB 2.0 OTG HS; **VBUS input only** | |

## Software stack

```
 Supren apps: photo frame, emulators (GB/NES), settings UI, games
 supren-core / render-engine / games / supren-protocol      (portable, no_std)
 task-runtime + embassy-executor fork                       (portable + platform hooks)
 platform-idf (Rust, no_std): pender, critical-section, embassy-time driver,
   allocator (heap_caps, PSRAM), logging, storage, display/touch/sd/audio/
   usb/net service tasks
 C shim (thin, ours) + bindgen
 ESP-IDF v5.5+/6.x: FreeRTOS SMP, esp_lcd (MIPI-DSI), sdmmc, i2s, TinyUSB,
   usb_host + HID, esp_hosted + esp_wifi_remote, lwIP, NimBLE, JPEG, PPA
 board module: crowpanel7 | waveshare7b | p4x-ev
```

Platform hooks the executor fork and task-runtime need on this platform:

- `__pender` → `xTaskNotifyGive`, or `vTaskNotifyGiveFromISR` from ISRs, to the
  target core's executor task.
- Cross-core worker notify → the same mechanism, replacing DSB+SEV.
- `critical-section` → the IDF spinlock (`portENTER_CRITICAL`).
- `cortex_m::interrupt::free` in `task-runtime` → `critical-section`.
- DWT cycle counter → RISC-V `mcycle` (per core).
- `.data.ramfunc` → IRAM placement through the IDF linker fragments.

## Supren crates on this platform

| Part | Effort | Notes |
|---|---|---|
| `supren-protocol`, `supren-settings-macros`, `supren-math`, `supren-no-panic`, `supren-gb`, `supren-nes`, `games` | None/low | Hardware-free. |
| `supren-gui` | Low | Unchanged over USB CDC; add a TCP transport. |
| `vendor/embassy-executor` fork | Medium | New FreeRTOS platform module (above). Run queue and stealing unchanged. |
| `task-runtime` | Low | critical-section, `mcycle`. |
| `render-engine` | Medium | PSRAM framebuffer back end (1024×600 RGB565 ≈ 1.2 MB, ×2 for double buffering), drawn in cache-friendly bands; PPA for scaling. |
| `supren-core` UI | Medium | Touch input model; layouts for 1024×600. |
| SD sharing (`gb_card.rs`, `sd_service`) | Low | Kept. Rust FAT over IDF `sdmmc_read_sectors`/`write_sectors`, so ROM lending keeps working. |
| Storage | Low | `sequential-storage` over the `esp_partition` API; partition CSV replaces `memory.x`. |
| No-panic prover | Medium (deferrable) | Needs a RISC-V instruction classifier and fixture. Covers the Rust library only; the IDF C code sits behind `#[panic_boundary]`. |
| Dropped | — | CRSF/ELRS, mixing, drone sim, MCP23017, ADS7830, DFPlayer, RM2/cyw43, NeoPixel, UF2/probe-rs deploy. |

## Phase 0: spike (now)

1. ~~Toolchain + chip check~~ **Done.** Rust 1.100 + `riscv32imafc-unknown-none-elf`,
   espflash 4.7, esp-generate 2.0. The esp-hal template in `spikes/p4-hello`
   builds (kept for later v3 hardware). Gate result: v1.3 (see above).
2. Install ESP-IDF (v5.5.x or 6.x; confirm v1.3 support via
   `CONFIG_ESP32P4_SELECTS_REV_LESS_V3`) and the RISC-V GCC toolchain.
3. **IDF + Rust hello**: CMake project, Rust `no_std` staticlib component,
   C shim, log over UART. Flash to the CrowPanel (this replaces the factory
   firmware; the backup above restores it).
4. **Schematic pass**: resolve the **(verify)** pins; get the panel init
   sequence and the C6 firmware version from Elecrow's `example/` and
   `factory_sourcecode/`.
5. **Display**: backlight, then `esp_lcd` MIPI-DSI with the vendor init. Rust
   draws a test pattern into the PSRAM framebuffer.
6. **Executor on both cores**: the fork running on two pinned FreeRTOS
   tasks, with cross-core wake. Measure wake latency and idle overhead with
   the existing CPU-load and scheduler-overhead telemetry.
   **Gate: overhead small enough** (target: below 2% CPU at idle-to-moderate load).
7. **Touch, SD, audio, USB host**: one smoke test each (GT911 points, FAT
   listing and read throughput, a tone through the NS4168, gamepad HID
   reports).
8. **C6 link**: bring up `esp_hosted` + `esp_wifi_remote` against the
   factory C6 firmware and check version compatibility. **Gate: Wi-Fi
   connects**, or decide whether the C6 can be updated.

## Later phases

1. **Fork and prune.** New repository from `emulation-rebased` with history
   kept. Remove the radio code. Add `platform-idf` and board modules. xtask
   drives the IDF build, rev1/rev3 images, espflash deploy and memory
   analysis. The portable crates' host tests keep passing.
2. **Platform layer.** Time driver, allocator, logging, flash storage,
   settings persistence.
3. **Display + touch in Supren.** Framebuffer back end; the settings UI at
   1024×600, usable by touch.
4. **SMP scheduler hardening.** Hardware validation like
   `smp-adc-validation.md`; telemetry over the protocol.
5. **SD + photo frame.** Image decode (hardware JPEG through IDF, software
   PNG), PPA scaling, slideshow settings.
6. **Audio.** I2S playback service; game and emulator audio.
7. **Connectivity.** USB CDC device (protocol and `supren-gui`), Wi-Fi with
   the protocol over TCP, BLE.
8. **Emulators + controllers.** GB/NES scaled through the PPA. Input from a
   USB HID gamepad (first) and a BLE HID gamepad (HID-over-GATT through
   NimBLE via the C6; BLE only, since the C6 has no Classic BT).
9. **v3 hardware.** Bring up a second board module on v3 silicon. Optionally
   move the base to bare-metal esp-hal, and port the no-panic prover to RISC-V.

## Risks

1. FreeRTOS + Embassy overhead or wake latency is higher than estimated
   (measured in Phase 0 step 6).
2. The C6's factory firmware is incompatible with the `esp_hosted` host
   version, and Elecrow says the C6 cannot be reprogrammed from the P4.
3. Linking a `no_std` Rust staticlib into IDF: ABI (`ilp32f`), atomics, and
   section placement need care.
4. Pin conflicts in Elecrow's documentation (IO39/IO40).
5. Supply: getting v3 boards takes checking chip markings, since vendors
   don't state the revision.

## Sources

- Elecrow 7" wiki: <https://www.elecrow.com/wiki/CrowPanel_Advanced_7inch_ESP32-P4_HMI_AI_Display_1024x600_IPS_Touch_Screen_with_WiFi6_Compatible_with_ArduinoLVGL.html>
- Elecrow-RD repository: <https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen>
- Elecrow forum, chip revision: <https://forum.elecrow.com/discussion/32040/what-is-the-esp32-p4-chip-version-on-crowpanel-p4-series>
- ESP32-P4 datasheets: <https://documentation.espressif.com/esp32-p4_datasheet_en.html>, <https://documentation.espressif.com/esp32-p4-chip-revision-v1.3_datasheet_en.html>
- Chip identification: <https://docs.espressif.com/projects/esp-chip-errata/en/latest/esp32p4/01-chip-identification/index.html>
- CNX, rev 3.0 changes: <https://www.cnx-software.com/2026/03/23/esp32-p4-revision-3-0-gains-new-power-rail-requires-new-pcb-design-and-firmware/>
- esp-hal chip roadmap: <https://github.com/esp-rs/esp-hal/issues/3962>
- ESP-Hosted-MCU: <https://github.com/espressif/esp-hosted-mcu>
- Waveshare 7B: <https://docs.waveshare.com/ESP32-P4-WIFI6-Touch-LCD-7B>
- Espressif P4X-Function-EV-Board: <https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32p4/esp32-p4x-function-ev-board/user_guide.html>
