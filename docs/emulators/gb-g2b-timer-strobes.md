<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# G2b: timer read/write alignment

Status: implemented and verified on the Windows host with edition 2024 and
Rust `1.96.0-nightly (23903d01c 2026-03-26)`. This continues the completed
[G2a diagnosis](gb-g2-diagnosis.md). This is the historical G2b snapshot;
[G2c](gb-g2c-lcd-timing.md) subsequently passes all 25 Mooneye cases and
[G2d](gb-g2d-acceptance.md) closes scoped corrected-reference replay.
Broader library preparation remains open.

## Change and independent regression

The former timer read advanced to the end of the data M-cycle before sampling,
while TIMA writes occurred in its third T-cycle. Consecutive LDH write/read
instructions therefore had a 13-T-cycle interval. Blargg's pinned
[start_timer routine](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/instr_timing/source/common/timer.s)
requires a three-M-cycle observation interval and must synchronize within four
iterations. The old Rust implementation failed that bound at all four possible
machine-cycle phases and never completed the existing `gb-timing` fixture.

`__gb_read` now catches timer state up to one cycle before the end of that
M-cycle, matching the modeled TIMA write strobe. It still clocks all four bus
cycles; normal instruction completion advances the remaining timer cycle.
Existing TAC-specific write scheduling is retained. This is a relative-strobe
correction supported by the independent ROM and timer tests; it is not a claim
that every sub-T-cycle edge on every Game Boy model has been verified.

Four ordinary regression tests execute the original eight-byte loop on the
mapped production bus, starting at divider phases 0, 4, 8, and 12. They require
an exit within four iterations. All four failed before the change and pass
afterward. They do not activate the flat-memory single-step adapter.

## Verification

Run from the repository root with the exact toolchain/cache setup recorded in
the G2a report:

```powershell
cargo test -p kameno-gb --lib --locked --offline
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
cargo test -p kameno-gb --lib --release --locked --offline
cargo build -p kameno-gb --bin gb_reference --locked --offline
cargo build -p kameno-gb --bin gb_reference --release --locked --offline
cargo check -p kameno-gb --all-targets --locked --offline
cargo fmt -p kameno-gb -- --check
python -B tools/emulators/mooneye.py target/release/gb_reference.exe
python -B tools/emulators/check.py emulator-check --console gb --candidate target/debug/gb_reference.exe
python -B tools/emulators/check.py emulator-check --console gb --candidate target/release/gb_reference.exe
```

- Ordinary tests: **5 passed, 0 failed, 1 ignored** per profile. The ignored
  full-vector test was run separately, not waived.
- Full pinned SM83 vectors: **500,000/500,000 pass per profile**, including
  defined cycles, registers, RAM, and ordered bus accesses. The separate
  [instruction-adapter performance correction](gb-sm83-performance.md) makes
  this full gate practical again.
- `gb-timing` now emits `instr_timing\n\n\nPassed\n` within its unchanged
  600-frame limit, in debug and release.
- All **14/14 required fixture pass protocols** succeed, plus both optional
  sound protocols. These are the original serial/memory/native-image protocols;
  this does not replace the stricter frozen trace comparison.
- Mooneye: **23/25 pass**, with all previous timer, interrupt, and DMA passes
  retained. Only the two diagnosed HALT timing ROMs still fail. No timeout.
- All-target checking and formatting pass. The existing stable-feature and
  unused RTC-parameter warnings remain; no unrelated cleanup was performed.

Strict frozen replay remains **10/14 required traces passing**, plus both
optional traces (12/16 total). Debug/release reports agree exactly. The three
interrupt-origin mismatches remain as diagnosed. `gb-timing`'s first remaining
difference moves from checkpoint 23's divergent execution state to checkpoint
24's memory hash only: frozen `ad33ec9e0666a51b`, actual `8780cc3aad6da8a0`.
The other recorded fields at that checkpoint match, including PC `c2d6`, AF
`0100`, LCD phase 0 and divider phase 204. The original trace comparator still
rejects this; no waiver or new expected output was added.

Logs are under `target/emulators/gb-diagnosis/g2b-*` and `h1-*`; standard
candidate JSON/trace artifacts remain under `target/emulators`. Frozen source
hash verification and `git diff --check` pass. No vendor C, fixture, expected
result, native color/audio precision, persistence, or firmware code changed.

## Remaining work

Next is G2c: correct the reduced LCD/HALT deadline and line-residual defects,
with focused tests and the unchanged Mooneye HALT protocols. A separate
correction-aware regression gate is still needed for independently justified
differences from frozen C; do not regenerate goldens. Ownership/idiomatic
cleanup, complete persistence acceptance, and Supren integration remain gated.
