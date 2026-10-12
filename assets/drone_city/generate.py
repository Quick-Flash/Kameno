# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Drone City world generator: builds the generated worlds' .blend files.

    blender -b --factory-startup --python assets/drone_city/generate.py -- <world> <out.blend>

<world> is one of town, mountains, canyon, archipelago, skylands, garage.
Each is seeded, so the same script makes the same world. Then run
`cargo xtask drone-city` to convert the .blend files for the game.

The city is not generated: city.blend is the Pico3D city, patched by hand.

    blender -b --factory-startup --python assets/drone_city/generate.py -- citytracks city.blend <out.blend>

names its unnamed course `Streets` and adds `Reverse`, the same gates flown
the other way. It leaves a city whose tracks are already named alone.
"""
import bpy, bmesh, math, random, sys
from mathutils import Vector
args = sys.argv[sys.argv.index('--') + 1:]
kind, out = args[0], args[-1]
random.seed(11)
if kind == 'citytracks':
    # Edit an existing world file.
    bpy.ops.wm.open_mainfile(filepath=args[1])
else:
    bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
collections = {}
for name in ('Map', 'Gates', 'Ground'):
    collections[name] = bpy.data.collections.get(name) or bpy.data.collections.new(name)
    if collections[name].name not in scene.collection.children:
        scene.collection.children.link(collections[name])
one_sided = bpy.data.materials.get('One-sided') or bpy.data.materials.new('One-sided'); one_sided.use_backface_culling = True
two_sided = bpy.data.materials.get('Two-sided') or bpy.data.materials.new('Two-sided'); two_sided.use_backface_culling = False

def hexcolor(value):
    return [int(value[k:k + 2], 16) / 255 for k in (1, 3, 5)]

# The game's sun, (0.45, 0.55, -0.7) in game axes, in Blender axes (z up,
# game z = -Blender y). The game draws no lighting: shading is baked.
SUN = Vector((0.45, 0.7, 0.55)).normalized()
def shade(color, normal):
    n = Vector(normal).normalized()
    factor = 0.62 + 0.45 * max(0.0, n.dot(SUN))
    return [min(c * factor, 1.0) for c in color]

def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

class Builder:
    def __init__(self, name, collection='Map'):
        self.name, self.collection = name, collection
        self.bm = bmesh.new()
        self.layer = self.bm.loops.layers.float_color.new('Color')
    def face(self, points, color, outward=None, flat=False, two=False):
        verts = [self.bm.verts.new(p) for p in points]
        face = self.bm.faces.new(verts)
        face.material_index = 1 if two else 0
        face.normal_update()
        if outward is not None and face.normal.dot(Vector(outward)) < 0:
            face.normal_flip()
        c = color if flat else shade(color, face.normal)
        linear = [srgb_to_linear(x) for x in c]
        for loop in face.loops:
            loop[self.layer] = (*linear, 1.0)
    def box(self, x0, y0, x1, y1, z0, z1, wall, roof=None, bottom=False):
        self.face([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], roof or wall, (0, 0, 1))
        self.face([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], wall, (0, -1, 0))
        self.face([(x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)], wall, (0, 1, 0))
        self.face([(x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)], wall, (-1, 0, 0))
        self.face([(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)], wall, (1, 0, 0))
        if bottom:
            self.face([(x0, y0, z0), (x0, y1, z0), (x1, y1, z0), (x1, y0, z0)], wall, (0, 0, -1))
    def oriented_box(self, center, yaw, half, z0, z1, color, bottom=True, ends=True):
        """Box rotated `yaw` about z; half = (along heading x, across y).
        Without `ends`, the two faces across the first axis are left out
        (they would sit flush against a neighbor and flicker)."""
        cx, cy = center
        c, s = math.cos(yaw), math.sin(yaw)
        def at(u, v):
            return (cx + u * c - v * s, cy + u * s + v * c)
        hu, hv = half
        ring = [at(-hu, -hv), at(hu, -hv), at(hu, hv), at(-hu, hv)]
        self.face([(x, y, z1) for x, y in ring], color, (0, 0, 1))
        if bottom:
            self.face([(x, y, z0) for x, y in reversed(ring)], color, (0, 0, -1))
        for k in range(4):
            if not ends and k in (1, 3):
                continue
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 4]
            mid = Vector(((ax + bx) / 2 - cx, (ay + by) / 2 - cy, 0))
            self.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], color, mid)
    def gable(self, x0, y0, x1, y1, z, height, wall, roof):
        if x1 - x0 >= y1 - y0:  # ridge along the long side
            ym = (y0 + y1) / 2
            self.face([(x0, y0, z), (x1, y0, z), (x1, ym, z + height), (x0, ym, z + height)], roof, (0, -1, 1))
            self.face([(x1, y1, z), (x0, y1, z), (x0, ym, z + height), (x1, ym, z + height)], roof, (0, 1, 1))
            self.face([(x0, y1, z), (x0, y0, z), (x0, ym, z + height)], wall, (-1, 0, 0))
            self.face([(x1, y0, z), (x1, y1, z), (x1, ym, z + height)], wall, (1, 0, 0))
        else:
            xm = (x0 + x1) / 2
            self.face([(x0, y1, z), (x0, y0, z), (xm, y0, z + height), (xm, y1, z + height)], roof, (-1, 0, 1))
            self.face([(x1, y0, z), (x1, y1, z), (xm, y1, z + height), (xm, y0, z + height)], roof, (1, 0, 1))
            self.face([(x0, y0, z), (x1, y0, z), (xm, y0, z + height)], wall, (0, -1, 0))
            self.face([(x1, y1, z), (x0, y1, z), (xm, y1, z + height)], wall, (0, 1, 0))
    def flat(self, x0, y0, x1, y1, z, color):
        self.face([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], color, (0, 0, 1), flat=True)
    def disc(self, cx, cy, radius, z, color, sides=8):
        self.face([(cx + radius * math.cos(a), cy + radius * math.sin(a), z)
                   for a in (2 * math.pi * k / sides for k in range(sides))], color, (0, 0, 1), flat=True)
    def cone(self, x, y, base, height, radius, color):
        """A four-sided cone tree: four faces."""
        ring = [(x + radius * math.cos(a), y + radius * math.sin(a)) for a in (0.4, 0.4 + math.pi / 2, 0.4 + math.pi, 0.4 + 1.5 * math.pi)]
        for k in range(4):
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 4]
            self.face([(ax, ay, base), (bx, by, base), (x, y, base + height)], color, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0.4))
    def tree(self, x, y, base, scale, leaf, trunk):
        s = scale
        self.box(x - 0.2 * s, y - 0.2 * s, x + 0.2 * s, y + 0.2 * s, base, base + 1.2 * s, trunk)
        for b, t, half in ((1.2, 4.0, 1.6), (2.8, 5.6, 1.1)):
            b, t, half = base + b * s, base + t * s, half * s
            corners = [(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)]
            for k in range(4):
                (ax, ay), (bx, by) = corners[k], corners[(k + 1) % 4]
                mid = Vector(((ax + bx) / 2 - x, (ay + by) / 2 - y, 0.5))
                self.face([(ax, ay, b), (bx, by, b), (x, y, t)], leaf, mid)
            self.face([(cx, cy, b) for cx, cy in reversed(corners)], [c * 0.6 for c in leaf], (0, 0, -1), flat=True)
    def pine(self, x, y, base, scale, leaf, trunk):
        """Eight faces: a four-sided trunk without caps under a four-sided
        cone."""
        s = scale
        r = 0.22 * s
        ring = [(x - r, y - r), (x + r, y - r), (x + r, y + r), (x - r, y + r)]
        for k in range(4):
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 4]
            self.face([(ax, ay, base), (bx, by, base), (bx, by, base + 1.4 * s), (ax, ay, base + 1.4 * s)],
                      trunk, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0))
        self.cone(x, y, base + 1.1 * s, 4.6 * s, 1.9 * s, leaf)
    def finish(self):
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=1e-4)
        mesh = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(mesh); self.bm.free()
        mesh.materials.append(one_sided)
        mesh.materials.append(two_sided)
        mesh.color_attributes.active_color = mesh.color_attributes['Color']
        mesh.color_attributes.render_color_index = 0
        obj = bpy.data.objects.new(self.name, mesh)
        collections[self.collection].objects.link(obj)
        return obj

def ground(half, color):
    g = Builder('Ground', 'Ground')
    g.flat(-half, -half, half, half, -0.05, color)
    g.finish()

def spawn(x, y, z, heading):
    """The drone faces the empty's +Y (green) axis; `heading` is the
    direction to face, radians from +X."""
    obj = bpy.data.objects.new('Spawn', None)
    obj.empty_display_type = 'ARROWS'
    obj.empty_display_size = 2.0
    obj.location = (x, y, z)
    obj.rotation_euler = (0.0, 0.0, heading - math.pi / 2)
    scene.collection.objects.link(obj)

GATE_COLOR, GATE_DARK = hexcolor('#ff7a1a'), hexcolor('#2a2d33')
CHECK = [hexcolor('#f2f2f2'), hexcolor('#1e1e1e')]
def gates(points, width=4.0, height=3.0, bar=0.3, markers=True, place_spawn=True, legs=True, floor=lambda x, y: 0.0, track=None):
    """Race gates through `points` (x, y, base z, lift above base) in order,
    each facing the next. The first is the checkered start and finish; the
    drone spawns 10 m behind it, on `floor(x, y)`, facing it. With `markers`, each gets an
    empty `Gate NN` over its opening: the race course the game reads.
    Boxes never overlap or touch face to face: coplanar faces flicker."""
    count = len(points)
    for k, point in enumerate(points):
        x, y, base, lift = point[:4]
        nx, ny = points[(k + 1) % count][:2]
        heading = math.atan2(ny - y, nx - x)
        if len(point) > 4 and point[4] == 'dive':
            dive_gate(k, x, y, base, lift, heading, width, bar, markers, track)
            continue
        if k == 0 and place_spawn:
            sx, sy = x - 10 * math.cos(heading), y - 10 * math.sin(heading)
            spawn(sx, sy, floor(sx, sy), heading)
        yaw = heading + math.pi / 2  # the frame spans across the way through
        g = Builder(f'Gate frame {k + 1:02d}', 'Gates')
        z0 = base + lift  # bottom of the opening
        w, h, t = width / 2, height, bar
        c, s_ = math.cos(yaw), math.sin(yaw)
        def at(u):
            return (x + u * c, y + u * s_)
        bottom = z0 - t if lift else base
        # Posts beside the opening, then the bars between them (no ends).
        for u in (-w - t / 2, w + t / 2):
            g.oriented_box(at(u), yaw, (t / 2, t / 2), bottom, z0 + h + t, GATE_COLOR)
            if lift and legs:
                # Thin legs down to the base; their tops hide in the posts.
                g.oriented_box(at(u), yaw, (t / 4, t / 4), base, bottom, GATE_DARK, bottom=False)
        if lift:
            g.oriented_box(at(0), yaw, (w, t / 2), z0 - t, z0, GATE_COLOR, ends=False)
        if k:
            g.oriented_box(at(0), yaw, (w, t / 2), z0 + h, z0 + h + t, GATE_COLOR, ends=False)
        else:
            segments = 6
            for n in range(segments):
                u0 = -w + 2 * w * n / segments
                u1 = -w + 2 * w * (n + 1) / segments
                g.oriented_box(at((u0 + u1) / 2), yaw, ((u1 - u0) / 2, t / 2), z0 + h, z0 + h + t, CHECK[n % 2], ends=False)
        g.finish()
        if markers:
            marker = bpy.data.objects.new(f'Gate {track} {k + 1:02d}' if track else f'Gate {k + 1:02d}', None)
            marker.empty_display_type = 'CUBE'
            marker.empty_display_size = 1.0
            marker.location = (x, y, z0 + h / 2)
            # Local X across the opening, +Y the way through, Z up; the
            # cube spans -1..1, so the scale is half the opening.
            marker.rotation_euler = (0.0, 0.0, heading - math.pi / 2)
            marker.scale = (w, 0.5, h / 2)
            collections['Gates'].objects.link(marker)

def dive_gate(k, x, y, base, lift, heading, width, bar, markers, track=None):
    """A square frame lying flat at `base + lift`, flown through downward,
    standing on thin legs."""
    g = Builder(f'Gate frame {k + 1:02d}', 'Gates')
    z0, h, t = base + lift, width / 2, bar
    c, s_ = math.cos(heading), math.sin(heading)
    def at(u, v):
        return (x + u * c - v * s_, y + u * s_ + v * c)
    # Two bars along the heading, full length; two across, between them.
    for v in (-h - t / 2, h + t / 2):
        g.oriented_box(at(0, v), heading, (h + t, t / 2), z0 - t, z0, GATE_COLOR)
    for u in (-h - t / 2, h + t / 2):
        g.oriented_box(at(u, 0), heading + math.pi / 2, (h, t / 2), z0 - t, z0, GATE_COLOR, ends=False)
    for u in (-h - t / 2, h + t / 2):
        for v in (-h - t / 2, h + t / 2):
            g.oriented_box(at(u, v), heading, (t / 4, t / 4), base, z0 - t, GATE_DARK, bottom=False)
    g.finish()
    if markers:
        marker = bpy.data.objects.new(f'Gate {track} {k + 1:02d}' if track else f'Gate {k + 1:02d}', None)
        marker.empty_display_type = 'CUBE'
        marker.empty_display_size = 1.0
        marker.location = (x, y, z0 - t / 2)
        # +Y points down: the way through.
        marker.rotation_euler = (-math.pi / 2, 0.0, heading - math.pi / 2)
        marker.scale = (h, 0.5, h)
        collections['Gates'].objects.link(marker)

# ---------------------------------------------------------------- tracks
# A track is a list of stops, each a dict:
#   at: (x, y)            where the opening's center sits across the map
#   z: bottom of the opening (for 'dive': its height)
#   style: 'gate' | 'dive' | 'ladder' | 'flag' | 'hang' | 'hang dive' | 'natural'
#   heading: way through, radians from +X (default: toward the next stop)
#   width, height: the opening (defaults 5 x 3.5)
#   floor(x, y): what a standing frame's posts stand on (default 0)
#   anchor(x, y): what a hanging frame's ropes go up to
#   rungs: a ladder's openings, flown up through it, alternating ways
#   start: the checkered start and finish (the first stop by default)
# Markers are named `Gate <track> NN`; the first track places the spawn.
ROPE, POLE = hexcolor('#5b4630'), hexcolor('#e8e8e8')
FLAG_COLORS = [hexcolor('#ff7a1a'), hexcolor('#1e88e5')]

def marker(track, number, x, y, z, heading, half_w, half_h, dive=False):
    m = bpy.data.objects.new(f'Gate {track} {number:02d}', None)
    m.empty_display_type = 'CUBE'
    m.location = (x, y, z)
    # Local X across the opening, +Y the way through, Z up; dive: +Y down.
    m.rotation_euler = ((-math.pi / 2 if dive else 0.0), 0.0, heading - math.pi / 2)
    m.scale = (half_w, 0.5, half_h)
    collections['Gates'].objects.link(m)

def rope(g, x, y, z0, z1, facing):
    """A thin rope: one two-sided strip, turned across `facing`."""
    c, s_ = math.cos(facing + math.pi / 2) * 0.06, math.sin(facing + math.pi / 2) * 0.06
    g.face([(x - c, y - s_, z0), (x + c, y + s_, z0), (x + c, y + s_, z1), (x - c, y - s_, z1)],
           ROPE, (math.cos(facing), math.sin(facing), 0), flat=True, two=True)

def frame_box(g, at, yaw, u, z0, z1, t, color):
    g.oriented_box(at(u), yaw, (t / 2, t / 2), z0, z1, color)

def track(name, stops, place_spawn=False, bar=0.3):
    """Gates for each stop (see above), plus:
    - style 'flag': one pole to pass on its `side` ('left' or 'right' of
      the way through); everything out to `reach` meters from the pole on
      that side, up to `height`, counts as passing. `pole`: False uses
      something already there (a fountain, a tower) as the pole.
    - a ladder with `same`: every rung flown the same way, looping round
      between them.
    - `repeat`: the index of an earlier stop to fly through again, with
      `reverse` the other way."""
    for stop in stops:
        if 'repeat' in stop:
            ref = stops[stop['repeat']]
            stop.setdefault('at', ref['at'])
            stop.setdefault('z', ref['z'])
    count = len(stops)
    number = [1]
    made = {}
    for k, stop in enumerate(stops):
        def place(x, y, z, heading, hw, hh, dive=False):
            marker(name, number[0], x, y, z, heading, hw, hh, dive)
            made.setdefault(k, []).append((x, y, z, heading, hw, hh, dive))
            number[0] += 1
        if 'repeat' in stop:
            turn = math.pi if stop.get('reverse') else 0.0
            for x, y, z, heading, hw, hh, dive in made[stop['repeat']]:
                place(x, y, z, heading + turn, hw, hh, dive)
            continue
        x, y = stop['at']
        nx, ny = stops[(k + 1) % count]['at']
        heading = stop.get('heading', math.atan2(ny - y, nx - x))
        style = stop.get('style', 'gate')
        w, h, t = stop.get('width', 5.0) / 2, stop.get('height', 3.5), bar
        floor = stop.get('floor', lambda x, y: 0.0)
        z0 = stop['z']
        yaw = heading + math.pi / 2
        c, s_ = math.cos(yaw), math.sin(yaw)
        def at(u, v=0.0):
            # u across the opening, v along the way through.
            return (x + u * c + v * math.cos(heading), y + u * s_ + v * math.sin(heading))
        start = stop.get('start', k == 0)
        if k == 0 and place_spawn:
            sx, sy = x - 10 * math.cos(heading), y - 10 * math.sin(heading)
            spawn(sx, sy, floor(sx, sy), heading)
        g = Builder(f'Gate frame {name} {number[0]:02d}', 'Gates')
        if style == 'natural':
            place(x, y, z0 + h / 2, heading, w, h / 2)
            continue
        if style == 'flag':
            sign = 1.0 if stop.get('side', 'left') == 'left' else -1.0
            reach, tall = stop.get('reach', 12.0), stop.get('height', 20.0)
            if stop.get('pole', True):
                # A race feather flag: a pole with a tall banner on the
                # side not to pass, facing the drone, rounded at the top.
                base = floor(x, y)
                g.oriented_box((x, y), heading, (0.08, 0.08), base - 0.3, base + 5.2, GATE_DARK, bottom=False)
                color = FLAG_COLORS[0 if sign > 0 else 1]
                def cloth(u, z):
                    px, py = at(-sign * u)
                    return (px, py, base + z)
                toward = (math.cos(heading), math.sin(heading), 0)
                g.face([cloth(0.1, 1.0), cloth(1.3, 1.3), cloth(1.4, 4.2), cloth(0.1, 5.2)], color, toward, flat=True, two=True)
                g.face([cloth(0.1, 5.2), cloth(1.4, 4.2), cloth(1.1, 4.9)], color, toward, flat=True, two=True)
                # A white stripe up the pole side.
                g.face([cloth(0.1, 1.0), cloth(0.1, 5.2), cloth(-0.05, 5.2), cloth(-0.05, 1.0)], POLE, toward, flat=True, two=True)
                g.finish()
            px, py = at(sign * reach / 2)
            place(px, py, z0 + tall / 2, heading, reach / 2, tall / 2)
            continue
        if style in ('dive', 'hang dive'):
            # A square frame lying flat, flown down through.
            hw = w
            ring = lambda u, v: (x + u * math.cos(heading) - v * math.sin(heading), y + u * math.sin(heading) + v * math.cos(heading))
            for v in (-hw - t / 2, hw + t / 2):
                g.oriented_box(ring(0, v), heading, (hw + t, t / 2), z0 - t, z0, GATE_COLOR)
            for u in (-hw - t / 2, hw + t / 2):
                g.oriented_box(ring(u, 0), heading + math.pi / 2, (hw, t / 2), z0 - t, z0, GATE_COLOR, ends=False)
            for u in (-hw - t / 2, hw + t / 2):
                for v in (-hw - t / 2, hw + t / 2):
                    px, py = ring(u, v)
                    if style == 'dive':
                        g.oriented_box((px, py), heading, (t / 4, t / 4), floor(px, py) - 0.3, z0 - t, GATE_DARK, bottom=False)
                    else:
                        rope(g, px, py, z0, stop['anchor'](px, py) + 0.3, heading)
            g.finish()
            place(x, y, z0 - t / 2, heading, hw, hw, dive=True)
            continue
        rungs = stop.get('rungs', 1) if style == 'ladder' else 1
        top = z0 + rungs * h + (rungs - 1) * t
        for u in (-w - t / 2, w + t / 2):
            px, py = at(u)
            if style == 'hang':
                frame_box(g, at, yaw, u, z0 - t, top + t, t, GATE_COLOR)
                rope(g, px, py, top + t, stop['anchor'](px, py) + 0.3, heading)
            else:
                base = floor(px, py)
                bottom = z0 - t if z0 - base > 0.4 else base - 0.3
                frame_box(g, at, yaw, u, bottom, top + t, t, GATE_COLOR)
                if z0 - base > 0.4:
                    g.oriented_box((px, py), yaw, (t / 4, t / 4), base - 0.3, bottom, GATE_DARK, bottom=False)
        # Bars: under the bottom opening (when it is off the floor),
        # between rungs, and over the top; the start's top is checkered.
        levels = [z0 + n * (h + t) - t for n in range(rungs + 1)]
        for n, level in enumerate(levels):
            if n == 0 and style != 'hang' and z0 - floor(x, y) <= 0.4:
                continue
            if n == rungs and start:
                segments = 6
                for m_ in range(segments):
                    u0 = -w + 2 * w * m_ / segments
                    u1 = -w + 2 * w * (m_ + 1) / segments
                    g.oriented_box(at((u0 + u1) / 2), yaw, ((u1 - u0) / 2, t / 2), level, level + t, CHECK[m_ % 2], ends=False)
            else:
                g.oriented_box(at(0), yaw, (w, t / 2), level, level + t, GATE_COLOR, ends=False)
        g.finish()
        for n in range(rungs):
            way = heading if n % 2 == 0 or stop.get('same') else heading + math.pi
            place(x, y, z0 + n * (h + t) + h / 2, way, w, h / 2)

def rock_arch(b, cx, cy, heading, span, rise, thick, depth, base, colors, segments=8, full=False):
    """A rock arch over `cx, cy` (flown through along `heading`): an
    elliptical opening `span` wide and `rise` tall above `base`, its rock
    `thick` and `depth` deep. `full` closes it into a ring, `base` then the
    ring's bottom inside."""
    yaw = heading + math.pi / 2
    c, s_ = math.cos(yaw), math.sin(yaw)
    hc, hs = math.cos(heading), math.sin(heading)
    a = span / 2
    def point(u, z, v):
        return (cx + u * c + v * hc, cy + u * s_ + v * hs, z)
    if full:
        center = base + rise / 2
        ring = [2 * math.pi * k / (2 * segments) for k in range(2 * segments)]
        def inner(th): return (a * math.cos(th), center + rise / 2 * math.sin(th))
        def outer(th): return ((a + thick) * math.cos(th), center + (rise / 2 + thick) * math.sin(th))
        pairs = [(ring[k], ring[(k + 1) % len(ring)]) for k in range(len(ring))]
    else:
        ring = [math.pi * k / segments for k in range(segments + 1)]
        def inner(th): return (a * math.cos(th), base + rise * math.sin(th))
        def outer(th): return ((a + thick) * math.cos(th), base + (rise + thick) * math.sin(th))
        pairs = list(zip(ring, ring[1:]))
    for n, (t0, t1) in enumerate(pairs):
        (iu0, iz0), (iu1, iz1) = inner(t0), inner(t1)
        (ou0, oz0), (ou1, oz1) = outer(t0), outer(t1)
        if not full:
            # Feet reach below the base.
            if n == 0:
                iz0 = oz0 = base - 3
            if n == len(pairs) - 1:
                iz1 = oz1 = base - 3
        col = colors[n % len(colors)]
        mid_u, mid_z = (iu0 + iu1) / 2, (iz0 + iz1) / 2
        cz = base + rise / 2 if full else base
        # Inside faces the opening; outside faces away.
        b.face([point(iu0, iz0, -depth / 2), point(iu1, iz1, -depth / 2), point(iu1, iz1, depth / 2), point(iu0, iz0, depth / 2)],
               col, Vector(point(0, cz, 0)) - Vector(point(mid_u, mid_z, 0)))
        b.face([point(ou0, oz0, -depth / 2), point(ou1, oz1, -depth / 2), point(ou1, oz1, depth / 2), point(ou0, oz0, depth / 2)],
               col, Vector(point(mid_u, mid_z, 0)) - Vector(point(0, cz, 0)))
        for v in (-depth / 2, depth / 2):
            b.face([point(iu0, iz0, v), point(iu1, iz1, v), point(ou1, oz1, v), point(ou0, oz0, v)],
                   col, (hc * v, hs * v, 0))

