<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# SM83 instruction-test performance

Status: corrected independently of the G2b timer fix. All 500,000 pinned cases
and every existing assertion remain active. Production HALT scheduling is
unchanged by this test-only correction.

## Measured cause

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

## Instruction boundary and preserved coverage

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

## Current complete-run evidence

With the same compiler/cache as the G2a/G2b records:

```powershell
$env:CARGO_PROFILE_TEST_OPT_LEVEL = '3'
$env:CARGO_PROFILE_TEST_DEBUG_ASSERTIONS = 'true'
python -B tools/emulators/sm83.py test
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
