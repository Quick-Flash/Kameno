<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Finished plan steps

What was done, measured and tried, moved out of `PLAN.md` on 2026-12-21 as
it stood; nothing here is a task list any more (open items are in
`PLAN.md`). Module names have changed since: `screen_demo` is `ui`,
`sd_probe` is `card` and `games`, `wifi_probe` is `wifi`.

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

## Steps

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
- [x] Credentials set from the frame or the companion app instead of the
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
visible. With no cell it reads the charger's output, which swings between
0.6 and 4.2 V, so a flat cell has to read low for 0.2 s on end; under 2.5 V
counts as no reading.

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

## GBA speed: the options left (2026-12-11)

- (a) Accept GBA at 59.4-59.6 fps, ~98.7 % in budget, 3-8 underruns per
  BENCH (all during scene loads), tick step 9 and move on; or
- (b) a 120 ms audio buffer (3 underruns, +40 ms audio lag); or
- (c) a longer project: the translator emits ~47 bytes of RISC-V per
  guest instruction and spends ~12k instructions translating a block
  (measured: 0.37 instructions/cycle, so it is CPU work, not stalls).
  Smaller code would speed both translating and running, but that's
  days of work with no sure payoff. Analysed (host dump, 8462 blocks,
  384 bytes each): ~30 % is cold exit stubs (5 per block, ~22 bytes);
  compacting them saves ~18 % of code, est. 10-15 % translation time.
  For scale, 4x more translation time took underruns only 7 -> 3-4, so
  this alone won't reach 0. Tried: shared exit tails (stubs 22 -> 8
  bytes) shrank code 7.4 %, frame log exact on the host, but on the
  board translation time was unchanged, underruns the same (7), and one
  of two runs crashed in translated code. Reverted.
  Also tried: translate a block only on its 3rd/8th/32nd entry (frame
  log exact; 12-40 % fewer blocks). Worst frame 88 -> 73 ms, but
  underruns unchanged (8-9). Reverted.
  Profiled the counted gaps (frames 600-1250): a slow frame is ~40 ms
  translating (the cap), 6-11 ms installing worker blocks, ~2 ms linking,
  ~2 ms interpreting, ~25 ms running new (cold) code; the other core is
  mostly drawing. Skipping drawing while behind, to give the worker that
  core: no change (8-9). Reverted. Found and fixed on the way: a CPU JPEG
  fallback that could only fail and ran the main stack to its limit.
  Translation phases on the board (per 300 frames): decode 31 ms,
  liveness 19, emit 151, finish 311 (compress loop 181), install 77:
  the same shares as on the PC. Skipping compression altogether was
  tried earlier with no underrun gain, so a faster translator won't fix
  the gaps. No internal RAM left (<1 KB) to move its buffers.

- 2026-12-21, GBA smoothness. The emulator ran at 59.7 fps, but the display
  loop needed 19.5 ms a picture, so with the controls shown 40-45 of every
  300 pictures never reached the panel (about 52 a second shown). Now 0-5 of
  300. Measured on Emerald with `KAMENO_GBA_BENCH_INPUT`,
  `KAMENO_BENCH_PLAY` and `KAMENO_BENCH_ONLY=gba` (new: skips the other
  emulators).
  - The 2x enlargement yielded 16 times a picture, each time queueing
    behind a slice of the GBA renderer, and widened pixel by pixel. Now word
    stores and whole-block DMA, waited for in place: 9.4 -> 4.9 ms.
  - A press redrew its button with a square root per pixel. Now only at the
    edges, same pixels: 6.5 -> 3.5 ms.
  - The block table grew from 4096 to 8192 slots during play: one 19 ms
    stall. Now 16384 slots from the start (384 KiB).
  - Every write over code in work RAM scanned the whole block table twice
    (445 times while Emerald starts). Now only the RAM blocks: 15-25 sound
    gaps at the start -> 1.
  - Changing only the save chip's wait states, as Emerald does around each
    save access, flushed all translated code. Now it stays.
  Host: 8000 frames and an in-game save give the interpreter's pictures and
  save file.

GBA battle start, sound gaps. Emerald's battle swirl takes an interrupt on
all 228 lines, and each one left translated code about ten times: 25 ms a
frame, budget 16.7 ms. Now MRS/MSR are translated; the BIOS interrupt stub
runs natively in one go, with the same cycles (a test compares it with its
instructions); a batch ends only for an interrupt the CPU can take. Each
line's registers are recorded in one pass, with a fingerprint instead of a
second copy to see changes, and IE/IF/IME writes have a short path. Swirl
frames: 24.7 -> 15.8 ms on average, so the audio ring is still full when the
battle scene loads (one 33 ms frame, mostly first-time translation). Same
battle on the frame: 36 gaps, 566 ms silent -> none in three runs. Left: one or
two gaps of about 5 ms while the game boots.

USB game controllers. The frame is USB host on the USB-A port (OTG high
speed, esp-hal's `embassy_usb_host` driver). `embassy-usb-host` 0.1.0 needs an
older `embassy-usb-driver`, so `platform-p4/src/gamepad.rs` enumerates the one
device itself. `hid-gamepad` has the formats: HID by report descriptor, Switch
Pro (handshake, then report 0x30), Xbox 360 and Xbox One. Tested on the frame
with a PowerA wired Switch pad (20d6:a713), also during a GBA battle: no
gaps. The Switch Pro and Xbox paths have only host tests with made-up reports.

PICO-8 crash. Starting a `.p8.png` cart overflowed core 0's stack whenever the
emulator task happened to run there (core 1's is larger): the cart loader was
inlined into that task, whose frame held two 17 KiB cart ROMs, 36 KiB in all,
under the PNG decoder's 23 KiB. Now the ROM is on the heap and the loader is
its own function: frame 17 KiB, deepest use of core 0's stack 45 of 51 KiB (it
needed 62). 24 cart starts in a row, on both cores; before, the second failed.

GBA lag while and after saving. Emerald runs its flash-chip routine from the
stack. The translator sent every push to the interpreter when a page near it
held translated code, so from the first save on 600 instructions a frame were
interpreted (15 before), until the game was restarted. Such a push now checks
the exact words (`push_check_routine`). The save itself, on the frame, went
from 32 to 15 ms a frame (budget 16.7), no sound gaps, also with the card
being written: timer writes no longer end the batch unless the next event
moves closer (Emerald starts and stops a timer for each byte), and the flash
chip is busy after a write as on a cartridge (650 cycles a byte, 30,000 an
erase, as in mGBA), a wait that is skipped at the first poll. While busy it
returns a status byte: bit 5 set there makes the game report damaged backup
memory. The save file is byte-identical to before.

GBA battle start, second round (2026-12-22). Measured on the frame, the same
Emerald battle: swirl frames 16.4 -> 14.8 ms on average, slowest 17.7 -> 16.0
(budget 16.7; before, 9 of 36 were over, now none). Slowest frame while the
battle loads: 34 -> 18 ms, two frames over by 1.3 ms, which the 80 ms sound
buffer covers.
- The game's code is remembered on the card (`name.gba.jit`, up to 32768
  blocks) and translated in spare time after the start: 9,406 blocks within
  2 s. Nothing is left to translate when a battle starts. A place never
  visited before still translates its new code once.
