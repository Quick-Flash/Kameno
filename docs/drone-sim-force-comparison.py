# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Scalar force comparison, NOT a port or replay of either simulator.

Run: python docs/drone-sim-force-comparison.py /path/to/sticktime.lua
Upstream snapshot: afe18820348bd1d4676244500baf5d796b758f40.
Supren defaults: 370495e8f2742fd66bb431452c528f3f7faa3345.
Assumes level fixed attitude, settled collective, open air, no wind/wash/battery,
no contacts or ground effect. StickTime Grip is selected explicitly below.
Python doubles differ from firmware f32. No timestep, mixer or attitude simulation.
"""

import math
import re
import sys
from pathlib import Path

source = Path(sys.argv[1]).read_text(encoding="utf-8")
keys = re.search(r"local QK = \{([^}]+)\}", source).group(1)
keys = re.findall(r'"([^"]+)"', keys)
classes = re.search(r"local QP = \{(.*?)\n\}", source, re.S).group(1)
values = re.findall(r'"([0-9. \-]+)"', classes)
p = dict(zip(keys, map(float, values[1].split())))  # Freestyle 5-inch
SG = 9.81
TG = 10.78
AIR = 1.23 / 1.225


def root(fn, low, high):
    """Bracketed scalar root; fail if a requested scenario is not bracketed."""
    assert fn(low) * fn(high) <= 0
    for _ in range(80):
        mid = (low + high) / 2
        if fn(low) * fn(mid) <= 0:
            high = mid
        else:
            low = mid
    return (low + high) / 2


def supren(throttle, axial):
    share = .002 + .998 * (.3 * throttle + .7 * throttle * throttle)
    def fade(spin):
        r = min(1, max(0, axial / max(spin * 55, .001)))
        return (1 - r) * (1 + .5 * r)
    spin = root(lambda s: s - math.sqrt(share) * (1 + .25 * (1 - fade(s))),
                math.sqrt(share), math.sqrt(share) * 1.25 + 1e-9)
    pitch = spin * 55
    static = AIR * 7.5 * SG * spin * spin
    if axial > pitch:
        thrust = -AIR * .022 * (axial - pitch) ** 2
    elif axial >= 0:
        thrust = static * fade(spin)
    else:
        thrust = static * (1 - axial / max(pitch, .001)) + AIR * .070 * axial * axial
    return thrust - AIR * .022 * abs(axial) * axial - SG


def collective(throttle):
    x = max(0, (throttle - p["dz"]) / (1 - p["dz"]))
    return p["twr"] * TG * (p["i0"] + (1 - p["i0"]) *
                            ((1 - p["tk"]) * x ** p["tn"] + p["tk"] * x ** 8))


def sticktime(throttle, axial=0, side=0, grip=0):
    t = collective(throttle)
    tf = t / (p["twr"] * TG)
    if axial < 0:
        x = -axial / (p["sq"] * tf ** p["se"]) if tf > .001 else 9
        cushion = 1 + (p["cq"] - 1) * (1 - p["ce"] * tf) * (2 * x - x * x)
        thrust = t * max(min(1, p["rf"] + p["rq"] * tf), cushion)
    else:
        den = max(p["vp"] * .3, p["vp"] + axial * p["vk"])
        thrust = max(0, t - axial * t * (p["twr"] * TG / t) ** p["vc"] / den)
    fa = max(0, 1 - p["te"] * tf ** 4) * (1 + p["tb"] * tf)
    if axial > 0:
        fa /= 1 + axial / p["ta"]
    thrust *= 1 + p["tl"] * fa * side * side / (side * side + p["vt"] ** 2)
    speed = math.hypot(axial, side)
    xd = min(1, speed / p["vd"])
    drag = (p["ks"] * abs(side) + p["ku"] * abs(axial)) * (1 + p["er"] * (1 - xd * xd * (3 - 2 * xd)))
    # Frame lift is zero in the pure axial and pure sideways cases used here.
    assert axial == 0 or side == 0
    rotor = p["kh"] * grip * math.sqrt(t * .0186 + .02)
    return thrust - drag * axial - TG, -(drag + rotor) * side


sh = root(lambda t: supren(t, 0), 0, 1)
th = root(lambda t: sticktime(t)[0], 0, 1)
print("Supren / StickTime Freestyle 5-inch; scalar analytic results")
print(f"Hover stick: {sh:.4f} / {th:.4f}")
print(f"Full-throttle initial net upward acceleration: {supren(1,0):.2f} / {sticktime(1)[0]:.2f} m/s^2")
print(f"Level full-throttle terminal climb: {root(lambda v:supren(1,v),0,150):.2f} / {root(lambda v:sticktime(1,v)[0],0,150):.2f} m/s")
print(f"Level idle terminal fall: {-root(lambda v:supren(0,v),-150,0):.2f} / {-root(lambda v:sticktime(0,v)[0],-150,0):.2f} m/s")
for speed in (6,15):
    print(f"Sideways {speed} m/s at own still-air hover trim: upward net acceleration 0.00 / {sticktime(th,side=speed)[0]:.2f} m/s^2")
    print(f"  Side braking magnitude: Supren {AIR*.020*speed*speed:.2f}; StickTime Low {-sticktime(th,side=speed)[1]:.2f}, Medium {-sticktime(th,side=speed,grip=.4)[1]:.2f}, High {-sticktime(th,side=speed,grip=1)[1]:.2f} m/s^2")
print(f"Supren pure sideways slide 15 to 7.5 m/s: {1/(AIR*.020*15):.3f} s (continuous quadratic-drag solution)")
for grip,label in ((0,"Low"),(.4,"Medium"),(1,"High")):
    # Midpoint quadrature of dt=dv/(-a(v)); no simulated altitude or attitude.
    n=10000
    dv=7.5/n
    time=sum(dv/(-sticktime(th,side=7.5+(i+.5)*dv,grip=grip)[1]) for i in range(n))
    print(f"StickTime pure sideways slide 15 to 7.5 m/s, {label}: {time:.3f} s")
