<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# B1: 6502 single-step vectors

Card B1 ([nes-port-plan.md](nes-port-plan.md)), 2026-10-24. **Result: FAIL.**
The harness runs, but 453,312 of the 2,560,000 cases cannot be presented to
the core without changing emulation code. Among the cases it can run, 15
non-probe opcodes fail. Nothing in `supren-nes` emulation code, `vendor/`,
`check.py`, `fixtures.json`, `expected/` or existing pins changed.

## Source and pins

- [SingleStepTests/65x02](https://github.com/SingleStepTests/65x02), MIT,
  `nes6502/v1`. It is the 2A03 core with decimal mode disabled.
- Revision `2f6980a2d95757486c7bee24355c360e40e2a224` (main, 2025-05-10),
  `nes6502/v1` tree `a8c25b6cbaccbe61cd280554ab047f070e8e7fe4`.
- 256 files of 10,000 cases each (2,560,000 total, about 1.1 GB). The pinned
  file-hash manifest is the SHA-256 of the sorted `"<file> <sha256>\n"` lines:
  `4227dd280a1541eb111954c04d6bc459f089c5441b76da5b2c48ce29318050f1`.
- `nes6502.py` checks revision, tree, file count and manifest before every
  `test`. The test checks the file count and 10,000 cases per file.
- New `sources.sha256.json` entries: `tools/emulators/nes6502.py`,
  `supren/crates/supren-nes/src/cpu_test_bus.rs`, `cpu_vectors.rs`.

## Setup

```sh
python3 tools/emulators/nes6502.py fetch   # once: sparse, blobless clone into target/emulators/nes6502-source
python3 tools/emulators/nes6502.py test    # optimized debug (opt-level 3 + debug assertions), then release (panic=abort)
```

Downloads stay under `target/`. `supren-nes` has no JSON dependency and B1
may not edit its `Cargo.toml`, so `cpu_vectors.rs` contains a small strict
reader for this one schema. It panics on unknown keys, escapes or
out-of-range numbers.

## Harness

The core has no test bus hook, and B1 may not add one. `cpu_test_bus.rs`
connects a flat 64 KiB array through mapper callbacks the core already calls:
`mapper_read_prg`/`mapper_write` (`$8000-$FFFF`),
`mapper_read_sram`/`mapper_sram` (`$6000-$7FFF`, with `sram` left null), and
`mapper_read_apu`/`mapper_apu` (`$4020-$5FFF`). The bus pointer is stored in
`mapper_data`, which no mapper uses here. `$0000-$1FFF` is the core's 2 KiB
`cpu_ram`, mirrored, and the harness writes it directly.

Each case:

1. Classify the case. It is **unreachable** if any listed address (initial
   RAM, final RAM or bus cycle) falls in `$2000-$401F`, because those go to
   PPU/APU/joypad code with no hook. It is also unreachable if two listed
   addresses alias in mirrored RAM. Unreachable cases are counted, never
   skipped silently, and they fail the test.
2. Zero `cpu_ram` and the flat cells the previous case touched. Load initial
   RAM and A, X, Y, S, P and PC. Clear `cycles`, `irq_nmi`, `irq_nmi_delay`,
   `irq_pending` and the APU `irq_line`.
3. Call `nes_opcode(nes, 1)`, which runs exactly one instruction (the loop
   runs while `1 > cycles`). Elapsed cycles are `cycles + 1`.
4. Compare A, X, Y, S, PC and P exactly, every final RAM entry, and the
   elapsed cycles against `len(cycles)`. Check for **stray writes**: all of
   `cpu_ram` must equal the final RAM image (unlisted cells stay zero), and
   every hooked write must go to a listed address.

The PPU's 16 CHR/nametable pointers point into `ppu_vram`. A wrong core can
still touch an unlisted `$2007` alias (the JAM cases do), and without real
storage that crashes with a null dereference instead of scoring as a failure.

**Bus cycle order is not compared.** The core cannot expose it without
changing emulation code. Internal RAM accesses (`nes_read_cpu_inner`'s RAM arm,
`(zp,X)`/`(zp),Y` pointer fetches and stack pushes/pulls) read and write
`cpu_ram` directly with no hook. The core also does not model per-cycle bus
operations such as RMW double writes or idle-cycle reads. Only hooked accesses
could be logged, which would be a partial order, so B1 does not claim a
bus-cycle comparison.

## Results

`python3 tools/emulators/nes6502.py test`, exit 1 in both profiles. Counts are
identical in both profiles:

| | Run | Passed | Failed | Unreachable |
| --- | --- | --- | --- | --- |
| Non-probe (251 opcodes) | 2,067,409 | 1,942,291 | 125,118 | 442,591 |
| Probes (5 opcodes) | 39,279 | 23,995 | 15,284 | 10,721 |
| Total | 2,106,688 | 1,966,286 | 140,402 | 453,312 |

236 of the 251 non-probe opcodes pass every reachable case (registers, memory,
stray writes and cycle count).

Test-body time (excluding compilation): **1.42-1.60 s optimized debug,
1.23-1.24 s release**. That is well under the ~10 s target. The whole command,
including cached builds and the manifest hash of 1.1 GB, took about 29 s.
Full logs: `target/emulators/b1/after-vectors.log`.

### Real failures (non-probe)

Each opcode below fails every reachable case unless a count is given. Each
reduced case is the first failure in the file. Values are hex; `ram` lists
`(address, value)`.

**Root cause 1: P bit 4 (B) kept in the status register.** 00 BRK (7,680/7,680),
08 PHP (8,700/8,700), 40 RTI (3,805/7,594, the cases whose pulled byte has bit
4 set). In every one of these cases, only P bit 4 differs. PC, S, A, X, Y,
memory and cycles all match. BRK and PHP set B in the live P (`nes_brk`,
`nes_php`). RTI keeps the pulled bit 4 (`nes_rti` forces U but does not clear
B, whereas `nes_plp` does both). The vectors keep bit 4 unchanged
(BRK/PHP) or clear it (RTI).

```text
00 a9 d3  initial  PC=76c2 S=16 A=c2 X=84 Y=42 P=a1 ram=[(76c2,00) (76c3,a9) (76c4,d3) (fffe,53) (ffff,d2) (d253,4a)]
          expected PC=d253 S=13 P=a5 ram +[(114,b1) (115,c4) (116,76)] cycles=7
          actual   PC=d253 S=13 P=b5 (memory equal)                 cycles=7
08 7e 48  initial  PC=b944 S=c8 A=46 X=2a Y=60 P=a4 ram=[(b944,08) (b945,7e) (b946,48)]
          expected PC=b945 S=c7 P=a4 ram +[(1c8,b4)] cycles=3
          actual   PC=b945 S=c7 P=b4 (memory equal) cycles=3
40 7d 48  initial  PC=0584 S=f8 A=a7 X=53 Y=1a P=e2 ram=[(584,40) (585,7d) (586,48) (1f8,de) (1f9,df) (1fa,c6) (1fb,09) (9c6,45)]
          expected PC=09c6 S=fb P=ef cycles=6
          actual   PC=09c6 S=fb P=ff cycles=6
```

The live B bit may be unobservable. PHP and BRK push it as 1, and NMI/IRQ
pushes clear it. That has not been proven for every path, so these remain
failures.

**Root cause 2: JAM/KIL opcodes run the next instruction.** 02, 12, 22, 32,
42, 52, 62, 72, 92, B2, D2, F2 (each about 8,700 reachable, all fail). The
dispatch `match` has an empty arm for them: no cycles are added, so
`nes_opcode` fetches and runs the byte after the JAM. The vectors stop with
PC = JAM + 1 after 11 bus cycles. Real hardware freezes until reset.

```text
02 2  initial  PC=ec8b S=82 A=c2 X=28 Y=a0 P=75 ram=[(ec8b,02) (ec8c,80) (fffe,f4) (ffff,ad)]
      expected PC=ec8c (registers otherwise unchanged) cycles=11
      actual   PC=ec8e (ran 80 = NOP #imm)              cycles=2
```

Some JAM cases also show stray writes or changed A/X/P, depending on what the
following byte does.

**Harness limit: unreachable cases.** 453,312 cases (17.7%) list an address in
`$2000-$401F` or a RAM alias pair. Every opcode has some, from 1,175 cases
(`0B`) to 3,363 (`6C`). The card gate needs these to run. That requires a
`#[cfg(test)]` bus hook in `nes_cpu.rs` (as GB's `bus.rs` calls
`sm83_test_bus`), and B1 may not add it.

### Probes

Only the five unstable opcodes from the card are probes. They are run and
scored, but they do not gate the test.

| Opcode | Run | Passed | Failed | Unreachable | Reason |
| --- | --- | --- | --- | --- | --- |
| 8B ANE (XAA) | 8,750 | 6,783 | 1,967 | 1,250 | `A = (A \| M) & X & imm`, where M is an analog constant that varies by chip and temperature. The vectors use M = `$EE`; the core uses `$FF` (`nes_xaa`). |
| AB LXA | 8,788 | 4,916 | 3,872 | 1,212 | Same unstable M: `A = X = (A \| M) & imm`. The vectors use `$EE`; the core implements plain LAX #imm (M = `$FF`). |
| 93 SHA (zp),Y | 7,185 | 4,057 | 3,128 | 2,815 | The high-byte AND and the page-cross target are unstable on hardware (RDY/DMA timing). The core also has A1's AHX defect. |
| 9B TAS abs,Y | 7,232 | 4,048 | 3,184 | 2,768 | Same family as SHA, and it also writes S = A & X. A1's AHX/TAS defect applies. |
| 9F SHA abs,Y | 7,324 | 4,191 | 3,133 | 2,676 | Same as 93. |

Notes for B1a on 9F/93/9B: the reduced failures match A1's diagnosis. The
core takes H from the already-indexed address and writes to `B + Y` on a page
cross. The vectors write `A & X & (base_hi + 1)` to
`(value << 8) | low`.

```text
93 1  initial  PC=6834 A=c9 X=70 Y=fd ram=[(6834,93) (6835,18) (18,8b) (19,70) (7088,32)]
      expected write [4088]=40; actual write [7188] (stray), [4088]=00
9b 2  initial  PC=fbf5 S=a1 A=55 X=37 Y=b6 ram=[(fbf5,9b) (fbf6,8a) (fbf7,cc) (cc40,d7)]
      expected S=15, write [0540]=05; actual S=15, write [cd40] (stray), [0540]=00
9f 1  initial  PC=bcce A=dd X=8b Y=8f ram=[(bcce,9f) (bccf,ca) (bcd0,03) (0359,a7)]
      expected write [0059]=00; actual write [0459]=01 (stray in RAM)
```

Reachable page-crossing cases are 93: 3,380, 9B: 3,440 and 9F: 3,381. The
failure counts are a little lower. That fits crossing cases where
`A & X & (H+1)` happens to equal the indexed high byte. B1a should confirm the
failures are exactly the crossing cases.

## Proposed cards (one per root cause)

- **B1b. Test bus hook for the 6502 vectors.** Tier `strong`, needs a user or
  plan decision because it edits `nes_cpu.rs`. Add a `#[cfg(test)]`-only flat-bus
  hook to `nes_read_cpu_inner`, `nes_write_cpu` and the direct `cpu_ram`
  accesses (zero-page pointers, stack), as GB's `bus.rs`/`sm83_test_bus`. Production
  code stays unchanged, and the accept gate stays 17/17 with byte-identical
  traces. Then all 2,560,000 cases run, and a bus-cycle comparison can be
  measured (it will need its own diagnosis: no dummy cycles are modeled).
- **B1c. P bit 4 diagnosis (BRK, PHP, RTI).** Tier `strong`. Decide whether
  the live B bit is architecturally unobservable in this core (audit every
  path that pushes or reads P). If it is, document a comparator rule with that
  proof. If it is not, propose a pinned source correction as in A3.
- **B1d. JAM/KIL diagnosis.** Tier `strong`. The 12 halt opcodes run on into
  the next instruction. Decide the target behavior (freeze as hardware does,
  or match the vectors' PC+1 / 11-cycle model), and propose a pinned
  correction with a regression case.
- **B1a** (existing) handles 93/9B/9F as above.

## Before/after records

- Before: `tools/emulators/nes6502.py` did not exist.
  `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console nes --corrected`
  gave debug 17/17 and release 17/17 (exit 0, 32 s).
  `cargo test -p supren-nes --lib` ran 0 tests (0 passed, 0 failed, 0 ignored).
- After: the accept gate is still 17/17 in debug and release.
  `cargo test -p supren-nes --lib` reports 0 passed, 0 failed, 1 ignored (the
  vector test, which runs only through `nes6502.py`). `cargo xtask check-licenses`
  passes. Logs: `target/emulators/b1/`.
