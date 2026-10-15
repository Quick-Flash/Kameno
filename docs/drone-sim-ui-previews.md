<!-- This Source Code Form is subject to the terms of the Mozilla Public
   License, v. 2.0. If a copy of the MPL was not distributed with this
   file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Moving destination previews

The title, world and course pickers follow StickTime's portrait menu. The
scene fills the top 180 rows with the title over it and a line about the
selection at its foot. Below is a dark translucent panel (75% tint over the
scene) with an orange rule, and a list whose focused row is filled orange
(yellow while a setting is being edited). Settings and records darken the whole scene behind their lists;
pause darkens it less.

## Camera and rendering

`drone_sim/preview.rs` circles the course, as StickTime's `orbitCamera`
does. No physics runs in a menu.

- **Open worlds.** The circle goes round the bounds of the course's flown
  line, with radius `0.35 × (width + depth) + 18 m`. It sits low, 9 m above
  the course's top with a slow 3 m bob, at 0.12 rad/s.
  - The camera rises over anything between it and the course centre, using
    the chunk bounds. The clearance needed a little ahead and behind is
    weighted less, so the climb is smooth.
  - The view is tipped down so the course sits in the middle of the 180
    visible rows.
- **Large courses.** A course too big to take in within the preview's draw
  distance is circled around its start instead.
- **Walled-in courses.** Where the course can't be seen from under the
  ceiling anywhere on the circle, the world's standpoint is used instead.
- **Enclosed worlds and journey courses.** The camera stands at the world's
  standpoint (`World::view`) and swings ±0.3 rad either side of its
  heading. The course line is not drawn there. A journey course runs on
  through other stages, so its stage's own view shows it.
  - The converter picks the standpoint: of the points on the world's course
    lines (and the spawn), the one with the roomiest 90° view. Rays at
    three pitches are scored by the square roots of their reach, so a
    chamber open all round beats one long tunnel. Points with under 3 m of
    room, or anything within 8 m in view, count only when nothing better
    exists.
  - A stage can name its shot instead with `preview(x, y, z, heading)` in
    `generate.py` (a `Preview` empty). The caves, mine, seam, canyon and
    freight hall do, chosen from the converter's picks:
    `DRONE_VIEWS=<world> cargo xtask drone-city` lists them.
- **Draw distance.** Previews draw 55% of the world's draw distance and no
  boundary cage. Tipped down over a whole world, the view holds more than
  the polygon capacity at full distance; the test checks every world and
  course for drops and for a camera inside geometry.

Performance:

- Menu text is drawn only into the strips it overlaps, not glyph-scanned in
  every 32-row strip.
- List pages animate at 15 Hz; settings and records hold still and redraw
  only when they change.
- Pause shows a still frame.

Button presses: the display task reads only the latest `UI_CONTROLS` value.
While it was busy with a long frame, a quick tap's `Pressed` could be
overwritten by its `Released` and lost. The button task now merges a new poll
into an unread one (`UIControls::absorb`), so the stronger event per button
survives.

Free flight in the race field and the Journey also goes through the course
list: the chosen course sets where you start.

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
