<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GB/GBC G2a timing diagnosis

Status: **G2a diagnostic report complete; G2 acceptance is still failing.**
The first differing events of all four frozen cases are now captured below.
Three begin with justified EI/interrupt-service corrections; `gb-timing` also
has a real timer read/write-phase regression that prevents completion. Both
Mooneye HALT failures have reduced LCD-timing causes. Later compounded LCD
phase values remain unvalidated hardware results, not corrected goldens.
The exact Rust compiler was used for host tests; Windows C trace bytes have a
CRT newline mismatch. A separate explicit user request migrated first-party
Rust to edition 2024 without changing saved outputs. No CPU/PPU/APU algorithm,
fixture, expected output, frozen vendor source, or acceptance logic was changed.

This is the historical G2a diagnosis. The later
[G2b implementation](gb-g2b-timer-strobes.md) fixes that timer hang, and the
[test-adapter performance correction](gb-sm83-performance.md) closes the full
current-edition vector gate. Read those follow-ups for current results; the
before-fix evidence below is deliberately retained. [G2c](gb-g2c-lcd-timing.md)
subsequently brings Mooneye to 25/25; [G2d](gb-g2d-acceptance.md) establishes
exact original-C baseline and explicit corrected-reference replay gates.

## Attempt record

- Repository revision: `225b541` (`add NES and GB/GBC emulator plan`).
- Worktree at start: four documentation files from the ongoing plan
  consolidation were modified: `docs/emulator-port-plan.md`,
  `docs/emulator-rust-port-plan.md`, `docs/emulators/README.md`, and
  `docs/emulators/gb.md`.
- Windows Python launcher is unavailable. WSL Ubuntu is available and has
  Python 3.10.12, but its environment does not match the recorded host setup.
- WSL `rustup toolchain list`: `stable`, `nightly`, and `1.75.0`; active stable.
  Its installed nightly reports Rust `1.98.0-nightly (485ec3fbc 2026-06-10)`.
  Required recorded toolchain is Rust `1.96.0-nightly
  (23903d01c 2026-03-26)`.
- WSL `clang --version`: Ubuntu Clang 14.0.6. Required recorded compiler is
  Clang 23.1.1. `c2rust` is not on PATH and `/tmp/supren-c2rust-tools` is absent.
- `target/emulators/` does not exist in this checkout, so the pinned ROM,
  SM83-vector and Mooneye caches, prior trace reports, candidate runner and
  diagnostic artifacts are unavailable here.

## Initial WSL prerequisite attempt

No emulator/test command was run in this WSL attempt. G2a says to use the
recorded environment and verified caches, and report missing prerequisites
rather than substitute versions or results. Running against Clang 14/Rust 1.98
would not reproduce the documented acceptance setup.

| Requested command | This run |
| --- | --- |
| `cargo xtask emulator-check --console gb` | Not run: recorded Clang 23.1.1 and pinned fixture cache are unavailable. |
| `cargo xtask emulator-sanitize --console gb` | Not run: recorded Clang 23.1.1 and pinned fixture cache are unavailable. |
| `CARGO_PROFILE_RELEASE_PANIC=abort cargo xtask emulator-accept --console gb` | Not run: recorded Rust toolchain, runner artifacts and fixture cache are unavailable. |
| `CARGO_PROFILE_RELEASE_PANIC=abort cargo build --locked --offline --manifest-path supren/crates/supren-gb/Cargo.toml --target-dir target/emulators/gb-rust --bin gb_reference --release` | Not run: recorded Rust toolchain and offline build cache are unavailable. |
| `cargo xtask emulator-check --console gb --candidate target/emulators/gb-rust/release/gb_reference` | Not run: release runner and fixture cache are unavailable. |
| `CARGO_PROFILE_TEST_OPT_LEVEL=3 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true python3 tools/emulators/sm83.py test` | Not run: pinned vector cache and recorded Rust toolchain are unavailable. |
| `python3 tools/emulators/mooneye.py target/emulators/gb-rust/release/gb_reference` | Not run: release runner and pinned Mooneye cache are unavailable. |

Actual test count in this WSL attempt: **0**. This setup attempt has no runtime
checkpoint or expected/actual state pair. The blocker occurred before the
C/Rust runners started; do not interpret it as an emulator failure.

## Previously recorded results (not rerun here)

The existing G2 record reports 500,000/500,000 SM83 vectors in both the
debug-assertion optimized test profile and release. Mooneye reports Rust
23/25 and frozen C 7/25; Rust still fails
`halt_ime0_nointr_timing` and `halt_ime1_timing2-GS`.