- An interrupt handler's register reads and the scroll, window and blending
  writes have short paths, and the return from an interrupt no longer
  leaves translated code.
- Graphics are unpacked (LZ77) straight into video RAM: 24 -> 18 ms for the
  frame that unpacks seven sets.
Pictures, sound and save files are identical to before in three replays.
Tried and dropped: hardware instruction prefetch (the chip crashes, also when
switched on later), and compiling the emulator for size (0.3 ms better in the
swirl, normal frames slower).

PICO-8 at full rate (2026-12-22). 31 carts were put on the card; `dank_tomb`
ran 541 of 600 frames late, and `snekburd` crashed. Measured on the frame,
600 frames of each cart with scripted buttons: in the second half (play, not
loading) 29 carts miss no picture and two miss one. `dank_tomb`, the
heaviest, takes 16 of its 16.7 ms.
- Cart code is translated to RISC-V (`kameno-pico8/src/jit.rs`, with the GBA
  translator's assembler). What it does not cover goes to the interpreter one
  instruction at a time. All 31 carts give the same pictures and sound with
  and without it. Big carts wait for memory, not for instructions, so the
  size of the generated code counts most: shared routines, one-word calls.
- Garbage is marked a little after each frame, and tables are swept when new
  ones are needed: no more pauses of 11 ms. Whatever stores into a table must
  go through `Heap::table_mut`, or check `watched` in generated code; the test
  `marking_in_parts_keeps_what_moves` fails without.
- `for x in all(t)` makes no objects (it made four).
- The heap uses TLSF: allocations took up to 20 us once games had run.
- Screen buffers are aligned to 128 bytes. At 64 the scaler refused every
  picture and the CPU did its work, for the GBA too (1-4 ms a frame).
- Decoders and cart loading run on a 192 KB stack in PSRAM (`offload::DEEP`):
  core 0's own stack was too small for some carts.
- The menu buttons hide four seconds into a game. Both margins were redrawn
  and copied for it, which slowed the cart to less than half speed for three
  frames (33 ms in `oblivion_eve`); now only the buttons' rectangles are.
- A cart's saved numbers are written in the background, as the GBA's are.
- Still late, of 600 frames: `dusk_child`, 17 frames, the slowest eight in its
  fade at 39 instead of 33 ms (14,336 pixels one by one, 431,000 bytecode instructions a frame;
  PICO-8's manual gives its CPU 4 million a second, 133,000 a frame);
  `dank_tomb`, 10-18 frames, most by under 1 ms or while it starts (it waits
  for memory, 0.28 instructions a cycle); up to ten frames
  of `oblivion_eve` and `pico_world_racer` by 1-6 ms; and single frames in
  which carts load or restart (`hot_wax` 0.65 s, `freezing_knights` 0.18,
  `bloodmoon` 0.13, others under 0.09). 18 carts have no late frame at all;
  58 of all 18,600 frames are late.
- A second picture can wait while one is drawn: frames that catch up after a
  slow one came faster than that and were dropped. All 31 carts, 600 frames
  each: 13 pictures not shown, all in the first 300 frames, none after.
- Tables that start at 0 (`t[0]=...`, then `t[1]`, `t[2]`...) left translated
  code for every item, as did reads past the end of a table with named keys.
  Key lists now note whether they hold a number that could belong into the
  array part (`Keys::numbered`). `pico_checkmate`: 38 -> 16 ms.
- Tables used as maps with numbers as keys (`t[x+y*128]`) got a new key list
  with each key, so the places seen before never helped and every lookup went
  through the interpreter: few instructions, but some 400 cycles each. A key
  list's index is now a plain array that translated code searches itself.
  `dank_tomb`: 92 -> 10-18 late frames, 1.5 ms less a frame.
- `run()` keeps the compiled program: `freezing_knights` restarts in 38 ms,
  not 181.
- Some late frames were the collector's: marking ran past the frame's end,
  and the last step (2 ms) came whether or not there was time. It waits now.
  `dank_tomb`: 14 -> 4 late frames. `oblivion_eve` still has 7: it has no
  frame with 2 ms to spare in that stretch. Next: sweep closures, cells and
  strings in parts, as tables are.
- Of the 58 late frames counted above, 25 run more VM instructions than
  PICO-8's 4 million a second allow (`hot_wax` 21 times as many, all 17 of
  `dusk_child` 3.2 times): they are late there too.
- Any upper bit of a draw palette entry means transparent, not only the 0x10
  that `palt` sets (`dank_tomb` writes 0x80).
- Builds with `KAMENO_BENCH_MUTE` save volume 0 and backlight 5 in the
  frame's settings, which stay for the next firmware.
- An effect no longer silences the music's channel until the next pattern,
  and finds a channel when the music uses all four (17 carts hit one of the
  two within 1200 frames; `dank_tomb` after its light orb). Checked by tests,
  not against a real PICO-8. Custom instruments (sfx 0-7 as waveforms) are
  still played as plain ones.
- Starting a game ends the running one first: with a 2 MiB Game Boy ROM in
  the middle, 22 MiB free held no 16 MiB block for a GBA ROM.
- Wi-Fi: seen once, the frame received but nothing it sent arrived (TCP
  connections timed out, ARP unanswered) while the C6 reported a good
  connection. Cause unknown. The router is now pinged every 20 s and the C6
  reset after three missed answers; not yet seen to act. The frame itself
  never answers a ping: test with TCP port 5155.
- Tried and dropped: shorter call, return and global routines (`dusk_child`
  39.2 instead of 39.0 ms: loads take the time, three cycles each); state of `all` in a table (three uncached lines each
  time, slower than the closure), a sweep without branches (writes more
  memory, twice as slow).
The Emerald battle after all this: swirl frames 14.6 ms on average, slowest
16.0; two loading frames at 18.4 and 19.1 ms, no sound gaps.
Worst cases for the same wild battle, its first 80 frames: with no code
remembered, slowest frame 30.5 ms and at most 14 ms behind, no sound gap (nor
in the 420 frames after; a trainer battle: 31.1 ms, 15 behind, no gap); with the code list being written to the
card and the menu hiding during the swirl, at most 1.6 ms behind, no gap.
Finding unvisited code ahead of time does not work: following branches from
known code finds a few percent to 40 % of what comes next, and all code
reachable from the ROM's function pointers is 15 MiB translated (the arena
has 5).