def balloon(b, x, y, z, colors, r=4.5):
    """An octahedral envelope centered at `z` over a basket; returns the
    basket's bottom."""
    ring = [(x + r * math.cos(2 * math.pi * k / 6), y + r * math.sin(2 * math.pi * k / 6), z) for k in range(6)]
    top, bottom = (x, y, z + r * 1.1), (x, y, z - r * 1.3)
    for k in range(6):
        a, bb = ring[k], ring[(k + 1) % 6]
        out = ((a[0] + bb[0]) / 2 - x, (a[1] + bb[1]) / 2 - y, 0)
        b.face([a, bb, top], colors[k % 2], (out[0], out[1], 0.5))
        b.face([bb, a, bottom], colors[k % 2], (out[0], out[1], -0.5))
    basket = z - r * 1.3 - 2.4
    b.box(x - 0.8, y - 0.8, x + 0.8, y + 0.8, basket, basket + 1.0, hexcolor('#8a6a45'), bottom=True)
    return basket

def surface_at(tris, x, y, below=1e9):
    """Highest z of the triangles `tris` over (x, y) at or below `below`."""
    best = None
    for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in tris:
        d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(d) < 1e-9:
            continue
        l1 = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / d
        l2 = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / d
        l3 = 1 - l1 - l2
        if min(l1, l2, l3) < -1e-6:
            continue
        z = l1 * az + l2 * bz + l3 * cz
        if z <= below and (best is None or z > best):
            best = z
    return best

def terrain(name, half, step, height, color):
    """Height field over the map on a `step` grid (chunk aligned), shaded
    by the sun; triangles flat on the ground are left to the ground fill.
    `color(avg_height, normal)`. Returns the sampler h(x, y)."""
    n = int(round(2 * half / step))
    H = [[height(-half + i * step, -half + j * step) for j in range(n + 1)] for i in range(n + 1)]
    b = Builder(name)
    for i in range(n):
        for j in range(n):
            x0, y0 = -half + i * step, -half + j * step
            p = [(x0, y0, H[i][j]), (x0 + step, y0, H[i + 1][j]), (x0 + step, y0 + step, H[i + 1][j + 1]), (x0, y0 + step, H[i][j + 1])]
            tris = [(p[0], p[1], p[2]), (p[0], p[2], p[3])] if (i + j) % 2 else [(p[0], p[1], p[3]), (p[1], p[2], p[3])]
            for tri in tris:
                if all(v[2] == 0 for v in tri):
                    continue
                a, bb, c = (Vector(v) for v in tri)
                normal = (bb - a).cross(c - a)
                if normal.length == 0:
                    continue
                normal.normalize()
                if normal.z < 0:
                    tri = (tri[0], tri[2], tri[1]); normal = -normal
                b.face(list(tri), color(sum(v[2] for v in tri) / 3, normal), (0, 0, 1))
    b.finish()
    def sample(x, y):
        i, j = (x + half) / step, (y + half) / step
        i0, j0 = min(max(int(math.floor(i)), 0), n - 1), min(max(int(math.floor(j)), 0), n - 1)
        u, v = i - i0, j - j0
        return (H[i0][j0] * (1 - u) * (1 - v) + H[i0 + 1][j0] * u * (1 - v)
                + H[i0][j0 + 1] * (1 - u) * v + H[i0 + 1][j0 + 1] * u * v)
    return sample

def orbit(x, y, height, radius):
    """Benchmark circle: an empty named Orbit, X scale the radius."""
    obj = bpy.data.objects.new('Orbit', None)
    obj.empty_display_type = 'CIRCLE'
    obj.location = (x, y, height)
    obj.rotation_euler = (math.pi / 2, 0.0, 0.0)
    obj.scale = (radius, radius, radius)
    scene.collection.objects.link(obj)

def smooth(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)

def finish_file():
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == 'VIEW_3D':
                    space.shading.color_type = 'VERTEX'
                    space.clip_end = 2000
    print('objects', len(bpy.data.objects))
    bpy.ops.wm.save_as_mainfile(filepath=out, compress=True)

