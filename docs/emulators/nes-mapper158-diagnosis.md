<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# N2: mapper 158 bank-select UB diagnosis

Card N2 ([nes.md](nes.md#n2--diagnose-mapper158-undefined-behavior)), 2026-10-24.
Diagnosis only: `vendor/`, fixtures, goldens and hashes are unchanged. Patch
below is applied later by card A3, together with
[N1's patch](nes-cpu-diagnosis.md#proposed-patch-for-a3), as a pinned correction.

## Reproduction

`python3 tools/emulators/check.py emulator-sanitize --console nes` (unpatched): exit 1,
`required failures: nes-cpu-07, nes-unit, nes-unit-membership-or-status`.
`nes-cpu-07` is N1's defect. The upstream suite aborts in `[mapper] write storm`
(right after `synthetic smoke` PASS), so it writes no summary and no full CSV:

```
src/nes_mapper/nes_mapper158.c:108:13: runtime error: index 12 out of bounds for type 'uint8_t[12]'
SUMMARY: UndefinedBehaviorSanitizer: undefined-behavior .../nes_mapper158.c:108:13
```

The storm (`test/unit/mapper_tests.c`, `test_mapper_write_storm`) writes each
`data` 0..255 to `$8000 $8001 $A000 ... $6001`, in that order. The first
`data = $0C` makes `$8000` select index 12. The next `$8001` write then stores to
`bank_values[12]`. Records: `target/emulators/nes-diagnosis/mapper158/gate-before.txt`,
`unit-before.log`.

## Documented semantics

Sources (raw wikitext saved in `target/emulators/nes-diagnosis/mapper158/sources/`):

- RAMBO-1: <https://www.nesdev.org/wiki/RAMBO-1> (revision 23936, 2026-06-26)
- iNES Mapper 158: <https://www.nesdev.org/wiki/INES_Mapper_158> (revision 21299, 2023-09-14)
- iNES Mapper 118 / TxSROM: <https://www.nesdev.org/wiki/INES_Mapper_118> (revision 24058), for the mirroring wiring

Mapper 158 is Tengen board 800037 (*Alien Syndrome*). It is a RAMBO-1 (mapper
64) whose CHR A17 output drives CIRAM A10, the same way TLSROM (118) differs
from MMC3. Register decode is RAMBO-1's.

Bank select, `$8000-$9FFE` even, bits `CPKx RRRR`:

| `RRRR` | Register | Effect |
| --- | --- | --- |
| 0-1 | R0, R1 | CHR 2 KiB (K=0) or 1 KiB (K=1) at PPU `$0000`/`$0800` (C inverts) |
| 2-5 | R2-R5 | CHR 1 KiB at `$1000-$1C00` (C inverts) |
| 6 | R6 | PRG 8 KiB at `$8000` (P=0) or `$C000` (P=1) |
| 7 | R7 | PRG 8 KiB at `$A000` |
| 8, 9 | R8, R9 | CHR 1 KiB at `$0400`/`$0C00` when K=1, otherwise no effect |
| **10-14** | **none** | **Not listed. No register is defined, so a `$8001` write changes no bank** |
| **15** | **RF** | **PRG 8 KiB at `$C000` (P=0) or `$8000` (P=1)** |

PRG layout: P=0 is `R6 / R7 / RF / last`, P=1 is `RF / R7 / R6 / last`. R6, R7,
RF and `$8000` are unspecified at power-on (the reset vector must be in `$E000`).
Bank data, `$8001` odd: "All eight bits are used for a new value for the bank
based on last value written to Bank select register".

The vendor's own mapper 64 (`nes_mapper64.c`) already follows this. It keeps
`regs[16]`, uses `regs[15]` as RF, and its comment reads "register index (0-9,
F used)".

## Defect

`src/nes_mapper/nes_mapper158.c`:

```c
uint8_t bank_values[12];
...
case 0x8001u:
    if ((m->bank_select & 0x0Fu) < 8u)
        m->bank_values[m->bank_select & 0x0Fu] = data;
    else
        m->bank_values[m->bank_select & 0x0Fu] = data;   // line 108
```

Both branches are the same store, and `& 0x0F` allows 12-15. The fields that
follow are all `uint8_t`, so the out-of-bounds bytes land on
`12 → mirroring`, `13 → irq_latch`, `14 → irq_counter`, `15 → irq_reload`.
RF is never implemented. `mapper158_update_banks` hard-wires the swappable slot
to bank count - 2, so an RF write instead sets `irq_reload` (a pending IRQ reload).
R10/R11 store harmlessly into unused slots.

Correct treatment of 12-15: indexes 12-14 are ignored (no register). Index 15
is RF and must select the swappable PRG slot (`$C000` for P=0, `$8000` for P=1).
Masking to the array length would alias 12-15 onto R0-R3, which is wrong.
Enlarging the array would hide the UB but keep RF dead.

## Reduced regression case

Upstream fixture, mapper 158, 4×16 KiB PRG (8 banks, as in the storm), 8 KiB
CHR. Each 8 KiB bank is tagged at offset `$0100`, because the synthetic random
fill repeats every 8 KiB within a 16 KiB unit. Sequence:

| Case | Writes | Expected (RAMBO-1) | Unpatched -O2 | Unpatched ASan/UBSan |
| --- | --- | --- | --- | --- |
| power-on (control) | none | `$C000` = bank 6 | bank 6 | n/a |
| index 12 | `$A000←00`, `$8000←0C`, `$8001←01` | mirroring stays vertical | **horizontal** (hit `mirroring`) | **trips `:108` index 12** |
| RF, P=0 | `$8000←0F`, `$8001←03` | `$C000` = bank 3 | **bank 6** | (not reached) |
| R6, P=0 (control) | `$8000←06`, `$8001←02` | `$8000` = bank 2 | bank 2 | |
| RF, P=1 | `$8000←4F`, `$8001←05` | `$8000` = bank 5 | **bank 6** | |
| R6, P=1 (control) | (none) | `$C000` = bank 2 | bank 2 | |

The minimal UB trigger is the two writes `$8000←$0C`, `$8001←<any>`.

Harness: `target/emulators/nes-diagnosis/mapper158/regression.c`, built by
`build_regression.sh <tree> <out> [san]` with the unit-build flags, plus
check.py's sanitizer flags for `san`. Results (`regression-*.txt`):

- unchanged vendor tree, -O2: **3 failures, exit 1**;
- unchanged vendor tree, sanitized: **UBSan abort at `:108:13`, exit 1**;
- patched tree, -O2 and sanitized: **0 failures, exit 0**;
- both patches, sanitized: **0 failures, exit 0**;
- ignore-only variant (12-15 dropped, no RF), sanitized: UB gone but **2 failures**
  (both RF cases). Ignoring 15 is not enough.

A3 should land this as an upstream-style case in `test/unit/mapper_tests.c`
(or equivalent) that fails without the patch.

## Proposed patch (for A3)

Smallest fix: add a named RF field, decode only 0-9 and 15, and map RF into the
swappable PRG slot. RF's power-on value is the old fixed bank (count - 2),
which RAMBO-1 leaves unspecified. The power-on layout therefore does not change,
and only real RF writes behave differently. Exact text, `diff -u` against
frozen `src/nes_mapper/nes_mapper158.c` (LF; also at
`target/emulators/nes-diagnosis/mapper158/nes-mapper158.patch`). It applies with
`patch -p1` in the nes tree, alone or after `nes-shx-shy.patch` (no overlap):

```diff
--- a/src/nes_mapper/nes_mapper158.c
+++ b/src/nes_mapper/nes_mapper158.c
@@ -26,6 +26,7 @@
 typedef struct {
     uint8_t bank_select;
     uint8_t bank_values[12];
+    uint8_t prg_bank_f;     /* RF: $8000 index 15 */
     uint8_t mirroring;
     uint8_t irq_latch;
     uint8_t irq_counter;
@@ -51,10 +52,10 @@
     if (prg_mode == 0u) {
         nes_load_prgrom_8k(nes, 0, m->bank_values[6] % prg8);
         nes_load_prgrom_8k(nes, 1, m->bank_values[7] % prg8);
-        nes_load_prgrom_8k(nes, 2, (uint8_t)((prg8 - 2u) % prg8));
+        nes_load_prgrom_8k(nes, 2, m->prg_bank_f % prg8);
         nes_load_prgrom_8k(nes, 3, (uint8_t)((prg8 - 1u) % prg8));
     } else {
-        nes_load_prgrom_8k(nes, 0, (uint8_t)((prg8 - 2u) % prg8));
+        nes_load_prgrom_8k(nes, 0, m->prg_bank_f % prg8);
         nes_load_prgrom_8k(nes, 1, m->bank_values[7] % prg8);
         nes_load_prgrom_8k(nes, 2, m->bank_values[6] % prg8);
         nes_load_prgrom_8k(nes, 3, (uint8_t)((prg8 - 1u) % prg8));
@@ -94,6 +95,7 @@
     nes_memset(m, 0, sizeof(mapper158_t));
     m->prg_bank_count = (uint8_t)(nes->nes_rom.prg_rom_size * 2u);
     m->chr_bank_count = (uint8_t)(nes->nes_rom.chr_rom_size * 8u);
+    m->prg_bank_f = (uint8_t)(m->prg_bank_count - 2u);
     mapper158_update_banks(nes);
 }
 
@@ -102,9 +104,10 @@
     switch (address & 0xE001u) {
     case 0x8000u: m->bank_select = data; mapper158_update_banks(nes); break;
     case 0x8001u:
-        if ((m->bank_select & 0x0Fu) < 8u)
-            m->bank_values[m->bank_select & 0x0Fu] = data;
-        else
+        /* RAMBO-1 R0-R9 and RF only; indexes 10-14 select no register. */
+        if ((m->bank_select & 0x0Fu) == 0x0Fu)
+            m->prg_bank_f = data;
+        else if ((m->bank_select & 0x0Fu) < 10u)
             m->bank_values[m->bank_select & 0x0Fu] = data;
         mapper158_update_banks(nes);
         break;
```

For every PRG count, `(uint8_t)(count - 2) % max(count, 1)` equals the old
`(prg8 - 2u) % prg8`, including counts 0 and 1, so the power-on layout is
identical.

## Scratch verification (evidence, not a baseline)

`target/emulators/nes-diagnosis/mapper158/verify.py <tree> <label> [--sanitize]`
builds a scratch copy (`tree-m158/nes` = vendor + this patch, `tree-both/nes` =
vendor + N1 + this patch) with check.py's own build functions and normal or
sanitizer flags. It scores the 17 fixtures by the independent protocol
(`00deb061`) and runs the upstream suite. Outputs are in `verify-*.txt`:

| Tree | Flags | Independent ROMs | Traces vs unpatched golden | Upstream suite | Sanitizer |
| --- | --- | --- | --- | --- | --- |
| this patch | normal | 16/17 (only `nes-cpu-07`, N1) | 17/17 identical | 99 ran / 0 failed / 4 skipped, membership matches | n/a |
| this patch | ASan+UBSan | 16/17 (only `nes-cpu-07`) | 17/17 identical | 99/0/4, matches | **clean**, write storm PASS |
| **N1 + this** | normal | **17/17** | 16 identical, `nes-cpu-07` differs (expected) | **99/0/4** (95 pass), matches | n/a |
| **N1 + this** | **ASan+UBSan** | **17/17** | same | **99/0/4, matches** | **clean, 0 runtime errors**, `0 write-storm failure(s)` |

All runs were deterministic (two identical runs per ROM). No ROM fixture uses
mapper 158, so the PRG change is visible only in the regression.

## Other findings (not fixed, out of scope for this patch)

With both patches the sanitizer exposed **no further defect**. Reading the
file against the sources above shows three more semantic gaps in mapper 158.
They are not UB, no current gate covers them, and the patch does not touch them.
Each needs its own card if *Alien Syndrome* matters:

1. **K bit ignored.** `bank_select & 0x20` is never read. R0/R1 are always
   2 KiB pairs and R8/R9 are never mapped. Reduced case: `$8000←$20`,
   `$8001←$03` (R0), `$8000←$28`, `$8001←$05` (R8). Expected: PPU `$0000` = CHR
   1 KiB bank 3 and `$0400` = bank 5. Code maps `$0000`=2 and `$0400`=3. (The
   wiki notes Nestopia 1.4.0 has the same gap.)
2. **Mirroring wired as mapper 64.** 158 should take each nametable's CIRAM
   A10 from bit 7 of the CHR bank mapped at the matching 1 KiB slot of PPU
   `$0000-$0FFF` (TLSROM style), and `$A000` does nothing. The code uses
   `$A000` bit 0 as H/V, and its header comment says it simplified this on purpose.
   Reduced case: `$8000←$00`, `$8001←$80`, `$A000←$00`. Expected: NT0/NT1 use CIRAM
   page 1. Code: vertical mirroring.
3. **IRQ differs from RAMBO-1.** `$C001` bit 0 (CPU-cycle mode) is ignored,
   and the counter is a plain hsync decrement without the RAMBO-1 reload
   behavior that `nes_mapper64.c` follows. No reduced case here. It belongs to
   the later mapper IRQ cards, not to a source-correction patch.

## Gate after

`python3 tools/emulators/check.py emulator-sanitize --console nes` repeated after the work gives
output identical to before: exit 1, same required failures, and the same
`nes_mapper158.c:108:13` index-12 report as the final lines of
`target/emulators/nes-san/unit.log`. Records: `gate-after.txt`, `unit-after.log`
in `target/emulators/nes-diagnosis/mapper158/`. `git status` shows no change
under `vendor/` or `tools/emulators/`.
