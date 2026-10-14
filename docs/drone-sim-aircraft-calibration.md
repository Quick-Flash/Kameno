<!-- This Source Code Form is subject to the terms of the Mozilla Public
   License, v. 2.0. If a copy of the MPL was not distributed with this
   file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Aircraft preset calibration

The five named presets now use coefficients fitted to observable StickTime model
behavior, rather than approximate copies of its class parameters. This pass tunes
our existing physics; it adds no production force terms. Custom values, aircraft
selection, pilot rates, camera settings and saved-option compatibility are retained.

## Reference and reproducibility

Reference: StickTime commit
[`afe18820348bd1d4676244500baf5d796b758f40`](https://github.com/juricabi/sticktime/tree/afe18820348bd1d4676244500baf5d796b758f40).
Class parameters come from
[`src/sticktime.lua`](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/src/sticktime.lua);
force/flight trials use its
[`tools/tune_physics.py`](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/tools/tune_physics.py).
These are measurements of a reduced simulation reference, **not real-aircraft
measurements or a complete runtime Lua replay**. Upstream describes its own
per-prop fitting in
[`docs/flight-model.md`](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/docs/flight-model.md).
We have not independently validated that detailed reference or its real-world accuracy.

Download those two pinned source files, then reproduce the reference numbers:

```sh
python docs/drone-sim-calibration-targets.py /path/to/sticktime.lua /path/to/tune_physics.py
```

The generator imports the supplied upstream checker and reads its supplied class
table. It does not fetch or execute an unpinned remote script automatically.
Its output was checked against all five target sets in the Rust harness.

The host harness in
`supren/crates/games/src/drone_sim/physics/calibration.rs` calls the actual private
`Drone::step`, including RPM, inflow, drag, orientation and angular response.
It supplies an empty world and recenters position between steps while preserving
velocity and internal state, so ground/map contacts cannot contaminate the fit.
The normal regression checks flight behavior. Explicit report/fit commands:

```sh
cargo test -p supren-games calibrated_presets_track_reference_flight_envelope
cargo test -p supren-games drone_calibration_report -- --ignored --nocapture
cargo test -p supren-games drone_calibration_fit -- --ignored --nocapture
```

The last command runs a numerical search and can take several minutes; it prints
candidate tunings without modifying presets. It starts from the current presets,
so rerunning after calibration need not recreate identical coefficients. Several
parameter combinations can fit the same trials. The report always measures the
coefficients actually selected by `DroneOptions::tuning`.

## Conditions and fitting

- Stock class power, **Medium Grip**, standard density, no wind, wash, battery,
  contacts or ground effect. Medium is the game's default; the upstream published
  fitting/slide baseline uses Low Grip, so those slide tables are not our targets.
- Supren retains gravity 9.81 m/s² and density 1.23 kg/m³. The reference uses
  gravity 10.78 m/s². Effective power matches initial net full-throttle acceleration;
  throttle curve/idle match hover stick. Power numbers are consequently not literal
  copies of its thrust-to-weight table.
- Fit climb after 8 seconds, upright idle fall after 10 seconds, and forward
  flight after 14 seconds, initially moving forward at 25 m/s. Forward attitude is
  the upstream checker's best sampled angle with vertical velocity above -0.3 m/s
  (2.5° search increments); this is a benchmark pose, not proof of maximum speed.
- Fit hover sideways slides from 15 to 7.5 and 6 to 3 m/s, altitude held; include
  a full-throttle 15 m/s slide to constrain RPM-dependent drag. Fit net upward
  acceleration at hover trim while moving sideways at 6 and 15 m/s.
- Include half/three-quarter throttle climbs and half-throttle static acceleration
  in the joint fit. Pitch speed, inflow curve, unloading and frame/rotor drag are
  fitted together, rather than independently matching a single terminal speed.
- Match normalized 63.2% roll/yaw and hover-to-full static-thrust step response.
  The reference's stock 50 ms frame uses 10 ms substeps; Supren uses 8.333 ms.
  Threshold crossing is interpolated. A reference motor lag of 6 ms requires
  roughly 12.4–13.3 ms in our RPM lag to match its approximately 10.30 ms thrust
  response. This is a discrete step match, not equality of the full response curves
  or all possible presentation schedules.
- Finally match settled zero-throttle deceleration at the reference punch-out
  speed using our existing prop-brake coefficient. This samples force after RPM
  settles; it does not assert an identical entire punch-out/cut trajectory.

Reference flight/slide integration uses the helper's 12.5 ms step; flips use its
10 ms step. Our tests use 120 Hz throughout. Those timestep differences and
Python double versus Rust f32 arithmetic are retained and documented rather than
hidden by copying the reference integrator into our simulation.

## Main results

Each speed cell is **initial preset → calibrated preset / reference**, in m/s.
Initial values were measured before this calibration pass with the same harness.

| Aircraft | Full-throttle climb | Upright idle fall | Forward flight | Forward pitch |
| --- | --- | --- | --- | --- |
| Racer 5 | 43.84 → 33.78 / 34.41 | 16.38 → 17.57 / 17.59 | 49.97 → 39.28 / 39.12 | 72.5° |
| Freestyle 5 | 46.27 → 35.26 / 35.55 | 19.30 → 22.72 / 22.70 | 51.93 → 41.08 / 40.66 | 65° |
| Toothpick 3 | 31.54 → 22.25 / 22.73 | 14.65 → 15.44 / 15.38 | 36.18 → 26.73 / 26.27 | 70° |
| Whoop 65 | 12.72 → 11.43 / 11.60 | 10.12 → 11.09 / 11.09 | 16.37 → 14.68 / 14.22 | 70° |
| Whoop 75 | 23.21 → 20.01 / 21.30 | 14.16 → 19.12 / 19.13 | 25.46 → 23.96 / 21.68 | 67.5° |

The first four classes are within 3.2% on climb/forward speeds. All five idle-fall
results are within 0.4%. Hover trim matches within 0.001 stick fraction; actual
matched trims are 32.80%, 30.55%, 37.04%, 42.38% and 29.90% respectively.
Vertical drift at the forward poses differs by at most 0.031 m/s, including the
reference Freestyle's substantial +1.54 m/s climb at its chosen pose.

Each slide cell is **calibrated / reference**, seconds until speed halves.

| Aircraft | Hover slide, 15 m/s | Hover slide, 6 m/s | Full-throttle slide, 15 m/s |
| --- | --- | --- | --- |
| Racer 5 | 2.837 / 2.870 | 4.907 / 4.590 | 1.816 / 1.947 |
| Freestyle 5 | 3.944 / 3.968 | 6.759 / 6.341 | 2.576 / 2.766 |
| Toothpick 3 | 2.416 / 2.408 | 3.994 / 3.732 | 1.630 / 1.783 |
| Whoop 65 | 0.645 / 0.636 | 1.089 / 1.072 | 0.531 / 0.548 |
| Whoop 75 | 0.419 / 0.431 | 0.733 / 0.664 | 0.328 / 0.349 |

Hover 15 m/s slides differ by at most 2.8%; the 6 m/s slides by at most 10.5%;
full-throttle slides by at most 8.6%. Two hover lift samples match within 0.5%.
Roll/yaw/motor 63.2% response times match within 0.2 ms. Settled punch-out-speed
cut deceleration matches within 0.5%. Regression limits allow modest room beyond
the current measurements and explicitly use a wider speed bound for Whoop 75.

## Held-out trials and remaining model differences

Sideways braking at unused speeds checks the fitted drag shape: at 10 m/s errors
are below 2%; at 30 m/s Whoop 75 is +13.7%, others within 7.4%. Untuned 60%
throttle climb is within 1.7% for the three larger open-prop classes, -5.7% for
Whoop 65 and -10.3% for Whoop 75. Static half-throttle acceleration still differs
by up to 17.1%, despite being part of the fit; matching hover and endpoints does
not make our quadratic throttle curve identical to their power curve.

Whoop 75 is the clearest structural limit: climb is -6.1%, forward speed +10.5%,
and 75% throttle climb -10.2%. Its reference includes strong frame lift and a
different axial-force curve. Our current monotone axial law and positive edgewise
lift could not fit climb and high-pitch forward flight simultaneously. The selected
values are an explicit compromise. Their frame-lift term is a candidate for later
investigation, not an effect added by this calibration or a proven sole cause.

Hover-trim descending force also differs. Net upward acceleration while sinking
at 2 m/s / 6 m/s, **calibrated / reference**, in m/s²:

| Aircraft | Sink 2 m/s | Sink 6 m/s |
| --- | --- | --- |
| Racer 5 | 1.34 / 2.88 | 4.48 / 5.16 |
| Freestyle 5 | 1.43 / 2.29 | 4.65 / 4.85 |
| Toothpick 3 | 2.00 / 3.59 | 6.58 / 7.99 |
| Whoop 65 | 2.45 / 2.65 | 9.10 / 6.66 |
| Whoop 75 | 1.74 / 2.52 | 5.84 / 4.38 |

Our native axial trial settles RPM at the prescribed sink speed before measuring.
StickTime's helper holds the supplied collective thrust. These results expose the
different cushioning/loading laws; they do not validate stalled descent. Matching
idle terminal fall does not establish matched powered descent.

For a 667°/s demanded full roll, released after one revolution and followed by
0.3 seconds centered, height changes are **calibrated / reference**, metres:

| Aircraft | At hover throttle | At full throttle |
| --- | --- | --- |
| Racer 5 | -2.69 / -2.06 | +0.30 / -0.60 |
| Freestyle 5 | -2.75 / -2.35 | -0.26 / -0.79 |
| Toothpick 3 | -2.57 / -2.18 | -0.42 / -0.69 |
| Whoop 65 | -2.45 / -2.44 | -1.50 / -2.09 |
| Whoop 75 | -2.51 / -2.32 | -1.11 / -1.18 |

This is deliberately a held-out trial. StickTime's helper includes motor authority
and airmode collective mixing; our rate lag and collective remain separate.
Matched rate response therefore does not reproduce yaw-induced collective changes
or full-throttle flip thrust loss. Differences in gravity, descent law and timestep
also contribute. At 75% throttle/45° pitch the forward speeds differ by up to
12.1%; Freestyle vertical speed is 8.38 versus 10.74 m/s. Settled cut braking at
10 m/s remains 1.6–14.5% weaker than the reference despite matching the high-speed
cut sample. These gaps should guide subsequent physics work instead of more blind
coefficient tuning.

## Validation and next evidence

The flight-envelope regression checks all five actual presets, including hover,
climb/fall/forward drift, slides, mid-throttle climb, lift, angular/motor response,
settled cut braking and held-out sideways force. Existing settings tests cover
preserved Custom values, pilot settings, canceled selection and legacy payloads.
The fit and verbose report remain opt-in host tests and add no firmware optimizer.

Validation passed: 97 drone tests (6 opt-in tests ignored), the explicit calibration
report, `cargo xtask fmt`, `cargo xtask clippy`, `cargo xtask check-licenses` and
`cargo xtask no-panic`. Shipping proves 3386 annotated functions and diagnostics
3404, both with zero failing annotated functions. This is the repository's scoped
panic-policy proof, not a claim that every firmware function is panic-free.
The reference generator reproduced all five recorded target sets. Modified and
new files use LF; `git diff --check` passes.

On-device course flight and feel are still required. This pass does not measure
CPU cost, alter rendering, add mixer/stall/frame-lift effects, change collision
clearance or flash a device. The larger open-prop classes now have a much closer
reference envelope; the documented residuals provide concrete targets for deciding
which additional physics, if any, earns its cost.
