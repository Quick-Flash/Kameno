<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES

Core lives in [firmware/emulators/nes](../../firmware/emulators/nes).
[Runtime adapter](../../firmware/runtime/src/games/nes.rs) connects it to display,
audio, input and storage.

- [Mapper design](nes-mappers.md) and [mapper 158 diagnosis](nes-mapper158-diagnosis.md)
- [CPU behavior](nes-cpu-diagnosis.md) and [6502 vectors](nes-6502-vectors.md)
- [Reference corrections](nes-corrections.md) and [system suites](nes-suites.md)
- [Color](nes-colors.md), [PAL](nes-pal.md) and [benchmarks](nes-benchmarks.md)

## Frozen evidence

PeakRacing/nes `72326d82d642c78717a111629c8e04dbae39e8d0`, Apache-2.0.
Exact original core/test files preserved in `tools/emulators/reference/nes/`.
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
