<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# N1: `nes-cpu-07` SHY/SHX diagnosis

Card N1 ([nes.md](nes.md#n1--diagnose-independent-cpu-failure)), 2026-10-24.
Diagnosis only: `vendor/`, fixtures, goldens and hashes are unchanged. Patch
below is applied later by card A3 as a pinned correction.

## Reproduction

`python3 tools/emulators/check.py emulator-check --console nes` (unpatched): exit 1,
`required failures: nes-cpu-07`; 16/17 independent ROMs pass; upstream suite
`99 ran, 0 failed, 4 skipped` (95 pass), membership matches
`expected/nes-unit.json`. `nes-cpu-07.serial` ends
`9C SYA abs,X` / `9E SXA abs,Y` / `07-abs_xy` / `Failed`; last trace field
`01deb061` (status 1). Record: `target/emulators/nes-diagnosis/gate-before.txt`.

## What the test does

Pinned source `instr_test-v5/source/07-abs_xy.s` at `95d8f621`
(copies in `target/emulators/nes-diagnosis/`). Each opcode is executed as
`op $02FE` at `$03A0` (template `lda operand` with `operand = $02FE`).
`test_values` runs `in_x` ∈ {1, 2} with `in_y = in_x ^ 3`, so the effective
address is `$02FF` (no page cross) or `$0300` (page cross). `check_out`
CRCs P, A, X, Y, S, `$02FE`, `$02FF`, `$0300` and six stack bytes around
S = `$90`. `$0100` is not in the CRC, so a correct page-cross store there is
invisible; any write to `$0300` is visible.

## Hardware rule

SHY abs,X (`9C`) and SHX abs,Y (`9E`), with base `B`, index `I` and register
`R` (Y for SHY, X for SHX):

```
H      = (B >> 8) + 1                 ; high byte of the *base*, plus one
value  = R & H
target = B + I
if page crossed: target = (value << 8) | (target & 0xFF)
write value -> target                 ; 5 cycles, no extra cycle on cross
```

The "+1" is the high-byte increment the CPU would apply on a carry; on a carry
the AND'd value also replaces the address high byte. This is the behavior
blargg's checksums encode (NESdev wiki, "CPU unofficial opcodes" /
"Programming with unofficial opcodes"); SingleStepTests `nes6502` vectors
(card B1) model the same rule.

## Defect

`src/nes_cpu.c`:

```c
case 0x9C:{nes_shy(nes, nes_abx2(nes)); ...   // address = B + X, already carried
case 0x9E:{nes_shx(nes, nes_aby2(nes)); ...   // address = B + Y
static inline void nes_shy(nes_t* nes, const uint16_t address){
    nes_write_cpu(nes, address, nes->nes_cpu.Y & ((address >> 8) + 1));
}
```

`nes_shy`/`nes_shx` only see the final address, so:

1. **Wrong H.** H comes from the *carried* high byte (`$03`), giving `+1` = `$04`
   instead of `$03`.
2. **Wrong destination.** On a page cross the store goes to `B + I` instead of
   `(value << 8) | low`.

Without a page cross both formulas agree, which is why only the cross half of
the test fails.

## Reduced regression case

All values concrete; RAM pre-filled with `$A5`, instruction at `$0700`.

| Case | Op | Base | X | Y | Target `B+I` | Expected write | Unpatched actual |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SHY cross | `9C FE 02` | `$02FE` | `$02` | `$01` | `$0300` | `[$0100] = $01` (`$01 & $03`) | `[$0300] = $00` (`$01 & $04`) |
| SHX cross | `9E FE 02` | `$02FE` | `$01` | `$02` | `$0300` | `[$0100] = $01` (`$01 & $03`) | `[$0300] = $00` (`$01 & $04`) |
| SHY no cross | `9C FE 02` | `$02FE` | `$01` | `$02` | `$02FF` | `[$02FF] = $02` | `[$02FF] = $02` (passes) |
| SHX no cross | `9E FE 02` | `$02FE` | `$02` | `$01` | `$02FF` | `[$02FF] = $02` | `[$02FF] = $02` (passes) |
| control | `9C 00 04` | `$0400` | `$10` | `$FF` | `$0410` | `[$0410] = $05` | `[$0410] = $05` (passes) |

Every case: exactly one byte changes, 5 cycles. In the ROM, the bad
`[$0300] = $00` overwrites the `values+2,y` byte the test stored there, so the
CRC differs.

Scratch harness (independent of the ROM, uses the upstream test fixture and
`nes_test_cpu_step`): `target/emulators/nes-diagnosis/regression.c`, built by
`build_regression.sh <tree> <out>` with the unit-build flags. Unchanged
vendor tree: **2 failures, exit 1** (both cross cases, actual as in the
table). Patched scratch tree: **0 failures, exit 0**. A3 should land this as a
case in upstream-style `test/unit/cpu_tests.c` form (or equivalent) that fails
without the patch.

## Proposed patch (for A3)

Smallest fix: give SHY/SHX the base address and do the cross logic there.
`nes_abx2`/`nes_aby2` stay unchanged because the other opcodes that use them
are correct. Exact text, `diff -u` against frozen `src/nes_cpu.c` (LF; also at
`target/emulators/nes-diagnosis/nes-shx-shy.patch`):

```diff
--- a/src/nes_cpu.c
+++ b/src/nes_cpu.c
@@ -1476,8 +1476,14 @@
     N  V  U  B  D  I  Z  C
 
 */
-static inline void nes_shy(nes_t* nes, const uint16_t address){
-    nes_write_cpu(nes, address, nes->nes_cpu.Y & ((address >> 8) + 1));
+static inline void nes_shy(nes_t* nes, const uint16_t base_address){
+    const uint16_t address = base_address + nes->nes_cpu.X;
+    const uint8_t value = nes->nes_cpu.Y & ((base_address >> 8) + 1);
+    if ((address >> 8) != (base_address >> 8)){
+        nes_write_cpu(nes, (uint16_t)(value << 8) | (address & 0x00FF), value);
+    }else{
+        nes_write_cpu(nes, address, value);
+    }
 }
 
 /*
@@ -1485,8 +1491,14 @@
     N  V  U  B  D  I  Z  C
 
 */
-static inline void nes_shx(nes_t* nes, const uint16_t address){
-    nes_write_cpu(nes, address, nes->nes_cpu.X & ((address >> 8) + 1));
+static inline void nes_shx(nes_t* nes, const uint16_t base_address){
+    const uint16_t address = base_address + nes->nes_cpu.Y;
+    const uint8_t value = nes->nes_cpu.X & ((base_address >> 8) + 1);
+    if ((address >> 8) != (base_address >> 8)){
+        nes_write_cpu(nes, (uint16_t)(value << 8) | (address & 0x00FF), value);
+    }else{
+        nes_write_cpu(nes, address, value);
+    }
 }
 
 /*
@@ -1769,9 +1781,9 @@
         case 0x99:{nes_sta(nes, nes_aby2(nes));nes->nes_cpu.cycles += 5;break;}// STA ABY     5
         case 0x9A:{nes_txs(nes, 0);            nes->nes_cpu.cycles += 2;break;}// TXS         2
         case 0x9B:{nes_tas(nes, nes_aby2(nes));nes->nes_cpu.cycles += 5;break;}// TAS ABY     5
-        case 0x9C:{nes_shy(nes, nes_abx2(nes));nes->nes_cpu.cycles += 5;break;}// SHY ABX     5
+        case 0x9C:{nes_shy(nes, nes_abs(nes));nes->nes_cpu.cycles += 5;break;}// SHY ABX     5
         case 0x9D:{nes_sta(nes, nes_abx2(nes));nes->nes_cpu.cycles += 5;break;}// STA ABX     5
-        case 0x9E:{nes_shx(nes, nes_aby2(nes));nes->nes_cpu.cycles += 5;break;}// SHX ABY     5
+        case 0x9E:{nes_shx(nes, nes_abs(nes));nes->nes_cpu.cycles += 5;break;}// SHX ABY     5
         case 0x9F:{nes_ahx(nes, nes_aby2(nes));nes->nes_cpu.cycles += 5;break;}// AHX ABY     5
         case 0xA0:{nes_ldy(nes, nes_imm(nes)); nes->nes_cpu.cycles += 2;break;}// LDY IMM     2
         case 0xA1:{nes_lda(nes, nes_izx(nes)); nes->nes_cpu.cycles += 6;break;}// LDA IZX     6
```

Cycle counts unchanged (5). `nes_shy`/`nes_shx` have no other callers.

Both halves are needed: a scratch variant fixing only H (correct value, still
stored at `B + I`) still fails `07-abs_xy` with `01deb061` and both opcodes
listed, because it writes `$01` into `$0300`. Fixing only the destination
with the old H would write `$00` to `$0000` (zero page).

## Related opcodes

Share the address calculation (`nes_abx2` / `nes_aby2`: `B + I`, no
page-cross cycle). The patch does not change these helpers. For plain
stores and RMW ops `B + I` is correct, and all of these pass `07-abs_xy`:

- `nes_abx2`: `1E 1F 3E 3F 5E 5F 7E 7F 9D DE DF FE FF` (and `9C` before patch).
- `nes_aby2`: `1B 3B 5B 7B 99 DB FB` (and `9E` before patch); also `9B 9F`,
  which carry the separate defect below.

Share the same defective `& ((address >> 8) + 1)` on the final address, with
no page-cross destination substitution:

- `9F` AHX (SHA) abs,Y: `nes_ahx(nes_aby2)`, value `A & X & H`.
- `93` AHX (SHA) (zp),Y: `nes_ahx(nes_izy2)`, same, base from the pointer.
- `9B` TAS (SHS) abs,Y: `nes_tas(nes_aby2)`, `S = A & X`, value `S & H`.

None of `93 9B 9F` appears in any pinned `instr_test-v5` source (checked
`07-abs_xy.s`, `09-ind_y.s`, `16-special.s`), and the upstream suite does not
test them, so no current gate shows them. They are not in this patch (A3
stops if the patch touches more than the two measured defects). Expect card
B1 (SingleStepTests `nes6502`) to fail them; give them their own reduced
card then, using the same base-H and page-cross substitution shape.

## Scratch verification (evidence, not a baseline)

`target/emulators/nes-diagnosis/verify_patched.py` copies nothing into
`vendor/`: it builds `target/emulators/nes-diagnosis/scratch-vendor/nes`
(vendor copy plus the patch) with `check.py`'s exact build functions, scores
each fixture by its independent pass protocol (`00deb061`), and runs the
upstream suite. Output `scratch-verify.txt`:

- Independent ROMs **17/17** pass, all deterministic (two runs identical).
- Only `nes-cpu-07`'s trace differs from the frozen unpatched C golden; the
  other 16 traces are byte-identical to their goldens.
- Upstream suite `99 ran, 0 failed, 4 skipped`, exit 0, membership/status
  equal to `expected/nes-unit.json`.

Sanitizer runs of the patched tree were not done (mapper158 UB is N2's and
keeps that gate red regardless).

## Gate after

`python3 tools/emulators/check.py emulator-check --console nes` repeated after the work: identical
to before (exit 1, only `nes-cpu-07`, upstream 99/95/0/4). Record:
`target/emulators/nes-diagnosis/gate-after.txt`.
