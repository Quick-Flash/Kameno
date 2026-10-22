<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES work cards

**N1 diagnosis ready; library import blocked.** Keep PeakRacing provisional.
Read [host contract](README.md) first. Source defects must not become hidden
exceptions in Rust acceptance.

## Frozen evidence

PeakRacing/nes `72326d82d642c78717a111629c8e04dbae39e8d0`, Apache-2.0.
Exact original core/test files preserved in `vendor/emulators/nes/`.
Independent fixtures from `christopherpow/nes-test-roms`
`95d8f621ae55cee0d09b91519a8989ae0e64753b`:
16 `instr_test-v5/rom_singles/` ROMs plus `apu_test/rom_singles/1-len_ctr.nes`.
All selected ROMs mapper0, NTSC. Required CPU tests include undocumented opcodes.
Audio test remains separately declared accuracy probe; currently passes.

Host `sizeof(nes_t)=254952`, including 245760-byte ARGB8888 frame. ROM/CHR,
SRAM and mapper storage allocate separately. This deliberately preserves host
source configuration; these numbers are not target memory budgets.

Results before Rust import:

- Independent ROMs: **16/17 pass**, required `nes-cpu-07` fails.
- Failure reports `9C SYA abs,X` and `9E SXA abs,Y` in `07-abs_xy`.
  RAM terminal signature `01 de b0 61`, where status 1 means failure.
- Upstream normal suite: **99 run, 95 pass, 0 fail, 4 skip**. Skips are
  frame-skip variant, two ROM-stream variants, commercial-ROM corpus state
  round-trip. Exact membership/status pinned in `expected/nes-unit.json`.
  Synthetic smoke exercises 194 mapper implementations without commercial ROMs.
- ASan/UBSan independent ROM runs show same CPU failure; mapper write-storm
  aborts on out-of-bounds access in mapper158. Fatal UBSan remains enabled.
- Actual C2Rust core + all configured mappers + APU builds debug/release after
  explicit generated module-wiring correction. Both Rust runners match every
  frozen C checkpoint for all 17 ROMs, including same required CPU failure.
  This proves translation path, not NES correctness.

NES uses scanline approximation. Existing CPU/PPU/APU upstream tests are useful
regression coverage, not independent hardware oracles. PAL, mapper1/2/3/4/7
hardware correctness, PPU timing, and broader audio remain unvalidated.

## N1 — diagnose independent CPU failure

Ready for bounded Luna investigation; no source changes authorized by this card.
Output scope: `docs/emulators/nes-cpu-diagnosis.md` and reduced diagnostic files
under `target/emulators/nes-diagnosis/`. Preserve all frozen inputs.

```sh
cargo xtask emulator-check --console nes
```

Expected exit 1: only required `nes-cpu-07` fails; upstream suite 99/0/4.
Reports: `target/emulators/nes/nes-cpu-07.serial`, `.trace`, `unit.log`,
`target/emulators/nes-results.json`.

Inspect `src/nes_cpu.c`: `nes_abx2`, `nes_aby2`, `nes_shy`, `nes_shx`,
opcode cases `0x9c`, `0x9e`. Read pinned fixture source at
`https://github.com/christopherpow/nes-test-roms/blob/95d8f621ae55cee0d09b91519a8989ae0e64753b/instr_test-v5/source/07-abs_xy.s`.
Compare base-address high byte, index carry, written value and destination for
page-crossing stores. Produce reduced concrete registers/base/index/address/
expected-byte/actual-byte case. Explain smallest proposed fix and which related
opcodes share calculation. Do not change expected ROM status or weaken test set.

Gate: diagnosis reproduces failure and proposes bounded source patch plus
independent regression. Source patch, revised C baseline and SHA inventory
need separate reviewed card before Rust library import. Do not edit frozen
vendor source as part of diagnosis.

## N2 — diagnose mapper158 undefined behavior

Ready after N1 report; same read-only source rule. Output
`docs/emulators/nes-mapper158-diagnosis.md` plus target scratch artifacts.

```sh
cargo xtask emulator-sanitize --console nes
```

Expected exit 1. Inspect `target/emulators/nes-san/unit.log`: mapper write-storm
reaches `src/nes_mapper/nes_mapper158.c:108`, index **12** outside
`bank_values[12]`. `bank_select & 0x0f` permits 12–15 and both branches currently
write same array. Determine board's valid register semantics from primary
documentation; propose correct treatment and reduced write sequence. Do not
arbitrarily mask to array length, enlarge array, or disable UBSan to hide bug.

Gate: documented correct semantics and smallest patch/regression proposal.
Source repair stays separate from translation. Normal C tests passing do not
waive sanitizer failure. Additional defects exposed after repair need their own
reduced cases, not broad speculative mapper rewrites.

## N3 — standalone Rust import (not ready)

Blocked until required independent CPU case passes and configured mapper suite
is sanitizer-clean, with reviewed/pinned source fixes and regenerated C
expectations. Then create `supren/crates/supren-nes` and thin `nes_reference`
binary, preserve core CPU/PPU/APU and mapper behavior, and run
`cargo xtask emulator-accept --console nes` in debug/release. No source-choice,
license, mapper scope, or hardware accuracy decision belongs to unattended port.
