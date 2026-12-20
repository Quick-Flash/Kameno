# kameno-math: accuracy and cost

`kameno-math` replaces `libm` (see `panic-free-progress.md`). The hardware-backed
functions (`sqrt`, `floor`, `ceil`, `trunc`, `round`, `abs`, `min`, `max`, `mul_add`) are
single FPU instructions. The approximations in `src/approx.rs` were chosen from three
candidate sets (our own Cody-Waite stubs and two C sets) by accuracy and estimated Cortex-M33
cycles; the losing versions are deleted. They were never committed, so the C sources the user pasted are the only copy.
A proper on-device timing comparison is still to do.

## How to run

```sh
# accuracy table (max abs error, rms, ulps) against libm's f64 as ground truth
cargo test -p kameno-math accuracy_report -- --nocapture
```

Limits for every row are pinned in `accuracy_is_within_the_documented_limits`. To compare a
new implementation, write it, add one `("name", &func)` entry to `report()` in
`src/accuracy.rs`.

## What is in use

| Function | Max abs error | Est. M33 cycles | Notes |
| --- | --- | --- | --- |
| `sin`, `cos` | 7.7e-7 on [-pi, pi]; 7.3e-6 at 100 rad | 30-42 | error grows with `abs(x)`: `rad * 2/pi` is done in `f32` |
| `sincos` | same | 47-54 | one reduction for both values |
| `sin_fast`, `cos_fast` | 6e-8, 9e-8 | 25-30 | only valid on [-pi/4, pi/4] |
| `atan2` | 4.8e-7 | 80-116 | `atan2(0, x)` is about 3e-7, not 0; `atan2(-0.0, -1.0)` is +pi |
| `acos`, `asin` | 6.8e-5 | 47-55 | input is clamped, so 1.000001 is not NaN |
| `exp`, `exp2` | 9.6e-6 relative | 45-56 | `exp2(x)` is `exp(x ln 2)` |

libm itself is 3e-8 (sin/cos), 2.4e-7 (atan2), 1.2e-7 relative (exp). The games use `floor`,
`sin`, `cos`, `sqrt`, `ceil`, `trunc`, `round`, `atan2` and `exp2` (audio pitch).

## How the cycles were estimated

From the ARM disassembly of each function (a one-off script, since removed), with
per-instruction costs from the Cortex-M33 manual. These are estimates, not measurements:
`vmla`/`vfma` 3, `vdiv`/`vsqrt` 14, other FPU ops 1, `vldr` 1-2, taken branch 1-3,
`push`/`pop` 1 + register count; the range is the cheapest to dearest path. Flash wait
states and the cache are not modelled. Cycles run about 1.5-2x the instruction count, and
the 3-cycle `vmla`/`vfma` chains dominate. None of the functions calls a libcall.

## Why these and not the others

- **`sin`/`cos`:** the C set's polynomial costs 31-42 cycles. Our own stub (three-part pi
  reduction plus a degree-11 polynomial) was 52-68 cycles for 1.6e-7 error instead of 7.7e-7
  (and 1.7e-7 instead of 7.3e-6 at 100 rad). The games do not need that accuracy.
- **`atan2`:** the stub was 25x less accurate (1.2e-5) and no faster.
- **`acos`/`asin`:** the two C sets share constants and differ by about 2 instructions; ours
  adds a clamp so values that drift just past 1 do not become NaN.
- **`exp2`:** 45-56 cycles against 72-82 for the stub, at 9e-6 instead of 8e-7 relative.
  That is under 0.02 cents on a note frequency.
- **Dropped as unused:** `tan`, `log`, `pow`, `atan` (re-port from the C sources if needed).

## Open question

Nothing here is timed on the RP2350. The 3-cycle `vmla`/`vfma` figure drives the ranking, so
one timing loop on the board would confirm it.
