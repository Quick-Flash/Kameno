<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES port: goal-runner plan

End-to-end plan from the current NES state (N1 ready, import blocked; see
[nes.md](nes.md)) to NES ROMs playing from the SD card on the radio. It
follows the GB path that worked: frozen C baseline → repaired source →
mechanical C2Rust import → independent correctness gates → behavior-preserving
cleanup → host speed work with instruction counts → host-side Supren
integration → device. Everything before Phase F runs on this PC; Phase F is the
first card that needs the radio.

Written so a goal runner can execute it card by card and choose a cheap or a
strong model per card. Card text is the spec; when it disagrees with a
general doc, the card wins, and when it disagrees with a frozen input, stop.

## How to run this plan

### Card format

Every card has these fields. A runner needs nothing else to dispatch it.

- **Tier.** `cheap` (mechanical, single oracle decides), `strong` (design,
  diagnosis, new tooling, reading primary docs), or `user` (a decision or
  physical action; the runner stops and asks).
- **Needs.** Card IDs that must be `done` first.
- **Files.** The only paths the card may change. Needing another one is a
  stop, not a judgment call.
- **Do.** The change.
- **Gate.** Commands and the exact result required. A card that creates a
  gate records its counts in [Gate table](#gate-table) in the same commit.
- **Stop if.** Card-specific surprises, on top of the global rules.

Status lives in [Status board](#status-board): `ready`, `blocked`, `done`,
`needs-strong`, `needs-user`. Only the runner edits it.

### Routing

1. Pick the first card on the board whose status is `ready` and whose Needs
   are all `done`. Never run two cards in one session.
2. `user` card: stop the loop and print the card's question.
3. `cheap` card: run it with the cheap model. On gate failure, revert, retry
   once with the cheap model and the failure output in the prompt. Second
   failure, or any *Stop if*: revert, set `needs-strong`, attach the report.
4. `strong` card (or `needs-strong`): run with the strong model, including any
   cheap report. On failure or stop: revert, set `needs-user`, stop the loop.
5. On success: commit (one commit per card, message `nes <ID>: <title>`, no
   Co-Authored-By trailer), set `done`, continue.

Suggested mapping: cheap = Sonnet 5.5 (or Haiku 5.5 for C-cards marked
*trivial*), strong = Opus 5.5. A strong card may split itself into new cheap
cards appended to the board; that is the main way cost drops over time.

### Runner prompt

Paste into the goal/loop command:

```text
Read AGENTS.md and docs/emulators/nes-port-plan.md. Follow "How to run this
plan" exactly: pick the next ready card from the Status board, route it by
Tier, execute it under "Worker contract", update the board, commit, repeat.
Stop at any user card, any needs-user result, or when no card is ready.
Print a one-line summary per card run: ID, tier used, result, gate counts.
```

### Worker contract

Given to the model that executes one card (replace `<ID>`):

```text
Read AGENTS.md, docs/emulators/README.md and docs/emulators/nes-port-plan.md.
Execute only card <ID>. Change only the card's Files. Before editing, run the
card's Gate once and save the output as the "before" record (a red gate is
fine if the card expects to turn it green). After editing, run every Gate
command; results must match exactly. Never edit vendor/,
tools/emulators/fixtures.json, tools/emulators/expected/,
tools/emulators/sources.sha256.json or existing corrections, and never
delete, skip, #[ignore] or weaken a test or an expected count, unless the
card says so by name. A trace difference in a behavior-preserving card means
the change is wrong, never that the snapshot is stale. Report: changed
files, gate output before/after, the card's metric before/after, anything
surprising. If a Stop-if condition or an unlisted file is needed, revert and
report instead of working around it. Format only crates you changed
(`cargo fmt -p <crate>`); never run workspace-wide `cargo xtask fmt`.
```

### Global stop rules

- Changing an expected count, golden, hash pin or fixture list, except in a
  card whose Do says so and names the new value's source.
- A fix that masks a sanitizer report (clamp, bigger array, disabling UBSan).
- Speed gate below 0.95× of the card's before-run (see `B` gates).
- Any source, license, mapper-scope or display-fit decision not already
  recorded here.
- Firmware or `memory.x` changes before Phase E.

## Fixed numbers

| Quantity | Value | Source |
| --- | --- | --- |
| NTSC frame rate | 60.0988 Hz, 16,639 µs/frame | 2C02 timing |
| CPU cycles per frame | 29,780.5 | 1.789773 MHz / 60.0988 |
| PPU dots per frame | 89,342 (odd frames 89,341) | 341 × 262 |
| RP2350 clock | 275 MHz, 4.58M cycles/frame | firmware default for emulators |
| Cortex-M33 CPI used for estimates | 1.4 | GB: Unicorn counts vs device timings, [gb-supren-integration.md](gb-supren-integration.md) |
| Instruction budget per frame | ≤ 3.27M = 100% real time | 4.58M / 1.4 |
| Phase D target, worst bench case | ≤ 2.0M (~61%) | GB's heaviest title ran at 71% on device; SD misses and sound need the rest |
| Display | 240×320 portrait ST7789, RGB444 | AGENTS.md |

The CPI is a GB-derived estimate, not an NES measurement. F2 re-measures it.
The Unicorn count models no XIP cache or flash wait states, so hot code must be
in RAM (`.nes_ramfunc`) for the estimate to mean anything.

## Decisions (recorded defaults)

Change a default only through card P0.

- **Source.** PeakRacing/nes `72326d82`, after N1/N2 repairs. Fallback rib
  only via a new user decision ([candidates](nes.md#source-candidates-reviewed-2026-10-24)).
- **Region.** NTSC and PAL.
- **Firmware mappers.** 0 (NROM), 1 (MMC1), 2 (UxROM), 3 (CNROM), 4 (MMC3),
  7 (AxROM). Host builds keep every mapper for regression; firmware compiles
  only the set behind cargo features. Expansion audio off in firmware (none of
  these mappers have it).
- **Picture.** 240×224 at 1:1: drop 8 px left and right (many games hide the
  left column already), drop the 8 overscan lines top and bottom, center at
  y = 48. No scaling. Palette index per pixel (6 bits + emphasis), converted to
  RGB444 while drawing. (in the future let the user decide as moving it may be the right move in some games)
- **Sound.** One mono APU stream into the GB-style ring and mixer voice,
  rate chosen in E4.
- **Saves.** Battery PRG-RAM only, `<rom>.sav` beside the ROM in `/NES`, same
  page-cache write-back as GB. Save states are not in scope.
- **Controls.** D-pad, A, B, Start as labelled; Select = `back`; center
  saves and returns to the list (as GB).

## Phases

### Phase P — prerequisites

**P0. Confirm defaults and supply ROMs.** Tier `user`. Needs: none.
Ask: (1) keep the [Decisions](#decisions-recorded-defaults) above?
(2) where is the NES ROM library. in `~/Downloads/NES/NES`? It needs at
least SMB1, SMB3, Zelda 1, Mega Man 2/3, Kirby's Adventure, Castlevania,
Metroid, Punch-Out, Tetris, Dr. Mario, Duck Tales, Contra, Ninja Gaiden, Final
Fantasy (covers mappers 0/1/2/3/4/7 and battery RAM). Record path in
[reference: ROM library](#rom-library). (3) install `qemu-system-arm`
(≥ 9.0, with TCG plugins: `/usr/lib/qemu/plugins/libinsn.so`). Answered in
[P0 answers](#p0-answers).
Gate: the three answers are written into this file.

### Phase A — repaired source and Rust import

**A1 = N1. Diagnose SHX/SHY failure.** Tier `strong`. Needs: none. As
written in [nes.md N1](nes.md#n1--diagnose-independent-cpu-failure).

**A2 = N2. Diagnose mapper158 UB.** Tier `strong`. Needs: A1. As written in
[nes.md N2](nes.md#n2--diagnose-mapper158-undefined-behavior).

**A3. Pinned source corrections.** Tier `strong`. Needs: A1, A2.
Files: `tools/emulators/corrections/nes-source.patch` (new),
`tools/emulators/check.py`, `xtask/src/emulators.rs`, `xtask/src/main.rs`,
`tools/emulators/sources.sha256.json` (new entries only),
`tools/emulators/nes-regressions/` (new: A1/A2 reduced regression cases),
`docs/emulators/nes-corrections.md` (new: record of the patch and results).
Do: apply A1/A2's proposed patches as one pinned patch on top of the frozen
vendor tree (vendor bytes unchanged, like GB's `gb-timing.patch`). Add a
correction-aware check (`--corrected`) that builds patched C and requires
17/17 independent ROMs, upstream suite unchanged (99 run / 95 pass / 4 skip)
and sanitizer-clean mapper write-storm. The unpatched check stays and stays
red on exactly `nes-cpu-07` + mapper158.
Gate: `cargo xtask emulator-check --console nes --corrected` → 17/17, unit
99/95/0/4; `cargo xtask emulator-sanitize --console nes --corrected` → exit 0;
unpatched commands unchanged from nes.md. Each fix has a reduced regression
ROM or unit case that fails without the patch.
Stop if: the patch touches more than the two defects, or a third defect
appears (new diagnosis card instead).

**A4a. Corrected translate/accept tooling.** Tier `strong`. Needs: A3.
Files: `tools/emulators/nes-regressions/nes-corrected.py`,
`xtask/src/emulators.rs`, `tools/emulators/sources.sha256.json` (update only
the `nes-corrected.py` pin, since A3 created it), `docs/emulators/nes-corrections.md`.
Why: `emulator-translate` and `emulator-accept` (check.py, pinned) use the
frozen tree and frozen goldens; a corrected Rust runner must differ from the
frozen `nes-cpu-07` golden by design. Do: add `translate` and `accept` to
`nes-corrected.py`, reusing check.py's `translate`/`check_case` logic on the
corrected tree (`--corrected` on `emulator-translate`/`emulator-accept`).
Accept compares a Rust candidate checkpoint-for-checkpoint with the corrected
C runner's live traces for all 17 ROMs (as `gb-corrections.py` does for GB),
plus repeatability and the corruption control. Prove it with the
disposable translation in `target/emulators/nes-corrected-translated/`:
debug and release both match 17/17.
Gate: `cargo xtask emulator-translate --console nes --corrected` builds both
profiles; `cargo xtask emulator-accept --console nes --corrected --candidate
<translated debug>` and `<release>` → 17/17 match; a flipped-flag control is
rejected; unpatched commands unchanged; `cargo clippy -p xtask -- -D warnings`.

**A4b = N3. Standalone Rust import.** Tier `cheap` (escalates on generated
module wiring). Needs: A4a. Files: `supren/crates/supren-nes/**` (new),
`Cargo.toml` (workspace member), root `Cargo.lock` (new member entries),
`tools/emulators/nes.Cargo.lock`.
Do: as GB G1: move the corrected translation's core + mappers + APU into
`supren-nes` (lib) and `src/bin/nes_reference.rs` (runner), keep license
files (`LICENSE-PeakRacing`, Apache-2.0 NOTICE text). No logic edits.
Gate: `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console nes --corrected`
→ 17/17 match, debug and release; `cargo xtask check-licenses` passes.

### Phase B — independent correctness gates (host)

Each B-card adds a tool under `tools/emulators/` and a row in the gate table.
Scanline core: timing-sensitive suites are **probes** (scored, no regression
allowed), not pass/fail gates.

**B1. 6502 single-step vectors.** Tier `strong`. Needs: A4b.
Files: `tools/emulators/nes6502.py` (new), `supren/crates/supren-nes/src/cpu_test_bus.rs`,
`.../cpu_vectors.rs` (new, `#[cfg(test)]`), `tools/emulators/sources.sha256.json`.
Do: mirror `sm83.py` + `sm83_vectors.rs` for
[SingleStepTests/65x02](https://github.com/SingleStepTests/65x02) `nes6502`
set, pinned revision, decimal mode disabled. Compare registers, memory and
cycle count; compare bus cycle order only if the core exposes it (record
which). Undocumented opcodes included; the unstable ones (`8B ANE`, `AB LXA`,
`9B TAS`, `93 SHA`, `9F SHA`) may be listed as probes, by name, with the
reason.
Gate: `python3 tools/emulators/nes6502.py test` → every non-probe case passes,
both profiles; record count. Under ~10 s per profile (see the
[SM83 HALT lesson](gb-sm83-performance.md) if not).
Stop if: real CPU failures appear. Each becomes its own diagnosis card (strong)
appended after B1; do not fix inside B1.

**B1 result (2026-10-24).** Harness landed (`nes6502.py`, pinned
`2f6980a2`, 2.56M cases, ~1.5 s per profile); gate red. Findings and user
decisions in [nes-6502-vectors.md](nes-6502-vectors.md): 442,591 non-probe
cases unreachable (core reads `$0000-$1FFF` and `$2000-$401F` directly);
BRK/PHP/RTI differ only in live P bit 4; 12 JAM opcodes fall through. B1's
gate (every non-probe case passes, both profiles) is now met by B1b + B1c +
B1a together; B1 itself is `done` as harness.

**B1b. Test-only bus hook + JAM probes.** Tier `strong`. Needs: B1.
User decision (2026-10-24): a `#[cfg(test)]` bus hook inside `nes_cpu.rs`
(and wherever the core reads RAM/IO directly) is allowed, like GB's
`sm83_test_bus`. Production code paths must be byte-identical in behavior.
Also, by user decision, add the 12 JAM opcodes (`02 12 22 32 42 52 62 72 92
B2 D2 F2`) to the probe list, reason: "hardware locks up; vectors record a
convention; no game executes them". Files: `supren-nes/src/nes_cpu.rs` (and
other core files only for `cfg(test)` hook points), `cpu_test_bus.rs`,
`cpu_vectors.rs`, `tools/emulators/nes6502.py`,
`tools/emulators/sources.sha256.json` (B1's own pins only),
`docs/emulators/nes-6502-vectors.md`.
Gate: 0 unreachable cases; bus cycle order compared if the hook makes it
observable (record yes/no); remaining failures are exactly B1c's (P bit 4)
and B1a's (93/9B/9F page-cross) sets, listed by count; accept `--corrected`
17/17 debug and release; release `nes_reference` traces identical to before
on all 17 ROMs.

**B1c. B flag in live P.** Tier `strong`. Needs: B1b. User decision
(2026-10-24): diagnose, then correct. Check whether IRQ/NMI pushes use the
live P with bit 4 set (a handler would then see BRK). If observable: pinned
correction added to `corrections/nes-source.patch` (C reference) plus the
same change in `supren-nes`, regression case in `nes-regressions/`, and
`emulator-check/accept --corrected` stay green with the new expectations. If
provably unobservable: a comparator rule in `cpu_vectors.rs` with the proof
in the doc. Gate: 00/08/40 pass every case; accept 17/17; 17/17 ROMs.

**B1a. AHX/TAS high-byte defect.** Tier `strong`. Needs: B1c. Found by A1
([nes-cpu-diagnosis.md](nes-cpu-diagnosis.md)): `9F` AHX abs,Y, `93` AHX
(zp),Y and `9B` TAS use the same `(address>>8)+1` from the already-indexed
address with no page-cross handling that A3 fixes for SHX/SHY. No current
gate covers them. Diagnose against B1's vectors (these are on B1's unstable
probe list; decide per opcode whether the vectors' stable behavior is a
gate), propose a pinned patch as a new correction file, same rules as A3.

**B2. System ROM suites.** Tier `strong`. Needs: A4b.
Files: `tools/emulators/fixtures.json` (new NES entries only, marked
`required`/`probe`), `tools/emulators/nes-suites.py` (new),
`tools/emulators/expected/nes-suites.json` (new), `sources.sha256.json`.
Do: add from `christopherpow/nes-test-roms` at the pinned revision:
`cpu_interrupts_v2`, `cpu_timing_test6`, `branch_timing_tests`,
`ppu_vbl_nmi`, `ppu_sprite_hit`, `ppu_sprite_overflow`, `ppu_open_bus`,
`oam_read`, `palette_ram`, `vram_access`, `sprite_ram`, `apu_test` (all
singles), `blargg_apu_2005.07.30`, `mmc3_test_2`, `instr_misc`,
`dmc_dma_during_read4`; and [Holy Mapperel](https://github.com/pinobatch/holy-mapperel)
builds for mappers 0/1/2/3/4/7 (pinned release, hashes). Pass protocol per
ROM ($6000 status, or screen hash for older blargg ROMs) as in `check.py`.
Required = everything the patched C passes; probe = the rest.
Gate: `python3 -B tools/emulators/nes-suites.py --candidate <debug> --candidate <release>`
→ required all pass, probe score recorded. Mapper tests for 0/1/2/3/4/7 must
be required; if one fails, it becomes a diagnosis card, not a probe.

**B3. Save-state round trip.** Tier `strong`. Needs: A4b, S2.
Files: `tools/emulators/nes-state-roundtrip.py` (new).
Do: mirror `gb-state-roundtrip.py`: restore at four frames on every B2 ROM
plus the commercial smoke set (D5), require the uninterrupted trace, and
show a dropped register is detected.
Gate: all round trips match, both profiles.

**B4. Commercial smoke + visual review.** Tier `strong` (needs image reading).
Needs: A4b, P0. Files: `supren/crates/supren-nes/src/bin/nes_reference.rs`
(add `--png <dir> --at <frames>` and `--input script`),
`tools/emulators/nes-smoke.py` (new).
Do: run every library ROM for 3,600 frames with the GB scripted input
(Start, then A every 2 s, Right in alternate 10 s spells). Require no panic,
no hang (180 s timeout), and a non-blank frame by frame 1,200. Write PNGs at
frames 300/1200/3600 cropped to 240×224. The model reviews them against
expectations (title screen, playfield, HUD intact, no garbled tiles) and
lists defects per game as new diagnosis cards.
Gate: smoke passes for all ROMs; review written to
`docs/emulators/nes-visual-review.md`. Frame-hash snapshot saved under
`target/` for later regression checks (not a golden).

### Phase S — library shape (strong, design)

**S1. Safe instance API.** Tier `strong`. Needs: A4b.
Do: as GB S1. `Nes<H: Host>` owns its host; `Host` provides `prg_read`,
`chr_read`/`chr_write` (CHR-RAM), `prg_ram_read`/`write`, `draw_line(y,
&[u8; 256])` with palette indices + emphasis bits, `audio_sample`. No heap:
replace upstream `nes_malloc` for context, PRG/CHR and mapper state with
fields sized by the supported mappers (CHR-RAM 8 KB, PRG-RAM 8 KB inline;
ROM always through the host). Remove the 245,760-byte ARGB frame from the
core; the reference runner keeps its own ARGB buffer so traces are identical.
Two instances must work (test). A const constructor or in-place init (GB
needed one for `ActiveGame`).
Gate: traces identical to before S1 on every fixture (snapshot as C-cards),
all B gates unchanged, `size_of::<Nes<_>>()` printed and recorded (target
< 30 KB).

**S2. Persistence.** Tier `strong`. Needs: S1.
Do: as GB S2: `save_state`/`load_state` and `save_battery`/`load_battery`,
magic, version, ROM identity (iNES header + PRG/CHR CRC), explicit LE
fields, FNV trailer, every field destructured without `..`.
Gate: unit tests per rejection; B3 then becomes runnable.

**S3. Mapper feature gates.** Tier `strong`. Needs: S1.
Do: cargo features `mapper-all` (host default) and one per firmware mapper;
`default-features = false, features = ["mapper0", …]` must build. Unknown
mapper → init error, never panic.
Gate: `cargo build -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7`
passes; host gates unchanged with `mapper-all`.

### Phase C — behavior-preserving cleanup (cheap)

Same snapshot/gate discipline as [gb-cleanup-goals.md](gb-cleanup-goals.md).
Snapshot: release `nes_reference` trace of every NES fixture and library ROM
for 3,000 frames into `target/emulators/nes-cleanup/before/`; after the change
into `after/`; `diff -r` must be empty. Speed: `nes-bench.py` (D2) total ≥
0.95× the before binary. All Needs: S1 (D2 for the speed gate; until D2
exists, only the trace gate applies).

Each card is one run, one commit, files = the named module(s) plus `lib.rs`.

- **C1** *(trivial)*. Drop unused `#![feature(...)]`s one at a time.
- **C2** *(trivial)*. `false_0`/`true_0` → `false`/`true`.
- **C3**. Remove blanket `unused_mut`, `unused_assignments` allows; one lint
  per run.
- **C4**. Integer-promotion casts, one file per run, CPU first, then PPU,
  APU, bus, each mapper file for the firmware set. Metric: `as` count per
  file, before/after.
- **C5**. Unions/bitfields → plain fields or `u8` + const masks; drop
  `c2rust-bitfields` when unused.
- **C6**. C enum constants → Rust enums.
- **C7**. Needless `unsafe` removed, one module per run; remaining ones get
  `// SAFETY:`; then `#![deny(unsafe_op_in_unsafe_fn)]`.
- **C8**. Rust naming, one module per run via LSP rename; free functions
  on `&mut nes_t` → `impl Nes` methods.
- **C9**. Delete `dead_code` leftovers (list them in the report).
- **T1**. iNES header bounds tests: short file, PRG/CHR size beyond file,
  unknown mapper, NES 2.0 header. Error, never panic or OOB; if it panics,
  stop and report (becomes a strong card).
- **T2**. Bank-switch tables for mappers 1/2/3/4/7: register writes →
  selected PRG/CHR offsets, mirroring, MMC3 IRQ counter on A12 edges.

C-cards and D-cards may interleave; a cleaner core is easier to speed up, but
D1–D4 do not wait for C.

### Phase D — embedded readiness without hardware

Goal: know the instruction count per frame on Cortex-M33 before touching the
radio, and drive it under the target.

**D1. no_std link probe.** Tier `cheap`. Needs: S1, S3.
Files: `tools/emulators/nes-no-std-link.py` (new, copy of `gb-no-std-link.py`).
Do: link `supren-nes` for `thumbv8m.main-none-eabihf` with the firmware mapper
features and a computed (non-slice) ROM host.
Gate: probe builds; prints `.text`/`.bss` sizes; no `alloc`, no `std`, no
float soft-routines (`__aeabi_f*`/`__aeabi_d*`) in the symbol list.

**D2. Bench cartridges + host bench.** Tier `strong`. Needs: S1.
Files: `supren/crates/supren-nes/src/bench.rs` (new),
`tools/emulators/nes-bench.py` (new, copy of `gb-bench.py`).
Do: as GB `bench.rs`: generated NROM images (ROM bytes from a function of the
address), no NMI wait, rendering on, every frame worst case:
`nes-busy-bg` (CPU loop writing nametable via $2007 in vblank, BG on),
`nes-busy-spr` (64 sprites, 8 per line, sprite 0 hit polling),
`nes-busy-apu` (all five channels running, DMC looping). Each prints an
FNV digest of the last frame; host test prints them. `nes-bench.py` runs
candidates best of 3 × 6,000 frames and reports µs/frame and ratio.
Gate: digests stable across debug/release; record host µs/frame per case.

**D3. Unicorn Cortex-M33 instruction counter.** Tier `strong`. Needs: D1, D2, P0.
Files: `tools/emulators/m33-bench/` (new: bare-metal crate, `memory.x`),
`tools/emulators/nes-m33-bench.py` (new), `xtask/src/emulators.rs`
(`cargo xtask nes-m33-bench`).
Do: as GB's Phase 1 measurement (P0 chose Unicorn over QEMU). A `no_std`
`thumbv8m.main-none-eabihf` image (firmware release profile: opt 3, fat LTO,
`panic=abort`) linked at the RP2350's real addresses (XIP flash
`0x10000000`, SRAM `0x20000000`), hot emulator code in a `.nes_ramfunc`
section copied to SRAM at start, as the firmware will run it. It runs each
bench case for N frames, writes digest + frame count to a fixed RAM
location, then hits a `bkpt`. The Python driver (Unicorn ≥ 2.1 in a venv
under `target/emulators/unicorn-venv`, pinned version recorded) maps those
regions, sets `UC_CPU_ARM_CORTEX_M33`, counts executed instructions with a
basic-block hook (block size from Capstone or the block's instruction
count), once for warm-up frames and once for warm-up + N; the difference / N
= instructions per frame. `--hot` aggregates counts per block address and
maps them to functions with `addr2line -i` (inlined frames included), like
GB's PC-sample report.
Gate: digests equal the host digests from D2 (proves the target ran the same
work); repeat runs give identical counts; report table instructions/frame
per case and the estimated ms/frame at 1.4 CPI / 275 MHz.
Stop if: Unicorn's M33 model rejects an instruction the image uses (FPU,
DSP, `ldrex`): report the PC and opcode; do not change codegen flags to
avoid it without a user card.

**D4. Record baseline and decide.** Tier `strong`. Needs: D3.
Files: this doc (Phase D results section).
Do: record counts. Decision, worst case:
- ≤ 2.0M: Phase D done; go to E.
- 2.0–3.27M: run D5 perf cards until ≤ 2.0M, then E.
- > 3.27M: D5 is required; if after three D5 cards the count is still
  > 3.27M, user card: frame skip, mapper scope or source change.

**D5.n. Performance cards.** Tier `strong` to propose, `cheap` to execute.
Needs: D4. The strong model reads `--hot` output and appends cards of the form
"change X in file Y; expected saving Z instructions/frame". Each executes
with: snapshot diff empty, all B gates unchanged, Unicorn count must drop by
≥ 1% or the change is reverted (record the miss). Candidates from GB, in
expected-payoff order, only when `--hot` points at them:
1. PPU line renderer: 8 pixels per tile fetch via 2-bit decode table into a
   padded line buffer; sprite loop with hoisted per-line checks.
2. CPU dispatch: inline opcode fetch from the current PRG page, constant
   cycles per opcode (no table load from flash), one `execute::<OP>` per
   opcode.
3. Bus: last-page fast path for PRG and CHR reads; RAM/zero-page fast path.
4. APU: skip silent channels; batch sample generation per frame segment.
5. Idle loops: detect `LDA $2002; BPL` / `LDA zp; BEQ` spins on vblank flag
   or NMI counter and jump to the event, checked to leave A and P unchanged.
6. `repr(C)` with hot fields first (one-instruction `ldr` offsets).

**D6. RAM code budget.** Tier `cheap`. Needs: D4.
Do: report `.nes_ramfunc` size from the D3 image and any veneer from RAM
code into flash (`arm-none-eabi-objdump -d`, branch targets outside the
section). Gate: size ≤ 40 KB (GB's `.gb_ramfunc` is 38.5 KB); zero veneers
into flash on the hot path.

### Phase E — Supren integration, host-tested

Mirror `supren-games/src/gameboy/`. Firmware builds but is not flashed.

**E1. Design note.** Tier `strong`. Needs: D4, S2, S3.
Files: `docs/emulators/nes-supren-integration.md` (new).
Do: concrete layout using the GB pieces: session scratch budget (frame
240×224 indices = 53,760 B vs GB's 17 KB; or a line ring with `beam.rs`;
pick by RAM math), RAM code, sound ring, page cache pool size for PRG + CHR
(CHR-ROM is read ~80× per scanline: page cache last-page path or copying
the active CHR banks into RAM, decided by host `working_set` numbers), PRG-RAM
through the cache like GB cart RAM. `ActiveGame` size impact. Firmware RAM
must stay within what GB uses (440.3 KB release) unless a user card
approves more.
Gate: note lists every buffer with bytes and total; a user card follows if
the total exceeds the GB footprint.

**E2. Game module.** Tier `strong`. Needs: E1.
Files: `supren/crates/games/src/nes/**` (new), `define_games!` entry,
`session_scratch.rs`, `gameboy/cart.rs` only to share the page cache
(extract, do not fork).
Do: `GameId::Nes`, ROM list from `/NES` (`.nes`), iNES parse, `NesLive:
GamePlugin`, runner at 60.0988 Hz with GB catch-up rules, input map,
palette → RGB444 (a fixed 2C02 palette table, documented source), 240×224
crop at y = 48.
Gate: `cargo xtask test` passes; `active_game_size_is_known_and_bounded`
and stack-budget pass; host test plays a bench cartridge through the plugin
and matches the D2 digest.

**E3. Host cartridge tests.** Tier `cheap`. Needs: E2, P0.
Files: `supren/crates/games/src/nes/cart_diag_tests.rs` (new).
Do: copy GB's `cart_diag_tests.rs` shape: frame-exact cached vs direct ROM
over 3,600 frames for every library ROM; `working_set`, `miss_bursts`,
`host_speed` (ignored tests). Save file ends identical to direct PRG-RAM.
Gate: equality test passes for every ROM; miss numbers recorded in the E1
note.

**E4. Sound.** Tier `strong`. Needs: E2.
Do: APU rate parameter (host fixtures keep their rate so PCM hashes stay),
ring + mixer voice as GB, skip-on-backlog rule. Gate: B2 APU gates unchanged;
host test: 10 minutes of a bench APU case, zero ring under/overflows.

**E5. Firmware tasks + diagnostics build.** Tier `strong`. Needs: E2, E4.
Files: `supren/src/tasks/nes_emu.rs` (new), reuse `gb_card.rs` card lending
(rename to shared only if needed), `memory.x` (`.nes_code` overlapping
`.nes_session`, as GB), `nes/diag.rs` + `diag_off.rs` behind
`nes-diagnostics`.
Gate: `cargo xtask build-release` passes, RAM report recorded vs GB;
`cargo xtask no-panic` passes; `cargo xtask clippy`; veneer check from D6 on
the real firmware ELF.

**E6. Device tooling.** Tier `cheap`. Needs: E5.
Files: `xtask/src/main.rs`, `xtask/src/emulators.rs`.
Do: `cargo xtask nes-upload <files>` (copy of `gb-upload`, folder `/NES`) and
`cargo xtask nes-play-device "<rom>[#profile][#input]" [secs]` (copy of
`gb-play-device`, `nes-play` lines). Gate: both build and `--help` works;
`nes-play-device` dry-run prints the probe build path.

### Phase F — on hardware

Only now is the radio needed. Each F-card starts with a `user` step: "radio
connected over USB + debug probe, SD card in, ROMs uploaded".

**F1. Upload and first boot.** Tier `user` then `cheap`. Needs: E6.
Do: `cargo xtask nes-upload` the library; `nes-play-device` each bench case
built in (`#bench`), 30 s. Gate: device digest equals host digest; emu fps
recorded.

**F2. Calibrate.** Tier `strong`. Needs: F1.
Do: compare device µs/frame with D3 counts → measured CPI. Record it in
[Fixed numbers](#fixed-numbers). If CPI > 1.6, XIP misses are likely:
check `.nes_ramfunc` placement and veneers before optimizing.

**F3. Library run.** Tier `cheap`. Needs: F2.
Do: every library ROM, `#input`, 40 s; table as GB's device results (emu,
drawn, avg, max, drop, beam, sd/min, dry, ovf, skip, saves).
Gate: table written to the integration note. Full speed = emu ≥ 59 for every
ROM; any ROM below becomes a D5-style perf card (with `#profile` data) or a
cache card.

**F4. Saves and edge cases.** Tier `user` then `strong`. Needs: F3.
Do: battery save in Zelda and Final Fantasy survives power cycle; corrupt
and truncated `.nes` file rejected with a message; leaving and re-entering
resumes. User confirms the picture "looks right" on the panel for 3 games.

## Gate table

Filled in by the card that creates each gate. A cheap card compares against
these exact values.

| Gate | Command | Required |
| --- | --- | --- |
| Unpatched C | `cargo xtask emulator-check --console nes` | exit 1, only `nes-cpu-07`; unit 99/95/0/4 |
| Patched C | `cargo xtask emulator-check --console nes --corrected` / `emulator-sanitize ... --corrected` | exit 0: 17/17, unit 99/95/0/4, 3/3 regressions; sanitizer clean |
| Rust replay | (A4a/A4b) `emulator-accept --console nes --corrected` | all 17 match, both profiles |
| 6502 vectors | `python3 tools/emulators/nes6502.py test` | B1 (before B1b): non-probe 1,942,291 pass / 125,118 fail / 442,591 unreachable; B1b: non-probe 2,390,000 run / 2,365,012 pass / 24,988 fail (00/08/40 P bit 4 only) / 0 unreachable. B1c: 0 non-probe fail (live-B rule, proof in nes-6502-vectors.md); probes 28,620/170,000. B1a: non-probe 2,420,000/2,420,000 (93/9B/9F gated); probes 13,323/140,000 (8B, AB, 12 JAM) |
| System suites | (B2) | required _tbd_ / probe _tbd_ |
| State round trip | (B3) | all match |
| Smoke | (B4) | all library ROMs |
| Unit tests | `cargo test -p supren-nes --lib` (+ `--release`) | _tbd_ |
| Snapshot | C-card diff | empty |
| Host speed | `nes-bench.py` | ≥ 0.95× before |
| M33 count | `cargo xtask nes-m33-bench` | ≤ before (D5: −1%) |
| Licenses | `cargo xtask check-licenses` | pass |

## Status board

| Card | Tier | Status |
| --- | --- | --- |
| P0 | user | done |
| A1 (N1) | strong | done |
| A2 (N2) | strong | done |
| A3 | strong | done |
| A4a | strong | done |
| A4b (N3) | cheap | done |
| B1 | strong | done (harness; gate via B1b/B1c/B1a) |
| B1b | strong | done |
| B1c | strong | done |
| B1a | strong | done |
| B2 | strong | ready |
| S1 | strong | blocked |
| S2 | strong | blocked |
| S3 | strong | blocked |
| B3 | strong | blocked |
| B4 | strong | blocked |
| D1 | cheap | blocked |
| D2 | strong | blocked |
| D3 | strong | blocked |
| D4 | strong | blocked |
| D6 | cheap | blocked |
| C1–C9, T1, T2 | cheap | blocked |
| E1 | strong | blocked |
| E2 | strong | blocked |
| E3 | cheap | blocked |
| E4 | strong | blocked |
| E5 | strong | blocked |
| E6 | cheap | blocked |
| F1–F4 | user/mixed | blocked |

`blocked` here means "Needs not done"; the runner treats a blocked card whose
Needs are all done as ready. D5.n and diagnosis cards are appended as created.

## Reference

### ROM library

P0 (2026-10-24): `~/Downloads/NES/NES/`, 5,786 zipped No-Intro-style
dumps (one `.nes` per zip; extract to `target/`, never commit). Use these
exact files for the library set; skip Beta/Proto/Pirate/Virtual Console
variants:

`Super Mario Bros. (World)`, `Super Mario Bros. 3 (USA) (Rev 1)`,
`Legend of Zelda, The (USA) (Rev 1)`, `Mega Man 2 (USA)`, `Mega Man 3 (USA)`,
`Kirby's Adventure (USA) (Rev 1)`, `Castlevania (USA) (Rev 1)`,
`Metroid (USA)`, `Punch-Out!! (USA)`, `Tetris (USA)`,
`Dr. Mario (Japan, USA) (En) (Rev 1)`, `DuckTales (USA)`, `Contra (USA)`,
`Ninja Gaiden (USA)`, `Final Fantasy (USA)` (each `.zip`).

PAL (see Decisions): pick PAL counterparts (`(Europe)`) of a few of these
when the first PAL gate card is written.

### P0 answers

1. Decisions: confirmed by the user with edits (2026-10-24): region NTSC
   **and PAL**; picture keeps the 240×224 crop as default, with a future
   user-selectable offset.
2. ROM library: recorded above.
3. Instruction counter: Unicorn instead of QEMU (no system install;
   pip in a venv under `target/`). D3 updated.

### What carried over from GB, and what does not

- Carried: frozen C + pinned patches instead of editing vendor; C2Rust import
  then cleanup under byte-identical traces; independent vectors before
  cleanup; bench cartridges with digests; instruction counts in an M33 model
  (Unicorn, as GB) before device runs; page cache + card lending;
  beam-shared picture; GB sound ring rules; `*-play-device` with scripted
  input.
- Different: PeakRacing is a scanline core, so cycle-exact PPU suites are
  probes, not gates; CHR fetches add a second hot ROM stream that GB did not
  have; 256-wide picture needs the crop; mappers are a feature-gated set, not
  "all in"; GB's 2.3× timing-correction cost does not apply unless a B-card
  forces a timing rewrite (that rewrite would be a user decision).
