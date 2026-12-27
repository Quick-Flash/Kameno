# Public GB/GBC tests for Mario, Pokémon and Zelda support

No commercial ROM dumps are required for this workflow. Contributors download
public test ROMs, build the project's host runner, and check upstream results.
Passing these tests is evidence about features used by games; it does not prove
that every title, region, revision, scene or peripheral works.

## Reproduce

Requires Python 3 and the project's Rust toolchain. Populate Cargo dependencies
with `cargo fetch --manifest-path firmware/Cargo.toml` first if needed. No external ROM assembler is required.
From repository root:

```sh
python3 tools/emulators/gb/gb-public-coverage.py fetch
python3 tools/emulators/gb/gb-public-coverage.py build
python3 tools/emulators/gb/gb-public-coverage.py run --candidate target/emulators/gb-rust/debug/gb_reference --candidate target/emulators/gb-rust/release/gb_reference
```

`fetch` uses the existing SHA-256-pinned v7.0 public-suite bundle and verifies
all 123 selected ROM hashes. `build` builds debug and release through Cargo,
with the existing host-only `panic=abort` release override. Frozen C sources,
reference harness and expected outputs remain unchanged.

`run` checks explicit upstream register/serial/status expectations. It writes
per-case results, ROM hashes, candidate binary hashes, manifest hash and frame
budgets to `target/emulators/gb-public-coverage.json`. Use `--out PATH` to retain
separate reports. Exit 0 means every selected case passed; exit 1 means at
least one case did not pass; invalid/missing inputs produce an error and leave report marked incomplete.
**Current emulator is expected to exit 1.** Failures are diagnostic work items,
not accepted replacements for upstream expectations.

Gate input and failure-handling tests:

```sh
python3 -B tools/emulators/gb/test_gb_public_coverage.py
```

Library tests cover persistence, bank selection and system transitions:

```sh
cargo test --manifest-path firmware/Cargo.toml -p kameno-gb --lib
```

Existing frame-continuation testing additionally uses public fixture ROMs and
any cached Mooneye ROMs. It checks internal state/battery restore, not an
in-game save menu or crash-safe filesystem storage:

```sh
python3 tools/emulators/check.py emulator-fetch --console gb
python3 -B tools/emulators/gb/gb-state-roundtrip.py --frames 120 --candidate target/emulators/gb-rust/release/gb_reference
```

## Current result after regular MBC1 banking fix

Public gate now passes **88/123 in debug and release**, up from 86/123.
MBC1 rises from **10/13 to 12/13**; no previously passing case is lost.
The `rom_8Mb` and `rom_16Mb` cases now pass. Remaining non-passes comprise
16 explicit failures and 19 runs without a pass signature within the budget.
The historical table below records the first measurement.

Mode 1 now maps the lower ROM window through the upper bank register while
retaining both bank registers in the upper window. Byte, word and DMA reads
share the mapping, including reads across the ROM-window boundaries.
Six new unit tests cover both modes, all bank register combinations, ROM-size
masking, wide reads, actual DMA reads and save/restore with mode 1 active.
Unit result: 68 passed, 2 existing external-vector tests ignored.

[Mooneye rom_8Mb](https://github.com/Gekkio/mooneye-test-suite/blob/main/emulator-only/mbc1/rom_8Mb.s)
and [rom_16Mb](https://github.com/Gekkio/mooneye-test-suite/blob/main/emulator-only/mbc1/rom_16Mb.s)
contain the expected bank tables and identify testing on a flash cartridge
with a genuine MBC1B1 chip. Compiled ROM hashes stay pinned in the public gate.

Remaining MBC1 failure is `multicart_rom_8Mb`: MBC1M compilation cartridges use
different bank wiring. This change does not add multicart detection or wiring.
Save-state version remains 2; battery version remains 1; no fields changed.

Regression checks remain passing: corrected C replay 16/16 per profile,
CGB-C STOP gate 11/11 per profile, audio 24/24 per profile and save continuation
168/168 (42 ROMs × 4 points, release, 120 frames). Broader DMA results are
unchanged: SameSuite 4/4 and Gambatte 109/229.

## First measured result, 2026-10-22

Both debug and release produce the same per-case outcomes:

| Feature group | Pass / selected | Relevance |
| --- | --- | --- |
| CPU, interrupt and OAM DMA | 22/36 | Instruction/bus timing and shared console behavior |
| Timer | 14/14 | Game and audio timing |
| MBC1 | 10/13 | Cartridge ROM/RAM bank behavior |
| MBC5 | 8/8 | Cartridge ROM bank behavior; no claim about all MBC5 features |
| DMG PPU timing | 2/12 | Scanline timing, STAT, LCD enable/disable |
| CGB LCD/speed | 2/12 | Window/STAT and speed-switch interactions |
| Basic CGB DMA | 4/4 | Aligned transfers, continuation and cancellation |
| Audio | 24/24 | Blargg DMG/CGB sound singles |
| **Total** | **86/123** | **Feature coverage, not percentage of games supported** |

The 37 non-passes comprise 18 explicit failure signatures and 19 runs without
a pass signature within the pinned budget. The latter need diagnosis; this
report does not claim all 19 finished and reported failure. Register-based
cases run 600 frames, Blargg sound cases 1200. Passing singles does not prove
sample-level audio accuracy. Four basic DMA passes do not supersede the
broader 109/229 Gambatte DMA result in the hardware validation report.

CGB-B/C/E labels identify upstream expected hardware behavior. Our core has
DMG/CGB mode selection, not independent physical revision configurations.
A ROM supporting multiple CGB revisions runs once, rather than counting the
same execution three times. Different B/C versus E expectation ROMs remain
separate cases.

## Public sources and uncovered work

- [Mooneye](https://github.com/Gekkio/mooneye-test-suite): CPU/interrupt/timer,
  PPU and mapper checks. Manifest pins selected compiled ROMs from the bundle;
  bundle changelog identifies Mooneye `8d742b9d55`.
- [AGE](https://github.com/c-sp/age-test-roms): hardware-tested window/STAT and
  speed-switch cases with model applicability in filenames.
- [SameSuite](https://github.com/LIJI32/SameSuite): basic CGB DMA cases.
- [Blargg](https://github.com/retrio/gb-test-roms): DMG/CGB sound singles.
- [DMG Acid2](https://github.com/mattcurrie/dmg-acid2) and
  [CGB Acid2](https://github.com/mattcurrie/cgb-acid2): existing public graphics
  fixtures in the project's emulator checks. Not part of this 123-case gate.
- [Mealybug](https://github.com/mattcurrie/mealybug-tearoom-tests): further
  pixel/window/register timing tests; screenshot automation remains separate.
- [rtc3test](https://github.com/aaaaaa123456789/rtc3test): public MBC3 RTC tests
  for Pokémon's clock requirements. Already in the bundle, but requires menu
  inputs and screenshot comparison; not automated by the current runner.
- [MBC3 Tester](https://github.com/EricKirschenmann/MBC3-Tester-gb): public MBC3
  banking test requiring screenshot comparison. Bundle documentation says it
  was not tested on physical hardware; do not call it a hardware oracle.

Remaining coverage gaps include automated MBC3/RTC ROM results, gameplay input,
serial-link trading/battling, elapsed time while powered off, durable device
storage, target-game gameplay and actual RP2350 execution. Public tests can
exercise these components, but commercial-game compatibility remains a
separate validation step. Keep game dumps local; share test scripts, ROM
identities and diagnostic results.
