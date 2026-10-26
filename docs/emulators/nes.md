<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES work cards

**N1 diagnosis ready; library import blocked.** Keep PeakRacing provisional.
Read [host contract](README.md) first. Source defects must not become hidden
exceptions in Rust acceptance. End-to-end card sequence (N1 → device) with
model routing: [nes-port-plan.md](nes-port-plan.md).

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

## Source candidates (reviewed 2026-10-24)

PeakRacing/nes stays the selected source; this review records alternatives and
assets, it does not substitute a core. Facts below are from each repository's
README as of the review date (unverified claims marked); recheck the license
file at the pinned revision before any import.

| Project | License | Shape | Status (per README) | Use here |
| --- | --- | --- | --- | --- |
| [PeakRacing/nes](https://github.com/PeakRacing/nes) (C) | Apache-2.0 | Scanline PPU, built for speed on MCUs | 16/17 independent ROMs; SHX/SHY page-cross store and mapper158 UB (N1/N2) | **Selected**, after N1/N2 repairs |
| [henrikpersson/potatis](https://github.com/henrikpersson/potatis) | MIT | `mos6502` crate + `nes` core; RP2040 + ST7789 target | Core "very incomplete"; RP2040 ~5 FPS after overclock and moving display to core 1; heap 135 KB (243 KB with two framebuffers); mappers 0–4 | Reference only (embedded split, display offload) |
| [kamiyaowl/rust-nes-emulator-embedded](https://github.com/kamiyaowl/rust-nes-emulator-embedded) | MIT | Rust core called from C; `minimal/` and `stm32f7/` | STM32F7 part marked TODO; no FPS figures | Reference only (profiling notes) |
| [rib/nes-emulator](https://github.com/rib/nes-emulator) | MIT | Separate core crate (no I/O) + egui UI | Cycle-accurate CPU and PPU; DMA "some bugs"; PAL incomplete; mappers 0,1,2,3,4,7,66 + NSF; `no_std` not mentioned | Fallback source if PeakRacing repairs fail; CPU-budget risk |
| [koute/pinky](https://github.com/koute/pinky) | MIT / Apache-2.0 | `mos6502` + `nes` crates; libretro | Cycle-accurate-ish; most unofficial opcodes missing; no MMC3 (mappers 0,1,2,7,30) | Test assets: `nes-testsuite`, `rp2c02-testsuite` (Visual2C02-generated PPU cases) |
| [dustinbowers/nes-emulator](https://github.com/dustinbowers/nes-emulator) | **None visible** | `nes-core` crate; single-step and test-ROM runners | CPU/PPU/APU marked complete; mappers 0–4; AccuracyCoin partial | Not usable until a license exists |
| [Nicolfo/nes-emulator](https://github.com/Nicolfo/nes-emulator) | **GPL-3.0** | Single crate with frontend | Claims 43 mappers + expansion audio, 140/140 AccuracyCoin (author's claim, against an older version; the suite now has 147 tests) | Host-only differential oracle, never linked into firmware |

Decisions this implies:

- **License.** Supren is MPL-2.0. GPL-3.0 code (Nicolfo, like Mesen2) may run as
  a separate host test oracle but must not be compiled into firmware or crates
  that ship. A repository without a license file is not usable at all.
- **Speed.** The GB integration showed the per-dot work is what costs on
  the RP2350: a dot-stepped PPU is ~89,342 steps per NTSC frame, and at
  275 MHz even ~50 cycles per step is the whole frame budget before the CPU
  and APU. Cycle-accurate cores (rib, Nicolfo, Pinky) therefore need a
  host-measured cycles-per-frame estimate before being considered for the
  device; PeakRacing's scanline renderer is the reason it was selected.
- **Embedded ports are not a base.** Potatis (5 FPS on RP2040, incomplete
  core, heap-allocated framebuffers) and the STM32 project (unfinished) show
  the same design pressures Supren already solved for GB (core split, display
  on the other core); they offer no accuracy or speed to inherit.
- **Coverage.** MMC3 (mapper 4) is required for the large catalog (SMB3,
  Kirby's Adventure, Mega Man 3–6); Pinky lacks it.
- **Test assets worth adding** after N3: Pinky's PPU suites (MIT/Apache),
  [AccuracyCoin](https://github.com/100thCoin/AccuracyCoin) as a scored probe
  (not a gate for a scanline core), and 65x02 SingleStepTests (already
  planned). A different source would need its own baseline card; switching is
  a user decision recorded here, not an implementer's.

## Supren integration notes (from the GB work)

For the later integration card, not for N1–N3:

- **Memory.** NES state is small (2 KB CPU RAM, 2 KB CIRAM, 256 B OAM, 32 B
  palette, up to 8 KB PRG-RAM and 8 KB CHR-RAM): it fits the `ActiveGame`
  slot that GB's 50 KB machine already sizes. PRG and CHR ROM stream from the
  SD card through the GB page cache and `GB_CACHE_EXTRA` pool; CHR reads
  (~80 per scanline) go through the same last-page fast path. Measure the
  working set with input (`miss_bursts`-style), not attract mode.
- **Picture.** 256×240 (224 visible on NTSC) at 6-bit palette indices is
  ~43 KB as a full packed frame against GB's 17 KB; the beam-shared frame
  (`beam.rs`) or a line ring can avoid holding all of it. Display fit (crop
  vs scale) is an integration decision.
- **Pacing and sound.** Reuse the GB runner (60.10 Hz NTSC instead of
  59.73 Hz), the catch-up and sound-skip rules, and the 2048-frame ring with
  the mixer voice (APU at 44.1 kHz or the core's native rate).
- **Measurement.** Reuse `gb-play-device`'s approach (`#input`, `#profile`,
  slow-frame classification) behind a diagnostics feature, as for GB.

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
