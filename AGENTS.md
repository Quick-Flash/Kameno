# AGENTS.md

This file provides guidance to Codex (Codex.ai/code) when working with code in this repository.

## What This Project Is

Supren is embedded firmware for an RC radio transmitter, written in Rust using the [Embassy](https://embassy.dev/) async framework. It targets the Adafruit RP2350 Feather board (ARM Cortex-M33, `thumbv8m.main-none-eabihf`).

Hardware: RP2350 + ST7789 240×320 RGB TFT display + 2× MCP23017 I2C GPIO expanders + NeoPixel LED + DFPlayer Mini audio module + USB.

## Commands

All build operations go through `cargo xtask`. The `xtask` alias is defined in `.cargo/config.toml`.

```sh
cargo xtask                         # Interactive menu
cargo xtask build-debug             # Debug build → supren.uf2 + memory analysis
cargo xtask build-release           # Release build → supren.uf2 + memory analysis
cargo xtask build-release-deploy    # Build + flash to device
cargo xtask deploy                  # Flash existing supren.uf2 (auto-detects BOOTSEL mode)
cargo xtask clippy                  # Lint (embedded + xtask, -D warnings)
cargo xtask fmt                     # cargo fmt
cargo xtask test                    # Run tests (supren-core + supren-protocol only)
cargo xtask check-licenses          # Verify MPL-2.0 headers on all files
cargo xtask pre-commit              # Full check: fmt + clippy + test + clean builds + no-panic + licenses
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
    supren-core/      # Hardware-agnostic logic (settings types, IO abstractions, UI data)
    supren-protocol/  # Binary USB protocol (codec, frames, messages, entity descriptors)
    supren-protocol-derive/  # #[derive(Protocol)] proc macro
    supren-settings-macros/  # define_settings! unified macro
    task-runtime/     # Embassy task management macros, CPU monitor
xtask/                # Build tooling (runs on host/native)
```

## Architecture

### Dual-Core Task Model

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

Custom binary protocol over USB CDC serial using COBS framing. The USB task (`tasks/usb_serial.rs`) feeds bytes into `CobsDecoder`, decodes frames, and dispatches:
- Single-response messages (Hello, Get, Set, Describe, Read) → `protocol_handler::handle_request`
- Multi-frame responses handled inline: `GetSchema` streams `EntityInfo` frames then `SchemaDone`; `GetAllSettings` streams `ValueChunk` batches then `GetAllDone`; `GetAllTelemetry` streams live telemetry

`Set { active_profile }` is special-cased to call `set_active_profile()` for atomic profile swap.

### Telemetry

`telemetry.rs` holds `SYSTEM_TELEMETRY`. Uptime is read from the clock on request; `frame_count` counts rendered display frames (incremented by the display task). Exposed via `GetAllTelemetry` using IDs `0x8001` (uptime) and `0x8002` (frame_count).

### Embedded vs. Host Crates

Only `supren-core` and `supren-protocol` are testable on the host (they avoid hardware dependencies). The firmware binary itself (`supren`) is `#![no_std]` and requires the cross-compilation target. `xtask` always runs on native.

## Key Constraints

- **MPL-2.0 header required** on every source file. Template:
  ```rust
  /* This Source Code Form is subject to the terms of the Mozilla Public
   * License, v. 2.0. If a copy of the MPL was not distributed with this
   * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
  ```
- **`memory.x` is the source of truth** for flash layout. If you change `FLASH_SIZE` or `STORAGE_SIZE` in `memory.x`, update both the comment block (parsed by `build.rs`) and the `MEMORY {}` section to stay consistent.
- **Compile-time storage overflow check** in `storage.rs`: `ESTIMATED_FLASH_USAGE <= STORAGE_SIZE`. Adding new settings fields increases `GlobalSettings::POSTCARD_MAX_SIZE` or `Profile::POSTCARD_MAX_SIZE` and may trigger this.
- The `elf2uf2-rs` tool must be installed from the specific git revision in the README (not a released version).
