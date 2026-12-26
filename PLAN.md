<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno plan

Pure-Rust firmware (esp-hal, Embassy) for a touchscreen home screen on the
**Waveshare ESP32-P4-WIFI6-Touch-LCD-7B** (chip v3). Photos, music, recipes,
scores, the emulators, Wi-Fi, updates and the Android app all work. This
file holds the decisions and what is open; finished steps, with their
measurements, are in `docs/plan-done.md`.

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
- a decision changes this plan's **Decisions** section.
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
  For unattended runs, cap the monitor time
  (`timeout 20 espflash monitor ...`) and grep for the milestone's log line.
- Each firmware prints one line per milestone check, tagged so it can be
  grepped (e.g. `MILESTONE core1 alive`), so most checks need no human.

## Decisions

1. **CrowPanel:** branch `crowpanel-idf` keeps the working ESP-IDF build,
   frozen. What happens to it long term is decided later. `main` does not
   need to keep it building.
2. **Wi-Fi/BLE:** Wi-Fi runs through the C6 with our own Rust ESP-Hosted
   host (`platform-p4/src/wifi.rs`). BLE goes over the same link when it
   comes; a minimal amount of ESP C library code is acceptable for it.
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

## C still in use

| C piece | Where | Why | How it goes away |
|---|---|---|---|
| ROM code | Chip mask ROM | First-stage boot, built into the chip | Never: it is silicon |
| Second-stage bootloader | Prebuilt ESP-IDF bootloader that espflash writes | Loads the app from the partition table. The `esp-bootloader-esp-idf` crate is Rust; it only describes our app to this bootloader | Later: a Rust bootloader, if one supports the P4 or we write one |

## Open work

### Tasks

- [ ] BLE over the C6 link: gamepads, and setting the frame up from a phone
      (stubs in `platform-p4/src/gamepad.rs`; USB controllers are done).
      The C6 has Bluetooth LE only: Xbox Series pads can work, probably also
      later Xbox One and Stadia pads and some 8BitDo ones. Switch Pro,
      Joy-Con, PS4 and PS5 pads use Bluetooth Classic and never will; for
      those, a USB adapter (such as 8BitDo's, untested) that shows up as a
      wired pad. Needs pairing, a pairing screen and a check of the input lag
      beside Wi-Fi; the button setup screen carries over.
- [ ] `[lead]` Why two of the three 7B panels (e8:f6:0a:ec:22:62,
      e8:f6:0a:ec:20:68) take no DCS command over DSI. The picture is turned
      in software, so nothing depends on it. What was tried and what is
      left to try: `docs/plan-done.md`, step 16.
- [ ] SNES: 60 fps of game logic and at the panel. All 14 games run and
      average 59.7 to 60.0 of both (2026-12-26, recorded play on the frame).
      Left:
      1. Single dips. Kirby's demo is up to 15% of a frame too slow in
         runs of five frames (its object sort is done at once now, see
         `cpu/scan.rs`, which cut the sound gaps by two thirds), Star
         Fox has frames of 21 to 23 ms in most scenes, and Yoshi's Island
         and Doom a few of up to 26 ms. (New Super FX code froze them for
         up to 56 ms, and is spread over frames now: `BLOCK_DELAY`.)
      2. More play than the recordings have: bosses, RPG battles, Zelda's
         rooms, the later stages of the games with chips, two players.
      3. When the painter is a frame late, it draws half of the changed
         lines (`Painter::halve`). Look at that in motion, in Mario RPG.

### For the user

In `HUMAN-QUEUE.md`.

### Later, roughly by value

1. Dim the screen at night (the clock is there: `kameno-app/src/clock.rs`).
2. Keep the score keeper's game across a power cut.
3. A code shown on the frame before `POST /wifi` is accepted: today any
   device on the network can change the frame's Wi-Fi.
4. Battery: tell USB-only (no cell) and charging apart from a full cell,
   e.g. a reading that stays over 4.15 V and never drops; show a plug
   instead of "100%".
5. The frame checks GitHub for updates itself (HTTPS on the device).
6. esp-hal: on chip v3 `set_pad_hold` writes the v1 HP_SYS registers (lost
   in deep sleep); fix it in `vendor/esp-hal` (LP_SYS `pad_rtc_hold_ctrl`)
   and report upstream. `platform::battery` works around it.
7. Port the no-panic prover to RISC-V so it covers the whole firmware.
8. A Rust bootloader, in place of ESP-IDF's.

## Sources

- esp-hal: <https://github.com/esp-rs/esp-hal>
- esp-hal MIPI-DSI gaps: <https://github.com/esp-rs/esp-hal/issues/6769>
- Waveshare 7B docs: <https://docs.waveshare.com/ESP32-P4-WIFI6-Touch-LCD-7B>
- Waveshare 7B BSP: <https://components.espressif.com/components/waveshare/esp32_p4_wifi6_touch_lcd_7b>
- ESP-IDF spike results: `docs/esp32p4-port-plan.md`