The frame then played random battles by itself (random buttons, trainers and
moves; each start measured from 160 frames before to 600 after), code list
from the card: 43 starts, 23 of them trainers, no sound gap, slowest frame
20.2 ms, at most 3.4 ms behind, 7 starts without a late frame. It also found
a halt after 15 minutes: at 24,576 blocks the translator's table grew and
asked for 1.5 MiB in one piece. The table and the lists beside it are now made
at the start and never grow; when the table is full the oldest code goes (same
3,000 pictures with a table a sixteenth the size). 40 minutes after that
without a halt; about 460 KiB stay free, steady.
The late frame most starts had was the game clearing memory: BIOS fills of
work RAM took 117 cycles a word. They are done in bulk now, as is unpacking
to work RAM, for the same guest cycles (3,000 pictures unchanged). The same
nine battles: 10 -> 3 late frames, seven starts without any instead of three,
slowest 19.9 -> 17.5 ms. Clearing all of VRAM still takes 1.07 million
cycles, mostly waiting for memory.

Emerald battles played by the thousand frames on the PC (22 seeds of random
buttons, random trainers and moves poked into RAM) found a hang: some battle
animations call the BIOS's ArcTan2, which our replacement lacked, and the game
stopped for good. ArcTan, ArcTan2 and the two run-length unpackers Emerald
uses are there now; no seed hung after. Calls still missing, for other games:
0x0d, 0x10, 0x13, 0x16-0x18 and the sound ones.
The same runs gave a list of battle code: the one from real play held 50-73 %
of what a random battle uses, lists from 11 seeds 96-99.7 % of the other 11.
It was merged into the card's `.gba.jit` (23,770 blocks; only that card has
it). A trainer battle on the frame, 500 frames from the swirl on: late frames
4 -> 2, slowest 20.7 -> 18.8 ms, no sound gap with either list.

## No more restarts away from home; phone setup (2026-12-22)

The frame restarted by itself, in the middle of games: 45 s after the start
when its network was not there, and every 10 minutes after that to look for
it (seen in a log at 602 s: "nobody joined; restarting to try the network
again"). It now changes between station and access point in place
(`net::change_role`: listening sockets stay, connections end) and tries the
known networks from the access point, which the C6 allows (AP and station at
once).
Setup from a phone: the access point answers DNS, so phones open the setup
page by themselves; the page lists the networks around and tells whether the
password was right; a QR code on the frame's Wi-Fi screen joins its network;
five networks are remembered instead of one; networks without a password work.
Home, the Wi-Fi screen and the clock's corner say whether the frame is
connected. A phone sets the clock when there is no internet.

## PICO-8: broken games (2026-12-22)

Games drew or did the wrong thing without an error, so comparing with our own
earlier pictures never showed it. Now done as PICO-8's manual says:

- Memory: addresses from 0x8000 up (negative numbers), sheet, screen and map
  elsewhere (0x5f54-57), bit planes (0x5f5e), screen modes (0x5f2c), values
  from outside (0x5f36, 0x5f59-5b), `btnp` delays (0x5f5c-5d).
- Drawing: `cls` ends the clip, `line(x, y)` goes on from the last line, fill
  patterns on sprites, in colors and with the second palette, inverted
  shapes, `pal(p)`.
- Language: `#` of lists with gaps as in Lua, removing items while visiting
  them, `split` and `ord` of numbers, `stat(100)` and `stat(101)` are nil.
- `load`, breadcrumbs and `stat(6)`: memory stays, the drawing state and the
  cartridge's data do not. The other carts of a game are in
  `/ROMS/<game's file name without .p8.png>/`; a missing one is named on the
  screen.

Translated code counts on the default addresses: `Machine::plain` says whether
they are in force, and `poke` to those registers goes through the native.
Birds With Guns still fails when a direction and O are pressed in the same
frame on the last bird: its own bug.

Saves: a game gets its 64 numbers before its code starts, and whatever it
changes in that memory is stored, also with `poke` (Snekburd, Bloodmoon).

Celeste 2 was slow in Glacial Caves (37 ms a frame of 33): its objects find
fields through a function (`return self.base[i]`) and compare tables that
have a metatable, and translated code left for the interpreter each time.
It now does both itself (`Function::delegate`, `Keys::eq_at`): 13 ms. The
other seven levels take 4-9 ms; a level's start takes 35-90 ms once.

## Usability (2026-12-23)

- The photos come back by themselves: after 5 minutes unused in a menu, 15
  in a game (which is saved and waits). Not from an open recipe, the score
  keeper, or the Wi-Fi screen of a frame that is not connected, and not when
  "Start in" is Status (`stays_for` in `kameno-app/src/ui.rs`).
- App: pictures shared from the gallery wait in the Photos tab. Photos and
  songs can go in an album or playlist, or a new one, as they are sent
  (`ui/choice.rs`).
- App: photos and songs in folders are listed too (it said "No photos yet"
  with 36 of them in two albums). `GET /photo?name=` takes `folder/file`.
- PICO-8, all 31 games timed for 640 frames each: 30 keep their speed but
  for single frames where they load a level or build a picture (`hot_wax`
  384 ms, `bloodmoon` 108, the rest under 70). `puzzles_of_the_paladin`'s
  opening draws 8000 one-row lines a frame: `line` reads its five numbers
  in one go and skips the fill pattern's colors (171 -> 92 frames over
  30 ms, worst 34 ms, only in that opening).
- The companion also runs on a Linux computer, the same app and code
  (`src/main.rs`, `install-desktop.sh`): file dialogs through `rfd`, the wheel
  zooms, the user joins a new frame's hotspot by hand. Windows is not built.

## Red Rescue Team at full speed (2026-12-23)

The game counted 60 fps but showed about 36 pictures a second, then 53 with
the first two changes below. Now about 98 % of the different pictures of the
Tiny Woods battles are shown (`tools/emulators/gba/README.md`).

- It keeps windows and an alpha blend on over the whole screen, which took
  the slow line compositor: 24.6 ms a picture. `cover_scanline` draws front
  to back and keeps a second layer only where the blend needs it.
