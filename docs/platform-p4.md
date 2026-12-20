<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# platform-p4: the interface kameno-app runs on

`p4/rust/platform-p4` replaces `p4/rust/platform-idf` (ESP-IDF + FreeRTOS +
the C shim) with bare esp-hal. It keeps `platform-idf`'s module names, types
and function signatures, so `kameno-app` changes only in its imports
(`platform_idf::` becomes `platform::`, a renamed dependency on
`platform-p4`) and its entry point. PLAN.md step 3.

## Start-up

`kameno-p4` (the binary) owns `main`:

1. `esp_hal::init` at 400 MHz.
2. `platform::init(peripherals)`: logger, PSRAM heap, time driver
   (SYSTIMER alarm0), and `board::install` of the board's peripherals into
   statics.
3. Start core 1 with `CpuControl::start_app_core`, which calls
   `kameno_app::core_entry(1)`; core 0 calls `kameno_app::core_entry(0)`.

`kameno_app::core_entry(core) -> !` is the old `supren_core_entry`, now a
plain Rust function (no `extern "C"`). `kameno-app` becomes an `rlib`.

## Peripherals behind `init()` calls

`platform-idf` drivers had `init()` with no arguments because ESP-IDF owned
the hardware. To keep those signatures, `board::install(BoardPins)` moves
the peripherals into a static once at start-up, and each driver's `init()`
takes its part out (a second `init()` of the same driver returns an
error). The I2C bus (GT911 now, ES8311 in step 8) stays in a static
blocking mutex shared by its users: `board::with_i2c(|bus| ...)`.

## Modules

| Module | Contents | Status |
|---|---|---|
| `executor` | SMP executor workers, `__pender`, `CORES`, `idle_us`, `sleeps` | Done (step 3) |
| `time` | embassy-time driver on SYSTIMER alarm0 | Done |
| `heap` | esp-alloc in PSRAM, `heap_stats()` | Done |
| `logger` | `init(level)`, `I (ms) target: msg` over USB-Serial-JTAG | Done; gains the level argument |
| `board` | `Display` (3 PSRAM buffers, `back_buffer`, async `present`), `FrameBuffer` and its blits, `Touch`, `TouchPoint`, `MAX_TOUCH_POINTS`, `EspError`, `Blend`, `scanout_frames`, `presented_frames`, `PPA_SCALE_US`, `PPA_BLEND_US`, `install`, `with_i2c` | Wraps `display.rs`, `touch.rs`, `backlight.rs` |
| `gfx` | `PsramBuf`, `Image`, `Region`, `Foreground`, `blend_half_keyed_raw`, `decode_jpeg`, `JpegError`, `fitted`, `fitted_turned`, `init`, `take_times` | Software: JPEG decode with `zune-jpeg`, CPU scaling. PPA (esp-hal SRM) in step 9 |
| `dma` | `DmaCopier`, `RectCopier` | CPU copies for now, same signatures |
| `offload` | `run`, `run_on`, `IO`/`NET`/`DEEP` lanes with job counters | No thread: runs the closure inline. Call sites go later |
| `storage` | `PartitionFlash` (`NorFlash`) | Step 5; until then `open()` fails |
| `sd` | `SdCard` (`BlockDevice<512>`) | Step 7; until then `init()` fails |
| `audio` | `Audio` | Step 8; until then `init()` fails |
| `net`, `wifi`, `gamepad`, `ota` | as in platform-idf | Stubs that fail (wireless and OTA come later, PLAN.md "Later") |
| `ffi::HeapStats`, `core_id`, `cycles`, `now_us`, `heap_stats` | as in platform-idf | `ffi` keeps only the `HeapStats` type |
| `task_runtime_hooks` | `__kameno_*` hooks for `task-runtime` | Same code as platform-idf |

A stub returns the module's error type (`EspError(-1)` or equivalent) from
its `init`/`open`, so `kameno-app`'s existing "unavailable" paths run. Stubs
log once at `warn` level, naming the plan step that replaces them.
