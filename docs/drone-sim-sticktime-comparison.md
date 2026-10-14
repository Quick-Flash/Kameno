<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Drone Sim vs StickTime — quick draft

2026-10-14. README/source skim; no side-by-side flight or performance measurements.
StickTime details below follow its [published feature list](https://github.com/juricabi/sticktime#features).

| Area | Supren Drone Sim | StickTime |
| --- | --- | --- |
| Platform | Native Rust firmware on RP2350, 240×320 color display | EdgeTX Lua tool; color, B&W and Lite versions; browser emulator |
| Flight | Acro; fixed 1/120 s steps, motor response, throttle curve, prop inflow/unloading, frame/prop drag, air-density tuning | Advertises 80 Hz model, Acro/Angle, five quad classes, translational lift and ground effect |
| Rates | Betaflight RC rate, super rate and expo | Betaflight Actual rates: center sensitivity, maximum rate, expo; presets/custom |
| Play | Fly, timed races, records, benchmark; local loops and multi-world Journey laps/sprints | Practice, races against up to three AI pilots, scored freestyle/combinations, timed Gate Rush |
| Worlds | Blender-authored terrain, cities, caves, islands; connected Journey stages, moving trains/platforms, cycling reservoir, portals | Eight tracks, including bando and Pro Track; solid scenery and varied gate types |
| Rendering | Filled polygons, depth buffering, strip rendering; full current-stage race lines and highlighted next gate | Filled 3D on color screens; wireframe on B&W |

Supren references: [flight model](../supren/crates/games/src/drone_sim/physics.rs),
[modes](../supren/crates/games/src/drone_sim/mod.rs),
[renderer](../supren/crates/games/src/drone_sim/renderer.rs),
[worlds and courses](../assets/drone_city/README.md).

Working assessment: Supren emphasizes exploration, connected worlds and moving geography.
StickTime emphasizes repeatable practice, familiar rate setup and feedback/replay variety.
Neither feature list proves better flight feel or faster rendering.

UI reference worth exploring: user likes StickTime's menus and animated map previews,
where camera flies around selected map while browsing. Compare menu layout and navigation;
try similar live preview in Supren's world/track picker. Keep selection readable and measure
preview CPU cost before adopting it.

Useful next comparisons:

Physics review: compare both implementations' equations and defaults for gravity, thrust,
motor spool, prop inflow, drag, translational lift, ground effect and collision response.
Match quad parameters and stick-to-rate curves, then replay identical inputs and compare
position, velocity and attitude over time. Check timestep/frame-rate dependence separately.

1. Fly matching maneuvers: hover, punch-out, throttle cut, sideways slide, split-S, roof proximity. Compare response and tuning before changing physics.
2. Compare gate readability, turn preparation, resets and timing feedback on one small equivalent course. Keep improving Journey flow alongside scenery.
3. Consider Actual-rate entry, quad presets and one focused practice mode. AI, scored freestyle and browser support remain separate scope decisions.

To expand later: screenshots, identical input traces, frame-time/CPU measurements on named hardware, and prioritized gaps.