- Code arena: 2 MiB, not 1, and 256 KiB is evicted at a time, not all of it.
- The 2x enlargement moved from the display task (17-18 ms a picture with
  the PPA's part, 3 of them spinning on the DMA) to the renderer, which
  hands rows to the DMA as it draws (`dma::Doubler`): 8-10 ms.
- Two render tasks: a frame can start on the other core while the one before
  is still drawn (`Pictures::publish_in_order`).
- `pc-profile` halted at boot: its 16 KB of sample buffers left core 0 a
  14 KB stack, and 22 are used. They are 4 KB now. Check `.stack` with
  `llvm-size -A` before trusting such a build: below 24 KB it can freeze.

## Other GBA games at full speed (2026-12-23)

Board, scripted input, before and after (ms of emulation a frame; 16.74 is
full speed):

| Game | Before | After | Cause |
| --- | ---: | ---: | --- |
| Golden Sun | 37-70 | 9-13 | writes next to its code in work RAM dropped all translations |
| Final Fantasy VI Advance | 20.5 | 15.5-17 | DMA to display registers on every line, 225 BIOS copies a frame, slow lines |
| Advance Wars | 17.4 | 15.5 | wait loop that calls a function; button register polled 1,500 times a frame |

- Final Fantasy VI still runs at 57-59 fps in its heaviest scene.
- WarioWare: single frames of 23-42 ms when a microgame loads.
- Sonic Advance and Wario Land 4 were fine already. (So were the Zeldas, it
  said here; they weren't: see 2026-12-24.)
- 16 MB games did not load after a few others: each network connection put an
  80 KB buffer in the middle of the hole they need. `platform-p4/src/net.rs`
  keeps its sockets and queues from the start now.
- `call_firmware`, `dma_registers` and `dma_bulk` keep every cycle, picture
  and sound sample as before in eight games of 1,200-3,900 frames.

## Freezes and a stuck Wi-Fi link (2026-12-23)

- **Wi-Fi never came back after "link stuck".** The 5 s limit cancels an SDIO
  transfer; cut off in the middle of a write, the P4's SDMMC controller kept
  waiting for the rest and held back every later command, so resetting the C6
  could not help. `abort_transfer` (`vendor/esp-hal/src/sdmmc`) now resets the
  controller too. Board, writes cut on purpose: before, `card init: timeout`
  for good after the first; after, back in 1.8 s each time and joined again.
- **"Freeze" at boot: the frame was asleep.** Without a battery the charger's
  output swings between 0.6 and 4.2 V, not a steady 4.19 V. A boot that read
  2.5-3.3 V (3% of 6,000 readings) took it for a flat cell and slept 5 min.
  `battery::is_flat` wants 20 readings in a row over 0.2 s; the swing gave at
  most 8.
- **Freeze in a game**, once, in a profiling build with 22.8 KB of core 0
  stack. Not reproduced; the stack is the likely cause. A build with under
  26,000 bytes now fails to link (`.cargo/config.toml`; normal: 29,092).
- **Watchdog**: a core that doesn't pass through its executor loop for 30 s
  restarts the frame, a panic included (`platform_p4::watch_for_freezes`, fed
  by `heartbeat`). The boot log then says `CHIP_LP_WDT_RESET`.

## Two controllers through a USB hub (2026-12-23)

- The host driver has no split transactions, which controllers (12 Mbit/s)
  need behind a hub at 480 Mbit/s. `limit_to_full_speed`
  (`platform-p4/src/gamepad.rs`) holds the port at 12 Mbit/s, so the hub runs
  at that too and passes everything through.
- Board, 4-port hub `214b:7250`: PowerA `20d6:a713` and Switch Pro Controller
  `057e:2009` found within half a second.
- Player 2 goes to NES and PICO-8 games.
- [ ] [HUMAN] Play a game for two; unplug and replug one meanwhile.
- Two-player PICO-8 carts on the card, from the Lexaloffle BBS (CC BY-NC-SA):
  Bubble Bobble, Bomb Jack, Brutal Pico Race, Cotris, Slime Soccer, Mushroom
  Rivals, PICO-BALL (with `pico_ball_match`, which it loads: a game's other
  carts may be in `/ROMS` too, where the app puts them). Scripted play
  for two on the board: full speed, after the changes below. `p8run --keys2`
  plays the second player on the PC.
- Bomb Jack draws its background with 2500 one-row `rectfill` calls a frame:
  now in translated code, without a fill pattern. 18.5 -> 12.0 ms of 16.7.
- Brutal Pico Race fills polygons through new tables: `rectfill` as above,
  lists of values (`{x,y}`) and new numbers as keys (`nodes[y]=x`) in
  translated code, and the key lists of tables that are gone kept for new
  ones. 32.4 -> 22.5 ms of 33.3.
- Its collections took 15 ms, now 2: tables stay `watched` after a collection,
  so storing into any of them had it read again at the end of the next. Only
  those marked this time are. This is for every cart.
- Left: stretches of Brutal with twice the polygons take 31-34 ms, and there
  a collection makes every eighth frame up to 6 ms late; no picture is lost.
- 42 carts give the same pictures and sound translated, interpreted, and as
  before the changes.

## Videos (2026-12-23)

- The chip has a JPEG decoder and none for H.264. A video is an AVI of
  1024x600 JPEGs, each decoded straight into the frame buffer, with 16-bit
  stereo sound 250 ms ahead of its picture. The pictures are stored turned
  by 180 degrees, as the panel sits, and 4:2:0: the decoder refuses the
  sampling ffmpeg writes for 4:2:2.
- 4:2:0 is decoded in blocks of 16 rows, so 608 of them: each frame buffer has
  8 spare rows.
- The companion converts (`p4/companion/src/core/video`): ffmpeg on a
  computer, `AMediaCodec` on a phone. `frame-cli convert` does it without the
  app's window.
- With a video's own sound, the music waits.
- A video is an item of an album, among its photos: its first picture slides
  in like a photo, it plays once, and the next item follows. A swipe moves it
  away. There is no app or folder of its own for videos, on the frame or in
  the companion.
- The controls are the same over a photo and over a video of its album
  (`ui::photos::controls` and `act`): the music, the album, the order
  (shuffled: another order each round) and whose sound a video has. The
  track's name opens the songs; playlists are on the Music screen only.
- Size: 20 to 100 MB a minute, 10 times an MP4. The chip's H.264 hardware
  only encodes; Espressif gives its software decoder 10 pictures a second at
  1280x720. ffmpeg's quality 10 with `-trellis 1` is 28 % smaller than 7 and
  looks the same; 13 shows blocks in fog.
- Uploads: 0.84 -> 1.0 MB/s, by 8 buffers instead of 2 (the network waited for
  the card 30 % of the time), a window of 128 KiB and larger Wi-Fi bursts
  (`rx_ba_win`). The rest is the 2.4 GHz link.
- An upload is written piece by piece in `photo::run`'s loop
  (`files::Writing`), so photos, albums, videos and music go on meanwhile;
  before, it kept the card to itself until it ended.
- `embedded_fatfs`'s `rename` ignores a folder in the new name and moves the
  file to the root: `serve_op` opens the folder itself.
- Freeing a large file takes long: 14 s for 131 MB, when deleted or replaced.
- [ ] [HUMAN] Convert and send a video from a real phone, best a 10-bit HEVC
  (HDR) one: the emulator, where the rest was tested, cannot decode those.

## Recipes from links and photos, and where to get the app (2026-12-24)

- The companion's Recipes tab takes a link, a pasted recipe or photos of a
  card (`ui/recipes.rs`); all end in the editor, to be checked and saved. A
  phone's browser can share a page or text to it.
- Links (`core/web.rs`): the page's schema.org `Recipe` (JSON-LD), else the
  text between its headings. Sites that refuse apps (NYT Cooking) say so:
  paste the text.
- Text (`core/sort.rs`) is sorted by its headings, else by how recipes are
  written. Characters the frame's fonts lack are written out (`1/2`, `e`).
- Photos (`core/scan.rs`) are read on the device by PP-OCRv6 (Apache-2.0; the
  small line finder and the medium reader) run by `rten`: 86 MB, downloaded
  once, 0.5 s a card on a PC. Printed and typed cards come out nearly right;
  handwriting is a draft, with the photo above it. TrOCR (small and base)
  wrote fluent nonsense for the same cards; the small PP-OCRv6 reader gets
  fewer words right. `rten-imageproc`'s `min_area_rect` is wrong for long
  lines, so `scan::fit` finds the boxes.
- "1.5 cups" lost its "1." as a list mark, on the frame too: fixed.
- Settings > App on the frame shows a QR code to `p4/updater/app` on GitHub
  Pages. The CI job `app` builds the app for Android and Linux and keeps the
  files on the release `app`.
- The secret `KAMENO_ANDROID_KEYSTORE` holds `android-debug.keystore`, so a
  published app installs over one built here.

## Sleep (2026-12-24)

- The moon on Home puts the frame to sleep: 4 s to change one's mind (a tap),
  then a running game ends (it saves first), uploads finish, and
  `battery::sleep` turns off what the low-battery sleep does, except the touch
  chip.
- A tap wakes it. The touch chip's INT reaches no GPIO, so the chip wakes every
  3 s, reads the touch status 0.6 s into the boot, and sleeps on with the pads
  still held. `LP_STORE15` tells such a nap from a low-battery sleep. A cell
  under 3.3 V goes over to the low-battery sleep.
- Board-tested with a build that sleeps by itself: 7 naps, then a forced wake
  into the app; in another run no false taps in 7 looks at the touch chip.
- Not measured: the current. Estimated 15-40 mA from the cell; the looks are
  most of it, so `NAP_SECONDS` is what to raise.
- [ ] [HUMAN] Put it to sleep, wake it with a tap, and measure the current
  with a USB meter.

## Groups on the frame (2026-12-24)

- Games, recipes, photos and playlists are grouped on the frame itself: a list
  on the left, tiles on the right (`frame-ui/src/screens/shelf.rs`), and one
  screen to make, tick and delete (`screens/groups.rs`,
  `kameno-app/src/ui/groups.rs`).
- A group is a list file (`.group`, `.album`, `.m3u`), a recipe's group is its
  `Tags:` line. Albums and playlists that are folders can't be ticked.
- Board-tested: games, recipes and albums made, changed and deleted; pictures
  about 0.1 s each; stack high-water 22,484 of 26,596 bytes.
- [ ] [HUMAN] Make a playlist and drag the lists with a finger.

## GBA sound and memory; updates in the app (2026-12-24)

- The Minish Cap crackled: `VBlankIntrWait` held back the handler of every
  other interrupt until VBlank. The game mixes sound in its VCount interrupt
  (line 80), so the sound DMA restarted late and played what lies behind its
  buffer. Handlers now run when due and return to the wait
  (`wait_again` in `machine.rs`).
- The Minish Cap hung after its introduction: reads past the cartridge gave 0.
  They give `OPEN_BUS` now.
- A Link to the Past could not create a save file: the EEPROM read command's
  stop bit was taken as data.
- Pokemon Red Rescue Team ran at 23-49 ms a frame: the video buffers left too
  little PSRAM for the translator. They are now held only while a video plays:
  6.6-9.1 ms.
- The Minish Cap did not load after another game: a game's pictures and the
  buffer for stretched sound stayed behind its ROM and split the memory. The
  pictures are freed when it ends; the buffer is allocated at boot.
- Board-tested with the controls shown: LTTP, Minish Cap, Golden Sun and Minish
  Cap again without a restart; emulation time of FF6, Golden Sun and Emerald
  unchanged. The gaps logged in a game's first 5 s are mostly its own boot,
  before it plays sound.
- After an SD error the card timed out until a reset (seen twice): `sdio` then
  sends a stop before each transfer, and an idle card never answers it.
  `sd.rs` now identifies the card again (8 ms) and retries once; if another
  card answers, it refuses all access until a restart. Board-tested by
  resetting the card under running reads, and with videos after a game.
- App: Settings starts with "Updates" (frame and app, each with its build);
  Home says when one is ready and links the tour. The app's build number comes
  from CI (`KAMENO_BUILD`); an app from before this doesn't know its own.

## Recipes in parts (2026-12-24)

- Cinnamon rolls have a dough, a filling and a frosting: a line `Dough:` in the
  ingredients or steps, without a list mark, names what follows. Older files
  have marks on every line, so they read as before.
- Cooking one, the frame has tabs (All, then up to six parts). A tab shows its
  ingredients and goes to its steps; going through the steps changes the tab. A
  step's part is an ingredients' part when one name holds the other.
- Its editor names parts too ("+ Add a part") and adds a line to any of them.
- Links: a page's JSON-LD lists all ingredients as one. `core/web.rs` finds the
  same list in the page and takes the headings from there; steps give theirs
  as sections or in words ("To make the filling: ..."). Of ten cinnamon roll
  pages, two refused the app, one address was wrong and the other seven all
  gave their parts; four of the seven do not say which steps belong to which.

## Slow GBA games, and the restart in Famicom Mini (2026-12-24)

- The frame restarted about 35 s into both Famicom Mini games: a game slower
  than real time never waits for its sound, so its task never gave the core
  back and the watchdog fired. `play_frame` yields then, and the executor's
  `poll` returns after each round, so a core with work all the time still
  shows it is alive.
- Timers whose overflow nobody sees no longer stop the translated code: a
  sound timer without a DMA behind it, and a timer another one counts.
- Mario Golf patches its own code in work RAM all the time. Earlier
  translations are kept and put back when the code is the same again
  (`Version` in `jit/runtime.rs`; 14.8 MB translated became 0.8 MB). Links to
  blocks in work RAM have their own list, so a patch no longer looks through
  all links.
- Code in work RAM reads work RAM inline. The Classic NES and Famicom Mini
  games use mirrored addresses there on purpose (0x02f0_xxxx, 0x0318_xxxx), so
  a fast path has to mask addresses, not compare them.
- Halfwords in video memory are read and written at once, not as two bytes.
- Board, controls shown, budget 16.7 ms a frame: Mario Golf up to 24.7 ms, now
  up to 13.2; Famicom Mini 11 19.0, now 14.0; Famicom Mini 21 18.8, now 14.7.

## Title screens of Pokemon Ruby and Sapphire (2026-12-24)

- Drawing the title took 38.7 ms a picture, so 37 % were skipped; now 22.0 ms
  and 1 %. Video modes 1 and 2 (backgrounds that turn and scale) still drew
  every layer in full, then mixed them. They go through the front-to-back paths
  of mode 0 now (`affine_bg_behind` in `render/text.rs`), and such a background
  that is neither turned nor scaled is read a tile at a time.
- `affine_bg_behind` stays out of line: inlined, it made mode 0 10 % slower.
- Bench builds count their button script from each game's start. Before, only
  the first game after a reset was played, the others stayed at their titles.

## Super Mario Advance 4 and Mario Kart (2026-12-24)

- Super Mario Advance 4 stood still for a second before its menu: it follows
  an empty pointer and has the BIOS copy 18,000 words a frame from nowhere to
  nowhere, each through the whole bus. `copy_firmware` counts their time now.
  Its flash routines also set up an unused timer around every byte: a timer
  that is off and stays off costs nothing. 18.6 ms a frame, now 7.4, and 1.4 s
  of silence is gone.
- Mario Kart draws a turning background, turned objects and see-through layers
  at once. All of these are faster, for every game:
  - The pixels of a background or object that are on its map come from one
    division a line (`within` in `render/text.rs`), not a test at each.
  - Objects that are not turned are drawn a tile at a time.
  - Which pixels show an object, or are in the object window, are bits
    (`obj_shown`, `obj_window`): the line of objects is never cleared, and
    composing visits only pixels with an object.
- Both cores share emulating, drawing and the display, so a picture is skipped
  when these three need over 33 ms together, not when drawing alone does.
- One way to draw slowly is left, `layer_scanline`: for horizontal mosaic, and
  for the tests, which compare the fast paths with it.
- The full-screen pictures of modes 3 to 5 go through the fast path too: the
  intro of Advance Wars skipped 45 of 300 pictures, now 15.
- Final Fantasy VI writes line registers by DMA from work RAM on every line,
  3000 units a frame. `dma_registers` counts their time once: up to 17.2 ms a
  frame, now 15.9.
- Tried on the board, without gain: the text background loop in internal RAM
  (0 %), and the backgrounds' 64 KB of video memory in internal RAM (2.4 %).
- The same source can draw 6 % slower on the board after an unrelated change,
  with equal instruction counts: only where the code lands differs.

### Whole lines on the vector unit (2026-12-25)

Count pictures by "new pictures presented", not by 300 less "not drawn": one
drawn too late never reaches the panel. By that, in play with the controls
shown, before and after: Final Fantasy VI 46 and 58 a second, Mario Kart 46
and 59.7.

- `kameno-pie` has the pixel loops on the P4's vector instructions (PIE), each
  with a plain twin for the PC and the tests; `bench` builds compare them on
  both cores at boot. The compiler knows neither the instructions nor the
  registers: they are numbers in `asm!`, each block loads all it uses, and no
  interrupt handler may use them. The numbers are those of chip v3; Espressif's
  `xespv2p2-valid.s` (in its LLVM) is right, its `.td` also lists older ones.
- `compose_scanline` lays a line's layers back to front, eight pixels at a
  time, with windows as masks. It replaces both former fast paths.
- The display's blends start from the interrupt that ends the scale, and its
  task goes before others (`make_urgent`): 9.7 ms a picture, was 11.3.
- `memcpy`, `memmove` and `memset` were the ROM's byte loops. `mem.x` points
  them at `platform-p4/src/mem.rs`.
- `dma::Paced`: the picture scaler's DMA made cache misses take three times as
  long (650 cycles, 210 without). It now leaves gaps while a GBA game shows:
  emulation 17.0 ms, now 16.2, no gaps in the sound, and a picture takes 14 ms
  to display instead of 10. At a lower rate it would not fit a frame.
- Emulation runs at 3 to 4 cycles an instruction, all of it waiting for
  memory, half for translated code. Drawing runs at 2, from the pipeline.
- The cores have the bit manipulation (Zba, Zbb, Zbs) and small code (Zcb)
  instructions, but the target does not say so. With them on
  (`.cargo/config.toml`), scheduled for an in-order core, and as one codegen
  unit: drawing 8 % faster, 50 KB less code, and 10 KB more stack for core 0.
- `compose_scanline` keeps the layer under each pixel only from the first
  effect to the last, and never for see-through objects alone: one object
  shows at a pixel, so what it covers is a plain background. A fade of all
  layers is done once, on the finished line.
- Objects mark their pixels by priority as they are drawn; sorting them for
  each line took a third of its time.
- When both renderers are busy the emulator waits for one, up to 15 ms into
  its frame, before it gives up on a picture.
- The display shows the oldest picture it has not shown, not the newest: of
  two done at nearly the same time the first was lost. One done after a later
  one is now counted as superseded too.
- Mario Kart's missed pictures were in its "Choose a game" menu (23 ms to
  draw), not in the races: turned objects took about 45 instructions a pixel,
  most of them moving values between registers and the stack. Their loop is
  now a function of its own (`AffineRow::draw`). With a shorter tile fetch,
  Mario Kart draws 5 % faster. All 32 games, 38 s each: 8 pictures of 64,200
  frames not drawn and 28 late (before: 13 and 138).
- Four functions a GBA game runs for each line, sound sample and block
  change still ran from PSRAM: `rwtext_hook.x` puts them in internal RAM
  (5 KB). Emulation takes 2 to 4 % less time in most of the 32 games, more
  in none. Core 0's stack: 18.8 of 32.7 KB used.
- Updates over Wi-Fi, tried on the frame: a damaged file is refused, a signed
  one is sent in 5 s and running 45 s after the start.
- The emulators' futures were inlined into one task: 20 KB of stack for each
  poll. `poll_apart` gives each a frame of its own: at most 18.3 KB of core 0's
  stack is used, was 22.3.
- Without gain: a higher bus priority for the caches (AXI QoS); vectors for
  the coordinates of turned backgrounds, which wait for memory; not drawing
  what is behind a background that covers the line, which is rare. The
  caches' autoload, which would fetch the next line ahead, faults within
  seconds.
- A PICO-8 cart that makes many tables (Brutal Pico Race, two players) ran
  out of memory after about 100 s: each collected table kept its storage for
  the next one in its slot. A slot now keeps at most 16 values. Peak in the
  same race: 22 MB before, 4.9 MB now.
- The clock and the weather over videos too: 4.7 ms for each picture. Making
  a new minute's clock took up to 127 ms at once, which held up three
  pictures; it now takes 46 ms, in parts of 2 ms while a video waits for its
  next picture. No picture late in 40 s with a new clock every 5 s.

## Recipe photos read by language models on the device (2026-12-25)

- Replaces PP-OCRv6 and the line-by-line check. `core/ai` is our own Rust
  engine for GGUF files: 4 and 8-bit products (NEON with or without `sdot`,
  AVX2, plain), Qwen3.5's gated delta net and attention, the vision part, and
  its tokenizer. llama.cpp served only to compare results on a PC.
- `core/scan.rs` runs two models one after the other, both Apache-2.0:
  LightOnOCR-3 0.8B writes down each photo, Qwen3.5 2B gives each line a label
  (title, note, part, ingredient, step, junk). The second cannot invent text.
  `sort::assemble` overrules labels that the writing itself settles, and builds
  the recipe.
- Words the reader is less than 60% sure of mark their line in the editor,
  with up to 4 other readings to tap and "It's right". For those the reader
  finishes the word from each likely beginning (12 words a photo at most);
  readings that say the same ("Juice", "juice"; "tsp", "teaspoon") are no
  doubt.
- Brightness changes more across lines of text than along them, which tells
  whether a photo lies on its side. Only when that is not clear is a photo with
  many doubtful words read again on either side. A card on a table is cut out
  first, so that it gets all the pieces, and made as light and dark as it can
  be, which helps with pencil.
- The sorter also settles doubtful words (`scan::settle`): of the reader's own
  readings it takes the one likeliest by its looks and by what makes sense
  there ("emlana" was "molasses", "heat" was "beat"). Never for amounts or
  measures.
- Tables are put in reading order (`scan::rows`): a row is one ingredient when
  amounts have their own column, else one column follows the other. Several
  ingredients on one line are taken apart (`sort::apart`).
- Measured on 12 photos of 10 handwritten and typed cards: 8.9% of the words
  wrong or missing, 10.5% before this, 33.6% with PP-OCRv6. Clear writing 0-5%, pencil and scrawl
  16-30%. 21 printed or typed recipes from the US National Archives come out
  nearly without a mistake.
- A photo is read as at most 1000 pieces: with 750 a 1/3 became 1/2 on a test
  page, 1300 read no better.
- Speed, on 8 threads of a Ryzen 7900X: a card in 9.1 s (was 14.8), one in bad
  light in 9.2 s (was 35), 1.37 GB at most (was 1.62). Weights are multiplied by
  4 vectors at a time, 16 rows with 16 vectors before the next. What the sorter
  is told is the same each time, so its state after that is kept in a file of
  29 MB (`recipe-asked-*`).
- Tried for accuracy, no better: 8-bit weights for the reader, more or fewer
  pieces, evening out the light, Qwen3.5 2B, Qwen3-VL 2B and GLM-OCR as readers
  (13-14% wrong where this one has 11%), the surest of several readings, a
  choice between letters A to F for doubtful words. A vote of six readings:
  12.8% for 14.5%, at six times the time.
- Tried and dropped, for misreading: one scale for 256 values instead of 32
  (wrong labels); leaving blank pieces out, also only those far from any
  writing (columns merged, words lost).
- Smaller sorters (Qwen3.5 0.8B) label at random. `rten` cannot load these
  models.
- Links stay with `core/web.rs`, without a model. On 11 pages the model found no
  more where the import works, and took other recipes' titles and comments.
- Not measured: the time on a real phone.

## ESP32-P4 v3.2 LLVM tuning, 2026-12-26

Measured with `rdcycle` in internal RAM on the board, nightly-2026-11-23,
release optimization, same RISC-V features as the firmware. Each timing
followed a warm-up call. Test loops used 512 groups of four pseudorandom
u16s, calling SNES `colour::blend::<false>` once, `gauss::interpolate`
once or `brr::decode` three times per group. The combined checksum agreed
across builds for each input. These are isolated loops with synthetic data.
Game frame times were not measured.

Median cycles over 142 runs per variant with the second input (lower wins).

| LLVM tuning | Blend | Gaussian | BRR |
| --- | ---: | ---: | ---: |
| Rocket (current) | 10,188 | 14,356 | 132,199 |
| Rocket, post-RA machine scheduler disabled | 10,302 | 14,353 | 132,254 |
| Rocket, unroll count 4 | 9,447 | 13,589 | 131,915 |
| Rocket, unroll count 2 | 9,734 | 13,841 | 207,099 |
| Syntacore SCR3 RV32 | 9,455 | 13,585 | 132,150 |

First input (138 runs per variant) also favoured SCR3 by 6.3% for blend
and 5.4% for Gaussian. Forcing the post-RA scheduler on with Rocket
changed all three medians by at most 0.1%. SCR3 grew the blend loop from
146 to 500 bytes and Gaussian from 126 to 416. Rocket with
`-Cllvm-args=-unroll-count=4` matched SCR3 on the second input.

Keep Rocket. Full `cargo kameno` with `-Z tune-cpu=syntacore-scr3-rv32`
failed both the overlay size check and the 26,000-byte minimum main stack
check. Rocket linked with 240 bytes spare in the SNES overlay and 484 in
SA-1. Test unrolling only in individual hot loops where space permits.

### Load scheduling after compilation

Tested a temporary post-link pass on the RAM benchmark only. Within a
straight-line sequence it swapped an independent integer operation with
a neighbouring instruction to separate a load from its consumer. Kept
instruction encodings, entry addresses and total bytes fixed. Added a
synthetic palette loop taking 1,792 pixel indices, looking up a colour
in 256 entries and blending it with a fixed colour. Two input seeds,
at least 126 timings per variant per seed, matching combined checksums.

| Palette loop | Median cycles, seed 6991 | Median cycles, seed 9023 |
| --- | ---: | ---: |
| Rocket | 38,122 | 38,217 |
| Rocket, unroll count 4 | 33,743 | 33,818 |
| Same, three swaps | 33,340 | 33,431 |
| SCR3 | 33,473 | 33,561 |
| Same, three swaps | 33,124 | 33,168 |

Each swap moved an independent add between a halfword load and a byte
extension. The swaps saved 1.1–1.2% on top of four-way unrolling on
Rocket. No eligible swaps in stock Rocket's four loops, or in the
original three loops for SCR3 or Rocket with four-way unrolling.

Full Rocket build with global `-Cllvm-args=-unroll-count=4` also failed
the overlay size and 26,000-byte main stack checks.

### Scheduling the SNES DSP

Ran the repository's DSP module and PIE routines in a standalone RAM
benchmark on P4 v3.2. Rocket tuning, same target features as firmware.
Reassembled both control and scheduled Rust assembly with Clang. Each
image was 18,272 bytes. Eight voices played synthetic looping BRR data,
with 16 warm-up samples and 256 timed stereo samples. Two seeds (319,
9023), at least 100 runs per seed and build. Output checksums (rotate
and XOR, reported modulo one billion) matched for each seed across all
three modes and builds.

| DSP path | Median cycle reduction, 34 adjacent swaps | 48 moves, search up to six positions and include branch consumers |
| --- | ---: | ---: |
| Exact steps | 0.23% | 0.94% |
| 8 samples per run | 0.25–0.26% | 0.35–0.36% |
| 64 samples per run | 0.17–0.21% | 0.20–0.24% |

The temporary pass moved independent integer operations between a load
and its consumer within straight-line code. The wider search helped most
on exact steps. These timings exclude the rest of the emulator, PSRAM
traffic and display contention. No change to production builds.

### Wider scheduling in Kameno, Star Fox demo

On ESP32-P4 v3.2, ran Star Fox (USA, Rev 2) from SD without input.
Compared the same Rocket firmware with and without wider scheduling in
SNES code. The temporary pass moved independent integer operations up
to six positions to separate loads from consumers. It replaced 766
straight-line groups in 192 functions, using unique byte matches within
each function. Both images were 4,135,104 bytes. Left SA-1 alone.

Each run covered the first 3,600 frames. Order was stock, scheduled,
scheduled, stock. Matched starts by time since boot. FPS uses the device
timestamps of the first and last 300-frame reports (3,300 intervals).
Emulation time measures `console.run_frame` only. Late means over 16,667 µs.

| Start after boot | Build | Emulated FPS | Mean µs | Worst µs | Late |
| --- | --- | ---: | ---: | ---: | ---: |
| 57 s | Stock | 60.001 | 9,183 | 22,127 | 130 |
| 57 s | Scheduled | 60.001 | 9,177 | 21,954 | 130 |
| 14 s | Stock | 60.001 | 9,172 | 21,971 | 132 |
| 14 s | Scheduled | 60.002 | 9,154 | 21,967 | 131 |

Mean saving about 12 µs (0.13%), comparable to variation between runs.
The UI reported about 38.65 new pictures per second in all four runs
(measured between first and last 300-picture reports). Star Fox repeats
pictures. No measurable FPS gain or consistent improvement in slow frames.
Kept stock scheduling. Only this demo was tested.

A script that cleaned up and rescheduled the assembly of the whole firmware
(fat LTO) saved 926 of 3,581,382 bytes of functions, 112 of them in the SNES
core. It was removed.

## SNES: even pictures at 60 Hz, 2026-12-27

Averages of 60 fps hid what was seen: in Star Fox, one picture in seven came
a refresh late and a later one early. Now each picture's frame number is
compared with the panel's count of refreshes. Two causes, both fixed:

- The panel ran at 60.38 Hz and the games at 60.00, so a picture stayed twice
  every 2.6 seconds, in all emulators. Four more blank lines make it 60.007 Hz
  (`platform-p4/src/display.rs`).
- Pictures were shown as soon as they were ready. Now they come a fixed number
  of refreshes after their frame (`kameno-snes/src/cadence.rs`). A late one
  makes the next ones wait as long. After 30 seconds without need, they come
  a refresh earlier again.

Late pictures in recorded play and demos, on the frame:

| Game | Before | After | Pictures after |
| --- | ---: | ---: | ---: |
| Star Fox | 1,478 | 4 | 10,200 |
| Yoshi's Island | 542 | 10 | 9,900 |
| Kirby Super Star | 153 | 33 | 11,400 |
| Doom | 64 | 6 | 9,300 |
| Super Mario RPG | | 11 | 13,500 |
| Street Fighter Alpha 2 | | 5 | 6,300 |
| Mega Man X2 | | 5 | 6,300 |
| Mega Man X | | 1 | 9,900 |
| Zelda | | 1 | 10,200 |
| Mario World, Mario Kart, Donkey Kong, Contra, Mega Man X3 | | 0 | 44,400 |

- `scan::rounds` for the SA-1 is in internal RAM now (`overlay.x`): 0.8% less
  time for Kirby's game, and 306 long frames instead of 317.

### Kirby's slow scenes, the same day

In its worst frames (5,279 to 5,294 of the demo) the game takes 5.9% fewer
instructions, with the same pictures and clocks. All 14 games on the frame:
72 of 132,300 pictures late, 21 of them in Kirby (12,000), and no gap in the
sound after a game's start (there were 8 in one scene).

- The loops of both processors read an instruction with one check instead of
  two, and calls within a bank stay in the loop: 4.0%. The overlays have 125
  and 66 KB for that, which the main stack gives (26.6 KB left, 18.7 used).
- `scan::rounds` wanted clocks for the longest round there can be, so the last
  rounds of each turn were single steps: 84 of 131 calls did nothing. Now it
  works a round out and keeps it if it ends in time: 2.0%.
- The painter's core takes over the sound when the ring is below three
  quarters, not half (`EmulatorAudio::is_behind`).

What is left are runs of 5 to 30 frames that take 17 to 19 ms. Tried and not
kept:

- Longer turns of the SA-1 (`TURN_AHEAD`, `MOST_BEHIND`): nothing.
- Finding a wait one round earlier: 1.1%, but the main processor's waits then
  end at other clocks, and Yoshi's Island takes another course.
- Kirby's loop for sprites ($00ACEF) done at once, as the sort is: 1.7% fewer
  instructions, but nothing on the frame. The SA-1's turns are too short: most
  end within a few rounds. The same holds for its other loops, so only
  translating its code would bring much more.
