<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# KAMENO PLAN: Waveshare ESP32-P4 7B, pure Rust

Written 2026-12-10. This is the working plan. An agent working through it
ticks off items as they finish (see "How to run this plan").

## Goal

Bring Kameno up on the **Waveshare ESP32-P4-WIFI6-Touch-LCD-7B** (ESP32-P4
chip revision v3) as a **pure-Rust** firmware (esp-hal + Embassy), and get the
basic functions working: both cores, display, touch, settings that persist,
the USB protocol, SD, audio, then the apps (photos, emulators, games).

## How to run this plan

Written so one instruction ("work through PLAN.md") can drive it. The main
session acts as **lead**: it picks tasks, hands them out, checks results and
ticks boxes. It writes code itself only for tasks tagged `[lead]`.

### Loop

1. Take the first unticked task in step order. Skip a task only if it is
   blocked on a `[HUMAN]` task. Keep working on anything else that isn't.
2. Run the task with the tagged model (table below). Give a subagent a
   **self-contained brief**: the task line, the files to read, the
   conventions that apply (MPL header, LF, no `libm`, no new `heapless`),
   and the "done when" check. Subagents start cold, so a precise brief is
   cheaper than letting them explore.
3. Run the task's "done when" check yourself. Don't trust a subagent's
   report on its own. If the check fails, retry once with the failure
   output added to the brief. If it fails again, the lead takes over the
   task (or moves it one tier up).
4. Tick the box. Add any new facts (pins, register quirks, numbers) to
   the doc the task names, not to this file. Commit:
   one commit per finished task, message `P4 7B: <task>`.
5. When a step's milestone passes, tick it and go on to the next step.

### Stop and ask the user when

- every remaining task is `[HUMAN]` or waits on one. Until then, add each
  `[HUMAN]` item to `HUMAN-QUEUE.md` (what to do, what to look for) and
  keep working, so the user handles them all at once.
- a task would write the board's flash before the factory backup (step 0)
  exists and is verified.
- a decision changes this plan's **Decisions** section or the table of
  replacements.
- the same task has failed on the lead too.

### Model tiers

| Tag | Model | Use for |
|---|---|---|
| `[haiku]` | Haiku (via `Agent`, `model: haiku`) | Mechanical work: install tools, download and file reference material, build/flash/monitor and report the key log lines, renames, headers, collecting greps |
| `[sonnet]` | Sonnet (via `Agent`, `model: sonnet`) | Well-specified code from a datasheet or an existing pattern: I2C drivers, storage glue, transports, ports of existing code to the new platform layer, docs from source material |
| `[lead]` | the main session | Unclear or high-risk work: executor and interrupts, DSI bring-up, debugging on hardware, reviewing diffs from the other tiers |
| `[HUMAN]` | the user | Anything that needs hands or eyes on the board, or a choice that belongs to the user |

Ways to keep token use down:
- Subagents return a report of at most ~15 lines: what changed, the check
  result, open questions. No file dumps.
- Filter build and serial output (`tail`, `grep -E 'error|warn|panic|<tag>'`)
  before it enters any context.
- Use `Explore` (or a haiku subagent) to find things in `p4/rust`, and
  read only the excerpts it points to.
- Independent subagent tasks in one step run in parallel.

### Board access

- The board is on USB and `espflash board-info` succeeds. If it doesn't,
  that is a `[HUMAN]` stop ("plug in / press BOOT").
- Always pass the port, or espflash may stop to ask which one (`ttyACM0`
  is a headset). USB-Serial-JTAG:
  `/dev/serial/by-id/usb-Espressif_USB_JTAG_serial_debug_unit_E8:F6:0A:EC:20:6D-if00`.
  The board also has a CH343 UART bridge:
  `/dev/serial/by-id/usb-1a86_USB_Single_Serial_5CF7003781-if00`.
  Use the by-id paths; the `ttyACM` numbers change.
