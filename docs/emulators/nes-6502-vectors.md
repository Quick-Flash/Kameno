<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# B1: 6502 single-step vectors

## B1a: AHX/TAS high-byte defect (2026-10-24)

Card B1a ([nes-port-plan.md](nes-port-plan.md)). **Result: PASS.** `93`, `9F`
and `9B` are corrected as a pinned source correction (`ahx-tas-page-cross`)
and moved from the probe list into the gate; each passes 10,000 / 10,000.
Only these three opcodes' value and address logic changed.

### Diagnosis

| Opcode | Core (frozen and A3-corrected C, `supren-nes`) | Vectors |
| --- | --- | --- |
| `93` SHA/AHX (zp),Y | `nes_ahx(nes_izy2)`: writes `A & X & (final_hi + 1)` to `ptr + Y` | `A & X & (ptr_hi + 1)`; on a cross, to `(value << 8) \| low` |
| `9F` SHA/AHX abs,Y | `nes_ahx(nes_aby2)`: same, final = `base + Y` | same, H from the operand |
| `9B` TAS abs,Y | `nes_tas(nes_aby2)`: `S = A & X` (correct), writes `S & (final_hi + 1)` to `base + Y` | `S = A & X`; `S & (base_hi + 1)`, same cross rule |

This is A1's SHX/SHY defect ([nes-cpu-diagnosis.md](nes-cpu-diagnosis.md)):
H comes from the already-indexed address, and a page cross writes to `B + Y`
instead of replacing the address high byte by the value. Without a cross both
formulas agree, so before the fix every failure was a crossing case. `S = A & X`
was already right: S matched in every failing case, and the failures were the
written byte and address only (B1 reduced cases above).

Crossing cases that already passed (82 / 65 / 60 for 93 / 9B / 9F) are
exactly those where the old and the hardware write coincide, recomputed from
the vector files:

- **`value == H`** (61 / 49 / 41): `A & X & H = H`, so the hardware target
  `(value << 8) | low` equals `B + Y`, and the old byte `A & X & (H + 1)`
  happens to equal `H` too.
- **base page `$FF`** (21 / 16 / 19): H = `$00`, so the hardware writes `$00`
  to `$00xx`, which is also `B + Y`; the old byte `A & X & $01` is `$00` when
  bit 0 of `A & X` is clear.

### Stable or unstable

Gate, for all three. Sources:

