# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Reproduce calibration.rs targets from the pinned upstream files.

Usage: python docs/drone-sim-calibration-targets.py sticktime.lua tune_physics.py
Both inputs: StickTime afe18820348bd1d4676244500baf5d796b758f40.
The upstream checker is imported, not copied or downloaded by this script.
Output is JSON; Medium Grip, stock power, no environmental/contact effects.
"""
import importlib.util
import json
import math
import re
import sys
from pathlib import Path


def response(tau):
    """Normalized backward-Euler step; stock 50 ms frame uses 10 ms substeps."""
    h, before = 0.01, 0.0
    for step in range(100):
        after = before + (1 - before) * h / (tau + h)
        if after >= 1 - math.exp(-1):
            return (step + (1 - math.exp(-1) - before) / (after - before)) * h
        before = after
    raise ValueError("response did not cross threshold")


def slide(model, p, throttle, speed):
    h, v = 0.0125, speed
    thrust = model.thrust(p, throttle)
    for step in range(2400):
        before = v
        v += model.accel(p, thrust, 0.0, v, 0.0)[1] * h
        if v <= speed / 2:
            return (step + (before - speed / 2) / (before - v)) * h
    raise ValueError("slide did not cross threshold")


def targets(source, checker):
    spec = importlib.util.spec_from_file_location("sticktime_reference", checker)
    model = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(model)
    text = Path(source).read_text(encoding="utf-8")
    keys = re.findall(r'"(\w+)"', re.search(r"local QK = \{([^}]*)\}", text).group(1))
    rows = re.findall(r'"([0-9. \-]+)"', re.search(r"local QP = \{(.*?)\n\}", text, re.S).group(1))
    names = ["Racer 5", "Freestyle 5", "Toothpick 3", "Whoop 65", "Whoop 75"]
    assert len(rows) == len(names)
    out = []
    for aircraft, (name, row) in enumerate(zip(names, rows), 1):
        p = dict(zip(keys, map(float, row.split())))
        p["grip"] = 1
        hover = model.hover_stick(p)
        hover_thrust = model.thrust(p, hover)
        best = None
        for pitch in [x * 2.5 for x in range(8, 35)]:
            _, vy, vz = model.fly(p, 1.0, pitch, v0=(0.0, 25.0))
            if vy > -0.3 and (best is None or vz > best[1]):
                best = (pitch, vz, vy)
        _, vy45, vz45 = model.fly(p, 0.75, 45.0, v0=(0.0, 25.0))
        climb = model.fly(p, 1.0, 0.0, secs=8)[1]
        out.append(dict(
            aircraft=aircraft, name=name, hover=hover, climb=climb,
            fall=-model.fly(p, 0.0, 0.0, secs=10)[1],
            pitch=best[0], forward=best[1], vertical=best[2],
            slide15=slide(model, p, hover, 15.0),
            slide6=slide(model, p, hover, 6.0),
            lift6=model.accel(p, hover_thrust, 0.0, 6.0, 0.0)[0] - model.G,
            lift15=model.accel(p, hover_thrust, 0.0, 15.0, 0.0)[0] - model.G,
            initial_acceleration=model.thrust(p, 1.0) - model.G,
            roll_response=response(p["tr"]), yaw_response=response(p["ty"]),
            motor_response=response(p["tm"]),
            brake10=-model.accel(p, hover_thrust, 0.0, 10.0, 0.0)[1],
            brake30=-model.accel(p, hover_thrust, 0.0, 30.0, 0.0)[1],
            slide_full15=slide(model, p, 1.0, 15.0),
            half_acceleration=model.thrust(p, 0.5) - model.G,
            half_climb=model.fly(p, 0.5, 0.0, secs=8)[1],
            three_quarter_climb=model.fly(p, 0.75, 0.0, secs=8)[1],
            sixty_climb=model.fly(p, 0.6, 0.0, secs=8)[1],
            sink2=model.accel(p, hover_thrust, -2.0, 0.0, 0.0)[0] - model.G,
            sink6=model.accel(p, hover_thrust, -6.0, 0.0, 0.0)[0] - model.G,
            flip_hover=model.flip(p, hover)[0], flip_full=model.flip(p, 1.0)[0],
            forward45=vz45, vertical45=vy45,
            cut_deceleration=model.G - model.accel(p, model.thrust(p, 0.0), climb, 0.0, 0.0)[0],
            cut10=model.G - model.accel(p, model.thrust(p, 0.0), 10.0, 0.0, 0.0)[0],
        ))
    return out


if __name__ == "__main__":
    print(json.dumps(targets(*sys.argv[1:]), indent=2))