# ---------------------------------------------------------------- town
def town():
    # Nothing here overlaps or lies flush on anything else: the game's depth
    # buffer cannot tell apart surfaces a few centimeters apart at distance,
    # so windows are strips of the wall, dashes pieces of the road, and
    # parks and fields lie on the ground (the ground fill is the grass).
    HALF = 150.0
    EDGE = HALF - 2
    GRASS = hexcolor('#4a9a34')
    ROAD, SIDEWALK, LINE = hexcolor('#4a4d52'), hexcolor('#a7a9ac'), hexcolor('#e8d44d')
    R, W = 4.0, 2.0  # road half width, sidewalk width
    LINES = (-100.0, -50.0, 0.0, 50.0, 100.0)
    FLAT = 0.02  # height of anything laid on the ground
    ground(HALF, GRASS)

    # Roads: crossings, then each stretch between them as two lanes and a
    # center strip of dashes and gaps.
    roads = Builder('Roads')
    for a in LINES:
        for b in LINES:
            roads.flat(a - R, b - R, a + R, b + R, FLAT, ROAD)
    stops = [-EDGE] + [v for l in LINES for v in (l - R, l + R)] + [EDGE]
    stretches = list(zip(stops[::2], stops[1::2]))
    def stretch(c, a, b, along_x):
        def rect(u0, u1, v0, v1, color):
            if along_x:
                roads.flat(u0, v0, u1, v1, FLAT, color)
            else:
                roads.flat(v0, u0, v1, u1, FLAT, color)
        rect(a, b, c - R, c - 0.15, ROAD)
        rect(a, b, c + 0.15, c + R, ROAD)
        u = a
        dash = True
        while u < b - 1e-6:
            step = min(2.0, b - u)
            rect(u, u + step, c - 0.15, c + 0.15, LINE if dash and step > 1.0 else ROAD)
            u += step
            dash = not dash
    for c in LINES:
        for a, b in stretches:
            stretch(c, a, b, True)
            stretch(c, a, b, False)
    roads.finish()

    # Lots: a raised sidewalk ring; inside is the ground.
    walks = Builder('Sidewalks')
    lots = {}
    for i, (x0, x1) in enumerate(stretches):
        for j, (y0, y1) in enumerate(stretches):
            walks.box(x0, y0, x1, y0 + W, 0.0, 0.15, SIDEWALK)
            walks.box(x0, y1 - W, x1, y1, 0.0, 0.15, SIDEWALK)
            walks.box(x0, y0 + W, x0 + W, y1 - W, 0.0, 0.15, SIDEWALK)
            walks.box(x1 - W, y0 + W, x1, y1 - W, 0.0, 0.15, SIDEWALK)
            lots[(i, j)] = (x0 + W, y0 + W, x1 - W, y1 - W)
    walks.finish()

    POST, LAMP = hexcolor('#2f3236'), hexcolor('#fff3b0')
    lamps = Builder('Lamps')
    for c in LINES:
        for k in range(-int(EDGE) + 8, int(EDGE) - 7, 20):
            if any(abs(k - l) < R + 3 for l in LINES):
                continue
            for x, y in ((k, c + R + 0.5), (k, c - R - 0.5), (c + R + 0.5, k), (c - R - 0.5, k)):
                lamps.box(x - 0.08, y - 0.08, x + 0.08, y + 0.08, 0.15, 4.2, POST)
                lamps.box(x - 0.25, y - 0.25, x + 0.25, y + 0.25, 4.2, 4.6, LAMP)
    lamps.finish()

    WALLS = ['#c9c2b8', '#b8c4cc', '#d9b38c', '#9fa8b3', '#c7a9a0', '#e0d6c3', '#8f9ba6', '#a3b8a0', '#cdb4c9']
    ROOFS = ['#5b5f66', '#6d7178', '#4f545b']
    HOUSE_ROOFS = ['#a34a3a', '#7c4a32', '#3f5d7a', '#8a3b3b', '#5a6b3a']
    WINDOW = hexcolor('#2b3a4a')
    count = [0]

    def banded_walls(b, xa, ya, xb, yb, height, wall):
        """Four walls as horizontal strips: wall, window band, wall..."""
        cuts = [0.0]
        for level in range(3, int(height) - 1, 4):
            cuts += [float(level), level + 1.6]
        cuts.append(height)
        sides = [((xa, ya), (xb, ya), (0, -1, 0)), ((xb, ya), (xb, yb), (1, 0, 0)),
                 ((xb, yb), (xa, yb), (0, 1, 0)), ((xa, yb), (xa, ya), (-1, 0, 0))]
        for (ax, ay), (bx, by), outward in sides:
            for n, (z0, z1) in enumerate(zip(cuts, cuts[1:])):
                b.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], WINDOW if n % 2 else wall, outward)

    buildings = []  # (xa, ya, xb, yb, height, roof box center or None)
    def building(xa, ya, xb, yb, height, cap=True):
        b = Builder(f'Building {count[0]}'); count[0] += 1
        wall = hexcolor(random.choice(WALLS))
        b.face([(xa, ya, height), (xb, ya, height), (xb, yb, height), (xa, yb, height)], hexcolor(random.choice(ROOFS)), (0, 0, 1))
        banded_walls(b, xa, ya, xb, yb, height, wall)
        box = None
        if cap and random.random() < 0.6:
            cx, cy = (xa + xb) / 2 + random.uniform(-2, 2), (ya + yb) / 2 + random.uniform(-2, 2)
            b.box(cx - 1.5, cy - 1.5, cx + 1.5, cy + 1.5, height, height + 2, hexcolor('#8a8f96'))
            box = (cx, cy)
        buildings.append((xa, ya, xb, yb, height, box))
        b.finish()

    def house(xa, ya, xb, yb):
        b = Builder(f'House {count[0]}'); count[0] += 1
        wall = hexcolor(random.choice(WALLS))
        height = random.choice([3.0, 3.5, 4.0])
        # Walls only: the roof covers the top.
        for (ax, ay), (bx, by), outward in (((xa, ya), (xb, ya), (0, -1, 0)), ((xb, ya), (xb, yb), (1, 0, 0)),
                                            ((xb, yb), (xa, yb), (0, 1, 0)), ((xa, yb), (xa, ya), (-1, 0, 0))):
            b.face([(ax, ay, 0.0), (bx, by, 0.0), (bx, by, height), (ax, ay, height)], wall, outward)
        b.gable(xa - 0.4, ya - 0.4, xb + 0.4, yb + 0.4, height, 2.5, wall, hexcolor(random.choice(HOUSE_ROOFS)))
        b.finish()

    def grid_lot(lot, n, fill):
        x0, y0, x1, y1 = lot
        gap = 3.0
        cw, ch = (x1 - x0 - gap * (n - 1)) / n, (y1 - y0 - gap * (n - 1)) / n
        for i in range(n):
            for j in range(n):
                xa, ya = x0 + i * (cw + gap), y0 + j * (ch + gap)
                fill(xa, ya, xa + cw, ya + ch)

    LEAVES = [hexcolor('#2e7d32'), hexcolor('#388e3c'), hexcolor('#1b5e20')]
    TRUNK = hexcolor('#6d4c2f')
    PATH, WATER, PAVING = hexcolor('#c8b88a'), hexcolor('#3a7bbf'), hexcolor('#c8bfae')

    # The edge of town is countryside, not more town: fields to the north,
    # forest to the east, a lake and meadows to the south, an orchard and a
    # farm to the west. Flat fields cost a polygon each; cone trees four.
    CROPS = [hexcolor(c) for c in ('#d8c25a', '#6aa84f', '#8a6a45', '#9bc76b', '#c9a94a')]
    PINE = [hexcolor('#2f6b3a'), hexcolor('#2a5f34'), hexcolor('#367a40')]
    def farm(x, y):
        f = Builder('Farm')
        wall, roof = hexcolor('#e8dcc8'), hexcolor('#8a3b3b')
        f.box(x, y, x + 9, y + 7, 0.0, 3.5, wall)
        f.gable(x - 0.4, y - 0.4, x + 9.4, y + 7.4, 3.5, 2.6, wall, roof)
        red, grey = hexcolor('#a8322d'), hexcolor('#6f7378')
        f.box(x + 14, y - 2, x + 26, y + 8, 0.0, 5.0, red)
        f.gable(x + 13.6, y - 2.4, x + 26.4, y + 8.4, 5.0, 3.5, red, grey)
        f.oriented_box((x + 30, y + 3), 0.4, (2.0, 2.0), 0.0, 11.0, hexcolor('#c7ccd1'))
        f.finish()
    def outskirts(cx, cy, lot):
        x0, y0, x1, y1 = lot
        b = Builder('Outskirts')
        if cy > 90 and cx < 90:
            # Fields: strips of crops side by side on the grass.
            n = 3
            for k in range(n):
                xa, xb = x0 + (x1 - x0) * k / n, x0 + (x1 - x0) * (k + 1) / n
                b.flat(xa + 0.5, y0 + 1, xb - 0.5, y1 - 1, FLAT, CROPS[int(cx / 50 + k * 2) % len(CROPS)])
            if abs(cx + 25) < 1:
                farm(x0 + 4, y0 + 6)
        elif cx > 90:
            for _ in range(14):
                tx, ty = random.uniform(x0 + 2, x1 - 2), random.uniform(y0 + 2, y1 - 2)
                b.cone(tx, ty, 0.0, random.uniform(7, 11), random.uniform(1.8, 2.6), random.choice(PINE))
        elif cy < -90:
            if abs(cx) < 30:
                # A lake with a jetty.
                b.disc(cx, cy, min(x1 - x0, y1 - y0) / 2 - 2, FLAT, hexcolor('#3a7bbf'), sides=12)
                b.box(cx - 0.8, y1 - 9, cx + 0.8, y1 - 1, 0.0, 0.5, hexcolor('#8a6a45'))
            else:
                for _ in range(4):
                    tx, ty = random.uniform(x0 + 4, x1 - 4), random.uniform(y0 + 4, y1 - 4)
                    b.cone(tx, ty, 0.0, random.uniform(6, 9), 2.2, random.choice(PINE))
        else:
            # Orchard rows, and the farm across the road from the fields.
            for i in range(4):
                for j in range(3):
                    tx = x0 + 5 + i * (x1 - x0 - 10) / 3
                    ty = y0 + 6 + j * (y1 - y0 - 12) / 2
                    b.cone(tx, ty, 0.0, 4.5, 1.8, hexcolor('#4f8f3a'))
        b.finish()

    def at_lot(x, y):
        return next(k for k, (a, b, c, d) in lots.items() if a - 3 <= x <= c + 3 and b - 3 <= y <= d + 3)
    PLAZA, PARK, FIELD, WAREHOUSES = at_lot(25, 25), at_lot(75, 75), at_lot(-75, 75), at_lot(75, -75)
    SECOND_PARK = at_lot(-125, -125)
    for (i, j), lot in lots.items():
        x0, y0, x1, y1 = lot
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        reach = max(abs(cx), abs(cy))
        if (i, j) == PLAZA:
            # Paving around a square fountain; the fountain's top is water.
            f = 5.0
            p = Builder('Plaza')
            p.flat(x0, y0, x1, cy - f, FLAT, PAVING)
            p.flat(x0, cy + f, x1, y1, FLAT, PAVING)
            p.flat(x0, cy - f, cx - f, cy + f, FLAT, PAVING)
            p.flat(cx + f, cy - f, x1, cy + f, FLAT, PAVING)
            p.box(cx - f, cy - f, cx + f, cy + f, 0.0, 0.6, hexcolor('#9aa0a6'), WATER)
            p.box(cx - 0.5, cy - 0.5, cx + 0.5, cy + 0.5, 0.6, 3.0, hexcolor('#d8d2c4'))
            p.finish()
            t = Builder('Plaza trees')
            for tx, ty in ((x0 + 4, y0 + 4), (x1 - 4, y0 + 4), (x0 + 4, y1 - 4), (x1 - 4, y1 - 4)):
                t.tree(tx, ty, FLAT, 1.0, random.choice(LEAVES), TRUNK)
            t.finish()
        elif reach < 30:  # downtown towers
            grid_lot(lot, 2, lambda xa, ya, xb, yb: building(xa, ya, xb, yb, random.choice([20, 26, 32, 40])))
        elif (i, j) in (PARK, SECOND_PARK):
            # Cross paths and a pond in one quarter; the lawn is the ground.
            park = Builder('Park')
            park.flat(x0, cy - 1, x1, cy + 1, FLAT, PATH)
            park.flat(cx - 1, y0, cx + 1, cy - 1, FLAT, PATH)
            park.flat(cx - 1, cy + 1, cx + 1, y1, FLAT, PATH)
            px, py = x0 + 9, y1 - 9
            park.disc(px, py, 6, FLAT, WATER, sides=10)
            park.finish()
            trees = Builder('Park trees')
            for _ in range(24):
                tx, ty = random.uniform(x0 + 2, x1 - 2), random.uniform(y0 + 2, y1 - 2)
                if abs(tx - cx) < 3 or abs(ty - cy) < 3 or math.hypot(tx - px, ty - py) < 8:
                    continue
                trees.tree(tx, ty, 0.0, random.uniform(0.8, 1.4), random.choice(LEAVES), TRUNK)
            trees.finish()
        elif (i, j) == FIELD:
            # Pitch lines on the grass, end lines full width, the rest between.
            f = Builder('Field')
            white = hexcolor('#f0f0f0')
            fx0, fy0, fx1, fy1, t = x0 + 4, y0 + 7, x1 - 4, y1 - 7, 0.3
            f.flat(fx0, fy0, fx1, fy0 + t, FLAT, white)
            f.flat(fx0, fy1 - t, fx1, fy1, FLAT, white)
            f.flat(fx0, fy0 + t, fx0 + t, fy1 - t, FLAT, white)
            f.flat(fx1 - t, fy0 + t, fx1, fy1 - t, FLAT, white)
            f.flat(cx - t / 2, fy0 + t, cx + t / 2, fy1 - t, FLAT, white)
            # Stands: stepped boxes, each on top of the one below.
            for side in (1, -1):
                for step in range(3):
                    z = step * 1.0
                    if side > 0:
                        f.box(x0 + 6, y1 - 4 + step * 1.3, x1 - 6, y1, z, z + 1.0, hexcolor('#8f98a3'), bottom=False)
                    else:
                        f.box(x0 + 6, y0, x1 - 6, y0 + 4 - step * 1.3, z, z + 1.0, hexcolor('#8f98a3'), bottom=False)
            f.finish()
        elif (i, j) == WAREHOUSES:
            w = Builder('Warehouses')
            w.box(x0, y0, x0 + 22, y0 + 16, 0.0, 7, hexcolor('#b0a48f'), hexcolor('#7d7f84'))
            w.box(x0, y1 - 14, x0 + 18, y1, 0.0, 6, hexcolor('#9fa9b0'), hexcolor('#6f7378'))
            w.flat(x0 + 24, y0, x1, y1, FLAT, hexcolor('#5a5d61'))
            w.finish()
            tw = Builder('Water tower')
            tx, ty = x1 - 9, y0 + 9
            for dx in (-2, 2):
                for dy in (-2, 2):
                    tw.box(tx + dx - 0.2, ty + dy - 0.2, tx + dx + 0.2, ty + dy + 0.2, FLAT, 14, hexcolor('#6a6e74'))
            tw.oriented_box((tx, ty), 0.0, (3, 3), 14, 19, hexcolor('#c7ccd1'))
            tw.finish()
        elif reach > 90:
            outskirts(cx, cy, lot)
        elif random.random() < 0.25:  # houses
            grid_lot(lot, 3, lambda xa, ya, xb, yb: house(xa + 1, ya + 1, xb - 1, yb - 1) if random.random() < 0.85 else None)
        else:  # mid-rise
            grid_lot(lot, 2 if random.random() < 0.5 else 3,
                     lambda xa, ya, xb, yb: building(xa, ya, xb, yb, random.choice([8, 10, 12, 14]), cap=random.random() < 0.5))

    # Parked cars along the curbs.
    cars = Builder('Cars')
    PAINT = ['#c0392b', '#2e86c1', '#f1c40f', '#ecf0f1', '#27ae60', '#34495e', '#e67e22']
    for _ in range(60):
        c = random.choice(LINES)
        along = random.uniform(-EDGE + 8, EDGE - 8)
        if any(abs(along - l) < R + 6 for l in LINES):
            continue
        side = random.choice((-1, 1)) * (R - 1.2)
        paint = hexcolor(random.choice(PAINT))
        if random.random() < 0.5:
            cx, cy, yaw = along, c + side, 0.0
        else:
            cx, cy, yaw = c + side, along, math.pi / 2
        cars.oriented_box((cx, cy), yaw, (2.1, 0.9), FLAT, 1.0, paint, bottom=False)
        # Cabin on top, set in from the body's edges.
        cars.oriented_box((cx - 0.2 * math.cos(yaw), cy - 0.2 * math.sin(yaw)), yaw, (1.1, 0.8), 1.0, 1.6, [c * 0.7 for c in paint], bottom=False)
    cars.finish()

    # A 20-gate lap on the roads: north up the middle, around the east side,
    # a zigzag through the center, down the west side, and back around to
    # the start from the south.
    gates([
        (0, -125, 0, 0), (0, -75, 0, 4), (0, -25, 0, 0), (0, 25, 0, 6), (0, 75, 0, 0),
        (25, 100, 0, 0), (75, 100, 0, 5), (100, 75, 0, 0), (100, 25, 0, 8), (100, -25, 0, 0),
        (100, -75, 0, 4), (75, -100, 0, 0), (50, -50, 0, 7), (50, 50, 0, 0), (-50, 50, 0, 3),
        (-50, 100, 0, 6), (-100, 75, 0, 0), (-100, -25, 0, 5), (-100, -75, 0, 0), (-50, -100, 0, 3),
    ], track='Roads')

    # Rooftops: out of the fountain plaza, up a ladder at a crossing, down
    # the east road through flags, between the water tower's legs, over
    # the warehouse roof, onto the tallest downtown tower and down through
    # a dive gate at the center crossing. Frames stand at crossings the
    # Roads track leaves free, or on roofs: curbside cars park only
    # mid-block.
    tallest = max((b for b in buildings if b[4] >= 20), key=lambda b: b[4])
    xa, ya, xb, yb, top, box = tallest
    roof = ((xa + xb) / 2, (ya + yb) / 2)
    if box:
        # Beside the roof box, on the side away from it.
        roof = (roof[0] + (3.5 if box[0] < roof[0] else -3.5), roof[1])
    flat_on = lambda z: (lambda x, y: z)
    track('Rooftops', [
        {'at': (32.0, 8.0), 'z': 0.0, 'heading': -math.pi / 2},
        {'at': (50.0, 0.0), 'style': 'ladder', 'rungs': 3, 'same': True, 'z': 0.5, 'heading': 0.0},
        {'at': (100.0, 0.0), 'z': 4.0, 'heading': -math.pi / 2},
        {'at': (100.0, -35.0), 'style': 'flag', 'side': 'left', 'z': 0.0, 'reach': 8.0, 'heading': -math.pi / 2},
        {'at': (85.0, -85.0), 'style': 'natural', 'z': 0.5, 'width': 4.0, 'height': 12.5, 'heading': -math.pi / 2},
        {'at': (66.0, -86.0), 'z': 7.0, 'floor': flat_on(7.0), 'heading': math.pi},
        {'at': (30.0, -50.0), 'style': 'flag', 'side': 'right', 'z': 0.0, 'reach': 8.0, 'heading': math.pi},
        {'at': roof, 'z': top, 'floor': flat_on(top)},
        {'at': (0.0, 0.0), 'style': 'dive', 'z': 12.0},
    ])

    # Plaza: tight laps of the fountain plaza. Round the fountain, inside
    # a flag, through the start again, round a flag at the crossing to the
    # northwest, and back in.
    track('Plaza', [
        {'at': (25.0, 38.0), 'z': 0.0, 'heading': math.pi},
        {'at': (25.0, 25.0), 'style': 'flag', 'side': 'right', 'z': 0.0, 'reach': 10.0, 'heading': -math.pi / 2,
         'floor': lambda x, y: 3.0},
        {'at': (25.0, 12.0), 'style': 'flag', 'side': 'left', 'z': 0.0, 'reach': 7.0, 'heading': 0.0},
        {'repeat': 0},
        {'at': (0.0, 50.0), 'style': 'flag', 'side': 'right', 'z': 0.0, 'reach': 8.0, 'heading': math.pi},
    ])

