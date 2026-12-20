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

Status: **Phase 0 (spike) complete** on branch `esp32p4-spike`
(2026-11-25): every Phase 0 step passed on the CrowPanel, together with
the firmware-update prototype and the Android companion. Phase 0 leaves
out, by decision, the end-to-end BLE gamepad test, the C6 reset check
against the schematic, the fork and v3 hardware; they belong to the later
phases below. Code lives in `p4/` (see `p4/README.md`).

## Phase 0 results (CrowPanel 7", chip v1.3, ESP-IDF v6.1.1)

| Step | Result |
|---|---|
| Toolchain | ESP-IDF v6.1.1; Rust nightly-2026-11-23 with `build-std` (Rust's prebuilt `compiler_builtins` has C objects tagged soft-float, which the ilp32f link rejects). |
| IDF + Rust link | `no_std` staticlib built by cargo from CMake (`components/supren_rust`); the fork's `.data.ramfunc` sections are moved to IRAM by a linker fragment. |
| Executor on both cores | **Pass.** Idle overhead 0.3–0.6 % per core at ~170 wakes/s; wake latency ~6 µs same-core, ~13 µs cross-core; two CPU-bound tasks spread one per core (~500 polls/s each vs 251 on one core). Under full load wakes wait for the current cooperative poll (2–4 ms with 2 ms polls), as on the RP2350. Tasks must call `release_boot_pin()` to migrate, as in the RP2350 firmware. |
| Display | **Pass.** EK79007 via `esp_lcd` MIPI-DSI, two PSRAM frame buffers, page flip on present. **61 fps** after retiming to PLL_F160M/3 (53.3 MHz) with Espressif's EK79007 timing; Elecrow's timing ran at 56 Hz. CPU fills of PSRAM are slow (18 ms full screen through the cache); PPA hardware fill takes 3.6 ms. |
| Touch | **Pass.** GT911 needs the driver's address-select reset (`driver_data`), with 0x14 as fallback. |
| Audio | **Pass.** I2S1 → NS4168, amp enable active-low; the boot chime (synthesized with `kameno-math`, unchanged) is audible (2026-11-25). |
| SD | **Pass.** 32 GB SDHC, 1-bit SDMMC slot 0 at 20 MHz (D1/D3 pins are touch RST/INT): raw reads 2.2 MB/s. Same `embedded-fatfs` stack and revision as the RP2350 firmware: MBR + FAT mount, directory listing, file create/write. SDMMC slots 0 (card) and 1 (C6) share one host controller without conflict. |
| Wi-Fi (C6) | **Pass.** `esp_hosted` 2.12.13 + `esp_wifi_remote` over 4-bit SDIO slot 1, matching Elecrow's C6 firmware (network_adapter v2.12.3; updatable from the P4 via host-driven OTA). Link up in ~3 s, scan finds networks. ESP-Hosted's boot-time mempool must prefer PSRAM, or IDF's sleep-retention init runs out of internal RAM. Connect path (build-time credentials) not yet exercised. |
| Memory | With display, Wi-Fi and SD running: 434 KiB internal heap free (of 572), ~26 MiB PSRAM free. |
| Photo frame | **Pass.** Hardware JPEG decode (baseline only): 1600x1200 decodes in ~75 ms after an 82 ms SD read. The PPA scales once to screen size; the panel is redrawn only when the photo changes. Per-frame PPA rescaling of a 1600x1200 source cost 78 ms; a 1:1 PPA copy still 26 ms, so the PPA is for one-off scaling, not per-frame compositing. |
| Game Boy | `kameno-gb` builds unchanged for RISC-V (its `.gb_ramfunc` hot loop goes to IRAM); ROM from `/ROMS` into PSRAM, frames triple-buffered to the renderer, PPA 4x scale, audio-paced at 32768 Hz. **Pass** (2026-11-25): Pokémon Crystal (2 MiB, Game Boy Color) loads from `/ROMS` in 0.9 s and runs at 59 fps, worst frame 16.5 ms. |
| Game library | Touch screen with NES and Game Boy tabs listing `/ROMS`; tapping a game has the SD owner load it and the emulator start it (`library.rs`, `files::start_rom`). Reached from Settings → Games or the Games button in a game. |
| NES | **Pass.** `kameno-nes` unchanged: Super Mario Bros. 3 plays from `/ROMS` (emulator paced by audio at 44.1 kHz, scanline worker writes RGB565, PPA scales). Overscan as a TV showed it: the top and bottom 8 lines are always hidden (as on the RP2350); the left and right 8 columns are hidden once the game blanks its left background column through PPUMASK, which is what scrolling games such as SMB3 do, and which also hides their right-edge attribute glitches (real hardware behavior). Games that never blank it keep the full 256 px. |
| Controllers | `hid-gamepad` crate (8 host tests): HID report-descriptor parser and gamepad decoder for USB HID and BLE HID-over-GATT, mapped to Supren's `RawButtons` and the GB joypad. **BLE through the C6 works**: NimBLE on the P4, controller on the C6 (firmware 2.12.3) via ESP-Hosted VHCI; the host must call `esp_hosted_bt_controller_init/enable` first or every HCI command times out. Scans for HID advertisers (gamepad appearance or HID service) and connects via `esp_hidh`; awaiting a pad for the end-to-end test. **The CrowPanel's OTG port does not supply VBUS** (J16 VBUS only feeds the board through D007/D008), so USB pads need a powered hub or OTG Y-cable. |
| Protocol | **Pass over USB.** `kameno-protocol` (unchanged) over USB CDC-ACM on the OTG HS port (TinyUSB; the PC powers VBUS) and over TCP port 5155 once Wi-Fi has an address (one client): `Hello`, `GetAllTelemetry` (uptime, frames presented by any app, per-core load from a 1 s sampler; RP2350 telemetry IDs), the settings requests, `GetAllInstances` (ported from the RP2350 handler; `supren-gui` needs it to open its settings page) and `FileList` (the SD task owns the non-`Sync` FAT filesystem and answers between slideshow steps, like the RP2350 `sd_service`). Subscriptions, task stats, file changes and RP2350-only requests return `Error(UnknownMessage)`. The port enumerates as "Supren P4" (Espressif TinyUSB VID/PID 303a:4001), and `supren-gui` discovery accepts it. Host test with `p4/tools/protocol_ping.py` (2026-11-25): Hello, telemetry, the GUI's whole settings load (33 entities, 4 groups, 67 instance blocks), FileList. The same checks pass over TCP with the frame on the home network (2026-11-25). |
| Photo viewer | **60 fps horizontal swipes** (drag follows the finger, release past 1/3 or a flick slides on, otherwise springs back; idle auto-slide). Gallery keeps previous/current/next pre-scaled 1024x600 in PSRAM. Per frame: one contiguous AXI-DMA copy of the larger photo part (64 KB transfers: a single 1.2 MB transfer needs a descriptor block internal RAM often cannot supply), then the remaining strip (at most half the width) on two copier tasks; offsets step in 32 px so DMA stays cache-line aligned; triple buffering composes while the previous frame waits for vsync. Measured: CPU PSRAM copies are bandwidth-bound (27 ms/frame on one core, no faster on two); DMA 8.9 ms with 128-byte bursts. Compose avg 14.5 ms, slides 60 fps. |
| Phone upload | The device starts `Supren-Frame` when no Wi-Fi credentials are configured. Join it and open `http://10.0.0.1/` in a regular browser. Photos go to `/PHOTOS`, ROMs to `/ROMS`, firmware `.bin` files to `/UPDATE` (see "Wireless firmware updates"). A Windows PC uploads over it (2026-11-25, `curl` to `/upload`). The Android sign-in window can reach the page, but file selection and opening the page in a separate browser still need a reliable path. After many P4 resets without a power cycle, clients associated but got no DHCP lease; a power cycle (which resets the C6) fixed it (see Open items). |
| Blocking calls | Long blocking IDF calls (SD transfers, JPEG decode, PPA scaling) run on a FreeRTOS I/O thread created from Rust (`offload`), so executor workers keep polling; before this a ~300 ms photo load stalled every task on its core. Lessons: lwIP's `O_NONBLOCK` under IDF is newlib's 0x4000 (a blocking `accept` froze core 0); two tasks waiting on one embassy channel wake each other forever (39k wakes/s). |
| C6 resilience | The C6 does not reset with the P4 and wedged after many resets (power cycle needed). ESP-Hosted's default then rebooted the P4 every ~15 s. Now `CONFIG_ESP_HOSTED_TRANSPORT_RESTART_ON_FAILURE=n`, and Wi-Fi/BLE init run on a separate offload lane (`offload::NET`), so a missing C6 never blocks SD/JPEG work or core 0: verified with the C6 wedged, viewer at 60 fps, renderer up at 4.2 s, Wi-Fi init fails cleanly. |
| Settings screen | Touch screen (status -> settings -> photos): brightness, seconds per photo, start screen; writes via the registry (`update_and_queue_*`), redraws when the GUI changes settings. Hand-drawn with embedded-graphics, not yet `render-engine`. |
| Settings | **Pass, host-tested.** Supren's settings registry, through `extend_registry!` as on the RP2350, but on a frame base (`p4/rust/frame-settings`: volume, backlight) instead of the radio's `supren_core::settings` (sticks, trims, channel maps, overclock, profiles), plus P4 `HardwareSettings` (`slide_seconds`, `start_in_photos`); schema hash `861b3877`, layout version 100 (older layouts reset to defaults once). The RP2350 `tasks/storage.rs` is ported to `kameno-app/src/tasks/storage.rs` with the same API (the macro-generated code calls it) over `sequential-storage` on the 64 KiB `storage` partition; `settings_state.rs` copied unchanged. Stale layouts reset to defaults (verified across reboots). Battery saves as on the RP2350: `/ROMS/<game>.sav` (with the MBC3 clock footer for Game Boy clock carts), loaded at start, written after save RAM has been quiet for 60 frames, on leaving the game screen and before another game starts. Protocol settings requests (Hello, GetSchema, GetAllSettings, Describe, Get/Read/Set/SetInstance/Reset/SetMultiple, Sync, ResetAll) go through `kameno_protocol::session` with a P4 `AppDispatch`; backlight and slide time apply live. Boot config, game data and subscriptions not ported. Host test over USB (2026-11-25): Set `slide_seconds`, Sync, reset the board, value read back, restored. |
| Portability | Unchanged Supren crates compile for `riscv32imafc`: `kameno-protocol`, `supren-core`, `supren-games`, `supren-render`, `kameno-math`, `kameno-gb`, `kameno-nes` (libraries). `task-runtime` gained an `arch` module: ARM keeps DWT/PRIMASK; other targets use `__supren_cycle_count` / `__supren_local_irq_save/restore` hooks (implemented in `platform-idf`). Its host tests pass and the ARM build is unchanged. |
| C6 reset | The C6 keeps running across P4 resets; `esp_hosted_bt_controller_init/enable` then fail as already done, which is harmless. |
| Chip revision at flash | `p4/build.sh auto <board> flash` reads the revision (`espflash board-info`) and builds/flashes the rev1 or rev3 image; `auto` without `flash` builds both. Verified on the v1.3 board. Both images build. |
| Firmware update | Prototype on hardware, see "Wireless firmware updates". |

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
   and `rev3`. The build script reads the chip revision before flashing and
   picks the matching image (`p4/build.sh auto`); xtask takes this over in
   the fork. Updates check the revision range in the image header too.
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
 supren-core / render-engine / games / kameno-protocol      (portable, no_std)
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
| `kameno-protocol`, `kameno-settings-macros`, `kameno-math`, `kameno-no-panic`, `kameno-gb`, `kameno-nes`, `games` | None/low | Hardware-free. |
| `supren-gui` | Low | Unchanged over USB CDC; add a TCP transport. |
| `vendor/embassy-executor` fork | Medium | New FreeRTOS platform module (above). Run queue and stealing unchanged. |
| `task-runtime` | Low | critical-section, `mcycle`. |
| `render-engine` | Medium | PSRAM framebuffer back end (1024×600 RGB565 ≈ 1.2 MB, ×2 for double buffering), drawn in cache-friendly bands; PPA for scaling. |
| `supren-core` UI | Medium | Touch input model; layouts for 1024×600. |
| SD sharing (`gb_card.rs`, `sd_service`) | Low | Kept. Rust FAT over IDF `sdmmc_read_sectors`/`write_sectors`, so ROM lending keeps working. |
| Storage | Low | `sequential-storage` over the `esp_partition` API; partition CSV replaces `memory.x`. |
| No-panic prover | Medium (deferrable) | Needs a RISC-V instruction classifier and fixture. Covers the Rust library only; the IDF C code sits behind `#[panic_boundary]`. |
| Dropped | — | CRSF/ELRS, mixing, drone sim, MCP23017, ADS7830, DFPlayer, RM2/cyw43, NeoPixel, UF2/probe-rs deploy. |

## Phase 0: spike (done)

Scope: prove the platform on the CrowPanel (v1.3) with this repository's
crates, up to the apps a frame needs (photos, emulators, settings, phone
upload, updates). Out of scope (later phases): a gamepad end to end
(phase 8), the C6 reset wiring (phase 7), the fork (phase 1) and v3
silicon (phase 9).

1. ~~Toolchain + chip check~~ **Done.** Rust 1.100 + `riscv32imafc-unknown-none-elf`,
   espflash 4.7, esp-generate 2.0. The esp-hal template in `spikes/p4-hello`
   builds (kept for later v3 hardware). Gate result: v1.3 (see above).
2. ~~Install ESP-IDF~~ **Done.** v6.1.1; v1.3 builds use
   `CONFIG_ESP32P4_SELECTS_REV_LESS_V3`.
3. ~~IDF + Rust hello~~ **Done.** CMake project, Rust `no_std` staticlib
   component, C shim, log over UART.
4. ~~Schematic pass~~ **Done.** Pins in "CrowPanel 7" hardware"; panel
   timing from Espressif's EK79007 driver; C6 firmware 2.12.3.
5. ~~Display~~ **Done.** 61 fps, three PSRAM frame buffers.
6. ~~Executor on both cores~~ **Done. Gate passed:** 0.3–0.6 % idle
   overhead per core, wake latency 6 µs same-core, 13 µs cross-core.
7. ~~Touch, SD, audio, USB host~~ **Done** for touch, SD and audio. USB
   host is replaced by BLE (the OTG port supplies no VBUS); the gamepad
   decoder is host-tested and BLE scanning/connecting runs. A pad end to
   end is phase 8.
8. ~~C6 link~~ **Done. Gate passed:** ESP-Hosted works with the factory
   C6 firmware (2.12.3); the access point serves clients. Station mode
   (build-time credentials) joins the home network (verified 2026-11-25).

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
   the protocol over TCP, BLE. **C6 reset fixed** (2026-11-25): the C6's EN
   is P4 GPIO32 on every board revision (schematic net `C6_EN`); ESP-Hosted
   pulsed its default IO54, which only reaches header J7, so the C6 never
   reset and kept stale state across P4 resets (hotspot clients without a
   DHCP lease until a power cycle). Now the C6 resets at every boot and its
   BT controller starts fresh. ESP-Hosted calls the running level "active",
   so EN keeps the default active-high setting.
8. **Emulators + controllers.** GB/NES scaled through the PPA. Input from a
   BLE HID gamepad (HID-over-GATT through NimBLE via the C6; BLE only,
   since the C6 has no Classic BT), connected end to end; a USB pad needs
   a powered hub (the OTG port supplies no VBUS).
9. **v3 hardware.** Bring up a second board module on v3 silicon. Optionally
   move the base to bare-metal esp-hal, and port the no-panic prover to RISC-V.

## Wireless firmware updates (prototype, on hardware)

Keep the ESP-IDF bootloader and use one large Supren application slot. A
small rescue app boots separately and reads staged firmware from SD, so
it can rewrite the Supren slot without storing two full images in flash.
Code: `p4/rescue` (C mounts the card; logic in `p4/rust/supren-rescue`),
image checks in `p4/rust/app-image` (host-tested, also against the real
rev1/rev3 builds), staging in `kameno-app/src/update.rs`.

| Region | Flash offset | Capacity |
| --- | --- | --- |
| Rescue app (ESP-IDF factory subtype) | `0x010000` | 512 KiB |
| OTA boot metadata | `0x090000` | 8 KiB |
| Supren app (`ota_0`) | `0x0A0000` | 15.3125 MiB |
| Supren settings | `0xFF0000` | 64 KiB |

This is now `p4/firmware/partitions.csv`. The rescue app is 297 KiB
(42 % of its slot free). ESP-IDF checks each app against the smallest app
partition in its table, so Supren builds against `partitions-supren.csv`
(the same rows without the rescue slot) and the device gets the full table
from the rescue build; `p4/build.sh` flashes the pieces with esptool.

Verified on the CrowPanel (2026-11-25): `p4/tools/migrate-ota-layout.sh`
moved the board over UART (settings copied from 0x710000 to 0xff0000 and
read back unchanged over the protocol); with blank otadata the first boot
ran the rescue app, which selected `ota_0` (otadata sequence 1), and Supren
booted from 0xa0000.

Install path, also verified on the board:

- `update-selftest` build: Supren staged its own running image (2,302,496
  bytes) through the upload code, which verified it and wrote `PENDING`;
  the rescue app checked it again, wrote and verified `ota_0`, and booted
  it; Supren then removed the staged files and logged the pass.
- Over the hotspot from a PC: a rev3 image was refused while uploading
  (HTTP 422, nothing staged), and a rev1 image was accepted, installed by
  the rescue app and booted. `/UPDATE` was empty afterwards (checked over
  the protocol).
- Signed updates over the home network (2026-11-25): unsigned, tampered
  (one byte flipped) and rev3 files were refused while uploading (HTTP 422:
  `Unsigned`, `Digest`, `Revision`); the signed rev1 file was installed by
  the rescue app ("signature good"), verified and booted. A first attempt
  overflowed the rescue app's 3.5 KiB main stack in Ed25519 verification
  and crashed on every boot with `PENDING` set; the stack is now 16 KiB and
  the rescue app gives up after 3 attempts (`/UPDATE/TRIES`).
- Ed25519 crate choice: `ed25519-compact` expands to ~800 KiB on riscv32
  (64-bit limb arithmetic); `ed25519-dalek` without default features uses
  its 32-bit backend: Supren +80 KiB, rescue app 378 KiB (26 % free).
- The `update-selftest` build now checks the refusal path: the running
  image is unsigned, so it must not be staged.

Implemented: steps 2–4 with the upload page as the transport (a signed
`.bin` posted to `/upload`), and the checks: chip, revision range, appended
SHA-256, slot size, and an Ed25519 signature (`SPRNSIG1` trailer after the
image, over a domain prefix + the image SHA-256; `p4/rust/update-sign`
signs every build with a key outside the repository; the public key is
compiled into Supren and the rescue app). Secure Boot V2 was ruled out on
this board because it burns eFuses. The companion app (step 1) is not
built yet. Files on SD use 8.3 names: `/UPDATE/KAMENO.BIN`,
`PENDING`, `DONE`, `FAILED`.

1. The Android companion discovers the frame over BLE and requests the
   local Wi-Fi connection. It sends the selected P4 app image directly
   over that connection. BLE can also trigger installation of an image
   already present on SD after local confirmation.
2. Supren streams the image to a temporary file on SD. After the transfer,
   it checks the image length, digest, signature, and target chip revision,
   then records a pending install. A truncated or incompatible upload
   leaves the running firmware untouched.
3. Supren selects the rescue app as the next boot. Rescue opens the staged
   image, validates it again, writes the Supren slot, and verifies the
   written image before selecting it for boot.
4. If power fails during the write, rescue remains bootable and the
   staged file can be retried. Keep the staged image until the updated
   application reports a successful boot. Reverting to an older application
   requires its image on SD or a wired flash.

The first install needs UART to write the new partition table and rescue
app and migrate settings from `0x710000` (`p4/tools/migrate-ota-layout.sh`). The original Elecrow factory
image is the full flash dump in the silicon notes above. It stays off
the board and can be restored over UART before returning the v1.3 unit.

[ESP-IDF OTA guide](https://docs.espressif.com/projects/esp-idf/en/stable/esp32p4/api-reference/system/ota.html)

## Open items

1. **Android companion** (`p4/companion`, Rust on zgui) replaces the
   upload page on phones. Verified (2026-11-25) in the Android emulator and
   on a Pixel 9 against the real frame:
   - BLE discovery: the app finds the frame's beacon
     (`p4/rust/frame-beacon`) and connects to the address it announces.
   - Hotspot: the app joins `Supren-Frame` itself (`WifiNetworkSpecifier`,
     sockets bound to it), gets 10.0.0.2 from the frame and reaches its
     protocol at 10.0.0.1. A VPN that apps cannot bypass (Tailscale, here)
     still carries the app's traffic; the app then says to exclude Supren
     in the VPN or pause it.
   - LAN: connect by address, settings load and write (read back on the
     frame), and a signed firmware file picked in the system file picker
     installed on the frame.
   Still open: sending photos and ROMs from the phone's gallery by hand.
   The app needs zgui branch `supren/android-wifi-ble` pushed (Wi-Fi join,
   BLE scan records, document names and multi-select).
2. **`supren-build` host build in WSL** needs `pkg-config` and
   `libudev-dev` (serialport); the GUI's P4 discovery was type-checked for
   Windows only.
3. Settings and library screens still hand-drawn with embedded-graphics (Later phase 3).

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