- Flash: `espflash flash --chip esp32p4 --port <JTAG> --flash-mode qio
  --flash-freq 80mhz --partition-table kameno-p4/partitions.csv
  --target-app-partition ota_0 <elf>`.
  QIO 80 MHz matters: espflash's default (DIO 40 MHz) made flash-resident
  code much slower (GBA 24.6 vs 29.8 fps). Logs: `espflash monitor` on the
  CH343 port.
  (the spike's cargo runner). For unattended runs, cap the monitor time
  (`timeout 20 espflash monitor ...`) and grep for the milestone's log line.
- Each firmware prints one line per milestone check, tagged so it can be
  grepped (e.g. `MILESTONE core1 alive`), so most checks need no human.

## Where we start

- `p4/` is the Phase 0 spike (`docs/esp32p4-port-plan.md`). ESP-IDF (C,
  FreeRTOS) owns boot and the drivers. The Rust app is a `no_std` static
  library on top, running the SMP executor fork.
- That spike targets the Elecrow CrowPanel 7" with v1.3 silicon. esp-hal will
  never support v1.3 (esp-hal #3962). v3 silicon removes that blocker.
- The C boundary is already narrow. About 1,500 lines of C sit behind
  `p4/firmware/components/supren_shim/include/supren_board.h`, with Rust
  bindings in `p4/rust/platform-idf/src/board.rs`. Everything above it is
  Rust: `kameno-app`, `frame-ui`, the emulators, protocol and settings.
- `spikes/p4-hello` is an esp-hal 1.2.2 + esp-rtos template (already has
  `esp-bootloader-esp-idf`) that has not run on hardware.
- State on 2026-12-10: no git host remote (only `supren`, fetch only, and
  `usb`, a USB-drive mirror). `espflash` is not installed. `probe-rs` is.

## Decisions

1. **CrowPanel:** branch `crowpanel-idf` keeps the working ESP-IDF build,
   frozen. What happens to it long term is decided later. `main` does not
   need to keep it building.
2. **Wi-Fi/BLE:** not needed for the first milestones. When they come, a
   minimal amount of ESP C library code (for example ESP-Hosted for the
   ESP32-C6) is acceptable to ship it sooner than a pure-Rust port.
3. **Repository:** all of this work happens in this repository (Kameno),
   on `main`.
4. **Names:** renamed from `supren` to `kameno` on 2026-12-19 (crates,
   files, env vars, the staged `KAMENO.BIN`), except the update signature
   domain `supren-p4 update v1`, which frames verify against.
5. **Pure Rust is the target.** No FreeRTOS and no ESP-IDF in the running
   firmware: esp-hal, Embassy and our own code only. C from Espressif
   libraries is allowed only as a stopgap for a driver we can't write yet,
   and each one goes in the "C still in use" table below with a plan to
   remove it. Adding a C dependency that isn't in that table is a stop and
   ask.

## What replaces the C layer

| Part | Pure-Rust status | Plan |
|---|---|---|
| GPIO, UART, I2C, LEDC (backlight), SYSTIMER | In esp-hal | Use directly |
| PSRAM, flash storage | esp-hal; `esp_hal::flash` (unstable) or `esp-bootloader-esp-idf` `FlashRegion` (`esp-storage` is deprecated) | `sequential-storage` unchanged |
| MIPI-DSI display | In esp-hal, partial | Known gaps (RGB666/YUV422, non-burst, APLL clock) don't matter: we need RGB565 burst mode |
| Touch (GT911) | Small I2C driver | Write it (~100 lines) |
| Audio (ES8311 codec + I2S) | I2S with DMA in esp-hal, untested on P4 | Codec over I2C, our driver |
| SD card | SDMMC in esp-hal (1/4/8-bit, DMA, async; P4 HIL test passes). Assumes LDO4 powers SD IO (esp-hal #6572) | Use it. Fallback: SPI-mode SD with `vendor/sdspi` |
| USB protocol link | OTG HS device in esp-hal through `embassy-usb-synopsys-otg` (FIFO mode, no DMA) | Start on the built-in USB-Serial-JTAG (full speed, under ~1 MB/s: fine for settings, slow for ROM and photo upload, which is the reason to move to OTG HS) |
| Wi-Fi/BLE (ESP32-C6) | No Rust version | Later: ESP-Hosted C with a small adapter to run under Embassy, plus an SDIO host driver |
| PPA (2D scale/blit) | esp-hal has scale/rotate/mirror (SRM); no blend or fill | Use SRM for emulator and photo scaling from step 9. Blend/fill later |
| Hardware JPEG | esp-hal: encode only | Own decode driver (`platform-p4/src/jpeg.rs`), software fallback |
| Rescue app, OTA | IDF-based | Later |

## C still in use

| C piece | Where | Why | How it goes away |
|---|---|---|---|
| ROM code | Chip mask ROM | First-stage boot, built into the chip | Never: it is silicon |
| Second-stage bootloader | Prebuilt ESP-IDF bootloader that espflash writes | Loads the app from the partition table. The `esp-bootloader-esp-idf` crate is Rust; it only describes our app to this bootloader | Later: a Rust bootloader, if one supports the P4 or we write one |
| ESP-Hosted (not yet added) | Wi-Fi/BLE through the C6 | Decision 2 | Later: a Rust ESP-Hosted host over our SDIO driver |

The ESP-IDF build in `p4/firmware` and `p4/rust/platform-idf` stays until
`platform-p4` does everything it does, then it is deleted (Later, item 5).

## Steps

Each step ends with a milestone checked on the board. Tasks name their
tier tag and a **done when** check.

### 0. Housekeeping
- [x] Commit the spike work, move the repo to `~/dev/Kameno`, rename to Kameno.
- [x] Freeze the CrowPanel build on `crowpanel-idf`.
- [x] `[HUMAN]` Pick a git host and add it as a remote. Until then the lead
  commits locally and does not push. (GitHub, `origin`, 2026-12.)
- [x] `[haiku]` Install `espflash` (`cargo install espflash --locked`).
  Done when: `espflash --version` is 4.x or newer and lists `esp32p4`.
- [x] `[HUMAN]` Plug the board in over USB.
- [x] `[haiku]` `espflash board-info --chip esp32p4`. Done when: it reports
  chip revision v3.x; flash and PSRAM sizes recorded in
  `docs/waveshare7b-pins.md`. If it reports anything below v3, stop and ask.
- [x] `[haiku]` Back up the full factory flash: `espflash read-flash` of
  the whole chip into `p4-backup/waveshare7b-factory.bin`, read twice.
  Done when: both reads have the same SHA-256, recorded in
  `p4-backup/README.md`. The `.bin` stays out of git (`.gitignore`).
  **No flash writes before this.**

### 1. Board facts
- [x] `[haiku]` Collect into `ref/waveshare7b/`: the BSP component
  `waveshare/esp32_p4_wifi6_touch_lcd_7b` (download, unpack), the
  schematic PDF, the wiki pinout page saved as text. Done when: the files
  are there with a `ref/waveshare7b/SOURCES.md` listing URLs and dates.
- [x] `[sonnet]` Write `docs/waveshare7b-pins.md` from those sources,
  covering:
  - the panel controller, its init sequence, DSI lanes, lane rate and timing
  - backlight control (PWM or an I2C expander)
  - GT911 pins and address
  - ES8311 and ES7210 addresses, I2S pins including MCLK, amp enable
  - SD pins (and whether they go to SDMMC slot 0 pins)
  - the C6's SDIO and enable pins
  - USB ports: which connector is USB-Serial-JTAG, which is OTG HS, any UART bridge

  Each fact cites file and line (BSP) or page (schematic). Community
  configs suggest display reset GPIO33, amp enable GPIO53, I2S MCLK
  GPIO13: confirm or correct them. Done when: every bullet has a cited
  value or "not found".

### 2. First boot
- [x] `[haiku]` Update `spikes/p4-hello` to the current esp-hal,
  esp-rtos and `esp-bootloader-esp-idf` releases. Done when: it builds with
  no warnings.
- [x] `[sonnet]` Make it log from both cores (esp-rtos second-core start)
  plus a 1 s timer tick. Done when: it builds.
- [x] `[haiku]` Flash and monitor for 20 s. Done when: the log shows
  `MILESTONE core0 alive`, `MILESTONE core1 alive` and at least 10 ticks.
  If it fails: `[lead]` debugs.
- [x] `[sonnet]` Check esp-hal's P4 support for SDMMC, I2S, USB OTG,
  MIPI-DSI and PPA/JPEG (source and open issues, not just the docs).
  Done when: `docs/esp-hal-p4-support.md` gives each one a yes/partial/no
  with links, and the table above is updated to match.

**Milestone:** ✅ 2026-12-10: log lines from both cores over the serial link.

### 3. Executor and platform layer (`platform-p4`, replaces `platform-idf`)
- [x] `[lead]` Decide between our SMP executor fork on bare esp-hal and
  esp-rtos (Rust, not FreeRTOS; the spike uses it). **Decided: our fork on
  bare esp-hal.** `kameno-app` tasks move between cores
  (`release_boot_pin`, `new_for_core`) and esp-rtos's embassy executor is
  one per core, so it can't run them. esp-rtos stays only in the spike.
- [x] `[lead]` `__pender` and cross-core wake through esp-hal software
  interrupts (FROM_CPU_INTR2/3: esp-hal keeps 0 and 1 for its own IPC) (in place of FreeRTOS task notifications; like SEV on the
  RP2350).
- [x] `[sonnet]` embassy-time driver on SYSTIMER, esp-hal critical
  section, `mcycle` cycle counter, heap in PSRAM.
- [x] `[sonnet]` Port `sched_probe` (`p4/rust/kameno-app/src/sched_probe.rs`)
  so it runs on `platform-p4`. Done when: it builds and prints its report.
- [x] `[lead]` Keep the module interface of `board.rs` so `kameno-app`
  barely changes. Define the interface, then `[sonnet]` fills in modules.
- [x] `[lead]` Drop the `offload` FreeRTOS thread. Use async DMA drivers,
  or a dedicated executor where blocking can't be avoided.

**Milestone:** `sched_probe` matches or beats the FreeRTOS numbers:
0.3–0.6 % idle overhead per core, wake latency 6 µs same-core, 13 µs cross-core.
✅ 2026-12-10 (`kameno-p4`, bare esp-hal): idle overhead 0.1–0.5 % per core
at ~380/340 sleeps/s, cross-core wake min 6 / avg 6 / max 7 µs. Under full
load two spinners split one per core at ~500 polls/s each, wakes wait
2–4 ms for the current poll (same as FreeRTOS).

### 4. Display, touch, backlight
- [x] `[sonnet]` Backlight (PWM through LEDC or the expander, per
  `docs/waveshare7b-pins.md`). Done when: a brightness sweep runs and
  `[HUMAN]` confirms it in the next batch. (esp-hal has no LEDC driver on
  the P4: `backlight.rs` writes the registers. Sweep runs; visual check queued.
  2026-12-19: the user saw no change: the LEDC bus clock was never on, so
  every write was dropped and the pin stayed at full. Now clocked from
  XTAL; registers read back. ✅ 2026-12-19: the user saw it dim and brighten.)
- [x] `[lead]` Panel init over DSI, RGB565 burst mode, a test pattern from
  one frame buffer in PSRAM. Done when: DSI status registers show no
  errors in the log, then `[HUMAN]` confirms the pattern.
- [x] `[lead]` Page flip on vsync. Measure PSRAM bandwidth with scanout
  running (each 1024×600 RGB565 buffer is ~1.2 MB) and pick two or three
  buffers from the numbers. Record them in `docs/esp-hal-p4-support.md`.
  Measured 2026-12-10: 62 Hz vsync, flips never late. PSRAM with scanout
  running: fill 69 MB/s, copy 50 MB/s, 4 MB sequential read 74 MB/s,
  32 KB fill 266 MB/s. CPU at 399 MHz. **Two buffers for now**; PSRAM
  is the bottleneck (see the next task).
- [x] `[sonnet]` GT911 driver (I2C, polled: INT isn't wired to a GPIO;
  reset GPIO23; mirror x and y). Done when:
  touch points are logged while the user touches the screen (`[HUMAN]`).
- [x] `[lead]` PSRAM throughput. **Not an esp-hal problem:** the CrowPanel
  under ESP-IDF measured the same (CPU full-screen fill 18 ms, PSRAM copy
  27 ms; `docs/esp32p4-port-plan.md`), and we're slightly faster (17 / 24 ms,
  PSRAM now 250 MHz). The CPU reaches PSRAM through the cache one line at a
  time and waits for each miss, so CPU loops are latency-bound, far below the
  ~1 GB/s bus. Fix as on the CrowPanel: bulk pixel work goes to DMA and PPA
  (next task).
- [x] `[sonnet]` Hardware copies and fills in `platform-p4`: `dma.rs`
  (`DmaCopier`, `RectCopier`) on esp-hal's AXI-GDMA `Mem2Mem` (async), and
  `FrameBuffer` blits/scaling on the PPA SRM engine (`esp_hal::ppa`). esp-hal
  has no PPA fill: fill large areas by DMA, with every descriptor pointing at
  one pre-filled source block. Benchmark on the board against the CPU
  numbers above and the CrowPanel's (PPA fill 3.6 ms, DMA copy 8.9 ms).
  Done when: full-screen fill and copy each under 10 ms with scanout running.
  ✅ 2026-12-10: fill 6.4 ms, copy 7.2 ms (AXI-GDMA, 128 B bursts), SRM
  scale 256x240 to 640x600 3.9 ms, scanout running. CPU fallback for small
  or odd-sized work; `dma::STATS` counts which path ran.

**Milestone:** `[HUMAN]` the `frame-ui` settings screen works by touch.

### 5. Storage and settings
- [x] `[sonnet]` Partition table with a storage partition. Flash it with
  `espflash --partition-table`. Done when: `espflash partition-table` shows it.
- [x] `[sonnet]` `sequential-storage` on that partition through
  `esp_hal::flash` or `FlashRegion` (not the deprecated `esp-storage`). Done when: a boot counter increments across resets
  (agent resets with `espflash reset`).

**Milestone:** a setting survives a reboot (checked from the log).
✅ 2026-12-10: `slide_seconds=17` set over the protocol, read back as 17
after a reset. Partition subtype is `undefined` (espflash rejects 0x40).

### 6. USB protocol
- [x] `[sonnet]` Protocol over USB-Serial-JTAG (the "USB" Type-C). Logs
  and panics move to UART0 (the CH343 Type-C,
  `/dev/serial/by-id/usb-1a86_USB_Single_Serial_5CF7003781-if00`) so the
  two don't mix; flashing stays on USB-Serial-JTAG. The Type-A port is
  OTG host (gamepads later), so there is no device-side OTG HS link.

**Milestone:** `p4/tools/protocol_ping.py` succeeds; `[HUMAN]` `supren-gui`
loads settings.
✅ 2026-12-10 (script part): ping, settings get/set, `ls /ROMS`, `start`
all work. Known: the first request after a boot sometimes gets no reply.

### 7. SD card
- [x] `[sonnet]` esp-hal SDMMC, 4-bit (check SD power against the pin
  table first: esp-hal assumes LDO4). SPI mode with `sdspi` only if it fails. The `embedded-fatfs` stack stays the same.

**Milestone:** the log lists `/PHOTOS` and `/ROMS` (`[HUMAN]` puts a card
in with those folders).
✅ 2026-12-10: 4-bit at 40 MHz, raw read 14.1 MB/s (ESP-IDF build: 2.2 MB/s,
1-bit), FAT mounted, root lists PHOTOS, ROMS, UPDATE. esp-hal 1.3.0 bug
worked around in `sd.rs`: its 4-descriptor IDMAC ring refill reads OWN bits
through the L2 cache without invalidating, so transfers over 16 KiB fail;
we split transfers to fit the ring. Worth an upstream issue.

### 8. Audio
- [x] `[sonnet]` ES8311 setup over I2C, I2S playback, amp enable.
  Done when: the codec's ID registers read back right and I2S DMA runs
  with no underruns logged.

**Milestone:** `[HUMAN]` the boot chime plays.
✅ 2026-12-10 (log part): `ES8311 id 8311`, chime runs in real time (644 ms),
GBC 59.98 fps with 0 underruns. esp-hal's `DmaTxStreamBuf` halts at its
null list end if a descriptor is linked after the DMA fetched it; `audio.rs`
restarts the stream when TX goes idle. Listening check queued for the human.

### 9. Apps
- [x] `[sonnet]` Game Boy and NES, scaled with the PPA (esp-hal SRM).
  ✅ 2026-12-10: GBC (Pokemon Crystal) 59.98 fps, NES (SMB3) 59.97 fps,
  worst frame 15.6 ms. NES needed: line jobs built in place in a ring
  (no channel copies), SRM awaited instead of spun.
- [x] `[sonnet]` GBA and PICO-8 (interpreters first; the GBA JIT is Later).
  ✅ 2026-12-10: PICO-8 Celeste 30 fps (its rate), worst frame 6.1 ms. GBA
  Emerald 29.8 fps, emulation 33 ms/frame, same as the ESP-IDF interpreter
  (30-33 ms); full speed needs the translator (`gba-jit`, Later).
- [x] `[sonnet]` Photos with software JPEG decode (PNG already works).
  ✅ 2026-12-10: zune-jpeg; 7 JPEGs found in /PHOTOS, a 1024x600 test card
  decodes in ~1.05 s. `[HUMAN]` look check queued.
- [x] `[sonnet]` Emulator benchmark mode: a build feature that boots each
  emulator straight into a ROM from `/ROMS` (or a test ROM built in, as
  `gba-probe` does) with scripted input (`benchmark_buttons`), runs 60 s,
  and logs `BENCH <emu> fps <x> worst_frame_us <y> audio_underruns <z>`.
  Uses the heartbeat's existing game fps / worst-frame counters.
  ✅ 2026-12-10: `--features bench` (largest ROM of each kind, Start/A
  pulses). Combine with `pc-profile` to profile gameplay.
- [ ] `[lead]` Full speed on every emulator, with sound on and the display
  scaling running. Targets: Game Boy 59.7 fps, NES 60.1 fps, GBA 59.7 fps,
  PICO-8 at its game's rate (30 or 60 fps); worst frame under the budget
  (16.7 ms, or 33.3 ms at 30 fps) for at least 99 % of frames; zero audio
  underruns. Record the numbers here and compare with the ESP-IDF build's
  (`docs/p4-emulator-expansion.md`, `docs/esp32p4-port-plan.md`). If one
  misses, profile it (`pc-profile`) before moving on; PSRAM throughput
  (step 4 task) is the first suspect.
  2026-12-10 BENCH (QIO 80 MHz flash, sound on, 60 s gameplay each, 10 s
  warm-up): NES SMB3 60.00 fps, GBC Crystal 59.98, PICO-8 Celeste 30.00,
  all 100 % of frames in budget; GBA Emerald 28.31; 0 underruns. GB, NES
  and PICO-8 meet the target. GBA needs the translator and renderer work
  (user decision queued in HUMAN-QUEUE.md).
  The slideshow now serves waiting card requests before each photo
  decode, so a new game waits at most one decode (~1.5 s) for its save.
  GBA translator (2026-12-10): works and is on by default. The faults
  were cache sync: the cores share the cache operation registers (esp-hal
  locks them privately), and fence.i does not clear the P4 L1 I-cache.
  Fixed via vendored esp-hal + `kameno_sync_code`. Translation capped at
  4 ms/frame. Emerald: emulation 15-16 ms/frame (CrowPanel 13.4), ~60 fps
  emulated, audio clean outside scene loads (BIOS decompression and big
  DMA frames still take 55-90 ms: short gaps at transitions).
  GBA renderer is now the limit, as on the CrowPanel: 15-20 ms/frame, so
  ~half the frames are not drawn. It is instruction-bound (5.1 M
  instructions, 8.2 M cycles per frame; IPC ~0.6): running it from RAM
  changed nothing (tried, reverted).
  2026-12-10 later: Emerald copied to the PC over USB (new FileRead
  protocol message, `protocol_ping.py download`); host frame hashes guard
  renderer changes. Found the real loss: the display task spun on the PPA
  (~5.6 ms/frame) on the renderer's core, and a renderer just over 16.7 ms
  missed every other hand-off. Now: PPA scales awaited, two renderers
  take turns, front-to-back text backgrounds, paired RGB565 conversion
  and controls blend. Emerald overworld: 39-47 of 300 frames not drawn
  (was 100-140), ~52 fps drawn (default build: 11-37 of 300, ~55-58
  fps); renderer 16-17 ms per frame of which text
  backgrounds ~2.4 M instructions. Next: the text pixel loop, or a
  hardware blend for the controls overlay.
  2026-12-10 night: controls blend moved to the PPA blend engine (~0.6 ms
  a frame, was ~2.2 ms on the CPU); margins rewritten only where a press
  changed them; renderer: straight loop for full tile rows, partial
  object-buffer clear, no divide per affine object pixel, and the
  priority-only painter now takes uniform-window lines and effects on
  objects. Host checks: `headless --bench-play` follows the board's
  scripted play; hashes identical over 9000 frames; a random-line test
  compares the fast painter with the general one. BENCH (scripted play):
  GBA renderer 12.9-13.8 ms drawing, 4-15 of 300 frames not drawn (was
  54-125); GBA 48.7 fps, 49.7 % in budget, ~1060 underruns: emulation on
  core 0 now limits it (16.4-17.8 ms a frame, IPC ~0.32). NES 59.8,
  GBC 60.05, PICO-8 30.00, all 100 % in budget.
  Later the same night: the ROM's mem* and 64-bit divides are slow and
  were hot (this chip's ROM differs from espflash's rev300 ELF: memcpy
  0x4fc1a42c, memmove 0x4fc1a4ea, memset 0x4fc1a558, __udivdi3
  0x4fc159c8). Fixed: JIT register copies, idle-loop snapshots, line
  register copies, timer prescaler divides; timer counter reads no
  longer advance all timers (Emerald's intro polls them: 39.6 -> 23.8 ms
  a frame); SWAR color blend. BENCH: GBA 56.2-56.4 fps, 70-74 % in
  budget, 480-730 underruns (run-to-run spread +-150); renderer 12.2-12.5
  ms, 3-11 frames of 300 not drawn. What is left: both cores are full in
  the speech scene (emulation ~15.3-16.3 ms a frame against 16.7; the
  renderer and display run on core 0 too when core 1 is busy, and
  reserving core 0 for the emulator starved core 1 into an allocation
  failure). Scene loads interpret 50-100 k guest instructions at ~1 us
  each (80-120 ms frames). Tried without gain: a 12 ms translation budget,
  32-bit idle-loop divides.
  2026-12-11: GBA fewer stops and less work per frame. Frames that cannot
  look different (no video memory, palette, OAM or line register change)
  are not drawn: 65-85 % of Emerald frames, so both cores now idle ~50 %.
  Quiet line starts and sound-timer overflows that ask for no FIFO
  refill are no longer events (applied late, in order): batches 765 ->
  255 a frame. DMA runs on between events; untranslated straight runs
  skip the block lookup. Emerald pictures unchanged on the host. BENCH:
  GBA 57.4 fps, 96.4 % in budget, 75 underruns; emulation ~10 ms a frame.
  What is left: frames that translate (scene loads). A cold translator is
  2-6x slower than a warm one (code and data fetched from PSRAM through
  a contended L2: 20-130 k cycles a block); linking it into internal RAM
  helped only ~1 point and took 45 KB of core 0's stack, of which 52 KB
  is used. Scene loads still interpret 50-100 k instructions (step
  ~320-650 cycles) and clear VRAM with 49 k halfword DMA units (~60 ms).
  Tried without gain: per-frame translation budget from the previous
  frame's slack (starved translation: 46 % in budget).
  Later: the translator gets three times its budget in frames already
  slow (worst frame 101 -> 84 ms). Emerald's title and intro poll timer
  3 (up to 5,600 reads a frame, loop at 0x082e6dcc): a counter read twice
  with the same value no longer ends an idle-loop skip but bounds it at
  the next count, so the loop sleeps until then (302 reads a frame).
  Frame logs identical on the host (JIT and interpreter). BENCH: GBA
  59.45 fps, 98.5 % in budget, 39 underruns, worst 83 ms.
  DMA between work RAM and work RAM or VRAM runs in bulk up to the next
  event (same results, cycles included): scene-load VRAM clears 20 M ->
  9 M cycles. Still ~165 cycles a halfword: the core averages ~2.3
  cycles an instruction on emulator code (L1 data cache checked: 64 KB,
  on, not bypassed). BENCH: GBA 59.5 fps, 98.7 % in budget, 36
  underruns, worst 59 ms.
  The logger printed each line at once (115200 baud, in a critical
  section): the emulators' 5 s statistics (~900 bytes) stalled their core
  ~75 ms, one audio gap every window. Lines now wait in a 4 KB buffer that
  the UART FIFO takes as it has room (a 5 ms drain task; a full buffer
  waits, a panic flushes first). Steady GBA windows: 0 gaps. BENCH: GBA
  59.64 fps, 98.7 % in budget, 21 underruns (left: scene loads).
  DMA fills of VRAM (a fixed source, ~50 k units per scene load) compare
  and write a 1 KB page at a time: ~20 ms -> well under 1 ms.
  Translation budget 2.5 ms a frame (was 4), 8x in slow frames (was 3x):
  most frames over budget were 13 ms of emulation plus 4 ms of
  translation. BENCH: GBA 59.69 fps, 99.0 % in budget, 15 underruns,
  worst 59 ms (same build with the old budget: 98.6 %, 21).
  Underruns left are all scene loads (frames of 30-60 ms; the ring holds
  58 ms; a stall restarts with half the ring, so slow frames in a row
  stall again). Tried: restarting with 3/4 of the ring (9 underruns but
  59.48 fps and GBC worse; reverted). Open: deeper ring (latency) vs
  translating on the idle core vs accepting; asked in HUMAN-QUEUE.md.
  PICO-8 Celeste 400 m (jumped there with `KAMENO_PICO8_EXEC`): slowdown
  and crackle came from the PPA refusing a 608 px picture (19/16 scale
  overhangs), so every frame was scaled on the CPU. Now 18/16 (576 px):
  29.9-30 fps.
  2026-12-11 (user chose "translate on the idle core"): ROM code put off
  by the translation budget is translated by a worker task on whichever
  core is free; slow frames interpret 5-8k instructions instead of ~25k.
  The translator (2.5-3x faster) and 56 KiB of the interpreter (machine,
  bus, Thumb, shared CPU paths) run from internal RAM; the 49 KiB session
  region moved to the boot loader's RAM to make room (core stacks 72 KiB
  each: 60 KiB for core 1 overflowed when Pico-8 started). Underruns no
  longer pop: a nearly dry ring is topped up with a 2 ms fade to silence
  (I2S stops its clocks when it runs dry; the codec popped). Game Boy at
  an exact 4x by DMA (the PPA always filters, so it looked soft). Steady
  GBA profile: each core ~45 % idle; JIT code ~38 % of emulation time and
  touches ~150 KiB of code a frame (L1 I-cache 16 KiB), so the JIT now
  emits RVC (35 % of executed instructions are 16-bit; t0/t1 moved to
  x14/x15) and Zba/Zbb/Zbs/Zcb: 2.4-4 % less time per guest instruction.
  BENCH: GBA 59.68 fps, 99.2 % in budget, 4-9 underruns (fades, quiet),
  worst 46-85 ms; NES/GBC/PICO-8 100 %, 0-2 underruns.
  Later 2026-12-11: the pop persisted because esp-hal's stream buffer
  let the DMA stop (and restart, stopping the I2S clocks) at GBA scene
  loads. The audio DMA now loops over a 9-descriptor ring; the writer
  follows the current descriptor (`OUT_DSCR_BF0`) and `keep_fed` writes a
  fade to silence ahead of it. GBA: 0-2 catch-ups (no restarts), 2-5
  underruns. (A SYSTIMER alarm interrupt for the top-up hung the board
  within minutes, cause unknown: it stays a task.) Worker installs cost
  ~40 us a block; batching publishes did not change that.
  2026-12-11, final: the BENCH GBA input was made repeatable (frame-based
  only). On that path: NES 59.89 fps, GBC 60.06, PICO-8 29.99 (all 100 %
  in budget, 0 underruns); GBA 59.42-59.56 fps, 98.6-98.9 %, 3-8
  underruns, all during scene loads (slow frames: 40 ms translating,
  6-11 ms installing, ~25 ms running new code). Tried without gain:
  slow-frame factor 32, shared exit stubs, hotness threshold, skipping
  drawing while behind; a 120 ms audio buffer gives 3 underruns.
  **Blocked on `[HUMAN]`:** accept these GBA numbers (tick), or take the
  120 ms buffer, or fund a redesign (see HUMAN-QUEUE.md).

**Milestone:** every emulator at full speed per the log (`BENCH` lines),
then `[HUMAN]` plays each for a minute: smooth, sound in sync, input
responsive. Basic functionality done.

### 10. Camera

Dropped (2026-12-19): no camera on the frame.

### 11. Updates from a phone

Goal: a CI build reaches the frame without a PC. CI
(`.github/workflows/ci.yml`) already publishes a `build-N` prerelease per
push to `main`, with `kameno-update.bin` signed by the key in the
`KAMENO_UPDATE_KEY` secret (private copy: `~/.config/kameno/p4-update.key`;
public half in `app-image/src/update_key.rs`). The app side (upload,
`app_image::Verifier`, staging in `/UPDATE`, `update::after_boot`) is
kameno-app and already runs on `main`; the platform hooks in
`platform-p4/src/ota.rs` are stubs, and there is no Rust rescue app yet.
Design as the IDF build (`docs/esp32p4-port-plan.md`, "Wireless firmware
updates"): a rescue app in the factory slot installs `/UPDATE/KAMENO.BIN`
into `ota_0`.

- [x] `[lead]` Flash layout: factory = rescue (1 MiB at `0x10000`),
  otadata at `0x110000`, `storage` stays at `0x810000` so settings survive,
  `ota_0` 8 MiB at `0x820000`. The cargo runner flashes Kameno to `ota_0`
  (espflash `--target-app-partition`). Done when: the board boots Kameno
  from `ota_0` with its settings intact.
- [x] `[sonnet]` `platform-p4/src/ota.rs`: `update_capacity` (size of
  `ota_0` from the partition table, `esp-bootloader-esp-idf`),
  `read_running`, `restart_into_rescue` (otadata selects factory, then
  reset). Done when: the `update-selftest` build stages itself and restarts.
- [x] `[lead]` `kameno-rescue`: esp-hal binary for the factory slot, porting
  `supren-rescue` off IDF/newlib (SD through `platform-p4` `sd`, FAT,
  `app_image::Verifier`, flash write and otadata through
  `esp-bootloader-esp-idf`, slot SHA-256 check, then select `ota_0`). Done
  when: a CI release's `kameno-update.bin` staged on SD installs, `PENDING`
  becomes `DONE`, and Kameno logs that the installed firmware booted.

✅ 2026-12-17: one-time move with `espflash flash --partition-table
kameno-p4/partitions.csv --target-app-partition factory --erase-parts
otadata` (rescue), then `cargo run`/espflash to `ota_0`; settings kept
(backup in `~/kameno-settings-backup-2026-12-17.bin`). A signed build sent
with `protocol_ping.py PORT upload kameno-update.bin` over USB: staged,
rescue installed and verified it in ~14 s, Kameno booted and removed the
staged file. An unsigned image is refused at upload ("Unsigned"). The
flash driver is shared between settings and OTA (`storage::with_flash`,
a spin flag, not a critical section). Rescue is 335 KiB of its 1 MiB.
- [x] `[sonnet]` Phone upload over USB-C OTG to the board's USB port: the
  kameno-app upload request over the USB-Serial-JTAG protocol link, plus an
  Android sender (small app, or a web page if Android Chrome's Web Serial
  or WebUSB reaches USB-Serial-JTAG: check first). Done when: a phone sends
  a release file and the frame installs it.

  Written 2026-12-17: `p4/updater/index.html`, deployed by CI to
  <https://quick-flash.github.io/Kameno/> with the newest signed build
  (release downloads send no CORS headers, so the file sits next to the
  page). WebUSB on Android (Chrome has no wired Web Serial there), Web
  Serial on desktop. Its frames match `protocol_ping.py` byte for byte.

  ✅ 2026-12-17 (PC part): the page's own script, run under Node with
  node-usb's WebUSB API (the API Android Chrome has), installed builds
  over USB 6 times in a row, ~9-16 s per upload. Two bugs found on the
  way: the page let the frame's replies wait while it wrote (the frame
  drops replies after 50 ms unread), so it now keeps a read in flight;
  and the frame crashed (store access fault on the USB FIFO register,
  core 1) when a read and a write hit the FIFO from both cores at once,
  so `platform-p4/src/usb.rs` now does every FIFO access under one lock
  and polls instead of using esp-hal's interrupt futures. The phone
  itself is the milestone below.

**Milestone:** `[HUMAN]` open <https://quick-flash.github.io/Kameno/> in
Chrome on an Android phone connected to the frame's USB port, tap Update
frame: the frame installs the newest build (HUMAN-QUEUE.md). Updates over
Wi-Fi moved to Later 3, which they need.

### 12. Updates over Wi-Fi

The C6 already runs ESP-Hosted-MCU slave firmware (no version TLV, so an
old one; SDIO checksums off). Instead of porting the C host, a small Rust
host speaks its SDIO transport and RPC directly.

- [x] SDIO link to the C6 (`platform-p4/src/hosted.rs`): CHIP_PU reset on
  GPIO54, slot 1 (CLK 18, CMD 19, D0-D3 14-17) at 40 MHz on the SDMMC
  controller the SD card shares, boot event parsed.
  ✅ 2026-12-18: card init, boot event (chip 0x0d = C6), RPC ready.
- [x] Wi-Fi station over RPC (`platform-p4/src/wifi.rs`): init, mode,
  start, MAC, scan, connect, connect/disconnect events.
  ✅ 2026-12-18: 18 networks scanned; a wrong password gives reason 15
  and the probe retries.
- [x] TCP/IP (`platform-p4/src/net.rs`): smoltcp with DHCP behind one
  critical section (tasks use sockets from either core), behind the
  existing `TcpListener`/`TcpStream` API, so the protocol (port 5155) and
  the upload page (port 80) run unchanged.
- [x] Join the home network (credentials at build time for now:
  `KAMENO_WIFI_SSID`, `KAMENO_WIFI_PASSWORD`), get a lease.
  ✅ 2026-12-18: associated in ~3 s, DHCP lease ~8 s later.
- [x] From the PC: `protocol_ping.py tcp:<IP> upload kameno-update.bin`
  stages the signed build; the frame installs it and boots it.
  ✅ 2026-12-18: 2.7 MB in 62 s (44 KiB/s), rescue installed and
  verified it in 15 s, Kameno booted and rejoined. ICMP ping gets no
  reply (TCP is fine).
- [x] Throughput and stalls. ✅ 2026-12-19: the C6 queues packets back to
  back, so the link reads its whole queue (up to 8 KiB per CMD53) and
  splits it; interrupts are cleared before PACKET_LEN is re-read; the
  esp-hal SDMMC driver no longer read-modify-writes `intmask` from the
  card-interrupt waiter (it raced the SD card's transfer on the other
  core and hung both: the "dropped off Wi-Fi" after 14 h); 64 KiB TCP
  receive window. HTTP upload of the 2.7 MB build: 3.4-8 s (was 21 s),
  10 of 10 in a row; `protocol_ping.py` over TCP: 15 s (was 62 s; TCP
  now NODELAY, 64 chunks in flight). Left: a rare `bad header` drop (the
  4-byte-rounded last read; TCP resends).
- [x] Link recovery: 3 link errors in a row, a pump stuck 5 s, or a boot
  event from a C6 that restarted on its own resets the C6 and brings back
  the station (rejoins) or the access point (same address and sockets).
  ✅ 2026-12-19: a C6 reset injected at 60 s: station back on the same
  address in ~18 s and uploads fine; access point back, lease and a
  4.4 s upload.
- [x] Companion "Update frame": the frame reports its CI build number
  (`KAMENO_BUILD`) in Hello; the app downloads `build.json` and the
  newest signed build from Pages at start (cached, for the hotspot where
  there is no internet), shows the frame's build against it, sends it and
  waits for the frame to come back on it. zgui branch
  `supren/android-wifi-ble` recreated (Wi-Fi join, BLE manufacturer data,
  multi-file picker); the app repeats zgui's `[patch]` of
  `accesskit_android` (without it the app aborted when the frame went
  away mid-update).
  ✅ 2026-12-19: Android emulator, local site, frame on home Wi-Fi: "frame
  runs build 901; build 902 is ready" → Install → sent in 6.0 s, rescue
  installed it, app showed "Updated the frame to build 902".
- [x] The frame's own network (access point) when it knows no home
  network: AP mode over RPC, AP interface frames, a small DHCP server
  (`net.rs`), `Kameno` / `kameno-photos` at 192.168.4.1.
  ✅ 2026-12-19: the PC joined, got 192.168.4.2, opened the page and
  uploaded the signed build in 4.2 s; it installed. No DNS server yet,
  so phones need the address typed (no captive-portal pop-up).
- [ ] Credentials set from the frame or the companion app instead of the
  build.
- [ ] BLE (HCI over the same link), for the phone app.

**Milestone:** a signed build sent over Wi-Fi from the PC installs itself.
✅ 2026-12-18. The phone app (tested first in an Android emulator) comes after.

### 13. Music

MP3s in `/MUSIC` play while no game is on screen (photos, menus, a paused
game). Decoder: `nanomp3-core` (no_std, no allocation, no libm).

- [x] Player (`music.rs`): a reader task lists `/MUSIC` (new `Tracks` card
  request) and keeps a 128 KiB ring of the track filled with `read_into`;
  the emulator task decodes from it while it waits for a game and drops
  it when one starts (the position is kept). All buffers in PSRAM,
  allocated once. Any rate, mono or stereo; global volume applies.
  ✅ 2026-12-19: 44.1 kHz stereo, 22.05 kHz mono and 48 kHz tracks each
  played their exact length and moved on; a Game Boy ROM uploaded
  mid-track took the speaker back at its rate (53.6 fps); stack peaks
  core 0 38.6K/55.8K, core 1 38.2K/73.7K.
- [x] `.mp3` uploads from the web page go to `/MUSIC` and rescan the list.
- [x] Companion app: send MP3s (a Music section next to Games); list and
  delete them too.
- [x] SD driver: PSRAM buffers need 128-byte alignment for 32-block reads
  (64 overran the DMA ring and the card timed out until reset).
- [x] Photo screen: a tap shows music controls along the top (previous,
  play/pause, next, track name) and volume and brightness sliders on the right;
  they hide after 8 s or on another tap (`frame_ui::screens::overlay`).
- [ ] [HUMAN] Tap test on the board: controls, slider, auto-hide.

### 14. Home screen, restyle, score keeper

- [x] Shared top bar with a round back button (`widgets::top_bar`); Settings,
  Games and Status use it. Gradients are dithered (no banding).
- [x] Home (`screens::home`): Photos, Games, Scores and Settings tiles and a
  music card. A long press on a photo, the photo overlay's house button,
  the game menu's "Home" pill and every back button lead here.
- [x] Scores (`screens::scores`): a setup screen first (2-8 players, add and
  remove, names from an on-screen keyboard, turn timer), then +/- by 1, 5
  or 10, rounds table, undo (64 steps), turn timer counting up or down from
  30 s, 1 or 2 min, new game on a second tap (keeps the players). Kept in
  PSRAM, lost at power-off.
- [x] Scores: custom turn time (15 s steps up to 30 min, besides the
  presets); the rounds table pages back through every round, and tapping a
  score opens a number pad to set it (undo covers it).
- [x] Scores: a set number of rounds (1-40, or open-ended): the table lays
  out every round to fill in, the game starts on it, and "Next round" stops
  at the last; the leader's total shows in their colour.
- [x] [HUMAN] Try Home and Scores on the board. ✅ 2026-12-19 "works well".

### 15. Low battery

The cell on J4 reaches GPIO20 (ADC1 channel 4) through a 200K/100K divider
(R92/R93). The charger's STAT only drives its LED, so charging isn't
visible. With no cell it reads the charger's output (~4.19 V), so a frame
on USB alone never sleeps; under 2.5 V counts as no reading.

- [x] `platform::battery`: averaged, curve-calibrated reading; 4188 mV on USB.
- [x] Home shows the level, and "Battery low" under 3.45 V.
- [x] Under 3.2 V for three readings 10 s apart: a "Battery low" screen, then
  backlight, LCD, touch, amp and C6 held off, codec powered down, SD power
  cut, and deep sleep. It wakes every 5 min and sleeps again unless the cell
  is over 3.5 V (3.3 V at a cold boot). Costs 5.4 KB of internal RAM for the
  sleep entry code. Board-tested with a forced flat reading
  (`KAMENO_TEST_BATTERY_OFF=1`): ✅ 2026-12-19 screen dark while asleep,
  woke after 5 min, touch, codec and Wi-Fi back.
  - Backlight off is BL_CTRL **high** (it feeds the LED boost's feedback;
    the AP3032's EN is tied on).
  - Chip v3 keeps pad holds in `LP_SYS.pad_rtc_hold_ctrl0/1`; esp-hal's
    `set_pad_hold` writes the v1 HP_SYS registers, which deep sleep powers
    off. PMU "hold all HP pads" froze the boot pads: no wake.
  - Not switchable: the charger LED, the 5 V boost, the panel rails. A true
    off needs a latching power switch (hardware).
- [ ] [HUMAN] With a battery: check the level reads sensibly and drops as it runs.

### 16. Batch of 2026-12-19: big photos, Wi-Fi setup, recipes, cleanup

- [x] Big photos: over the JPEG engine's 12.6 MP limit they decode in
      software at 1/2, 1/4 or 1/8 size (`scaled-jpeg`, reduced IDCT),
      the largest that still covers the screen. 5152x3864 at 1/4: ~4.5 s.
- [x] Wi-Fi from the app or the upload page (`POST /wifi`, saved in flash);
      build-time credentials only as a development default. No address in
      45 s: restart as the access point; nobody there in 10 min: retry.
      A restart from core 1 goes through the RTC watchdog (esp-hal's reset
      stalls core 1 first on the P4, so core 1 could not restart).
- [x] esp-println unused-dependency warning.
- [x] Core-0 stack: the game list moved to PSRAM; 60 KiB again (was 49 KiB).
- [x] Recipes: `.txt` files in `/RECIPES` (app tab, upload page); list,
      ingredients beside one step at a time, a timer from a step's time.
- [x] Deleted the ESP-IDF build (`p4/firmware`, `p4/rescue`, `build.sh`,
      `env.sh`, `platform-idf`, `supren-rescue`); it stays on `crowpanel-idf`.
- [x] Pruned the inherited RP2350 radio code; renamed the `supren` crates
      and names to `kameno` (the rescue app must match: `KAMENO.BIN`).
- [x] Photo name and number only with the tap controls.
- [x] Screen turned 180 degrees for the case, in software (2026-12-20). Two
      of three 7B panels ignore MADCTL (and every DCS command), so none is
      sent: `FrameBuffer` drawing methods and `Canvas::turned` store the
      picture turned, photos are fitted with two more quarter turns, game
      frames are scaled turned on the PPA. Touch uses raw coordinates (the
      BSP mirror undone). Screen and touch confirmed on the original board.
- [ ] `[lead]` Later: why two of the three 7B panels (e8:f6:0a:ec:22:62,
      e8:f6:0a:ec:20:68) take no DCS command over DSI. MADCTL, INVON (0x21)
      and even sleep out change nothing, and every DCS read returns zeros;
      the original board (…20:6d) took MADCTL. Same EK79007 and factory
      firmware on all. Clearing esp-hal's `ack_rqst_en` removed an LP1
      contention error (INT_ST0 bit 20) but not the problem. Ideas: run
      Waveshare's factory image (backups in `p4-backup/`) and see if its
      `esp_lcd_panel_mirror` works there; compare the DSI host setup with
      ESP-IDF's (LP command timing, escape clock).
- [ ] [HUMAN] Check on each board: photos (swipe both ways), Home, Music,
      recipes, scores, and a game with on-screen controls (NES, GB, GBA,
      PICO-8); taps land where touched.
- [x] Cooking (2026-12-20): tick off ingredients and steps (Done, step
      dots, Back/Next); servings Half to x4 (amounts scaled); up to three
      timers from the steps or set with -/+, running while you move on,
      beeping two minutes over the music and opening the recipe from Home
      or Photos; Start over; leaving keeps your place.
- [x] Writing recipes: on the frame (New recipe, Change: lines and an
      on-screen keyboard; rename, delete) and in the app (Recipes tab:
      New recipe, Change, via `GET /recipe?name=`).
- [ ] [HUMAN] Recipes on the board: open one, tick, run two timers (hear
      the beep), Back/Next, Half/Double; write one on the frame; change one
      in the app.
- [ ] [HUMAN] Install the new app: Settings, "Frame Wi-Fi"; Recipes tab.

### 17. Playlists and albums (2026-12-20)

- [x] Playlists: folders in `/MUSIC` (MP3s directly in `/MUSIC` are one
      too, "Music", first); albums: folders in `/PHOTOS` likewise. Up to 16,
      by name.
- [x] Switch: Playlist and Album buttons on the photo controls, a Playlist
      button on Home's music card (shown when there are two or more); a tap
      goes to the next. A new playlist starts playing from its first track.
- [x] Upload into one: `POST /upload?name=...&folder=...` (photos and MP3s
      only; the folder is made if new); the upload page has the field,
      `frame-cli send <file> [folder]`. Names may now hold `'`, `,`, `!`.
- [x] The built-in test cards are no longer written to `/PHOTOS`.
- [x] Card content: Christmas playlist (25 songs), Nature album (18 photos,
      Wikimedia Commons featured pictures, 1024x600), 7 more recipes; the
      test tones and old photos removed.
- [x] Music screen (`screens::music`): the playlist's songs, 6 a page,
      tap one to play it; Shuffle (a shuffled order of the playlist, so
      Previous goes back through it), the next playlist, and the player.
      Opened by tapping Home's music card or "All songs" on the photo controls.
- [ ] Companion app: choose the album or playlist when sending.
- [x] Remember the chosen playlist, album and shuffle across restarts
      (`PlayerSettings`, its own settings entry so `HardwareSettings`' saved
      values still load). ✅ 2026-12-20 the playlist saved and read back
      over the protocol; slide time kept.
- [x] Temples album: 18 LDS temple photos (Wikimedia Commons; credits in
      `~/Pictures/Kameno Temples/CREDITS.txt` on the dev machine).
- [ ] [HUMAN] On the board: switch playlists and albums from the photo
      controls and Home; the Music screen: pick a song, page, shuffle;
      restart and check the playlist, album and shuffle come back.

### Later, roughly by value
1. PPA blend/fill (register level); GBA JIT.
2. ~~Hardware JPEG decode driver.~~ Done 2026-12-10: ~65 ms per 2 MP photo
   (software ~1.5 s); progressive/grayscale still go to software.
3. Wi-Fi/BLE: Wi-Fi is now step 12 (a Rust ESP-Hosted host). Brings
   back wireless upload, the companion app, BLE gamepads and OTA. Then
   updates without a cable: the updater page or a phone app checks GitHub
   releases (as Roamlog's `src/updates.rs`) and sends the file to the frame
   over the LAN with the same upload request, so the frame needs no TLS;
   the frame checking GitHub itself (HTTPS on the device) comes after.
4. ~~Rescue app and OTA in Rust.~~ Now step 11.
5. ~~Delete `p4/firmware` and `platform-idf`.~~ Done (step 16); the
   radio code and renames remain there.
6. Replace the C in the "C still in use" table (ESP-Hosted, then the
   bootloader).
7. Port the no-panic prover to RISC-V so it covers the whole firmware.
8. New apps: ~~recipe helper~~ (step 16) and more. Recipes: a sound when
   the timer ends (the speaker belongs to the music player and emulators).
9. Battery: tell USB-only (no cell) and charging apart from a full cell,
   e.g. a reading that stays over 4.15 V and never drops; show a plug
   instead of "100%".
10. esp-hal: on chip v3 `set_pad_hold` writes the v1 HP_SYS registers (lost
    in deep sleep); fix it in `vendor/esp-hal` (LP_SYS `pad_rtc_hold_ctrl`)
    and report upstream. `platform::battery` works around it.
11. Emulator full speed (step 9's open item; GBA is the slow one).
12. BLE: gamepads, and setting the frame up from a phone (step 12).

## Sources

- esp-hal: <https://github.com/esp-rs/esp-hal>
- esp-hal MIPI-DSI gaps: <https://github.com/esp-rs/esp-hal/issues/6769>
- Waveshare 7B docs: <https://docs.waveshare.com/ESP32-P4-WIFI6-Touch-LCD-7B>
- Waveshare 7B BSP: <https://components.espressif.com/components/waveshare/esp32_p4_wifi6_touch_lcd_7b>
- Phase 0 results: `docs/esp32p4-port-plan.md`