# ----------------------------------------------------------- mountains
def mountains():
    HALF = 150.0
    STEP = 10.0
    MAX_H = 40.0
    VALLEY = hexcolor('#5aa646')
    ground(HALF, VALLEY)
    # Value noise for rough slopes.
    rng = random.Random(5)
    def lattice_value(i, j):
        k = (i * 73856093) ^ (j * 19349663) ^ 0x5bd1e995
        return random.Random(k).uniform(-1, 1)
    class Lattice:
        def __getitem__(self, key):
            return lattice_value(*key)
    lattice = Lattice()
    def noise(x, y, cell):
        fx, fy = x / cell, y / cell
        i, j = math.floor(fx), math.floor(fy)
        u, v = fx - i, fy - j
        u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
        a = lattice[(i, j)] * (1 - u) + lattice[(i + 1, j)] * u
        b = lattice[(i, j + 1)] * (1 - u) + lattice[(i + 1, j + 1)] * u
        return a * (1 - v) + b * v
    PEAKS = [(-75, 70, 38, 24), (65, -85, 36, 22), (95, 85, 34, 22), (-95, -85, 36, 24),
             (10, 110, 30, 20), (110, 10, 32, 18), (-10, -115, 28, 18), (45, 40, 22, 12),
             (-115, 5, 30, 16), (-55, -30, 20, 11), (40, -35, 24, 12), (-25, 75, 18, 10),
             (80, -15, 20, 10), (-60, 115, 26, 14)]
    LAKE = (-18.0, 0.0, 12.0)
    LAKE2 = (60.0, 55.0, 10.0)
    def height(x, y):
        r = max(abs(x), abs(y)) / HALF
        h = 36 * max(0.0, (r - 0.7) / 0.3) ** 1.5
        for px, py, ph, pr in PEAKS:
            d2 = ((x - px) ** 2 + (y - py) ** 2) / (pr * pr)
            h = max(h, ph * math.exp(-d2 * 1.6))
        if h > 1.5:
            h += 3.0 * noise(x, y, 14) + 1.2 * noise(x + 300, y, 6)
        # Keep the valley round the lake and the benchmark orbit low.
        d = math.hypot(x - LAKE[0], y - LAKE[1])
        if d < 34:
            h *= max(0.0, (d - 18) / 16)
        d2 = math.hypot(x - LAKE2[0], y - LAKE2[1])
        if d2 < 26:
            h *= max(0.0, (d2 - 13) / 13)
        if h < 0.6:
            h = 0.0
        return min(h, MAX_H)
    n = int(2 * HALF / STEP)
    H = [[height(-HALF + i * STEP, -HALF + j * STEP) for j in range(n + 1)] for i in range(n + 1)]
    def color_for(avg, normal):
        steep = normal.z < 0.62
        if avg > 26:
            return hexcolor('#f4f6f8')
        if avg > 16 or (steep and avg > 6):
            return hexcolor('#8a8580') if avg > 16 else hexcolor('#7d7466')
        if avg > 6:
            return hexcolor('#3f7a35')
        return hexcolor('#5aa646')
    terrain = Builder('Terrain')
    for i in range(n):
        for j in range(n):
            x0, y0 = -HALF + i * STEP, -HALF + j * STEP
            p = [(x0, y0, H[i][j]), (x0 + STEP, y0, H[i + 1][j]), (x0 + STEP, y0 + STEP, H[i + 1][j + 1]), (x0, y0 + STEP, H[i][j + 1])]
            tris = [(p[0], p[1], p[2]), (p[0], p[2], p[3])] if (i + j) % 2 else [(p[0], p[1], p[3]), (p[1], p[2], p[3])]
            for tri in tris:
                if all(v[2] == 0 for v in tri):
                    continue  # valley floor: the ground draws it
                a, b, c = (Vector(v) for v in tri)
                normal = (b - a).cross(c - a).normalized()
                if normal.z < 0:
                    tri = (tri[0], tri[2], tri[1]); normal = -normal
                avg = sum(v[2] for v in tri) / 3
                terrain.face(list(tri), color_for(avg, normal), (0, 0, 1))
    terrain.finish()
    lake = Builder('Lake')
    lake.disc(LAKE[0], LAKE[1], LAKE[2], 0.05, hexcolor('#3f86c9'), sides=12)
    lake.disc(LAKE2[0], LAKE2[1], LAKE2[2], 0.05, hexcolor('#3f86c9'), sides=10)
    lake.finish()
    def h_at(x, y):
        i, j = (x + HALF) / STEP, (y + HALF) / STEP
        i0, j0 = int(math.floor(i)), int(math.floor(j))
        i0, j0 = min(max(i0, 0), n - 1), min(max(j0, 0), n - 1)
        u, v = i - i0, j - j0
        return (H[i0][j0] * (1 - u) * (1 - v) + H[i0 + 1][j0] * u * (1 - v) + H[i0][j0 + 1] * (1 - u) * v + H[i0 + 1][j0 + 1] * u * v)
    PINE = [hexcolor('#1f5e2a'), hexcolor('#2d6b32'), hexcolor('#24502a')]
    TRUNK = hexcolor('#5b3f28')
    # Course: lake start, valleys between the peaks, a gate on the pass.
    course = [(-18, -16), (10, -15), (20, -60), (5, -85), (-40, -65), (-80, -40), (-85, 40),
              (-45, 95), (15, 75), (60, 30), (75, 75), (110, 50), (115, -40), (55, -55), (20, -10)]
    lifts = [0, 3, 0, 6, 2, 0, 5, 0, 4, 0, 3, 7, 0, 4, 2]
    # Summit: out past the second lake, a dive over it, a ladder, the
    # eastern summit, a rock arch in the north valley, the tallest summit,
    # a dive gate in the west valley and round the first lake.
    summit = [(30, 12), (70, 38), (60, 55), (60, 90), (95, 85), (35, 108), (-25, 95), (-75, 70),
              (-85, 10), (-50, -10), (-18, 18)]
    forest = Builder('Forest')
    placed = tries = 0
    while placed < 170 and tries < 8000:
        tries += 1
        x, y = rng.uniform(-HALF + 6, HALF - 6), rng.uniform(-HALF + 6, HALF - 6)
        base = h_at(x, y)
        if base > 12 or math.hypot(x - LAKE[0], y - LAKE[1]) < LAKE[2] + 3 or math.hypot(x - LAKE2[0], y - LAKE2[1]) < LAKE2[2] + 3:
            continue
        slope = max(abs(h_at(x + 2, y) - h_at(x - 2, y)), abs(h_at(x, y + 2) - h_at(x, y - 2))) / 4
        if slope > 0.6:
            continue
        # Clusters: trees near forest centers, none in a gate.
        if noise(x + 500, y, 25) < 0.05 or any(math.hypot(x - gx, y - gy) < 8 for gx, gy in course) \
                or any(math.hypot(x - gx, y - gy) < 11 for gx, gy in summit):
            continue
        forest.tree(x, y, base - 0.2, rng.uniform(0.9, 1.6), rng.choice(PINE), TRUNK)
        placed += 1
    forest.finish()
    cabin = Builder('Cabin')
    cx, cy = LAKE[0] + 22, LAKE[1] - 8
    wall = hexcolor('#8a5a3a')
    cabin.box(cx - 3, cy - 2.5, cx + 3, cy + 2.5, 0, 3, wall)
    cabin.gable(cx - 3.4, cy - 2.9, cx + 3.4, cy + 2.9, 3, 2.2, wall, hexcolor('#5b3a2a'))
    cabin.box(cx + 1.6, cy + 1.2, cx + 2.4, cy + 2.0, 3, 5.6, hexcolor('#6b6b6b'))
    cabin.box(cx - 5, cy - 1.5, cx - 3, cy + 1.5, 0, 0.3, hexcolor('#a07850'))
    cabin.finish()
    gates([(x, y, h_at(x, y), lift) for (x, y), lift in zip(course, lifts)], width=5.0, height=3.5, floor=h_at, track='Valleys')
    rock = Builder('Rock arch')
    STONE = [hexcolor('#8a8580'), hexcolor('#7d7466')]
    ax, ay = summit[6]
    arch_way = math.atan2(summit[7][1] - summit[5][1], summit[7][0] - summit[5][0])
    rock_arch(rock, ax, ay, arch_way, 10.0, 10.0, 2.5, 4.0, h_at(ax, ay) - 0.5, STONE, segments=6)
    rock.finish()
    on = lambda xy: h_at(*xy)
    track('Summit', [
        {'at': summit[0], 'z': on(summit[0]), 'floor': h_at, 'heading': math.pi / 2},
        {'at': summit[1], 'style': 'flag', 'side': 'left', 'z': on(summit[1]), 'reach': 10.0, 'floor': h_at},
        {'at': summit[2], 'style': 'dive', 'z': 9.0, 'floor': h_at},
        {'at': summit[3], 'style': 'ladder', 'rungs': 3, 'z': on(summit[3]) + 0.5, 'floor': h_at, 'heading': math.pi / 2},
        {'at': summit[4], 'z': on(summit[4]), 'floor': h_at},
        {'at': summit[5], 'style': 'flag', 'side': 'right', 'z': on(summit[5]), 'reach': 10.0, 'floor': h_at},
        {'at': summit[6], 'style': 'natural', 'z': on(summit[6]) + 0.5, 'width': 9.0, 'height': 8.5, 'heading': arch_way},
        {'at': summit[7], 'z': on(summit[7]), 'floor': h_at},
        {'at': summit[8], 'style': 'dive', 'z': on(summit[8]) + 12.0, 'floor': h_at},
        {'at': summit[9], 'z': on(summit[9]) + 3.0, 'floor': h_at},
        {'at': summit[10], 'style': 'flag', 'side': 'left', 'z': 0.0, 'reach': 10.0, 'floor': h_at, 'heading': 0.0},
    ])

# ---------------------------------------------------------------- canyon
def canyon():
    HALF = 500.0
    SAND = hexcolor('#d8a66a')
    ground(HALF, SAND)
    rng = random.Random(21)
    def lattice_value(i, j):
        return random.Random((i * 73856093) ^ (j * 19349663) ^ 0x2545f491).uniform(-1, 1)
    def noise(x, y, cell):
        fx, fy = x / cell, y / cell
        i, j = math.floor(fx), math.floor(fy)
        u, v = smooth(fx - i), smooth(fy - j)
        a = lattice_value(i, j) * (1 - u) + lattice_value(i + 1, j) * u
        b = lattice_value(i, j + 1) * (1 - u) + lattice_value(i + 1, j + 1) * u
        return a * (1 - v) + b * v

    # The canyon: a closed winding loop about 2.2 km long...
    N = 640
    def loop_point(t):
        a = 2 * math.pi * t
        r = 320 + 70 * math.sin(3 * a) + 30 * math.cos(5 * a + 1.0) + 12 * math.sin(9 * a + 2.0)
        return (r * math.cos(a), r * math.sin(a))
    line = [loop_point(k / N) for k in range(N)]
    def width_at(k):
        return 16 + 6 * math.sin(2 * math.pi * k / N * 5 + 0.7)
    def frame(k):
        """Point, unit tangent and unit normal of the loop at index k."""
        (px, py), (qx, qy) = line[k % N], line[(k + 1) % N]
        dx, dy = qx - px, qy - py
        length = math.hypot(dx, dy)
        return (px, py), (dx / length, dy / length), (-dy / length, dx / length)
    samples = [(x, y, width_at(k)) for k, (x, y) in enumerate(line)]
    # ...and dead-end side canyons off it, narrowing as they wind away.
    BRANCH_AT = ((70, 1, 150), (215, -1, 120), (365, 1, 170), (520, -1, 130))
    branches = []  # each a list of (x, y, half width), every 3 m
    for k0, side, length in BRANCH_AT:
        (x, y), _, n = frame(k0)
        heading = math.atan2(n[1] * side, n[0] * side)
        bend = rng.uniform(-1, 1)
        branches.append([])
        for step in range(0, length, 3):
            f = step / length
            heading += 0.03 * bend * math.sin(step / 25)
            x, y = x + 3 * math.cos(heading), y + 3 * math.sin(heading)
            samples.append((x, y, 11 - 7 * f))
            branches[-1].append((x, y, 11 - 7 * f))
    BUCKET = 40.0
    buckets = {}
    for x, y, w in samples:
        buckets.setdefault((math.floor(x / BUCKET), math.floor(y / BUCKET)), []).append((x, y, w))
    def gap(x, y):
        """Distance past the nearest canyon's floor edge; negative on the floor."""
        i, j = math.floor(x / BUCKET), math.floor(y / BUCKET)
        best = 60.0
        for di in (-1, 0, 1):
            for dj in (-1, 0, 1):
                for sx, sy, w in buckets.get((i + di, j + dj), ()):
                    best = min(best, math.hypot(x - sx, y - sy) - w)
        return best

    # Rolling plateau, 17-37 m, under the clouds; buttes stand higher.
    def plateau(x, y):
        return 27 + 7 * noise(x, y, 160) + 3 * noise(x + 1000, y, 60)
    BUTTES = []
    while len(BUTTES) < 14:
        x, y = rng.uniform(-HALF + 30, HALF - 30), rng.uniform(-HALF + 30, HALF - 30)
        r = rng.uniform(16, 34)
        if gap(x, y) > r + 25 and all(math.hypot(x - bx, y - by) > r + br + 30 for bx, by, br, _ in BUTTES):
            BUTTES.append((x, y, r, plateau(x, y) + rng.uniform(8, 16)))
    def height(x, y):
        g = gap(x, y)
        if g < 0:
            return 0.0
        top = plateau(x, y)
        # Terraced walls: two or three steps up, varying along the canyon.
        steps = 3 if noise(x, y, 220) > 0.1 else 2
        t = g / 20
        h = top * sum(smooth(t * steps - i) for i in range(steps)) / steps
        for bx, by, br, bh in BUTTES:
            d = math.hypot(x - bx, y - by)
            if d < br:
                h = max(h, bh - 2.5 * smooth((d - br * 0.75) / (br * 0.25)) * (bh - top))
        return round(h, 1)
    BANDS = [hexcolor(c) for c in ('#9c5a35', '#b5562f', '#c8703f', '#a84a2a', '#d08a4f', '#bf6a3c', '#a65530', '#c47a46', '#b0603a', '#9a4f2e')]
    TOPS = [hexcolor('#c99a5b'), hexcolor('#bf8f52')]
    def band(z):
        return BANDS[min(max(int(z / 5.0), 0), len(BANDS) - 1)]
    def color(avg, normal):
        if normal.z > 0.9 and avg > 16:
            return TOPS[int(avg / 4) % 2]
        return band(avg)
    terrain('Canyon', HALF, 10.0, height, color)

    # River down the middle of the main canyon's floor.
    river = Builder('River')
    WATER = hexcolor('#3d8fc4')
    step = 4
    prev = None
    for k in range(0, N, step):
        (ax, ay), _, an = frame(k)
        (bx, by), _, bn = frame(k + step)
        an = prev or an
        prev = bn
        river.face([(ax - an[0] * 2.5, ay - an[1] * 2.5, 0.03), (bx - bn[0] * 2.5, by - bn[1] * 2.5, 0.03),
                    (bx + bn[0] * 2.5, by + bn[1] * 2.5, 0.03), (ax + an[0] * 2.5, ay + an[1] * 2.5, 0.03)], WATER, (0, 0, 1), flat=True)
    river.finish()

    # Natural arches. A span is a rock tube swept across the canyon: an
    # arched underside rising from the wall feet, a crowned top, a rough
    # hexagonal section that thickens toward the ends, and ends buried in
    # the walls (or, standing free, legs down to the ground).
    arches = Builder('Arches')
    def arch(cx, cy, across, along, half_span, spring, apex, top, depth, ext, free=False):
        ax, ay = across
        tx, ty = along
        stations = 18
        rings = []
        for n in range(stations + 1):
            u = -half_span - ext + 2 * (half_span + ext) * n / stations
            f = min(abs(u) / half_span, 1.0)
            if abs(u) <= half_span:
                zb = spring + (apex - spring) * math.sqrt(1 - f * f)
            else:
                zb = spring - (abs(u) - half_span) * 1.5
            if free and abs(u) > half_span:
                # Legs: the top comes down to the ground.
                zt = top + (spring - 1 - top) * (abs(u) - half_span) / ext
            else:
                zt = top + 1.0 * (1 - (u / half_span) ** 2)
            zt = max(zt, zb + 1.5)
            d = depth * (1 + 0.8 * f * f) * rng.uniform(0.9, 1.1)
            jx, jy = rng.uniform(-0.6, 0.6), rng.uniform(-0.6, 0.6)
            ox, oy = cx + ax * u + tx * jx, cy + ay * u + ty * jx
            mid = zb + 0.35 * (zt - zb)
            section = [(-0.6 * d, zb), (0.6 * d, zb), (d, mid), (0.75 * d, zt), (-0.75 * d, zt), (-d, mid)]
            rings.append([(ox + tx * v, oy + ty * v, z + jy * 0.3) for v, z in section])
        for n in range(stations):
            r0, r1 = rings[n], rings[n + 1]
            center = [sum(p[m] for p in r0 + r1) / 12 for m in range(3)]
            for k in range(6):
                quad = [r0[k], r0[(k + 1) % 6], r1[(k + 1) % 6], r1[k]]
                mid_face = [sum(p[m] for p in quad) / 4 for m in range(3)]
                out = [mid_face[m] - center[m] for m in range(3)]
                # Along the span, the out direction is only across it.
                dot = out[0] * ax + out[1] * ay
                out = (out[0] - ax * dot, out[1] - ay * dot, out[2])
                arches.face(quad, band(mid_face[2]), out)
        for ring, sign in ((rings[0], -1), (rings[-1], 1)):
            arches.face(ring, band(sum(p[2] for p in ring) / 6), (ax * sign, ay * sign, 0))
    ARCHES = []  # (loop index, underside apex)
    for k, apex in ((25, 16.0), (140, 22.0), (265, 13.0), (330, 19.0), (450, 25.0), (590, 15.0)):
        (cx, cy), t, nrm = frame(k)
        w = width_at(k)
        rim = min(plateau(cx + nrm[0] * s, cy + nrm[1] * s) for s in (-w - 30, w + 30))
        top = min(apex + rng.uniform(4.0, 7.0), rim - 3)
        arch(cx, cy, nrm, t, w + 3, 1.0, apex, top, rng.uniform(2.5, 4.0), 26)
        ARCHES.append((k, apex))

    # Two free-standing arches on the plateau, one on the course.
    FREE_K = 395
    (px, py), t, nrm = frame(FREE_K)
    w = width_at(FREE_K)
    free_at = (px + nrm[0] * (w + 45), py + nrm[1] * (w + 45))
    base = height(*free_at)
    arch(free_at[0], free_at[1], t, (-nrm[0], -nrm[1]), 6.0, base, base + 12.0, base + 15.5, 2.2, 5.0, free=True)
    (qx, qy), t2, n2 = frame(160)
    deco_at = (qx - n2[0] * (width_at(160) + 60), qy - n2[1] * (width_at(160) + 60))
    base2 = height(*deco_at)
    arch(deco_at[0], deco_at[1], t2, n2, 8.0, base2, base2 + 14.0, base2 + 18.0, 2.5, 6.0, free=True)

    # Hoodoos and cacti on the canyon floor, off the river line.
    deco = Builder('Hoodoos')
    CACTUS = hexcolor('#4f8a3a')
    for k in range(5, N, 11):
        (px, py), _, nrm = frame(k)
        side = rng.choice((-1, 1)) * (width_at(k) - 4)
        x, y = px + nrm[0] * side, py + nrm[1] * side
        if rng.random() < 0.45:
            h = 0.0
            for level in range(rng.randint(2, 4)):
                r = rng.uniform(1.0, 2.0)
                top = h + rng.uniform(2.5, 4.5)
                deco.oriented_box((x, y), rng.uniform(0, 3), (r, r), h, top, BANDS[(level + 2) % len(BANDS)], bottom=False)
                h = top
            deco.oriented_box((x, y), 0.3, (2.4, 2.4), h, h + 1.0, BANDS[0])
        else:
            deco.box(x - 0.3, y - 0.3, x + 0.3, y + 0.3, 0.0, 3.2, CACTUS)
            deco.box(x + 0.3, y - 0.2, x + 1.2, y + 0.2, 1.4, 1.8, CACTUS)
            deco.box(x + 0.8, y - 0.2, x + 1.2, y + 0.2, 1.8, 2.8, CACTUS)
    deco.finish()

    # The course: around the main canyon, under every arch; once up over
    # the rim through the free-standing arch and back down through a dive
    # gate.
    COUNT = 30
    ks = [round(n * N / COUNT) for n in range(COUNT)]
    for k, _ in ARCHES:
        nearest = min(range(1, COUNT), key=lambda n: abs(ks[n] - k))
        ks[nearest] = k
    lifts = [2, 5, 1, 7, 3, 2, 6, 1, 4, 8, 2, 5, 3, 1, 6, 2, 4, 7, 1, 3, 5, 2, 6, 3, 1, 4, 7, 2, 5, 3]
    under = dict(ARCHES)
    points = []
    for n, k in enumerate(ks):
        x, y = line[k]
        lift = lifts[n]
        if k in under:
            lift = min(lift, under[k] - 6.0)
        points.append((x, y, 0.0, lift))
    hop = min(range(COUNT), key=lambda n: abs(ks[n] - FREE_K))
    points[hop] = (free_at[0], free_at[1], base, 0.6)
    x, y = line[ks[(hop + 1) % COUNT]]
    points[(hop + 1) % COUNT] = (x, y, 0.0, 26.0, 'dive')
    gates(points, width=5.0, height=3.5, track='Loop')

    # Rim: the first quarter of the loop through its own frames, then up
    # over the inner rim, across the plateau (flags, a ladder, a rock arch)
    # and back down into the canyon through a dive gate.
    rim = []
    for n in range(9):
        x, y, base, lift = points[n][:4]
        nx, ny = points[n + 1][:2]
        rim.append({'at': (x, y), 'z': base + lift, 'style': 'natural', 'width': 5.0, 'height': 3.5,
                    'heading': math.atan2(ny - y, nx - x), 'start': n == 0})
    def inside(k, depth):
        (px, py), _, nrm = frame(k)
        return (px + nrm[0] * (width_at(k) + depth), py + nrm[1] * (width_at(k) + depth))
    (ex, ey), (fx, fy) = inside(200, 70), inside(590, 70)
    across = []
    for n in range(1, 7):
        t = n / 7
        # Across the plateau, bowed toward the middle.
        bx, by = ex + (fx - ex) * t, ey + (fy - ey) * t
        bow = math.sin(math.pi * t) * 0.25
        across.append((bx * (1 - bow), by * (1 - bow)))
    styles = ['gate', 'flag', 'ladder', 'arch', 'flag', 'gate']
    for n, (x, y) in enumerate(across):
        base = height(x, y)
        style = styles[n]
        stop = {'at': (x, y), 'z': base, 'floor': height}
        if style == 'flag':
            stop.update(style='flag', side='left' if n == 1 else 'right', reach=12.0)
        elif style == 'ladder':
            stop.update(style='ladder', rungs=3, same=True, z=base + 0.5)
        elif style == 'arch':
            px, py = across[n - 1]
            qx, qy = across[n + 1]
            way = math.atan2(qy - py, qx - px)
            arch(x, y, (math.cos(way + math.pi / 2), math.sin(way + math.pi / 2)), (math.cos(way), math.sin(way)),
                 7.0, base, base + 12.0, base + 15.0, 2.2, 5.0, free=True)
            stop = {'at': (x, y), 'style': 'natural', 'z': base + 0.5, 'width': 12.0, 'height': 10.0, 'heading': way}
        else:
            stop['z'] = base + 1.5
        rim.append(stop)
    x, y = line[608]
    rim.append({'at': (x, y), 'style': 'dive', 'z': 24.0})
    x, y, base, lift = points[29][:4]
    rim.append({'at': (x, y), 'z': base + lift, 'style': 'natural', 'width': 5.0, 'height': 3.5,
                'heading': math.atan2(line[0][1] - y, line[0][0] - x)})
    track('Rim', rim)

    # Side canyon: in at the mouth of the first side canyon, a flag
    # slalom up it to a turn at its narrow end, the same flags back down,
    # out through the mouth the other way, round a flag in the main canyon
    # and in again.
    path = branches[0]
    def along(i):
        (x, y, w), (nx, ny, _) = path[i], path[i + 1]
        return (x, y), math.atan2(ny - y, nx - x), w
    (mx, my), way, _ = along(6)
    side = [{'at': (mx, my), 'z': 0.8, 'heading': way}]
    for n, i in enumerate((15, 23, 31)):
        (x, y), way, _ = along(i)
        side.append({'at': (x, y), 'style': 'flag', 'side': 'left' if n % 2 == 0 else 'right', 'z': 0.0,
                     'reach': 7.0, 'heading': way})
    (x, y), way, _ = along(41)
    side.append({'at': (x, y), 'style': 'flag', 'side': 'right', 'z': 0.0, 'reach': 6.0, 'heading': way})
    for k in (3, 2, 1, 0):
        side.append({'repeat': k, 'reverse': True})
    (x, y), t, _ = frame(77)
    side.append({'at': (x, y), 'style': 'flag', 'side': 'right', 'z': 0.0, 'reach': 9.0,
                 'heading': math.atan2(t[1], t[0])})
    track('Side canyon', side)
    arches.finish()
    cx, cy = line[0]
    orbit(cx, cy, 48.0, 28.0)

