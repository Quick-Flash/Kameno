<!-- This Source Code Form is subject to the terms of the Mozilla Public
   License, v. 2.0. If a copy of the MPL was not distributed with this
   file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Moving destination previews

The drone title, world selector and track selector now have a moving 3D view above
a translucent selection panel. The portrait layout takes inspiration from StickTime's
clear scene above an instrument panel, using Supren's existing menu palette, font
and renderer. Three visible choices scroll around the selected entry. Back and
the existing confirm/navigation controls retain their behavior. Settings and
records use translucent full-screen overlays.

## Camera and rendering

`drone_sim/preview.rs` tours authored course paths instead of simulating sticks or
running an autopilot. This keeps previews independent of aircraft settings and
avoids a demo drone crashing after a physics change. Closed courses use the same
centripetal Catmull–Rom interpolation as the rendered course line, with segment
timing based on chord distance and a short forward look-ahead. The camera stays
upright and uses a fixed 90° horizontal field of view. Camera positions remain
on the existing obstacle-cleared line, without a height offset that could place
an enclosed-world camera in a ceiling.

World previews use a local course when available, otherwise the existing orbit.
Track previews use the highlighted track. Journey courses use an open approach
owned by the selected stage, traveling out and back with eased speed; they do not
join coordinates from different worlds. Journey local courses preview their own
stage and show its name in the panel. The selection camera restarts when the
highlighted destination changes. Main-menu previews use the last home world.

The preview uses the existing scene preparation, depth buffer, strip rasterizer
and moving-world clock. Selected tracks show their course/gate overlay. Menus
invalidate their animated scene at 15 Hz rather than the flight loop's 30 Hz;
selection changes invalidate immediately. The full scene is rendered underneath
menus, then the RGB565 strips are tinted in component space. Header/selection,
settings and records panels use 50% dark theme color; pause uses a 25% screen tint
and a 50% central panel. Unfocused rows retain the underlying scene; the selected
row uses a solid accent. Blending uses integer shifts and no extra framebuffer.
Translucency restores raster work behind the panels; the earlier opaque-panel
pixel saving no longer applies. Animated menus cost more CPU than the previous
static lists; on-device measurements remain necessary.

The existing deterministic 48-second benchmark orbit is unchanged. Preview
frames never qualify as benchmark stats, and no menu ticks integrate the drone or
advance its race. The camera is also usable by host render-capacity tests, while
preserving the old orbit and scripted-flight tests for baseline comparison.

## Validation and captures

The preview test sweeps all generated worlds and their track selections, checking
finite orthonormal cameras, course-position clearance and renderer capacity,
including course overlays. The session test checks 15 Hz invalidation, unchanged
drone position, correct Journey-stage selection, excluded benchmark stats, and
identical whole-frame versus seven-row-strip output.

To generate host captures through the actual menu/session renderer:

```sh
# Set DRONE_PREVIEW_DIR to an existing output directory in your shell.
cargo test -p supren-games preview -- --nocapture
```

Captures are 240×320 big-endian RGB565 `.raw` files. This pass inspected PNG
conversions for the title, City, Garage, Journey Caves, Settings and Pause. Host captures establish
layout and raster behavior; they do not establish device refresh rate or animation
comfort. Open-approach endpoint turns and orbit-only worlds particularly merit a
device look. The authored course tours are a first implementation, not a set of
individually directed scenic camera shots.

## Pause and return to flight

Start or Back in flight opens Resume, Respawn, Restart, Settings and Main Menu.
Back/Start from the pause screen resumes; quitting the session goes through Main
Menu and its Back entry. Paused settings return to the pause screen, keeping the
previous pause selection and all existing edit/cancel behavior.

A separate active-flight frame clock freezes physics, world movers/clouds,
current lap time and lap-banner age while paused or in paused settings. Input
still works and analog sticks remain fresh. Resume preserves position, velocity,
orientation, RPM, body-rate state, checkpoint and lap progress. Its wall-clock
frame is rebased to the input timestamp so paused time cannot become catch-up
physics even if the host stops ticking a frozen game. Normal slow-frame catch-up
limits and elapsed active-time accounting remain intact.

Respawn restores a stationary snapshot captured after the most recently passed
checkpoint, including any Journey portal transition in that step. Before a
checkpoint it uses the start spawn; free flight also remembers the latest portal
arrival. Race timing/progress stays intact. Restart returns to the original home
start, resets the active clock/lap/checkpoint state and retains session bests and
persisted records. Selecting a different course starts a fresh session-best set.
The existing A shortcut still resets the run as before.

Pause state and respawn snapshots are session-only; no save format changes.
The background is re-rendered at a frozen world clock on pause-menu input, rather
than continually animating or allocating a captured frame. Host regressions
exercise a real checkpoint crossing, a long pause, paused settings, timestamped
resume without catch-up, respawn and restart, plus arbitrary-strip captures.

Validation passed: 100 drone tests (6 opt-in tests ignored), formatting, Clippy,
license and LF/diff checks. Shipping proves 3404 annotated functions and
diagnostics 3422, both with zero failing annotated functions. The proof exposed
optimizer-dependent array helpers in existing water code; fixed-component inverse
rotation and corner-depth calculations preserve the math without those helpers.
Existing mover, underwater and water-cap rendering regressions pass. No device
was flashed; device animation comfort and CPU cost remain to be checked.

## The earlier slower-fall results

The user's floatiness observation referred to the pre-calibration data, rather
than a flight test of the new presets. Those initial presets fell too slowly.
For example Whoop 75's upright idle fall changed from 14.16 to 19.12 m/s against
the reference's 19.13; Freestyle changed from 19.30 to 22.72 against 22.70.
All five calibrated upright idle-fall results now differ by less than 0.4%.
See [aircraft calibration](drone-sim-aircraft-calibration.md) for complete trials.

This correction does not imply identical ballistic hang, powered descent or flip
height. Supren still uses 9.81 m/s² gravity versus StickTime's 10.78; for an equal
initial upward speed with gravity alone, time to the apex is about 9.9% longer.
Actual drone motion also includes thrust and drag. The calibrated slide curves
and descent laws have documented residuals, and mixer-driven collective changes
during flips/yaw remain absent. No physics coefficients were changed in this UI
pass, and no claim about the new presets' on-device feel is made.