The existing frozen-trace comparison reports:

| Case/checkpoint | Frozen C expected | Rust recorded actual |
| --- | --- | --- |
| `gb-cpu-02`, 24 | `A=0d60, div=232, RAM=daa4dcdbf5349bd2` | `A=2640, div=224, RAM=e5b442d9d487ee78` |
| `gb-timing`, 23 | `PC=c2e0, HL=dff1, lcd=0, div=196, RAM=7cecc2bdceca378c` | `PC=c2d7, AF=0080, BC=00ff, DE=c877, HL=9000, div=72, RAM=79ea41a851e1bc1e` |
| `dmg-acid2`, 9 | First trace difference recorded; values not retained in the handoff | First trace difference recorded; values not retained in the handoff; final image hash matches |
| `cgb-acid2`, 14 | First trace difference recorded; values not retained in the handoff | First trace difference recorded; values not retained in the handoff; final image hash matches |

The prior handoff records changes to timer phase/reload, interrupt timing,
HALT/IME handling, and OAM DMA behavior, plus two remaining HALT failures.
Those facts do not by themselves establish which change caused each frozen
trace divergence. The two Acid2 checkpoint values and causal event traces are
not retained. G2a therefore still needs instrumentation and reduced cases.

## Diagnosis status before the Windows continuation

At the end of the initial WSL attempt, the next step was to restore the
documented Linux host prerequisites and caches without changing pinned inputs.
The Windows continuation below later supplied host-runner results, but did not
recover C2Rust's recorded Linux environment or identify the earliest causal
event for any divergence. G2a remains incomplete; no core fix, correction
ledger, cleanup, or firmware integration is authorized by this report.

## Follow-up environment checks

On 2026-10-22, a second attempt checked whether the pinned Rust toolchain could
be installed into the repository's ignored `target/emulators/toolchain` area.
The WSL rustup request for channel `nightly-2026-03-26` failed before download
because TLS validation for `static.rust-lang.org` returned
`invalid peer certificate: UnknownIssuer`. Certificate verification was not
disabled.

Windows `curl.exe` successfully fetched and checksum-verified the official
nightly manifests. This exposed a channel-date distinction: the 2026-03-26
manifest contains Rust 1.96.0 nightly commit `80d0e4be6`, while commit
`23903d01c` named in the handoff is in the **2026-03-27** channel and identifies
itself as `1.96.0-nightly (23903d01c 2026-03-26)`. The exact compiler was
installed for the Windows host under ignored `target/emulators/toolchain-win`
and reports that version. The Linux-target Rust toolchain remains unavailable.

Using that exact compiler, the Windows host library test command
passed **1**, failed **0**, ignored **1**. The release command also passed **1**,
failed **0**, ignored **1**. These were run from the repository root in
PowerShell with:

```powershell
$toolchainBin = Join-Path (Get-Location) 'target/emulators/toolchain-win/rustup/toolchains/nightly-2026-03-27-x86_64-pc-windows-msvc/bin'
$env:CARGO_HOME = Join-Path (Get-Location) 'target/emulators/toolchain-win/cargo'
$env:PATH = "$toolchainBin;$env:PATH"
& (Join-Path $toolchainBin 'cargo.exe') test -p supren-gb --lib --locked
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
& (Join-Path $toolchainBin 'cargo.exe') test -p supren-gb --lib --release --locked
```

In both runs the ignored test was `sm83_vectors::all_single_step_vectors`; its
pinned vector data is absent. These host-only runs exercise the timer unit test
but do not run the C reference, frozen ROM traces, SM83 vectors or Mooneye, and
do not satisfy G2a.

The `gb_reference` host binary also builds successfully in debug and release
with the same toolchain. Commands:

```powershell
& (Join-Path $toolchainBin 'cargo.exe') build -p supren-gb --bin gb_reference --locked
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
& (Join-Path $toolchainBin 'cargo.exe') build -p supren-gb --bin gb_reference --release --locked
```

Builds report translation-era stable-feature/unused-parameter warnings and
three `static_mut_refs` warnings in the host runner (`VIDEO` and `CART_RAM`).
These are recorded for later cleanup; they were not changed during diagnosis
and do not establish trace correctness.

For completeness, the earlier Linux toolchain attempt used this command with
`RUSTUP_HOME` and `CARGO_HOME` pointed inside the workspace:

```sh
rustup toolchain install nightly-2026-03-26 --profile minimal
```