- NESdev wiki, [Programming with unofficial opcodes](https://www.nesdev.org/wiki/Programming_with_unofficial_opcodes)
  (SHX/SHY): the value is ANDed with "high byte of literal address +1" unless
  DMC DMA interrupts on the 4th clock, and "in case there's a page crossing,
  the high byte of the computed address is ANDed with X regardless of what RDY
  does". [CPU unofficial opcodes](https://www.nesdev.org/wiki/CPU_unofficial_opcodes)
  (oldid 23975) only lists `93 9B 9F` as AHX/TAS and says the "less stable
  instructions" differ slightly between NMOS cores; it gives no formula.
- [masswerk 6502 instruction set](https://www.masswerk.at/6502/6502_instruction_set.html):
  SHA "A AND X AND (H+1) -> M", TAS "A AND X -> SP, A AND X AND (H+1) -> M",
  same note as SHX/SHY: "sometimes 'AND (H+1)' is dropped, page boundary
  crossings may not work" (the value becomes the address high byte).
  [oxyron opcode matrix](https://www.oxyron.de/html/opcodes02.html) (linked
  from the NESdev page) groups AHX/SHX/SHY/TAS as "unstable in certain
  matters", not as "highly unstable" like ANE/LXA.
- "No More Secrets" (groepaz) was not reachable: the cpcwiki copy is behind a
  Cloudflare challenge, the oric.org and hitmen copies return 404.

The documented instability is the `& H` drop when RDY stalls the CPU (DMA)
on the 4th cycle. Without DMA the result is deterministic and is the same
rule A3 already gates for SHX/SHY on blargg's `07-abs_xy` evidence. The
single-step vectors run with no DMA and match that rule in all 30,000 cases.
ANE/LXA (`8B AB`) stay probes: their magic constant is analog and differs by
chip. The emulator models no DMA stall for these opcodes, the same as SHX/SHY.

### Correction

`nes_ahx` and `nes_tas` derive the base as `address - Y`. Their only callers
pass `base + Y` (`nes_aby2`) or `ptr + Y` (`nes_izy2`), so this recovers the
operand or pointer without touching the addressing helpers or the dispatch.
Then `value = A & X & (base_hi + 1)` (TAS: `S & ...` after `S = A & X`), and a
cross writes to `(value << 8) | (address & $FF)`. Cycles unchanged. Same
change in `nes-source.patch` (C) and `supren-nes` `nes_cpu.rs`. Regression
case `tools/emulators/nes-regressions/ahx-tas.c` (cross / no cross per
opcode, plus a page-`$FF` wrap): frozen exit 1, 4 FAIL (the three crosses
write `[$0300]=$00`, the wrap writes `[$0000]=$01`); corrected exit 0, normal
and sanitized.

### Results

`python3 tools/emulators/nes6502.py test`, identical counts in both profiles:

| | Before | After |
| --- | --- | --- |
| Exit | 0 | 0 |
| Gating run / passed / failed | 2,390,000 / 2,390,000 / 0 | 2,420,000 / 2,420,000 / 0 |
| Probes run / passed / failed | 170,000 / 28,620 / 141,380 | 140,000 / 13,323 / 126,677 |
| 93 / 9B / 9F | probes, 5,100 / 5,072 / 5,125 pass | gate, 10,000 each |

| Command | Before | After |
| --- | --- | --- |
| `emulator-check --console nes --corrected` | exit 0, 17/17, unit 99/95/0/4, 2 regressions PASS | exit 0, 17/17, unit 99/95/0/4, 3 regressions PASS |
| `emulator-sanitize --console nes --corrected` | same, 2 PASS | same, 3 PASS, no runtime error |
| `emulator-accept --console nes --corrected` (`CARGO_PROFILE_RELEASE_PANIC=abort`) | debug 17/17, release 17/17 | debug 17/17, release 17/17 |
| `emulator-check --console nes` (unpatched) | exit 1, only `nes-cpu-07` | identical, results JSON byte-identical |

Corrected ROM traces changed: none (all 17 traces and serial files
byte-identical; no test ROM executes `93 9B 9F`), so `trace_changes` stays
`nes-cpu-07`. Pins changed: `nes-source.patch`, `nes-source.json`,
`cpu_vectors.rs`; new: `ahx-tas.c`. Logs: `target/emulators/nes-b1a/`.

## B1c: B flag in live P (2026-10-24)

Card B1c ([nes-port-plan.md](nes-port-plan.md)). **Result: PASS.** The live
B bit is provably unobservable to emulated software, in the frozen C, the
corrected C (A3 patch, which does not touch P) and `supren-nes`. Path chosen:
comparator rule, no source correction. No emulation code, patch, ledger,
regression case, trace or `vendor/` byte changed.

### Diagnosis

On hardware B exists only in the byte pushed to the stack. The core keeps it
in the live P: BRK and PHP set it (`nes_brk`, `nes_php`), RTI keeps the
pulled bit 4 (`nes_rti` forces U only). PLP clears it.

Software can read P only through a stack push. Every read of the whole P
byte in `nes_cpu.c` (and the C2Rust lines in `nes_cpu.rs`) was audited:

| Site | C | Rust (`nes_cpu.rs`) | Pushed bit 4 | Pushed bit 5 |
| --- | --- | --- | --- | --- |
| PHP | `nes_php` | `nes_php`, push at line 1775 | forced 1 | forced 1 |
| BRK | `nes_brk` | `nes_brk`, line 1885 | forced 1 | live U |
| NMI | `nes_nmi` | `nes_nmi`, line 2428 | forced 0 | forced 1 |
| IRQ | `nes_opcode` IRQ poll | `nes_opcode`, line 3755 | forced 0 | forced 1 |

Every other P read masks to one flag (branches, ADC/SBC/ROL/ROR carry-in,
`prev_I`) or rewrites P with a mask that only passes bits 4 and 5 through
unchanged (`0x7D` NZ, `0x3D` BIT, `~(C|V|N|Z)`, `~(C|N|Z)`, single-flag
SET/CLR). `NES_CPU_B` and the `B` bitfield are never read (one commented-out
debug `printf`). Nothing outside the CPU reads P except the save state
(`nes_state.c`/`.rs`, round trip) and host output (`nes_test_trace`, the
`nes_reference` trace line). So live bit 4 never reaches a pushed byte, a
flag decision or memory: PHP and BRK push 1, IRQ and NMI push 0, whatever
the live bit is.

Bit 5: power-on (`nes_cpu_init`) sets U; PLP and RTI force it; no instruction
clears it, and reset leaves P alone. So live U is always 1, and BRK, the one
push that does not force it, pushes 1. Only a hand-made save state could load
U=0. In the vectors, no initial P (all 2,560,000 cases) has bit 5 clear, and
no 00/08/40 case has bit 4 set in the initial or final P.

The live bit is host-visible only: the trace's `P` field and the vectors'
final P. Both C trees and `supren-nes` agree, so the ROM traces and accept
already match, and correcting it would change every trace that passes
through a BRK, PHP or RTI for no software-visible effect.

### Reduced case

`target/emulators/nes-b1c/b-flag-probe.c` (scratch, not pinned) is built
with the regression harness of `nes-corrected.py` against both trees,
normal and ASan+UBSan. It sets up each path that leaves live B=1 (or tries to
clear U), lets the next push happen, and checks the pushed byte, which is
what a handler reads with `PLA` or `TSX`/`LDA $0101,X`:

```text
PASS PHP pushed byte                    live P=24 pushed=30 (want B=1 U=1)
PASS PHP then IRQ                       live P=24 pushed=20 (want B=0 U=1)
PASS BRK pushed byte                    live P=24 pushed=34 (want B=1 U=1)
PASS BRK then NMI                       live P=24 pushed=24 (want B=0 U=1)
PASS RTI(B=1) then IRQ                  live P=25 pushed=21 (want B=0 U=1)
PASS RTI(B=1) then NMI                  live P=24 pushed=24 (want B=0 U=1)
PASS PLP(B=1) then PHP                  live P=30 pushed=30 (want B=1 U=1)
PASS PLP(U=0) then BRK                  live P=34 pushed=30 (want B=1 U=1)
PASS RTI(U=0) then BRK                  live P=34 pushed=34 (want B=1 U=1)
0 failure(s)
```

Identical output and exit 0 on frozen, frozen sanitized, corrected and
corrected sanitized. "live P" is read after the step, so where an interrupt
followed, its own push has already cleared B; `PLP(U=0) then BRK` shows the
live B=1 the vectors flag (`P=34`, pushed `30`). An IRQ handler never sees
B=1, a BRK handler never sees B=0, and U is never pushed as 0. No correction
is needed, so there is no regression case.

### Rule

`cpu_vectors.rs` (comparator path only): `LIVE_B_RULE = [00, 08, 40]`. For
those opcodes only, a difference in live P bit 4 alone is accepted; every
other P bit, the registers, the pushed byte (memory), stray writes and the
cycle count are still compared exactly. Every other opcode still fails on a
bit 4 difference (`P bit 4 only`). The test prints how many cases pass only
through the rule.

### Results

`python3 tools/emulators/nes6502.py test`, identical counts in both profiles:

| | Before | After |
| --- | --- | --- |
| Exit | 1 | 0 |
| Non-probe run / passed / failed | 2,390,000 / 2,365,012 / 24,988 | 2,390,000 / 2,390,000 / 0 |
| Probes run / passed / failed | 170,000 / 28,620 / 141,380 | unchanged |
| 00 / 08 / 40 | 0 / 0 / 5,012 of 10,000 pass | 10,000 each; rule used in 10,000 / 10,000 / 4,988 |

Probes are unchanged (the rule does not cover them). B1's own gate (every
non-probe case passes) is now met; B1a's 93/9B/9F stay probes (B1a, above,
later moved them into the gate).

