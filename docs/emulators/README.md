<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Emulator development

[Game Boy](gb.md) · [GBA](gba.md) · [NES](nes.md) · [PICO-8](pico8.md) · [SNES](snes.md)

[Game link](link.md) · [its plan](link-multiplayer-plan.md)

Run host tests from `firmware/`. Change package to select another core.

```sh
cargo test --locked --target x86_64-unknown-linux-gnu -p kameno-gb
```

GBA and SNES use separate host examples, `headless` and `snes_headless`, to avoid
overwriting each other in Cargo’s shared target directory.

C references under `tools/emulators/reference/` run on host only.
From repository root, verify frozen sources and build both comparison runners.

```sh
cd tools/emulators
python3 -c 'import check; check.verify_sources(); check.build("gb"); check.build("nes")'
```

Use `python3 tools/emulators/check.py --help` from root for fixture commands.
Historical validation reports include retired Supren commands and measurements
on older hardware. Use current package names and host tests above.

## Replay pinned test ROMs

Run from repository root. Fetch verifies fixture checksums before saving files
under `target/emulators/fixtures/`.

```sh
python3 tools/emulators/check.py emulator-fetch
python3 tools/emulators/gb/gb-public-coverage.py build
python3 tools/emulators/gb/gb-corrections.py \
  --candidate target/emulators/gb-rust/debug/gb_reference \
  --candidate target/emulators/gb-rust/release/gb_reference
```

Expect 16 Game Boy cases to match corrected C in each profile. Test fixture
validation separately with `python3 tools/emulators/gb/test_gb_corrections.py`.

## NES regression baseline

```sh
python3 tools/emulators/nes/nes-corrected.py emulator-accept --console nes --corrected
```

Expected exit status is 1 with **5/17 match corrected C** per profile.
Rust keeps APU quarter counter separate from frame sequencer. This changes
audio sample hash in 12 cases. Check that all other fields still match,
then verify all 68 Rust trace and serial outputs against pinned baseline.

```sh
cd target/emulators/nes-corrected-accept
sha256sum -c --quiet ../../../tools/emulators/nes-rust-baseline.sha256
```

Expect exit status 0 and no output. Replay covers mappers 0, 1, 2, 3, 4, 7
and 9. Also run host tests for `kameno-nes` when changing mappers.
