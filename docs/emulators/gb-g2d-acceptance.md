<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# G2d: explicit timing reference and exact acceptance

Status: the scoped correction-aware replay gate passes on native Windows.
Original C passes all 16 frozen cases. Rust debug and release each match the
explicitly corrected C reference on all 16 cases, including full traces,
serial streams and final native image bytes. Fatal ASan/UBSan builds of both
C references produce the same passing results. Broader system coverage,
the safe library API, persistence and idiomatic cleanup remain unfinished.

## Reference contracts

The original vendor sources, fixture manifest, expected files and `check.py`
are unchanged. `gb_binary_main.c` only wraps the original runner entry and
puts stdout/stderr in binary mode on Windows. This removes the recorded CRT
newline discrepancy without normalizing any expected output. The original
`check.check_case` comparator, protocols, repeats and negative control now
pass **14/14 required plus 2/2 optional** original-C cases byte for byte.

The separate reference is built from that same original C with an explicit
[timing patch](../../tools/emulators/corrections/gb-timing.patch).
Its [ledger](../../tools/emulators/corrections/gb-timing.json) pins original
source and fixture manifests, wrapper and patch identities, the LF scratch
input identity, the corrected header identity, exact case contracts and both
profiles. It links primary hardware evidence and independent ROM/unit tests.
No expected Rust trace, image or serial snapshot was generated.

The changes are limited to the previously justified rules:

- Retain elapsed line phase modulo 456; HALT deadlines use absolute mode
  endpoints 80/252/456, converted to CPU clocks at double speed.
- Delay EI until the following instruction; account for 20 interrupt-entry
  T-cycles, with two wait M-cycles, two stack writes and one vector M-cycle.
- Use selected-divider falling edges for TIMA, a four-T-cycle overflow delay,
  reset/toggle edges and reload-window writes. Timer register bus strobes use
  the relative read/write timing independently exercised by Mooneye and
  Blargg's bounded synchronization loop.

These are reference-only changes. C is never linked into `supren-gb`.
The patch keeps the native pixel algorithm, native color precision and APU
unchanged. The pure Rust production core was not modified during G2d.

The frozen header contains CRLF. Only the derived source copy is changed to
LF before applying the LF patch; both input identities are pinned. This is
source preparation, not expected-result normalization. Two initial gate
attempts failed closed while establishing these input identities: the first
encountered CRLF patch context; the second caught Windows default-decoding
changes in copied source comments. Explicit UTF-8/LF preparation resolved
both. Neither failed attempt is counted as a passing gate.

## How the differences were reduced

Scratch probes added each independently specified rule to the original C:

| Reference stage | Exact matches against Rust, all original cases |
| --- | --- |
| Original C | 0/16 after G2c, first checkpoint differs in every case |
| Retain line remainder | 12/16 |
| Also delay EI and account for interrupt entry | 12/16; Acid2 first differences move |
| Also fix absolute HALT deadlines | 14/16; both Acid2 traces now match completely |
| Also use divider-edge timers and relative bus strobes | 16/16 |

Before adding the timer model, the remaining first instruction events were:

| Case | First event | Reference / Rust | Reduced cause |
| --- | --- | --- | --- |
| `gb-cpu-02` | frame24, step178604, PC`c319`, `E0 07` | TIMA`00` / `01`; other recorded fields equal | TAC enable occurs with divider bit3 high; final clocks cross divider`97b0` and generate a falling edge |
| `gb-timing` | frame23, step169980, PC`c2b6`, `3E 00` | TIMA`01` / `00`; other recorded fields equal | At divider`81bc`, the selected falling edge at`81c0` has not occurred; the old independent interval counter is early |

The event logs reproduce both uninstrumented reference and Rust frame
outputs. The final reference model resolves these differences without masks,
case exclusions or new Rust-derived goldens. First-stage probes and logs stay
under `target/emulators/gb-diagnosis/g2d-*`.

## Reproduction and actual counts

Use the native toolchain/cache setup in the G2a report: Rust
`1.96.0-nightly (23903d01c 2026-03-26)`, rustup channel
`nightly-2026-03-27`; Clang 23.1.2. First-party Rust uses edition 2024.
Build the existing runners before replay, as in G2c. No WSL is required.

