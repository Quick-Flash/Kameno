<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A3: pinned NES source corrections

Card A3 ([nes-port-plan.md](nes-port-plan.md)), 2026-10-24. The frozen
PeakRacing tree (`vendor/emulators/nes/`, `72326d82`) is unchanged. A pinned
patch is applied to a copy under `target/` at build time, as GB does with
`gb-timing.patch`. The unpatched check stays and stays red.

## What is patched

`tools/emulators/corrections/nes-source.patch` is the two diagnosis patches
concatenated, byte for byte, plus B1a's AHX/TAS hunks in `src/nes_cpu.c`
(regenerated as one `diff -u` per file), and nothing else. It touches two files:

| Correction | File | Defect | Diagnosis |
| --- | --- | --- | --- |
| `shx-shy-page-cross` | `src/nes_cpu.c` | SHY abs,X (`9C`) / SHX abs,Y (`9E`) took H from the indexed address and wrote to `B + I` on a page cross. Fixed: `value = reg & (base_hi + 1)`, cross writes to `(value << 8) \| low`. | [nes-cpu-diagnosis.md](nes-cpu-diagnosis.md) (N1) |
| `ahx-tas-page-cross` | `src/nes_cpu.c` | AHX (SHA) (zp),Y (`93`) / abs,Y (`9F`) and TAS abs,Y (`9B`): same defect as SHX/SHY. Fixed: base = `address - Y`, `value = A & X & (base_hi + 1)` (TAS: `S = A & X`, `S & ...`), cross writes to `(value << 8) \| low`. | [nes-6502-vectors.md](nes-6502-vectors.md#b1a-ahxtas-high-byte-defect-2026-10-24) (B1a) |
| `mapper158-bank-select` | `src/nes_mapper/nes_mapper158.c` | `$8001` stored indexes 12-15 past `bank_values[12]` (UB) and RF was never implemented. Fixed: 0-9 and RF (15) only, RF maps the swappable PRG slot, 10-14 ignored, power-on layout unchanged. | [nes-mapper158-diagnosis.md](nes-mapper158-diagnosis.md) (N2) |

Not patched (left to later cards, as the diagnoses say): mapper 158 K bit, TLSROM-style mirroring and RAMBO-1 IRQ.

## Pins

- `tools/emulators/corrections/nes-source.json`: patch path, input and
  corrected SHA-256 of both patched files, the expected independent pass count
  (17), `trace_changes` (`nes-cpu-07`), and each correction's rule, evidence,
  regression case and diagnosis report.
- `tools/emulators/sources.sha256.json`: new entries for the patch, the
  ledger, both regression cases and `nes-corrected.py`. Every check command
  verifies them; no existing entry changed.

## How `--corrected` works

`cargo xtask emulator-check|emulator-sanitize --console nes --corrected`
routes to `tools/emulators/nes-regressions/nes-corrected.py` (xtask
`emulators.rs`). `check.py` is not modified, so its pin and the unpatched path
are untouched; the script imports it the way `gb-corrections.py` does.

1. Verify `sources.sha256.json`; copy the frozen tree to
   `target/emulators/nes-corrected-tree/`; check both input hashes;
   `git apply` the patch (exact context, no fuzz); check both corrected hashes.
2. Build the runner and the upstream unit suite with check.py's own compile
   commands, frozen tree path swapped for the copy (normal or ASan+UBSan flags).
3. Every NES fixture runs twice (identical trace and serial) and is scored by
   its independent protocol (`$6000` status, `00deb061`). ROMs not in
   `trace_changes` go through check.py's `check_case` unchanged: frozen golden
   match and the corruption control. `nes-cpu-07` must differ from its frozen
   golden. No corrected golden is stored, same as GB.
4. Upstream suite: exit 0 and CSV membership/status equal to
   `expected/nes-unit.json`.
5. Each regression case in `tools/emulators/nes-regressions/` is built with
   the unit flags against both trees: frozen must exit 1 with a `FAIL` line or a
   sanitizer `runtime error`, corrected must exit 0 with `0 failure(s)`.

Reports: `target/emulators/nes-corrected{,-san}/`,
`target/emulators/nes-corrected-results.json`,
`nes-corrected-sanitizer-results.json`.

## Results

| Command | Exit | Independent ROMs | Upstream suite | Regressions |
| --- | --- | --- | --- | --- |
| `emulator-check --console nes` (unpatched) | 1, `nes-cpu-07` | 16/17 | 99 ran / 95 pass / 0 fail / 4 skip | n/a |
| `emulator-sanitize --console nes` (unpatched) | 1, `nes-cpu-07, nes-unit, nes-unit-membership-or-status` | 16/17 | UBSan stop, `nes_mapper158.c:108:13` index 12 | n/a |
| `emulator-check --console nes --corrected` | 0 | 17/17 | 99 / 95 / 0 / 4, membership matches | both PASS |
| `emulator-sanitize --console nes --corrected` | 0 | 17/17 | 99 / 95 / 0 / 4, write storm PASS, no runtime error | both PASS |

The unpatched commands give the same output and the same results JSON before
and after this card. Corrected traces: 16 byte-identical to the frozen C
goldens; `nes-cpu-07` differs and ends `00deb061` (SHA-256 `0d620550…`, the
same trace N1's scratch tree produced).

Regression cases, frozen tree vs corrected tree:

| Case | Frozen, normal | Frozen, sanitized | Corrected (both) |
| --- | --- | --- | --- |
| `shx-shy.c` | exit 1, 2 FAIL (both page-cross cases write `[$0300]=$00`) | same | exit 0, 0 failures |
| `mapper158-rf.c` | exit 1, 3 FAIL (index 12 hits mirroring; RF P=0, P=1) | exit 1, UBSan `nes_mapper158.c:108:13` index 12 | exit 0, 0 failures |

## A4a: corrected translate and accept

Card A4a, 2026-10-24. Same script, two more commands; `check.py`, vendor
bytes, fixtures and goldens are unchanged. Only the `nes-corrected.py` pin in
`sources.sha256.json` changed.

`cargo xtask emulator-translate --console nes --corrected` (needs
`C2RUST` pointing at C2Rust 0.22.1, see [README.md](README.md)):

1. Rebuilds and verifies the corrected tree, writes its compile database
   (check.py's commands, tree path swapped) to `target/emulators/nes-corrected/`.
2. Runs check.py's C2Rust command into
   `target/emulators/nes-corrected-translated/`, appends `[workspace]`.
3. Copies `nes.Cargo.lock` with the package renamed `nes_translated` ->
   `nes_corrected_translated` (C2Rust names the package after the output
   directory; dependencies are identical).
4. Adds the same one-line `include!` of the mapper dispatcher as check.py.
   C2Rust writes the tree's `nes-corrected-tree` directory as
   `nes_corrected_tree`, so the path is found in the generated output.
5. Builds `nes_reference` in debug and release (`--offline --locked`).

The generated Rust differs from the frozen translation in exactly the two
patched files (`nes_cpu.rs`, `nes_mapper158.rs`) plus the crate name in
`nes_reference.rs`.

`cargo xtask emulator-accept --console nes --corrected [--candidate <runner>]...`:

1. Builds the corrected C runner in `target/emulators/nes-corrected-accept/reference/`
   and records its live trace and serial for all 17 ROMs: each run twice
   (identical), right frame count, `$6000` pass (`00deb061`).
2. Every candidate runs every ROM twice (identical trace and serial), then its
   trace must equal the C trace checkpoint for checkpoint (check.py's
   `difference`), serial must be byte-identical, and the pass protocol must
   hold. Corruption control as check.py: one CPU flag (P `^0x10`) flipped in a
   copied first checkpoint must be rejected by the same comparator.
3. Without `--candidate` it builds `supren/crates/supren-nes` (card A4b) in
   debug and release into `target/emulators/nes-corrected-rust/` and checks
   both, as check.py's accept does. Until A4b it fails with
   `Rust library not created yet`.

Report: `target/emulators/nes-corrected-accept/results.json`.

| Command | Exit | Result |
| --- | --- | --- |
| `emulator-translate --console nes --corrected` | 0 | emitted, debug and release build |
| `emulator-accept ... --candidate <translated debug> --candidate <translated release>` | 0 | debug 17/17, release 17/17 match corrected C; 34/34 corruption controls rejected |
| `emulator-accept ... --candidate target/emulators/nes-translated/target/release/nes_reference` (frozen translation) | 1 | 16/17; `nes-cpu-07` rejected at checkpoint 272 |
| `emulator-accept --console nes --corrected` (no candidate) | 1 | `Rust library not created yet` (A4b) |
| `emulator-check --console nes --corrected` | 0 | unchanged, 17/17, results JSON identical |
| `emulator-check --console nes` | 1 | unchanged, only `nes-cpu-07`, results JSON identical |

## B1c: live B flag, no correction

Card B1c, 2026-10-24. BRK/PHP/RTI leave bit 4 (B) in the live P, but no
software path can read it: PHP and BRK push B=1, IRQ and NMI push B=0, and
nothing else reads the live bit; live U is always 1. Proof and reduced case
in [nes-6502-vectors.md](nes-6502-vectors.md#b1c-b-flag-in-live-p-2026-10-24).
So `nes-source.patch`, `nes-source.json`, `nes-regressions/` and every
corrected trace are unchanged; the vector comparator ignores live P bit 4 for
00, 08 and 40 only.

## B1a: AHX/TAS page cross

Card B1a, 2026-10-24. Third correction `ahx-tas-page-cross` in the same patch
and ledger; diagnosis, sources and results in
[nes-6502-vectors.md](nes-6502-vectors.md#b1a-ahxtas-high-byte-defect-2026-10-24).
`src/nes_cpu.c` corrected SHA-256 is now `55d1837d…`; input hashes, the
mapper 158 hunks and `trace_changes` (`nes-cpu-07`) are unchanged. The same
change is in `supren-nes` `nes_cpu.rs`.

| Case | Frozen, normal | Frozen, sanitized | Corrected (both) |
| --- | --- | --- | --- |
| `ahx-tas.c` | exit 1, 4 FAIL (93/9F/9B cross write `[$0300]=$00`; page-`$FF` wrap writes `[$0000]=$01`) | same, no runtime error | exit 0, 0 failures |

Corrected check and sanitize: exit 0, 17/17, unit 99/95/0/4, 3 regressions
PASS. Accept `--corrected`: debug 17/17, release 17/17. All 17 corrected
traces byte-identical to before. Unpatched check unchanged.

## B2a: MMC3B A12 and pre-render clock (2026-10-25)

Pinned patch now also changes `inc/nes_mapper.h`, `src/nes_ppu.c`,
`src/nes_mapper/nes_mapper4.c`, and `src/nes.c`. Physical CPU-driven PPU A12
rises clock shared MMC3B reload/decrement logic; zero after clock asserts IRQ.
Low qualification uses whole-instruction CPU clocks (three-cycle threshold),
not a dot-stepped PPU. Synthetic rendering clock includes pre-render line.
Corresponding Rust edits preserve C behavior, including known timing limits.
See [suite evidence](nes-suites.md#b2a-correction-validation-2026-10-25-accepted).

`mmc3-a12.c` passes 11 checks on corrected C; frozen C fails six, including
manual PPUADDR/PPUDATA IRQs and reload-zero. Corrected check and ASan/UBSan
pass 17/17 plus upstream 99/95/0/4 and four reduced regressions. Existing
17-ROM trace-change list remains only `nes-cpu-07`; B2a changes none of those
traces. Rust debug/release match corrected C 17/17; required CPU vectors
2,420,000/2,420,000 unchanged. System suite improves 36/42 to 40/42; M4
Holy Mapperel screen unchanged. Timing probe status update documented in suite
report; original vendor/goldens unchanged.

## B2b: MMC1 WRAM, CHR-RAM and SUROM (2026-10-25)

Pinned correction adds mapper1 register retention, WRAM gating in mapper1-only
CPU bus paths, 4KB CHR-RAM banking and SUROM outer PRG banking. No generic
mapper callback contract changed. C and Rust follow same deterministic reset
policy. Independent Holy Mapperel SKROM/SNROM/SUROM screens show0000; new
SUROM gate comes from same pinned release. Detailed hashes/limits in
[system suite report](nes-suites.md).

`mmc1-banks.c`: corrected45/45, frozen30 failures. Corrected check and
ASan/UBSan17/17 plus upstream99/95/0/4 and five reduced regressions; replay
17/17 per Rust profile; CPU vectors unchanged. System gate43/43 required.
B2b changes none of original17 ROM traces; existing trace-change list stays
only `nes-cpu-07`. Vendor and original goldens unchanged.

## B6: PPUMASK grayscale and emphasis (2026-10-25)

Pinned C and Rust output conversion now preserve grayscale and NTSC/PAL emphasis
semantics. Integer RGB attenuation is explicit approximation over frozen palette,
not measured analog color. [Color report](nes-colors.md) records independent
82-case regression, source references and exact limits. Normal and sanitized C
gates pass six correction regressions; Rust replay17/17 and system43/43 pass.
All15 commercial smoke runs pass. Ninja Gaiden has62 RGB-only frame changes;
scripted corrected C trace matches new Rust exactly. No original golden changes.

## B5a: PAL header and APU periods (2026-10-25)

Header timing now selects/reset NTSC/PAL in legacy loaders, with dual default
and Dendy rejection matching owned parser. Database region applies before APU
initialization. PAL noise/DMC hardware periods replace NTSC-only lookup for PAL.
Independent reduced C regression fails56 cases frozen and passes143 corrected
assertions; normal/ASan/UBSan gates pass seven regressions and17 fixtures.
Scripted PAL commercial C/Rust outputs match for three Europe titles. NTSC
17-fixture trace-change list remains only nes-cpu-07. Details/source links in
[PAL validation](nes-pal.md). Original vendor/goldens untouched.