Gate commands, before and after (identical):

| Command | Result |
| --- | --- |
| `emulator-check --console nes --corrected` | exit 0, 17/17, unit 99/95/0/4, both regressions PASS |
| `emulator-sanitize --console nes --corrected` | exit 0, 17/17, unit 99/95/0/4, both regressions PASS |
| `emulator-accept --console nes --corrected` (`CARGO_PROFILE_RELEASE_PANIC=abort`) | exit 0, debug 17/17, release 17/17 |
| `emulator-check --console nes` (unpatched) | exit 1, only `nes-cpu-07`, 16/17 |

Corrected ROM traces changed: none. Pins: `cpu_vectors.rs` only. Logs:
`target/emulators/nes-b1c/`.

## B1b: test-only bus hook and JAM probes (2026-10-24)

Card B1b ([nes-port-plan.md](nes-port-plan.md)). **Result: PASS** (card
gate). All 2,560,000 cases now run. The only non-probe failures are B1c's
P bit 4 set. B1's own gate (every non-probe case passes) stays red until B1c
and B1a land. Sections after this one are B1's record; where they say a case
is unreachable or the bus order cannot be seen, this section replaces them.

**Hook.** `cpu_test_bus.rs` holds a thread-local flat 64 KiB bus, as GB's
`sm83_test_bus`. `cpu_vectors.rs` activates it for one `nes_opcode` call
with a guard. `nes_cpu.rs` gets `#[cfg(test)]` hook points only (88 inserted
lines, no production line changed):

- `nes_read_cpu_inner` and `nes_write_cpu`: whole map at the top, so
  `$0000-$FFFF` is flat. There is no RAM mirroring and no PPU, APU, joypad,
  OAM DMA or mapper side effect. `write_burst` still counts first.