```powershell
python -B tools/emulators/test_gb_corrections.py
python -B tools/emulators/gb-corrections.py --candidate target/debug/gb_reference.exe --candidate target/release/gb_reference.exe
# On Windows, the Clang ASan DLL directory must be on PATH.
python -B tools/emulators/gb-corrections.py --sanitize-references --candidate target/debug/gb_reference.exe --candidate target/release/gb_reference.exe
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '3'
$env:CARGO_PROFILE_TEST_DEBUG_ASSERTIONS = 'true'
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
cargo test -p supren-gb --lib --locked --offline
cargo test -p supren-gb --lib --release --locked --offline
python -B tools/emulators/sm83.py test
python -B tools/emulators/mooneye.py target/release/gb_reference.exe
```

- Comparator/input controls: **13/13 tests pass**. Subcases corrupt each of
  all 14 trace columns, a late checkpoint, frame count, byte encoding, serial
  data and native image bytes. Input controls reject wrong source/patch hashes,
  missing inputs/cases, altered case contracts, wrong derived-header identities
  and missing/duplicate profiles. Tests use immutable old Acid2 fixture data.
- Original C: **16/16 frozen cases pass**, with repeats and the existing flag
  corruption control, in ordinary and fatal ASan/UBSan builds.
- Corrected replay: **16/16 debug and 16/16 release pass**, again with ordinary
  and sanitized C references. Every trace field/checkpoint, serial byte and
  final native image byte is compared; every run is repeated for determinism.
- All **14 required and two optional protocols pass**. Both Acid2 ROMs retain
  all **60 original frame hashes** and their original final native images.
- Rust ordinary tests: **8 passed, 0 failed, 1 ignored per profile**; the
  ignored full-vector test was run separately.
- Pinned SM83 vectors: **500,000/500,000 per profile**. This rerun took
  **1.18s with debug assertions and 1.17s release**, excluding compilation and
  while the other reference gates were running. Earlier isolated run: 1.05/1.04s.
- Pinned Mooneye: **25/25 Rust pass**. The corrected C reference separately
  passes **21/25**, including all selected timers, interrupts and HALT tests;
  four original-C DMA limitations remain. They are not waived for Rust.
- Frozen-source hash verification and `git diff --check` pass.

Ordinary and sanitizer reports are respectively
`target/emulators/gb-diagnosis/g2d-acceptance/results.json` and
`g2d-acceptance-san/results.json`. Logs and build commands are adjacent.
Failed commands return nonzero and the gate records failure rather than
retaining a prior success report. Candidate binary hashes are recorded.

The original strict *Rust-versus-unmodified-C* command still rejects all
16 traces, as recorded in G2c. That result is preserved. The new command
separately proves original baseline fidelity and exact corrected-reference
equivalence; it does not redefine the old comparator's result.

## Changed files and remaining limits

G2d adds `tools/emulators/gb-corrections.py`, `test_gb_corrections.py`,
`gb_binary_main.c`, and `corrections/gb-timing.{patch,json}`, plus this report
and handoff updates. Earlier G2a/G2b/G2c/edition changes in the worktree are
recorded by their respective reports. Scratch scripts/builds remain untracked
under `target/`.

This reference is a bounded regression oracle, not an independent emulator
accuracy proof. It preserves the original fixed mode3 approximation. The
relative timer strobe is supported by named tests, not every subcycle on every
hardware revision. CGB-specific TAC distinctions, disabled-LCD HALT, STOP
wake, more double-speed coincidences and alternate imported dispatch paths
remain coverage limits. The original-C DMA implementation is not used as a
hardware oracle for its four independently failing ROMs.

Next card at G2d completion was G2e: close the explicit STOP/CGB system-coverage inventory before
opening safe API/persistence and subsystem cleanup cards. ROM-only/MBC1
coverage does not establish the advertised MBC/RTC or save-state contracts.
[G2e](gb-g2e-system-coverage.md) now records four additional inherited STOP
failures; G2f is the next correction. No firmware integration, ARM work, RGB444 conversion, memory optimization or
idiomatic core rewrite was performed in G2d. The overall goal remains active.