# ----------------------------------------------------------- archipelago
def archipelago():
    HALF = 300.0
    OCEAN = hexcolor('#2b78c2')
    ground(HALF, OCEAN)
    rng = random.Random(33)
    # Islands: center, radius, peak; the volcano has a crater.
    ISLANDS = [
        ('main', -120, -80, 75, 30), ('volcano', 150, 130, 62, 40), ('twin_a', 130, -150, 40, 16),
        ('twin_b', 45, -205, 34, 13), ('reef', -200, 170, 26, 6), ('isle', 10, 60, 30, 12),
        ('north', -60, 210, 38, 20), ('east', 245, -30, 32, 14),
    ]
    STACKS = [(-10, -150), (220, 60), (-230, -10)]
    def noise(x, y):
        return (math.sin(x * 0.13 + y * 0.07) + math.sin(x * 0.05 - y * 0.11 + 1.7)) * 0.5
    def height(x, y):
        h = 0.0
        for name, cx, cy, r, peak in ISLANDS:
            d = math.hypot(x - cx, y - cy) / r
            if d >= 1:
                continue
            v = peak * (1 - d * d) ** 1.4 + 2.0 * noise(x, y) * (1 - d)
            if name == 'volcano':
                rim = 0.32
                if d < rim:
                    v = peak - 14 * (1 - d / rim) ** 0.7
            h = max(h, v)
        # Atoll: a low ring around a lagoon.
        d = math.hypot(x + 170, y + 230)
        if 26 < d < 42:
            h = max(h, 2.5 * math.sin((d - 26) / 16 * math.pi))
        return round(h, 1) if h > 0.7 else 0.0
    def color(avg, normal):
        if avg < 2.2:
            return hexcolor('#e6d49a')  # beach
        if normal.z < 0.65 or avg > 20:
            return hexcolor('#7b6e63') if avg < 30 else hexcolor('#5a4f49')
        return hexcolor('#4f9a3c') if avg < 10 else hexcolor('#3c7f34')
    h_at = terrain('Islands', HALF, 10.0, height, color)
    # Glowing crater floor.
    lava = Builder('Lava')
    lava.disc(150, 130, 7.5, 40 - 14 + 0.3, hexcolor('#ff6a1a'), sides=8)
    lava.finish()
    # Atoll lagoon: lighter water inside the ring.
    lagoon = Builder('Lagoon')
    lagoon.disc(-170, -230, 25, 0.03, hexcolor('#5cc3d6'), sides=12)
    lagoon.finish()

    # Sea stacks.
    rock = Builder('Sea stacks')
    for x, y in STACKS:
        h = 0.0
        r = rng.uniform(3, 5)
        for _ in range(3):
            top = h + rng.uniform(5, 9)
            rock.oriented_box((x, y), rng.uniform(0, 3), (r, r * 0.8), h, top, hexcolor('#6e6259'), bottom=False)
            h, r = top, r * 0.75
    rock.finish()

    # Palms on low ground.
    palms = Builder('Palms')
    TRUNK, FROND = hexcolor('#8a6a45'), [hexcolor('#2f8a3a'), hexcolor('#3fa046')]
    placed = 0
    while placed < 120:
        name, cx, cy, r, peak = rng.choice(ISLANDS[:4] + ISLANDS[5:])
        a, d = rng.uniform(0, 2 * math.pi), rng.uniform(0.3, 0.85) * r
        x, y = cx + d * math.cos(a), cy + d * math.sin(a)
        base = h_at(x, y)
        if not 1.0 < base < 10:
            continue
        lean = rng.uniform(0, 2 * math.pi)
        tx, ty, top = x + 1.2 * math.cos(lean), y + 1.2 * math.sin(lean), base + rng.uniform(5, 7)
        palms.oriented_box((x, y), lean, (0.2, 0.2), base - 0.3, base + 2.5, TRUNK, bottom=False)
        palms.oriented_box(((x + tx) / 2, (y + ty) / 2), lean, (0.18, 0.18), base + 2.5, top, TRUNK, bottom=False)
        leaf = rng.choice(FROND)
        for k in range(5):
            f = lean + 2 * math.pi * k / 5
            ex, ey = tx + 3.2 * math.cos(f), ty + 3.2 * math.sin(f)
            sx, sy = 0.6 * -math.sin(f), 0.6 * math.cos(f)
            palms.face([(tx, ty, top + 0.3), (ex + sx, ey + sy, top - 1.4), (ex - sx, ey - sy, top - 1.4)], leaf, (0, 0, 1), two=True)
        placed += 1
    palms.finish()

    # Village huts on the main island's shore.
    huts = Builder('Village')
    for k in range(9):
        a = -0.9 + k * 0.22
        x, y = -120 + 52 * math.cos(a), -80 + 52 * math.sin(a)
        base = h_at(x, y)
        wall = hexcolor(rng.choice(['#c9a46b', '#b88f5a', '#d6b47a']))
        for (ax, ay), (bx, by), out in (((x - 2, y - 2), (x + 2, y - 2), (0, -1, 0)), ((x + 2, y - 2), (x + 2, y + 2), (1, 0, 0)),
                                        ((x + 2, y + 2), (x - 2, y + 2), (0, 1, 0)), ((x - 2, y + 2), (x - 2, y - 2), (-1, 0, 0))):
            huts.face([(ax, ay, base - 0.5), (bx, by, base - 0.5), (bx, by, base + 2.5), (ax, ay, base + 2.5)], wall, out)
        huts.gable(x - 2.6, y - 2.6, x + 2.6, y + 2.6, base + 2.5, 2.2, wall, hexcolor('#8a6a3a'))
    huts.finish()

    # Lighthouse on the main island's western point: red and white bands.
    lx, ly = -185, -95
    base = h_at(lx, ly)
    lh = Builder('Lighthouse')
    level = base - 0.5
    for n in range(6):
        top = level + 3.0
        r = 2.6 - n * 0.18
        ring = [(lx + r * math.cos(2 * math.pi * k / 8), ly + r * math.sin(2 * math.pi * k / 8)) for k in range(8)]
        for k in range(8):
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 8]
            lh.face([(ax, ay, level), (bx, by, level), (bx, by, top), (ax, ay, top)],
                    hexcolor('#d93b3b') if n % 2 else hexcolor('#f2f2f2'), ((ax + bx) / 2 - lx, (ay + by) / 2 - ly, 0))
        level = top
    lh.oriented_box((lx, ly), 0.0, (1.6, 1.6), level, level + 2.2, hexcolor('#ffe066'))
    ring = [(lx + 2.2 * math.cos(2 * math.pi * k / 8), ly + 2.2 * math.sin(2 * math.pi * k / 8)) for k in range(8)]
    for k in range(8):
        (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 8]
        lh.face([(ax, ay, level + 2.2), (bx, by, level + 2.2), (lx, ly, level + 4.2)], hexcolor('#3a3a3a'), ((ax + bx) / 2 - lx, (ay + by) / 2 - ly, 0.5))
    lh.face([(x, y, level + 2.2) for x, y in reversed(ring)], hexcolor('#3a3a3a'), (0, 0, -1))
    lh.finish()

    # Suspension bridge between the twin islands.
    br = Builder('Bridge')
    (ax, ay), (bx, by) = (118, -165), (60, -190)
    heading = math.atan2(by - ay, bx - ax)
    length = math.hypot(bx - ax, by - ay)
    mx, my = (ax + bx) / 2, (ay + by) / 2
    DECK = 9.0
    br.oriented_box((mx, my), heading, (length / 2 + 6, 3.0), DECK, DECK + 0.6, hexcolor('#8f4a3a'))
    c, s_ = math.cos(heading), math.sin(heading)
    for t in (-0.32, 0.32):
        tx, ty = mx + c * length * t, my + s_ * length * t
        for side in (-1, 1):
            px, py = tx - s_ * 3.4 * side, ty + c * 3.4 * side
            br.oriented_box((px, py), heading, (0.5, 0.5), 0.0, 24.0, hexcolor('#c0392b'))
        br.oriented_box((tx, ty), heading + math.pi / 2, (2.9, 0.5), 21.0, 22.2, hexcolor('#c0392b'), ends=False)
    # Main cables as short sagging segments.
    for side in (-1, 1):
        pts = []
        for k in range(13):
            t = -0.32 + 0.64 * k / 12
            sag = 23.5 - 12 * (1 - (t / 0.32) ** 2)
            pts.append((mx + c * length * t - s_ * 3.4 * side, my + s_ * length * t + c * 3.4 * side, sag))
        for p, q in zip(pts, pts[1:]):
            cx_, cy_ = (p[0] + q[0]) / 2, (p[1] + q[1]) / 2
            seg = math.hypot(q[0] - p[0], q[1] - p[1]) / 2
            br.oriented_box((cx_, cy_), heading, (seg, 0.12), min(p[2], q[2]), max(p[2], q[2]) + 0.25, hexcolor('#d8d8d8'), bottom=False)
    br.finish()

    # Sailboats.
    boats = Builder('Boats')
    for x, y, yaw in ((-40, -10, 0.4), (90, 20, 2.0), (-150, 60, 1.2), (200, -90, -0.6), (20, 160, 2.8), (-70, -190, 0.9)):
        hull = hexcolor(rng.choice(['#f0f0f0', '#2e4d7a', '#b03a2e']))
        boats.oriented_box((x, y), yaw, (3.2, 1.1), 0.0, 1.0, hull, bottom=False)
        c, s_ = math.cos(yaw), math.sin(yaw)
        boats.oriented_box((x, y), yaw, (0.08, 0.08), 1.0, 8.5, hexcolor('#6b4f2a'), bottom=False)
        boats.face([(x + c * 0.15, y + s_ * 0.15, 1.6), (x + c * 0.15, y + s_ * 0.15, 8.2), (x - c * 3.0, y - s_ * 3.0, 1.6)],
                   hexcolor('#fafafa'), (-s_, c, 0), two=True)
    boats.finish()

    # Three tracks, gates 40-60 m apart: round the lighthouse island,
    # round the volcano and into its crater, and through the sea stacks
    # and under the bridge. Natural gates: sea arches, sea caves, pairs of
    # sea stacks.
    nature = Builder('Sea arches')
    STONE = [hexcolor('#6e6259'), hexcolor('#7d6f64'), hexcolor('#5f544c')]
    def stack_pair(x, y, heading, gap=7.0):
        yaw = heading + math.pi / 2
        for side in (-1, 1):
            r = rng.uniform(3.5, 4.5)
            px, py = x + math.cos(yaw) * side * (gap / 2 + r), y + math.sin(yaw) * side * (gap / 2 + r)
            h = -1.0
            for _ in range(3):
                top = h + rng.uniform(5, 8)
                nature.oriented_box((px, py), heading, (r, r * 0.85), h, top, rng.choice(STONE), bottom=False)
                h, r = top, r * 0.75
    def bisect(stops):
        """Each stop's way through: halfway between the ways in and out."""
        n = len(stops)
        for k, stop in enumerate(stops):
            if 'heading' in stop:
                continue
            (px, py), (x, y), (nx, ny) = stops[k - 1]['at'], stop['at'], stops[(k + 1) % n]['at']
            a_in, a_out = math.atan2(y - py, x - px), math.atan2(ny - y, nx - x)
            stop['heading'] = math.atan2(math.sin(a_in) + math.sin(a_out), math.cos(a_in) + math.cos(a_out))
        return stops
    def build(stops):
        """Natural gates get their rock."""
        for stop in stops:
            x, y = stop['at']
            kind = stop.pop('rock', None)
            if kind == 'stacks':
                stack_pair(x, y, stop['heading'])
            elif kind == 'arch':
                rock_arch(nature, x, y, stop['heading'], 10.0, 10.0, 3.0, 4.0, 0.0, STONE)
            elif kind == 'cave':
                rock_arch(nature, x, y, stop['heading'], 7.0, 7.0, 7.0, 12.0, 0.0, STONE)
        return stops
    def ring(cx, cy, plan):
        return [dict(at=(cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a))), **rest)
                for a, r, rest in plan]
    water = lambda x, y: h_at(x, y)
    GATE = lambda lift: {'z': lift, 'floor': water}
    FLAG_L = {'style': 'flag', 'side': 'left', 'z': 0.0, 'reach': 10.0, 'floor': water}
    FLAG_R = {**FLAG_L, 'side': 'right'}
    STACKS_GATE = {'style': 'natural', 'rock': 'stacks', 'z': 0.5, 'width': 9.0, 'height': 10.0}
    ARCH = {'style': 'natural', 'rock': 'arch', 'z': 0.5, 'width': 9.0, 'height': 8.5}
    lighthouse = ring(-120, -80, [
        (0, 80, GATE(0.0)), (30, 84, FLAG_L), (60, 84, GATE(3.0)),
        (90, 86, {'style': 'ladder', 'rungs': 3, 'same': True, 'z': 0.5, 'floor': water}),
        (120, 88, STACKS_GATE), (150, 86, GATE(2.0)), (185, 96, ARCH), (215, 88, FLAG_R),
        (245, 84, {'style': 'dive', 'z': 7.0, 'floor': water}), (275, 84, STACKS_GATE),
        (305, 82, GATE(3.0)), (335, 84, FLAG_L),
    ])
    volcano = ring(150, 130, [
        (-90, 72, GATE(0.0)), (-55, 76, FLAG_L), (-20, 74, STACKS_GATE), (15, 74, GATE(3.0)),
        (50, 74, {'style': 'ladder', 'rungs': 3, 'z': 0.5, 'floor': water}), (85, 76, ARCH),
        (120, 74, FLAG_R), (155, 74, GATE(4.0)), (190, 74, STACKS_GATE),
    ])
    # Up the slope and down into the crater.
    slope = (150 + 50 * math.cos(math.radians(225)), 130 + 50 * math.sin(math.radians(225)))
    volcano += [{'at': slope, 'z': h_at(*slope), 'floor': water},
                {'at': (150.0, 130.0), 'style': 'dive', 'z': 44.0, 'floor': water}]
    stacks = [
        {'at': (-15, -20), **GATE(0.0)}, {'at': (40, -20), **FLAG_L}, {'at': (68, -55), **STACKS_GATE},
        {'at': (100, -95), 'style': 'natural', 'rock': 'cave', 'z': 0.3, 'width': 7.0, 'height': 6.5},
        {'at': (89, -177.5), 'style': 'natural', 'z': 1.0, 'width': 30.0, 'height': 7.0},
        {'at': (95, -225), **GATE(2.0)}, {'at': (60, -255), **GATE(3.0)}, {'at': (0, -235), **STACKS_GATE},
        {'at': (-40, -185), 'style': 'ladder', 'rungs': 3, 'same': True, 'z': 0.5, 'floor': water},
        {'at': (-45, -125), **FLAG_R}, {'at': (-30, -70), 'style': 'dive', 'z': 7.0, 'floor': water},
    ]
    # Under the bridge: across it, flown south.
    bridge_way = math.atan2(-190 + 165, 60 - 118) + math.pi / 2
    stacks[4]['heading'] = bridge_way if math.sin(bridge_way) < 0 else bridge_way + math.pi
    # Slalom: a tight run north of the islands, flags left and right, a
    # turn round a flag, back through a sea arch and round another flag.
    slalom = [{'at': (-100.0, 135.0), **GATE(0.0), 'heading': 0.0}]
    for n, x in enumerate((-80.0, -64.0, -48.0, -32.0)):
        slalom.append({'at': (x, 135.0), **(FLAG_L if n % 2 == 0 else FLAG_R), 'reach': 7.0, 'heading': 0.0})
    slalom.append({'at': (-10.0, 135.0), **FLAG_L, 'reach': 8.0, 'heading': 0.0})
    slalom.append({'at': (-55.0, 158.0), **ARCH, 'heading': math.pi})
    slalom.append({'at': (-122.0, 150.0), **FLAG_L, 'reach': 8.0, 'heading': math.pi})
    for name, stops in (('Lighthouse', lighthouse), ('Volcano', volcano), ('Sea stacks', stacks), ('Slalom', slalom)):
        track(name, build(bisect(stops)), place_spawn=name == 'Lighthouse')
    nature.finish()
    orbit(-120, -80, 46.0, 34.0)