- Direct `cpu_ram` accesses: `(zp,X)`/`(zp),Y` pointer fetches (`nes_izx`,
  `nes_izy`, `nes_izy2`) and every stack push and pull (`PHA PHP PLA PLP BRK
  RTI JSR RTS`, NMI, IRQ). Pulls take the bus value. Pushes also still write
  `cpu_ram`, which nothing reads while the bus is active.

No other core file reads CPU memory during a step: OAM DMA and DMC go through
`nes_read_cpu_inner`, and the zeroed context has no mapper clock. The
mapper-callback attachment and the unreachable/alias classifier are gone.
Every written address must be one the case lists, or it counts as a stray write.

**Probes.** 17 opcodes. Besides the five unstable ones, there are the 12 JAM
opcodes `02 12 22 32 42 52 62 72 92 B2 D2 F2`, by user decision. Reason:
"hardware locks up; vectors record a convention; no game executes them".

**Bus cycle order: no.** The hook logs every access in order, and the test
scores that log against each case's `cycles` list (informational, not
gating). It is not a per-cycle order. The core makes only the accesses it
models: no idle or dummy cycles on most opcodes, no RMW double write.
Exact matches: 970,847 of 2,390,000 non-probe cases (40.6%), 20,000 of
170,000 probe cases (all of `8B` and `AB`, both 2-cycle immediates). Every
case of 00/08/40/93/9B/9F mismatches. Making it per-cycle would mean
restructuring the CPU, which is out of scope.

### Results

`python3 tools/emulators/nes6502.py test`, exit 1, identical counts in both
profiles. Test body: 1.50 s optimized debug, 1.19 s release.

| | Run | Passed | Failed | Unreachable |
| --- | --- | --- | --- | --- |
| Non-probe (239 opcodes) | 2,390,000 | 2,365,012 | 24,988 | 0 |
| Probes (17 opcodes) | 170,000 | 28,620 | 141,380 | 0 |
| Before (B1 harness), non-probe / probe | 2,067,409 / 39,279 | 1,942,291 / 23,995 | 125,118 / 15,284 | 442,591 / 10,721 |

Non-probe failures, every one P bit 4 only (registers, memory, stray writes
and cycles otherwise equal). This is exactly B1c's set:

| Opcode | Failed | P bit 4 only |
| --- | --- | --- |
| 00 BRK | 10,000 / 10,000 | 10,000 |
| 08 PHP | 10,000 / 10,000 | 10,000 |
| 40 RTI | 4,988 / 10,000 | 4,988 |

Reduced cases are unchanged from B1 except `00`, which is now a case B1
could not reach. The first failure is `00 35 26`: initial `PC=e881 S=f2 P=61`.
Expected `P=65`, actual `P=75`, with everything else equal.

Probes:

| Opcode | Passed | Failed | Notes |
| --- | --- | --- | --- |
| 8B ANE | 7,745 | 2,255 | magic constant `$EE` vs `$FF` |
| AB LXA | 5,578 | 4,422 | same |
| 93 SHA (zp),Y | 5,100 | 4,900 | 4,982 page-crossing cases; **every failure crosses** (0 non-crossing failures) |
| 9B TAS abs,Y | 5,072 | 4,928 | 4,993 crossing; every failure crosses |
| 9F SHA abs,Y | 5,125 | 4,875 | 4,935 crossing; every failure crosses |
| 12 JAM opcodes | 0 each | 10,000 each | run on into the next instruction, as B1 found |

For B1a: 82, 65 and 60 crossing cases pass (for 93, 9B and 9F). That fits B1's
note that `A & X & (H+1)` can equal the indexed high byte.

### Records

Before editing:

- vectors: the B1 counts above, exit 1 in both profiles
  (`target/emulators/nes-b1b/before-vectors.log`)
- accept `--corrected`: debug 17/17, release 17/17, exit 0
- `cargo test -p supren-nes --lib`: 0 passed, 0 failed, 1 ignored, in debug and in release (`CARGO_PROFILE_RELEASE_PANIC=abort`)
- release `nes_reference` traces and serial output for the 17 NES fixtures in
  `fixtures.json` at their frame counts (600), saved to
  `target/emulators/nes-b1b/before/` (loop in `target/emulators/nes-b1b/snap.sh`)

After editing:

- accept `--corrected`: debug 17/17, release 17/17, exit 0
- `diff -r before after --exclude=nes_reference`: empty for all 17 traces and
  serial files. The release binary's `.text` section is byte-identical too. The
  file differs only in metadata.
- `cargo test -p supren-nes --lib`: 0 passed, 0 failed, 1 ignored, in debug and in release
- `cargo xtask check-licenses`: pass
- Pins updated: `cpu_test_bus.rs`, `cpu_vectors.rs` (`nes6502.py` unchanged)

## B1: harness (historical)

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
