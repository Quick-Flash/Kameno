# AGENTS.md

This file provides guidance to Codex (Codex.ai/code) when working with code in this repository.

## What This Project Is

Kameno is firmware for a touchscreen home screen (photo frame, games and
emulators, recipe helper, more) on ESP32-P4 HMI panels. It is a fork of
Supren, RC radio transmitter firmware. The ESP32-P4 build lives in `p4/` (see
`p4/README.md`, `docs/esp32p4-port-plan.md`); the frozen CrowPanel (chip v1.3)
ESP-IDF build is on branch `crowpanel-idf`. The direction is a mostly
pure-Rust esp-hal build for chip v3 boards (Waveshare ESP32-P4-WIFI6-Touch-LCD-7B
first).

The rest of this file describes the inherited Supren radio firmware, which is
still in the tree until it is pruned. Supren is embedded firmware for an RC radio transmitter, written in Rust using the [Embassy](https://embassy.dev/) async framework. It targets the Adafruit RP2350 Feather board (ARM Cortex-M33, `thumbv8m.main-none-eabihf`).

Hardware: RP2350 + ST7789 240×320 RGB TFT display + 2× MCP23017 I2C GPIO expanders + NeoPixel LED + DFPlayer Mini audio module + USB.

## Commands

All build operations go through `cargo xtask`. The `xtask` alias is defined in `.cargo/config.toml`.

```sh
cargo xtask                         # Interactive menu
cargo xtask build-debug             # Debug build → supren.uf2 + memory analysis
cargo xtask build-release           # Release build → supren.uf2 + memory analysis
cargo xtask scheduler-compare       # Build-only scheduler option comparison → target/scheduler-comparison/
cargo xtask build-release-deploy    # Build + flash to device
cargo xtask deploy                  # Flash existing supren.uf2 (auto-detects BOOTSEL mode)
cargo xtask clippy                  # Lint (embedded + xtask, -D warnings)
cargo xtask fmt                     # cargo fmt
cargo xtask test                    # Host tests: cyw43, embassy-executor, supren-build, task-runtime, supren-core, supren-games, supren-render, supren-protocol, supren-settings-model
cargo xtask no-panic [--verbose] [--upgrades]  # Enforce panic-policy.toml and prove #[no_panic] against firmware ELFs
cargo xtask unused-deps              # Fail on declared dependencies that no build or source uses
cargo xtask check-licenses          # Verify MPL-2.0 headers on all files
cargo xtask pre-commit              # Full check: fmt + clippy + unused-deps + test + clean builds + no-panic + licenses
cargo xtask clean                   # Remove target/, supren.uf2, memory.map
```

Run a specific crate's tests directly:
```sh
cargo test -p supren-core
cargo test -p supren-protocol
```

## Workspace Layout

```
supren/               # Firmware binary (no_std, thumbv8m target)
  src/
    main.rs           # Entry point: clock config, dual-core setup, task spawning
    tasks/storage.rs  # Flash storage + mutex-protected AppCache snapshots
    protocol_handler.rs # USB protocol request dispatcher
    telemetry.rs      # System telemetry (uptime, frame count)
    driver/           # Low-level hardware drivers (MCP23017, DFPlayer, NeoPixel)
    tasks/            # Embassy async tasks (display, mcp23017, usb_serial, etc.)
  crates/
    supren-core/      # Hardware-agnostic logic (settings types, IO abstractions, UI, audio codec)
    supren-protocol/  # Binary USB protocol (frames + CRC, postcard message bodies, session engine, entity descriptors)
    supren-settings-macros/  # define_settings! unified macro and #[derive(Protocol)]
    supren-math/      # f32 math replacing libm (FPU-backed sqrt/floor/..., sin/cos/atan2/exp approximations)
    supren-no-panic/  # #[no_panic] / #[panic_unproven] attribute macros for the panic policy
    games/            # Games (checked by the panic policy)
    supren-games-macros/ # define_games! macros
    render-engine/    # Strip-buffer rendering, text, glyph cache
    task-runtime/     # Embassy task management macros, CPU monitor
supren-gui/           # Host app (settings, files, telemetry over the USB protocol)
supren-build/         # Build tooling library (xtask, no-panic prover, unused-deps)
xtask/                # Build tooling (runs on host/native)
docs/                 # Design notes: protocol-improvements.md, panic-free-progress.md, math-benchmarks.md, stack-budget.md
```

## Architecture

### Dual-Core Task Model

`SUPREN_TELEMETRY_CORES=2|4` selects accounting capacity at compilation (default 2).
Experimental compact scheduling uses `SUPREN_STATIC_SCHEDULER=1`. Additional
xtask options are `SUPREN_STATIC_NOTIFY=generic|broadcast`,
`SUPREN_STATIC_FINISH=live|direct`, `SUPREN_BOOT_STORAGE=static|stack`,
`SUPREN_STATIC_TRACE=generic|context`, `SUPREN_TASK_STORAGE=image|zero`, and
`SUPREN_STATIC_SIGNALS=generic|fixed`;
the optimized selections imply compact scheduling. Static boot storage remains
the default. Stack startup borrows core 0's stack while keeping task/timer control
permanent. See `docs/static-dual-core-scheduler.md` for measurements and remaining
validation. `cargo xtask scheduler-compare` archives the reference, each of the
three follow-up experiments, their combination, and the zero-storage/fixed-signal
pair under `target/scheduler-comparison-next/`, and
restores default queue firmware without flashing hardware.
Use `cargo xtask scheduler-compare --only zero-fixed` for a filtered reference/candidate
comparison with separate reports and the same default restoration.

Core 0 starts both Embassy executors. Send tasks are placed across both cores at
wake time; scheduler work stealing may move them. Hardware tasks that are not
`Send` stay on core 0. Diagnostics record physical execution core and task
migrations, so no task list here implies fixed core affinity.

Tasks are defined with macros in `main.rs`:
```rust
define_display_task!(spi = SPI0, ...);
define_mcp23017_task!(i2c = I2C1, ...);
```

Then spawned with `spawn_all_tasks_core!`.

### Settings & Storage

Settings are defined **once** using `define_settings!` in `supren-core/src/settings.rs`. This single macro invocation generates everything:
- `GlobalSettings` and `Profile` structs with `const_default()`, `validate()`, `set_<field>()` setters
- `AppCache` struct (`global_settings: GlobalSettings`, `active_profiles: Profile`)
- `ALL_SETTING_DESCRIPTORS` static — protocol descriptors sorted by entity_group
- `StorageEntity` impls — GlobalSettings key=1, Profile key=2 (instanced, 64 slots)
- `dispatch_get(id, cache)` — offset-based read via entity_group match
- `validate_setting(id, bytes)` — calls SettingDescriptor::validate_bytes
- `apply_global_settings_setting(id, bytes, &mut GlobalSettings)` — unsafe offset memcpy
- `apply_profiles_setting(id, bytes, &mut Profile)`
- `find_setting_descriptor(id)` and `all_setting_descriptors()`

Flash storage uses the `sequential-storage` crate (key-value map in `PERSISTENT_FLASH`, last 16 KB of 8 MB flash). Layout is parsed from `supren/memory.x` by `build.rs`, which emits `storage_config.rs`.

### AppCache (Owned Snapshots)

`tasks/storage.rs` holds one `AppCache` behind a short cross-core blocking mutex. Readers copy full snapshots or selected fields; references never escape the lock. `StorageMutation` separately serializes asynchronous writers across the complete read/modify/queue/publish transaction. No flash I/O runs while the blocking cache lock is held.

`CACHE_UPDATE_COUNT` increments after publication. Display uses one coherent snapshot for settings, active profile, and selection.

- `refresh_cache()` loads persisted values during initialization.
- `update_and_queue_global_settings` and `update_and_queue_profiles` enqueue before publishing; rejection leaves cache unchanged.
- `set_active_profiles` waits for accepted writes, loads destination, then queues selection and publishes under the mutation guard.
- Flash sync counts queued and in-flight writes. Failed writes remain reported until reboot; empty queue alone is not durable completion.

### USB Protocol

Custom binary protocol over USB CDC serial: COBS-framed `[msg_type, seq, len, payload, crc16]`, with each payload the postcard encoding of a body struct from `supren-protocol/src/body.rs` that firmware and `supren-gui` share. See `docs/protocol-improvements.md` for the wire format, the message-to-body table, how to add a message, and host transport guarantees. `LogMessage` carries raw defmt bytes. `HelloResp` carries `PROTOCOL_VERSION`, currently kept at 1 by project decision; update firmware and GUI together.

The USB task (`tasks/usb_serial.rs`) feeds bytes into `CobsDecoder`, decodes frames, and dispatches:
- Single-response messages (Hello, Get, Set, Describe, Read) → `protocol_handler::handle_request`
- Multi-frame responses handled inline: `GetSchema` streams `GroupInfo`/`EntityInfo` frames then `SchemaDone`; `GetAllSettings` streams `ValueChunk` batches then `GetAllDone`; `GetAllTelemetry` streams live telemetry

`Set { active_profile }` is special-cased to call `set_active_profile()` for atomic profile swap.

### Telemetry

`telemetry.rs` holds `SYSTEM_TELEMETRY`. Uptime is read from the clock on request; `frame_count` counts rendered display frames (incremented by the display task). Exposed via `GetAllTelemetry` as a `ValueChunk` with IDs `0x8001` (uptime), `0x8002` (frame_count), `0x8005`/`0x8006` (core 0/1 CPU load, ×10) and `0x8007`/`0x8008` (core 0/1 scheduler overhead, ×10). The constants live in `protocol_handler.rs` and `supren-gui/src/build_panel/telemetry.rs`.

### Embedded vs. Host Crates

The hardware-independent crates (`supren-core`, `supren-protocol`, `supren-games`, `supren-render`, `task-runtime`) and the build tooling (`supren-build`, `xtask`) are tested on the host; `cargo xtask test` runs them all. Host tests of firmware sources need a platform pender for `embassy-executor` (`platform-std` + `executor-thread`), set in the crate's dev-dependencies. The firmware binary itself (`supren`) is `#![no_std]` and requires the cross-compilation target. `xtask` always runs on native.

## Key Constraints

- **No unused dependencies** (`cargo xtask unused-deps`, part of `pre-commit`): every declared dependency must be used. The check combines every real build (each host member with `--all-targets --all-features`; the firmware for both feature sets), reporting a dependency only if all builds that compile its package find it unused, with a source-text check for dependencies rustc cannot see because another dependency also loads them. A dependency that only enables a feature, or is used by sources a test pulls in with `#[path]`, is never named in its own package: list it in that manifest with the reason: `[package.metadata.unused-dependencies] ignore = ["name"]`. Vendored crates (`vendor/`) are not checked.
- **Panic policy** (`panic-policy.toml`; checked paths currently include `games`, `render-engine`, `supren-math`, `supren-protocol`, `task-runtime`, and parts of `supren-core` and `supren`): in paths marked `checked`, every function needs `#[no_panic]` (proven) or `#[panic_unproven(reason = "...")]` (documented debt) or `#[panic_boundary(reason = "...")]` (not proven, but direct calls into it don't fail a `#[no_panic]` caller; adds `#[inline(never)]`; only for calls into code outside the policy that can't be proven, such as card I/O or emulator cores, never a shortcut for provable code; reported in its own section, unused ones flagged, indirect calls still unverified; see `docs/panic-free-progress.md`). `cargo xtask no-panic` builds the shipping and diagnostics firmware (profiles `panic-check` and `panic-check-diagnostics`, with function merging and LLVM tail merging disabled so identical functions or identical panic blocks can't hide each other), reads their DWARF in-process (needs only `llvm-objdump`: `rustup component add llvm-tools`), and fails if any `#[no_panic]` function contains a panic site, including calls into code that may panic. Overflow is not checked (release has overflow checks off). When changing the instruction classification in `no_panic.rs`, remember Thumb-2 predication (`popls`, `bleq`) and test against real disassembly shapes. `async fn` can't be proven (its future has a resume trap and awaits outside code), so keep parsing and validation in synchronous `#[no_panic]` helpers (see `audio_codec/wav_stream.rs`). Detector tests: `supren-build/tests/fixtures/panic_fixture` is a tiny `no_panic` firmware built like the real one (`build-std`, immediate-abort). Its `fail_*` functions must be reported and its `ok_*` functions proven, and `src/no_panic/fixture_tests.rs` checks that against `panic_fixture.elf` on every test run. To cover a new panic shape, add a probe (plus a call from `_start`) and run `cargo xtask regen-panic-fixture`. `cargo xtask pre-commit` also rebuilds the fixture with the current toolchain (`cargo test -p supren-build -- --ignored`), which catches a compiler update lowering panics in a shape the detector misses. DWARF matching has its own fixture: `dwarf_fixture.rs` (rebuild command in its header).
- **No `libm`**: use `supren_math` (`floor`, `sqrt`, `sin`, `cos`, `atan2`, `exp2`, ...). `libm` computes `sinf`/`cosf` in `f64`, which the FPU runs in software, and it carries bounds checks the prover cannot discharge. `libm` stays a dev-dependency of `supren-math` for its accuracy tests only. Accuracy and estimated cycle costs are in `docs/math-benchmarks.md`.
- **No new `heapless` collections**: use a plain array plus a length, accessed with `get`/`get_mut`/`first_chunk`. `heapless::Vec` and `String` remain in older code (games, UI pages, tasks) and are being removed as files are touched.
- **Make checks unnecessary, don't add them**: prefer exact-size array types, `NonZero` divisors, `& mask` indexing and slice patterns over `if` guards, and `unsafe` with a documented invariant (see `SettingsState`, `EntityPool`) over a check that only exists to appease the prover. Each replacement should leave code size and speed the same or better.
- **Line endings are LF.** Files are stored with LF. Windows tools and Python text-mode writes produce CRLF; write files with `newline=""` or check `git ls-files --eol -m` for `w/crlf` before finishing.
- **MPL-2.0 header required** on every source file. Template:
  ```rust
  /* This Source Code Form is subject to the terms of the Mozilla Public
   * License, v. 2.0. If a copy of the MPL was not distributed with this
   * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
  ```
- **`memory.x` is the source of truth** for flash layout. If you change `FLASH_SIZE` or `STORAGE_SIZE` in `memory.x`, update both the comment block (parsed by `build.rs`) and the `MEMORY {}` section to stay consistent.
- **Compile-time storage overflow check** in `storage.rs`: `ESTIMATED_FLASH_USAGE <= STORAGE_SIZE`. Adding new settings fields increases `GlobalSettings::POSTCARD_MAX_SIZE` or `Profile::POSTCARD_MAX_SIZE` and may trigger this.
- The `elf2uf2-rs` tool must be installed from the specific git revision in the README (not a released version).
