<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES system ROM suites (card B2)

Result (2026-10-25): **gate red.** 81 ROMs, 42 required, 39 probes.
Corrected C and both Rust profiles agree on every ROM (trace and serial
output identical, each ROM repeatable). 36/42 required ROMs pass; the 6
failures are all in the mandatory mapper set: 4 `mmc3_test_2` singles and
both Holy Mapperel MMC1 boards. By user decision (2026-10-25) they stay
required and are fixed by new cards B2a and B2b ([Failures](#failures)).
Probe score 0/39.

## Files and commands

- `tools/emulators/nes/nes-suites.json`: ROM manifest. Per ROM: URL, SHA-256,
  iNES mapper, frame limit, pass protocol, `required`/`probe`, probe reason,
  and for screen ROMs the verified pass screen.
- `tools/emulators/expected/nes-suites.json`: expected status per ROM
  (`pass` for every required ROM; the corrected C status for every probe).
- `tools/emulators/nes/nes-suites.py`: runner. `fixtures.json` and `check.py`
  are unchanged.

```sh
python3 -B tools/emulators/nes/nes-suites.py fetch      # only network step; cache in target/emulators/nes-suites/cache
cargo build -p kameno-nes --bin nes_reference
CARGO_PROFILE_RELEASE_PANIC=abort cargo build -p kameno-nes --bin nes_reference --release
python3 -B tools/emulators/nes/nes-suites.py --candidate target/debug/nes_reference --candidate target/release/nes_reference
```

`run` builds the corrected C reference through `nes-corrected.py`'s own
`corrected_tree` and `build` (frozen vendor tree plus the pinned patch, the
same compile commands), runs every ROM twice on it and on each candidate,
and fails on: output that differs between the two runs, a candidate trace or
serial that differs from corrected C, a required ROM that does not pass, or
a probe whose status differs from `expected/nes-suites.json` (a probe that
starts passing must be promoted). Report: `target/emulators/nes-suites/results.json`.
About 15 s for three binaries on this PC.

## Sources

- `christopherpow/nes-test-roms` at `95d8f621ae55cee0d09b91519a8989ae0e64753b`
  (the revision `fixtures.json` already pins), `rom_singles` where they exist.
- Holy Mapperel release v0.02 (pinobatch/holy-mapperel, tag commit
  `c022622274ca8b83d214dea97e4388a6b0e92d8a`), prebuilt
  `holy-mapperel-bin-0.02.7z`, SHA-256
  `70f85671e21f293599baebb662faeb06a4c04e9c9ceb283d96d4197f09e4ce7a`.
  ROMs are extracted with `bsdtar` (or `7z`) into the cache and checked
  against their own SHA-256. Nothing is stored in the repository.

Not included: `power_up_palette` and `vbl_clear_time` from
`blargg_ppu_tests_2005.09.15b` (the card names only `palette_ram`,
`vram_access`, `sprite_ram`); the multi-ROM builds (singles cover them).

## Pass protocols

Both protocols read the last line of the existing runner trace (frame
count, CPU registers, RAM hash, frame hash, PCM hash, `$6000-$6003`).
`nes_reference.rs` was not changed.

| Protocol | ROMs | Pass rule |
| --- | --- | --- |
| `status` ($6000) | cpu_interrupts_v2, instr_misc, ppu_vbl_nmi, ppu_open_bus, oam_read, apu_test, mmc3_test_2 | `$6000-$6003` = `00 DE B0 61`; `80` = still running; `NN` = result code |
| `screen` (frame hash) | cpu_timing_test6, branch_timing_tests, sprite_hit_tests_2005.10.05, sprite_overflow_tests, blargg_ppu_tests_2005.09.15b, blargg_apu_2005.07.30, dmc_dma_during_read4, Holy Mapperel | frame hash at the frame limit equals `pass_screen` |

The older blargg ROMs have no `$6000` output. They keep their result code
in zero page: `$F0` for `blargg_apu_2005.07.30` and
`blargg_ppu_tests_2005.09.15b` (1 = pass), `$F8` for `branch_timing_tests`,
`sprite_hit_tests_2005.10.05` and `sprite_overflow_tests` (1 = pass, from
`validation.a`). The runners print only a RAM hash, and changing the frozen
C runner is out of scope, so these use the frame hash. Each `pass_screen`
was verified once with a scratch copy of `nes_reference.c` under `target/`
that also dumps the final frame and RAM: the frame shows the pass message
(`$01`, `PASSED`, `Passed`) and the result byte agrees. The six ROMs that
print a bare `$01` share one pass screen (`670d58eadad50c8c`), a useful
cross-check. `cpu_timing_test6` has no result byte; its pass screen reads
`6502 TIMING TEST (16 SECONDS) / OFFICIAL INSTRUCTIONS ONLY / PASSED`
(no buttons held, so official opcodes only).

`dmc_dma_during_read4`: `dma_2007_write` and `dma_4016_read` compare a CRC
and print `Passed`/`Failed`; `read_write_2007` prints `Failed`;
`dma_2007_read` and `double_2007_read` only print a CRC, which passes when
it is one of the values listed in the source (output depends on CPU-PPU
alignment at reset). `double_2007_read` prints `F018C287`, a listed value.

Frame limits: 600 frames (status ROMs settle by frame 225, screen ROMs by
frame 153), 1,200 for `cpu_timing_test6` (settles at 612; the README allows
16 s) and `dmc_dma_during_read4` (settles by 806).

### Holy Mapperel pass criterion

The README defines the result as what the screen shows: detected mapper and
board, PRG/CHR/WRAM sizes, `OK` for each memory, and a four-digit detailed
code (WRAM, PRG ROM, IRQ, CHR) where 0 is normal. Pass for B2 means: board
and sizes match the ROM name, every memory reads `OK`, and the detailed code
is `0000`, except the README's own iNES-environment warning `2xxx` for MMC3
(no WRAM write protect without NES 2.0). The frame hash at frame 600 is
recorded once a screen meeting that rule has been read.

One board per mapper, picked for the common game boards, plus SNROM because
CHR-RAM MMC1 (Zelda, Metroid) takes a different path:

| ROM | Screen on corrected C | Verdict |
| --- | --- | --- |
| `M0_P32K_C8K_V` | 000 NROM, 32K PRG, 8K CHR ROM, 0000 | pass |
| `M1_P128K_C128K_S8K` | 001 SKROM, 128K PRG, 128K CHR ROM, **1000** | **FAIL** |
| `M1_P128K_CR8K` | 001 SNROM, 128K PRG, 8K CHR RAM, **5003** | **FAIL** |
| `M2_P128K_V` | 002 U*ROM, 128K PRG, 8K CHR RAM, 0000 | pass |
| `M3_P32K_C32K_H` | 003 CNROM, 32K PRG, 32K CHR ROM, 0000 | pass |
| `M4_P256K_C256K` | 004 TSROM, 256K PRG, 256K CHR ROM, 2000 | pass (README iNES warning) |
| `M7_P128K` | 007 A*ROM, 128K PRG, 8K CHR RAM, 0000 | pass |

Known deviation, not scored: every board shows `8K PRG RAM OK`, including
NROM, UxROM, CNROM and AxROM headers with no PRG RAM, because the core maps
RAM at `$6000-$7FFF` for every cartridge. The two MMC1 entries have
`pass_screen: null` until a fix produces a screen that meets the rule above.

## Results

Corrected C, debug and release are identical per ROM, so one table covers
all three.

| Group | ROMs | Required pass | Probe pass |
| --- | --- | --- | --- |
| CPU | 13 | 7/7 | 0/6 |
| PPU | 31 | 16/16 | 0/15 |
| APU | 19 | 6/6 | 0/13 |
| Mapper and DMA | 18 | 7/13 | 0/5 |
| Total | 81 | 36/42 | 0/39 |

Required (42): cpu_interrupts_v2 1; cpu_timing_test6; branch_timing_tests
1-3; instr_misc 01-02; ppu_vbl_nmi 01, 03, 04; sprite_hit 01-08;
sprite_overflow 5; oam_read; palette_ram, sprite_ram, vram_access;
apu_test 1-3; blargg_apu 01-03; mmc3_test_2 1, 2, 3, 5 (**fail**);
dmc_dma_during_read4 dma_2007_write, double_2007_read; Holy Mapperel
M0, M1 SKROM (**fail**), M1 SNROM (**fail**), M2, M3, M4, M7.

## Probes

Probe = fails on corrected C and is not in the mandatory set. Status in
brackets.

CPU:
- cpu_interrupts_v2 2-nmi_and_brk, 3-nmi_and_irq, 4-irq_and_dma [fail 1]:
  cycle timing; NMI/IRQ landing on specific cycles of BRK, IRQ vectoring and
  OAM DMA. The scanline core runs whole instructions between PPU lines.
- cpu_interrupts_v2 5-branch_delays_irq [running]: cycle timing, IRQ polled
  on the last branch cycle; the test never finishes (`test_jmp`).
- instr_misc 03-dummy_reads [fail 3], 04-dummy_reads_apu [fail 2]: bus-cycle
  accuracy; the core performs no dummy reads.

PPU:
- ppu_vbl_nmi 02, 05, 06, 07, 08 [fail 1]: PPU-dot timing of VBL set, NMI
  start, suppression, NMI enable/disable near VBL.
- ppu_vbl_nmi 09-even_odd_frames [fail 3], 10-even_odd_timing [fail 2]:
  scanline core, odd-frame skipped dot not modelled.
- sprite_hit 09.timing_basics (#4), 10.timing_order (#2), 11.edge_timing
  (#3): PPU-dot timing of the sprite 0 flag.
- sprite_overflow 3.Timing (#5): PPU-dot timing.
- sprite_overflow 4.Obscure (#2): hardware sprite-evaluation bug not
  modelled.
- sprite_overflow 1.Basics (#7, not set when `$2001=$08`) and 2.Details (#5,
  not set at Y=239): logic, not timing. No commercial dependency is known;
  candidates for a later card.
- ppu_open_bus [fail 2]: PPU I/O decay latch not modelled.

APU:
- apu_test 4-jitter, 5-len_timing, 6-irq_flag_timing [fail 2], 8-dmc_rates
  [fail 3]: APU cycle timing; the frame sequencer is clocked per scanline.
- apu_test 7-dmc_basics [fail 3]: "starting DMC should reload length from
  $4013"; logic, not timing. Candidate for a later card.
- blargg_apu 04-07, 10, 11 [$02], 08, 09 [$03]: APU cycle timing.

Mapper and DMA:
- mmc3_test_2 4-scanline_timing [fail 14]: PPU-dot timing; IRQ never occurs.
- mmc3_test_2 6-MMC3_alt [fail 2]: **probe by user decision (2026-10-25).**
  It is not a timing test but is revision-exclusive: it checks MMC3A/MMC6
  behaviour and cannot pass together with 5-MMC3 (MMC3B/C, used by SMB3 and
  Mega Man 3). It also fails today on the same A12 clocking as 1/2/3/5.
- dmc_dma_during_read4 dma_2007_read, dma_4016_read, read_write_2007: DMC
  DMA bus conflicts not modelled (CRC not in the listed set; blank screen;
  `Failed`).

## Failures

Both are in the mandatory set and stay required (user decision,
2026-10-25). Corrected C and Rust fail identically, so these are core
defects, not translation defects.

### B2a. MMC3 A12 clocking and reload-to-0 IRQ (mmc3_test_2 1, 2, 3, 5)

- 1-clocking, code 3: "Should decrement when A12 is toggled via PPUADDR".
- 2-details, code 2: "Counter isn't working when reloaded with 255".
- 3-A12_clocking, code 4: "Should be clocked when A12 changes to 1 via
  PPUADDR write".
- 5-MMC3, code 2: "Should reload and set IRQ every clock when reload is 0".

Reduced description: `nes_mapper4.c` clocks the counter only from
`mapper_hsync`, called once per scanline in `nes.c`, and only while
rendering is on. PPU A12 rises from `$2006` writes and `$2007` accesses
never clock it, and these tests clock the counter only that way, so 1, 2
and 3 fail on their first manual-clock check. Separately, the hsync handler
does not raise the IRQ when the counter reloads to 0 ("reload to 0 does NOT
fire IRQ"), which is MMC3A behaviour; 5-MMC3 expects MMC3B/C, where the IRQ
fires whenever the counter is 0 after a clock.

Fix direction: clock the counter on PPU A12 0-to-1 transitions from
`$2006`/`$2007` (keeping the scanline clock for rendering) and fire the IRQ
on a counter value of 0 after any clock (MMC3B), as a pinned correction
like A3. Done when mmc3_test_2 1, 2, 3, 5 pass on corrected C and Rust,
6-MMC3_alt stays a probe, and corrected check and accept stay 17/17.

### B2b. MMC1 WRAM enable, CHR-RAM banking, SUROM PRG A18 (Holy Mapperel SKROM 1000, SNROM 5003)

- SKROM `1000`: WRAM digit 1 = `$E000` bit 4 does not disable WRAM.
  `nes_mapper1.c` keeps only `shift & 0x0F` of the PRG register.
- SNROM `5003`: WRAM digit 5 = the same bit plus `$A000` bit 4 (SNROM's
  WRAM disable) not implemented. CHR digit 3 = bank tags wrong through both
  4 KB CHR windows when CHR is RAM (8 KB CHR RAM switched in 4 KB halves).
- SUROM (512K PRG, not in the gate, seen while choosing boards) reports
  `1303`: PRG digit 3 = PRG A18 from the CHR register bit 4 not
  implemented, plus the same CHR-RAM fault.

Codes decoded from the Holy Mapperel MMC1 driver (`src/mmcdrivers.s`,
`mmc1_test_wram_protection`, `mmc1_test_one_chr_window`). Fix direction:
MMC1B WRAM disable (`$E000` bit 4), SNROM WRAM disable (`$A000` bit 4 with
CHR RAM), 4 KB banking of 8 KB CHR RAM, SUROM PRG A18, as a pinned
correction. Done when both Holy Mapperel MMC1 boards show `0000` on
corrected C and Rust, their `pass_screen` is recorded from that verified
screen, and corrected check and accept stay 17/17.

## B2a correction validation (2026-10-25, accepted)

Scratch C now passes MMC3 1/2/3/5, with Holy Mapperel M4 screen unchanged
(`c6c779d2d8c03207`). Physical A12 edges from second PPUADDR write and PPUDATA
increments feed one MMC3B clock routine. Low duration uses whole CPU instruction
clocks, saturated at three CPU cycles; this is not a dot-accurate filter. Existing
rendering hsync clock stays; missing pre-render clock adds 241st clock expected
by 2-details. Non-MMC3 frame scheduling unchanged.

Named corrected probe expectation update: `mmc3_test_2/4-scanline_timing`
from `fail 14` (IRQ never occurs) to `fail 2` ("Scanline 0 IRQ should occur later
when $2000=$08"). Independent ROM now reaches timing assertions after IRQ
clocking works; it still fails and stays probe. No pass claim or membership
change. MMC3A test 6 remains `fail 2`; revision policy unchanged. Regression
`mmc3-a12.c`: 11 checks, frozen fails six, corrected scratch passes all.
Full corrected check/sanitize passed: 17/17, unit 99/95/0/4, four reduced
regressions. Rust replay 17/17 debug/release; required CPU vectors unchanged.
System suite now 40/42 required, probes 0/39 across all three binaries. Only
MMC1 SKROM/SNROM fail; original B2 tables above retain historical baseline.

## B2b correction validation (2026-10-25, accepted)

MMC1 now retains CHR0/1 and all five PRG register bits. WRAM access gates
MMC1B E000 bit4 and SNROM CHR0 bit4 (CHR-RAM, PRG<=256KB only). CHR-RAM
4KB windows bank independently and control changes reapply stored banks.
SUROM selects PRG A18 from CHR0 bit4, including fixed bank within selected
half. Startup upper-half selection preserves baseline global-last reset/vector
policy; it does not claim a universal physical power-on CHR register value.
Disabled WRAM reads return0; physical open bus remains unmodelled.

Lead inspected all three screens and verified raw framebuffer FNV against
trace field9; each board reports expected sizes, memories OK and0000:

| Board | Pass screen hash |
| --- | --- |
| SKROM | `6c75b3a1356a5e7b` |
| SNROM | `338229a14f8ef1f3` |
| SUROM | `4778f7e4a52e2813` |

SUROM `M1_P512K_CR8K_S8K` added from already pinned v0.02 archive; its
SHA256/member recorded in manifest. New total82 ROMs:43 required,39 probes.
All43 required pass corrected C and both Rust profiles; probes0/39 unchanged.
Original B2 tables above remain historical. Reduced `mmc1-banks.c` has45
checks: frozen15 pass/30 fail, corrected45 pass. Corrected check/sanitize
17/17, upstream99/95/0/4, all five regressions pass. Rust replay17/17 per
profile; required CPU vectors2,420,000/2,420,000 unchanged.