# --------------------------------------------------------------- skylands
def skylands():
    HALF = 250.0
    # The game's sky color (RGB565 0x8dfb): below is more sky, so the
    # islands float over nothing. The game then draws its boundary grid
    # on the floor too.
    ground(HALF, hexcolor('#8cbede'))
    rng = random.Random(7)
    GRASS = [hexcolor('#5cb848'), hexcolor('#4fa83f')]
    ROCK = [hexcolor('#8b7766'), hexcolor('#7a6858'), hexcolor('#6c5b4e')]
    islands = []

    WATER, FOAM = hexcolor('#4aa3df'), hexcolor('#bfe6fb')
    falls = Builder('Waterfalls')

    def island(name, cx, cy, top, r, sides=10, grass=None, dome=1.0, pond=False):
        """A floating island: a domed grassy top over a jagged rock cone.
        With `pond`, the top dips to a pond whose stream runs out to the
        rim and pours off the edge. Keeps its top and underside triangles,
        so things can stand on it or hang under it."""
        b = Builder(name)
        tops, unders = [], []
        rim = []
        for k in range(sides):
            a = 2 * math.pi * k / sides + rng.uniform(-0.1, 0.1)
            rr = r * rng.uniform(0.85, 1.1)
            rim.append((cx + rr * math.cos(a), cy + rr * math.sin(a), top + rng.uniform(-0.6, 0.6) * dome))
        mid_z = top + r * (0.06 if pond else 0.12) * dome
        mid = [(cx + (x - cx) * 0.55, cy + (y - cy) * 0.55, mid_z) for x, y, _ in rim]
        peak = (cx, cy, mid_z if pond else top + r * 0.18 * dome)
        g = grass or rng.choice(GRASS)
        out_k = rng.randrange(sides)  # the stream's side
        def lerp(p, q, t):
            return tuple(p[m] + (q[m] - p[m]) * t for m in range(3))
        for k in range(sides):
            a, bb = rim[k], rim[(k + 1) % sides]
            ma, mb = mid[k], mid[(k + 1) % sides]
            if not pond:
                # A plain dome: rim straight up to the peak.
                tops.append((a, bb, peak))
                b.face([a, bb, peak], g, (0, 0, 1))
                continue
            tops += [(a, bb, mb), (a, mb, ma), (ma, mb, peak)]
            if pond and k == out_k:
                # Grass, stream, grass, side by side.
                cuts = (0.0, 0.36, 0.64, 1.0)
                for n in range(3):
                    t0, t1 = cuts[n], cuts[n + 1]
                    piece = [lerp(a, bb, t0), lerp(a, bb, t1), lerp(ma, mb, t1), lerp(ma, mb, t0)]
                    b.face(piece, WATER if n == 1 else g, (0, 0, 1), flat=n == 1)
                fall = (lerp(a, bb, cuts[1]), lerp(a, bb, cuts[2]))
            else:
                b.face([a, bb, mb, ma], g, (0, 0, 1))
            b.face([ma, mb, peak], WATER if pond else g, (0, 0, 1), flat=pond)
        # Underside: two rings down to a tip.
        low = [(cx + (x - cx) * 0.6 + rng.uniform(-2, 2), cy + (y - cy) * 0.6 + rng.uniform(-2, 2), top - r * rng.uniform(0.35, 0.5)) for x, y, _ in rim]
        tip = (cx + rng.uniform(-3, 3), cy + rng.uniform(-3, 3), top - r * 1.0)
        for k in range(sides):
            a, bb = rim[k], rim[(k + 1) % sides]
            la, lb = low[k], low[(k + 1) % sides]
            out = ((a[0] + bb[0]) / 2 - cx, (a[1] + bb[1]) / 2 - cy, -0.3)
            b.face([bb, a, la, lb], rng.choice(ROCK), out)
            b.face([lb, la, tip], rng.choice(ROCK), out)
            unders += [(bb, a, la), (bb, la, lb), (lb, la, tip)]
        b.finish()
        if pond:
            # The waterfall: off the stream's lip, curving out and widening
            # as it falls, fading to spray. Two-sided sheets.
            p, q = fall
            ox, oy = (p[0] + q[0]) / 2 - cx, (p[1] + q[1]) / 2 - cy
            ol = math.hypot(ox, oy)
            ox, oy = ox / ol, oy / ol
            ax, ay = (q[0] - p[0]) / 2, (q[1] - p[1]) / 2
            mx, my = (p[0] + q[0]) / 2, (p[1] + q[1]) / 2
            lip = min(p[2], q[2])
            profile = ((0.0, 0.0, 1.0), (3.0, 1.6, 1.05), (10.0, 2.6, 1.2), (20.0, 3.0, 1.45))
            colors = (WATER, WATER, FOAM)
            for n in range(3):
                (d0, o0, w0), (d1, o1, w1) = profile[n], profile[n + 1]
                z0, z1 = lip - d0, max(lip - d1, 0.5)
                falls.face([(mx + ox * o0 - ax * w0, my + oy * o0 - ay * w0, z0), (mx + ox * o0 + ax * w0, my + oy * o0 + ay * w0, z0),
                            (mx + ox * o1 + ax * w1, my + oy * o1 + ay * w1, z1), (mx + ox * o1 - ax * w1, my + oy * o1 - ay * w1, z1)],
                           colors[n], (ox, oy, 0), flat=True, two=True)
        islands.append({'at': (cx, cy), 'top': top, 'r': r, 'pond': pond, 'tops': tops, 'unders': unders})

    def ground_at(x, y):
        """The island top under (x, y); 0 (the floor) over open sky."""
        found = [surface_at(i['tops'], x, y) for i in islands if math.hypot(x - i['at'][0], y - i['at'][1]) < i['r'] * 1.2]
        found = [z for z in found if z is not None]
        return max(found) if found else 0.0

    # Islands spread over the map, their tops from just above the floor
    # to 95 m, most of them low.
    spots = []
    while len(spots) < 30:
        x, y = rng.uniform(-HALF + 30, HALF - 30), rng.uniform(-HALF + 30, HALF - 30)
        r = rng.uniform(10, 24)
        if math.hypot(x, y) < 55:
            continue
        top = r + 3 + (95 - r - 3) * rng.random() ** 2
        if all(math.hypot(x - sx, y - sy) > r + sr + 18 or abs(top - st) > r + sr for sx, sy, st, sr in spots):
            spots.append((x, y, top, r))
    for n, (x, y, top, r) in enumerate(spots):
        island(f'Island {n}', x, y, top, r, pond=n < 12)

    # Castle island in the middle.
    BASE = 30.0  # the castle island's flat top
    island('Castle island', 0, 0, BASE, 40, sides=14, grass=hexcolor('#5cb848'), dome=0.0)
    castle_island = islands[-1]
    sky_islands = islands[:-1]
    castle = Builder('Castle')
    STONE, ROOF = hexcolor('#c8c2b6'), hexcolor('#3d5a8a')
    for x, y in ((-18, -18), (18, -18), (18, 18), (-18, 18)):
        ring = [(x + 3.5 * math.cos(2 * math.pi * k / 8), y + 3.5 * math.sin(2 * math.pi * k / 8)) for k in range(8)]
        for k in range(8):
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 8]
            castle.face([(ax, ay, BASE - 0.5), (bx, by, BASE - 0.5), (bx, by, BASE + 17), (ax, ay, BASE + 17)], STONE, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0))
        roof = [(x + 4.2 * math.cos(2 * math.pi * k / 8), y + 4.2 * math.sin(2 * math.pi * k / 8)) for k in range(8)]
        for k in range(8):
            (ax, ay), (bx, by) = roof[k], roof[(k + 1) % 8]
            castle.face([(ax, ay, BASE + 17), (bx, by, BASE + 17), (x, y, BASE + 24)], ROOF, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0.6))
        castle.face([(px, py, BASE + 17) for px, py in reversed(roof)], ROOF, (0, 0, -1))
    # Walls between towers, their ends inside the towers so no gap shows,
    # with a tall gateway in the south wall.
    for (ax, ay), (bx, by) in (((-16, 18), (16, 18)), ((18, -16), (18, 16)), ((-18, -16), (-18, 16))):
        heading = math.atan2(by - ay, bx - ax)
        castle.oriented_box(((ax + bx) / 2, (ay + by) / 2), heading, (math.hypot(bx - ax, by - ay) / 2, 1.0), BASE - 0.5, BASE + 9, STONE, ends=False)
    for ax, bx in ((-16.0, -4.0), (4.0, 16.0)):
        castle.oriented_box(((ax + bx) / 2, -18), 0.0, ((bx - ax) / 2, 1.0), BASE - 0.5, BASE + 9, STONE, ends=False)
    # The gateway's sides: the wall ends facing into the opening.
    for x, out in ((-4.0, 1), (4.0, -1)):
        castle.face([(x, -19, BASE - 0.5), (x, -17, BASE - 0.5), (x, -17, BASE + 9), (x, -19, BASE + 9)], STONE, (out, 0, 0))
    # The gateway's lintel spans between the wall ends, inset a little so
    # its faces never sit flush on theirs.
    castle.oriented_box((0, -18), 0.0, (4.2, 0.9), BASE + 6.5, BASE + 8.8, STONE, ends=False)
    castle.box(-7, -7, 7, 7, BASE - 0.5, BASE + 13, STONE, hexcolor('#a39b8c'))
    castle.finish()
    falls.finish()

    # Rope bridges between neighboring islands at about the same height.
    ropes = Builder('Rope bridges')
    PLANK = hexcolor('#8a6a45')
    bridges = []
    def rope_bridge(a, b):
        """Planks sagging from rim to rim; returns the ends."""
        (ax, ay), (bx, by) = a['at'], b['at']
        heading = math.atan2(by - ay, bx - ax)
        c, s_ = math.cos(heading), math.sin(heading)
        p = (ax + c * a['r'] * 0.8, ay + s_ * a['r'] * 0.8)
        q = (bx - c * b['r'] * 0.8, by - s_ * b['r'] * 0.8)
        p = (*p, ground_at(*p))
        q = (*q, ground_at(*q))
        n = 8
        sag = lambda t: -2.5 * math.sin(math.pi * t)
        for k in range(n):
            t0, t1 = k / n, (k + 1) / n
            x0, y0, z0 = [p[m] + (q[m] - p[m]) * t0 for m in range(3)]
            x1, y1, z1 = [p[m] + (q[m] - p[m]) * t1 for m in range(3)]
            z0, z1 = z0 + sag(t0), z1 + sag(t1)
            ropes.face([(x0 - s_ * 0.9, y0 + c * 0.9, z0), (x0 + s_ * 0.9, y0 - c * 0.9, z0),
                        (x1 + s_ * 0.9, y1 - c * 0.9, z1), (x1 - s_ * 0.9, y1 + c * 0.9, z1)],
                       PLANK, (0, 0, 1), two=True)
        bridges.append((a, b, p, q))
    def bridgeable(a, b, low=8, high=40, rise=8):
        gap = math.hypot(b['at'][0] - a['at'][0], b['at'][1] - a['at'][1]) - a['r'] - b['r']
        return low < gap < high and abs(a['top'] - b['top']) < rise
    for i, a in enumerate(sky_islands):
        for b in sky_islands[i + 1:]:
            if len(bridges) < 6 and bridgeable(a, b):
                rope_bridge(a, b)
    ropes.finish()

    rock = Builder('Sky rocks')
    LEDGE = [hexcolor('#8b7766'), hexcolor('#6c5b4e')]
    balloons = Builder('Balloons')
    def colors():
        return [hexcolor(c) for c in rng.sample(['#e74c3c', '#f1c40f', '#3498db', '#9b59b6', '#2ecc71', '#e67e22'], 2)]

    def clear_of_islands(x, y, z, margin=12):
        return all(math.hypot(x - i['at'][0], y - i['at'][1]) > i['r'] * 1.15 + margin
                   or not (i['top'] - i['r'] - margin < z < i['top'] + 15)
                   for i in islands)

    # Balloon track: from the castle gateway, gates hung under hot-air
    # balloons drifting in a ring around the castle, every third one a
    # dive gate, and back in through the gateway.
    # Out of the courtyard through the gateway, clockwise from the south
    # round to the east, then over the north wall and out again.
    stops = [{'at': (0.0, -18.0), 'z': BASE + 0.2, 'style': 'natural', 'width': 7.0, 'height': 6.0,
              'heading': -math.pi / 2, 'floor': ground_at}]
    for n in range(10):
        angle = -math.pi / 2 - 1.5 * math.pi * (n + 0.5) / 10
        for radius in (85, 100, 70, 115, 60):
            x, y = radius * math.cos(angle), radius * math.sin(angle)
            z = 40 + 22 * math.sin(n * 1.7)
            if clear_of_islands(x, y, z):
                break
        dive = n % 3 == 2
        # Envelope center to basket bottom is 8.25 m; ropes 3 m long.
        basket = balloon(balloons, x, y, z + (13.5 if dive else 15.0), colors())
        anchor = lambda px, py, basket=basket: basket
        if dive:
            stops.append({'at': (x, y), 'z': z, 'style': 'hang dive', 'anchor': anchor})
        else:
            stops.append({'at': (x, y), 'z': z, 'style': 'hang', 'anchor': anchor})
    # Back down to the gateway, through the last balloon toward it.
    track('Balloons', stops, place_spawn=True)

    # Castle: two tight laps round the castle in one. In through the
    # gateway, over the north wall through a frame on it, round the east
    # side (a flag, a ladder flown the same way three times, a flag), in
    # through the gateway and over the wall again, then round the west
    # side (a flag, a frame, a flag) and back to the gateway.
    castle_stops = [
        {'at': (0.0, -18.0), 'z': BASE + 0.2, 'style': 'natural', 'width': 7.0, 'height': 6.0,
         'heading': math.pi / 2, 'floor': ground_at},
        {'at': (0.0, 18.0), 'z': BASE + 9.0, 'floor': lambda x, y: BASE + 9.0, 'heading': math.pi / 2},
        {'at': (12.0, 27.0), 'style': 'flag', 'side': 'right', 'z': BASE, 'reach': 8.0,
         'heading': 0.0, 'floor': ground_at},
        {'at': (29.0, 0.0), 'style': 'ladder', 'rungs': 3, 'same': True, 'z': BASE + 0.5,
         'heading': -math.pi / 2, 'floor': ground_at},
        {'at': (12.0, -27.0), 'style': 'flag', 'side': 'right', 'z': BASE, 'reach': 8.0,
         'heading': math.pi, 'floor': ground_at},
        {'repeat': 0},
        {'repeat': 1},
        {'at': (-12.0, 27.0), 'style': 'flag', 'side': 'left', 'z': BASE, 'reach': 8.0,
         'heading': math.pi, 'floor': ground_at},
        {'at': (-29.0, 0.0), 'z': BASE, 'floor': ground_at, 'heading': -math.pi / 2},
        {'at': (-12.0, -27.0), 'style': 'flag', 'side': 'left', 'z': BASE, 'reach': 8.0,
         'heading': 0.0, 'floor': ground_at},
    ]
    track('Castle', castle_stops)

    # Island hop: gates on the islands themselves, visiting every island
    # by the shortest tour from the castle: standing on a top, hanging
    # under a rim, a rock arch on a top, a floating rock ring between
    # islands, under a rope bridge.
    def cost(a, b):
        return math.hypot(b['at'][0] - a['at'][0], b['at'][1] - a['at'][1]) + 0.5 * abs(b['top'] - a['top'])
    home = {'at': (0.0, 33.0), 'top': BASE}
    tour, left = [home], list(sky_islands)
    while left:
        nearest = min(left, key=lambda i: cost(tour[-1], i))
        tour.append(nearest)
        left.remove(nearest)
    improved = True
    while improved:
        improved = False
        for i in range(1, len(tour) - 1):
            for j in range(i + 1, len(tour)):
                a, b, c, e = tour[i - 1], tour[i], tour[j], tour[(j + 1) % len(tour)]
                if cost(a, c) + cost(b, e) < cost(a, b) + cost(c, e) - 1e-6:
                    tour[i:j + 1] = reversed(tour[i:j + 1])
                    improved = True
    # Leave the castle northward.
    if tour[1]['at'][1] < tour[-1]['at'][1]:
        tour[1:] = reversed(tour[1:])
    order = tour[1:]
    # A rope bridge on the hop, between the closest-matched neighbors, to
    # fly under.
    linked = [(a, b) for a, b, _, _ in bridges]
    pairs = [(order[n], order[n + 1]) for n in range(len(order) - 1)]
    if not any(pair in linked or pair[::-1] in linked for pair in pairs):
        fits = [pair for pair in pairs if bridgeable(*pair, low=12, high=50, rise=16)]
        if fits:
            rope_bridge(*min(fits, key=lambda pair: abs(pair[0]['top'] - pair[1]['top'])))
    under_bridge = None
    for a, b, p, q in bridges:
        if a in order and b in order and abs(order.index(a) - order.index(b)) == 1:
            under_bridge = (min(a, b, key=order.index), p, q)
            break
    stops = [{'at': (0.0, 33.0), 'z': BASE, 'floor': ground_at, 'heading': math.pi / 2}]
    kinds = ['stand', 'hang', 'arch', 'stand', 'ring', 'hang']
    for n, i in enumerate(order):
        cx, cy = i['at']
        nxt = order[(n + 1) % len(order)]['at'] if n + 1 < len(order) else (0.0, 33.0)
        heading = math.atan2(nxt[1] - cy, nxt[0] - cx)
        kind = kinds[n % len(kinds)]
        if kind == 'arch' and i['r'] < 14:
            kind = 'stand'
        if under_bridge and under_bridge[0] is i:
            # Under the rope bridge to the next island, across it.
            _, p, q = under_bridge
            mx, my = (p[0] + q[0]) / 2, (p[1] + q[1]) / 2
            deck = (p[2] + q[2]) / 2 - 2.5
            way = math.atan2(q[1] - p[1], q[0] - p[0]) + math.pi / 2
            px, py = stops[-1]['at']
            if math.cos(way) * (mx - px) + math.sin(way) * (my - py) < 0:
                way += math.pi
            stops.append({'at': (mx, my), 'z': deck - 8.0, 'style': 'natural', 'width': 16.0, 'height': 7.0, 'heading': way})
            continue
        # The way in and out of a gate on an island stays clear of it: 6 m
        # before and after the opening, and 0.5 m beside it.
        def corridor(x, y):
            for v in range(-6, 7):
                for u in (-3.0, 0.0, 3.0):
                    yield (x + v * math.cos(heading) - u * math.sin(heading),
                           y + v * math.sin(heading) + u * math.cos(heading))
        if kind == 'stand':
            # Near the rim toward the next island, raised on legs where the
            # top rises in front of or behind it.
            d = i['r'] * 0.75
            x, y = cx + d * math.cos(heading), cy + d * math.sin(heading)
            above = max((surface_at(i['tops'], px, py) or 0.0) for px, py in corridor(x, y)) + 0.8
            stops.append({'at': (x, y), 'z': max(ground_at(x, y), above), 'floor': ground_at, 'heading': heading})
        elif kind == 'hang':
            # Just past the rim toward the next island, hung from two
            # beams reaching out from the top, below the rim and below
            # wherever the underside dips in front of or behind it.
            d = i['r'] * 1.05 + 2.5
            x, y = cx + d * math.cos(heading), cy + d * math.sin(heading)
            ix, iy = cx + i['r'] * 0.6 * math.cos(heading), cy + i['r'] * 0.6 * math.sin(heading)
            beam = ground_at(ix, iy) + 0.1
            length = d + 0.4 - i['r'] * 0.6
            for u in (-2.65, 2.65):
                bx = (ix + x) / 2 - u * math.sin(heading) + 0.2 * math.cos(heading)
                by = (iy + y) / 2 + u * math.cos(heading) + 0.2 * math.sin(heading)
                rock.oriented_box((bx, by), heading, (length / 2, 0.15), beam, beam + 0.35, hexcolor('#6d4c2f'))
            unders = [z for z in (surface_at(i['unders'], px, py) for px, py in corridor(x, y)) if z is not None]
            low = min(unders + [beam - 1.5]) - 1.0
            stops.append({'at': (x, y), 'z': low - 0.3 - 3.5, 'style': 'hang', 'heading': heading,
                          'anchor': lambda px, py, beam=beam: beam})
        elif kind == 'arch':
            x, y = cx, cy
            base = ground_at(x, y) - 0.5
            rock_arch(rock, x, y, heading, 9.0, 8.0, 1.8, 3.0, base, LEDGE, segments=6)
            stops.append({'at': (x, y), 'z': base + 0.8, 'style': 'natural', 'width': 8.0, 'height': 7.0, 'heading': heading})
        else:
            # A rock ring floating off the island's edge, toward the next.
            d = i['r'] + 10
            x, y = cx + d * math.cos(heading), cy + d * math.sin(heading)
            z = i['top'] - 4
            rock_arch(rock, x, y, heading, 9.0, 9.0, 2.2, 3.0, z, LEDGE, full=True, segments=6)
            stops.append({'at': (x, y), 'z': z + 0.6, 'style': 'natural', 'width': 8.0, 'height': 8.0, 'heading': heading})
    # Long hops get a balloon gate halfway.
    k = 0
    while k < len(stops):
        (x0, y0), (x1, y1) = stops[k]['at'], stops[(k + 1) % len(stops)]['at']
        z0, z1 = stops[k]['z'], stops[(k + 1) % len(stops)]['z']
        length = math.hypot(x1 - x0, y1 - y0)
        if length > 85:
            mx, my, mz = (x0 + x1) / 2, (y0 + y1) / 2, max((z0 + z1) / 2, 12.0)
            side = (-(y1 - y0) / length, (x1 - x0) / length)
            for offset in (0, 15, -15, 30, -30):
                x, y = mx + side[0] * offset, my + side[1] * offset
                if clear_of_islands(x, y, mz, margin=10):
                    basket = balloon(balloons, x, y, mz + 15.0, colors())
                    stops.insert(k + 1, {'at': (x, y), 'z': mz, 'style': 'hang',
                                         'anchor': lambda px, py, basket=basket: basket})
                    break
        k += 1
    track('Islands', stops)
    rock.finish()
    balloons.finish()

    # Ambient balloons away from the courses.
    drift = Builder('Drifting balloons')
    for x, y, z in ((-150, -120, 30), (170, 40, 60), (-30, -170, 100)):
        if clear_of_islands(x, y, z):
            balloon(drift, x, y, z, colors())
    drift.finish()

    # Trees and ruins on the islands, standing on their tops, clear of the
    # castle and the gates.
    gate_spots = [stop['at'] for stop in stops] + [stop['at'] for stop in castle_stops]
    gate_spots += [(o.location.x, o.location.y) for o in bpy.data.objects if o.name.startswith('Gate ')]
    def open_spot(x, y, room):
        return all(math.hypot(x - gx, y - gy) > room for gx, gy in gate_spots)
    trees = Builder('Island trees')
    LEAF = [hexcolor('#2e7d32'), hexcolor('#388e3c')]
    for i in islands:
        cx, cy = i['at']
        castle_isle = i is castle_island
        for _ in range(int(i['r'] / 6) + (4 if castle_isle else 0)):
            for _try in range(12):
                a = rng.uniform(0, 2 * math.pi)
                d = rng.uniform(0.62, 0.8) * i['r'] if i['pond'] else rng.uniform(0.2, 0.75) * i['r']
                if castle_isle:
                    d = rng.uniform(27, 34)
                x, y = cx + d * math.cos(a), cy + d * math.sin(a)
                base = surface_at(i['tops'], x, y)
                if base is not None and open_spot(x, y, 8):
                    trees.pine(x, y, base - 0.3, rng.uniform(0.8, 1.3), rng.choice(LEAF), hexcolor('#6d4c2f'))
                    break
    trees.finish()
    ruins = Builder('Ruins')
    for i in sky_islands[12:20]:
        cx, cy = i['at']
        if not open_spot(cx, cy, 12):
            continue
        for k in range(6):
            a = 2 * math.pi * k / 6
            x, y = cx + 5 * math.cos(a), cy + 5 * math.sin(a)
            base = surface_at(i['tops'], x, y) or i['top']
            ruins.box(x - 0.5, y - 0.5, x + 0.5, y + 0.5, base - 0.4, base + rng.choice([2.0, 3.5, 5.0]), hexcolor('#e3dccd'))
    ruins.finish()
    orbit(0, -60, 52.0, 30.0)

