<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Supren Drone Sim vs StickTime

Source review, 2026-10-14. Supren snapshot: `370495e8f2742fd66bb431452c528f3f7faa3345`.
StickTime snapshot: [`afe18820348bd1d4676244500baf5d796b758f40`](https://github.com/juricabi/sticktime/tree/afe18820348bd1d4676244500baf5d796b758f40).

This compares implementation, configuration, menus, training, worlds and rendering.
It includes no side-by-side flying, screenshots or fresh hardware measurements.
**Implemented** means found in source; **reported** means upstream documentation;
**inference** means an assessment based on those facts. Missing capabilities mean
absent from the reviewed Supren simulator, not impossible in the wider firmware.

## Assessment

Supren already has a substantial exploration and racing simulator: polygonal
worlds, solid scenery, moving geometry, connected Journey stages, cross-world
courses, configurable physics and persistent lap records. StickTime has a broader
practice loop: quad classes, Actual rates, assisted flight, environmental effects,
AI competition, freestyle scoring, Gate Rush, recovery mechanics and richer
feedback. Its animated menus show the selected environment before flight.

The largest opportunity is to make Supren easier to configure, understand and
practice with while preserving Journey's distinctive geography. More features
or a higher physics frequency do not establish better flight feel. Both models
are simplified; calibration and response curves matter more.

## Evidence and scope

Local references below point to the reviewed implementation. Upstream references
are pinned to keep this comparison reproducible.

| Evidence | Reviewed responsibilities |
| --- | --- |
| [Physics](../supren/crates/games/src/drone_sim/physics.rs) | `Drone::step`, `prop_force`, `fade`, `rate`, physics tests |
| [Options](../supren/crates/games/src/drone_sim/options.rs) | Defaults, parameter units/ranges, per-axis rates |
| [Integration](../supren/crates/games/src/drone_sim/mod.rs) | Pages, inputs, wall-time catch-up, race updates, portals |
| [Menus](../supren/crates/games/src/drone_sim/menu.rs) | Pickers, settings, HUD, lap banners and records |
| [Collision](../supren/crates/games/src/drone_sim/collide.rs), [movers](../supren/crates/games/src/drone_sim/movers.rs) | Static contacts and moving-world interactions |
| [Race](../supren/crates/games/src/drone_sim/race.rs), [records](../supren/crates/games/src/drone_sim/records.rs) | Crossing, timing, laps/sprints, persistence |
| [World registry](../supren/crates/games/src/drone_sim/worlds/mod.rs), [asset guide](../assets/drone_city/README.md), [network](drone-world-network.md) | Content, authoring and Journey structure |
| [Renderer](../supren/crates/games/src/drone_sim/renderer.rs), [depth](../supren/crates/games/src/drone_sim/depth.rs), [parallel raster](../supren/crates/games/src/drone_sim/parallel.rs), [display](../supren/src/tasks/display.rs) | Cameras, clipping, rendering and benchmark instrumentation |
| [QA](../supren/crates/games/src/drone_sim/qa.rs) | Connectivity, gate clearance, movers and rendering budgets |
| [StickTime source](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/src/sticktime.lua) | `QP`, `physics`, `hit`, `respawn`, `orbitCamera`, `applySettings`, `drawMenu`, `run`, modes/UI |
| [StickTime model notes](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/docs/flight-model.md) | Equations, calibration claims and limitations |
| [StickTime README](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/README.md) | Distribution, variants, emulator and reported firmware performance |

## Graphics: cost, appearance and what to adopt

**Recommendation: investigate StickTime's presentation techniques, retain our
polygon/depth renderer.** Their face shading, selective outlines, atmospheric
background and distance simplification can be explored independently of their
visibility algorithm. Replacing our renderer with theirs is a much larger bet
with poor fit for Journey geometry.

### What the pipelines actually do

Supren transforms chunk vertices, clips and projects faces, stores visible
triangles/convex quads, then draws covered scanline spans. Each covered pixel
advances interpolated reciprocal depth, reads the stored depth and compares it;
a nearer pixel updates depth and RGB565 color. There is no per-pixel division,
lighting or texture lookup. Strip masks restrict which polygons are considered
for each band. Both cores can participate in preparation/raster work. Sources:
local `Part`, `draw_band`, `rasterize`, `shade_depth`, `Depth` and parallel module.

StickTime collects higher-level objects such as boxes, trees and gates. It draws
far-to-near, using prior-frame order to accelerate an insertion sort. Overlapping
pairs involving structures get separating-plane constraints and a topological
sort. Faces become filled triangles through EdgeTX's native drawing API, with
outlines added selectively. Narrow bars/hoop segments can use ruled lines, and
distant objects simplify. Lua does geometry and ordering; the firmware does the
pixel filling. This is not a Lua loop over every filled pixel. Source: upstream
`collectObjects`, `depthOrder`, `sortWithStructures`, `face` and bar/gate drawing.

The important limitation is explicit in the upstream track data: **boxes must
not intersect**, because ordering relies on separating planes. Intersecting bounds
and cyclic ordering have heuristic fallbacks. It is not a general replacement
for depth-tested arbitrary terrain, caves, intersecting mesh faces and movers.
Supren's visibility works at individual pixels without imposing that object order.

### Cost model at our resolution

The following are algorithmic counts, not CPU timings. Let A be screen area,
P the total number of polygon-covered pixels processed (including hidden pixels),
Q the number passing depth, N visible objects and B visible structures.

| Cost | Supren | StickTime-style painter renderer |
| --- | --- | --- |
| Visibility work | Approximately O(P) depth work plus vertex/face processing | Coherent insertion sort is often cheap; worst O(N?). Structure pair checks O(B*N), then graph ordering |
| Pixel filling | Depth read/compare for every covered pixel; depth/color write when nearer | Color writes for filled pixels, including overwritten hidden surfaces; no pixel depth read/write |
| Extra visibility scratch | 240*32*2 = **15,360 bytes** depth scratch, reused across strips; polygon/vertex scratch additional | Object bounds, sorting and graph arrays; size depends on content, so total RAM saving is not established |
| Frame clearing | Background color writes plus 76,800 depth clears | Background color fill, no depth clear; horizon layering has some redraw |
| Large flat wall | Span fill plus depth work | Native flat fill plus optional edge lines |
| Many overlapping structures | Pixel depth cost grows with coverage | Pair/graph work grows, and painter order still overwrites hidden geometry |
| More complex terrain/caves | More faces/spans, but same visibility mechanism | Must split/redesign objects or accept ordering limitations |

At 240 x 320, A = 76,800. Supren clears **153,600 depth bytes per full frame**
but only retains one 32-row depth strip; a hypothetical full-screen depth buffer
would be 153,600 bytes and is not what we allocate.

A simplified memory-access count for our raster path is `4*A + 2*P + 4*Q` bytes:
background/depth clears, depth reads, and successful depth/color writes. This
excludes geometry reads, instruction fetch, counters, DMA and other overhead.
For P=Q=A it is 768,000 bytes of logical writes/reads per frame, about 23.0 MB/s
at 30 FPS. A painter path doing one background fill and one full-screen geometry
layer would write `2*A + 2*P` = 307,200 bytes, about 9.2 MB/s. Those are illustrative
coverage assumptions, **not a speedup estimate**: cache, SRAM, pixel loops,
ordering and overdraw can dominate differently. Painter sorting does not eliminate
hidden pixel fill; likewise our depth test still processes covered hidden pixels.

Both paths still transmit 153,600 RGB565 display bytes for a full-screen refresh:
4.61 MB/s at 30 FPS before bus overhead. Changing visibility cannot remove that
floor. StickTime's EdgeTX/LVGL drawing-call overhead is also not a cost we inherit
when adopting the visual technique in our native renderer.

### Where the look comes from

Both are flat-filled, untextured polygon renderers. StickTime's different look
mostly comes from deliberately chosen geometry and colors rather than a more
advanced surface shader. Its structure palette gives top/X/Z faces different
brightness (multipliers 1.2/0.92/0.72), adds contrasting outlines on sufficiently
large faces, and fades distance colors through precomputed ramps. Mountains are
background triangles at infinity: they rotate with the camera but do not move
with position. Horizon haze bands add atmospheric depth. Gate bars get specialized
representations that stay recognizable at distance. Sources: upstream palette
initialization, `face`, `drawGround`, mountains and gate drawing.

Supren uses authored polygon colors; our converter averages corner colors into
flat face colors. We already have sky/sun/cloud and fog mechanisms, with tint
computed per polygon rather than per pixel. We do not need a new rasterizer to
get stronger face contrast, a cleaner palette or more readable gates. Evidence:
converter color handling and renderer `fog_color`/background/scene preparation.

| Technique to investigate | Expected appearance | Incremental cost and suitability |
| --- | --- | --- |
| Better face shading/palette in assets | Walls/roofs separate more clearly | Bake colors at export: no extra per-pixel work; best first experiment |
| Selective outlines on gates/key structures | Strong silhouettes and openings | Extra line pixels/edge setup. Keep depth-correct; drawing all edges on top would reveal hidden objects. Avoid outlining every terrain face |
| Distant gate simplification | Less clutter, stable distant targets | Can reduce polygons/spans, but verify distant visibility and transitions |
| Horizon haze and distant backdrop | More atmospheric open worlds | Extra background work, not geometry lighting. Useful outdoors; fake mountains inappropriate for near Journey terrain |
| Face-distance color ramps | Better separation near/far | Per-face lookup/color calculation; retain current fog semantics and avoid double fog |
| Painter visibility instead of depth | Similar flat shading, less pixel depth work | Significant content/order constraints. Consider only an isolated simple scene experiment after measuring a real bottleneck |

The appearance descriptions are inferred from drawing code. Screenshots at equal
resolution/FOV are still needed to judge the result. A good initial A/B would
change palette/face contrast and gate emphasis in one existing world, keeping
camera and geometry identical, then compare captures and benchmark logs. That
would isolate visual improvements from a wholesale rendering rewrite.

## Physics: numerical comparison of the actual force laws

The earlier feature table is insufficient to compare flight. The following
results evaluate the reviewed equations with **Supren defaults** and StickTime's
**Freestyle 5-inch** parameters. They are reproducible using
[the scalar comparison script](drone-sim-force-comparison.py):

```sh
python docs/drone-sim-force-comparison.py /path/to/sticktime.lua
```

Use `src/sticktime.lua` from the pinned upstream revision. The script reads its
class parameters and records Supren's reviewed constants. It does not download
anything. It is a diagnostic equation transcription, **not** execution of either
full simulator, a trajectory replay or a hardware benchmark. Python double
precision also differs from firmware f32.

Assumptions: fixed level attitude, settled collective, open air, no surface
proximity, wind, prop wash or battery. No rotational/mixer transients. Terminal
climb/fall solve zero net axial acceleration; sideways slide integrates only the
scalar braking law while holding altitude/attitude and still-air hover throttle.
StickTime Grip is varied explicitly.

| Calculated case | Supren | StickTime Freestyle |
| --- | --- | --- |
| Still-air hover stick | 26.86% | 30.55% |
| Initial full-throttle net upward acceleration, already spooled | 64.07 m/s? | 63.39 m/s? |
| Level full-throttle terminal climb | 39.85 m/s | 35.55 m/s |
| Level idle terminal fall magnitude | **9.91 m/s** | **22.71 m/s** |
| Upward net acceleration at 6 m/s sideways, own still-air hover trim | 0 | 2.18 m/s? |
| Upward net acceleration at 15 m/s sideways, same trim | 0 | 4.53 m/s? |
| Side braking at 15 m/s | 4.52 m/s? | Low 2.47; Medium 3.22; High 4.33 m/s? |
| Side slide from 15 to 7.5 m/s | 3.320 s | Low 5.579; Medium 3.974; High 2.783 s |

### Interpretation and priorities

**Full power starts similarly, but the fall is radically different.** Supren's
idle fall here is about 36 km/h versus StickTime's 82 km/h. Our descent force
includes a quadratic prop-disc term even with very little collective thrust,
plus frame drag; StickTime's descent cushion eventually stalls toward a lower
thrust multiplier. That can make our upright throttle-cut descent much more
cushioned. It is not yet grounds to remove the term: verify with matched upright
fall and punch-out/cut traces, including Liftoff or real-quad reference evidence.
Inverted falls and rotating maneuvers are different cases.

**StickTime develops lift while sliding; ours does not.** At 15 m/s, its trim
thrust gains roughly 42%, producing 4.53 m/s? upward acceleration before altitude
changes feed back through inflow. Our lateral velocity changes drag but not axial
thrust. This should affect sweeping turns, throttle management and transitions
from hover to fast movement. Matching a drag coefficient cannot fix that missing
lift mechanism.

**Our side braking is stronger at high speed than their default Medium Grip,
but the curves differ.** Our braking is quadratic and throttle-independent;
StickTime adds a throttle-dependent linear rotor term to face-weighted quadratic
drag. Matching one slide half-time will not match the entire speed/throttle range.
At 6 m/s their Medium braking is about 0.78 m/s? versus our 0.72; at 15 m/s ours
is about 40% stronger. This is a curve-shape difference, not simply ?more grip.?

**Climb equilibrium diverges despite similar initial full-power acceleration.**
Our RPM unloading, inflow fade and prop-braking formulation differ from their
fitted thrust loss. Compare velocity over time after a punch, not just maximum
thrust or pitch-speed setting.

**Rotation has a separate gap the scalar results cannot show.** We instantly
apply demanded angular rates; they lag body rates and modulate collective during
flip initiation. Their collective lag uses `h/(tau+h)` on thrust; ours uses
`min(h/tau,1)` on RPM. Neither setting nor time constant is directly equivalent.
For example, our discrete 30 ms RPM lag reaches about 62% of a step after three
8.33 ms steps; squared RPM produces a different thrust transient. Their variable
substeps satisfy `n=floor(dt*80)+1`, `h=dt/n`: ?80 Hz? is a maximum step-size
strategy, not a fixed 12.5 ms timestep. At a 50 ms frame they use five 10 ms steps.

Recommended physics work order:

1. Validate upright idle fall, punch-out/cut and descent catch against a named
   reference. This is the largest numerical discrepancy found so far.
2. Compare rate-step/flip response with matched stick curves and camera. Record
   attitude and altitude; otherwise camera prediction can mask physical response.
3. Compare sideways acceleration/braking at several speeds and throttle levels;
   decide whether translational lift and a rotor-drag term improve reference fit.
4. Evaluate pitched forward flight/frame lift and roof proximity separately.
5. Keep wind, prop wash, battery and crash theatrics disabled until the base quad
   is calibrated. Additional effects do not repair an incorrect base force law.

No model is declared the winner. These numbers identify concrete differences to
measure, rather than treating either reference simulation or a feature list as
physical truth.

## Platform

| Area | Supren | StickTime | Implication |
| --- | --- | --- | --- |
| Runtime | Native Rust/Embassy on RP2350; 240 x 320 TFT | EdgeTX Lua; color, B&W and Lite builds | Compare named hardware and variants, not languages alone |
| Distribution | Integrated into Supren firmware | SD-card tool for existing EdgeTX radios | StickTime reaches more existing radio owners |
| Desktop access | Host tests/QA; no equivalent playable browser frontend found in reviewed sim | Browser runs Lua implementation; USB joystick input | Easier trial, sharing and input experiments |
| Graphics | Filled polygons, depth buffer, strip output, raster helper | Filled color 3D or B&W wireframe | Different costs; visual winner needs captures |
| Content | 21 registered world entries, including 14 Journey stages | Eight tracks | Worlds and tracks are different units, not a quality ranking |

Lite is not feature-equivalent: upstream documents no AI or custom rates.
Browser motor synthesis and music should not be attributed to the radio build.
Unless specified, the detailed comparison below uses the full color source.

## Physics and control response

### Timing

Supren uses four 1/120-second physics steps per 30 Hz simulation update.
`tick(now_ms)` derives its target update index from elapsed wall time and catches
up, capped at four updates. It is **not** one update per rendered frame, despite
the physics module's opening comment. A longer stall skips older simulation time:
the clock advances without integrating the entire missing interval. Race timing
and motion across stalls need explicit measurement.

StickTime passes a smoothed elapsed interval to physics, bounds simulation time
near its coarse 10 ms radio clock, and caps an observed interval at 100 ms. Its
model bounds substep duration below 1/80 second using `floor(dt*80)+1` steps. `fpvCamera` predicts the displayed pose
for expected display delay; this does not change physical state. Neither sim
recovers historical input merely by subdividing a delayed update.

Supren rotates its body axes directly at the stick's requested rates. It has no
rate-state lag, rotational inertia or PID simulation; motor lag affects collective
RPM. StickTime carries lagged body rates and a reduced airmode mixer correction
that changes thrust during flips. It still omits its detailed reference model's
full PID overshoot and saturation behavior. These are meaningful response
differences, not proof of real-quad accuracy. Evidence: local physics/integration
and upstream `run`, `physics`, `fpvCamera` and model notes.

### Defaults and units

| Parameter | Supren default | StickTime Freestyle 5-inch |
| --- | --- | --- |
| Gravity | 9.81 m/s? | 10.78 m/s?, intentionally about 1.1 g |
| Power | 7.5 thrust-to-weight | 6.88 stock power |
| Idle | 0.002 fraction of maximum static thrust | 0.026 class idle fraction |
| Throttle curve | `0.3*t + 0.7*t?`, then idle blend | Dead zone 0.075, exponent 1.5, steep-top blend 0.015 |
| Collective response | 30 ms RPM time constant | 6 ms thrust response parameter |
| Axial parameter | 55 m/s pitch speed; inflow curve -0.50; unloading 25% | Fitted `vp` 75.6 m/s with separate exponent/bend |
| Frame drag | XY 0.020, up 0.022; density scaling | Separate side/front/top coefficients, low-speed correction and frame lift |
| Camera | 20-degree tilt, 90-degree horizontal FOV | Separate upstream camera setup; match before flying |

Sources: `DroneOptions::default`/`tuning`, upstream `QP` and model notes. The
parameters are not interchangeable: lagging RPM and squaring it differs from
lagging thrust. Equal lag settings would not match transient response. StickTime's
fitted `vp` also cannot simply replace Supren's pitch speed.

A useful analytic baseline: away from surfaces, level and stationary, Supren's
rounded density is 1.23 kg/m?. Solving
`7.5*(1.23/1.225)*(0.002 + 0.998*(0.3*t + 0.7*t?)) = 1`
gives approximately **26.9% hover stick**. This is a calculated equilibrium,
not a flight measurement. StickTime reports about 31% for its freestyle class.
Match hover response before judging heaviness: the stock configurations differ.

### Aerodynamic coverage

| Effect | Supren | StickTime |
| --- | --- | --- |
| Climb inflow | RPM-dependent thrust fade and motor unloading | Fitted loss with throttle-dependent shape |
| Descent | Increased axial thrust plus slowed-prop quadratic fall drag | Fitted cushion and fast-descent stall behavior |
| Punch-out/cut | Windmilling braking when inflow outruns pitch speed | Different axial force model; compare traces |
| Sideways momentum | Quadratic frame drag, independent of throttle; shared XY coefficient | Face-weighted drag and optional thrust-dependent rotor drag via Grip |
| Translational lift | No explicit edgewise lift term | Class-dependent edgewise lift |
| Ground/roof effect | Contact support; no proximity thrust gain | Proximity thrust gain reduced by sideways speed |
| Frame lift/downforce | No explicit lift term | Flow-dependent frame lift |
| Wind/prop wash | No corresponding options or force terms found | Wind/gusts; optional wash loss and disturbance |
| Battery | No simulated pack state found | Optional capacity, sag, warnings, empty-pack recovery |

Inference: matching hover and climb will not match sideways slides, nose-down
flight, descent catches or roof proximity. Exposed coefficients provide flexibility
but cannot reproduce a force term absent from the equations.

Supren's defaults mention on-device tuning against Liftoff, but attach no measured
traces. StickTime reports fitting to a detailed per-prop model. Agreement with a
reference simulation is not independent validation against an actual quad.

### Contacts and recovery

Supren resolves a radius-0.3 m sphere against polygons, removes inward velocity,
allows wall sliding and roof landing, applies horizontal ground friction, and
clamps map edges/ceiling. Movers separately push the drone. Contacts do not
directly change attitude or prop thrust.

StickTime uses radius 0.15 m and contacts with gate frames, cylinders and boxes.
`hit` applies friction, can impart a tumble, and temporarily reduces thrust after
a prop strike. Turtle mode recovers an inverted grounded quad. Manual respawn
uses the last gate or a recent freestyle position; leaving the world can respawn.
The original Supren snapshot's A reset to home spawn or race start and restarted
the race; Back/Start returned to the main menu. The current implementation now
has a resumable pause screen with checkpoint respawn, restart, settings and exit;
see [UI and pause behavior](drone-sim-ui-previews.md). Collision/recovery physics
in this section still describes the original baseline.

Account for collision radius when comparing gaps: equal center trajectories do
not imply equal clearance.

## Rates and configuration

Supren implements Betaflight RC rate/super rate/expo independently for roll,
pitch and yaw, the above-2.0 RC-rate increment, a 1998 deg/s limit and 2% center
deadband. Existing tests check configurator-style values. StickTime uses Actual
rates: center sensitivity, maximum rate and expo, presets/custom, with roll/pitch
settings and separate yaw settings. Evidence: local `rate`/options and upstream
`applySettings`, rate presets and UI.

Equal maximum rate does not mean equal center or intermediate-stick response.
Compare signed curves at 0, 0.1, 0.25, 0.5, 0.75 and 1.0, including deadband.
If adding Actual rates, retain the old family and saved values explicitly.

Supren has 24 editable settings before Back, including aerodynamic coefficients.
StickTime packages much of the complexity into five classes and power, Grip,
wash and battery choices. Inference: Supren offers direct fine tuning; StickTime
provides more understandable starting points. Explained presets plus an advanced
page could improve onboarding without removing controls.

## Practice and feedback

| Capability | Supren | StickTime |
| --- | --- | --- |
| Free flight | Fly, exploration through portals | Practice/freestyle environments |
| Race | Local repeated laps; Journey laps/sprints | Practice timing and up to three AI competitors |
| Progress | Top-three laps and three-lap streaks; tenths precision; 40 keyed record slots | Track bests across modes, medals and results |
| Guidance | Course lines, next gate, lap/gate/time HUD; Journey destination/bearing | Next-gate guidance, FPV OSD, minimap, optional stick view |
| Feedback | Lap banner, rank/time delta, streak result | Position/results, trick/combo score, audio/haptics |
| Focused modes | No scored freestyle, Gate Rush or AI found | Trick chains and timed random-next-gate Gate Rush |
| Assistance | Acro | Acro and Angle |
| Retry | One-button full spawn/start reset | Pause/resume and contextual respawn |

Supren's streak records already support consistency practice and deserve more
prominence. Its Race is chiefly a time trial; clarify expectations before adding
opponents. Neither reviewed implementation establishes a recorded ghost/input
replay UI. The draft's claim of ?replay variety? was unsupported.

## Worlds and rendering

Supren's registry has seven non-Journey worlds and fourteen Journey stages.
Connected geography, attitude/velocity-preserving portals, trains/platforms and
a cycling reservoir support exploration beyond StickTime's separate tracks.
Journey courses give those environments a structured flight purpose.

StickTime focuses on compact training layouts and gate types: hoops, flags,
dive gates, race maneuvers and solid bando structures. Compare next-turn
readability, route learning and retries rather than world counts.

Supren uses depth buffering for polygon occlusion. StickTime uses separating-plane
and topological object ordering instead of per-pixel depth. Both need visual
checks of overlapping structures, near-plane cuts, fast rolls and gates behind
scenery. Native code and depth buffering do not establish cleaner images or
higher FPS. Evidence: local renderer/depth and upstream rendering implementation.

## Menus and animated map previews

The user's preferred StickTime presentation has a specific source counterpart:
`orbitCamera` circles the selected track. `render` uses it in the main menu and
settings entered from that menu. `drawMenu` puts choices and best-result context
beside the scene; portrait layouts reserve the top for 3D and bottom for controls.
This is an orbit preview, not an AI pilot flying the course.

Supren's main menu and pickers are text-button pages. Its benchmark already has a
deterministic orbit camera, but `rendering_world` enables scenes only for Fly,
Race and Benchmark. Preview work requires page-rendering/camera changes.

Proposed adaptation for 240 x 320:

1. Put a bounded orbit preview above a readable selection panel.
2. Show world, course, lap/sprint type and available best time together.
3. Keep navigation/confirmation in stable positions while the scene moves.
4. Separate preview camera/time from player physics and suppress flight HUD.
5. Measure the busiest Journey stage; reduce preview cadence or use a still view
   if navigation becomes sluggish.

This is a design proposal, not a screenshot-based usability result. Acceptance:
users identify/select a course more easily, text stays readable, navigation stays
responsive, and preview cost is measured on device.

## Performance and validation

Supren has a 48-second deterministic orbit benchmark logging frames, preparation
and raster times, triangle counts and dropped primitives. No fresh device run
was performed here. Source tests cover physics, collision, race, records and
Journey QA; connectivity tests alone do not prove enjoyable flight.

StickTime documents stock EdgeTX's 20 FPS scheduling ceiling and delayed color
presentation, plus an optional faster firmware patch. Its V12 results are upstream
measurements, not measurements from this review. Browser load estimates are
estimates. The repository describes headless mode/flight tests, draw-order checks,
allocator-aware memory tests and emulator screenshot automation; these were not
run here. Evidence: pinned README and its linked test/tool files.

Measure presented FPS, worst frame time, stick-to-screen latency, memory and
dropped work on named hardware. Record clocks, resolution, firmware, variant and
patch status. Compare the native experiences first, then equivalent scenes.

## Follow-up: yaw, mixer cost and Journey City

### Does yaw change collective in their model?

Not through the flip mixer correction. In the pinned `physics` implementation,
`d` uses only roll/pitch target-rate errors (`cwr-mr`, `cwp-mp`). Yaw is separately
lagged through `ty`; it does not contribute to `d`. The correction is about
starting/stopping rotation, not a fixed thrust multiplier whenever inverted.
During pure yaw, body-up remains unchanged, so thrust direction remains unchanged.
Yaw while moving can still affect body-axis drag because their forward and side
coefficients differ. This indirect aerodynamic effect is separate from a yaw
motor differential/collective correction, which this reduced mixer does not model.

The user additionally reports that a quick yaw causes climb while hovering and
some loss of speed during full-speed flight. These are reference behaviors to
capture with throttle, attitude and velocity traces; their source simulator/quad
and exact conditions have not been specified. Neither our current model nor
StickTime's reduced flip mixer explicitly couples yaw motor differential into
collective thrust. StickTime's unequal forward/side drag can change forces during
a moving yaw, but that does not reproduce a hover climb. Our equal XY drag also
lacks that directional distinction.

A yaw extension should model or fit the yaw motor differential separately from
roll/pitch, then apply motor limits and the nonlinear command-to-thrust relation.
Do not simply insert yaw rate into their roll/pitch differential sum: yaw needs
its own authority/differential calibration. A minimal comparison should include
hover yaw start/stop and forward-flight yaw at several throttle levels. This
missing behavior weakens the case for adopting their reduced model unchanged.

### Is the mixer math expensive?

The correction carries two motor-rate states, limits their change by angular
authority, computes differential magnitude, clips the collective command against
idle/full motor limits, and reconstructs thrust from squared commands. It uses
adds, multiplies, divides, clamps and square roots; no matrix solver, full PID
loop or four individual prop simulations. Some authority calculations are outside
the substep loop. The rotation-rate lag is also just a first-order state update.
This is a modest addition in algorithmic terms; on-device time remains unmeasured.

The full aerodynamic model is more expensive: fractional powers in climb loss,
descent scaling and frame lift, plus more body-axis force calculations. Our
`supren-math` exposes square root and exponential functions but no general `pow`
in the inspected API. An exact port therefore needs additional math support;
a reduced implementation could use fitted tables/approximations validated over
the flight envelope. Do not substitute cheap expressions before quantifying their
force and trajectory errors.

To check that the correction matters, this review also executed the upstream
[`tools/tune_physics.py`](https://github.com/juricabi/sticktime/blob/afe18820348bd1d4676244500baf5d796b758f40/tools/tune_physics.py)
`flip` helper, using pinned source class parameters. Freestyle 5-inch, 667 deg/s
roll, initially stationary/level, collective already settled, simulated through
one rotation plus 0.3 s. Setting `am=0` disables the helper's mixer correction:

| Held throttle | Height with mixer | Without mixer | Difference |
| --- | --- | --- | --- |
| Own hover trim, 30.55% | -2.360 m | -2.924 m | +0.564 m |
| 70% | -1.629 m | -1.638 m | +0.009 m |
| 100% | -0.841 m | -0.408 m | -0.433 m |

These are upstream helper results, not radio measurements or a comparison against
Supren. Other forces and rate lag remain enabled. They demonstrate that the
correction can materially change flip height in a throttle-dependent way.

The documentation describes substantial calibration across hover, climb, fall,
slides, edgewise thrust, sinks, response and flip transients, and acknowledges
where its reduced model misses the detailed reference. That warrants a deeper
port/evaluation experiment. The reviewed repository contains the reduced-model
checker and documented targets; a path-name scan did not locate the detailed
per-prop reference/fit pipeline itself. We can reproduce the shipped model's
behavior, but independent reproduction of the fitting process is not established.

Recommendation refined: keep our world/timing/collision integration, and evaluate
**their coherent base force model as an alternative**, rather than assuming we
must retain all our current force equations. Compare that alternative against
our model and a named flight reference before deciding between whole-base-model
adoption and selective improvements. Keep optional wash, wind/battery effects
separate during calibration.

### Is Journey City a candidate for painter rendering?

Yes, as an experiment, particularly its nonintersecting building blocks. The
city generator also includes canal/arched bridges, a steel bridge, elevated metro
and pillars, moving multi-part train cars, park slopes and tunnel entrances.
Consequently, the complete world is not equivalent to StickTime's separated boxes.
Source: [city generator](../assets/drone_city/generate.py), `journey_city`.

A credible experiment needs explicit render groups and conservative bounds, not
sorting our existing chunk polygons by center distance. Group simple buildings
and test a painter path there; either keep complex geometry depth-tested with
correct cross-group occlusion, or restrict the experiment to an isolated scene.
A hybrid cannot just draw all depth-tested terrain then all painter buildings:
that makes foreground/background overlap incorrect. Writing building depth keeps
occlusion but gives up part of the hoped-for pixel saving. Mixed visibility is
an engineering tradeoff, not a free toggle.

The user has already tested this and reports that **geometry preparation
dominates**. No benchmark logs were supplied in this conversation, so this is
user-reported device evidence, not a measurement produced by this review. It
changes the recommendation: prioritize fewer prepared vertices/faces, distance
LOD and cheaper visibility selection. Removing pixel depth tests targets the
secondary cost and adds ordering work to the dominant preparation phase.

For City, investigate simplified distant building groups, removing/substituting
small facade details before transformation, and conservative chunk/object culling
before vertex work. Preserve close geometry for flyable openings and collision.
StickTime's specialized box representation is also worth evaluating: it can derive
visible faces from a compact object rather than process a detailed authored mesh.
That representation does not require abandoning depth-tested rasterization.
Compare preparation time and visible detail at the same poses. Painter rendering
is now a lower-priority experiment, not the first optimization.

## Implementation update: aircraft presets and Custom

The working implementation now offers Custom, Racer 5-inch, Freestyle 5-inch,
Toothpick 3-inch, Whoop 65 and Whoop 75 through the Aircraft setting. These
presets select Supren-native power/throttle, RPM/inflow/drag and response values.
They now use calibrated Supren coefficients fitted to pinned StickTime model
trials. See [aircraft calibration](drone-sim-aircraft-calibration.md) for the
reproducible harness, before/after measurements and remaining descent/flip
differences. Four classes match climb/forward speeds within 3.2%; Whoop 75
retains a documented compromise (climb -6.1%, forward +10.5%). These are model
measurements, not independent real-flight validation.
Camera, rates, HUD and air density remain independent pilot/environment settings.

Custom retains the previous coefficients and exposes six additional controls:
forward drag as a fraction of sideways drag, edgewise lift gain and saturation
speed, RPM-dependent in-plane rotor drag, roll/pitch response and yaw response.
Preset pages hide custom airframe coefficients. Switching presets never overwrites
the saved Custom configuration, and canceling a selection restores the prior
choice. Legacy option payloads load as Custom with the new effects disabled.

The existing fixed-step integration, gravity, collective RPM lag, prop inflow,
unloading, static/dynamic contacts and Journey transitions are retained. Optional
edgewise lift uses a bounded rational speed curve with axial-inflow attenuation;
sideways prop drag reuses the existing collective RPM state. This extends the
existing prop-force model; it adds no second motor/RPM/thrust model. The Custom
setting is labeled PROP SIDE, alongside the existing axial prop effects. Forward
frame drag can differ from
side drag. Body rates optionally follow a first-order response lag. The additions
use f32 arithmetic and existing `supren-math`; no general fractional-power routine
or new dependency was added.

This first implementation does not add motor mixing/collective changes during
roll, pitch or yaw, a stalled-descent fit, ground effect, frame lift, wind, battery
or prop wash. Those remain distinct validation/design work. The named presets now select aircraft-sized collision envelopes; see the
clearance update below. On-device feel and CPU overhead require flight testing.

Validation of the implementation update: `cargo xtask test`, the final drone
regressions, `cargo xtask clippy`, `cargo xtask check-licenses`, and
`cargo xtask no-panic` passed. The shipping and diagnostics proofs report zero
failing annotated functions. Firmware linking also exposed version-dependent handling of the dotted target
key in `.cargo/config.toml`. The final configuration uses a bare-metal hard-float
ARM `cfg` selector, verified to apply linker flags with older/newer Cargo on
Linux and Windows and to exclude native host builds. No device was flashed.

## Prioritized work

Moving title/world/track previews, translucent menu panels and a resumable pause
screen are now implemented. See
[moving destination previews](drone-sim-ui-previews.md) for the portrait layout,
authored course tours, Journey-stage handling and validation. Device performance
and animation comfort still need a flight/display pass.

| Priority | Work | Reason | Acceptance evidence |
| --- | --- | --- | --- |
| P0 | Matched flight/timing baseline | Avoid tuning unlike rates, cameras and quads | Configurations, identical input traces, motion plots, stall results |
| P1 | World/course previews and context | Addresses preferred StickTime interaction | Device captures, readable selection, measured cost |
| P1 | Actual rates and simple presets | Reproducible familiar setup | Curve comparison, preserved old settings, explained presets |
| P1 | Retry/pause and practice feedback | Benefits every existing course | Demonstrated resume/reset, clear lap/streak feedback |
| P2 | One short gate practice challenge | Repeatable focused training | Defined scoring/timing, next target, saved best |
| P2 | Evidence-driven response/aerodynamic changes | Models differ substantially | Before/after traces for each intended improvement |
| Later | Angle, AI, scored freestyle, battery, browser | Substantial separate behavior/UI scope | Individual design and validation |

### Matched comparison protocol

1. Compare stock Supren with StickTime Freestyle 5-inch first, explicitly recording
   differences. Disable wind, wash and battery, choose Grip deliberately, match
   camera tilt/FOV and fit rates as closely as the curve families permit.
2. In open space, run hover, throttle step, punch-out/cut, upright idle fall,
   sideways slide, pitched flight, half/full-stick roll and split-S. Save position,
   velocity, orientation and collective/rate states at known times. Separate
   simulation time from presentation time.
3. Repeat after matching hover and nominal power. Plot trajectories and deltas;
   terminal speed alone misses transient response.
4. Repeat at 20, 30 and 50 FPS presentation schedules, with 50, 150 and 500 ms
   stalls. Inspect skipped time, race clocks and held-input behavior.
5. Test roof proximity, angled wall hits, gaps and inverted recovery separately;
   these exercise deliberately different mechanics.
6. Fly an equivalent short course on actual radios. Capture gate readability,
   turn preparation, retry friction, timing feedback and input latency.

### Remaining evidence

This source review supports choosing initial improvements. The experiential
comparison still needs captures on named hardware, matched input traces, actual
frame/latency measurements and a user flight pass. It establishes neither a
physics winner nor a performance winner.


## Original-size MultiGP course field

The selectable Race Field uses independent transcriptions of primary MultiGP
plans: UTT v003, UTT 2 Tsunami, UTT 3 Bessel Run, UTT 4 High Voltage,
2025 Ursa Spring GQ, and the 2025-26 CDRA qualifier. Dimensions
use exactly 0.3048 metres per foot and scale 1.0. StickTime's gallery notes describe
**enlargement** by 1.7x plus route adaptations; dividing those files by 1.7 would
not restore the original loops, directions or equipment geometry.

Ursa uses published survey stake coordinates. Its overhead return and CDRA's
full flag orbits retain intermediate route checks, rather than accepting a
split-S or weave through the same gates. Each selected course supplies its own
static mesh and collision geometry in one open field. The preview line is a
suggested smooth route, not a surveyed flight trajectory or certification of
competition timing. Source URLs, hashes, modeling tolerances and regeneration
instructions are in [the course notes](../assets/drone_city/multigp/README.md).


## Aircraft clearance and the simple-LOD assessment

Named aircraft now use conservative spherical envelopes: Racer 5 = 0.17 m,
Freestyle 5 = 0.18 m, Toothpick 3 = 0.10 m, Whoop 65 = 0.05 m and Whoop 75 =
0.06 m radius. These are representative sizes, not CAD measurements of a specific
commercial frame: roughly half the motor diagonal plus a prop radius, rounded
up for guards/frame clearance. Custom keeps the legacy 0.30 m envelope and the
saved option format is unchanged. The approximation remains a sphere independent
of attitude; it does not model individual prop discs or a flattened airframe.

The selected radius drives static polygon collision (including swept bounds),
mover contacts, floor resting height, spawn/race-start height, map-edge and
ceiling clearance, and race checkpoint overlap tolerance. Guide-line clearance
checks still sweep the legacy 0.30 m envelope, so authored routes remain
conservative for every named aircraft. Virtual maneuver planes keep their
existing route tolerance. Tests exercise a real UTT gate post, high-speed solid
wall contact, all aircraft floor/boundary heights, checkpoint tolerance and
settings round trips.

A simple early detail toggle is not available in the City renderer. Window
bands are actual wall strips in `assets/drone_city/generate.py`, not decorative
overlays that can be removed without opening holes. `xtask/src/drone_city.rs`
packs those triangles into shared chunk vertex tables; the runtime retains no
separate building/detail groups or coarse replacement mesh. `prepare_chunk`
already culls whole chunks before vertex work, but drops subpixel polygons only
after transformation. Useful distant-building simplification would need an
exporter/asset representation change and transitions to replacement surfaces.
Under the user's instruction to proceed only if straightforward, that renderer
work is deferred; no performance improvement is claimed from this pass.


## Deferred follow-ups: training feedback (#4) and rotation physics (#1)

Requested as notes for later investigation; neither item is implemented by this
notes update. Aircraft clearance is complete. City LOD remains deferred under
the separate assessment above.

### #4: Training HUD and feedback

Start with an optional stick overlay. Show the actual normalized controls fed
into physics (including throttle convention and deadband), rather than raw radio
channels. Clearly distinguish commanded inputs from the drone's lagged body-rate
response. Keep the view compact on the 240 x 320 screen and remember the pilot's
preference. Useful entry points: `DroneSim::set_sticks`, `physics::rate`, and
`menu::render_hud` / `render_race_hud`.

Next, consider a Race Field minimap: a cached top-down course outline, drone
position/heading, and highlighted next checkpoint. Repeated crossings of a tower
or gate need sequence labels; a top-down view alone cannot explain vertical
maneuvers. Use physical gate locations or authored path points for flag/hurdle
markers, not the centers of their large virtual timing rectangles. Keep the
first version limited to local courses; multi-world Journey navigation is a
separate problem.

Existing lap banners, best times, deltas and three-lap streak records provide a
base for clearer practice feedback. Consider a brief gate/lap cue and distinct
personal-best/streak feedback. Check the existing audio/haptic facilities before
adding any new mechanism. Cues should fire once per event, with no replay on
pause/resume, respawn or strip redraw.

Acceptance: readable captures on the actual display; overlays independently
optional; no obstruction of the next gate; consistent full-frame/strip output;
correct feedback after restart and checkpoint respawn; measured preparation and
drawing overhead using the existing deterministic benchmark. Start with the
stick overlay before committing to a minimap or additional practice modes.

### #1: Motor authority and collective during rotations

Our rate lag and collective RPM/thrust are separate. Investigate a small mixer
and motor-authority extension within the existing model, reusing its RPM,
throttle curve and inflow calculations. Avoid introducing a second independent
thrust/drag model. Relevant code: `physics::Drone::step`, the preset coefficients
in `options.rs`, and `physics/calibration.rs`.

Establish deterministic traces first: quick yaw from hover; the same yaw in
fast level/pitched flight; full roll and pitch flips at hover, mid and full
throttle; and centered-stick recovery after each. Repeat both rotation signs
and include a no-rotation control. Record demanded/actual body rates, collective
RPM, effective thrust, altitude and speed at fixed simulation times. Match
camera/rates and starting state when comparing the pinned StickTime reference.

The user's observation that a quick yaw can cause a climb or loss of forward
speed is a behavior to investigate, not a universal yaw-lift rule. Separate
motor saturation/airmode collective changes from orientation-dependent drag and
lift. Do not add an unconditional thrust bonus proportional to yaw input. Check
that any mixer approximation produces bounded motor commands and plausible
collective at idle/full throttle; preserve the distinction between requested
rates and available rotational authority.

Use the held-out flip results in [aircraft calibration](drone-sim-aircraft-calibration.md#held-out-trials-and-remaining-model-differences)
as the starting regression evidence. Powered descent remains a separate known
difference: matched idle terminal fall does not establish matched descent under
power. Gravity and axial-force differences also contribute to height changes,
so change one mechanism at a time instead of retuning all presets to hide them.

Acceptance: before/after traces explain the intended improvement; existing
hover/climb/drag calibration remains within documented tolerances or any tradeoff
is explicit; deterministic replay and finite states hold at extreme inputs;
legacy Custom/save behavior is deliberate; measure device CPU cost and complete
the firmware panic proofs. A reference-model match is not real-flight validation;
finish with a flight pass on the radio before declaring improved feel.