An earlier Windows offline attempt with Rust `1.101.0-nightly` and Clang
23.1.2, `cargo +nightly test -p supren-gb --lib --locked --offline`, stopped
during dependency resolution because `c2rust-bitfields` was not cached. It ran
zero tests; the later online run above resolved the locked dependency inside
the workspace-local cache.

## Windows-host continuation

The repository-local Windows toolchain reports `rustc 1.96.0-nightly
(23903d01c 2026-03-26)`, the same Rust compiler commit recorded by the plan's
`nightly-2026-03-27` channel. Its host target is `x86_64-pc-windows-msvc`.
Windows Clang is `23.1.2` rather than recorded Clang `23.1.1`. The compiler
commit is therefore exact for Rust-host results, while this is not the
recorded Linux C2Rust environment.

The C reference command was run as:

```powershell
python tools/emulators/check.py emulator-check --console gb
```

All 16 reports fail byte-length comparison. For `gb-cpu-01`, the frozen output
has 56,632 bytes with 600 LF line endings; the current Windows C output has
57,232 bytes with 600 CRLF endings. Every frame-trace line has the same text
after accounting for the newline encoding. The 60-line Acid2 traces differ by
60 bytes for the same reason. This is a Windows C-runtime text-mode output
difference, not evidence that the current C state matches or replaces the
frozen expected state. The frozen baseline was not normalized or regenerated.

The sanitizer command was run with the installed Clang ASan runtime directory
on `PATH`:

```powershell
$env:PATH = 'C:\Users\KevinPlaizier\scoop\apps\llvm\current\lib\clang\23\lib\windows;' + $env:PATH
python tools/emulators/check.py emulator-sanitize --console gb
```

It reports the same 16 newline-length differences and no ASan/UBSan diagnostic.
The C baseline therefore remains unusable as a byte-for-byte Windows oracle in
this run; no harness or vendor-source workaround was applied.

The candidate was checked in both profiles with the unchanged acceptance
script:

```powershell
python tools/emulators/check.py emulator-check --console gb --candidate target/debug/gb_reference.exe
python tools/emulators/check.py emulator-check --console gb --candidate target/release/gb_reference.exe
```

Debug and release results are identical: 10/14 required traces pass, four
required traces fail, and both optional sound probes pass (12/16 total). First differing
checkpoints are:

| Case/checkpoint | Frozen expected fields | Candidate actual fields | Bounded observation |
| --- | --- | --- | --- |
| `gb-cpu-02`, 24 | `A=0d60`, `div=232`, RAM `daa4dcdbf5349bd2` | `A=2640`, `div=224`, RAM `e5b442d9d487ee78` | CPU/timer and RAM state already differ at this checkpoint; the earliest event is not present in the saved trace. |
| `gb-timing`, 23 | `PC=c2e0`, `HL=dff1`, `lcd=0`, `div=196`, RAM `7cecc2bdceca378c` | `PC=c2d7`, `AF=0080`, `BC=00ff`, `DE=c877`, `HL=9000`, `lcd=0`, `div=72`, RAM `79ea41a851e1bc1e` | Execution state has diverged by this checkpoint; no earlier event log was retained. |
| `dmg-acid2`, 9 | `div=8`, RAM `6d5267da7149e7ec` | `div=40`, RAM `af5a53d63c0ae017` | Internal timing/RAM differs while the final frame hash still matches. |
| `cgb-acid2`, 14 | `div=120`, RAM `6ad3eba4061c5ff7` | `div=136`, RAM `6ad3eba4061c5ff7` | Divider differs while listed RAM and final frame hash match. |

These are exact first failed checkpoints, not causal explanations. The current
artifacts are `target/emulators/gb-candidate-debug-results.json` and
`target/emulators/gb-candidate-release-results.json`; both profiles have the
same checkpoint values. Do not promote the candidate values to expected data.

The pinned Mooneye command was:

```powershell
python tools/emulators/mooneye.py target/release/gb_reference.exe
```

It reports 23/25 pass. The two failures are
`acceptance/halt_ime0_nointr_timing.gb` and
`acceptance/halt_ime1_timing2-GS.gb`; for each, expected serial bytes are
`03 05 08 0d 15 22`, actual bytes are `42 42 42 42 42 42`. The existing G2
record further retains `halt_ime0_nointr_timing` DIV samples `D=0x41, E=0x41`
versus expected `D=0x11, E=0x12`. No per-instruction event log was captured for
either ROM, so the exact interrupt/HALT wake cause remains unresolved. Mooneye
inputs came from the checksum-verified pinned archive; no expected bytes were
changed.

