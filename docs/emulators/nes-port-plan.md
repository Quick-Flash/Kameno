<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES port: goal-runner plan

End-to-end plan from imported Rust core (CPU vectors green; six required
MMC1/MMC3 suite failures remain; see [nes-suites.md](nes-suites.md)) to NES ROMs playing from the SD card on the radio. It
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

Status lives in [Status board](#status-board): `pending`, `ready`, `blocked`, `done`,
`needs-strong`, `needs-user`. Only the runner edits it.

### Routing

Lead = current primary agent. Cheap worker = `gpt-6-luna`. This plan explicitly
requests Luna subagent delegation for bounded work; workers never spawn workers.
Lead owns architecture, hardware semantics, diagnosis, performance choices and
acceptance. Lead may implement strong work directly or turn its mechanical
parts into cheap child cards. Default: one writing worker; concurrent workers
only for disjoint paths. Send fresh briefs with relevant context, not full history.

1. Derive readiness from Needs. `pending` plus all Needs done means ready.
   Pick next ready card; continue across cards and context compactions.
2. Before dispatch, lead expands incomplete cards into executable contracts:
   exact Files, commands, expected results, before metric, Stop if. Add child
   cards here when needed. Documentation/status updates are allowed alongside
   every card. No worker invents its own acceptance criterion.
3. Cheap failure: preserve report, restore only that worker's edits, retry once
   with failure evidence. Second failure or scope surprise returns to lead.
4. Lead diagnoses failures, repairs or splits cards, then continues. A difficult
   task is not a user decision. Work on independent ready cards while blocked.
5. Ask user only for missing external access, physical action, or changes to
   approved product scope/quality. Record question and continue unrelated work.
6. Lead reviews patch and gate evidence. On success, update board and commit
   scoped card (`nes <ID>: <title>`, no Co-Authored-By trailer). Never commit
   unrelated existing changes. Continue until host acceptance H1, then hand off F.

At run start record tracked diff and untracked paths. Existing changes belong
to user; retain them, including B2 tooling currently untracked. No blanket reset,
clean, stash, or rollback over user work. If shared edits prevent safe rollback,
lead resolves patch ownership first. Workers report; lead controls commits.

### Runner prompt

```text
Finish NES through H1 in docs/emulators/nes-port-plan.md: host validation,
Supren integration, release firmware and tooling ready for hardware tests.
Read AGENTS.md. Follow Routing and Worker contract. Explicitly delegate bounded
implementation and verification tasks to gpt-6-luna; lead owns design,
diagnosis and acceptance. Repair incomplete card contracts before dispatch.
Start B2a/B2b; honor approved P0/P1 decisions. Optimize without sound/support
cuts; defer unresolved performance debt and finish other work. Battery saves
only. NES RAM below GBC footprint, shared reservations without firmware growth.
Preserve existing work and frozen inputs. Never weaken required correctness
or smooth-gameplay goals to claim success. Continue across cards and context
compactions; maintain durable status, evidence and next actions. One summary
per completed card: ID, model, result, gate counts, performance change.
Do not flash hardware. Finish H1 or report genuine external blocker and exact
remaining work. Hardware smoothness remains unverified until Phase F.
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
surprising. If a Stop-if condition or an unlisted file is needed, report to lead.
Restore only edits made for this card; preserve pre-existing changes. Format only crates you changed
(`cargo fmt -p <crate>`); never run workspace-wide `cargo xtask fmt`.
```

### Global escalation rules

- Changing an expected count, golden, hash pin or fixture list, except in a
  card whose Do says so and names the new value's source.
- A fix that masks a sanitizer report (clamp, bigger array, disabling UBSan).
- Behavior-preserving speed gate below 0.95× before: reject patch. Correctness
  corrections may cost speed; lead records cost and adds measured perf work.
- Any source, license, mapper-scope or display-fit decision not already
  recorded here.
- Firmware or production `memory.x` changes before Phase E. D3 scratch linker
  scripts are allowed. Escalation returns to lead; does not end entire run.

Correction cards may update named corrected expectations and their hash pins
only from independent test protocols or documented hardware evidence. Preserve
frozen vendor inputs and original goldens. Probe improvements are recorded and
promoted with evidence; a changed expected status cannot hide a regression.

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

## Smooth gameplay acceptance

User requirement (2026-10-25): normal gameplay has no noticeable stutters.
Initial game loading and genuine scene/area transitions may pause. Average FPS
alone cannot pass this requirement. Host measurements predict feasibility;
only device runs and user observation establish final acceptance.

- Emulation advances at selected region's native rate with stable pacing.
  Preserve slowdown generated by original game; distinguish it from emulator
  deadline misses. No recurring frame skip or audio drop as performance fix.
- Device diagnostics record emulation time, full presentation intervals,
  deadline misses, audio underruns/overruns, catch-up/skips, SD stall durations,
  and longest consecutive misses. Report p50/p95/p99/max plus event timeline;
  avoid per-frame logging that changes timing.
- Initial engineering gate: each selected title gets at least 10 minutes of
  active gameplay after warm-up in shipping build, including cache churn and
  battery-dirty work. Zero emulator-caused missed presentation deadlines and
  audio underruns/overruns during normal gameplay. Measure sustainable panel
  cadence in E1; stable panel refresh repetition caused by rate mismatch is
  documented separately from late emulator frames. If panel cannot present
  native cadence smoothly, lead records physical limit and asks before cuts.
- Mark load/transition intervals from reproducible input/video and scene events
  before judging misses; cache misses alone never qualify as transitions.
  Report excluded time and worst load pause. No blanket exclusions for hard games.
- Synthetic worst-case counts ≤ 2.0M/frame remain headroom target, not proof of
  smoothness. Profile and fix SD/cache/audio/display interference on device.
- Scripted menus or demos cannot stand in for active gameplay; F3 records
  routes/input scripts and observation evidence. User judges perceptible
  smoothness and sound on representative demanding titles in F4.

## Decisions (recorded defaults)

Approved defaults stay in force. New scope decisions go in P1 below.

- **Source.** PeakRacing/nes `72326d82`, after N1/N2 repairs. Fallback rib
  only via a new user decision ([candidates](nes.md#source-candidates-reviewed-2026-10-24)).
- **Region.** NTSC and PAL.
- **Firmware mappers.** 0 (NROM), 1 (MMC1), 2 (UxROM), 3 (CNROM), 4 (MMC3),
  7 (AxROM), 9 (MMC2, Punch-Out!!; approved2026-10-25). Host builds keep every mapper for regression; firmware compiles
  only the set behind cargo features. Expansion audio off in firmware (none of
  these mappers have it).
- **Picture.** 240×224 at 1:1: drop 8 px left and right (many games hide the
  left column already), drop the 8 overscan lines top and bottom, center at
  y = 48. No scaling. Preserve 6-bit color plus all three emphasis bits. S1/E1 choose explicit
  encoding (nine bits do not fit one byte); budget full storage and per-line
  palette changes. Convert to RGB444 while drawing. Selectable crop offset deferred.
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
Fantasy (covers mappers 0/1/2/3/4/7/9 and battery RAM). Record path in
[reference: ROM library](#rom-library). (3) install `qemu-system-arm`
(≥ 9.0, with TCG plugins: `/usr/lib/qemu/plugins/libinsn.so`). Answered in
[P0 answers](#p0-answers).
Gate: the three answers are written into this file. Historical QEMU request
was superseded by approved Unicorn choice; do not ask it again.

**P1. Product decisions closed (2026-10-25).** Tier `user`. Needs: P0.
Files: this doc. User answers:
1. Optimize performance as far as practical without cutting sound or approved
   game/mapper support. If targets remain unmet, record measured gap and next
   experiments, defer performance work, and finish all other runnable work.
   Revisit performance with user later; do not stop entire run or claim smoothness.
2. Battery saves only. No full-machine save-state serialization, internal
   snapshot subsystem, or save-state UI. B3 omitted. Trace/frame snapshots used
   for regression comparison remain allowed; these are not restorable states.
3. NES runtime RAM must be less than measured GBC runtime footprint. GB/GBC and
   NES run exclusively; reuse/overlay existing emulator session memory, hot-code
   storage and cache pools instead of adding simultaneous reservations. Combined
   firmware RAM reservation must not increase from adding NES. Preserve stack
   safety and other firmware needs. E1 verifies baseline from current GBC build;
   historical 440.3 KB figure is reference, not substitute for measurement.
Lead may choose cache shape, allocation-free layout, audio sample rate that
preserves sound quality, and tests without another product approval. No sound
quality cuts, recurring frame skip, scope cuts, or increased RAM cap authorized.
Gate: answers recorded here; affected S/D/E/F cards follow them. Complete.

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
builds for mappers 0/1/2/3/4/7/9 (pinned release, hashes). Pass protocol per
ROM ($6000 status, or screen hash for older blargg ROMs) as in `check.py`.
Required = everything the patched C passes; probe = the rest.
Gate: `python3 -B tools/emulators/nes-suites.py --candidate <debug> --candidate <release>`
→ required all pass, probe score recorded. Mapper tests for 0/1/2/3/4/7 must
be required; if one fails, it becomes a diagnosis card, not a probe.

**B2 result (2026-10-25).** Suite tooling landed (`nes-suites.py`, 81
ROMs, ~15 s); gate red: 36/42 required, 0/39 probes; Rust equals corrected C
on every ROM. Six mandatory mapper failures, details in
[nes-suites.md](nes-suites.md). User decisions: B2a and B2b approved as strong
cards; `mmc3_test_2` 6-MMC3_alt stays a probe (MMC3A behavior, cannot pass
alongside 5-MMC3, which SMB3/MM3 boards need). B2's gate is met when B2a and
B2b land.

**B2a. MMC3 A12 IRQ clocking.** Tier `strong`. Needs: B2. `nes_mapper4.c`
clocks the IRQ counter only from per-scanline `mapper_hsync`, so A12 rises
from `$2006`/`$2007` never clock it, and it skips the IRQ on reload-to-0
(MMC3A behavior; target is MMC3B). Pinned correction as A3 (C patch +
`supren-nes` + regression in `nes-regressions/`, ledger, pins). Keep the
scanline renderer's sprite/BG A12 behavior equivalent for games.
Gate: `mmc3_test_2` 1/2/3/5 pass; 6 stays probe; Holy Mapperel M4 unchanged;
corrected check/sanitize 17/17; accept 17/17; 6502 vectors unchanged;
`nes-suites.py` no regressions; report which corrected traces changed.

**B2b. MMC1 WRAM enable + CHR-RAM banking.** Tier `strong`. Needs: B2a.
`nes_mapper1.c` keeps only `shift & 0x0F` (ignores `$E000` bit 4 WRAM
disable), lacks SNROM `$A000` bit 4 WRAM disable, fails 4 KB CHR-RAM banking
in both windows, and lacks SUROM PRG A18. Pinned correction as A3. Add
SUROM to the suite gate if a Holy Mapperel build exists.
Gate: Holy Mapperel SKROM and SNROM show 0000 (screens recorded as
`pass_screen`), SUROM passes if added; same regression gates as B2a.

**B3. Full-machine snapshot round trip.** Omitted by P1 (2026-10-25).
Battery persistence is tested by S2/E3/F4; do not build save-state subsystem.

**B4. Commercial smoke + visual review.** Tier `strong` (needs image reading).
Needs: A4b, P0. Files: `supren/crates/supren-nes/src/bin/nes_reference.rs`
(add `--raw <dir> --at <frames>` and `--input script`; smoke tool
converts raw ARGB dumps to cropped PNG using Python standard library),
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

**B5. PAL acceptance.** Tier `strong`. Needs: B2a, B2b.
Files: `supren/crates/supren-nes/**`, `tools/emulators/nes-pal.py` (new),
`tools/emulators/nes-smoke.py`, `tools/emulators/nes-suites.json`,
`docs/emulators/nes-pal.md` (new); corrections/pins only via named child card.
Do: inspect existing PAL timing and select explicit NTSC/PAL from cartridge
metadata; reject unsupported timing modes clearly. Pin Europe counterparts of
SMB1, SMB3 and Mega Man 2 from local library, plus suitable licensed PAL tests.
Record hashes, timing sources, region frame period, CPU/PPU ratio and APU rates.
Test PAL frame accounting, audio duration, repeatability, debug/release equality,
and scripted 3,600-frame commercial smoke. Do not run PAL at NTSC speed or claim
C agreement alone proves PAL correctness. Independent failures become correction
cards; NTSC gates stay unchanged. Lead supplies exact commands before dispatch.
Gate: all selected PAL tests pass, visual review recorded, region timing flows
through D benches, E pacing/audio and F device tests.

**B5a. PAL header selection and noise/DMC periods.** Tier `strong`.
Needs: S1/D1. Independent of T2 test-only edits. Files: Rust `src/nes_apu.rs`,
`src/nes_rom.rs` (legacy header timing only), pinned C correction patch/ledger/
pins, new `nes-regressions/pal-region.c`, PAL evidence docs. Frozen vendor and
original goldens untouched. Correct header timing for iNES byte9 and NES2 byte12
(dual defaults NTSC; Dendy rejects); ROM DB may override explicit default as
existing policy. PAL noise/DMC lookup tables follow NESdev APU_Noise/APU_DMC.
Preserve all NTSC period values and current quarter-frame sequencer model.
Mirror observable C/Rust changes. C baseline helper may add explicit NTSC reset
so reusing context cannot retain PAL timing. Core owned initializer already
selects header timing; legacy loader/reference must match. Independent literal
NTSC/PAL DMC periods plus noise LFSR states after183/220 output samples and
header/region/audio sizing tests must fail frozen C and pass corrected C.
No copied unlicensed PAL test binaries: new reduced regression is MPL-2.0,
expected values derived from primary hardware tables/shift-register rule.
Full quarter-cycle APU accuracy remains known source limitation, not claimed by
this correction. Gate normal/ASan/UBSan C, Rust debug/release units, current
replay/system/vectors/commercial unchanged. B5 overall still needs pinned Europe
commercial harness, explicit frame/audio accounting and visual review.

**B7. SRAM OAM DMA audit (no correction needed).** Tier `strong`. Needs: S1d1.
Direct source check and scratch regression disproved initial gap hypothesis:
`nes_get_dma_address` returns null for SRAM, then caller already falls back to
per-byte CPU bus reads. B6 baseline passes all 12 SRAM DMA/protection/cycle
checks without proposed predicate change. Frozen failures are existing B2b
MMC1 protection defects. Do not add source patch or duplicate correction entry.
Investigation retained under `target/nes-sram-dma-probe`; extra scratch test
is not shipping source. S1d1 callback-mode predicate preserves same behavior.

### Phase S — library shape (strong, design)

**S1a. Canonical generated context types.** Tier `cheap`. Needs: B2a, B2b.
Files: the 202 noncanonical source files currently declaring `pub struct nes`
under `supren/crates/supren-nes/src/` (includes runner and mapper modules),
plus this doc and instance-design evidence note. Canonical declarations in
`src/nes.rs` stay unchanged. Do: replace structurally identical reachable
struct/union declarations with aliases to canonical `crate::nes` types
(`supren_nes::nes` in runner). Preserve local names; leave out-of-closure
mapper/header types alone. Remove imports only if aliasing made them unused.
No layout, function behavior, ownership or framebuffer changes in this card.
Lead scratch audit found 203 contexts and 14,413 exact mappings over71 types;
refresh against current source before applying. Stop on any nonidentical mapping.
Gate: debug/release build, required CPU vectors unchanged, corrected replay
17/17, system suites43/43 with unchanged probes, and B4 scripted library trace
hashes unchanged for15 titles at3,600 frames. Confirm only one actual `nes`
struct remains and aliases cover every removed context. Lead reviews patch.

**S1b. One-frame execution primitive.** Tier `cheap`. Needs: S1a.
Files: `supren/crates/supren-nes/src/nes.rs`, plus lead evidence docs.
Do: extract existing `nes_run` loop body into crate-private unsafe `run_frame`
that takes context pointer and fractional dot remainder, executes exactly one
frame and returns updated remainder. Existing `nes_run` still resets CPU once,
initializes remainder once and loops calling this primitive until quit. No
instruction, rendering, IRQ, audio order, callback or layout changes. This
primitive is required by owned API; resetting CPU on each step is forbidden.
Gate: debug/release build; direct before/after17 fixture+82 suite stdout/stderr
exact in both profiles; existing B4 commercial traces unchanged. Lead then
checks corrected replay and CPU vectors as needed for owned API acceptance.
Stop on body changes beyond extraction or output differences.

**S1c. Instance output and native scanlines.** Tier `strong` design, `cheap`
implementation. Needs: S1b. Files: `src/nes.rs`, `src/nes_apu.rs`,
`src/bin/nes_reference.rs`, new `src/output.rs`, `src/lib.rs` under supren-nes;
lead design/evidence docs. Do: per-context output callbacks/data pointer; emit
native 6-bit palette-index lines plus captured PPUMASK byte and context-specific
APU blocks/frame completion. Replace full core ARGB frame with256-pixel working
line; host runner owns complete ARGB frame and mutable counters/hashes. Callback
borrows last only for synchronous call. Move existing64-color table to output
module; baseline runner decodes native indices with same table, preserving old
reference behavior. Retain mask data; actual grayscale/emphasis display behavior
requires named B6 correction below, not silently dropped in framebuffer format.
Default no-output core instances must execute without global output symbols.
Keep CPU/APU/render order and mapper fetch effects unchanged. Existing unsafe
raw allocation API may remain during migration; final runner must use owned API.
Gate: debug/release build; direct198 fixture/suite comparisons, required vectors,
corrected replay and43/43 suite unchanged;15 commercial trace/capture hashes
unchanged. Core size must drop by at least240KB; report exact size. This is
output prerequisite, not completed safe owned API or no_std proof.

**B6. Grayscale/emphasis output acceptance.** Tier `strong`. Needs: S1c.
Files: `src/output.rs`, renderer/output tests and host runner, pinned correction
C patch/ledger/regressions and named source pins, NES evidence docs. Do: audit
current core's missing PPUMASK grayscale/emphasis behavior against primary PPU
sources. Implement shared deterministic palette conversion for host and firmware,
including NTSC/PAL emphasis mapping; name chosen analog palette approximation.
Independent pixel cases prove grayscale masks raw index with0x30 before palette
lookup and all emphasis combinations survive line output/frame storage. Mirror
observable corrections in C reference with independent tests; document justified
trace changes instead of weakening comparison. Lead specifies exact card commands
and scope after audit. Gate: independent color cases pass; corrected replay,
system/vector/smoke no unexplained regressions. E1 needs B6 done.

**S1d1. Host CPU ROM/RAM bus.** Tier `strong` design, `cheap` implementation.
Needs: S1c, S3a. Files: `src/nes.rs`, `src/nes_cpu.rs`, `src/nes_mapper.rs`,
`src/bin/nes_reference.rs`, `src/lib.rs`, new `src/bus.rs` under supren-nes.
Do: add per-context mandatory CPU bus vtable behind optional static table
reference, plus four checked-by-mapper PRG bank offsets. Common banking always
records normalized offsets; host-bus mode avoids constructing raw ROM pointers.
CPU PRG and PRG-RAM reads/writes route host callbacks, retaining mapper-specific
handlers and MMC1 protection order. OAM DMA and DMC reads use same mapped bus;
no CPU cycle changes. Runner installs bus on approved seven mapper IDs, using
its existing allocations during migration; other host mapper storage remains
functional. Final owned API will replace those allocations with Host storage.
No fake/sentinel ROM pointers. No new dependencies/configuration or alternate
emulation algorithm. Gate: before/after 198 exact outputs plus 15 commercial
traces/captures, CPU vectors, targeted PRG bank/DMA/RAM callback tests. This
card does not finish allocation-free ownership or PPU host access.

**S1d2. Host CHR/PPU bus.** Tier `strong` design, `cheap` implementation.
Needs: S1d1. Files: `src/bus.rs`, `src/nes.rs`, `src/nes_cpu.rs` (test vtable
initializers only), `src/nes_ppu.rs`, `src/nes_mapper.rs`,
`src/nes_mapper/nes_mapper1.rs`, `src/bin/nes_reference.rs`.
Do: extend mandatory bus table with CHR read/write callbacks; normalize eight
CHR bank offsets. In host storage mode, ROM/RAM pattern slots have null direct
pointers and use callbacks; internal MMC3 protection RAM/nametables retain real
pointers. Common and MMC1 CHR-RAM banking update offsets without null-pointer
arithmetic. Route PPUDATA and BG/sprite row fetches through mapped storage.
Preserve MMC2 latch ordering: current tile's source is captured before latch
changes; next tile sees new bank. Never read current bank after changing latch.
Runner uses same CHR callbacks on approved mappers, keeping extra host mappers'
existing contiguous storage. Gate: focused ROM-write protection, CHR-RAM banks,
PPUDATA buffer and MMC2 old-tile/new-bank tests; 198 before/after outputs and
15 commercial trace/capture hashes unchanged, CPU/replay/system gates green.
No new allocation, dependencies, CLI mode or emulation algorithm.

**S1e. Resumable visible scanlines for existing strip buffers.** Tier `cheap`
implementation after lead boundary review. Needs: S1d2, B6 accepted. Files:
`src/nes.rs`, focused tests in same file or existing output test module only.
Do: split current `run_frame` into begin-frame, exactly one visible-line step,
and finish-frame phases without changing CPU/APU/mapper/output order. Keep
crate-private `FrameStepper { dot_remainder: u8, in_frame: bool }`; existing
`nes.scanline` tracks next visible line. Each step emits exactly one visible
line and completes its CPU/APU work; final visible-line step also executes
postrender/vblank/prerender and frame callback, returning frame-complete bool.
No allocation, frame cache, new task, public API or timing algorithm. Existing
`run_frame` loops this primitive and returns remainder; `nes_run` reset behavior
stays unchanged. This boundary lets firmware fill existing 32-row display strips
without keeping full NES image. Stop if preserving exact order requires broader
changes. Tests: 240 ordered lines and one completion per frame; yielding between
steps preserves state/output versus uninterrupted frames, including remainder
across NTSC/PAL frames. Gates: debug/release builds/tests, corrected 17/17 replay,
43/43 required system suite, required CPU vectors and 15 commercial traces/captures
unchanged. Lead owns full gate run and source diff/order review before acceptance.

**S1f. Allocation-free owned lifecycle.** Tier `strong` (lead takes over while
Luna quota exhausted). Needs: S1e. Files: `src/instance.rs` (new), `src/lib.rs`,
`src/nes.rs`, `src/nes_rom.rs`, selected mapper0/1/4 storage branches, focused
instance tests; runner migration is next slice. Implement pinned `Nes<H>` in
caller-provided storage. Host owns paged ROM, PRG-RAM and CHR-RAM; wrapper owns
selected mapper1/4/9 register union and MMC3 protection RAM. Explicit owned-mode
storage fields distinguish legacy allocation/deallocation behavior. Preserve
same selected mapper init/banking/CPU/PPU/APU paths. Stream ROM CRC through Host
and reuse existing ROM database overrides. Header metadata validates total size,
effective mapper feature/board constraints and writable backing capacities.
Install host bus before mapper dispatch; seed inline register after dispatch,
before mapper init. No sentinel RAM/ROM pointers, heap stubs or ROM copies.
Expose pinned frame/line stepping, controls, immutable trace context and Host
access required by runner/integration. No full snapshot API. Test independent
instances, all seven selected mapper constructors, unsupported/disabled mapper
and invalid backing rejection, drop/initialization failure, absence of legacy
allocation calls. Gate debug/release tests/builds and current replay/system/
vector/smoke unchanged before runner migration. S1 remains incomplete until
runner uses owned API and no_std target linkage/size gates pass.

**S1g. Runner uses owned selected-mapper lifecycle.** Tier `mixed`.
Needs: S1f. Files: `src/bin/nes_reference.rs`, `src/instance.rs` (one safe
split accessor for immutable trace context plus mutable Host only), tests/docs.
PC Host owns test RAM/full output frame and borrows loaded image; selected
mappers0/1/2/3/4/7/9 must use Nes<H> initializer/stepping/drop by default.
Extra host mappers retain legacy storage, same shared execution algorithms.
Refactor existing trace formatter for explicit RAM input; preserve trace fields,
input timing, raw captures/error exits and all CLI behavior. No fake core SRAM
pointer and no per-frame context copies. Owned default path must not silently
fall back after unsupported-board/backing/init errors. Known ROM DB override to
extra host mapper may use that mapper's legacy storage. Gate: direct198 output
comparisons, all15 commercial trace/capture sets exact, corrected replay17/17
per profile, vectors/system43/43, focused API tests/mapper feature builds/fmt.
No timing corrections or golden updates authorized by this card.

**S1. Safe instance API.** Tier `strong`. Needs: S1e, P1.
Do: as GB S1. `Nes<H: Host>` owns its host; `Host` provides `prg_read`,
`chr_read`/`chr_write` (CHR-RAM), `prg_ram_read`/`write`, `draw_line`
with exact-size line data preserving palette colors and emphasis,
`audio_sample`. No heap:
replace upstream `nes_malloc` for context, PRG/CHR and mapper state with
fields sized by supported firmware mappers; ROM always through host.
Choose one owner for CHR-RAM and PRG-RAM; do not duplicate inline and cached
RAM. Host mapper-all remains functional with host-only storage if needed.
Record mapper state lifetimes and raw-pointer/alias invariants.
Remove the 245,760-byte ARGB frame from the
core; the reference runner keeps its own ARGB buffer so traces are identical.
Two instances must work (test). A const constructor or in-place init (GB
needed one for `ActiveGame`).
Gate: traces identical to before S1 on every fixture (snapshot as C-cards),
all B gates unchanged, `size_of::<Nes<_>>()` printed and recorded (target
< 30 KB).

**S2a. Battery API.** Tier `strong`. Needs: S1.
Do: expose conventional raw PRG-NVRAM bytes, exact capacity and dirty state;
support sector-sized reads/writes without an 8 KiB staging copy. No private
wrapper or full-machine serialization. Reject mixed volatile/NVRAM layouts
until the core can map both correctly.
Gate: raw round trip, wrong length leaves RAM unchanged, trainer ordering and
dirty/mark-saved lifecycle pass. No B3 dependency.

**S2b. Battery file lifecycle.** Tier `strong`. Needs: E1, E2.
Files: `games/src/nes/battery.rs` (new, including host failure tests),
`games/src/nes/mod.rs`, `games/src/nes/live.rs`, this plan. Paths relative to
`supren/crates/`.
Do: `/NES/<rom>.sav` raw PRG-NVRAM bytes; load before publishing session,
absent file initializes clean RAM, wrong size/I/O failure drops candidate
session safely, and successful durable write alone clears dirty state. Flush
on session exit and at safe save points. Never lose dirty bytes on rejected
write; no second full-RAM staging copy.
Implementation contract: extract current load/save loops into testable helpers
over `Nes<H>` and `RomStore`, retaining one 512-byte sector. Read-only `open`
first distinguishes absent from existing save; reject existing wrong length
before `open_save` can extend it. Create absent files only, then verify length.
Gate: exact file write/reload, truncated/long file rejection, injected read
and write failures, and dirty state remains retryable after failure.
Command: `cargo test -p supren-games nes::battery::tests` must pass every case;
target probe dry-run must compile after integration. Stop if storage contract
cannot distinguish missing from unreadable files or preserve dirty RAM.

**S3a. Compile-time mapper wiring.** Tier `cheap`. Needs: S1a.
Files: `supren-nes/Cargo.toml`, `src/nes_mapper.rs`, `src/nes_cpu.rs`,
`src/nes_ppu.rs`. Do: default `mapper-all`; individual approved firmware mapper
features0/1/2/3/4/7/9. Gate mapper modules, init externs, dispatch arms and
MMC1/MMC3-specific bus helper references. No banking/output changes. Scratch
proof from committed source builds default, approved set, mapper0-only and
mapper9-only; disabled mapper4 ROM returns error under mapper0-only. Apply
production patch after lead checks paths disjoint from S1c; freeze both workers
before final builds. Gate: same four builds and disabled-mapper control,
default host outputs unchanged. S3 overall still needs owned API init errors.

**S3. Mapper feature gates.** Tier `strong`. Needs: S1.
Do: cargo features `mapper-all` (host default) and one per firmware mapper;
`default-features = false, features = ["mapper0", …]` must build. Unknown
mapper → init error, never panic.
Gate: `cargo build -p supren-nes --no-default-features --features mapper0,mapper1,mapper2,mapper3,mapper4,mapper7,mapper9`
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
- **T1**. iNES/NES 2.0 header bounds tests: short file, PRG/CHR size beyond
  file, unknown mapper, supported NES 2.0 headers and unsupported timing/board
  modes. Valid supported NES 2.0 loads; malformed/unsupported inputs return
  explicit errors, never panic or OOB. Include checked length/exponent parsing
  and trainer offsets. Failures become lead diagnosis cards.
- **T2**. Bank-switch tables for mappers 1/2/3/4/7/9: register writes →
  selected PRG/CHR offsets, mirroring, MMC3 IRQ counter on A12 edges, MMC2 CHR fetch latches.

C-cards are a task menu, not mandatory cosmetic work. Execute only changes
needed for ownership, embedded builds, lint/panic policy or measured speed.
Mark unnecessary cards omitted with reason. T1/T2 remain required.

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

**D3a. Place reachable hot core code in SRAM.** Tier `strong` design,
mechanical application. Needs: B5, D2 source frozen. Files: core nes/CPU/PPU/APU,
mapper banking and seven selected mapper files; `nes_default.rs` memory helpers
only, D1 probe accounting, D3 linker/driver. Add target-only per-function unique
`.nes_ramfunc.<module>.<function>` sections. Separate sections allow linker GC
to discard unreachable legacy allocation/deinit and unused expansion functions;
do not KEEP all hot sections. Host code/behavior unchanged. D3 must verify
nes_opcode/nes_apu_frame symbols in SRAM and record actual executed SRAM counts,
not accept a dummy nonempty section. D1 still rejects allocator/std/softfloat.
Gate: target links, startup copies correct LMA→VMA, host/target frame and state
digests match, repeat instruction counts stable, hot-symbol report. No codegen
flag workaround. Sourcebody edits/optimization belong separate D5 cards.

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
- > 2.0M: profile and run evidence-backed D5 cards. Above 3.27M flags
  estimated NTSC real-time deficit, not permission to cut sound or support.
- When remaining improvements need new evidence or show diminishing returns,
  record unresolved performance debt and proceed to E under P1. D4 completion
  means measurement/decision complete; does not imply performance target met.
  Device profiling can reopen D5 later. No arbitrary three-attempt loop stop.

**D5.n. Performance cards.** Tier `strong` to propose, `cheap` to execute.
Needs: D4. The strong model reads `--hot` output and appends cards of the form
"change X in file Y; expected saving Z instructions/frame". Each executes
with: snapshot diff empty, all B gates unchanged, Unicorn count must drop by
≥ 1% or change is rejected (record miss). For cache/pacing work whose purpose
is tail latency, specify a reproducible stall/deadline metric instead of mean
instruction reduction; correctness gates still apply. Candidates from GB, in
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
Do: report `.nes_ramfunc` size from D3 and classify veneers/XIP data reached
from hot code. Gate: initial size ≤ 40,000 bytes (GB `.gb_ramfunc` is 38.5 KiB), no
core hot-code veneer into flash. Synthetic host callbacks may remain in flash
in the D3 harness only if explicitly reported; E5 must repeat the check on
the real firmware host/cache path and close any production XIP dependency.
Rebalance code/cache bytes only from measured counts and miss evidence; keep
P1 RAM limits.

### Phase E — Supren integration, host-tested

Mirror `supren-games/src/gameboy/`. Firmware builds but is not flashed.

**E2a. Shared cartridge directory and autostart.** Tier `cheap`. Needs: P1.
Files: `supren/crates/games/src/gameboy/store.rs`,
`supren/crates/games/src/gameboy/mod.rs`,
`supren/crates/games/src/gameboy/cart.rs`,
`supren/crates/games/src/gameboy/cache.rs`,
`supren/crates/games/src/gameboy/cart_diag_tests.rs`,
`supren/src/tasks/gb_card.rs`, `supren/src/tasks/usb_serial.rs`, this doc.
Do: make one registered `RomStore` select `/GB` or `/NES` for list/open/save;
share extension filtering and one folder-tagged 100-byte autostart request.
Extract GB's sector cache as reusable `SectorCache`, retaining one byte pool,
sector read path, replacement/writeback policy and caller-selected diagnostics.
Keep one SD card lease and existing Game Boy behavior. Gate:
`cargo test -p supren-games` passes; firmware cross-check compiles; touched Rust
files format and diff checks pass. Complete when host route and firmware
service both compile.

**E1. Design note.** Tier `strong`. Needs: D4, D6, S2a, S3, B4, B5, B6, T1, T2.
Files: `docs/emulators/nes-supren-integration.md` (new).
Do: concrete layout using existing display strip buffers and GB session storage.
No additional NES full-frame buffer in firmware. Reuse `STRIP_BUF_A/B` and
existing packed RGB444 strip renderer; budget only bounded working-line scratch,
shared RAM code, sound ring and page-cache pool for PRG + CHR
(CHR-ROM is read ~80× per scanline: page cache last-page path or copying
the active CHR banks into RAM, decided by host `working_set` numbers), PRG-RAM ownership fixed by S1; persistence must not add second copy.
Inspect existing display/SD measurements; model panel transfer/refresh cadence,
SD tail latency and shared-task interference. Device measurements deferred to F2. Budget prefetch/cache and audio buffering for normal-gameplay
deadlines; define trace counters needed for Smooth gameplay acceptance. `ActiveGame` size impact. Firmware RAM
must satisfy P1: NES runtime below measured GBC runtime footprint; combined
firmware RAM reservation does not grow from adding NES. Overlay mutually
exclusive session/code/cache memory with explicit ownership and lifetimes.
Gate: note lists every buffer, baseline and NES peak bytes, linker reservations,
stack margins and overlay layout. If RAM target remains unmet, record debt and
continue independent work; do not silently raise cap or claim acceptance.

**E2. Game module.** Tier `strong`. Needs: E1.
Files: `supren/crates/games/src/nes/**` (new), `games/src/lib.rs`,
`games/src/host.rs` (`define_games!` entry), `session_scratch.rs`,
`gameboy/cart.rs` only to share the page cache (extract, do not fork),
`gameboy/store.rs`, `gameboy/mod.rs` (shared autostart slot), `plugin.rs`,
`supren-games-macros/src/define_games.rs`, `supren-core/src/ui/renderer.rs`,
`supren/src/tasks/display.rs`, `supren/src/tasks/gb_card.rs`, and
`supren/src/tasks/usb_serial.rs` for the optional native interval and ROM path.
Do: `GameId::Nes`, ROM list from `/NES` (`.nes`), iNES parse, `NesLive:
GamePlugin`, runner at region-specific native rate with bounded catch-up rules, input map,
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
Do: reuse GB's one ring and emulator mixer voice with a per-session source
rate/format. NES core already emits 735 NTSC or 882 PAL mono samples per frame;
do not change that core output unless B2 PCM evidence requires it. Convert its
unsigned 0..255 levels (silence 0) without introducing DC, then resample to
44.1 kHz. Backlog recovery may prevent runaway buffering, but any such recovery
during normal play fails smoothness gate. Gate: B2 APU gates unchanged; host
test runs 10 minutes of bench APU with zero ring under/overflows and verifies
silence/DC and level conversion.

**E5. Firmware execution + diagnostics build.** Tier `strong`. Needs: E2, E4.
Files: existing display/task integration; add `supren/src/tasks/nes_emu.rs` only
if measured execution design needs separate task. Reuse `gb_card.rs` card lending
(rename to shared only if needed), `memory.x` (`.nes_code` overlapping
`.nes_session`, as GB), `nes/diag.rs` + `diag_off.rs` behind
`nes-diagnostics`.
Gate: `cargo xtask build-release` passes, RAM report recorded vs GB;
`cargo xtask no-panic` passes; `cargo xtask clippy`; real-firmware veneer/XIP
check from D6 passes.

**E6. Device tooling.** Tier `cheap`. Needs: E5.
Files: `xtask/src/main.rs`, `xtask/src/emulators.rs`.
Do: `cargo xtask nes-upload <files>` (copy of `gb-upload`, folder `/NES`) and
`cargo xtask nes-play-device "<rom>[#profile][#input]" [secs]` (copy of
`gb-play-device`, `nes-play` lines). Gate: both build and `--help` works;
`nes-play-device` dry-run prints the probe build path.

**H1. Host-ready acceptance and hardware handoff.** Tier `strong`.
Needs: B2a, B2b, B4, B5, S1, S2, S3, T1, T2, D4, D6, E3, E5, E6.
Files: this doc, `docs/emulators/nes-supren-integration.md`.
Gate: corrected C check/sanitize and Rust replay pass; 6502 vectors and required
system suites pass in debug/release; probes show no regressions; PAL and library
smoke pass; no_std mapper builds pass. Run `cargo xtask pre-commit` and resolve
introduced failures; identify pre-existing failures with unchanged-baseline
evidence. Preserve unrelated formatting/user edits. Record release/diagnostics
ELFs, UF2, RAM/stack budget, hot-code placement, benchmark headroom and exact
upload/play commands. Clearly label device smoothness unverified, list known
accuracy limitations and remaining Phase F work. H1 completes unattended host
goal only when required non-performance gates pass. Performance target debt
may remain under P1, explicitly reported as unfinished optimization; never
label smoothness achieved. Unmet RAM/correctness gates remain incomplete even
if all independent work is finished. Does not certify device performance.

### Phase F — on hardware

Only now is the radio needed. Each F-card starts with a `user` step: "radio
connected over USB + debug probe, SD card in, ROMs uploaded".

**F1. Upload and first boot.** Tier `user` then `cheap`. Needs: H1.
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
Gate: table written to integration note. Forty seconds is smoke only.
Then run Smooth gameplay acceptance (10 minutes active gameplay per title,
including PAL selections), record frame-time distributions/event timelines,
zero gameplay deadline misses and zero audio under/overflows. Mean FPS alone
cannot pass. Failures become measured D5-style perf/cache/pacing cards.

**F4. Saves and edge cases.** Tier `user` then `strong`. Needs: F3.
Do: battery save in Zelda and Final Fantasy survives power cycle; corrupt
and truncated `.nes` file rejected with a message; leaving and re-entering
restores battery-backed progress; full-machine resume out of scope. User confirms picture, sound and no noticeable gameplay stutter on
at least 3 demanding/representative games. Record selected games and routes.

## Gate table

Filled in by the card that creates each gate. A cheap card compares against
these exact values.

| Gate | Command | Required |
| --- | --- | --- |
| Unpatched C | `cargo xtask emulator-check --console nes` | exit 1, only `nes-cpu-07`; unit 99/95/0/4 |
| Patched C | `cargo xtask emulator-check --console nes --corrected` / `emulator-sanitize ... --corrected` | exit 0: 17/17, unit 99/95/0/4, 3/3 regressions; sanitizer clean |
| Rust replay | (A4a/A4b) `emulator-accept --console nes --corrected` | all 17 match, both profiles |
| 6502 vectors | `python3 tools/emulators/nes6502.py test` | B1 (before B1b): non-probe 1,942,291 pass / 125,118 fail / 442,591 unreachable; B1b: non-probe 2,390,000 run / 2,365,012 pass / 24,988 fail (00/08/40 P bit 4 only) / 0 unreachable. B1c: 0 non-probe fail (live-B rule, proof in nes-6502-vectors.md); probes 28,620/170,000. B1a: non-probe 2,420,000/2,420,000 (93/9B/9F gated); probes 13,323/140,000 (8B, AB, 12 JAM) |
| System suites | `python3 -B tools/emulators/nes-suites.py --candidate <debug> --candidate <release>` | B2: required 36/42, probes 0/39; B2a 40/42; B2b 43/43 with SUROM added, probes 0/39 |
| Battery saves | S2/E3/F4 | exact RAM reload; power-cycle persistence |
| PAL | B5 commands recorded before dispatch | timing/audio/smoke pass |
| Gameplay smoothness | F3/F4 | zero normal-gameplay deadline misses/audio gaps; user observation |
| Host handoff | H1 | full checks; device claims explicitly deferred |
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
| P1 | user | done |
| P2 | user | done (mapper9 approved) |
| A1 (N1) | strong | done |
| A2 (N2) | strong | done |
| A3 | strong | done |
| A4a | strong | done |
| A4b (N3) | cheap | done |
| B1 | strong | done (harness; gate via B1b/B1c/B1a) |
| B1b | strong | done |
| B1c | strong | done |
| B1a | strong | done |
| B2 | strong | done (harness; gate via B2a/B2b) |
| B2a | strong | done |
| B2b | strong | done |
| S1a | cheap | done |
| S1b | cheap | done |
| S1c | mixed | done |
| S1d1 | mixed | done |
| S1d2 | mixed | done |
| S1e | cheap | done |
| S1f | strong | done |
| S1g | mixed | done |
| S1h / D1 | mixed | done |
| B6 | strong | done |
| B7 | strong | omitted (existing fallback correct; audit complete) |
| S1 | strong | done |
| S2 | strong | pending (instance battery API landed; caller filesystem integration and I/O failure gate remain) |
| S2a | strong | done (40 passed debug/release; bounded 512-byte I/O API) |
| S2b | strong | pending (depends on E1/E2) |
| S3a | cheap | done |
| S3 | strong | done |
| B3 | — | omitted (battery saves only, P1) |
| B4 | strong | done |
| B5 | strong | done |
| B5a | strong | done |
| D1 | cheap | done (S1h) |
| D2 | strong | done |
| D3 | strong | done |
| D4 | strong | done; performance debt measured |
| D5.1 | cheap | done (all workloads improve ≥1%; section remains under 40,000 bytes) |
| D6 | cheap | done (39,814 bytes; synthetic BenchHost flash callback reported; E5 production check required) |
| C1–C9 | mixed | conditional cleanup; pending audit |
| T1 | mixed | done |
| T2 | mixed | done |
| E2a | cheap | done (shared store/autostart and extracted SectorCache; 1781 package tests and firmware cross-check pass) |
| E1 | strong | pending (S2a complete; final target RAM/cache layout and stack accounting remain) |
| E2 | strong | in progress (runtime and strip adapter registered; bench digest gate pending) |
| E3 | cheap | done (15 approved ROMs, 3,600 frames each; cached/direct output, audio and RAM equality) |
| E4 | strong | done (native NTSC/PAL ten-minute APU-to-ring tests pass; device underruns remain performance debt) |
| E5 | strong | pending (initial release build passed; final rebuild, RAM, XIP and no-panic gates remain) |
| E6 | cheap | in progress (tooling helper scope expanded after GB APIs proved folder-specific) |
| H1 | strong | pending |
| F1–F4 | user/mixed | pending |

`pending` means dependencies unfinished; derive readiness from Needs every
iteration. `blocked` means real external blocker with reason. `needs-user`
blocks only dependent work. D5.n, cleanup slices and diagnosis cards appended
as created. Historical done cards retain recorded evidence; rerun relevant
gates before new edits. Lead expands grouped rows into individual cards before
dispatch. Starting priority: B2a → B2b; B4 may proceed independently.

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

## Active run record (2026-10-25)

- Goal attachment read; scope through E6/H1, no flashing. P1 answers remain
  authoritative over older goal boilerplate: battery only, RAM below GBC,
  preserve sound/support and defer unresolved performance while finishing rest.
- Starting worktree diff/status preserved under `target/emulators/nes-run/`.
  Existing modified GB/docs/tooling and untracked B2 suite files are user work.
- B2a baseline: corrected C independent ROMs 17/17. System suites reproduced
  36/42 required, 0/39 probes on C/debug/release; exact six mapper failures.
- B2a lead contract: allowed production files `supren-nes/src/nes_ppu.rs`,
  `supren-nes/src/nes_mapper/nes_mapper4.rs`, `supren-nes/src/nes.rs`;
  pinned correction patch/ledger,
  their entries in `sources.sha256.json`, new reduced regression and correction
  harness registration, plus NES evidence docs. No vendor edits. Preserve
  mapper struct ABI unless exact generated users are enumerated first.
- B2a gates: corrected check/sanitize and accept 17/17, vectors unchanged;
  system required 40/42 after MMC3 fixes (remaining two MMC1 failures only),
  probes no regression; reduced case fails frozen C and passes corrected C.
  Any improved probe status needs documented independent evidence.
- Current action: Luna read-only hook audit complete; scratch C experiment
  under `target/emulators/nes-b2a-experiment/` tests IRQ clock and PPU hooks
  before any pinned correction changes. Lead reviews semantics/results.

- B2a scratch evidence: required MMC3 ROMs 1/2/3/5 now pass; pre-render
  clock omission explained 2-details remaining failure (241 vs 240). Reduced
  regression 11/11 passes corrected scratch, frozen fails 6 checks. Holy M4
  screen unchanged. Timing probe 4 improves from no IRQ (#14) to timing #2;
  exact scanline IRQ timing remains probe. MMC3A probe unchanged #2.
  Lead authorized exact Rust port and pinned correction for these four C files;
  physical manual edges ungated by rendering masks. Low filter remains whole-
  instruction approximation; no dot-accurate claim.

- S1 preflight audit: [nes-instance-design.md](nes-instance-design.md) records
  203 duplicated context declarations, allocation/pointer/callback hazards and
  staged migration constraints. Consolidate/update layouts before shrink; no
  separate host compatibility core. Audit is design input, not completed S1.
- Source audit follow-up for S1: current `nes_palette_generate` maps static
  RGB colors from palette indices; explicitly test grayscale/emphasis handling
  and NTSC/PAL differences before promising preserved emphasis. If missing,
  add named correctness card with primary evidence and corrected-reference
  gates; do not silently discard bits in one-byte output encoding.

### B2a accepted (2026-10-25)

- Luna implemented approved scratch experiment and exact three-file Rust port;
  lead reviewed source, reduced regression, independent screens and gates.
- Corrected check and sanitizer: 17/17; upstream 99 run, 95 pass, 4 skip;
  all four reduced regressions reject frozen core and pass corrected core.
- Rust replay: 17/17 per debug/release profile; 2,420,000 required CPU vectors
  pass per profile, probe counts unchanged.
- System suite: 40/42 required, 0/39 probes on corrected C/debug/release; only
  MMC1 SKROM/SNROM remain red. Probe 4 expected failure changed from missing IRQ
  to documented timing failure with independent ROM evidence.
- Evidence: `target/emulators/nes-run/b2a-{check,sanitize,accept,vectors,suites}.log`;
  suite and corrected-reference JSON reports alongside normal tool outputs.
- Initial check run collided with sanitizer over shared scratch tree; discarded
  that run and reran sequentially. Final check/sanitize both pass.
- Next: B2b scratch C screens verified 0000 on SKROM/SNROM/SUROM; finish
  power-on/bank semantics review, reduced regressions, exact Rust port and gates.

### B4 executable contract (2026-10-25)

- Parallel with B2b only because runner/script paths are disjoint from CPU/mapper
  edits. Luna worker owns `src/bin/nes_reference.rs` and new
  `tools/emulators/nes-smoke.py`; no other edits.
- Runner `--raw <dir> --at 300,1200,3600` writes raw little-endian ARGB frame
  dumps; script writes 240x224 crop PNGs with stdlib zlib, avoiding new Rust
  dependencies. `--input script`: Start pulse at120, A every120 frames, Right
  alternating600-frame blocks. Exact implementation intervals recorded in report.
- No-option fixture traces unchanged. Script validates exact library selection,
  hashes/extracts under target, enforces180-second ROM timeout, nonblank frame
  by1200, records image/frame evidence and results in target JSON. Lead reviews
  images before accepting B4; targeted SMB1 run is tooling proof only.

### Header/region evidence (2026-10-25)

Direct inspection of selected Europe archives: SMB1, SMB3 and Mega Man 2 all
have NES 2.0 identifiers (`flags7 & 0x0C == 0x08`), byte9=0 and byte12=1
(PAL). Treating byte9 as iNES timing or rejecting all NES 2.0 would violate
approved library/region scope. T1 now requires valid supported NES 2.0; B5
must prove byte12 region selection. Unsupported submappers, timing modes or
size encodings need explicit errors, not misclassification as NTSC/iNES.

### P2: Punch-Out!! mapper conflict (question pending)

Local header audit of all15 selected titles found Punch-Out!! uses mapper9
(MMC2), outside recorded firmware0/1/2/3/4/7 set. User asked to preserve game
support. Asked whether to add mapper9 to firmware so named title remains
playable; do not silently drop title or widen scope without answer. Host
mapper-all smoke includes it meanwhile. P2 blocks final mapper feature scope
acceptance only, not mapper fixes, smoke or layout consolidation.

Other header evidence: selected NES2 Castlevania/DuckTales/Contra use mapper2
submapper2; Tetris/Dr.Mario use mapper1 submapper5. SMB1 timing byte12=2
(multi-region). Header parser must preserve selected library support: validate
these board modes and choose documented NTSC default for multi-region, rather
than blanket rejection of nonzero submapper or dual-region metadata.

### B2b accepted (2026-10-25)

- Lead inspected SKROM/SNROM/SUROM frames: board sizes and memory OK, detailed
  result0000. Verified raw-frame FNV equals recorded trace screen hashes:
  `6c75b3a1356a5e7b`, `338229a14f8ef1f3`, `4778f7e4a52e2813`.
- Added pinned SUROM ROM from same Holy Mapperel release archive; suite now
 82 ROMs,43 required,39 probes. Corrected C/debug/release43/43 required,
 probes0/39 unchanged. No mandatory board demoted.
- Reduced regression45 checks: frozen15 pass/30 fail; corrected45/45.
- Corrected check/sanitize17/17; upstream99/95/0/4; five reduced regressions
  reject frozen and pass corrected. Rust replay17/17 per profile; required
  CPU vectors2,420,000/2,420,000 unchanged.
- Deterministic SUROM startup selects upper256KB half to retain existing
  global-last-bank reset/vector policy, with stored CHR0 and mappings coherent.
  This is reset policy, not assertion of universal hardware power-on state.
- Evidence: `target/emulators/nes-run/b2b-{check,sanitize,accept,vectors,suites}.log`.
  Interrupted accept run discarded; standalone replay using built candidates
  completed. Host release builds require `CARGO_PROFILE_RELEASE_PANIC=abort`.
- Next: S1a canonical type consolidation; scratch aliases compile and match
  198/198 outputs across17 fixtures+82 suites in both profiles. B4 harness
  full-library runs15/15 per profile, image review/follow-up pending.

### P2 answered (2026-10-25)

User: "Include mapper9; preserve Punch-Out!! support." Firmware set now
0/1/2/3/4/7/9. S1 state/host bus migration, S3 features, T2 banking/latch tests,
D1 target build and E1 memory accounting include MMC2. Host mapper9 already
passes commercial smoke; firmware implementation must keep same behavior.
Previous P2 pending paragraph is historical; no scope question remains.

### B4 accepted (2026-10-25)

Committed90090db. Both profiles15/15 library smoke at3,600 frames; exact traces
and capture hashes identical. Lead reviewed all45 screenshots plus Metroid
follow-up. No obvious corruption; several routes are menus/attract scenes,
not active-gameplay or device smoothness proof. See [visual review](nes-visual-review.md).

### S1a accepted (2026-10-25)

- Luna replaced202 duplicated context type closures with14,342 aliases to
  canonical `src/nes.rs`;195 mapper modules plus library modules and runner.
  Exactly one actual `pub struct nes` remains.198 newly unused imports removed.
- Structural audit found71 reachable types identical in fields/order, types,
  repr and bitfield attributes across203 original contexts. Local header/mapper
  records outside closure retained; no function behavior/layout changes.
- Debug/release build and crate fmt check pass. Corrected replay17/17 per
  profile; suite43/43 required, probes unchanged; CPU vectors unchanged.
- Direct before/after17 fixtures+82 suites across both profiles:198/198 exact
  stdout/stderr and frame counts. Full15-title scripted library traces and
  capture hashes unchanged at3,600 frames.
- Context remains254,952 bytes, including245,760-byte frame; this card only
  consolidates declarations so later shrink changes one authoritative layout.
- Evidence: `target/nes-type-probe/s1a-{applied-report,output-comparison}.json`,
  `target/emulators/nes-run/s1a-{vectors,accept,suites,smoke,fmt}.log`.
- Next: extract one-frame stepping without reset-on-every-frame, then implement
  pinned owned instance/host callbacks and remove allocation/full framebuffer.

### S1b accepted (2026-10-25)

- One-frame primitive extracted; CPU reset and fractional remainder initialization
  remain once in `nes_run`, which loops primitive until quit.
- Lead independently compared normalized old loop body with extracted body: exact.
- Both builds pass;198/198 before/after fixture/suite outputs and frame counts
  match. All15 commercial release traces/capture hashes unchanged.
- Evidence: `target/nes-type-probe/s1b-output-comparison.json`,
  `target/nes-type-probe/s1b-smoke-comparison.json`.
- T1 metadata parser is separate work in progress; final API must still reject
  disabled/unsupported mappers and board capacities before initialization.

### T1 parser prerequisite accepted (2026-10-25)

New `cartridge.rs` parses exact16-byte headers against total image length, with
checked ROM/trainer offsets and RAM/NVRAM lengths. Seven focused tests pass
debug/release, including actual selected PAL headers. General metadata parser
preserves mapper/submapper IDs; owned API must still reject disabled/unsupported
boards and capacities. T1 stays pending until that initialization path is wired
and tested. No heap/dependencies/unsafe added to parser. Evidence in
`target/emulators/nes-run/t1-parser-{debug,release}.log`.

### S1c accepted (2026-10-25)

- Core context: 254,952 → 10,248 bytes (244,704 bytes removed). Working
  scanline: 1,024 bytes; host runner owns full 245,760-byte ARGB frame.
- Per-context callbacks route native six-bit indices plus PPUMASK, audio blocks
  and frame completion. No mutable global emulation output state remains in
  runner; immutable CLI config stays shared. Baseline RGB conversion intentionally
  preserves old C colors; B6 still must implement grayscale/emphasis conversion.
- Two-context integration test alternates three frames each, verifies 240 ordered
  lines/frame, independent palette indices/masks, frame counts and 2,205 audio
  samples per context. Debug/release targeted tests pass.
- Direct 198 fixture/suite outputs match before/after. Corrected replay 17/17
  per profile; required CPU vectors unchanged; system suite 43/43, probes
  unchanged. All 15 commercial traces/capture hashes unchanged; crate fmt passes.
- Evidence: `target/nes-type-probe/s1c-*`,
  `target/emulators/nes-run/s1c-{output-debug,output-release,vectors,accept,suites,fmt}.log`,
  `target/emulators/nes-smoke/s1c-release.json`.
- Remaining S1: host-backed CPU/PPU memory, allocation-free mapper/RAM ownership,
  pinned safe lifecycle/in-place initialization, and runner using final owned API.
  Output work alone is not allocation-free/no_std proof.

### S3a accepted (2026-10-25)

- Default `mapper-all` retains 195 modules and 194 registered mapper IDs
  (mapper81 module was already unregistered before this change). Approved
  individual features: mapper0/1/2/3/4/7/9. Init declarations, dispatch arms,
  modules and MMC1/MMC3-specific bus references follow feature gates.
- Production builds pass: default, approved set, mapper0-only, mapper9-only,
  using isolated `target/emulators/nes-feature-builds`. Disabled mapper4 ROM
  exits 2 without panic under mapper0-only. Default MMC3 output unchanged.
- S1c full default gates remain green with feature wiring. No banking/output
  algorithm or dependencies changed. S3 overall still needs owned API init
  rejection tests and final no_std target link proof.

### Framebuffer clarification (user, 2026-10-25)

User requires existing framebuffers to be reused. Current display source has
no full-screen framebuffers: `supren/src/tasks/display.rs` owns `STRIP_BUF_A/B`
and ping-pongs packed RGB444 strips through `renderer.render_strip_window`.
GB additionally keeps its packed native frame inside shared `session_scratch`.

NES firmware must use current display strip buffers/pipeline and shared GB/GBC
session memory, without another full NES frame reservation. PC reference
runner's full frame exists only for tests/screenshots and is not firmware RAM.
Core working scanline is bounded scratch, not another full frame.

E1 must design scanline/strip-paced stepping or equivalent bounded handoff so
existing strips receive NES output without requiring a full-frame cache. Add
resumable scanline execution only because this current buffer-reuse requirement
needs it; prove frame-level traces unchanged. Do not force a new emulator task
when existing render execution can meet measured budgets. DMA buffer ownership
and audio pacing must remain explicit and safe. P1 RAM/stack gates unchanged.

### S1d1 accepted (2026-10-25)

- Approved mapper runner paths now fetch CPU PRG/RAM through per-context host
  callbacks with normalized PRG bank offsets. Banking avoids constructing ROM
  pointers in callback mode. Mapper overrides and MMC1 protection keep priority.
- DMC and OAM DMA use mapped host reads, including SRAM DMA; focused tests
  verify offsets, bank switches, protection, bytes and unchanged cycle charges.
  Other host mapper pointer exceptions remain in existing contiguous storage.
- Builds, two focused tests per profile, required vectors and corrected replay
  pass; system43/43/probes unchanged. Direct198 outputs and15 commercial
  trace/capture hashes unchanged. Crate fmt passes.
- Evidence: `target/nes-type-probe/s1d1-*` and
  `target/emulators/nes-run/s1d1-{build-debug,build-release,bus-debug,bus-release,vectors,accept,suites,fmt}.log`.
- Existing host allocations still back callbacks during migration; this does
  not prove allocation-free owned constructor. Next: CHR/PPU host bus with
  MMC2 latch-order preservation, then pinned ownership/in-place initialization.

### S1d2 accepted (2026-10-25)

- Host callbacks now cover CHR/PPU pattern reads and CHR-RAM writes. Eight
  normalized offsets replace direct pattern pointers in host mode; internal
  nametables and MMC3 protection RAM keep direct storage.
- MMC2 tile row captures precede latch changes, preserving current tile bytes
  while next tile observes new bank. Focused tests cover this ordering,
  PPUDATA buffering, ROM write protection and MMC1 CHR-RAM windows.
- Direct 198 outputs and 15 commercial trace/capture sets unchanged. Required
  vectors, corrected replay 17/17 per profile and system 43/43 pass; probes
  unchanged. Debug/release unit tests and crate formatting pass.
- Evidence: `target/nes-type-probe/s1d2-*`,
  `target/emulators/nes-smoke/s1d2-release.json`,
  `target/emulators/nes-run/s1d2-{unit-debug,unit-release,vectors,accept,suites,fmt}.log`.
- Allocation-free ownership and safe pinned lifecycle remain pending.

### B6 accepted (2026-10-25)

- Output conversion implements grayscale and all NTSC/PAL emphasis combinations
  with documented integer RGB approximation; region comes from loaded VM timing.
  Palette choice remains frozen. See `nes-colors.md` for semantics and limits.
- Independent reduced C regression: 82 assertions, frozen 75 failures, corrected
  zero. Corrected normal/sanitized C gates pass all six regressions and 17 fixtures.
- Rust debug/release tests, required vectors, corrected replay 17/17 each and
  system 43/43 pass. Commercial smoke 15/15, all45 captured hashes unchanged.
  Ninja Gaiden changes62 RGB-only trace lines; corrected C using identical
  scripted input matches new Rust all3,600 lines. CPU/RAM/audio unchanged.
- Crate formatting and repository license check pass. Original vendor/goldens
  unchanged; original17 fixture trace-change ledger remains only nes-cpu-07.
- Next: S1e resumable scanlines, then allocation-free owned instance lifecycle.

### Execution handoff: Luna quota (2026-10-25)

Luna usage limit interrupted S1e worker after patch, focused tests and runner
builds. Lead takes over review/full gates; no scope or acceptance changes. PAL
input audit worker also stopped before writing files. Lead recorded exact three
Europe archive/member/ROM hashes and NES2 timing byte1 in
`target/emulators/nes-pal-audit/library.json`. This is input evidence only, not
PAL execution acceptance. Continue owned storage/API work after S1e gates.

### S1e accepted (2026-10-25)

- Frame begin, one visible-line step and frame finish extracted with exact old
  operation bodies/order (lead whitespace-normalized comparison). FrameStepper
  holds only remainder and in-frame flag; context scanline tracks progress.
  No new frame cache, allocation, task or timing algorithm.
- Final visible step performs existing blanking/prerender and frame callback.
  Firmware can pause between visible lines to fill existing display strips.
- NTSC/PAL focused test verifies 240 ordered lines, one completion, CPU/RAM/audio
  equivalence and independent three-frame remainder sequences [2,1,0]/[8,0,8].
  This tests existing timing preservation, not full PAL correctness.
- Debug/release unit tests18 pass, one external-vector test normally ignored;
  explicit required CPU vector gate passes. Corrected replay17/17 per profile,
  system43/43/probes unchanged. Direct198 outputs exact; all15 commercial
  traces/capture sets unchanged. Crate formatting passes.
- Evidence: `target/nes-type-probe/s1e-{output,smoke}-comparison.json`,
  `target/emulators/nes-smoke/s1e-release.json`,
  `target/emulators/nes-run/s1e-{unit-debug,unit-release,vectors,accept,suites}.log`.
- Next requirement: pinned allocation-free Nes<H>, inline selected mapper state,
  Host ROM/RAM ownership and runner migration; framebuffer constraint stays fixed.

### Hardware availability (user, 2026-10-25)

No hardware connection available this pass. Continue all host validation,
embedded measurement/estimates, integration, release/check builds and reports
through hardware-ready endpoint. Do not wait for device or claim measured
on-device smoothness. Stop only when remaining required work needs hardware.

### S1f accepted (2026-10-25)

Pinned owned lifecycle implemented without ROM copies or legacy heap calls.
Host owns writable cartridge RAM; inline selected mapper union/protection RAM
reuses original mapper algorithms. Streamed CRC preserves database overrides.
Five focused tests pass debug/release and mapper0-only build; details/invariants
in `nes-instance-design.md`. Wrapper with16KiB inline test Host RAM measures
28,936 host bytes; actual firmware Host will borrow shared storage.

Default debug/release tests, vectors, corrected replay17/17 each, system43/43
and commercial15/15 pass; all commercial traces/captures unchanged. Evidence:
`target/emulators/nes-run/s1f-*.log`,
`target/nes-type-probe/s1f-smoke-comparison.json`. These corpus gates still use
legacy runner lifecycle; S1g must migrate selected mapper runner to owned API
and rerun full corpus before S1 acceptance. no_std/target-size proof remains.

### S1g accepted (2026-10-25)

Approved-mapper runner now constructs pinned Nes<H>, executes owned lifecycle
and drops Host normally. PC Host owns RAM/output frame and borrows ROM image.
Trace formatter takes explicit SRAM backing, avoiding fake core pointers and
per-frame context copies. Extra host mappers keep existing storage and common
execution algorithms. Unsupported owned board/init errors exit2 without fallback.

Direct198 comparisons against saved pre-owned baseline exact. Corrected replay
17/17 per profile, required vectors and system43/43/probes unchanged. All15
commercial traces/capture sets exact. Evidence: `target/nes-type-probe/s1g-*`,
`target/emulators/nes-run/s1g-*.log`,
`target/emulators/nes-smoke/s1g-release.json`. No golden changes.

Next no_std probe failed at dependency c2rust-bitfields: existing no_std feature
not enabled. Inspect/fix actual target build and link next; this is not hardware
blocker and S1 remains incomplete.

### S1h / D1 accepted; S1/S3/T1 complete (2026-10-25)

Library is no_std outside unit tests; existing bitfield dependency now enables
its no_std feature. Bare-metal mapper init excludes legacy heap allocation and
deinit callback registration, retaining same emulation algorithm. Missing
register backing returns before use; owned constructor supplies backing before
init. MMC3 protection storage is inline. Host legacy storage remains unchanged.

`python3 -B tools/emulators/nes-no-std-link.py` builds actual debug/release
Cortex-M33 ELFs with computed non-slice ROM and all seven selected features.
Symbol gate rejects std/alloc/legacy allocator/soft-float routines. Exact VM
symbol is12,216 bytes; two8KiB cartridge RAM arrays make BSS28,600 bytes.
Release text49,670 and rodata3,078 bytes. This standalone linker probe proves
dependency readiness, not firmware RAM reservations, hot-code cost or speed.
Report: `target/emulators/nes-no-std-link/report.json`; symbol lists beside it.

Debug/release23 unit tests pass (external vector test normally ignored); explicit
vectors, corrected replay17/17 each, system43/43 and commercial15/15 pass.
All15 commercial trace/capture sets unchanged. Evidence: nes-run/s1h logs and
`target/nes-type-probe/s1h-smoke-comparison.json`. Header parser plus owned
constructor/feature-error tests and supported NES2 commercial corpus complete
T1; S1 target size, pinned ownership, two-instance, no-heap and runner gates
now proven. S3 target selected-feature link and disabled-mapper tests proven.
Next: explicit T2 bank tables, battery persistence, PAL corrections and benches.

### S2a instance battery API (2026-10-25)

`Nes` now exposes declared PRG NVRAM length, raw exact-length load/save,
callback-driven dirty state, and explicit mark-saved. Battery load applies raw
bytes before trainer data, matching cartridge initialization order. No storage
I/O or firmware caller integration is part of this change. Firmware path uses
bounded range methods with buffers capped at 512 bytes; caller validates file
size, keeps instance unpublished until all chunks load, and drops instance on
read failure. Full-slice helpers remain host conveniences. S2b remains pending
until caller durability and I/O failure handling pass.

Focused gate: `cargo test -p supren-nes --lib` and
`CARGO_PROFILE_RELEASE_PANIC=abort cargo test --release -p supren-nes --lib`
and `cargo test -p supren-nes --lib` each report 40 passed, 0 failed, 1
ignored. Tests cover raw and bounded-chunk round trips, oversized/out-of-range
chunk rejection, short/long rejection without RAM or dirty-state mutation,
dirty/mark-saved lifecycle, trainer ordering, and mixed volatile/NVRAM
rejection. NES 2.0 parser test confirms both mixed sizes remain visible before
instance init rejects unsupported flat-window mapping.

### T2 accepted (2026-10-25)

Six independent literal bank/register tests cover MMC1 serial modes/CHR/reset/
mirroring, UxROM fixed-last, CNROM CHR, MMC3 mode inversions/mirroring/A12 IRQ,
AxROM32KiB/one-screen and MMC2 PRG/CHR latch/mirroring tables. MMC2 low exact
triggers and high endpoint/outside cases included. No production mapper edits.
Existing SUROM/WRAM/CHR-RAM and current-tile-before-latch tests remain required.
Focused debug/release6/6; default29 pass/1 ignored; mapper0-only20 pass/1 ignored.
Evidence: `target/nes-type-probe/t2-test-*` and `t2-review-*`.

Primary-source ambiguity retained for hardware accuracy notes:2014 NESdev
hardware discussion describes cross-table MMC2 address aliases, while current
Mesen2 and frozen source use separate low exact/high range triggers. Tests
assert standard mapping and low-bank retention only; they do not establish
unmodeled high-bank alias behavior. Sources:
https://forums.nesdev.org/viewtopic.php?t=11370 and
https://raw.githubusercontent.com/SourMesen/Mesen2/master/Core/NES/Mappers/Nintendo/MMC2.h.
No speculative source change made from conflicting evidence.

### B5 / B5a accepted (2026-10-25)

PAL header selection/reset and noise/DMC tables corrected in C/Rust, database
region overrides now precede APU defaults. Reduced MPL regression has56 frozen
failures and143 corrected passing assertions. Full normal/ASan/UBSan C gates
pass17 fixtures,99 upstream tests(4 skips) and7 correction regressions. Existing
LSan ptrace limitation recorded with original diagnostic, not hidden.

PAL units prove rate tables, noise rendered states, header reuse/rejection and
actual ten-frame CPU budget332,475 with8,820 samples/2,400 visible lines. Three
pinned Europe ROMs each run3,600 frames twice in debug/release; all repeatable
and profile-equal. Separate stats run hasidenticaltrace and exactly864,000 lines/
3,175,200 samples. Scripted C matches all3,600 rows for allthree titles. Lead
reviewed9 captures; explicit title/demo/intro limits in `nes-pal.md`.

NTSC replay17/17 perprofile, required vectors, system43/43/probes unchanged,
and commercial15/15 pass; all15 traces/captures unchanged. no_std target link
still passes allocator/soft-float symbol gate. Evidence: nes-run/b5a logs,
`target/emulators/nes-pal/results.json`,
`target/emulators/nes-pal-probe/scripted/report.json`,
`target/nes-type-probe/b5a-smoke-comparison.json`. Core timing remains coarse
scanline/quarter-frame model; hardware audio/pacing still needs device tests.

D2 source review found sprite main dispatch shadowed by BG range; lead fixed
and added actual ROM-byte dispatch checks. State digest now supplements shared
frame image with audio/CPU state, strengthening D3 work identity. D3 preflight
uses pinned Unicorn2.1.2/Capstone5.0.3 and matches host, but RAM section still
empty; preflight20.842ms estimate is not final performance acceptance.

### D2 accepted (2026-10-25)

Computed three-case NROM workload and host bench implemented. Lead fixed
sprite dispatch, strengthened opcode/render/phase checks and added state digest
for work identity when pixels match. Four focused tests pass debug/release;
both runners build. Best3x6,000 frames match digests across profiles/runs.
Release195/207/199us per frame for BG/SPR/APU; host numbers only.
`nes-benchmarks.md` records exact results, commands and hardware-ROM exports.
Allthree exported40,976-byte images match corrected C ten-frame traces;
artifact hashes/report saved in target/emulators/nes-bench-roms.
No emulator algorithm changes. D3 preparation and target-only RAM annotations
remain separate uncommitted work.

### D3/D3a baseline and D4 decision (2026-10-25)

Pinned Unicorn/Capstone M33 runner links at real memory addresses, copies39,418
bytes hot code into SRAM and verifies CPU/APU symbol placement. Actual SRAM
instruction count recorded. Host frame+state digests match warm/full runs for
allthree cases; repeated instruction counts/results identical. Six measured
frames afterthree warmup span complete NTSC remainder periods.

Baseline BG4.200M / SPR4.473M / APU4.251M instructions/frame estimates
21.383 /22.770 /21.644ms at1.4CPI/275MHz. Gap is unresolved; no sound/support
cuts or skip workaround authorized. D4 measurement/decision complete, target
performance not complete. `nes-m33-benchmarks.md` records sources, commands,
ELF identity and limitations; target JSON contains raw repeats and hot blocks.
262 attributes across14 files change placement only; source-body identity
verified. no_std allocator/softfloat symbol gate still passes.
First measured D5 experiment accepted: inline existing background tile
expansion. It reduces all three M33 workloads by1.15–1.24%, preserves host/M33
digests and smoke, and grows `.nes_ramfunc` to39,814 bytes, 186 bytes below the
40,000-byte cap. Full results and ELF hash are in `nes-m33-benchmarks.md`.
Further hot-code growth now needs an equally sized reduction or evidence-backed
budget revision. Battery API and firmware integration continue.

### Integration and D6 audit (2026-10-25)

Created `nes-supren-integration.md` from current source contracts: pinned VM
lease, unchanged session reservation, strip-buffer output, ROM/save ownership,
frame cadence and audio path. E1 remains pending until S2a evidence and exact
target RAM/cache accounting close. New optional `--stats` profile ran15
commercial ROMs for3,600 frames each, with default/stat trace equality.
Distinct ROM pages peaked at85 per frame and135 over a rolling60-frame window;
the64KiB candidate pool leaves124 data slots after the largest ROM/PRG-RAM map.
E3 still must run the real replacement policy for all library ROMs. Optimized
D3 ELF has39,814 bytes (within
40,000); no core hot-code veneer into flash. One SRAM veneer reaches synthetic
`BenchHost::rom_read` and its flash switch table. E5 must inspect actual
firmware host/cache callbacks and data; benchmark-host placement is not accepted
as firmware cache evidence.

### NES runtime integration in progress (2026-10-26)

`RomStore` now takes `RomFolder` for list/open/save. The firmware keeps one
card lease and one store registration while selecting `/GB` or `/NES`; file
filtering is shared and case-insensitive. Game Boy passes `GameBoy`; tests
cover folder names and extension selection. Game Boy's replacement and
writeback path now lives in reusable `gameboy::cart::cache::SectorCache`; its
per-miss diagnostics callback is selected by the caller. `NesLive` is now
registered as `GameId::NES`; it acquires shared session scratch, opens `/NES`,
uses `SectorCache`, restores/saves PRG-NVRAM, renders 240x224 through existing
display strips, and advances at NTSC/PAL cadence. NES mono samples now enter
the shared audio ring using 44.1 kHz playback and tested DC rejection. Target
firmware check and final release UF2 build pass. E3's 15-game, 3,600-frame
cached/direct comparisons pass exact output, audio, RAM, CHR and battery
equality. Gameplay cache profile peaks at 85 unique pages per frame and 135 over
60 frames. Final `.nes_code` is 39,824 bytes; shared `.gb_session` reservation
remains 171,112 bytes; firmware RAM use is 439.34 KiB. The no-panic run reports
no NES path failures, but still fails on 12 existing GBC/display paths. E1 exact
active-session and stack accounting remain open; release stack scan reports
8,448-byte maximum explicit frame, with two frames above the 8,192-byte progress
goal. `cargo xtask test` and
`cargo xtask unused-deps` pass. Clippy passes embedded firmware and build
tooling, then fails on 109 legacy game-crate lints; no NES source appears in
remaining errors. Final release UF2 rebuilt after the source fixes.

Hardware attempt: uploaded all 15 approved ROMs to `/NES`; flashed diagnostics
UF2 and device reported 15 listed files. First play request incorrectly included
the host-only `#profile` suffix, so device rejected that filename. Fixed the
tool to strip host options before sending ROM name. Retry could not see USB
bootloader after its 1200-baud trigger; no NES gameplay or performance result is
confirmed from that attempt. User subsequently authorized elevated SWD runs.
SMB opened and emitted its start marker, but produced no periodic health lines.
Punch-Out opened successfully, then hardfaulted during core initialization
(PC `0x200288fa`, BFAR `0x25744a00`). Matching ELF inspection found `.gb_code`
and `.nes_code` shared both VMA **and LMA** (`0x105f3428`), so NES loaded GB
instructions. Overlapping address disassembly initially misattributed the
return address to mapper 1; that attribution is invalid.

Linker fix assigns NES an explicit flash load address after the GB image and
asserts image separation and flash capacity. Rebuilt probe ELF now has separate
file offsets and LOAD segments: GB LMA `0x105f3428`, size `0x9b40`; NES LMA
`0x105fcf68`, size `0x9ba0`. Both retain VMA `0x200246b8`; shared reservation
is unchanged. Corrected-image Punch-Out run exposed a second overlay issue:
NES `prg_read` branches to a shared `SectorCache::fill` veneer at `0x2002e1a2`
inside `.gb_code`, which NES instructions overwrite. Debugger frame shows
INVSTATE, PC `0x20030d14`, LR `0x20024a17`. RAM readback confirms NES image
is now copied correctly. NES also reuses GB's `__aeabi_memcpy` veneer.
Broad `+long-calls` experiment booted Punch-Out, but ran about 30 FPS with
audio underruns. A separate LLVM 23 explicit-overlay experiment booted Mario
at about 33 FPS. User rejected requiring a newer external linker; that
requirement and global call-generation change are removed.

Source fix keeps bundled linker and normal direct core calls. Shared
`SectorCache::fill` and NES libc copy boundary use opaque function pointers,
preventing calls through veneers belonging to the other image. NES audio
staging uses that same copy boundary. Code-copy lengths now use `SIZEOF`,
including linker-added veneers. Probe ELF audit finds zero direct calls to
foreign-image veneers in either emulator. Latest probe sizes: GB 40,240 bytes;
NES 39,926 bytes. Both fit existing shared storage; source-fix Punch-Out boots
as mapper 9 and runs for 30 seconds without a crash. Steady title-screen
cadence is about 30 FPS, frame-span average about 31 ms, with audio underruns,
zero SD errors and no audio overflow. Boot-config readback confirms 275 MHz.
Memory report now counts RAM code/data's FLASH load images rather
than omitting them.

Post-fix 15-ROM cached/direct gate rerun passes 54,000 frames (24.45 seconds
host runtime). Targeted NES host tests pass 9 tests. Updated no-panic run fails
16 functions, including impossible NES-to-GB call reports: prover keys sites
and DWARF ranges by raw RAM address and conflates overlaid images. Fixing
section identity in the prover is required before accepting that gate; do not
remove annotations or call these new reports proven source bugs.

E4: generated tone ROM through real APU, producer and DAC mixer passes at
least ten simulated minutes each at native 60,099/50,007 mHz. Rational DAC
consumption exposes source-rate drift; no producer samples drop, ring stays
bounded, and voice never refills after prebuffer. This host gate does not
certify the slower device frame cadence. Do not claim no-stutter until device
timing, audio and display measurements pass.