# ---------------------------------------------------------------- garage
def garage():
    """A four-level parking garage in a downtown block: race in through the
    ground floor, up every ramp, across the roof deck, then out over the
    streets and through a skybridge between two towers."""
    HALF = 150.0
    ASPHALT = hexcolor('#4a4d52')
    ground(HALF, ASPHALT)
    rng = random.Random(5)
    SIDEWALK, GRASS = hexcolor('#a7a9ac'), hexcolor('#4f9a3a')
    FLAT = 0.02
    def pieces(a, b, step=10.0):
        """`a..b` cut at chunk borders, every `step` meters. A long face
        goes to the chunk under its center with all its corners, so long
        faces cut first spread their corners over the chunks they cross
        instead of piling them into one. Every piece is a polygon to draw,
        though, so pieces are as long as the vertex limit allows."""
        cuts = [a] + [step * k for k in range(math.floor(a / step) + 1, math.ceil(b / step))] + [b]
        return list(zip(cuts, cuts[1:]))

    # Blocks between 12 m streets.
    XS = [(-150, -128), (-116, -72), (-60, 60), (72, 116), (128, 150)]
    YS = [(-150, -108), (-96, -32), (-20, 40), (52, 108), (120, 150)]
    walks = Builder('Sidewalks')
    for x0, x1 in XS:
        for y0, y1 in YS:
            # Flat on the ground: a curb's sides would be thousands of
            # polygons too thin to see.
            W = 3.0
            for a, b in pieces(x0, x1):
                walks.flat(a, y0, b, y0 + W, FLAT, SIDEWALK)
                walks.flat(a, y1 - W, b, y1, FLAT, SIDEWALK)
            for a, b in pieces(y0 + W, y1 - W):
                walks.flat(x0, a, x0 + W, b, FLAT, SIDEWALK)
                walks.flat(x1 - W, a, x1, b, FLAT, SIDEWALK)
    walks.finish()

    # ---- the garage: x -50..50, y -14..12; decks every 5 m.
    X0, X1, Y0, Y1 = -50.0, 50.0, -14.0, 12.0
    STALL_S, AISLE, STALL_N, LANE = (-14.0, -8.5), (-8.5, -1.5), (-1.5, 4.0), (4.0, 12.0)
    STOREY, SLAB = 5.0, 0.5
    DECKS = (5.0, 10.0, 15.0)
    LEVEL_COLORS = [hexcolor(c) for c in ('#2f6fd0', '#2fa35a', '#e08a1f', '#d23a3a')]
    CONCRETE, UNDER, COLUMN = hexcolor('#9c9b97'), hexcolor('#c4c1ba'), hexcolor('#cfcac0')
    PAINT, STALLS = hexcolor('#eeeeea'), hexcolor('#86857f')
    # Ramps in the lane: (low x, high x, low z). Each deck's lane has a hole
    # over the ramp that arrives at it.
    RAMPS = ((45.0, 15.0, 0.0), (-45.0, -15.0, 5.0), (45.0, 15.0, 10.0))
    def hole(z):
        return next(((min(a, b), max(a, b)) for a, b, low in RAMPS if low + STOREY == z), None)
    PITCH = 2.5  # stall width
    g = Builder('Garage')
    for z in DECKS:
        cut = hole(z)
        bands = (STALL_S, AISLE, STALL_N, LANE)
        for y0, y1 in bands:
            # Stall rows a shade darker than the driving lanes. Painted
            # lines would be two polygons a stall, too many with the whole
            # garage in view from above.
            spans = [(X0, X1)]
            if (y0, y1) == LANE and cut:
                spans = [(X0, cut[0]), (cut[1], X1)]
            color = STALLS if (y0, y1) in (STALL_S, STALL_N) else CONCRETE
            for xa, xb in (p for span in spans for p in pieces(*span)):
                g.face([(xa, y0, z), (xb, y0, z), (xb, y1, z), (xa, y1, z)], color, (0, 0, 1), flat=True)
        # Underside: one face per band, around the hole.
        under = z - SLAB
        for y0, y1 in bands:
            spans = [(X0, X1)]
            if (y0, y1) == LANE and cut:
                spans = [(X0, cut[0]), (cut[1], X1)]
            for xa, xb in (p for span in spans for p in pieces(*span)):
                g.face([(xa, y0, under), (xa, y1, under), (xb, y1, under), (xb, y0, under)], UNDER, (0, 0, -1))
        if cut:
            # The hole's edges, and a rail on its open side.
            for x, out in ((cut[0], 1), (cut[1], -1)):
                g.face([(x, LANE[0], under), (x, LANE[1], under), (x, LANE[1], z), (x, LANE[0], z)], CONCRETE, (out, 0, 0))
            for xa, xb in pieces(*cut):
                g.box(xa, LANE[0], xb, LANE[0] + 0.25, z, z + 1.0, LEVEL_COLORS[DECKS.index(z) + 1])
                g.face([(xb, LANE[0], under), (xa, LANE[0], under), (xa, LANE[0], z), (xb, LANE[0], z)], CONCRETE, (0, 1, 0))
        # Parapets around the deck, banded in the level's color.
        color = LEVEL_COLORS[DECKS.index(z) + 1]
        T = 0.3
        # A ring of wall around the deck's edge, in chunk pieces: outer and
        # inner faces, concrete with a band of the level color, and a top.
        ring = [(X0 - 0.1, Y0 - 0.1), (X1 + 0.1, Y0 - 0.1), (X1 + 0.1, Y1 + 0.1), (X0 - 0.1, Y1 + 0.1)]
        inside = [(X0 + T, Y0 + T), (X1 - T, Y0 + T), (X1 - T, Y1 - T), (X0 + T, Y1 - T)]
        top = z + 1.05
        levels = ((under - 0.1, z + 0.75, CONCRETE), (z + 0.75, top, color))
        for k in range(4):
            (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 4]
            (px, py), (qx, qy) = inside[k], inside[(k + 1) % 4]
            along_x = ay == by
            span = (ax, bx) if along_x else (ay, by)
            inner = (px, qx) if along_x else (py, qy)
            def at(u, edge, fixed, ends):
                # Point at `u` along this side, clamped to that edge's ends.
                lo, hi = min(ends), max(ends)
                u = min(max(u, lo), hi)
                return (u, fixed) if along_x else (fixed, u)
            for u0, u1 in pieces(min(span), max(span), 20.0):
                if span[0] > span[1]:
                    u0, u1 = u1, u0
                o0, o1 = at(u0, 0, ay if along_x else ax, span), at(u1, 0, ay if along_x else ax, span)
                i0, i1 = at(u0, 1, py if along_x else px, inner), at(u1, 1, py if along_x else px, inner)
                out = ((ax + bx) / 2 - (X0 + X1) / 2, (ay + by) / 2 - (Y0 + Y1) / 2, 0)
                for z0, z1, c in levels:
                    g.face([(*o0, z0), (*o1, z0), (*o1, z1), (*o0, z1)], c, out)
                g.face([(*i1, under - 0.1), (*i0, under - 0.1), (*i0, top), (*i1, top)], CONCRETE, (-out[0], -out[1], 0))
                g.face([(*o0, top), (*o1, top), (*i1, top), (*i0, top)], color, (0, 0, 1))
    # Columns on three lines, every 10 m between chunk borders (a column on
    # a border would count in both chunks), on the ground floor and between
    # decks.
    floors = (0.0,) + DECKS[:-1]
    for z in floors:
        top = z + STOREY - SLAB
        for x in range(-45, 46, 10):
            for y in (Y0 + 0.5, LANE[0]):
                # Sides only: the ends are inside the slabs.
                c = [(x - 0.3, y - 0.3), (x + 0.3, y - 0.3), (x + 0.3, y + 0.3), (x - 0.3, y + 0.3)]
                for k in range(4):
                    (ax, ay), (bx, by) = c[k], c[(k + 1) % 4]
                    g.face([(ax, ay, z), (bx, by, z), (bx, by, top), (ax, ay, top)], COLUMN, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0))
    # Ramps: a sloped slab with curbs.
    for ra, rb, rlow in RAMPS:
        y0, y1 = LANE[0] + 0.4, LANE[1] - 0.9
        color = LEVEL_COLORS[int(rlow / STOREY) + 1]
        def top(x):
            return rlow + STOREY * (x - ra) / (rb - ra)
        def under(x):
            return rlow + (STOREY - SLAB) * (x - ra) / (rb - ra)
        up = 1 if rb > ra else -1  # the way up, along x
        for xa, xb in pieces(min(ra, rb), max(ra, rb)):
            g.face([(xa, y0, top(xa)), (xb, y0, top(xb)), (xb, y1, top(xb)), (xa, y1, top(xa))], CONCRETE, (-up * 0.17, 0, 1))
            g.face([(xa, y0, under(xa)), (xb, y0, under(xb)), (xb, y1, under(xb)), (xa, y1, under(xa))], UNDER, (up * 0.17, 0, -1))
            for y, out in ((y0, -1), (y1, 1)):
                g.face([(xa, y, under(xa)), (xb, y, under(xb)), (xb, y, top(xb)), (xa, y, top(xa))], CONCRETE, (0, out, 0))
                # Curb wall along the edge.
                inner = y - out * 0.25
                for wy, o in ((y, out), (inner, -out)):
                    g.face([(xa, wy, top(xa)), (xb, wy, top(xb)), (xb, wy, top(xb) + 0.8), (xa, wy, top(xa) + 0.8)], color, (0, o, 0))
                g.face([(xa, y, top(xa) + 0.8), (xb, y, top(xb) + 0.8), (xb, inner, top(xb) + 0.8), (xa, inner, top(xa) + 0.8)], color, (0, 0, 1))
    # Lights under each deck along the aisle.
    LIGHT = hexcolor('#fffbe0')
    for z in DECKS:
        for x in range(-45, 46, 10):
            g.face([(x - 0.6, -5.15, z - SLAB - 0.1), (x - 0.6, -4.85, z - SLAB - 0.1), (x + 0.6, -4.85, z - SLAB - 0.1), (x + 0.6, -5.15, z - SLAB - 0.1)], LIGHT, (0, 0, -1), flat=True)
    g.finish()

    # Stair tower at the west end, rising above the roof, with a big P.
    t = Builder('Stair tower')
    t.box(-58, -14.5, -50.4, -8.9, 0.0, 22.0, hexcolor('#d8d2c4'), hexcolor('#6d7178'))
    t.box(-58.4, -14.2, -58.0, -9.2, 15.0, 20.5, hexcolor('#2f6fd0'))
    # The P's strokes, seen from the west: (left, right, bottom, top) in
    # meters from the sign's center, rightward is -y.
    for u0, u1, z0, z1 in ((-1.4, -0.6, 15.8, 19.8), (-0.6, 1.0, 19.0, 19.8), (-0.6, 1.0, 17.6, 18.4), (0.6, 1.4, 18.4, 19.0)):
        t.box(-58.7, -11.7 - u1, -58.4, -11.7 - u0, z0, z1, PAINT)
    t.finish()

    # Parked cars: a body and a cabin. Stalls by the turnarounds stay empty.
    CARS = ['#c0392b', '#2980b9', '#ecf0f1', '#2c3e50', '#7f8c8d', '#f39c12', '#16a085', '#8e44ad', '#d35400', '#bdc3c7']
    cars = Builder('Cars')
    GLASS = hexcolor('#33414f')
    ground_cars = []  # (x, stall row) on the ground floor
    for z, chance in ((0.0, 0.25), (5.0, 0.2), (10.0, 0.2), (15.0, 0.12)):
        for n in range(int((X1 - X0) / PITCH)):
            x = X0 + (n + 0.5) * PITCH
            if abs(x) > 44:
                continue
            for (y0, y1), facing in ((STALL_S, 1), (STALL_N, -1)):
                if rng.random() > chance:
                    continue
                color = hexcolor(rng.choice(CARS))
                cy = (y0 + y1) / 2 - facing * 0.3
                if z == 0.0:
                    ground_cars.append((x, y0))
                # A wedge: body sides tapering up to a glass roof. Five
                # faces; a car is a few pixels on screen.
                body = [(x - 0.9, cy - 2.2), (x + 0.9, cy - 2.2), (x + 0.9, cy + 2.2), (x - 0.9, cy + 2.2)]
                ry = cy - facing * 0.4
                roof = [(x - 0.75, ry - 1.0), (x + 0.75, ry - 1.0), (x + 0.75, ry + 1.0), (x - 0.75, ry + 1.0)]
                low, top = z + 0.3, z + 1.45
                for k in range(4):
                    (ax, ay), (bx, by) = body[k], body[(k + 1) % 4]
                    (px, py), (qx, qy) = roof[k], roof[(k + 1) % 4]
                    out = ((ax + bx) / 2 - x, (ay + by) / 2 - cy, 0.3)
                    cars.face([(ax, ay, low), (bx, by, low), (qx, qy, top), (px, py, top)], color, out)
                cars.face([(px, py, top) for px, py in roof], GLASS, (0, 0, 1))
    cars.finish()

    # Light poles on the roof deck.
    poles = Builder('Roof lights')
    for x in range(-35, 46, 20):
        for y in (STALL_S[0] + 0.8,):
            poles.box(x - 0.1, y - 0.1, x + 0.1, y + 0.1, 15.0, 21.0, hexcolor('#2f3236'))
            poles.box(x - 0.4, y - 0.4, x + 0.4, y + 0.4, 21.0, 21.4, LIGHT)
    poles.finish()

    # A park north of the garage.
    park = Builder('Park')
    for a, b in pieces(-55, 55):
        park.flat(a, 17, b, 35, FLAT, GRASS)
    for k in range(14):
        park.tree(rng.uniform(-50, 50), rng.uniform(20, 32), 0.0, rng.uniform(0.8, 1.2), hexcolor(rng.choice(['#2e7d32', '#388e3c'])), hexcolor('#6d4c2f'))
    park.finish()

    # ---- downtown towers, window bands cut into the walls.
    WALLS = ['#c9c2b8', '#b8c4cc', '#d9b38c', '#9fa8b3', '#c7a9a0', '#e0d6c3', '#8f9ba6', '#a3b8a0']
    WINDOW = hexcolor('#2b3a4a')
    towers = []  # (xa, ya, xb, yb, height, has a roof box)
    def tower(name, xa, ya, xb, yb, height, wall=None):
        b = Builder(name)
        wall = wall or hexcolor(rng.choice(WALLS))
        b.face([(xa, ya, height), (xb, ya, height), (xb, yb, height), (xa, yb, height)], hexcolor('#5b5f66'), (0, 0, 1))
        cuts = [0.15]
        for level in range(4, int(height) - 1, 6):
            cuts += [float(level), level + 2.2]
        cuts.append(height)
        for (ax, ay), (bx, by), outward in (((xa, ya), (xb, ya), (0, -1, 0)), ((xb, ya), (xb, yb), (1, 0, 0)),
                                            ((xb, yb), (xa, yb), (0, 1, 0)), ((xa, yb), (xa, ya), (-1, 0, 0))):
            for n, (z0, z1) in enumerate(zip(cuts, cuts[1:])):
                b.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], WINDOW if n % 2 else wall, outward)
        box = height > 30 and rng.random() < 0.5
        if box:
            cx, cy = (xa + xb) / 2, (ya + yb) / 2
            b.box(cx - 2, cy - 2, cx + 2, cy + 2, height, height + 3, hexcolor('#8a8f96'))
        towers.append((xa, ya, xb, yb, height, box))
        b.finish()
    # The skybridge towers, then the rest of downtown.
    tower('Bridge tower west', 38, 66, 58, 94, 34.0)
    tower('Bridge tower east', 74, 66, 98, 92, 40.0)
    count = 0
    for x0, x1 in XS:
        for y0, y1 in YS:
            if (x0, y0) == (-60, -20):
                continue  # the garage block
            lot = (x0 + 4, y0 + 4, x1 - 4, y1 - 4)
            nx, ny = math.ceil((x1 - x0) / 60), math.ceil((y1 - y0) / 60)
            gap = 6.0
            cw, ch = (lot[2] - lot[0] - gap * (nx - 1)) / nx, (lot[3] - lot[1] - gap * (ny - 1)) / ny
            for i in range(nx):
                for j in range(ny):
                    xa, ya = lot[0] + i * (cw + gap), lot[1] + j * (ch + gap)
                    xb, yb = xa + cw, ya + ch
                    # Keep the skybridge towers' lots and the street they span clear.
                    if xb > 34 and xa < 100 and yb > 62 and ya < 98:
                        continue
                    near = max(abs((xa + xb) / 2), abs((ya + yb) / 2))
                    # Low-rise at the edge and here and there: from up high
                    # the whole map is in view, and every window band is a
                    # polygon.
                    if near > 120 or rng.random() < 0.4:
                        height = rng.uniform(8, 13)
                    else:
                        height = rng.uniform(18, 52)
                    tower(f'Tower {count}', xa, ya, xb, yb, round(height / 6) * 6 + 0.5)
                    count += 1

    # The skybridge: deck, roof and corner posts, open sides, at 20 m.
    bridge = Builder('Skybridge')
    BX0, BX1, BY0, BY1, BZ = 58.0, 74.0, 77.0, 83.0, 20.0
    steel = hexcolor('#d9dde2')
    bridge.box(BX0, BY0, BX1, BY1, BZ - 0.6, BZ, hexcolor('#7d848c'), bottom=True)
    bridge.box(BX0, BY0, BX1, BY1, BZ + 4.0, BZ + 4.6, hexcolor('#3f6f9a'), bottom=True)
    for x in (BX0 + 0.2, BX1 - 0.2):
        for y in (BY0 + 0.2, BY1 - 0.2):
            bridge.box(x - 0.15, y - 0.15, x + 0.15, y + 0.15, BZ, BZ + 4.0, steel)
    bridge.finish()

    # The course. Inside, gates stand on the floor, sized to fit under the decks, and each
    # stands in its own chunk to stay under the vertex limit.
    course = [
        (-60.5, -5, 0, 1.0),           # start, on the street, into the ground floor
        (-25, -5, 0, 0),
        (22, -5, 0, 0),
        (35, 8, 5 * (45 - 35) / 30, 0),  # up the first ramp
        (-5, -5, 5, 0),
        (-35, 8, 5 + 5 * (45 - 35) / 30, 0),  # second ramp
        (15, -5, 10, 0),
        (27, 8, 10 + 5 * (45 - 27) / 30, 0),  # third ramp
        (-15, -5, 15, 1.0),            # roof deck
        (-66, 46, 0, 10, 'dive'),      # off the roof, down to the street
        (-66, 100, 0, 3),
        (0, 114, 0, 4),
        (66, 80, BZ, 0.6),             # through the skybridge
        (66, 30, 0, 5),
        (20, -26, 0, 3),
        (-40, -26, 0, 2),
    ]
    gates(course, width=4.0, height=2.6, track='Garage')

    # Rooftops: from the garage roof, clockwise over downtown from tower
    # top to tower top, with a dive gate down a street on long hops and
    # under the skybridge, back to the garage roof.
    streets_x, streets_y = (-122, -66, 66, 122), (-102, -26, 46, 114)
    def angle(p):
        return (-math.atan2(p[1], p[0])) % (2 * math.pi)
    tall = [t for t in towers[2:] if t[4] >= 24]
    tops = []
    for xa, ya, xb, yb, h, box in tall:
        cx, cy = (xa + xb) / 2, (ya + yb) / 2
        r = math.hypot(cx, cy)
        if 50 < r < 125:
            tops.append({'at': (cx + (6.0 if box else 0.0), cy), 'z': h, 'floor': (lambda h: lambda x, y: h)(h)})
    tops.sort(key=lambda stop: angle(stop['at']))
    # Every other tower round the ring, at most a dozen.
    tops = tops[::max(1, len(tops) // 10)]
    tops.append({'at': (66.0, 80.0), 'style': 'natural', 'z': 2.0, 'width': 11.0, 'height': 16.0, 'heading': -math.pi / 2})
    tops.sort(key=lambda stop: angle(stop['at']))
    roofs = [{'at': (35.0, 0.0), 'z': 15.0, 'floor': lambda x, y: 15.0, 'heading': 0.0}] + tops
    stops = []
    for k, stop in enumerate(roofs):
        stops.append(stop)
        (x0, y0), (x1, y1) = stop['at'], roofs[(k + 1) % len(roofs)]['at']
        if math.hypot(x1 - x0, y1 - y0) > 80:
            # Down to the street crossing nearest halfway, through a dive gate.
            mx, my = (x0 + x1) / 2, (y0 + y1) / 2
            cx = min(streets_x, key=lambda v: abs(v - mx))
            cy = min(streets_y, key=lambda v: abs(v - my))
            if all(math.hypot(cx - p[0], cy - p[1]) > 20 for p in course):
                stops.append({'at': (float(cx), float(cy)), 'style': 'dive', 'z': 12.0})
    track('Rooftops', stops)

    # Ground floor: in through the start frame, a flag slalom down the
    # aisle through the second frame, out between two columns where no
    # car is parked, and back round through the Garage track's last two
    # frames.
    def reuse(n, **more):
        x, y, base, lift = course[n][:4]
        nx, ny = course[(n + 1) % len(course)][:2]
        return {'at': (x, y), 'z': base + lift, 'style': 'natural', 'width': 4.0, 'height': 2.6,
                'heading': math.atan2(ny - y, nx - x), **more}
    flag = lambda x, side: {'at': (x, -5.0), 'style': 'flag', 'side': side, 'z': 0.0, 'reach': 3.2, 'height': 4.0, 'heading': 0.0}
    out = min((x for x in range(-30, 41, 10) if x > 10 and not any(abs(cx - x) < 3.5 and row == STALL_S[0] for cx, row in ground_cars)),
              default=30)
    track('Ground floor', [
        reuse(0, start=True), flag(-43.0, 'left'), reuse(1), flag(-9.0, 'right'), flag(6.0, 'left'),
        {'at': (float(out), Y0 + 0.5), 'style': 'natural', 'z': 0.3, 'width': 8.0, 'height': 4.0, 'heading': -math.pi / 2},
        reuse(14), reuse(15),
    ])
    orbit(0, 0, 32.0, 70.0)

def citytracks():
    """Names the city's course Streets and adds it flown backwards."""
    markers = sorted((o for o in bpy.data.objects if o.type == 'EMPTY' and o.name.startswith('Gate ')
                      and o.name[5:].isdigit()), key=lambda o: o.name)
    count = len(markers)
    for k, m in enumerate(markers):
        reverse = m.copy()
        m.name = f'Gate Streets {k + 1:02d}'
        # Gate 1 still starts; the rest in reverse order, flown the other way.
        reverse.name = f'Gate Reverse {(count - k) % count + 1:02d}'
        reverse.rotation_euler.z += math.pi
        collections['Gates'].objects.link(reverse)

{'town': town, 'mountains': mountains, 'canyon': canyon, 'archipelago': archipelago, 'skylands': skylands, 'garage': garage, 'citytracks': citytracks}[kind]()
finish_file()