With `$toolchainBin`, `$env:CARGO_HOME`, and `$env:PATH` set as in the host
commands above, the exact pinned SM83 suite invocation was:

```powershell
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '3'
$env:CARGO_PROFILE_TEST_DEBUG_ASSERTIONS = 'true'
python tools/emulators/sm83.py test
```

Debug passed **500,000/500,000** in 2,249.25 seconds. Release passed
**500,000/500,000** in 2,603.64 seconds. Total serial runtime was 4,852.89
seconds (about 80.9 minutes). On this host release was about 16% slower, so
profile selection did not produce a meaningful speedup. The debug test profile
retains overflow checks and debug assertions; workspace release disables
overflow checks. Both runs remain useful for the formal card, but the long-term
runtime problem is the adapter's one test looping sequentially over all 500
files. It cannot benefit from `--test-threads` as written.

Parallel file/shard tests are the clearest follow-up performance change: give
each shard its own `gb_s` and thread-local `FlatBus`, retain all register,
memory, bus, and cycle assertions, and prove the deterministic shard counts
sum to exactly 500,000. Source inspection found the test bus is thread-local
and the test callbacks are stateless; the core's `op_cycles` tables are only
read in the inspected paths. A separate implementation must still verify all
mutable state and confirm deterministic full-suite results before relying on
same-process parallelism. This harness change is outside G2a and was not made.

### SM83 runtime and test-profile note

The pinned SM83 corpus is 500 JSON files totaling about 160 MiB. The adapter
exposes it as one ignored Rust test and loops over all 500,000 vectors
sequentially, so `--test-threads` cannot distribute the workload. The G2a run
used the required test profile overrides `CARGO_PROFILE_TEST_OPT_LEVEL=3` and
`CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true`.

Release is the closer profile to shipping firmware. The optimized debug pass
still checks debug assertions and overflow behavior, so it provides meaningful
additional coverage despite similar runtime. The release profile better
represents shipping behavior. Parallel corpus execution should be reviewed as
a separate performance change. No test adapter, fixture, or expected result
was changed here.

## Edition 2024 continuation

The user explicitly requested edition 2024 for all Rust after the preceding
G2a-only report. Workspace metadata now reports edition 2024 for all 15
first-party members. `supren-gb` was the only first-party workspace member
still declaring 2021; it now inherits `workspace.package.edition`. The
`gb-no-std-link.py` Rust-source/manifest template also uses 2024. Frozen vendor
sources retain their upstream editions.

Edition changes are limited to `#[unsafe(no_mangle)]`, explicit unsafe scopes
in the host callbacks and register comparator, and raw-pointer construction of
shared static-buffer borrows while callbacks are inactive. The mechanically
translated core/APU retain their existing function-wide unsafe operations with
module-scoped `unsafe_op_in_unsafe_fn` allowances; narrowing them is still
deferred to the separately gated idiomatic cleanup. No emulation expression or
test assertion was changed.

Validation with the same Windows Rust compiler/cache:

```powershell
cargo check -p supren-gb --all-targets --locked --offline
cargo test -p supren-gb --lib --locked --offline
$env:CARGO_PROFILE_RELEASE_PANIC = 'abort'
cargo test -p supren-gb --lib --release --locked --offline
cargo build -p supren-gb --bin gb_reference --locked --offline
cargo build -p supren-gb --bin gb_reference --release --locked --offline
cargo fmt -p supren-gb -- --check
python -B target/emulators/gb-diagnosis/edition_recheck.py
```

All-target checking and both builds pass. Each regular unit-test run passes
one test and ignores the full-vector test. The unmodified frozen acceptance
script was rerun in both profiles: each still has the identical four required
failures and both optional sound passes. All **49 artifacts per profile**
(16 traces, 16 serial streams, 16 native images, one layout report) exactly
match their saved pre-migration bytes: **98/98 unchanged**, as recorded in
`target/emulators/gb-diagnosis/edition-recheck.json`. Mooneye was rerun and
remains **23/25** with the same two failure signatures and no timeout. Comparing
old/current observed artifacts is a migration check; it does not make either
set expected or waive the frozen acceptance failures.

The earlier full 500,000-vector passes per profile were run before the edition
migration. That 81-minute suite was not repeated for these syntax-only changes;
the full-vector current-edition gate remains unverified. No ARM/device run or
new link-probe execution was performed.

