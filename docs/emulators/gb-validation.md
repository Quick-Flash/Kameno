<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GB validation

## GB hardware-backed validation, 2026-10-22

Public feature coverage for Mario/Pokémon/Zelda targets now has a repeatable
[123-case workflow](gb-public-testing.md): 88 pass in both profiles. This adds
broader mapper/PPU/CPU timing evidence; it does not certify commercial games.

### Current regular MBC1 result: 12/13

Regular MBC1 mode 1 now maps both ROM windows correctly. Byte, word and DMA
reads share bank translation, and wide reads resolve each side of a window
boundary. Public feature coverage rises 86/123 → 88/123 in debug/release,
with zero pass regressions. Six new mapped-bus tests bring units to 68 passed
(2 existing external-vector tests ignored). Save formats remain unchanged.

Hardware-derived bank expectations come from Mooneye's
[rom_8Mb](https://github.com/Gekkio/mooneye-test-suite/blob/main/emulator-only/mbc1/rom_8Mb.s)
and [rom_16Mb](https://github.com/Gekkio/mooneye-test-suite/blob/main/emulator-only/mbc1/rom_16Mb.s),
whose sources document verification using a genuine MBC1B1 chip.
The separate MBC1M multicart case remains failing. See
[public testing record](gb-public-testing.md#current-result-after-regular-mbc1-banking-fix)
for regression evidence and remaining gaps.

### Current DMA result: data/register fixes, timing still incomplete

CGB DMA now masks low address bits when written, reads FF51–FF54 as FF,
continues from aligned source/destination pointers, wraps physical VRAM while
preserving the full destination counter, and stops on full counter overflow.
Starting HDMA with LCD off or during HBlank copies one block immediately;
subsequent FF55 cancellation follows the test's written length/status behavior.

| Verification | Before | After |
| --- | --- | --- |
| SameSuite DMA | 1/4 | 4/4, debug and release |
| Gambatte DMA directory, CGB-C expectations | 102/229 | 109/229, debug and release |
| Previously passing DMA cases lost | — | 0 |
| Pinned DMA data/register gate | — | 12/12, debug and release |
| Unit tests | 57 passed | 62 passed, 2 existing external-vector tests ignored |
| Blargg sound singles | 24/24 | 24/24, debug and release |
| Corrected C exact replay | 16/16 | 16/16, debug and release |
| Save continuation | — | 168/168, release, 42 ROMs × 4 points |
| Pinned CGB-C STOP gate | 11/11 | 11/11, debug and release |

Primary test sources:

- [SameSuite DMA](https://github.com/LIJI32/SameSuite/tree/f15645fb049a47ea235f6d2c9a033e72d8087901/dma).
  The LCD-off and mode-0 cases explicitly require one copied tile, FF55=02,
  then FF55=80 after cancellation. These are bundled suite expectations;
  this run did not measure physical consoles or separate CGB revisions.
- [Gambatte DMA](https://github.com/pokemon-speedrunning/gambatte-core/tree/5a41a68c25402421fb1983ddadc9faf2418ddb0f/test/hwtests/dma).
  All 229 cached CGB DMA ROMs assemble byte-identically from this pinned source.
  Filename outputs identify CGB-C hardware expectations.

The 12-case gate pins each ROM SHA-256 in `corrections/gb-dma.json`:

```sh
python3 -B tools/emulators/gb/gb-dma.py --candidate PATH_TO_DEBUG_GB_REFERENCE --candidate PATH_TO_RELEASE_GB_REFERENCE
```

**DMA timing remains inaccurate:** GDMA still lacks CPU stall clocks; ongoing
HDMA still uses the existing scanline-start schedule. Byte timing, HALT/STOP
interaction, double-speed edges, and OAM overlap remain unfinished. A broader
scratch timing rewrite improved aggregate coverage but regressed five existing
hardware cases, so it was not applied. The shipped change improves transfer
contents and register behavior only. There are still 120 failing Gambatte DMA
cases. Save-state format remains version 2; battery format remains version 1.

Scratch audit: `/tmp/gb-dma-safe/{changes.diff,results.json,gates.json}`.
Rejected timing experiment: `/tmp/gb-dma-fix/`.

### Current APU result: 24/24 Blargg singles per profile

This section supersedes earlier audio pass totals below.

Implemented DIV-driven frame sequencing for length and sweep, including normal
and double CPU speed and DIV-reset edges. Audio-register reads/writes catch up
hardware clocks before sampling. Length reload, extra clocking, sweep shadow
frequency/overflow/negate rules, and DMG/CGB power behavior now follow the
hardware test cases. Wave timing runs independently of output volume and audio
callbacks; wave RAM uses hardware access windows, address redirection, and DMG
retrigger corruption. Wave advancement batches cycles between frame-sequencer
boundaries.

| Verification | Result |
| --- | --- |
| Blargg DMG sound singles | 12/12 debug and release |
| Blargg CGB sound singles | 12/12 debug and release |
| Unit tests | 57 passed, 2 existing external-vector tests ignored |
| Corrected C exact replay | 16/16 debug and release |
| Pinned CGB-C STOP gate | 11/11 debug and release |
| Existing save continuation | 168/168, 42 ROMs, 120 frames |
| Active sound save continuation | 96/96, 24 ROMs, 1200 frames |

Both profiles run 1200 frames per sound ROM. The prior 600-frame budget leaves
sweep-details tests unfinished; `gb-hwsuites.py` now uses 1200 for status-based
Blargg tests. All 24 ROM bytes match pinned primary repository commit
`c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15`.

Primary hardware tests:

- [Length and DAC](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/02-len%20ctr.s)
- [Trigger edges](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/03-trigger.s)
- [Sweep](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/04-sweep.s)
- [Sweep details](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/05-sweep%20details.s)
- [Clock synchronization](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/07-len%20sweep%20period%20sync.s)
- [Length across power changes](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/08-len%20ctr%20during%20power.s)
- [Wave timer and access](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/12-wave.s)
- [DMG retrigger corruption](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/dmg_sound/source/10-wave%20trigger%20while%20on.s)

Save-state format is now version 2 because APU state representation changed.
Version 1 snapshots are rejected; battery-save format remains version 1.

Measured cost: 8.33 s before versus 8.85 s after (6.2% more runtime), using
six ROMs, 6000 frames, median of four alternating runs pinned to CPU 2 on
Ryzen 9 7900X. Audio generation and PCM hashing included; per-frame memory and
framebuffer hashing excluded. Raw measurements: `/tmp/gb-length-fix/benchmark.json`.

Reproduce sound coverage with:

```sh
python3 -B tools/emulators/gb/gb-hwsuites.py run --suite blargg --candidate PATH_TO_GB_REFERENCE
```

Passing Blargg establishes tested CPU-observable sound behavior. It does not
establish sample-accurate output, envelope timing, all revision-specific PCM
readback behavior, or analog mixing/filtering accuracy. CGB DMA, broader STOP
and PPU timing gaps remain. No physical console measured during this work.

Raw results and source/ROM hashes: `/tmp/gb-length-fix/validation.json`,
`final-debug/results.json`, `final-release/results.json`, and
`audio-state-results.json` under `/tmp/gb-length-fix/`.

### Earlier audit notes

### Result capture correction

`tools/emulators/gb/gb-hwsuites.py` now prefers the terminal six-byte serial
signature for Mooneye/SameSuite tests. These tests may overwrite their result
registers while printing the final screen. If both pass and failure signatures
occur, the last signature wins. Final-register checks remain the fallback for
tests such as AGE that do not emit this serial protocol.

Blargg status 128 is now reported as `unfinished`, missing status as `no status`,
and terminal failures include their numeric status. None counts as passing.

Validation: eight isolated protocol checks cover success, failure, ordering,
missing signature, successful status, unfinished status, and failed status.
Rerunning the existing SameSuite/Blargg/AGE suites recovered the same three
passes independently observed at instruction boundaries:

- SameSuite DMA `gbc_dma_cont`
- SameSuite APU `channel_3_stop_delay`
- SameSuite APU `channel_3_wave_ram_dac_on_rw`

### Primary STOP evidence

Primary source: c-sp/age-test-roms commit
`1f5bc10e2cb60b86c19f8d0287ff78f410c4f639`.

- [CGB-B/C TIMA test, including dated hardware observations](https://github.com/c-sp/age-test-roms/blob/1f5bc10e2cb60b86c19f8d0287ff78f410c4f639/src/speed-switch/spsw-tima-cgbBC.asm)
- [CGB-E TIMA test, including dated hardware observations](https://github.com/c-sp/age-test-roms/blob/1f5bc10e2cb60b86c19f8d0287ff78f410c4f639/src/speed-switch/spsw-tima-cgbE.asm)
- [Measured expectations and edge tests](https://github.com/c-sp/age-test-roms/blob/1f5bc10e2cb60b86c19f8d0287ff78f410c4f639/src/speed-switch/spsw-tima.inc)
- [DIV timing, verified on B/C/E](https://github.com/c-sp/age-test-roms/blob/1f5bc10e2cb60b86c19f8d0287ff78f410c4f639/src/speed-switch/spsw-div-cgbBCE.asm)
- [STOP/interrupt test implementation](https://github.com/c-sp/age-test-roms/blob/1f5bc10e2cb60b86c19f8d0287ff78f410c4f639/src/speed-switch/caution/spsw-interrupts.inc)

These tests establish genuine revision differences. For 65 KHz and 16 KHz,
the reset-induced TIMA increment edge occurs one M-cycle later on CGB-E than
on B/C. The 4 KHz test documents a different asymmetric edge condition.

Current core has no revision selector. Existing harness model strings name
hardware expectations, not distinct emulated revisions. Repeated B/C/E labels
must not be counted as independent configured revision runs.

The pinned Gambatte CGB-C STOP gate remains 11/11 in fresh debug and release
verification builds. AGE DIV and STOP-prefetch pass. AGE TIMA, LCD alignment,
channel-2 length delay, and STOP/interrupt expectations do not pass.

### TIMA failure localization

Scratch instrumentation captured the first 64 WRAM result bytes at the AGE
terminal LD B,B instruction. Comparison with the primary test's expected byte
table finds:

| Hardware expectation | Incorrect bytes | Error |
| --- | --- | --- |
| CGB-B/C | 17/64 | TIMA undercounts by one |
| CGB-E | 9/64 | TIMA undercounts by one |

CGB-B/C mismatch offsets: 2, 20–23, 44–47, 52–55, 60–63.
CGB-E mismatch offsets: 2, 20–23, 44–47.

Offset 2 is the immediate 262 KHz TIMA result: expected 04, actual 03.
The remaining mismatches exercise reset-induced increment edges at particular
phases. The eight additional B/C mismatches occur in the revision-sensitive
65 KHz and 16 KHz cases. This pattern does not establish that changing the
shared speed-switch pause constant is correct.

No core timing change made during this follow-up. Fixing timing requires
preserving the existing CGB-C gate and selecting which hardware revision the
implementation represents.

### Other verification findings

- DMG ordinary OAM DMA acceptance: 6/6.
- SameSuite CGB DMA: 1/4.
- Blargg DMG audio singles: 1 pass, 9 terminal failures, 2 unfinished after 3600 frames.
- Blargg CGB audio singles: 2 passes, 8 terminal failures, 2 unfinished after 3600 frames.
- SameSuite APU plus speed-change tests: 2/70 against supplied expectations.

[Mooneye hardware methodology and fleet](https://github.com/Gekkio/mooneye-test-suite#hardware-testing)
and [DMA test](https://github.com/Gekkio/mooneye-test-suite/blob/main/acceptance/oam_dma_timing.s)
provide primary DMA evidence.
[Interrupt dispatch test](https://github.com/Gekkio/mooneye-test-suite/blob/main/acceptance/interrupts/ie_push.s)
and [Blargg normal/fast interrupt test](https://github.com/retrio/gb-test-roms/blob/master/interrupt_time/interrupt_time.s)
provide primary interrupt cases, without proving all DMA/STOP interactions.
[SameSuite APU hardware results](https://github.com/LIJI32/SameSuite/blob/master/apu/README.md)
provide revision-specific audio expectations;
[Blargg documentation](https://github.com/retrio/gb-test-roms/blob/master/cgb_sound/readme.txt)
limits its sound tests to CPU-observable behavior.

No physical console measured during this work. Missing A/0/D STOP measurements,
analog output validation, and complete interaction coverage remain open.

Detailed scratch artifacts: `/tmp/gb-hardware-verification/`, including
`metadata.json`, `stop-results.json`, `protocol-results.json`,
`age-breakpoints.json`, `age-tima-diagnosis.json`, and `long-runs.json`.


### Applied DAC accuracy fix

APU channel enable now requires DAC power. Disabling a square/noise DAC
immediately clears the corresponding NR52 channel bit. Enabling the wave DAC
no longer starts channel 3. Power-off clears cached DAC power and initial
volume so a later trigger cannot revive stale DAC state.

Primary hardware-test source is Blargg commit
`c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15`:

- [DAC disable, trigger, and enable cases 13–15](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/02-len%20ctr.s)
- [Power-cycle behavior](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/cgb_sound/source/11-regs%20after%20power.s)

Two focused NR52 regression tests cover all four DACs; both fail on the previous
implementation and pass after the fix. GB unit tests: 51 passed, 2 existing
external-vector tests ignored. Exact corrected-reference replay: 16/16 cases
in debug and release. Pinned CGB-C STOP gate: 11/11 per profile, including
repeat and corruption checks. Save-state continuation: 168/168 comparisons
at four save points across 42 ROMs (release, 60 frames).

Rerunning the SameSuite/Blargg/AGE expectation comparisons loses no existing
passes. Both Blargg sound test 11 ROMs advance from failure 2 to failure 4:
DAC state no longer incorrectly survives power-off; length-counter power
semantics still fail. Overall sound-suite pass totals remain unchanged.

A separate STOP/TIMA candidate passed AGE's B/C table but regressed the pinned
Gambatte `speedchange_tima00_1a` expectation (80 became 81). That candidate was
not applied. It demonstrates that adjusting the reset sample alone cannot
resolve all observed timing. No STOP timing or golden/reference files changed.

Follow-up artifacts: `/tmp/gb-accuracy/`. Repository gate report:
`target/emulators/gb-diagnosis/g2d-acceptance/results.json`.

## SM83 instruction-test performance

Status: corrected independently of the G2b timer fix. All 500,000 pinned cases
and every existing assertion remain active. Production HALT scheduling is
unchanged by this test-only correction.

### Measured cause

The initial Windows runs took 2,249.25 seconds in the optimized debug test
profile and 2,603.64 seconds in release. Earlier speculation about JSON parsing
and the need for parallel shards missed the dominant cost.

The adapter disables LCD, serial, and programmable timer activity before each
instruction. HALT therefore selected `INT_FAST16_MAX` as its next peripheral
deadline: **2,147,483,647 T-cycles on this Windows ABI**. The existing single-step
escape was after peripheral advancement, so it could not prevent that wait.
Each of the 1,000 HALT cases clocked those cycles through timer/DMA loops.

A scratch copy ran the first original HALT vector with the original comparison
function and unchanged inputs/assertions. That one case took **2.178765
seconds**. Multiplied by 1,000, it accounts for roughly 97% of the previous
debug suite runtime. Parallelizing files would not remove this unnecessary work.

### Instruction boundary and preserved coverage

Only in `#[cfg(test)]`, and only when the thread-local flat-memory bus is
active, HALT now completes its instruction effects without fast-forwarding to
a peripheral event. Its test step advances one M-cycle. Production builds and
ordinary mapped-bus unit tests use the original scheduler.

The original adapter already excludes STOP/HALT elapsed-cycle comparisons
because the instruction oracle leaves their duration unspecified. Their
registers, sparse memory, and ordered bus accesses are still compared. Every
defined elapsed-cycle check for other instructions remains unchanged. This
does not skip cases or silence a failing assertion; the original complete
suite had already passed before this performance correction.

The script still verifies the pinned source revision/tree, exactly 500 opcode
files, exactly 1,000 cases per file, and exactly 500,000 total. The original
fixture files, manifests, expected values and comparison function are untouched.

### Current complete-run evidence

With the same compiler/cache as the G2a/G2b records:

```powershell
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '3'
$env:CARGO_PROFILE_TEST_DEBUG_ASSERTIONS = 'true'
python -B tools/emulators/gb/sm83.py test
```

| Profile | Cases | Old execution | Current execution |
| --- | --- | --- | --- |
| Optimized debug with assertions | 500,000 passed | 2,249.25 s | **1.14 s** |
| Release | 500,000 passed | 2,603.64 s | **1.09 s** |

These are test-body timings, excluding compilation. Initial recompilation took
9.15/10.15 seconds respectively; cached invocations avoid that cost. The full
gate now runs in about 2.2 seconds of test execution rather than 81 minutes.
Both profiles remain enabled; parallel shards and reduced sampling are not
needed for this measured workload.

Regular mapped-bus tests still pass **5/5** in each profile, including all four
timer synchronization cases. Rebuilt production runners match all **98/98**
saved post-G2b artifacts exactly (49 per profile: traces, serial, native images,
and layout). Mooneye remains 23/25 with the identical two HALT failures. This
confirms that the test-only adaptation did not fix or hide production HALT
behavior. Those failures belong to the separate LCD work card.

Evidence: `target/emulators/gb-diagnosis/h1-full-vectors.log`,
`h1-regular-tests.log`, `h1-release-regular-tests.log`, and `h1-recheck.json`.
The scratch benchmark and discarded initial partial run are not counted as
full-suite passes. No acceptance baseline was regenerated.
