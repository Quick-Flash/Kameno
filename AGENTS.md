# AGENTS.md

Guidance for coding agents working in this repository.

## What This Project Is

Kameno is firmware for a touchscreen home screen (photo frame, music, games
and emulators, recipes, score keeper) on ESP32-P4 HMI panels, in pure Rust on
esp-hal and Embassy. The board is the Waveshare ESP32-P4-WIFI6-Touch-LCD-7B
(chip v3). It began as a fork of Supren (RC radio firmware for the RP2350);
the radio code is gone. The frozen
CrowPanel (chip v1.3) ESP-IDF build is on branch `crowpanel-idf`.

- [Roadmap](ROADMAP.md) tracks open work and hardware validation.
- [Documentation](docs/README.md) covers builds, board facts, updates and performance.
- Firmware workspace includes crates in `shared/` and `tools/signing/`.
  Keep companion in its separate workspace. Emulator references live in `tools/emulators/reference/`.
- Keep running firmware pure Rust. Ask before introducing C dependencies.

## Commands

```sh
cargo xtask                 # numbered menu from repository root
cargo xtask pre-commit      # local checks, no flashing or commits
cargo xtask --help          # list tasks without prompting

cd firmware
cargo kameno                 # firmware (release, build-std)
cargo rescue                 # rescue app
cargo test --target x86_64-unknown-linux-gnu -p <crate>   # host tests
cargo clippy --target x86_64-unknown-linux-gnu -p <crate> --all-targets
```

CI (`.github/workflows/ci.yml`) runs the host tests of the hardware-free
crates and the companion app, builds firmware and rescue, and signs releases. Companion app:
`companion/README.md`.

## Key Constraints

- **MPL-2.0 header required** on every source file:
  ```rust
  /* This Source Code Form is subject to the terms of the Mozilla Public
   * License, v. 2.0. If a copy of the MPL was not distributed with this
   * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
  ```
- **Line endings are LF.** Check `git ls-files --eol -m` for `w/crlf`.
- **No unused dependencies**: every declared dependency must be used. One
  needed only for a feature or a side effect is imported as `use x as _;`
  with a comment saying why.
- **No `libm`**: use `kameno_math` (`floor`, `sqrt`, `sin`, `cos`, `atan2`,
  `exp2`, ...). `libm` computes in `f64` in software on these FPUs.
  Accuracy and costs: `docs/performance/math.md`.
- **No new `heapless` collections**: a plain array plus a length, accessed
  with `get`/`get_mut`. Older code still has some.
- **Panics**: firmware code avoids them (no `unwrap`, indexing only where
  the bound is evident, `get` otherwise). The `#[no_panic]` attributes from
  `kameno-no-panic` remain in `kameno-math` and `kameno-protocol`, but their
  prover ran on the old ARM build only; porting it to RISC-V is in ROADMAP.md.
- **Memory**: no allocation per request or per frame; allocate once in
  PSRAM and keep it. Statics and task futures live in internal RAM after
  `.bss`, and whatever remains is core 0's stack: put large state in PSRAM
  (`Box::new_zeroed` in an `#[inline(never)]` function). The heartbeat log
  shows `stack c0 used/total`.
- **Secrets**: never commit Wi-Fi credentials or the update signing key,
  and never publish a build made with `KAMENO_WIFI_*` set.