## Reduced HALT timing evidence

All new scratch sources, fetched documentation, logs, and build outputs live
under `target/emulators/gb-diagnosis/`. `timing-probe` links the unmodified
emulation algorithm directly. `prepare_trace.py` creates a copied library and
runner with event logging and a timer-tick counter; `capture_halt.py` executes
the two original pinned ROMs for 600 frames. Its event logs preserve both
original failing serial signatures. No experimental timing fix was applied.

The test-source revision resolves to
`443f6e1f2a8d83ad9da051cbb960311c5aaaea66`. Primary sources are the pinned
[IME=0 test](https://github.com/Gekkio/mooneye-test-suite/blob/443f6e1f2a8d83ad9da051cbb960311c5aaaea66/acceptance/halt_ime0_nointr_timing.s),
[IME=1 test](https://github.com/Gekkio/mooneye-test-suite/blob/443f6e1f2a8d83ad9da051cbb960311c5aaaea66/acceptance/halt_ime1_timing2-GS.s),
and [Pan Docs rendering timing](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Rendering.md).
The latter specifies mode 2's 80 dots and mode 0's remaining scanline duration;
the core itself also declares a 456-T-cycle normal-speed line. These hardware
and test expectations are independent of the frozen C output.

### Nine-case probe and earliest scheduling discrepancy

Reproducer, with the toolchain environment above:

```powershell
cargo run --release --offline --manifest-path target/emulators/gb-diagnosis/timing-probe/Cargo.toml --target-dir target/emulators/gb-diagnosis/build
```

The minimal state is a zeroed `gb_s`, ROM callback returning HALT (`76`) at
`0100`, `PC=0100`, normal speed, `IME=0`, `IE=01`, `IF=00`, `LCDC=80`,
`STAT.mode=2`, `LY=143`, `lcd_count=0`, disabled programmable timer and serial,
and blank LCD output. Call `__gb_step_cpu_x` once. Expected: advance 456
T-cycles to `LY=144, lcd_count=0`, divider `01c8`, and pending VBlank. Actual:
516 T-cycles, `LY=144, lcd_count=60`, divider `0204`, `IF=01`; `PC=0101`,
`IME=0`, and HALT remain set. This needs no real ROM boot or filesystem state.
The nine combinations of starting LY 0/142/143 and LCD modes 0/2/3 were run;
the mode-0 control at LY143/lcd252 correctly advances 204 T-cycles. Mode 3 at
LY143/lcd80 instead advances 496 versus expected 376, ending at lcd120.

The earliest wrong event in the mode-2 reduced case is HALT's deadline choice:
it uses the 172-cycle mode-3 *duration* as the next absolute line boundary,
instead of the mode-2 end at 80. Later loop transitions similarly subtract an
absolute elapsed line count from mode durations (172/204), although the
corresponding absolute mode-3/line ends are 252/456 in this core's fixed-mode
model. This is a concrete scheduling defect; it is not a proposed change to
native pixel precision or a claim that fixed 172-dot mode 3 is fully accurate.

### IME=0 ROM: stretched halted scanlines

Scratch event capture:

```powershell
python -B target/emulators/gb-diagnosis/prepare_trace.py
cargo build --release --offline --manifest-path target/emulators/gb-diagnosis/trace-runner/Cargo.toml --target-dir target/emulators/gb-diagnosis/trace-build
python -B target/emulators/gb-diagnosis/capture_halt.py
```

`halt_ime0_nointr_timing.events` records complete halted visible lines as
80 + 92 + 92 + 92 + 92 + 92 = **540 T-cycles**, versus expected 456. For
example LY142 starts at tick 75868 and LY143 at 76408; LY144 is raised at
76948 with `lcd_count=84`. At the start of each visible line the code resets
the already-subtracted remainder to zero, discarding those 84 T-cycles.
In the IME=0 test rounds, VBlank becomes pending with `IF=e1, IE=01` and the
core exits HALT without servicing it. The subsequent DIV samples are in page
`41` (read-entry snapshots `4191` and `41d9`), yielding `D=41, E=41`; the
pinned test independently expects `D=11, E=12`. The trace thus identifies the
stretched wait rather than merely observing the final serial failure.

### IME=1 ROM: failure occurs in the first busy-wait round

This ROM fails before reaching its later HALT comparison rounds. After the
initial HALT/interrupt setup it waits a fixed instruction interval for VBlank.
The scratch trace records the failure-path DI at `PC=0190`, tick 147172,
`LY=143, lcd_count=344, IF=e0, IE=01, IME=1`; no VBlank is pending yet.
DI disables servicing, and VBlank is only raised at tick 147304. The test
therefore reaches `fail_round1` instead of the interrupt's `finish_round1`.

`analyse_halt.py` counts 144 visible line boundaries from the preceding
`LY=0` event at tick 81432 (remainder 8) to `LY=144` at tick 147304
(remainder 20). The visible-line resets discarded **196 T-cycles**, including
the LY0 remainder. Relative to the carried-phase boundary at
`81432 - 8 + 144*456 = 147088`, the logged VBlank transition is 216 cycles
late: 196 discarded plus the last instruction's 20-cycle residual. DI occurs
84 cycles after that carried-phase deadline but 132 cycles before the actual
event. This gives a bounded causal sequence for missing the first interrupt.
It does not prove that fixing this alone makes all four ROM rounds pass.

### Remaining gate and proposed next card

The four frozen-trace differences still lack earliest differing event traces.
Do not ascribe them all to these LCD defects: frozen C contains the older LCD
scheduler too, and Rust has separately justified timer/interrupt changes.
Read-only inspection of the Windows C artifacts confirms **16/16** trace
line sequences equal the frozen expected line sequences; their only trace-byte
difference is CRLF encoding. This supports C state comparisons while the
unchanged formal byte-comparison command still fails. No normalization or
baseline regeneration was applied to acceptance.

The next scoped implementation candidate is an LCD timing correction that
uses absolute mode deadlines and carries line residuals, verified by the
reduced state above and all Mooneye rounds. It is **not ready to execute under
G2a**; first complete or explicitly bound the four C/Rust event divergences.
The separate test-harness performance proposal remains pending.

A future correction ledger must retain the frozen source/fixture/output hashes
and name each affected case, first checkpoint, exact changed field/value,
independent primary expectation, reproducer, and validation command. Permit
only justified differences in those named fields; reject other mismatches.
Do not record a current candidate hash as corrected expected output merely
because it is deterministic. This is a proposed contract, not an implemented
waiver or new baseline.

## Completed first-event diagnosis

This section supersedes the earlier open four-case diagnosis status. New work
in this continuation changed only this report and the G2a execution record;
all tracing/probe sources and build outputs remain under the diagnostic scratch
directory. The previously authorized edition migration remains in the worktree.
There was no implementation fix and no rerun of the full vector suite.

### Reproducible C/Rust instruction traces

```powershell
python -B target/emulators/gb-diagnosis/prepare_diff.py
cargo build --release --offline --manifest-path target/emulators/gb-diagnosis/diff-rust/Cargo.toml --target-dir target/emulators/gb-diagnosis/diff-build
python -B target/emulators/gb-diagnosis/capture_diff.py
```

The script compiles a scratch copy of the C runner against the untouched vendor
header/APU, using the saved C compile-database flags. Its copied Rust runner
links the current production library. Both log state after each ordinary CPU
step, preserving the original frame-loop setup. Peeking opcode bytes for the
fixed-ROM and WRAM addresses below does not call the mapped bus or advance
time. Before using any event trace, the script checks that every recorded
frame line exactly reproduces its original C or Rust frame-line sequence for
that ROM. All eight runner executions satisfy this instrumentation check.
Only the diagnostic C log is opened in binary mode; acceptance stays untouched.

The trace columns include frame/step, interrupted or executed PC, post-step PC,
registers, IME/HALT, LCD/divider phase, DIV/TIMA/TMA/TAC, IF/IE, LY/STAT, and DMA
register. `first-differences.json` records the first differences and preceding
three matched steps. The full logs are `<case>.c.steps` and
`<case>.rust.steps` under the scratch directory.

| Case | First state difference | First timing or register consequence | Classification |
| --- | --- | --- | --- |
| `gb-cpu-02` | Frame 24, step 178857, EI at `c2b5`: frozen IME=1, Rust IME=0; all other recorded fields equal. | Step 178864, pending timer interrupt at `c2c0`: both end at `0051`, SP=`dffb`; frozen LCD/DIV phase=220/220, Rust=240/240. | Delayed EI and 20-T-cycle interrupt-entry corrections. Both complete the independent ROM with `Passed`. |
| `dmg-acid2` | Frame 9, step 83204, EI at `021b`: frozen IME=1, Rust IME=0. Following HALT ends with identical recorded state and IME=1 in both. | Step 83206, pending STAT interrupt at `021d`: both end at `0220`, SP=`cffd`; frozen LCD=4, divider=`e8f4`; Rust LCD=24, divider=`e908`. | First clock difference is exactly the justified 20-T-cycle service cost. Later HALT/LCD scheduling compounds phase differences and is not independently accurate yet. |
| `cgb-acid2` | Frame 14, step 136425, EI at `0237`: frozen IME=1, Rust IME=0. Following HALT matches again. | Step 136427, pending STAT interrupt at `0239`: both end at `023c`, SP=`cffd`; frozen LCD/DIV phase=4/68, Rust=24/88. | Same 20-T-cycle service correction; later exact phase values are bounded by the known LCD scheduler defects. |
| `gb-timing` | Frame 23, step 170274, `LD A,00` at `c2b6`, after `LDH (TAC),A` at `c2b4`: DIV=`8aec`, TAC=05, frozen TIMA=01, Rust TIMA=00. | Step 170332, `LDH A,(TIMA)` at `c2d9`: frozen A=00, Rust A=01, although both end with DIV=`8d60` and TIMA=01. Rust then remains in the synchronization loop. | First timer counter change follows the divider-edge correction, but the later read/write-phase mismatch is a genuine regression, not an acceptable trace deviation. |

For `gb-cpu-02`, every compared CPU register/PC tuple remains equal over the
common 179646-step prefix; C executes ten more steps before reaching its frame
24 boundary (179656 steps). The differing AF values at the frozen frame
checkpoint therefore sample different instruction positions after the clock
shift. For both Acid2 ROMs the CPU register/PC tuples match through their whole
first differing frame (83334 and 136515 steps respectively). All 60 saved
frame hashes and both final native image byte streams still match their frozen
expected images. This is evidence of unchanged tested output, not a waiver of
internal timing or a proof of full PPU accuracy.

### Independent reduced interrupt and timer probes

```powershell
python -B target/emulators/gb-diagnosis/prepare_semantic_probes.py
cargo build --release --offline --manifest-path target/emulators/gb-diagnosis/semantic-rust/Cargo.toml --target-dir target/emulators/gb-diagnosis/semantic-build
python -B target/emulators/gb-diagnosis/check_semantic_probes.py
python -B tools/emulators/mooneye.py target/emulators/gb/reference
```

Both reduced runners use zeroed state with explicit callbacks, `BOOT=01`
(no boot-ROM mapping), normal speed, PC=`0100`, SP=`fffe`, blank LCD output,
and the listed IO values. Their recorded output files are `semantic-c.txt`
and `semantic-rust.txt`. These are scratch diagnostic checkpoints, not additions
to the frozen acceptance suite.

- Interrupt-only state: IME=1, IF=IE=01, divider/LCD phase=0, NOP at vector
  `0040`. One step ends at PC=`0041`, SP=`fffc`, IME=0, IF=0 in both. C advances
  4 T-cycles; Rust advances 24. The independent expectation is five M-cycles
  for service plus one M-cycle for NOP: 24 T-cycles. C omits the service cost.
- EI sequence `fb 00 00` with pending IF=IE=01 and initial IME=0: Rust's next
  PCs are `0101,0102,0041`, IME=`0,1,0`; C's are `0101,0041,0042`,
  IME=`1,0,0`. This isolates C's immediate enable versus Rust's required
  following-instruction delay.
- Timer enable sequence `e0 07 3e 00 00`, A=05, initial DIV=`8ad8`, TAC=00,
  TIMA=00, coarse timer counter=0: both finish the write at DIV=`8ae4`.
  At DIV=`8aec`, C has incremented TIMA to 01, while Rust correctly retains 00
  until divider bit 3 falls at `8af0`. This explains the first `gb-timing`
  counter difference without defending its later read timing.
- Isolated `LDH A,(TIMA)` with DIV=`8d54`, TIMA=00, TAC=05 and C coarse phase=12
  reproduces C A=00 versus Rust A=01; both finish at DIV=`8d60`, TIMA=01.
  This last observation is a strobe diagnostic, not an assertion that Rust's
  sample is hardware-correct. The bounded loop below disproves the current
  read/write combination.

Seven reduced IRQ/EI/divider-edge checkpoints match independent expectations.
The frozen C Mooneye run was also rerun: **7/25 pass**, including failure of
`intr_timing`, while Rust's current run remains **23/25**, including its pass
of `intr_timing`. No timeout was observed. The primary interrupt expectation is
[Pan Docs at the pinned documentation revision](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Interrupts.md):
delayed EI and five service M-cycles. Divider-driven timer edges are described
in the same revision's
[timer circuit description](https://github.com/gbdev/pandocs/blob/abeda621759a8e2b322b368eacf4d31ec48eb4df/src/Timer_Obscure_Behaviour.md).

### Genuine `gb-timing` synchronization regression

The original fixture's serial output is `instr_timing\n\n` with no `Passed`
within 600 frames. Frozen C finishes with `Passed`. Thus this is a functional
required-test failure, not merely different per-frame hashes.

The pinned independent source is Blargg's
[timer synchronization routine](https://github.com/retrio/gb-test-roms/blob/c240dd7d700e5c0b00a7bbba52b53e4ee67b5f15/instr_timing/source/common/timer.s).
Its `start_timer` loop must exit within four iterations:

```text
0100: af       XOR A
0101: e0 05    LDH (TIMA),A
0103: f0 05    LDH A,(TIMA)
0105: b7       OR A
0106: 20 f8    JR NZ,0100
0108:          exit
```

With TAC=05, TIMA=00 and initial divider phases 0/4/8/12, run at most 20
instructions (four five-instruction iterations). C exits after 10/15/20/5
instructions respectively. **Rust fails all four cases**, returning to PC0100
after instruction 20 with nonzero read samples. This reproduces the real-ROM
hang in eight bytes, without a cartridge boot or a long fixture run.

The current bus code clocks a timer-register write through three T-cycles of
the final M-cycle before mutation and one afterward. `LDH (TIMA),A` therefore
writes at instruction T11. The following timer read advances all four cycles
of its data M-cycle before sampling, at instruction T12. The interval between
the write and read is **13 T-cycles**, whereas the author's loop needs its
three-M-cycle (12 T-cycle) observation window. A taken loop consumes 44
T-cycles, visiting the same four modulo-16 phase classes. At initial phases
0/4/8/12, the write occurs at residues 15/3/7/11; the next falling edge is
1/13/9/5 cycles away. All are within the current 13-cycle sample interval,
so every read sees an increment and synchronization cannot finish.

The bounded cause is inconsistent timer write/read strobes, not the use of
divider edges itself. A fix must independently establish the actual IO sample
phase and apply it consistently; moving an edge solely to satisfy this loop
is insufficient. Existing rapid-TAC-toggle, DIV-write, overflow/reload and
interrupt tests must stay active. No counterfactual timing fix was applied to
the scratch or production core in this card.

### Proposed next single card: G2b, timer IO strobe alignment

**Ready to select; not implemented by G2a.** Limit production edits to timer IO
read/write scheduling and its catch-up helpers in
`supren/crates/supren-gb/src/core.rs`; add focused ordinary Rust regression tests
for the four synchronization phases and independently established IO strobes.
Keep C/vendor sources, ROM membership, expected native outputs, acceptance
logic, CPU instruction algorithms, LCD/APU behavior and storage unchanged.
Do not combine this with the separate parallel-vector performance change.

Required evidence: all four reduced loops exit within four iterations,
`gb-timing` emits `Passed` within its existing 600-frame limit, timer/interrupt
Mooneye cases retain their passes, both profiles compile/test, and opcode-vector
register/memory/bus/cycle coverage remains intact. Preserve separate reports
for any remaining frozen differences; the three demonstrated interrupt-origin
cases must not be repaired by deleting the correct service cost or EI delay.
The two documented HALT failures remain open for a later LCD-only card.

G2a is complete as a **diagnosis**, including explicitly bounded compounded LCD
phase uncertainty and Windows newline limitations. G2 is not green, the full
current-edition vector gate has not been repeated, no correction ledger exists,
and neither idiomatic cleanup nor firmware integration is ready. This report
does not bless any current trace as a replacement expected result.

## Later implementation status

The subsequent goal continuation implemented G2b's timer-read alignment and a
separate instruction-test performance correction. See
[G2b implementation evidence](gb-g2b-timer-strobes.md) and
[SM83 performance evidence](gb-sm83-performance.md) for current results.
`gb-timing` now emits `Passed`; the full current-edition vector gate passes in
both profiles. The earlier parallelization proposal missed the dominant cost:
1,000 HALT vectors each clocked `INT_FAST16_MAX` peripheral ticks. The test-only
instruction-boundary correction reduces measured full-suite execution from
about 81 minutes to about 2.2 seconds combined without changing any fixture,
comparison, or production HALT behavior. Prior sections remain the G2a record.
