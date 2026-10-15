# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Drone City world generator: builds the generated worlds' .blend files.

    blender -b --factory-startup --python assets/drone_city/generate.py -- <world> <out.blend>

<world> is one of town, mountains, canyon, archipelago, skylands, garage,
journey_city, journey_subway, journey_caves.
Each is seeded, so the same script makes the same world. Then run
`cargo xtask drone-city` to convert the .blend files for the game.

The city is not generated: city.blend is the Pico3D city, patched by hand.

    blender -b --factory-startup --python assets/drone_city/generate.py -- citytracks city.blend <out.blend>

names its unnamed course `Streets` and adds `Reverse`, the same gates flown
the other way. It leaves a city whose tracks are already named alone.
"""
import bpy, bmesh, math, random, sys
from mathutils import Matrix, Vector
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

class Lit(list):
    """A color that glows: drawn as is, even at night."""

# While set, everything built is turned to night but `Lit` colors.
NIGHT = [False]
def night(c):
    return [min(1.0, ch * 0.3 + t) for ch, t in zip(c, (0.015, 0.025, 0.07))]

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
        if isinstance(color, Lit):
            c = color
        else:
            c = color if flat else shade(color, face.normal)
            if NIGHT[0]:
                c = night(c)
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

def preview(x, y, z, heading):
    """Where the menu preview stands, looking along `heading` (radians
    from +X); without one the converter picks the most open spot."""
    obj = bpy.data.objects.new('Preview', None)
    obj.empty_display_type = 'ARROWS'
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

def journey_sprint(name, stops):
    """One-way checkpoints may live in another world's coordinates."""
    for index,(world,opening,way,half_w,half_h) in enumerate(stops,1):
        obj=bpy.data.objects.new(f'Sprint {name} {index:02d}',None)
        obj.empty_display_type='CUBE'
        obj['world']=world
        if isinstance(opening,str):
            obj['gate' if opening.startswith('Gate ') else 'portal']=opening
            obj['reverse']=way in ('up','reverse')
        else:
            obj.location=opening
        heading=float(way) if isinstance(way,(float,int)) else 0.
        tilt={'up':math.pi/2,'down':-math.pi/2}.get(way,0.)
        obj.rotation_euler=(tilt,0.,heading-math.pi/2)
        obj.scale=(half_w,.5,half_h)
        collections['Gates'].objects.link(obj)

def stage_track(name, stops, frame_color=None, natural=()):
    """A race through tunnels and halls: each stop (x, y, z, way, half
    width, half height) is a gate frame round its opening, `way` a
    heading in radians or 'up' or 'down' for a gate in a shaft. The
    opening's center is (x, y, z)."""
    frames = Builder(f'Gate frames {name}')
    color = frame_color or GATE_COLOR
    for n, (x, y, z, way, hw, hh, *via) in enumerate(stops, 1):
        # Points the drawn course passes after this gate (stairs, corners).
        for k, (vx, vy, vz) in enumerate(via[0] if via else [], 1):
            v = bpy.data.objects.new(f'Via {name} {n:02d}.{k}', None)
            v.empty_display_type = 'SPHERE'
            v.location = (vx, vy, vz)
            collections['Gates'].objects.link(v)
        m = bpy.data.objects.new(f'Gate {name} {n:02d}', None)
        m.empty_display_type = 'CUBE'
        m.location = (x, y, z)
        heading = way if isinstance(way, float) else 0.0
        tilt = {'up': math.pi / 2, 'down': -math.pi / 2}.get(way, 0.0)
        m.rotation_euler = (tilt, 0.0, heading - math.pi / 2)
        m.scale = (hw, 0.5, hh)
        collections['Gates'].objects.link(m)
        if n in natural:
            continue
        if isinstance(way, float):
            ax = Vector((math.sin(heading), -math.cos(heading), 0.0)) * hw
            up = Vector((0.0, 0.0, hh))
        else:
            ax = Vector((hw, 0.0, 0.0))
            up = Vector((0.0, hh, 0.0))
        c = Vector((x, y, z))
        corners = [c - ax - up, c + ax - up, c + ax + up, c - ax + up]
        for k in range(4):
            beam(frames, tuple(corners[k]), tuple(corners[(k + 1) % 4]), 0.35, color if k % 2 else GATE_DARK)
    frames.finish()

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
            for index, point in enumerate(stop.get('via', []), 1):
                via = bpy.data.objects.new(f'Via {name} {number[0]:02d}.{index}', None)
                via.empty_display_type = 'SPHERE'
                via.location = point
                collections['Gates'].objects.link(via)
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
            # 2 m dashes, 4 m gaps.
            step = min(2.0 if dash else 4.0, b - u)
            rect(u, u + step, c - 0.15, c + 0.15, LINE if dash and step > 1.0 else ROAD)
            u += step
            dash = not dash
    for c in LINES:
        for a, b in stretches:
            stretch(c, a, b, True)
            stretch(c, a, b, False)
    roads.finish()

    # Lots: a raised sidewalk ring; inside is the ground. One ring per lot:
    # four top faces and the outer and inner curbs, nothing hidden inside.
    walks = Builder('Sidewalks')
    lots = {}
    CURB = 0.15
    def rect_ring(x0, y0, x1, y1, z0, z1, inward):
        """The four walls of a rectangle, facing out (or in)."""
        sign = -1 if inward else 1
        for a, b, out in (((x0, y0), (x1, y0), (0, -1)), ((x1, y0), (x1, y1), (1, 0)),
                          ((x1, y1), (x0, y1), (0, 1)), ((x0, y1), (x0, y0), (-1, 0))):
            walks.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], SIDEWALK,
                       (out[0] * sign, out[1] * sign, 0))
    for i, (x0, x1) in enumerate(stretches):
        for j, (y0, y1) in enumerate(stretches):
            for a0, b0, a1, b1 in ((x0, y0, x1, y0 + W), (x0, y1 - W, x1, y1),
                                   (x0, y0 + W, x0 + W, y1 - W), (x1 - W, y0 + W, x1, y1 - W)):
                walks.face([(a0, b0, CURB), (a1, b0, CURB), (a1, b1, CURB), (a0, b1, CURB)],
                           SIDEWALK, (0, 0, 1))
            rect_ring(x0, y0, x1, y1, 0.0, CURB, False)
            rect_ring(x0 + W, y0 + W, x1 - W, y1 - W, 0.0, CURB, True)
            lots[(i, j)] = (x0 + W, y0 + W, x1 - W, y1 - W)
    walks.finish()

    POST, LAMP = hexcolor('#2f3236'), hexcolor('#fff3b0')
    lamps = Builder('Lamps')
    def lamp(x, y):
        """A three-sided post under a three-sided head: 7 faces, 12 corners."""
        def ring(r, z):
            return [(x + r * math.cos(a), y + r * math.sin(a), z)
                    for a in (math.pi / 2, math.pi / 2 + 2 * math.pi / 3, math.pi / 2 + 4 * math.pi / 3)]
        for r, z0, z1, color in ((0.1, 0.15, 4.2, POST), (0.3, 4.2, 4.6, LAMP)):
            lo, hi = ring(r, z0), ring(r, z1)
            for k in range(3):
                a, b = k, (k + 1) % 3
                out = ((lo[a][0] + lo[b][0]) / 2 - x, (lo[a][1] + lo[b][1]) / 2 - y, 0)
                lamps.face([lo[a], lo[b], hi[b], hi[a]], color, out)
        lamps.face(ring(0.3, 4.6), LAMP, (0, 0, 1))
    for c in LINES:
        for k in range(-int(EDGE) + 8, int(EDGE) - 7, 40):
            if any(abs(k - l) < R + 3 for l in LINES):
                continue
            for x, y in ((k, c + R + 0.5), (k, c - R - 0.5), (c + R + 0.5, k), (c - R - 0.5, k)):
                lamp(x, y)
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

# ---------------------------------------------------------------- movers
# Things that move on the world clock (drone_sim::movers): a mesh named
# `Mover <name>` with custom properties `motion` (path, slide, spin,
# swing), `period` (s), `phase` (0..1), `axis` (x, y, z: the object's own),
# `amplitude` (degrees); `Path <name> NN` empties give a path's points or
# a slide's far end; `Collider <name> NN` cube empties make it block.

def mover(b, name, origin, motion, period, phase=0.0, axis='z', amplitude=None):
    """Finishes builder `b` (faces in world meters) as a mover whose
    origin, the point it slides from or turns about, is `origin`. A path
    mover is built at its origin facing +Y."""
    obj = b.finish()
    obj.data.transform(Matrix.Translation(-Vector(origin)))
    obj.location = origin
    obj.name = f'Mover {name}'
    obj['motion'] = motion
    obj['period'] = float(period)
    obj['phase'] = float(phase)
    obj['axis'] = axis
    if amplitude is not None:
        obj['amplitude'] = float(amplitude)
    return obj

def mover_path(name, points):
    for k, p in enumerate(points):
        e = bpy.data.objects.new(f'Path {name} {k + 1:02d}', None)
        e.empty_display_type = 'SPHERE'
        e.empty_display_size = 1.0
        e.location = p
        collections['Gates'].objects.link(e)

def collider(name, number, center, half, yaw=0.0):
    """A box the drone can't pass: `half` sizes along its X, Y, Z."""
    e = bpy.data.objects.new(f'Collider {name} {number:02d}', None)
    e.empty_display_type = 'CUBE'
    e.location = center
    e.rotation_euler = (0.0, 0.0, yaw)
    e.scale = half
    collections['Gates'].objects.link(e)

def loop_points(corners, spacing):
    """Points every `spacing` m round a closed polygon of corners."""
    out = []
    for (ax, ay, az), (bx, by, bz) in zip(corners, corners[1:] + corners[:1]):
        n = max(1, round(math.hypot(bx - ax, by - ay) / spacing))
        out += [(ax + (bx - ax) * k / n, ay + (by - ay) * k / n, az + (bz - az) * k / n) for k in range(n)]
    return out

def car_mesh(b, color):
    """A car at the origin facing +Y."""
    b.box(-0.9, -2.1, 0.9, 2.1, 0.25, 1.05, color)
    b.box(-0.8, -1.0, 0.8, 1.0, 1.05, 1.6, hexcolor('#2b3a4a'), color)

def blimp_mesh(b, body, fin):
    """A blimp at the origin facing +Y, 30 m long: an eight-sided spindle
    and three fins."""
    sides, r, half = 8, 4.0, 15.0
    ring = [(r * math.cos(2 * math.pi * k / sides), r * math.sin(2 * math.pi * k / sides)) for k in range(sides)]
    nose, mid0, mid1, tail = (0.0, half, 0.0), half * 0.45, -half * 0.5, (0.0, -half, 0.0)
    for k in range(sides):
        (ax, az), (bx, bz) = ring[k], ring[(k + 1) % sides]
        a0, b0 = (ax, mid0, az), (bx, mid0, bz)
        a1, b1 = (ax, mid1, az), (bx, mid1, bz)
        out = ((ax + bx) / 2, 0.0, (az + bz) / 2)
        b.face([a0, b0, nose], body, out)
        b.face([a1, b1, b0, a0], body, out)
        b.face([b1, a1, tail], body, out)
    for (dx, dz) in ((0.0, 1.0), (1.0, 0.0), (-1.0, 0.0)):
        p0 = (dx * 2.5, -half * 0.55, dz * 2.5)
        p1 = (dx * 2.5, -half * 0.95, dz * 2.5)
        p2 = (dx * 6.0, -half * 1.0, dz * 6.0)
        p3 = (dx * 6.0, -half * 0.75, dz * 6.0)
        b.face([p0, p1, p2, p3], fin, (dz, 0.0, -dx), flat=True, two=True)
    b.box(-1.2, -2.5, 1.2, 2.5, -r - 1.4, -r + 0.3, hexcolor('#d8d2c4'))

# ---------------------------------------------------------------- journey
# The world network (docs/drone-world-network.md): regions and the small
# stages between them, joined by portals. A portal sits in the middle of a
# piece that both worlds model the same way (an S-bend tunnel); `Portal
# <name>` empties of the same name pair up, and crossing one moves the
# drone to the same spot in the other world.

def enclosed():
    """Marks a world that is all inside rock: no clouds, no fence."""
    obj = bpy.data.objects.new('Enclosed', None)
    scene.collection.objects.link(obj)

def portal_marker(name, x, y, z, heading, half_w, half_h):
    """Like a gate marker: local X across, +Y the way through (from the
    piece's A end to its B end), Z up."""
    m = bpy.data.objects.new(f'Portal {name}', None)
    m.empty_display_type = 'CUBE'
    m.location = (x, y, z)
    m.rotation_euler = (0.0, 0.0, heading - math.pi / 2)
    m.scale = (half_w, 0.5, half_h)
    collections['Gates'].objects.link(m)

CELL = 4.0
def turn_cell(i, j, turns):
    """Cell (i, j) turned a quarter turn counterclockwise `turns` times."""
    for _ in range(turns % 4):
        i, j = -j - 1, i
    return i, j

def turn_vec(x, y, turns):
    for _ in range(turns % 4):
        x, y = -y, x
    return x, y

class Cells:
    """Man-made passages on a grid of CELL m columns. Each column holds
    open spans, one above another with rock between: (bottom, top, wall,
    ceiling, floor colors); a span from 0 with no floor color stands on
    the ground fill. Walls stand wherever a span meets rock, beside it or
    in a neighbor's column (except on opened edges), floors and ceilings
    close every span: so levels stack, and a tall span is a shaft between
    them."""
    def __init__(self):
        self.cells = {}
        self.opened = set()
        self.passages = []
        self.apertures = {}
        self.ramps = {}
    def add(self, i0, j0, i1, j1, height, wall, ceiling, floor=None, z0=0.0):
        """Open `z0`..`height` in these columns, joining what is already
        open there that it touches."""
        for i in range(min(i0, i1), max(i0, i1) + 1):
            for j in range(min(j0, j1), max(j0, j1) + 1):
                spans = self.cells.setdefault((i, j), [])
                lo, hi = z0, height
                keep = []
                for span in spans:
                    if span[1] < lo or span[0] > hi:
                        keep.append(span)
                    else:
                        lo, hi = min(lo, span[0]), max(hi, span[1])
                keep.append((lo, hi, wall, ceiling, floor))
                self.cells[(i, j)] = sorted(keep)
    def remove(self, i0, j0, i1, j1, z0=None, z1=None):
        """Fill these columns with rock (only between `z0` and `z1`, if
        given, cutting spans there)."""
        for i in range(min(i0, i1), max(i0, i1) + 1):
            for j in range(min(j0, j1), max(j0, j1) + 1):
                if z0 is None:
                    self.cells.pop((i, j), None)
                    continue
                out = []
                for lo, hi, *rest in self.cells.get((i, j), []):
                    if hi <= z0 or lo >= z1:
                        out.append((lo, hi, *rest))
                        continue
                    if lo < z0:
                        out.append((lo, z0, *rest))
                    if hi > z1:
                        out.append((z1, hi, *rest))
                if out:
                    self.cells[(i, j)] = out
                else:
                    self.cells.pop((i, j), None)
    def stairs(self, i, j, di, dj, steps, z0, z1, width, clear, wall, ceiling, floor=None):
        """An inclined flight from (i, j) along (di, dj), with a flat
        landing in its last column, `width` columns across to the left.
        Floors rise from `z0` to `z1` with `clear` overhead. Existing
        level spans join the flight while separate upper floors stay solid."""
        for k in range(steps):
            lo = z0 + (z1 - z0) * k / (steps - 1)
            end = z0 + (z1 - z0) * min(k + 1, steps - 1) / (steps - 1)
            for w in range(width):
                ai, aj = i + di * k - dj * w, j + dj * k + di * w
                self.add(ai, aj, ai, aj, end + clear, wall, ceiling, floor, z0=lo)
                self.ramps[(ai, aj)] = (di, dj, lo, end)
    def merge(self, other):
        """Adds another grid's spans (on the same grid), joining any they
        touch; where they overlap, this grid's colors stay."""
        for (i, j), spans in other.cells.items():
            for lo, hi, wall, ceiling, floor in spans:
                mine = self.cells.get((i, j), [])
                if any(m[0] <= hi and m[1] >= lo for m in mine):
                    keep = [m for m in mine if not (m[0] <= hi and m[1] >= lo)]
                    joined = [m for m in mine if m[0] <= hi and m[1] >= lo]
                    first = joined[0]
                    keep.append((min([lo] + [m[0] for m in joined]), max([hi] + [m[1] for m in joined]), *first[2:]))
                    self.cells[(i, j)] = sorted(keep)
                else:
                    self.cells[(i, j)] = sorted(mine + [(lo, hi, wall, ceiling, floor)])
        self.opened |= other.opened
        self.passages.extend(other.passages)
        self.apertures.update(other.apertures)
        self.ramps.update(other.ramps)
    def light(self, color, every=3):
        """Every `every`th column (by position) gets lit ceilings."""
        for (i, j), spans in self.cells.items():
            if (i + 2 * j) % every == 0:
                self.cells[(i, j)] = [(lo, hi, wall, color, floor) for lo, hi, wall, ceiling, floor in spans]
    def open(self, i, j, di, dj):
        self.opened.add((i, j, di, dj))
    def stamp(self, piece, turns, oi, oj, dz=0.0):
        """Adds `piece` turned and moved by whole cells (and `dz` up);
        returns a map from its local meters to this grid's meters."""
        for (i, j), spans in piece.cells.items():
            ti, tj = turn_cell(i, j, turns)
            self.cells[(ti + oi, tj + oj)] = [(lo + dz, hi + dz, *rest) for lo, hi, *rest in spans]
        for i, j, di, dj in piece.opened:
            ti, tj = turn_cell(i, j, turns)
            self.opened.add((ti + oi, tj + oj) + turn_vec(di, dj, turns))
        def point(x, y):
            tx, ty = turn_vec(x, y, turns)
            return tx + oi * CELL, ty + oj * CELL
        for (i,j,di,dj),(lo,hi) in piece.apertures.items():
            ti,tj = turn_cell(i,j,turns)
            self.apertures[(ti+oi,tj+oj)+turn_vec(di,dj,turns)] = (lo+dz,hi+dz)
        for (i,j),(di,dj,lo,hi) in piece.ramps.items():
            ti,tj = turn_cell(i,j,turns)
            self.ramps[(ti+oi,tj+oj)] = (*turn_vec(di,dj,turns),lo+dz,hi+dz)
        for points,trim,colors in piece.passages:
            moved = []
            for x,y,z in points:
                px,py = point(x,y)
                moved.append((px,py,z+dz))
            self.passages.append((moved,trim,colors))
        return point
    def build(self, b, x0=0.0, y0=0.0):
        """Faces in world meters, cell (0, 0) at (x0, y0)."""
        for (i, j), spans in self.cells.items():
            xa, ya = x0 + i * CELL, y0 + j * CELL
            xb, yb = xa + CELL, ya + CELL
            for lo, hi, wall, ceiling, floor in spans:
                ramp = self.ramps.get((i,j))
                # A separate upper-level span keeps its own floor. Only
                # the span carved by this flight uses the sloping surface.
                if ramp is not None and (lo > ramp[2] + 1e-3 or hi < ramp[3]):
                    ramp = None
                b.face([(xa, ya, hi), (xb, ya, hi), (xb, yb, hi), (xa, yb, hi)], ceiling, (0, 0, -1), flat=True)
                if floor or lo > 0.0 or ramp is not None:
                    fz = max(lo, 0.02)
                    def floor_at(x,y):
                        if ramp is None:
                            return fz
                        di,dj,start,end = ramp
                        t = ((x-xa)/CELL if di>0 else (xb-x)/CELL) if di else ((y-ya)/CELL if dj>0 else (yb-y)/CELL)
                        return max(.02,start+(end-start)*t)
                    corners = ((xa,ya),(xb,ya),(xb,yb),(xa,yb))
                    floor_color = floor or [c * 0.6 for c in wall]
                    b.face([(x,y,floor_at(x,y)) for x,y in corners], floor_color, (0,0,1), flat=True)
                    if ramp is not None:
                        # A solid wedge keeps adjoining lower rooms from
                        # opening into the rock beneath the rising floor.
                        b.face([(x,y,fz) for x,y in corners], floor_color, (0,0,-1), flat=True)
                        for (ax,ay),(bx,by) in zip(corners,corners[1:]+corners[:1]):
                            za,zb = floor_at(ax,ay),floor_at(bx,by)
                            if max(za,zb) > fz+1e-3:
                                b.face([(ax,ay,fz),(bx,by,fz),(bx,by,zb),(ax,ay,za)],wall,
                                       ((ax+bx-xa-xb)/2,(ay+by-ya-yb)/2,0))
                for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    if (i, j, di, dj) in self.opened:
                        continue
                    # The parts of this span the neighbor's spans leave as rock.
                    parts = [(lo, hi)]
                    adjacent = list(self.cells.get((i+di,j+dj),[]))
                    aperture = self.apertures.get((i,j,di,dj))
                    if aperture is not None:
                        adjacent.append(aperture)
                    for n0, n1, *_ in adjacent:
                        cut = []
                        for a, c in parts:
                            if n1 <= a or n0 >= c:
                                cut.append((a, c))
                                continue
                            if a < n0:
                                cut.append((a, n0))
                            if c > n1:
                                cut.append((n1, c))
                        parts = cut
                    if di:
                        ex = xb if di > 0 else xa
                        (ax, ay), (bx, by) = (ex, ya), (ex, yb)
                    else:
                        ey = yb if dj > 0 else ya
                        (ax, ay), (bx, by) = (xa, ey), (xb, ey)
                    for a, c in parts:
                        if c - a > 1e-3:
                            # Keep the rock below the incline sealed. Adjacent
                            # ramp edges meet at the top of these walls, so
                            # their buried risers never interrupt the climb.
                            b.face([(ax,ay,a),(bx,by,a),(bx,by,c),(ax,ay,c)],wall,(-di,-dj,0))

        for points,trim,colors in self.passages:
            wall,ceiling,floor,light = colors
            shifted = [(x+x0,y+y0,z) for x,y,z in points]
            def surface(normal,z):
                return floor if normal.z>0.5 else ceiling if normal.z<-0.5 else wall
            rings = tube(b,shifted,surface,wild=lambda t:0.0,step=2.0,trim=trim,linear=True)
            # Dim guide lamps continue along the same shared passage.
            for n,ring in enumerate(rings):
                if (n+trim[0])%4==0:
                    for corner in (4,9):
                        q = ring[corner]
                        b.box(q.x-0.12,q.y-0.12,q.x+0.12,q.y+0.12,q.z-0.3,q.z+0.3,light)
            if trim[0]:
                b.face([tuple(v) for v in rings[0]],wall,tuple(Vector(shifted[1])-Vector(shifted[0])),flat=True)
            if trim[1]:
                b.face([tuple(v) for v in rings[-1]],wall,tuple(Vector(shifted[-2])-Vector(shifted[-1])),flat=True)

BEND_H = 6.5
def s_bend(keep_a, keep_b, wall, ceiling, floor, light, trim_samples=6, straight=False):
    """A shared eight-meter bore with two shallow bends and a straight
    central crossing. End A is (4,0), end B (36,72); both are +Y-facing
    openings compatible with existing grid rooms. Remote ends are trimmed
    and sealed out of sight. Both worlds sample the same complete path.
    Straight city links align both ends at x=4 and put the crossing at y=36."""
    c = Cells()
    # A long, gently curving bore retains the old end positions. Both
    # worlds sample the full curve identically, trimming only remote ends.
    points = [(4.,0.,0.),(4.,12.,0.),(4.,20.,0.),(12.,28.,0.),(20.,36.,0.),
              (28.,44.,0.),(36.,52.,0.),(36.,60.,0.),(36.,72.,0.)]
    if straight:
        points = [(4.,0.,0.),(4.,24.,0.),(4.,48.,0.),(4.,72.,0.)]
        trim_samples = 1
    c.passages.append((points,(0 if keep_a else trim_samples,0 if keep_b else trim_samples),
                       (wall,ceiling,floor,light)))
    # Adjacent grid rooms must open their faces onto the swept bore;
    # its curved mesh is not represented by occupied Cells.
    if keep_a:
        c.apertures[(0,-1,0,1)] = (0.,BEND_H)
        c.apertures[(1,-1,0,1)] = (0.,BEND_H)
    if keep_b:
        c.apertures[(0 if straight else 8,18,0,-1)] = (0.,BEND_H)
        c.apertures[(1 if straight else 9,18,0,-1)] = (0.,BEND_H)
    return c,(4. if straight else 20.,36.,BEND_H/2,math.pi/2 if straight else math.pi/4,CELL,BEND_H/2)

def place_portal(name, portal, point, turns, x0, y0):
    x, y, z, heading, half_w, half_h = portal
    px, py = point(x, y)
    portal_marker(name, x0 + px, y0 + py, z, heading + turns * math.pi / 2, half_w, half_h)

# The subway's tunnels: the city end in concrete, the cave end grown
# through with crystal.
CONCRETE, CONCRETE_TOP, CONCRETE_FLOOR = hexcolor('#8a8c88'), hexcolor('#5f615e'), hexcolor('#3e403f')
TUNNEL_LIGHT = hexcolor('#e8d48a')
CRYSTAL_WALL, CRYSTAL_TOP, CRYSTAL_FLOOR = hexcolor('#4a3a74'), hexcolor('#2f2552'), hexcolor('#2a2238')
CRYSTAL_LIGHT = hexcolor('#7fe8ff')
CRYSTALS = [hexcolor(c) for c in ('#6fe3ff', '#b46cff', '#ff7ad9', '#8ffff0')]

def crystal(b, x, y, z, direction, length, radius, color):
    """A three-sided crystal from (x, y, z) along `direction` (unit)."""
    d = Vector(direction).normalized()
    side = d.cross(Vector((0, 0, 1)))
    if side.length < 1e-3:
        side = Vector((1, 0, 0))
    side.normalize()
    up = side.cross(d).normalized()
    base = Vector((x, y, z))
    ring = [base + radius * (math.cos(a) * side + math.sin(a) * up) for a in (0.3, 0.3 + 2.094, 0.3 + 4.189)]
    tip = base + d * length
    for k in range(3):
        a, c = ring[k], ring[(k + 1) % 3]
        mid = (a + c) / 2 - base
        b.face([tuple(a), tuple(c), tuple(tip)], color, tuple(mid + d * 0.3), flat=True)

def journey_city(at_night=False):
    """Region: the city, by day or (`at_night`) by night: the same city,
    lit windows, lamps and neon at night. Towers of every shape round a
    central avenue, a canal with low bridges to fly under, an elevated
    metro loop on pillars, a fountain plaza, and to the north a park hill
    whose cliff holds the mouths of the subway and the freight line. By
    day the subway is open (the journey starts there); by night the
    freight line (it ends there); the other is barred."""
    random.seed(21)
    lighting = random.Random(210)
    NIGHT[0] = at_night
    if at_night:
        sky = bpy.data.objects.new('Sky', None)
        sky['color'], sky['clouds'], sky['sun'] = '#0c1430', '#1b2238', False
        scene.collection.objects.link(sky)
    WINDOWS = [Lit(hexcolor(c)) for c in ('#f2c25a', '#ffd98a', '#bcd8ff', '#f5e6c0')]
    NEON = [Lit(hexcolor(c)) for c in ('#ff3fa4', '#3ff0ff', '#ffb02e', '#8a5bff', '#5bff8a')]
    HALF = 220.0
    ASPHALT, SIDEWALK = hexcolor('#4a4d52'), hexcolor('#a7a9ac')
    # All city objects are raised six meters at the end. Water stays at
    # the engine's zero datum; streets and tunnel floors stand above it.
    ground(HALF, hexcolor('#2f7fb0'))
    streets = Builder('Street foundations')
    streets.flat(-HALF, -HALF, HALF, -88.0, 0.0, ASPHALT)
    streets.flat(-HALF, -68.0, HALF, HALF, 0.0, ASPHALT)
    streets.finish()
    WALLS = ['#c9c2b8', '#b8c4cc', '#d9b38c', '#9fa8b3', '#c7a9a0', '#e0d6c3', '#8f9ba6', '#a3b8a0', '#cdb4c9', '#e6e1d8']
    ROOFS = ['#5b5f66', '#6d7178', '#4f545b']
    GLASS = [hexcolor(c) for c in ('#2b3a4a', '#30455c', '#273443', '#3a4e63')]
    HILL_Y = 110.0
    CANAL = (-88.0, -68.0)
    XS = (-189, -135, -81, -27, 27, 81, 135, 189)
    YS = (-170, -116, -27, 27, 81)
    B = 20.0

    def banded(b, ring, z0, z1, wall, glass, spacing):
        """Walls round a convex `ring` of (x, y) as strips: wall, windows..."""
        spacing = max(spacing, 36.0)
        cuts, level = [z0], z0 + 3.0
        while level + 2.5 < z1 - 1.0:
            cuts += [level, level + 2.5]
            level += spacing
        cuts.append(z1)
        cx, cy = sum(p[0] for p in ring) / len(ring), sum(p[1] for p in ring) / len(ring)
        for (ax, ay), (bx, by) in zip(ring, ring[1:] + ring[:1]):
            out = ((ax + bx) / 2 - cx, (ay + by) / 2 - cy, 0)
            for n, (za, zb) in enumerate(zip(cuts, cuts[1:])):
                color = glass if n % 2 else wall
                if n % 2 and at_night and lighting.random() < 0.38:
                    color = lighting.choice(WINDOWS)
                b.face([(ax, ay, za), (bx, by, za), (bx, by, zb), (ax, ay, zb)], color, out)
    def rect(xa, ya, xb, yb):
        return [(xa, ya), (xb, ya), (xb, yb), (xa, yb)]
    def octagon(cx, cy, r):
        return [(cx + r * math.cos(a), cy + r * math.sin(a)) for a in (math.pi / 8 + k * math.pi / 4 for k in range(8))]
    def roof(b, ring, z, color):
        b.face([(x, y, z) for x, y in ring], color, (0, 0, 1))

    count = [0]
    def tower(xa, ya, xb, yb, height, style):
        b = Builder(f'Tower {count[0]}'); count[0] += 1
        wall, glass = hexcolor(random.choice(WALLS)), random.choice(GLASS)
        top_color = hexcolor(random.choice(ROOFS))
        cx, cy = (xa + xb) / 2, (ya + yb) / 2
        if style == 'octagon':
            r = min(xb - xa, yb - ya) / 2
            ring = octagon(cx, cy, r)
            banded(b, ring, 0.0, height, wall, glass, 9.0)
            roof(b, ring, height, top_color)
            prism(b, cx, cy, r * 0.5, height, height + 0.15, top_color, sides=8, tip=r * 1.2)
        elif style == 'stepped':
            levels = [(0.0, height * 0.45, 0.0), (height * 0.45, height * 0.8, 3.0), (height * 0.8, height, 6.0)]
            for z0, z1, inset in levels:
                ring = rect(xa + inset, ya + inset, xb - inset, yb - inset)
                banded(b, ring, z0, z1, wall, glass, 8.0)
                roof(b, ring, z1, top_color)
            beam(b, (cx, cy, height), (cx, cy, height + 18.0), 0.5, hexcolor('#b0b5ba'))
        else:  # podium and slab
            podium = random.uniform(6.0, 10.0)
            banded(b, rect(xa, ya, xb, yb), 0.0, podium, wall, glass, 5.0)
            roof(b, rect(xa, ya, xb, yb), podium, top_color)
            inset = 3.0
            if xb - xa > yb - ya:
                ring = rect(xa + inset, cy - 5, xb - inset, cy + 5)
            else:
                ring = rect(cx - 5, ya + inset, cx + 5, yb - inset)
            upper = hexcolor(random.choice(WALLS))
            banded(b, ring, podium, height, upper, glass, 10.0)
            roof(b, ring, height, top_color)
            if at_night:
                # A neon sign along the podium's south face.
                sign = lighting.choice(NEON)
                b.face([(xa + 2, ya - 0.15, podium - 3.2), (xb - 2, ya - 0.15, podium - 3.2),
                        (xb - 2, ya - 0.15, podium - 0.8), (xa + 2, ya - 0.15, podium - 0.8)], sign, (0, -1, 0), flat=True)
            if height > 70:
                b.box(cx - 2.5, cy - 2.5, cx + 2.5, cy + 2.5, height, height + 3.5, hexcolor('#8a8f96'))
        b.finish()

    walks = Builder('Sidewalks')
    def sidewalk(x0, y0, x1, y1, w=3.0, curb=0.15):
        for a0, b0, a1, b1 in ((x0, y0, x1, y0 + w), (x0, y1 - w, x1, y1),
                               (x0, y0 + w, x0 + w, y1 - w), (x1 - w, y0 + w, x1, y1 - w)):
            walks.face([(a0, b0, curb), (a1, b0, curb), (a1, b1, curb), (a0, b1, curb)], SIDEWALK, (0, 0, 1))
        for ring, inward in (((x0, y0, x1, y1), False), ((x0 + w, y0 + w, x1 - w, y1 - w), True)):
            xa, ya, xb, yb = ring
            sign = -1 if inward else 1
            for a, c, out in (((xa, ya), (xb, ya), (0, -1)), ((xb, ya), (xb, yb), (1, 0)),
                              ((xb, yb), (xa, yb), (0, 1)), ((xa, yb), (xa, ya), (-1, 0))):
                walks.face([(*a, 0.0), (*c, 0.0), (*c, curb), (*a, curb)], SIDEWALK, (out[0] * sign, out[1] * sign, 0))

    LEAVES = [hexcolor('#2e7d32'), hexcolor('#388e3c'), hexcolor('#1b5e20')]
    TRUNK = hexcolor('#6d4c2f')
    GRASS = hexcolor('#4a9a34')
    WATER = hexcolor('#2f7fb0')
    park = Builder('Parks')
    def tall_for(cx, cy):
        reach = math.hypot(cx, cy + 20)
        return 34 + 100 * math.exp(-(reach / 95) ** 2)
    twin = [(-27, 27), (27, 27)]
    for cx in XS:
        for cy in YS:
            x0, y0, x1, y1 = cx - B, cy - B, cx + B, cy + B
            sidewalk(x0, y0, x1, y1)
            ix0, iy0, ix1, iy1 = x0 + 4, y0 + 4, x1 - 4, y1 - 4
            if (cx, cy) == (-27, -27):
                # The plaza: paving round a fountain, trees at the corners.
                park.flat(x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0.16, hexcolor('#c8bfae'))
                park.box(cx - 6, cy - 6, cx + 6, cy + 6, 0.16, 0.9, hexcolor('#9aa0a6'), WATER)
                prism(park, cx, cy, 1.0, 0.9, 5.0, hexcolor('#d8d2c4'), sides=6, tip=1.5)
                for tx, ty in ((x0 + 6, y0 + 6), (x1 - 6, y0 + 6), (x0 + 6, y1 - 6), (x1 - 6, y1 - 6)):
                    park.tree(tx, ty, 0.16, 1.1, random.choice(LEAVES), TRUNK)
                continue
            if (cx, cy) in ((135, -170), (-189, 81)):
                park.flat(x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0.16, GRASS)
                for _ in range(9):
                    park.tree(random.uniform(ix0, ix1), random.uniform(iy0, iy1), 0.16, random.uniform(0.9, 1.4),
                              random.choice(LEAVES), TRUNK)
                continue
            if cy == -116 and cx in (-135,-81,81,135):
                # Low brick waterfront blocks form open loading courts.
                # Their canal-facing gaps are deliberate flight routes.
                depot = Builder(f'Waterfront depot {cx}')
                BRICK, TIN = hexcolor('#9e6651'), hexcolor('#55676b')
                for xa,xb in ((cx-16,cx-6),(cx+6,cx+16)):
                    depot.box(xa,cy-16,xb,cy+16,0,8,BRICK)
                    depot.gable(xa,cy-16,xb,cy+16,8,2,BRICK,TIN)
                depot.box(cx-6,cy-16,cx+6,cy-9,0,8,BRICK,TIN)
                for x in (cx-5,cx+5):
                    depot.box(x-0.4,cy+10,x+0.4,cy+15,0,3,hexcolor('#c59a65'))
                depot.finish()
                continue
            tall = tall_for(cx, cy)
            if (cx, cy) in twin:
                tower(cx - 10, iy0, cx + 10, iy0 + 20, 118.0, 'octagon')
                continue
            style = random.choice(['slab', 'slab', 'stepped', 'octagon'])
            split = 1 if style != 'slab' else random.choice([1, 2])
            if split == 1:
                tower(ix0, iy0, ix1, iy1, round(random.uniform(0.6, 1.0) * tall / 2) * 2, style)
            else:
                mid = (ix0 + ix1) / 2
                tower(ix0, iy0, mid - 1.5, iy1, round(random.uniform(0.5, 1.0) * tall / 2) * 2, 'slab')
                tower(mid + 1.5, iy0, ix1, iy1, round(random.uniform(0.5, 1.0) * tall / 2) * 2, 'slab')
    walks.finish()
    if at_night:
        lamps = Builder('Lamps')
        POST, GLOW = hexcolor('#2f3236'), Lit(hexcolor('#ffe9a8'))
        def lamp(x, y):
            for r, z0, z1, color in ((0.12, 0.15, 6.0, POST), (0.45, 6.0, 6.6, GLOW)):
                ring = [(x + r * math.cos(a), y + r * math.sin(a)) for a in (math.pi / 2, math.pi / 2 + 2.094, math.pi / 2 + 4.189)]
                for k in range(3):
                    (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 3]
                    lamps.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], color, ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0))
            lamps.face([(x + 0.45 * math.cos(a), y + 0.45 * math.sin(a), 6.6) for a in (math.pi / 2, math.pi / 2 + 2.094, math.pi / 2 + 4.189)],
                       GLOW, (0, 0, 1))
        for y in range(-200, 100, 24):
            if not (CANAL[0] - 4 < y < CANAL[1] + 4):
                lamp(-8.5, y + 0.0)
                lamp(8.5, y + 12.0)
        for x in range(-210, 211, 30):
            lamp(x, CANAL[0] - 4.0)
            lamp(x + 15.0, CANAL[1] + 4.0)
        lamps.finish()
    # The skybridge between the twin towers, over the avenue.
    sky = Builder('Skybridge')
    sky.box(-17.0, 18.0, 17.0, 22.0, 78.0, 82.0, hexcolor('#9fb3c4'), hexcolor('#6d7178'), bottom=True)
    sky.finish()

    # A real six-meter cut in the city, with an uninterrupted low water
    # route and raised towpaths. Bridge decks meet the street at z=0.
    canal = Builder('Canal')
    canal.flat(-HALF, CANAL[0], HALF, CANAL[1], -5.98, WATER)
    STONE = hexcolor('#9a958a')
    for y, outward in ((CANAL[0], 1), (CANAL[1], -1)):
        canal.face([(-HALF, y, -6), (HALF, y, -6), (HALF, y, 0), (-HALF, y, 0)],
                   STONE, (0, outward, 0))
        edge = y + outward * 2.5
        canal.flat(-HALF, min(y, edge), HALF, max(y, edge), -2.0, SIDEWALK)
        canal.face([(-HALF, edge, -6), (HALF, edge, -6), (HALF, edge, -2), (-HALF, edge, -2)],
                   STONE, (0, outward, 0))
    for sx in (-162.0, -108.0, -54.0, 0.0, 54.0, 108.0, 162.0):
        w = 10.0 if sx == 0.0 else 7.0
        y0, y1 = CANAL[0], CANAL[1]
        # Side elevations describe an arch; the underside follows it.
        points = [(y0 + (y1-y0)*k/8, -1.35 - 4.4*(abs(k-4)/4)**2) for k in range(9)]
        canal.flat(sx-w, y0, sx+w, y1, 0.0, ASPHALT)
        for (ya, za), (yb, zb) in zip(points, points[1:]):
            for x, out in ((sx-w, -1), (sx+w, 1)):
                canal.face([(x, ya, za), (x, yb, zb), (x, yb, 0), (x, ya, 0)], STONE, (out, 0, 0))
            canal.face([(sx-w, ya, za), (sx+w, ya, za), (sx+w, yb, zb), (sx-w, yb, zb)],
                       STONE, (0, 0, -1))
        # Abutments embedded in the banks, and narrow parapets.
        for ya, yb in ((y0-1, y0), (y1, y1+1)):
            canal.box(sx-w, ya, sx+w, yb, -6, 0, STONE)
        for side in (-1, 1):
            x = sx + side*(w-0.4)
            canal.box(x-0.25, y0, x+0.25, y1, 0.0, 0.9, STONE)
        if sx == 0.0:
            # The avenue bridge is a recognizable steel through-truss.
            STEEL = hexcolor('#557787')
            for x in (-w+0.7, w-0.7):
                beam(canal, (x,y0,0.9), (x,y1,0.9), 0.3, STEEL)
                beam(canal, (x,y0,4.8), (x,y1,4.8), 0.35, STEEL)
                for k in range(4):
                    ya, yb = y0+5*k, y0+5*(k+1)
                    beam(canal, (x,ya,0.9), (x,yb,4.8), 0.25, STEEL)
                    beam(canal, (x,ya,4.8), (x,yb,0.9), 0.25, STEEL)
    # Waterfront stairs lie between bridges, leaving the channel clear.
    for x in (-135.0, -27.0, 81.0, 189.0):
        for k in range(6):
            ya = CANAL[1] + k*0.7
            canal.box(x-2, ya, x+2, ya+0.7, -2, -2+(k+1)/3, STONE)
    canal.finish()
    park.finish()

    # The metro follows the streets, then descends the central avenue
    # into the station. A small turning loop is inside the entry bore,
    # before the shared portal section. Individual cars follow bends.
    DECK = 13.0
    route = [(-108.,-143.,DECK), (108.,-143.,DECK), (108.,54.,DECK),
             (6.,54.,DECK), (2.,72.,10.), (2.,96.,0.), (2.,120.,0.),
             (1.4,122.,0.), (0.,122.6,0.), (-1.4,122.,0.), (-2.,120.,0.),
             (-2.,96.,0.), (-2.,72.,10.), (-6.,54.,DECK), (-108.,54.,DECK)]
    rail_points = loop_points(route, 4.0)
    deck_points = loop_points(route, 16.0)
    via = Builder('Metro viaduct')
    CONC, RAIL = hexcolor('#b8b4aa'), hexcolor('#3a3b3d')
    # Shared mitered edges keep neighboring slabs joined at corners.
    offsets = []
    for k, point in enumerate(deck_points):
        before, after = deck_points[k-1], deck_points[(k+1) % len(deck_points)]
        incoming = Vector((point[0]-before[0], point[1]-before[1])).normalized()
        outgoing = Vector((after[0]-point[0], after[1]-point[1])).normalized()
        n0, n1 = Vector((incoming.y,-incoming.x)), Vector((outgoing.y,-outgoing.x))
        miter = (n0+n1).normalized()
        offsets.append(miter / max(0.5,miter.dot(n1)))
    for k, ((ax,ay,az),(bx,by,bz)) in enumerate(zip(deck_points,deck_points[1:]+deck_points[:1])):
        ua, ub = offsets[k], offsets[(k+1) % len(offsets)]
        def corner(x,y,z,u,w):
            return (x+u.x*w,y+u.y*w,z)
        # No doubled foundation inside the existing tunnel.
        if max(ay,by) <= HILL_Y and max(az,bz)>0.1:
            for sign in (-1,1):
                via.face([corner(ax,ay,az-0.8,ua,1.6*sign),corner(bx,by,bz-0.8,ub,1.6*sign),
                          corner(bx,by,bz,ub,1.6*sign),corner(ax,ay,az,ua,1.6*sign)],
                         CONC,(ua.x*sign,ua.y*sign,0))
            for drop, normal in ((0.,(0,0,1)),(-0.8,(0,0,-1))):
                via.face([corner(ax,ay,az+drop,ua,-1.6),corner(ax,ay,az+drop,ua,1.6),
                          corner(bx,by,bz+drop,ub,1.6),corner(bx,by,bz+drop,ub,-1.6)],CONC,normal)
        for sign in (-1,1):
            u0,u1 = sign*0.8-0.08,sign*0.8+0.08
            via.face([corner(ax,ay,az+0.08,ua,u0),corner(ax,ay,az+0.08,ua,u1),
                      corner(bx,by,bz+0.08,ub,u1),corner(bx,by,bz+0.08,ub,u0)],RAIL,(0,0,1))
    for n,(x,y,z) in enumerate(rail_points):
        # Descending branches run beside each other: a column under
        # the upper branch would cut through the lower track/train.
        if n%10==0 and z>4 and not CANAL[0]-2<y<CANAL[1]+2 and not (abs(x)<12 and y>50):
            # Freight siding crosses below this viaduct at (-56, 54).
            # Keep its ballast, rails and train envelope clear; support
            # the same deck from a pier beside the siding instead.
            if -60 < x < -52 and 50 < y < HILL_Y:
                x = -64. if x < -56 else -48.
            via.box(x-0.6,y-0.6,x+0.6,y+0.6,0,z-0.8,CONC)
    via.finish()
    stations = Builder('Metro platforms')
    for x,y,along in ((96.,54.,True),(-108.,-24.,False)):
        a = 0.0 if along else math.pi/2
        stations.oriented_box((x if along else x+4,y+4 if along else y),a,(9.,2.4),DECK,DECK+0.6,SIDEWALK)
        # Open-sided canopy: easy to recognize and fly through.
        stations.oriented_box((x if along else x+4,y+4 if along else y),a,(9.,1.8),DECK+5,DECK+5.35,hexcolor('#527586'))
        for end in (-7.,7.):
            px, py = (x+end,y+5) if along else (x+5,y+end)
            stations.box(px-0.18,py-0.18,px+0.18,py+0.18,DECK+0.6,DECK+5,hexcolor('#527586'))

    stations.finish()
    length = sum(math.dist(a,b) for a,b in zip(rail_points,rail_points[1:]+rail_points[:1]))
    # Three independently posed cars: a bend never rotates a rigid train
    # through the tunnel wall. Compact bodies clear the underground return bend.
    for k in range(3):
        name = f'metro car {k}'
        metro = Builder(name)
        metro.box(-1.05,-1.8,1.05,1.8,0.2,1.2,hexcolor('#e8e4da'),hexcolor('#4a90c2'))
        metro.box(-1.05,-1.8,1.05,1.8,1.2,2.25,hexcolor('#30455c'))
        metro.box(-1.05,-1.8,1.05,1.8,2.25,3.0,hexcolor('#e8e4da'))
        if at_night:
            metro.box(-0.65,1.8,0.65,1.88,0.7,1.0,Lit(hexcolor('#ffe2a0')))
        mover(metro,name,(0,0,0),'rail',length/8.0,phase=-k*4.6/length)
        mover_path(name,rail_points)
        collider(name,1,(0,0,1.6),(1.05,1.8,1.4))

    # The park hill: a cliff along its south face holds the tunnels.
    cells = Cells()
    # The 4 m cell grid offset to put the hill's face on a cell edge.
    GX, GY = 0.0, HILL_Y - 4 * 27
    if at_night:
        # Subway trains still enter their station at night. This turning
        # pocket is sealed before the day city's shared portal section.
        cells.add(-1,27,0,33,BEND_H,CONCRETE,CONCRETE_TOP,CONCRETE_FLOOR)
        cells.open(-1,27,0,-1)
        cells.open(0,27,0,-1)
        exit_piece(cells, 'freight city', 'B', (-56.0, HILL_Y), 'n', RAILWAY, GX, GY)
    else:
        exit_piece(cells, 'subway city', 'A', (0.0, HILL_Y), 'n', RAILWAY, GX, GY)
    # Tunnels look the same in the world beyond the portal: never night.
    NIGHT[0] = False
    tunnels = Builder('Tunnels')
    cells.build(tunnels, GX, GY)
    tunnels.finish()
    NIGHT[0] = at_night
    # The tunnel not taken is barred.
    grille = Builder('Grille')
    barred = -56.0
    # The freight entrance is active at night; no grille across its door.
    IRON = hexcolor('#2c2e30')
    if not at_night:
        grille.face([(barred - 4, HILL_Y - 0.05, 0), (barred + 4, HILL_Y - 0.05, 0), (barred + 4, HILL_Y - 0.05, BEND_H),
                     (barred - 4, HILL_Y - 0.05, BEND_H)], IRON, (0, -1, 0))
        for k in range(5):
            x = barred - 3.2 + 1.6 * k
            beam(grille, (x, HILL_Y - 0.4, 0.0), (x, HILL_Y - 0.4, BEND_H), 0.25, hexcolor('#5a5e62'))
    grille.finish()
    def hill(x,y):
        slope = smooth((y-100)/110)
        portals = max(smooth((30-abs(x))/18),smooth((30-abs(x+56))/18))
        # The only abrupt cuts are behind the two entrance buildings.
        return 42*slope + 9*portals*smooth((y-100)/10) + 4*noise2(x,y,37,4)*slope
    def hill_color(avg,normal):
        return shade(hexcolor('#5c8f3a') if normal.z>0.65 else hexcolor('#7b8452'),normal)
    portal = [(-4.,0.),(4.,0.),(4.,BEND_H),(-4.,BEND_H)]
    terrain_mouths('Hill',HALF,10.,hill,hill_color,[
        {'axis':'y','at':HILL_Y,'out':-1,'span':(-10.,10.),'hole':portal,'rock':hexcolor('#b0a899')},
        {'axis':'y','at':HILL_Y,'out':-1,'span':(-70.,-40.),'hole':[(u-56,z) for u,z in portal],'rock':hexcolor('#b0a899')},
    ])
    entrances = Builder('Hillside stations')
    for x in (0.,-56.):
        color = hexcolor('#b0a899') if x==0 else hexcolor('#9b795b')
        entrances.box(x-6,98,x-4,110,0,8,color)
        entrances.box(x+4,98,x+6,110,0,8,color)
        entrances.box(x-6,98,x+6,114,6.5,8,color,hexcolor('#56666b'),bottom=True)
        entrances.box(x+6,100,x+14,110,0,6,color,hexcolor('#56666b'))
        entrances.box(x-3,97.7,x+3,98,7,7.7,Lit(hexcolor('#63b8cb')))
    entrances.finish()
    top = Builder('Hilltop')
    for _ in range(40):
        x, y = random.uniform(-210, 210), random.uniform(HILL_Y + 15, 210)
        if abs(x) < 60 and y < 190:
            continue
        top.tree(x, y, hill(x, y) - 0.3, random.uniform(1.0, 1.6), random.choice(LEAVES), TRUNK)
    mast_z = hill(120.0, 170.0)
    beam(top, (120.0, 170.0, mast_z), (120.0, 170.0, mast_z + 70.0), 1.4, hexcolor('#c0392b'))
    beam(top, (120.0, 170.0, mast_z + 70.0), (120.0, 170.0, mast_z + 95.0), 0.6, hexcolor('#ecf0f1'))
    octahedron_at = lambda b, x, y, z, r, c: [b.face([tuple(Vector(v) + Vector((x, y, z))) for v in tri], c, (0, 0, 1), flat=True)
                                              for tri in ((( r, 0, 0), (0, r, 0), (0, 0, r)), ((0, r, 0), (-r, 0, 0), (0, 0, r)),
                                                          ((-r, 0, 0), (0, -r, 0), (0, 0, r)), ((0, -r, 0), (r, 0, 0), (0, 0, r)))]
    if at_night:
        octahedron_at(top, 120.0, 170.0, mast_z + 96.0, 1.4, Lit(hexcolor('#ff3030')))
    for u, w in ((0.0, 4.0), (-56.0, 4.0)):
        # Portal frames round the tunnel mouths.
        top.box(u - w - 1.0, HILL_Y - 0.6, u - w, HILL_Y, 0.0, BEND_H + 1.0, hexcolor('#7d776c'))
        top.box(u + w, HILL_Y - 0.6, u + w + 1.0, HILL_Y, 0.0, BEND_H + 1.0, hexcolor('#7d776c'))
        top.box(u - w - 1.0, HILL_Y - 0.6, u + w + 1.0, HILL_Y, BEND_H, BEND_H + 1.0, hexcolor('#7d776c'))
    top.finish()
    rail = Builder('Freight siding')
    BALLAST, RAIL = hexcolor('#7a6a58'), hexcolor('#3a3b3d')
    rail.flat(-59,52,-53,HILL_Y,0.02,BALLAST)
    for x in (-58,-54.4):
        rail.box(x,52,x+0.4,HILL_Y,0.02,0.25,RAIL)
    rail.box(-58.6,50.5,-53.4,52,0,1.2,hexcolor('#b0402c'))
    rail.finish()

    # Traffic: cars round three loops of streets, keeping right, over the
    # canal's bridges.
    CAR_COLORS = [hexcolor(c) for c in ('#c0392b', '#2e86c1', '#f1c40f', '#ecf0f1', '#27ae60', '#7f8c8d')]
    def lane(corners):
        pts = loop_points(corners, 10.0)
        return pts
    lanes = [lane([(-57, -57, 0), (57, -57, 0), (57, 51, 0), (-57, 51, 0)]),
             lane([(-105, -140, 0), (-105, 51, 0), (-51, 51, 0), (-51, -140, 0)]),
             lane([(51, -140, 0), (165, -140, 0), (165, 51, 0), (51, 51, 0)])]
    for k, points in enumerate(lanes):
        length = sum(math.dist(a, c) for a, c in zip(points, points[1:] + points[:1]))
        for n in range(3):
            name = f'car {k}{n}'
            b = Builder(name)
            car_mesh(b, CAR_COLORS[(k * 3 + n) % len(CAR_COLORS)])
            if at_night:
                b.box(-0.8, 2.1, -0.4, 2.2, 0.55, 0.85, Lit(hexcolor('#fff4c8')))
                b.box(0.4, 2.1, 0.8, 2.2, 0.55, 0.85, Lit(hexcolor('#fff4c8')))
                b.box(-0.8, -2.2, 0.8, -2.1, 0.6, 0.8, Lit(hexcolor('#ff3030')))
            mover(b, name, (0.0, 0.0, 0.0), 'path', length / 11.0, phase=n / 3 + k * 0.1)
            mover_path(name, points)
    b = Builder('blimp')
    blimp_mesh(b, hexcolor('#d9dde2'), hexcolor('#c0392b'))
    if at_night:
        b.box(-4.1, -6.0, -4.0, 6.0, -0.8, 0.8, Lit(hexcolor('#3ff0ff')))
        b.box(4.0, -6.0, 4.1, 6.0, -0.8, 0.8, Lit(hexcolor('#3ff0ff')))
    mover(b, 'blimp', (0.0, 0.0, 0.0), 'path', 180.0)
    mover_path('blimp', [(130 * math.cos(a), -40 + 120 * math.sin(a), 125 + 8 * math.sin(3 * a))
                         for a in (2 * math.pi * k / 24 for k in range(24))])
    collider('blimp', 1, (0.0, 0.0, -0.5), (4.2, 15.0, 4.8))
    spawn(0.0, 30.0, 0.0, math.pi / 2)
    orbit(0.0, -40.0, 70.0, 100.0)
    if not at_night:
        journey_sprint('Commuter chase',[
            ('journey_city','Gate Avenue loop 01','forward',2.5,1.75),
            ('journey_city','Gate Avenue loop 02','forward',1.5,2.),
            ('journey_city',(0.,74.,3.25),math.pi/2,2.8,2.),
            ('journey_city',(0.,102.,3.25),math.pi/2,2.8,2.),
            ('journey_city','subway city','forward',4.,3.25),
            ('journey_subway',(-44.,-90.,3.25),math.pi/2,2.8,2.),
            ('journey_subway','Gate Station run 01','forward',3.,2.),
            ('journey_subway','Gate Station run 02','forward',3.,2.),
            ('journey_subway','Gate Station run 03','forward',3.,2.),
        ])
    # Translate objects together, including path and collider empties.
    # Portal-relative coordinates and mover-local geometry stay unchanged.
    for obj in scene.objects:
        if obj.name != 'Ground' and obj.name != 'Sky' and (not obj.name.startswith('Sprint ') or obj.get('world')=='journey_city'):
            obj.location.z += 6.0
    NIGHT[0] = False

def journey_subway():
    """Stage S1: the abandoned subway, on three levels joined by stairs.
    The platform level: the old station, two bores with crossovers, a
    works train in the east bore and a collapse in the west one, with a
    detour through the old ticket hall. Two stair banks climb from the
    station into the concourse, with its barriers and dead shops; a
    corridor runs north from it over the bores, past a dead-end control
    room and a stair down behind the collapse, to a stair up to the upper
    line. The junction at the bores' north end has its own stair up (a
    loop). On the upper line: a ghost station with a parked train, and the
    tunnel east, grown through with crystal, to the caves."""
    random.seed(22)
    HALF = 170.0
    ground(HALF, hexcolor('#26272b'))
    enclosed()
    X0, Y0 = -80.0, -150.0
    L1, L2 = 13.0, 24.0
    cells = Cells()
    city, city_portal = s_bend(False, True, CONCRETE, CONCRETE_TOP, CONCRETE_FLOOR, TUNNEL_LIGHT, straight=True)
    city_point = cells.stamp(city, 0, 8, 0)
    crossing_train("subway city", city_point, 0, X0, Y0)
    TILE, TILE_TOP = hexcolor('#b9b2a0'), hexcolor('#5e5a52')
    BORE, BORE_TOP = hexcolor('#6b6f68'), hexcolor('#4d504c')
    MEZZ, MEZZ_TOP = hexcolor('#a8927a'), hexcolor('#56493d')
    STEP, STEP_TOP = hexcolor('#8e8a80'), hexcolor('#4f4c46')
    DIM = hexcolor('#c8b46a')
    cells.add(8, 18, 9, 22, BEND_H, CONCRETE, CONCRETE_TOP)
    level = Cells()
    # Platform level.
    level.add(4, 23, 13, 34, 9.0, TILE, TILE_TOP)
    for i in (6, 11):
        for j in (25, 29, 33):
            level.remove(i, j, i, j)
    level.add(4, 35, 5, 70, 6.0, BORE, BORE_TOP)
    level.add(12, 35, 13, 70, 6.0, BORE, BORE_TOP)
    level.add(6, 45, 11, 45, 5.0, BORE, BORE_TOP)
    level.add(6, 66, 11, 66, 5.0, BORE, BORE_TOP)
    level.remove(4, 50, 5, 52)
    level.add(-1, 47, 3, 47, 3.5, BORE, BORE_TOP)
    level.add(-1, 54, 3, 54, 3.5, BORE, BORE_TOP)
    level.add(-9, 44, -2, 57, 8.0, TILE, TILE_TOP)
    level.add(4, 71, 13, 77, 7.0, BORE, BORE_TOP)
    # A service loop beside the east bore: two ways between the station
    # and the first crossover, recognizable by its blue-gray walls.
    SERVICE = hexcolor('#536c78')
    level.add(14,26,19,27,6.0,SERVICE,BORE_TOP)
    level.add(18,28,19,38,6.0,SERVICE,BORE_TOP)
    level.add(14,37,17,38,6.0,SERVICE,BORE_TOP)
    # Concourse, its north corridor, the control room, a dead shop.
    level.add(-3, 22, 15, 33, L1 + 7.0, MEZZ, MEZZ_TOP, z0=L1)
    level.add(-3, 34, 1, 38, L1 + 4.0, MEZZ, MEZZ_TOP, z0=L1)
    level.add(7, 34, 8, 64, L1 + 5.0, MEZZ, MEZZ_TOP, z0=L1)
    level.add(9, 49, 11, 52, L1 + 5.0, MEZZ, MEZZ_TOP, z0=L1)
    level.add(2, 61, 6, 62, L1 + 5.0, MEZZ, MEZZ_TOP, z0=L1)
    # The control-room wing reconnects farther north instead of ending
    # in a single blind spur. It is a longer alternative to the corridor.
    level.add(9,41,14,42,L1+5,MEZZ,MEZZ_TOP,z0=L1)
    level.add(13,43,14,58,L1+5,MEZZ,MEZZ_TOP,z0=L1)
    level.add(9,57,12,58,L1+5,MEZZ,MEZZ_TOP,z0=L1)
    # Upper line and the ghost station.
    level.add(7, 74, 19, 75, L2 + BEND_H, BORE, BORE_TOP, z0=L2)
    level.add(20, 74, 30, 75, L2 + BEND_H, CRYSTAL_WALL, CRYSTAL_TOP, CRYSTAL_FLOOR, z0=L2)
    level.add(9, 76, 18, 84, L2 + 9.0, TILE, TILE_TOP, z0=L2)
    level.add(7, 71, 8, 73, L2 + BEND_H, BORE, BORE_TOP, z0=L2)
    level.light(DIM, 6)
    cells.merge(level)
    # Stairs between the levels.
    cells.stairs(3, 29, -1, 0, 6, 0.0, L1, 2, 7.0, STEP, STEP_TOP)
    cells.stairs(7, 35, 0, 1, 6, 0.0, L1, 2, 7.0, STEP, STEP_TOP)
    cells.stairs(2, 55, 0, 1, 6, 0.0, L1, 2, 7.0, STEP, STEP_TOP)
    cells.stairs(7, 65, 0, 1, 6, L1, L2, 2, 7.0, STEP, STEP_TOP)
    cells.stairs(14, 73, 1, 0, 10, 0.0, L2, 2, 7.0, STEP, STEP_TOP)
    caves, caves_portal = s_bend(True, False, CRYSTAL_WALL, CRYSTAL_TOP, CRYSTAL_FLOOR, CRYSTAL_LIGHT)
    caves_point = cells.stamp(caves, 3, 31, 76, dz=L2)
    tunnels = Builder('Subway')
    cells.build(tunnels, X0, Y0)
    tunnels.finish()
    place_portal('subway city', city_portal, city_point, 0, X0, Y0)
    x, y, z, heading, hw, hh = caves_portal
    place_portal('subway caves', (x, y, z + L2, heading, hw, hh), caves_point, 3, X0, Y0)

    props = Builder('Subway props')
    at = lambda i, j: (X0 + i * CELL, Y0 + j * CELL)
    for i0 in (6, 10):
        xa, ya = at(i0, 24)
        xb, yb = at(i0 + 2, 34)
        props.box(xa, ya, xb, yb, 0.0, 1.2, hexcolor('#8f887a'), hexcolor('#a39b8a'))
    # The ghost station's platform and its train.
    xa, ya = at(9, 77)
    xb, yb = at(19, 79)
    props.box(xa, ya, xb, yb, L2, L2 + 1.2, hexcolor('#8f887a'), hexcolor('#a39b8a'))
    gx0, gy0 = at(9, 80)
    for k in range(3):
        props.box(gx0 + 1 + 13 * k, gy0 + 0.8, gx0 + 12.5 + 13 * k, gy0 + 6.2, L2 + 0.4, L2 + 4.2, hexcolor('#7a8a6a'), hexcolor('#4a4a46'))
    # An old carriage in the west bore, room above it.
    cx0, cy0 = at(4, 36)
    props.box(cx0 + 1.0, cy0 + 0.5, cx0 + 7.0, cy0 + 15.0, 0.35, 2.9, hexcolor('#7a6f5c'), hexcolor('#4a4a46'))
    # Ticket barriers across the concourse; the dead shop's counter.
    for i in range(0, 15, 2):
        x, y = at(i, 33)
        props.box(x + 0.4, y + 1.6, x + 1.4, y + 2.4, L1, L1 + 1.1, hexcolor('#9aa0a6'))
    x, y = at(-3, 37)
    props.box(x + 0.5, y + 0.5, x + 15.0, y + 1.5, L1, L1 + 1.0, hexcolor('#7a5a3a'))
    ROCK = [hexcolor(c) for c in ('#6b625a', '#7a7066', '#5a524b')]
    for j, side in ((50, -1), (53, 1)):
        for _ in range(6):
            x, y = at(random.uniform(4.2, 5.8), j)
            y += side * random.uniform(0.0, 3.0)
            props.oriented_box((x, y), random.uniform(0, math.pi), (random.uniform(0.8, 1.6), random.uniform(0.8, 1.6)),
                               0.0, random.uniform(1.0, 3.5), random.choice(ROCK))
    for i, j in ((9, 50), (10, 51)):
        x, y = at(i, j)
        props.box(x + 0.6, y + 0.6, x + 3.0, y + 1.6, L1, L1 + 1.0, hexcolor('#5f6a72'))
    for i in range(20, 31):
        for wall_j, direction in ((74, (0.15, 1.0, 0.25)), (76, (0.15, -1.0, 0.25))):
            if random.random() < 0.3 + 0.6 * (i - 20) / 10:
                x, y = at(i + random.uniform(0.2, 0.8), wall_j)
                crystal(props, x, y, L2 + random.uniform(0.5, 4.5), direction, random.uniform(1.0, 2.2), 0.35,
                        random.choice(CRYSTALS))
    props.finish()
    # Work train cars are separate movers with the same slide clock;
    # colliders fit each car, leaving the gaps and overhead flyable.
    tx,ty = X0+13*CELL,Y0+40*CELL
    for k in range(3):
        name = f'works car {k}'
        cy = ty+(k-1)*9.0
        t = Builder(name)
        t.box(tx-2.2,cy-4,tx+2.2,cy+4,0.35,1.7,hexcolor('#c4b78f'))
        t.box(tx-2.2,cy-4,tx+2.2,cy+4,1.7,2.7,hexcolor('#2b3a4a'))
        t.box(tx-2.2,cy-4,tx+2.2,cy+4,2.7,3.5,hexcolor('#c4b78f'),hexcolor('#6d6a62'))
        mover(t,name,(tx,cy,0),'slide',34.)
        mover_path(name,[(tx,cy+95.,0.)])
        collider(name,1,(tx,cy,1.9),(2.2,4.,1.6))
    north, south, east, west = math.pi / 2, -math.pi / 2, 0.0, math.pi
    stage_track('Station run', [
        (-44.0, -46.0, 3.0, north, 3.0, 2.2, [(-46.0, -30.0, 3.5), (-50.0, -16.0, 3.5), (-51.0, -7.0, 4.0), (-52.0, 2.0, 9.0), (-50.0, 12.0, 15.5)]),
        (-48.0, 30.0, 15.5, north, 3.0, 1.8),
        (-48.0, 90.0, 15.5, north, 3.0, 1.8, [(-50.0, 108.0, 16.0), (-52.0, 120.0, 20.5), (-50.0, 132.0, 26.5)]),
        (-48.0, 138.0, 27.0, north, 3.0, 2.4),
        (-16.0, 150.0, 27.0, east, 3.0, 2.4),
        (-24.0, 160.0, 28.0, north, 4.0, 3.0, [(-24.0, 152.0, 27.0), (10.0, 148.0, 27.0), (5.0, 146.0, 22.0), (-4.0, 146.0, 15.5), (-14.0, 146.0, 9.0), (-21.0, 146.0, 4.0)]),
        (-30.0, 146.0, 3.0, west, 3.0, 2.2),
        (-28.0, 70.0, 3.0, south, 3.0, 2.2),
        (-44.0, 32.0, 2.5, west, 1.6, 2.0),
        (-60.0, 22.0, 3.0, south, 3.0, 2.2, [(-60.0, 14.0, 4.4), (-60.0, -2.0, 4.4), (-60.0, -24.0, 3.5), (-60.0, -50.0, 3.5), (-52.0, -56.0, 3.5)]),
    ], natural=(4, 5))
    hx, hy = at(9, 28)
    spawn(hx, hy, 0.0, math.pi / 2)
    orbit(hx, hy, 4.0, 1.0)

def lattice(i, j, seed=0):
    return (math.sin(i * 12.9898 + j * 78.233 + seed * 37.719) * 43758.5453) % 1.0

def noise2(x, y, cell, seed=0):
    """Smooth value noise in 0..1."""
    gx, gy = x / cell, y / cell
    i, j = math.floor(gx), math.floor(gy)
    u, v = gx - i, gy - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a, b2, c, d = lattice(i, j, seed), lattice(i + 1, j, seed), lattice(i, j + 1, seed), lattice(i + 1, j + 1, seed)
    return a + (b2 - a) * u + (c - a) * v + (a - b2 - c + d) * u * v

def spline_points(points, step):
    """Points every `step` m along a Catmull-Rom curve through `points`."""
    pts = [Vector(p) for p in points]
    ext = [pts[0] * 2 - pts[1]] + pts + [pts[-1] * 2 - pts[-2]]
    dense = []
    for k in range(1, len(ext) - 2):
        p0, p1, p2, p3 = ext[k - 1:k + 3]
        for n in range(16):
            t = n / 16
            dense.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                                + (-p0 + 3 * p1 - 3 * p2 + p3) * t * t * t))
    dense.append(pts[-1])
    total = sum((b2 - a).length for a, b2 in zip(dense, dense[1:]))
    count = max(1, round(total / step))
    out, walked, k = [], 0.0, 0
    for n in range(count + 1):
        target = total * n / count
        while k < len(dense) - 2 and walked + (dense[k + 1] - dense[k]).length < target:
            walked += (dense[k + 1] - dense[k]).length
            k += 1
        seg = dense[k + 1] - dense[k]
        u = 0.0 if seg.length == 0 else min(1.0, (target - walked) / seg.length)
        out.append(dense[k] + seg * u)
    return out

# A tube's cross-section: ten corners of the box tunnel's rectangle (floor
# at 0), from the floor round to the left wall.
def box_ring(w, h):
    return [(-w, 0.0), (-w / 3, 0.0), (w / 3, 0.0), (w, 0.0), (w, h / 2),
            (w, h), (w / 3, h), (-w / 3, h), (-w, h), (-w, h / 2)]

def tube(b, points, color, width=4.0, height=BEND_H, wild=lambda t: 1.0, size=lambda t: (6.0, 5.5),
         seed=0, step=4.0, trim=(0,0), linear=False):
    """A passage swept along `points` (floor center; walls stay upright).
    Its cross-section morphs from the box tunnel's rectangle (`width`
    half, `height`), where `wild(t)` is 0, to rough rock, where it is 1:
    an uneven floor and an ellipse of `size(t)` (half width, half height)
    bent by noise. t runs 0..1 along the passage. `color(normal, z)`.
    Returns the rings (lists of points), first and last for joins."""
    if linear:
        centers = []
        for a,b2 in zip(points,points[1:]):
            a,b2 = Vector(a),Vector(b2)
            count = max(1,math.ceil((b2-a).length/step))
            centers.extend(a+(b2-a)*k/count for k in range(count))
        centers.append(Vector(points[-1]))
    else:
        centers = spline_points(points, step)
    # Exact endpoints keep a mouth on its grid plane; differencing the
    # resampled curve can tilt it enough to cut its own cave shell.
    centers[0], centers[-1] = Vector(points[0]), Vector(points[-1])
    start,end = trim
    centers = centers[start:len(centers)-end if end else None]
    box = box_ring(width, height)
    rings = []
    for k, c in enumerate(centers):
        t = k / (len(centers) - 1)
        if k == 0:
            a = Vector(points[1]) - Vector(points[0])
        elif k == len(centers)-1:
            a = Vector(points[-1]) - Vector(points[-2])
        else:
            a = centers[k+1] - centers[k-1]
        a.z = 0
        a.normalize()
        side = Vector((a.y, -a.x, 0.0))  # right of the way along
        w = wild(t)
        rx, ry = size(t)
        ring = []
        for n, (u, v) in enumerate(box):
            angle = math.atan2(v - height / 2, u)
            bump = 1.0 + 0.28 * (noise2(k * 1.7, n * 2.3, 1.0, seed) - 0.5) * 2
            ou, ov = rx * math.cos(angle) * bump, ry * (1.0 + math.sin(angle)) * bump
            if v == 0.0:  # floor corners: uneven, never below the ground
                ov = 0.3 + 1.2 * noise2(k * 0.9, n * 1.9, 1.0, seed + 5)
            pu, pv = u + (ou - u) * w, v + (ov - v) * w
            p = c + side * pu
            p.z = max(0.02, c.z + pv) if v == 0.0 else c.z + pv
            ring.append(p)
        rings.append(ring)
    for r0, r1 in zip(rings, rings[1:]):
        mid = (sum(r0, Vector()) + sum(r1, Vector())) / (2 * len(r0))
        for n in range(len(r0)):
            m = (n + 1) % len(r0)
            quad = [r0[n], r0[m], r1[m], r1[n]]
            center = sum(quad, Vector()) / 4
            inward = mid - center
            normal = (quad[1] - quad[0]).cross(quad[3] - quad[0])
            if normal.dot(inward) < 0:
                normal = -normal
            if normal.length:
                normal.normalize()
            b.face([tuple(p) for p in quad], color(normal, center.z), tuple(inward), flat=True)
    return rings

def mouth(b, ring, scale, color, back=False, build=True):
    """A rock wall in the plane of a tube's end ring, from the ring out to
    `scale` times its size: where the tube opens into a cave, it hides
    everything around the tube behind the cave's edge."""
    center = sum(ring, Vector()) / len(ring)
    outer = []
    for p in ring:
        q = center + (p - center) * scale
        q.z = max(0.0, q.z)
        outer.append(q)
    a, b2 = ring[0], ring[3]
    facing = Vector((0, 0, 1)).cross(b2 - a)  # out of the tube's end
    if back:  # the tube's start: facing back the way it came
        facing = -facing
    if build:
        for n in range(len(ring)):
            m = (n + 1) % len(ring)
            b.face([tuple(ring[n]), tuple(ring[m]), tuple(outer[m]), tuple(outer[n])], color, tuple(facing), flat=True)
    # For `cave_shell`: the wall's plane, facing the cave, its reach, and
    # the hole (the tube's end) it walls around.
    facing.z = 0
    facing.normalize()
    radius = max((p - center).length for p in ring) * scale
    return (center.x, center.y, facing.x, facing.y, radius, [Vector(p) for p in ring])

# ---------------------------------------------------------------- network builders
# Shared by the journey's worlds: tunnel pieces at a given spot, caves as
# two height fields, tubes from a cave to a tunnel piece, fog volumes,
# still scenery, floating islands and rock blocks.

HEADING = {'n': (0.0, 1.0), 'w': (-1.0, 0.0), 's': (0.0, -1.0), 'e': (1.0, 0.0)}
TURNS_A = {'n': 0, 'w': 1, 's': 2, 'e': 3}
TURNS_B = {'s': 0, 'e': 1, 'n': 2, 'w': 3}
WET = (hexcolor('#3e5a5e'), hexcolor('#2c4246'), hexcolor('#24363a'), hexcolor('#9fe8ff'))
LAVA_ROCK = (hexcolor('#4a2f2a'), hexcolor('#2e1d1a'), hexcolor('#3a2622'), hexcolor('#ff9a3c'))
TIMBER = (hexcolor('#6b5236'), hexcolor('#4a3a28'), hexcolor('#3b3026'), hexcolor('#ffd27a'))
SEAM = (hexcolor('#4b4038'), hexcolor('#2f2823'), hexcolor('#2a2420'), hexcolor('#ffb347'))
RAILWAY = (CONCRETE, CONCRETE_TOP, CONCRETE_FLOOR, TUNNEL_LIGHT)
CRYSTAL = (CRYSTAL_WALL, CRYSTAL_TOP, CRYSTAL_FLOOR, CRYSTAL_LIGHT)

def crossing_sign(builder, word, along, direction, at):
    """Small merged pixel glyphs on a shared tunnel's side wall."""
    glyphs={
        'C':['111','100','100','100','111'],'I':['111','010','010','010','111'],
        'T':['111','010','010','010','010'],'Y':['101','101','010','010','010'],
        'M':['101','111','111','101','101'],'E':['111','100','110','100','111'],
        'R':['110','101','110','101','101'],'O':['111','101','101','101','111'],
        'F':['111','100','110','100','100'],'G':['111','100','101','101','111'],
        'H':['101','101','111','101','101'],
    }
    unit=.46 if len(word)>5 else .28
    width=len(word)*4*unit
    normal=tuple(at(1,0,0)-at(0,0,0))
    builder.face([tuple(at(.2,along-.3,2.4)),tuple(at(.2,along+width,2.4)),
                  tuple(at(.2,along+width,max(4.4,2.8+5*unit))),tuple(at(.2,along-.3,max(4.4,2.8+5*unit)))],
                 hexcolor('#233c46'),normal,flat=True)
    for k,letter in enumerate(word):
        for row,bits in enumerate(glyphs[letter]):
            col=0
            while col<3:
                if bits[col]=='0': col+=1; continue
                end=col+1
                while end<3 and bits[end]=='1': end+=1
                y0=along+(k*4+col)*unit; y1=along+(k*4+end)*unit
                z0=2.7+(4-row)*unit; z1=z0+unit*.85
                builder.face([tuple(at(.24,y0,z0)),tuple(at(.24,y1,z0)),
                              tuple(at(.24,y1,z1)),tuple(at(.24,y0,z1))],
                             Lit(hexcolor('#b9e5df')),normal,flat=True)
                col=end
    center=along+width*.5
    builder.face([tuple(at(.24,center-direction*.6,2.2)),
                  tuple(at(.24,center+direction*.7,1.9)),
                  tuple(at(.24,center-direction*.6,1.6))],
                 Lit(hexcolor('#e6c36e')),normal,flat=True)

def crossing_train(link, point, turns, x0, y0, dz=0.):
    """One synchronized commuter train in the shared coordinates of both worlds."""
    name = 'crossing ' + link
    previous_night = NIGHT[0]
    NIGHT[0] = False
    def at(x,y,z):
        px,py = point(x,y)
        return Vector((px+x0,py+y0,z+dz))
    train = Builder(name)
    for k,offset in enumerate((-2.6,2.6),1):
        cy = 24+offset
        train.box(3.15,cy-2.2,4.85,cy+2.2,0.25,2.85,hexcolor('#bac6be'),hexcolor('#546d65'))
        for side in (-1,1):
            x = 4+side*0.86
            train.box(x-0.025,cy-1.7,x+0.025,cy+1.7,1.35,2.25,Lit(hexcolor('#a9d5d7')))
        for end in (-1,1):
            train.box(3.4,cy+end*2.2-0.025,4.6,cy+end*2.2+0.025,0.7,1.1,Lit(hexcolor('#ffe3ab')))
        q = at(4,cy,1.55)
        collider(name,k,tuple(q),(.85,2.2,1.3),turns*math.pi/2)
    for vertex in train.bm.verts:
        vertex.co = at(*vertex.co)
    mover(train,name,tuple(at(4,24,0)),'slide',42.)
    mover_path(name,[tuple(at(4,60,0))])
    rails = Builder('Rails '+link)
    for x in (3.35,4.5):
        for y in range(0,72,8):
            rails.face([tuple(at(x,y,.065)),tuple(at(x+.15,y,.065)),
                        tuple(at(x+.15,y+8,.065)),tuple(at(x,y+8,.065))],
                       hexcolor('#53595d'),(0,0,1),flat=True)
    crossing_sign(rails,'METRO' if link=='subway city' else 'CITY',27.,1,at)
    crossing_sign(rails,'CITY' if link=='subway city' else 'FREIGHT',42.,-1,at)
    rails.finish()
    NIGHT[0] = previous_night

def exit_piece(cells, name, side, at, heading, colors, x0, y0, dz=0.0):
    """An S-bend piece (see `s_bend`) on `cells` (cell 0 at x0, y0), for
    the world on its `side` ('A' or 'B'; the other world uses the other
    side and the same `name`). Its own end opens at `at`, the middle of
    the end's edge, on the 4 m grid; `heading` ('n', 'e', 's', 'w') is the
    way in from this world. City links are straight; other links jog right."""
    wall, top, floor, light = colors
    straight = name in ("subway city", "freight city")
    piece, portal = s_bend(side == 'A', side == 'B', wall, top, floor, light, straight=straight)
    if side == 'A':
        turns, end, ends = TURNS_A[heading], (CELL, 0.0), ((0, 0, 0, -1), (1, 0, 0, -1))
    else:
        turns = TURNS_B[heading]
        end = (CELL if straight else 9*CELL,18*CELL)
        ends = ((0,17,0,1),(1,17,0,1)) if straight else ((8,17,0,1),(9,17,0,1))
    for e in ends:
        piece.open(*e)
    ex, ey = turn_vec(*end, turns)
    gx, gy = at[0] - x0 - ex, at[1] - y0 - ey
    oi, oj = round(gx / CELL), round(gy / CELL)
    assert abs(oi * CELL - gx) < 1e-6 and abs(oj * CELL - gy) < 1e-6, (name, at)
    point = cells.stamp(piece, turns, oi, oj, dz)
    if straight:
        crossing_train(name, point, turns, x0, y0, dz)
    x, y, z, h, hw, hh = portal
    place_portal(name, (x, y, z + dz, h, hw, hh), point, turns, x0, y0)

def fog(name, center, half, color, yaw=0.0):
    """A box that fills the view with `color` from inside."""
    e = bpy.data.objects.new(f'Fog {name}', None)
    e.empty_display_type = 'CUBE'
    e.location = center
    e.rotation_euler = (0.0, 0.0, yaw)
    e.scale = half
    e['color'] = color
    collections['Gates'].objects.link(e)

def fog_portal(name, center, heading, half_w, half_h, dive=False):
    """A portal inside a fog: no matching surroundings needed."""
    m = bpy.data.objects.new(f'Portal {name}', None)
    m.empty_display_type = 'CUBE'
    m.location = center
    m.rotation_euler = ((-math.pi / 2 if dive else 0.0), 0.0, heading - math.pi / 2)
    m.scale = (half_w, 0.5, half_h)
    collections['Gates'].objects.link(m)
    cues = Builder(f'Glimmers {name}')
    color = Lit(hexcolor('#ffb347' if 'smoke' in name else '#93d8df'))
    across = Vector((math.sin(heading),-math.cos(heading),0)) if not dive else Vector((1,0,0))
    up = Vector((0,0,1)) if not dive else Vector((0,1,0))
    through = Vector((math.cos(heading),math.sin(heading),0)) if not dive else Vector((0,0,-1))
    for d in (-6.,6.):
        for side in (-1,1):
            q = Vector(center)+through*d+across*(half_w+1)*side
            cues.box(q.x-0.2,q.y-0.2,q.x+0.2,q.y+0.2,q.z-0.45,q.z+0.45,color)
    cues.finish()

def rock_throat(b, x, y, rings, thickness, colors):
    """Faceted open shaft; rims and walls never cap the flight opening."""
    sides = 12
    def point(z, r, k):
        a = math.tau*k/sides
        return (x+r*math.cos(a),y+r*math.sin(a),z)
    for (z0,r0),(z1,r1) in zip(rings,rings[1:]):
        for k in range(sides):
            a = math.tau*(k+.5)/sides
            normal = (math.cos(a),math.sin(a),0)
            col = colors[k%len(colors)]
            b.face([point(z0,r0,k),point(z0,r0,k+1),point(z1,r1,k+1),point(z1,r1,k)],col,(-normal[0],-normal[1],0))
            b.face([point(z0,r0+thickness,k),point(z0,r0+thickness,k+1),point(z1,r1+thickness,k+1),point(z1,r1+thickness,k)],col,normal)
    for (z,r),normal in ((rings[0],(0,0,-1)),(rings[-1],(0,0,1))):
        for k in range(sides):
            b.face([point(z,r,k),point(z,r,k+1),point(z,r+thickness,k+1),point(z,r+thickness,k)],colors[k%len(colors)],normal)

def smoke_column(b, x, y, radius, bottom, top):
    """Open smoke sleeve: contrasting bands remain visible from inside."""
    ring = [(x + radius * math.cos(k * math.pi / 4), y + radius * math.sin(k * math.pi / 4)) for k in range(8)]
    z = bottom
    band = 0
    while z < top:
        end = min(z + 10, top)
        color = hexcolor('#494045' if band % 2 else '#332e32')
        for a, c in zip(ring, ring[1:] + ring[:1]):
            b.face([(*a, z), (*c, z), (*c, end), (*a, end)], color,
                   ((a[0] + c[0]) / 2 - x, (a[1] + c[1]) / 2 - y, 0), flat=True, two=True)
        z, band = end, band + 1

def still(b, name):
    """Scenery drawn but never collided with (spray, waterfalls, smoke):
    a mover that stays where it is."""
    mover(b, name, (0.0, 0.0, 0.0), 'slide', 1.0)
    mover_path(name, [(0.0, 0.0, 0.0)])

def sheet(b, a, c, z0, z1, color):
    """A two-sided upright sheet from (x, y) `a` to `c`."""
    b.face([(a[0], a[1], z0), (c[0], c[1], z0), (c[0], c[1], z1), (a[0], a[1], z1)], color,
           (c[1] - a[1], a[0] - c[0], 0.0), flat=True, two=True)

def cave_rock(base, lamp=(0.35, 0.45, -0.82), floor=(0.82, 0.82, 0.78)):
    """Shading for cave faces: walls and ceilings lit by a lamp below,
    floors darker."""
    L = Vector(lamp).normalized()
    up = Vector((-0.3, -0.4, 0.86)).normalized()
    def color(normal, z):
        if normal.z > 0.3:
            k = 0.45 + 0.35 * max(0.0, normal.dot(up))
            return [min(1.0, c * k * f) for c, f in zip(base, floor)]
        k = 0.5 + 0.85 * max(0.0, normal.dot(L)) + 0.15 * min(z / 60.0, 1.0)
        return [min(1.0, c * k) for c in base]
    return color

def behind_mouth(mouths, x, y, on=False):
    """Behind a mouth's wall (or on it, with `on`) and within its reach."""
    for mx, my, nx, ny, r, *_ in mouths:
        dx, dy = x - mx, y - my
        ahead = dx * nx + dy * ny
        if -r < ahead < (1e-6 if on else -1e-6) and abs(dx * ny - dy * nx) < r:
            return True
    return False

def cave_shell(name, half, step, space, floor, rock, mouths=(), water=None, floors=True):
    """A cave as two height fields: the floor, and the ceiling `space(x, y)`
    above it; they meet where the space is 0. `mouths` (x, y, nx, ny,
    radius): nothing behind the plane through (x, y) facing (nx, ny) within
    `radius`, where a tube opens. `water` (level, inside(x, y)): the floor
    under it is left out. `floors` False: the ground fill is the floor."""
    n = int(round(2 * half / step))
    for mx, my, nx, ny, r, _ in mouths:
        # A mouth's wall stands on a grid line, square to it, so the shell
        # ends exactly at the wall.
        along = (mx + half) / step if abs(nx) > 0.99 else (my + half) / step
        assert (abs(nx) > 0.99 or abs(ny) > 0.99) and abs(along - round(along)) < 0.01, (name, mx, my, nx, ny)
    def open_space(x, y):
        # Nothing of the cave behind a mouth: the tube is there.
        if any(behind_mouth([(mx, my, nx, ny, r)], x, y) for mx, my, nx, ny, r, _ in mouths):
            return 0.0
        return space(x, y)
    S = [[open_space(-half + i * step, -half + j * step) for j in range(n + 1)] for i in range(n + 1)]
    def level_floor(x, y):
        # Flat at the ground by a mouth, where the tube's floor comes in.
        near = min((math.hypot(x - mx, y - my) for mx, my, *_ in mouths), default=1e9)
        return floor(x, y) * smooth((near - 12.0) / 20.0)
    F = [[level_floor(-half + i * step, -half + j * step) if floors else 0.0 for j in range(n + 1)] for i in range(n + 1)]
    b = Builder(name)
    for i in range(n):
        for j in range(n):
            corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            tris = [(0, 1, 2), (0, 2, 3)] if (i + j) % 2 else [(0, 1, 3), (1, 2, 3)]
            for tri in tris:
                ids = [corners[k] for k in tri]
                if all(S[a][c] == 0 for a, c in ids):
                    continue
                # Only what lies wholly behind a mouth goes: the rest runs on
                # past the mouth's wall, which hides it, so no gap opens
                # between the cave's edge and the wall.
                if any(all(behind_mouth([m], -half + a * step, -half + c * step, on=True) for a, c in ids) for m in mouths):
                    continue
                for ceiling in (True, False):
                    pts = [(-half + a * step, -half + c * step, F[a][c] + (S[a][c] if ceiling else 0.0)) for a, c in ids]
                    if not ceiling:
                        if not floors and all(p[2] == 0 for p in pts):
                            continue
                        if water and all(p[2] < water[0] and water[1](p[0], p[1]) for p in pts):
                            continue
                    va, vb, vc = (Vector(p) for p in pts)
                    normal = (vb - va).cross(vc - va)
                    if normal.length == 0:
                        continue
                    normal.normalize()
                    if (normal.z > 0) == ceiling:
                        pts = [pts[0], pts[2], pts[1]]; normal = -normal
                    b.face(pts, rock(normal, sum(p[2] for p in pts) / 3), (0, 0, -1 if ceiling else 1), flat=True)
    for mx, my, nx, ny, r, ring in mouths:
        mouth_wall(b, half, step, n, S, F, mx, my, nx, ny, ring, rock)
    b.finish()

def fill_between(b, outline, hole, at, color, facing, where):
    """Fills a plane between an outer loop and a hole inside it, both
    (u, z) in the plane; `at(u, z)` gives world points."""
    outline, hole = list(outline), list(hole)
    def area(loop):
        return sum(a[0] * c[1] - c[0] * a[1] for a, c in zip(loop, loop[1:] + loop[:1]))
    if area(outline) < 0:
        outline.reverse()
    if area(hole) < 0:
        hole.reverse()
    def inside(p, loop):
        hit = False
        for (ax, ay), (cx, cy) in zip(loop, loop[1:] + loop[:1]):
            if (ay > p[1]) != (cy > p[1]) and p[0] < ax + (p[1] - ay) * (cx - ax) / (cy - ay):
                hit = not hit
        return hit
    assert all(inside(p, outline) for p in hole), ('the hole is bigger than the wall around it', where)
    cu, cz = sum(p[0] for p in hole) / len(hole), sum(p[1] for p in hole) / len(hole)
    angle = lambda p: math.atan2(p[1] - cz, p[0] - cu)
    def unwrapped(loop):
        start = min(range(len(loop)), key=lambda k: abs(math.remainder(angle(loop[k]) - math.pi / 2, 2 * math.pi)))
        out, last = [], None
        for k in range(len(loop) + 1):
            p = loop[(start + k) % len(loop)]
            a = angle(p)
            if last is not None:
                while a < last - math.pi:
                    a += 2 * math.pi
                while a > last + math.pi:
                    a -= 2 * math.pi
            out.append((a, p))
            last = a
        return out
    inner, outer = unwrapped(hole), unwrapped(outline)
    i = o = 0
    while i < len(inner) - 1 or o < len(outer) - 1:
        if o == len(outer) - 1 or (i < len(inner) - 1 and inner[i + 1][0] < outer[o + 1][0]):
            tri = (inner[i][1], inner[i + 1][1], outer[o][1]); i += 1
        else:
            tri = (inner[i][1], outer[o + 1][1], outer[o][1]); o += 1
        b.face([at(*p) for p in tri], color, facing, flat=True)

def terrain_mouths(name, half, step, height, color, mouths):
    """A height field like `terrain`, with tunnels opening in it. Each
    mouth: a dict with `axis` ('x' or 'y': the wall stands on the grid line
    x or y = `at`), `out` (+1 or -1: the way the wall faces), `span` (u0,
    u1: the wall's extent along the line, on grid lines), `hole` (loop of
    (u, z): the tunnel's end in the wall) and `rock` (a color). The
    ground in front of a wall is flat at 0; the hill behind it stands up
    to the heights `height` gives on the line, which the wall reaches."""
    n = int(round(2 * half / step))
    coord = lambda k: -half + k * step
    H = [[height(coord(i), coord(j)) for j in range(n + 1)] for i in range(n + 1)]
    cut = set()
    walls = []
    for m in mouths:
        line = round((m['at'] + half) / step)
        assert abs(coord(line) - m['at']) < 1e-6, ('mouth off the grid', name, m['at'])
        front = line + m['out']
        k0, k1 = (round((u + half) / step) for u in m['span'])
        for k in range(k0, k1 + 1):
            if m['axis'] == 'x':
                H[front][k] = 0.0
            else:
                H[k][front] = 0.0
        for k in range(k0, k1):
            cells = (min(line, front), k) if m['axis'] == 'x' else (k, min(line, front))
            cut.add(cells)
        walls.append((m, line, front, k0, k1))
    b = Builder(name)
    for i in range(n):
        for j in range(n):
            if (i, j) in cut:
                continue
            x0, y0 = coord(i), coord(j)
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
    for m, line, front, k0, k1 in walls:
        x_wall = m['axis'] == 'x'
        hl = lambda k: H[line][k] if x_wall else H[k][line]
        at = (lambda u, z: (m['at'], u, z)) if x_wall else (lambda u, z: (u, m['at'], z))
        facing = (m['out'], 0.0, 0.0) if x_wall else (0.0, m['out'], 0.0)
        outline = [(coord(k), 0.0) for k in range(k0, k1 + 1)] + [(coord(k), hl(k)) for k in range(k1, k0 - 1, -1)]
        fill_between(b, outline, m['hole'], at, m['rock'], facing, (name, m['at']))
        # Cheeks: the triangles between each end of the wall and the slope
        # beside it, down to the ground in front.
        fpos = coord(front)
        for k, side in ((k0, 1.0), (k1, -1.0)):
            u = coord(k)
            # No cheek where another wall on the same line carries on.
            if any(o is not m and o['axis'] == m['axis'] and abs(o['at'] - m['at']) < 1e-6
                   and (abs(o['span'][0] - u) < 1e-6 or abs(o['span'][1] - u) < 1e-6) for o in mouths):
                continue
            if x_wall:
                pts = [(fpos, u, 0.0), (m['at'], u, 0.0), (m['at'], u, hl(k))]
                inward = (0.0, side, 0.0)
            else:
                pts = [(u, fpos, 0.0), (u, m['at'], 0.0), (u, m['at'], hl(k))]
                inward = (side, 0.0, 0.0)
            b.face(pts, m['rock'], inward, flat=True)
    b.finish()
    def sample(x, y):
        i, j = (x + half) / step, (y + half) / step
        i0, j0 = min(max(int(math.floor(i)), 0), n - 1), min(max(int(math.floor(j)), 0), n - 1)
        u, v = i - i0, j - j0
        return (H[i0][j0] * (1 - u) * (1 - v) + H[i0 + 1][j0] * u * (1 - v)
                + H[i0][j0 + 1] * (1 - u) * v + H[i0 + 1][j0 + 1] * u * v)
    return sample

def mouth_wall(b, half, step, n, S, F, mx, my, nx, ny, ring, rock):
    """The wall where a tube opens into a cave shell: the cave's own
    outline on the mouth's grid line (floor along the bottom, ceiling
    along the top), filled in around the tube's end ring."""
    across_x = abs(nx) > 0.99
    line = round(((mx if across_x else my) + half) / step)
    u_of = lambda p: p.y if across_x else p.x
    at = lambda u, z: (mx, u, z) if across_x else (u, my, z)
    column = [(S[line][k], F[line][k]) if across_x else (S[k][line], F[k][line]) for k in range(n + 1)]
    center = sum(ring, Vector()) / len(ring)
    k0 = round((u_of(center) + half) / step)
    assert column[k0][0] > 0, ('mouth outside the cave', mx, my)
    lo, hi = k0, k0
    while lo > 0 and column[lo][0] > 0:
        lo -= 1
    while hi < n and column[hi][0] > 0:
        hi += 1
    u = lambda k: -half + k * step
    bottom = [(u(k), column[k][1]) for k in range(lo, hi + 1)]
    top = [(u(k), column[k][1] + column[k][0]) for k in range(hi - 1, lo, -1)]
    outline = bottom + top
    fill_between(b, outline, [(u_of(p), p.z) for p in ring], at, rock(Vector((nx, ny, 0.0)), 8.0), (nx, ny, 0.0), (mx, my))

def cave_exit(b, points, color, seed=0, size=(6.5, 5.5)):
    """A tube from a cave (`points[0]`, rough rock) to a tunnel piece's end
    (`points[-1]`, the box), with a mouth walling the cave end. Returns the
    mouth for `cave_shell`."""
    rx, ry = size
    rings = tube(b, points, color, wild=lambda t: 1.0 - smooth((t - 0.3) / 0.55),
                 size=lambda t: (rx, ry), seed=seed)
    way = (Vector(points[1]) - Vector(points[0]))
    way.z = 0
    way.normalize()
    return mouth(b, rings[0], 3.4, None, back=True, build=False)

def rock_block(b, x0, y0, x1, y1, top, wall, roof, holes=()):
    """A solid block with tunnel openings: `holes` are (side, center,
    half width, height), side 'n', 'e', 's' or 'w', center along it."""
    sides = {'s': ((x0, y0), (x1, y0), (0, -1, 0)), 'e': ((x1, y0), (x1, y1), (1, 0, 0)),
             'n': ((x1, y1), (x0, y1), (0, 1, 0)), 'w': ((x0, y1), (x0, y0), (-1, 0, 0))}
    for side, ((ax, ay), (cx, cy), out) in sides.items():
        length = math.hypot(cx - ax, cy - ay)
        ux, uy = (cx - ax) / length, (cy - ay) / length
        at = lambda u, z: (ax + ux * u, ay + uy * u, z)
        cut = sorted(((hx - ax) * ux + (hy - ay) * uy, w, h) for s2, (hx, hy), w, h in holes if s2 == side)
        u = 0.0
        for mid, w, h in cut:
            b.face([at(u, 0), at(mid - w, 0), at(mid - w, top), at(u, top)], wall, out)
            b.face([at(mid - w, h), at(mid + w, h), at(mid + w, top), at(mid - w, top)], wall, out)
            u = mid + w
        b.face([at(u, 0), at(length, 0), at(length, top), at(u, top)], wall, out)
    b.flat(x0, y0, x1, y1, top, roof)

def sky_island(b, cx, cy, top, r, grass, rock, seed=0):
    """A floating island: a grassy top, a short cliff, a rock cone below."""
    ring = []
    for k in range(10):
        a = 2 * math.pi * k / 10
        rr = r * (0.85 + 0.3 * noise2(cx + k * 3.1, cy, 1.0, seed))
        ring.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    b.face([(x, y, top) for x, y in ring], grass, (0, 0, 1), flat=True)
    tip = (cx, cy, top - 3 - r * 1.2)
    for k in range(10):
        (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 10]
        out = ((ax + bx) / 2 - cx, (ay + by) / 2 - cy, 0)
        b.face([(ax, ay, top - 3), (bx, by, top - 3), (bx, by, top), (ax, ay, top)], rock, out)
        b.face([(bx, by, top - 3), (ax, ay, top - 3), tip], rock, (out[0], out[1], -0.6))
    return ring

def journey_caves():
    """Region: the crystal caves, the hub. The subway's tunnel turns to rock
    and opens into a winding gallery; beyond it the cathedral, a huge
    chamber with a crystal forest on a mound and a 200 m chimney. East, a
    low lake chamber to skim, and from it a squeeze past a turning slab
    into a hidden chamber; west, terraced ledges, and south from them the
    lava tube (S7); north-east, the way to the waterfall grotto (S2). Two
    ways link the gallery, the lake and the cathedral."""
    random.seed(23)
    HALF = 200.0
    ground(HALF, hexcolor('#2b2533'))
    enclosed()
    X0, Y0 = -36.0, -184.0
    cells = Cells()
    piece, portal = s_bend(False, True, CRYSTAL_WALL, CRYSTAL_TOP, CRYSTAL_FLOOR, CRYSTAL_LIGHT)
    point = cells.stamp(piece, 0, 0, 0)
    cells.open(8, 17, 0, 1); cells.open(9, 17, 0, 1)
    place_portal('subway caves', portal, point, 0, X0, Y0)
    exit_piece(cells, 'grotto caves', 'A', (96.0, 168.0), 'e', WET, X0, Y0)
    exit_piece(cells, 'lavatube caves', 'A', (-112.0, 4.0), 's', LAVA_ROCK, X0, Y0)
    tunnel = Builder('Cave tunnels')
    cells.build(tunnel, X0, Y0)

    ROCK = (0.36, 0.31, 0.46)
    rock = cave_rock(ROCK)
    def crystal_rock(normal, z):
        c = rock(normal, z)
        return [ch * 0.8 + t * 0.2 for ch, t in zip(c, (0.42, 0.33, 0.75))]
    def wet_rock(normal, z):
        c = rock(normal, z)
        return [ch * 0.7 + t * 0.3 for ch, t in zip(c, (0.24, 0.36, 0.38))]
    def hot_rock(normal, z):
        c = rock(normal, z)
        return [ch * 0.7 + t * 0.3 for ch, t in zip(c, (0.45, 0.24, 0.2))]

    def segment(px, py, ax, ay, bx, by):
        vx, vy = bx - ax, by - ay
        t = max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)))
        return math.hypot(px - ax - t * vx, py - ay - t * vy)
    def dome(x, y, cx, cy, rx, ry, height):
        d = (x - cx) ** 2 / rx ** 2 + (y - cy) ** 2 / ry ** 2
        return height * math.sqrt(1 - d) if d < 1 else 0.0
    def passage(x, y, way, half, height):
        d = min(segment(x, y, *a, *b2) for a, b2 in zip(way, way[1:]))
        return height * math.sqrt(max(0.0, min(1.0, (half - d) / (0.45 * half))))
    def bump(x, y, cx, cy, r, h):
        d = math.hypot(x - cx, y - cy) / r
        return h * smooth(1 - d) if d < 1 else 0.0

    MOUTH_Y = -43.75  # on the 6.25 m grid
    GALLERY = [(0, MOUTH_Y), (0, MOUTH_Y + 12), (-14, -20), (-16, 10), (0, 34), (15, 48)]
    LAKE = (120.0, 15.0)
    def space(x, y):
        """Open height above the floor."""
        rough = 0.82 + 0.36 * noise2(x, y, 21.0, 1)
        h = max(
            passage(x, y, GALLERY, 16.0, 24.0) * (0.9 + 0.2 * noise2(x, y, 13.0, 2)),
            dome(x, y, 20, 85, 75, 58, 66) * rough,
            dome(x, y, 55, 112, 13, 13, 205),
            dome(x, y, *LAKE, 46, 36, 13) * rough,
            passage(x, y, [(4, 2), (40, 4), (78, 10)], 8.5, 6.0),
            passage(x, y, [(104, 44), (92, 60), (72, 72)], 10.0, 14.0),
            passage(x, y, [(130, -14), (138, -30), (146, -44)], 6.0, 5.5),
            dome(x, y, 152, -66, 26, 22, 26) * rough,
            passage(x, y, [(-40, 82), (-75, 88)], 13.0, 20.0),
            dome(x, y, -112, 92, 42, 36, 40) * rough,
            passage(x, y, [(-112, 64), (-112, 25)], 14.0, 22.0),
            passage(x, y, [(20, 138), (42, 160), (68.75, 168)], 14.0, 22.0),
        )
        return h if h > 1.0 else 0.0
    def floor(x, y):
        base = 2.5 * noise2(x, y, 17.0, 4) + 1.5 * noise2(x, y, 7.0, 6)
        lake = dome(x, y, *LAKE, 40, 30, 1.0)
        base = base * (1 - lake)
        mound = bump(x, y, 20, 80, 30, 7.0)
        # Ledges: terraces stepping up toward the west wall.
        ledge = 0.0
        if x < -70 and y > 56:
            ledge = 4.0 * math.floor(min(1.0, (-70 - x) / 70) * 5.0)
        return base + mound + ledge

    # From the subway's box tunnel to rock over 70 m, crystals thickening.
    rings = tube(tunnel, [(0, -112, 0), (0, -100, 0), (5, -86, 0), (1, -72, 0), (0, -60, 0), (0, -52, 0), (0, MOUTH_Y - 4, 0), (0, MOUTH_Y, 0)],
                 crystal_rock, wild=lambda t: smooth((t - 0.1) / 0.6),
                 size=lambda t: (4.5 + 2.5 * smooth(t), 4.0 + 2.0 * smooth(t)), seed=3)
    mouths = [mouth(tunnel, rings[-1], 3.4, None, build=False)]
    mouths.append(cave_exit(tunnel, [(68.75, 168, floor(68.75, 168)), (72.75, 168, 1.0), (84, 168, 0), (96, 168, 0)], wet_rock, seed=7))
    mouths.append(cave_exit(tunnel, [(-112, 25, floor(-112, 25)), (-112, 21, 1.0), (-112, 12, 0), (-112, 4, 0)], hot_rock, seed=8))
    tunnel.finish()
    deco = Builder('Crystals')
    for k, ring in enumerate(rings[4:-1], 4):
        if random.random() < 0.3 + 0.6 * k / len(rings):
            n = random.choice((0, 4, 5, 8, 9, 6))
            p, q = ring[n], ring[(n + 1) % len(ring)]
            center = sum(ring, Vector()) / len(ring)
            base = p + (q - p) * random.uniform(0.2, 0.8)
            inward = (center - base).normalized()
            crystal(deco, base.x, base.y, base.z, tuple(inward + Vector((0, 0, 0.3))), random.uniform(1.0, 2.5),
                    random.uniform(0.25, 0.45), random.choice(CRYSTALS))

    WATER = 1.4
    cave_shell('Cave', HALF, 6.25, space, floor, rock, mouths)
    pool = Builder('Lake')
    pool.disc(LAKE[0], LAKE[1], 36, WATER, hexcolor('#1f6f86'), sides=14)
    pool.finish()

    # The crystal forest on the cathedral's mound.
    placed = 0
    while placed < 40:
        x, y = random.uniform(-10, 50), random.uniform(55, 110)
        if math.hypot(x - 20, y - 80) > 30 or space(x, y) < 25:
            continue
        lean = (random.uniform(-0.3, 0.3), random.uniform(-0.3, 0.3), 1.0)
        crystal(deco, x, y, floor(x, y) - 0.3, lean, random.uniform(4.0, 18.0), random.uniform(0.6, 1.5),
                random.choice(CRYSTALS))
        placed += 1
    # Hanging crystals over the cathedral and gallery, clusters elsewhere.
    for _ in range(30):
        x, y = random.uniform(-50, 90), random.uniform(-30, 130)
        top = space(x, y)
        if top > 18:
            crystal(deco, x, y, floor(x, y) + top + 0.5, (random.uniform(-0.2, 0.2), random.uniform(-0.2, 0.2), -1.0),
                    random.uniform(3.0, 9.0), random.uniform(0.4, 0.9), random.choice(CRYSTALS))
    for cx, cy, r in ((152, -66, 18), (-112, 92, 30), (120, 15, 40)):
        for _ in range(10):
            a, d = random.uniform(0, 2 * math.pi), random.uniform(0, r)
            x, y = cx + d * math.cos(a), cy + d * math.sin(a)
            if space(x, y) > 9 and floor(x, y) > WATER:
                crystal(deco, x, y, floor(x, y) - 0.2, (math.cos(a) * 0.3, math.sin(a) * 0.3, 1.0),
                        random.uniform(2.0, 6.0), random.uniform(0.4, 0.9), random.choice(CRYSTALS))
    deco.finish()

    # A crystal slab turning in the squeeze to the hidden chamber: through
    # beside it while it lies along the way.
    sx, sy = 138.0, -30.0
    base = floor(sx, sy) - 0.3
    slab = Builder('slab')
    slab.oriented_box((sx, sy), 0.0, (4.6, 0.45), base, base + 6.0, hexcolor('#8f6cff'))
    mover(slab, 'slab', (sx, sy, base), 'spin', 14.0)
    collider('slab', 1, (sx, sy, base + 3.0), (4.6, 0.45, 3.0))
    # A wisp drifting round the cathedral, and bats along the gallery roof.
    wisp = Builder('wisp')
    r = 0.9
    tips = [(0, 0, r), (0, 0, -r)]
    ring = [(r * math.cos(a), r * math.sin(a), 0.0) for a in (0, math.pi / 2, math.pi, 1.5 * math.pi)]
    for k in range(4):
        a, c = ring[k], ring[(k + 1) % 4]
        for tip in tips:
            wisp.face([a, c, tip], hexcolor('#e9fbff'), tuple((Vector(a) + Vector(c) + Vector(tip)) / 3), flat=True)
    mover(wisp, 'wisp', (0.0, 0.0, 0.0), 'path', 45.0)
    mover_path('wisp', [(20 + 36 * math.cos(a), 85 + 28 * math.sin(a), floor(20 + 36 * math.cos(a), 85 + 28 * math.sin(a)) + 12 + 8 * math.sin(2 * a))
                        for a in (2 * math.pi * k / 14 for k in range(14))])
    bats = Builder('bats')
    for _ in range(9):
        cx, cy, cz = random.uniform(-3, 3), random.uniform(-3, 3), random.uniform(-1, 1)
        span = random.uniform(0.5, 0.8)
        bats.face([(cx - span, cy, cz), (cx, cy + 0.25, cz + 0.15), (cx + span, cy, cz)], hexcolor('#151219'), (0, 0, 1), flat=True, two=True)
    mover(bats, 'bats', (0.0, 0.0, 0.0), 'path', 26.0)
    mover_path('bats', [(x, y, floor(x, y) + space(x, y) * 0.75) for x, y in
                        ((0, -40), (-12, -22), (-15, 4), (-6, 28), (12, 44), (6, 22), (-4, -2), (-6, -24))])
    # The menu preview's shot, chosen by eye from the converter's picks.
    preview(-12.0, 14.0, 12.0, 1.047)
    spawn(0.0, -30.0, 0.0, math.pi / 2)
    orbit(20.0, 70.0, 30.0, 40.0)

def beam(b, p0, p1, w, color):
    """A square beam `w` thick from `p0` to `p1`."""
    a, c = Vector(p0), Vector(p1)
    d = (c - a).normalized()
    side = d.cross(Vector((0, 0, 1)))
    if side.length < 1e-3:
        side = Vector((1, 0, 0))
    side = side.normalized() * (w / 2)
    up = side.cross(d).normalized() * (w / 2)
    corners = [side + up, -side + up, -side - up, side - up]
    for k in range(4):
        e, f = corners[k], corners[(k + 1) % 4]
        out = (e + f) / 2
        b.face([tuple(a + e), tuple(a + f), tuple(c + f), tuple(c + e)], color, tuple(out))
    b.face([tuple(c + e) for e in corners], color, tuple(d))
    b.face([tuple(a + e) for e in reversed(corners)], color, tuple(-d))

def prism(b, x, y, r, z0, z1, color, sides=6, tip=0.0, bottom=False):
    """An upright prism, with a pointed top `tip` m high if given, and a
    bottom face if `bottom` (when it can be seen from below)."""
    ring = [(x + r * math.cos(2 * math.pi * k / sides + 0.3), y + r * math.sin(2 * math.pi * k / sides + 0.3)) for k in range(sides)]
    for k in range(sides):
        (ax, ay), (cx, cy) = ring[k], ring[(k + 1) % sides]
        b.face([(ax, ay, z0), (cx, cy, z0), (cx, cy, z1), (ax, ay, z1)], color, ((ax + cx) / 2 - x, (ay + cy) / 2 - y, 0))
        if tip:
            b.face([(ax, ay, z1), (cx, cy, z1), (x, y, z1 + tip)], color, ((ax + cx) / 2 - x, (ay + cy) / 2 - y, 0.5))
    if not tip:
        b.face([(px, py, z1) for px, py in ring], color, (0, 0, 1))
    if bottom:
        b.face([(px, py, z0) for px, py in reversed(ring)], color, (0, 0, -1))

def hip_roof(b, x0, y0, x1, y1, z, h, color, overhang=0.6):
    """A pyramid roof on a rectangle, its eaves `overhang` out."""
    x0, y0, x1, y1 = x0 - overhang, y0 - overhang, x1 + overhang, y1 + overhang
    apex = ((x0 + x1) / 2, (y0 + y1) / 2, z + h)
    corners = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    for k in range(4):
        a, c = corners[k], corners[(k + 1) % 4]
        out = ((a[0] + c[0]) / 2 - apex[0], (a[1] + c[1]) / 2 - apex[1], 0.6)
        b.face([a, c, apex], color, out)
    b.face(list(reversed(corners)), color, (0, 0, -1))

def octahedron(b, r, color):
    tips = [(0, 0, r), (0, 0, -r)]
    ring = [(r * math.cos(a), r * math.sin(a), 0.0) for a in (0, math.pi / 2, math.pi, 1.5 * math.pi)]
    for k in range(4):
        a, c = ring[k], ring[(k + 1) % 4]
        for tip in tips:
            b.face([a, c, tip], color, tuple((Vector(a) + Vector(c) + Vector(tip)) / 3), flat=True)

def segment_distance(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)))
    return math.hypot(px - ax - t * vx, py - ay - t * vy)

def dome_at(x, y, cx, cy, rx, ry, height):
    d = (x - cx) ** 2 / rx ** 2 + (y - cy) ** 2 / ry ** 2
    return height * math.sqrt(1 - d) if d < 1 else 0.0

def passage_at(x, y, way, half, height):
    d = min(segment_distance(x, y, *a, *b2) for a, b2 in zip(way, way[1:]))
    return height * math.sqrt(max(0.0, min(1.0, (half - d) / (0.45 * half))))

def column_at(x, y, cx, cy, r, height):
    """A shaft with steep walls."""
    d = math.hypot(x - cx, y - cy)
    return height * math.sqrt(max(0.0, min(1.0, (r - d) / (0.35 * r))))

WATER_FOG, SPRAY, SMOKE = '#a8d8ea', '#e6f0f3', '#2d2a2b'
WATERFALL, SPRAY_SHEET = hexcolor('#b9e3f2'), hexcolor('#eef5f7')

def journey_grotto():
    """Stage S2: wet chambers from the crystal caves to the canyon. An
    entry chamber, a pool chamber with an old mill's water wheel, then a
    chimney to climb into the high chamber, whose way out runs behind
    the waterfall into the canyon."""
    random.seed(31)
    HALF = 140.0
    ground(HALF, hexcolor('#1d2a2c'))
    enclosed()
    X0 = Y0 = -120.0
    cells = Cells()
    exit_piece(cells, 'grotto caves', 'B', (-40.0, -76.0), 'w', WET, X0, Y0)
    tunnels = Builder('Grotto tunnel')
    cells.build(tunnels, X0, Y0)
    rock = cave_rock((0.27, 0.38, 0.4))
    HIGH = 32.0
    CHIMNEY = (50.0, 30.0)
    def high(x, y):
        # The high chamber and its way out, on a shelf HIGH up; the chimney
        # comes up through the shelf's edge.
        d = ((x - 30) / 40) ** 2 + ((y - 62) / 40) ** 2
        chamber = smooth((1 - d) / 0.12) if d < 1 else 0.0
        way = smooth((16 - abs(x - 25)) / 4.0) * smooth((y - 60) / 6.0)
        shaft = smooth((math.hypot(x - CHIMNEY[0], y - CHIMNEY[1]) - 13.0) / 3.0)
        return HIGH * max(chamber, way) * shaft
    def floor(x, y):
        pool = dome_at(x, y, 40, -28, 24, 20, 1.0)
        return (2.0 * noise2(x, y, 13.0, 2) + 0.8) * (1 - pool) + high(x, y)
    def space(x, y):
        rough = 0.85 + 0.3 * noise2(x, y, 17.0, 1)
        h = max(
            passage_at(x, y, [(-15, -76), (-5, -76), (5, -68)], 14.0, 20.0),
            dome_at(x, y, 5, -68, 30, 26, 18) * rough,
            passage_at(x, y, [(10, -55), (32, -40)], 15.0, 17.0),
            dome_at(x, y, 40, -28, 36, 32, 22) * rough,
            passage_at(x, y, [(48, -10), (50, 22)], 15.0, 18.0),
            column_at(x, y, *CHIMNEY, 17, 80),
            dome_at(x, y, 30, 48, 40, 34, 26) * rough,
            passage_at(x, y, [(25, 70), (25, 112)], 14.0, 18.0),
        )
        return h if h > 1.0 else 0.0
    mouths = [cave_exit(tunnels, [(-15, -76, floor(-15, -76)), (-19, -76, 1.0), (-30, -76, 0), (-40, -76, 0)], rock, seed=4)]
    tunnels.finish()
    cave_shell('Grotto', HALF, 6.25, space, floor, rock, mouths)
    w = Builder('Pool')
    w.disc(40, -28, 22, 1.2, hexcolor('#2c7f8f'), sides=12)
    w.finish()
    # The way out: behind the waterfall, into the canyon.
    # A short rock throat frames the waterfall crossing on both sides.
    throat = Builder('Canyon waterfall cave')
    for y in (96.,104.,112.):
        rock_arch(throat,25.,y,math.pi/2,26.,36.,5.,8.,HIGH-10.,
                  [hexcolor(c) for c in ('#746b56','#837760','#655f4e')],full=True)
    throat.finish()
    fog('grotto canyon', (25.0, 104.0, HIGH + 8.0), (10.0, 1.2, 7.0), WATER_FOG)
    fog_portal('grotto canyon', (25.0, 104.0, HIGH + 8.0), math.pi / 2, 9.0, 6.0)
    sheet_b = Builder('Curtain')
    sheet(sheet_b, (14.0, 95.0), (36.0, 95.0), HIGH, HIGH + 16.0, WATERFALL)
    still(sheet_b, 'curtain')
    # The water wheel, turning about the east-west axis.
    wheel = Builder('wheel')
    ox, oy, oz = 40.0, -28.0, 7.0
    WOOD = hexcolor('#7a5a3a')
    for k in range(4):
        a = math.pi / 2 * k
        tip = Vector((0, math.cos(a), math.sin(a)))
        beam(wheel, (ox - 2, oy + tip.y * 1.0, oz + tip.z * 1.0), (ox - 2, oy + tip.y * 6.0, oz + tip.z * 6.0), 0.5, WOOD)
        wheel.oriented_box((ox, oy + tip.y * 4.2), 0.0, (2.2, 0.2 + abs(tip.y) * 1.6), oz + tip.z * 4.2 - 0.2 - abs(tip.z) * 1.6,
                           oz + tip.z * 4.2 + 0.2 + abs(tip.z) * 1.6, WOOD)
        rot = bpy.data.objects.new(f'Collider wheel {k + 1:02d}', None)
        rot.empty_display_type = 'CUBE'
        rot.location = (ox, oy + tip.y * 3.6, oz + tip.z * 3.6)
        rot.rotation_euler = (a, 0.0, 0.0)
        rot.scale = (2.2, 2.6, 0.3)
        collections['Gates'].objects.link(rot)
    beam(wheel, (ox - 3, oy, oz), (ox + 3, oy, oz), 0.8, WOOD)
    mover(wheel, 'wheel', (ox, oy, oz), 'spin', 9.0, axis='x')
    # Mill ruins tell the story of the wheel, without blocking its bypass.
    mill = Builder('Mill ruins')
    for x in (27.0, 53.0):
        mill.box(x - 1, -35, x + 1, -21, 1.5, 4.0, WOOD)
    beam(mill, (26, -35, 13), (54, -35, 13), 0.65, WOOD)
    mill.finish()
    # A lap through the pool, up the chimney, across the wet shelf and
    # back down. Explicit waypoints keep the return inside the shaft.
    stage_track('Mill climb', [
        (5.0, -58.0, 6.0, math.pi / 2, 4.0, 3.0, [(5, -50, 6), (18, -48, 7)]),
        (32.0, -35.0, 7.5, math.pi/2, 3.0, 4.5, [(32, -20, 8), (44, -16, 8)]),
        (51.0, -22.0, 8.0, math.pi / 2, 4.0, 3.0),
        (50.0, 12.0, 9.0, math.pi / 2, 4.0, 3.0),
        (50.0, 30.0, 28.0, 'up', 5.0, 5.0),
        (32.0, 56.0, 40.0, math.pi, 4.0, 3.0),
        (18.0, 48.0, 40.0, -math.pi / 2, 4.0, 3.0, [(50, 30, 43)]),
        (50.0, 30.0, 22.0, 'down', 5.0, 5.0),
        (50.0, 4.0, 9.0, -math.pi / 2, 4.0, 3.0),
        (22.0, -43.0, 7.0, math.pi + 0.6, 4.0, 3.0, [(5, -68, 6)]),
    ], hexcolor('#69cbd4'))
    spawn(5.0, -68.0, 0.0, math.pi / 2)
    orbit(5.0, -68.0, 6.0, 1.0)

def journey_canyon():
    """Region: the river canyon. The grotto's waterfall pours into its
    south end; the river splits round a mesa (the east channel dammed,
    with a sluice gate to fly through or a dam to fly over) and joins
    again; a narrow slot canyon twists off west and back, under a natural
    bridge; arches span the main channel, hoodoos stand on the plateau;
    at the north end the river runs off the edge of the world."""
    random.seed(32)
    HALF = 280.0
    # Past the terrain's edge and draw distance the background shows: the
    # plateau's color reads as more plateau, where water read as a hole.
    ground(HALF, hexcolor('#8f8a5a'))
    P = 74.0
    MAIN = [(-20, -232), (-12, -180), (28, -125), (10, -60), (-38, -12), (-30, 48), (18, 100), (40, 160), (6, 214), (0, 262)]
    EAST = [(10, -60), (62, -18), (56, 44), (18, 100)]
    SLOT = [(-38, -12), (-104, -30), (-150, 18), (-118, 70), (-56, 74), (-30, 48)]
    def distance(x, y, way):
        return min(segment_distance(x, y, *a, *b2) for a, b2 in zip(way, way[1:]))
    # On a terrain grid line, so the channel's bottom is where the water is.
    FEED_Y = -16.
    def height(x, y):
        top = P + 16 * noise2(x, y, 45.0, 3) - 8
        if y <= -232:
            # The canyon ends in a sheer cliff; the cave behind the falls
            # runs into it (the mouth below).
            return top
        cut = min(
            smooth((distance(x, y, MAIN) - 24 - 6 * math.sin(y / 40)) / 16.0),
            smooth((distance(x, y, EAST) - 15) / 12.0),
            smooth((distance(x, y, SLOT) - 6.5) / 4.0),
        )
        cover = 25*smooth((x-72)/8)*smooth((116-x)/12)*smooth((20-abs(y+24))/8)
        # A rock spit bounds the cycling east reservoir: wandering, of
        # uneven height, sloping into the water, always above high water
        # (11 m) along x = 32 where the reservoir meets the river.
        # The reservoir's feed: a stream channel across the east plateau
        # that pours off the rim just upstream of the dam.
        if x > 79:
            top -= 4 * smooth((10 - abs(y - FEED_Y)) / 6)
        middle = 32 + 3 * math.sin(y / 17.0)
        crest = 17 + 6 * noise2(x, y, 20.0, 2)
        bank = (crest * smooth((10 - abs(x - middle)) / 7)
                * smooth((y + 108) / 10) * smooth((8 - y) / 6))
        return max(top*cut,cover,bank)
    BANDS = [hexcolor(c) for c in ('#b5654a', '#c97b52', '#a85a43', '#d49a6a', '#9c4f3d')]
    TOP = hexcolor('#8f8a5a')
    def color(avg, normal):
        if normal.z > 0.85 and avg > P - 14:
            return shade(TOP, normal)
        return shade(BANDS[int(avg / 8) % len(BANDS)], normal)
    # The cave behind the waterfall: a rock tube into the cliff, its
    # mouth the tube's outer outline cut in the cliff wall, so the tube's
    # front rim lies in the wall's plane exactly.
    CAVE = dict(cx=-20., y=-232., span=22., rise=18., thick=4., base=-3., depth=30., segments=8)
    def cave_mouth():
        a, rise, thick = CAVE['span'] / 2, CAVE['rise'], CAVE['thick']
        center = CAVE['base'] + rise / 2
        ring = [2 * math.pi * k / (2 * CAVE['segments']) for k in range(2 * CAVE['segments'])]
        outer = [(CAVE['cx'] + (a + thick) * math.cos(t), center + (rise / 2 + thick) * math.sin(t)) for t in ring]
        # Above the waterline only: the ring's points, cut where they cross
        # z = 0.2, counter-clockwise from the right foot.
        z0 = 0.2
        loop = []
        n = len(outer)
        for k in range(n):
            p, q = outer[k], outer[(k + 1) % n]
            if p[1] >= z0:
                loop.append(p)
            if (p[1] - z0) * (q[1] - z0) < 0:
                t = (z0 - p[1]) / (q[1] - p[1])
                loop.append((p[0] + (q[0] - p[0]) * t, z0))
        start = min(range(len(loop)), key=lambda k: (loop[k][1] > z0 + 1e-6, -loop[k][0]))
        loop = loop[start:] + loop[:start]
        # Wall coordinates run along -x seen from the north: u is x.
        return loop
    terrain_mouths('Canyon',HALF,8.,height,color,[
        {'axis':'x','at':80.,'out':-1,'span':(-40.,-8.),
         'hole':[(-28.,3.),(-20.,3.),(-20.,9.),(-28.,9.)],
         'rock':hexcolor('#a85a43')},
        {'axis':'y','at':CAVE['y'],'out':1,'span':(-64.,24.),
         'hole':cave_mouth(),'rock':hexcolor('#9c4f3d')}])
    # Reuse the terrain's doorway wall from both sides instead of
    # layering a second facade over the same plane.
    cliff = bpy.data.objects['Canyon'].data
    for face in cliff.polygons:
        if all(abs(cliff.vertices[v].co.x-80)<1e-5 for v in face.vertices):
            face.material_index = 1
    secret = Builder('Survey cave')
    cave = Cells()
    wall, ceiling, floor_color = hexcolor('#805441'),hexcolor('#a76d4d'),hexcolor('#776854')
    def room(i0,j0,i1,j1,top=17.,bottom=3.):
        cave.add(i0,j0,i1,j1,top,wall,ceiling,floor_color,z0=bottom)
    room(0,17,5,20,14.)
    room(6,18,12,19,14.)
    room(13,14,20,21)
    room(5,21,6,26,14.)
    room(7,25,15,26,14.)
    room(16,22,17,26)
    room(12,0,23,5,24.,12.)
    # A loop round the survey gallery, then stairs to a dry upper chamber.
    for i,j in ((16,17),(17,17),(16,18),(17,18)):
        cave.remove(i,j,i,j)
    cave.stairs(16,13,0,-1,8,3.,12.,2,10.,wall,ceiling)
    for j in range(17,21):
        cave.open(0,j,-1,0)
    cave.light(hexcolor('#b9d4c5'),5)
    cave.build(secret,80.,-100.)
    secret.box(136,-40,142,-37,3,4.5,hexcolor('#6f5339'))
    # Survey markers lead through the loop to the reward chamber.
    for x,y,z in ((98,-24,5),(116,-24,5),(146,-36,5),(148,-62,10),(156,-88,14)):
        secret.box(x-.2,y-.2,x+.2,y+.2,z,z+.8,Lit(hexcolor('#b4d7c2')))
    prism(secret,166.,-88.,1.8,12.,17.,Lit(hexcolor('#87dccf')),sides=5,tip=3.)
    secret.box(79.2,-31,79.6,-30.6,0,14,hexcolor('#d8c9a5'))
    for z in (4.,8.,12.):
        secret.box(78.8,-31.1,79.7,-30.5,z,z+0.2,Lit(hexcolor('#e9cf6f')))
    secret.box(134,-99,142,-96,12,13.4,hexcolor('#5b655f'))
    beam(secret,(138,-100,17),(138,-96.8,17),.35,hexcolor('#69766b'))
    for x in (134.,142.):
        beam(secret,(x,-99,13),(x,-99,21),.24,hexcolor('#69766b'))
    secret.finish()
    machine=Builder('Ancient pump')
    for k in range(8):
        a,b=math.tau*k/8,math.tau*(k+1)/8
        ring=[(138+r*math.cos(t),-98.,17+r*math.sin(t))
              for r,t in ((2.8,a),(2.8,b),(3.5,b),(3.5,a))]
        machine.face(ring,hexcolor('#788d76'),(0,-1,0),flat=True,two=True)
        beam(machine,(138,-98,17),(138+2.8*math.cos(a),-98,17+2.8*math.sin(a)),.18,Lit(hexcolor('#86bbaa')))
    mover(machine,'ancient pump',(138,-98,17),'spin',37.,axis='y')
    rocks = Builder('Rocks')
    def point_on(way, t):
        lengths = [math.dist(a, b2) for a, b2 in zip(way, way[1:])]
        left = t * sum(lengths)
        for (a, b2), l in zip(zip(way, way[1:]), lengths):
            if left <= l:
                u = left / l
                return (a[0] + (b2[0] - a[0]) * u, a[1] + (b2[1] - a[1]) * u), math.atan2(b2[1] - a[1], b2[0] - a[0])
            left -= l
        return way[-1], 0.0
    arch_gates = []
    for t, rise in ((0.18, 36.0), (0.62, 30.0), (0.84, 40.0)):
        (x, y), heading = point_on(MAIN, t)
        rock_arch(rocks, x, y, heading, 66.0, rise, 9.0, 12.0, 0.0, BANDS)
        arch_gates.append({'at':(x,y),'z':3.,'style':'natural','width':14.,'height':10.,'heading':heading})
    (x, y), heading = point_on(SLOT, 0.5)
    rock_arch(rocks, x, y, heading, 20.0, 50.0, 8.0, 10.0, 0.0, BANDS)
    slot_gate={'at':(x,y),'z':3.,'style':'natural','width':8.,'height':12.,'heading':heading,
               'via':[(-104.,-30.,8.),(-38.,-12.,8.),(10.,-60.,8.),(28.,-125.,8.)]}
    for _ in range(30):
        x, y = random.uniform(-260, 260), random.uniform(-220, 240)
        if height(x, y) < P - 12:
            continue
        # Down to the lowest ground under its foot, so no gap shows on a
        # slope.
        base = min(height(x + 4 * math.cos(a), y + 4 * math.sin(a))
                   for a in (k * math.tau / 8 for k in range(8))) - 1.0
        base = min(base, height(x, y) - 1.0)
        h = random.uniform(8, 22)
        prism(rocks, x, y, random.uniform(2.0, 3.5), base, base + h, random.choice(BANDS))
        prism(rocks, x, y, random.uniform(3.5, 5.0), base + h, base + h + 2.0, hexcolor('#7a4a36'), bottom=True)
    for _ in range(18):
        (x, y), heading = point_on(MAIN, random.uniform(0.05, 0.95))
        x += random.uniform(-12, 12)
        y += random.uniform(-12, 12)
        prism(rocks, x, y, random.uniform(1.5, 3.0), 0.0, random.uniform(1.0, 3.0), hexcolor('#6f5a4a'), sides=5)
    for t in (.12,.34,.57,.76):
        (x,y),heading=point_on(MAIN,t)
        prism(rocks,x+9,y,4.,0.,2.4,hexcolor('#aa936b'),sides=6)
        rocks.oriented_box((x+9,y),heading,(4.,.5),2.4,2.9,hexcolor('#79624b'))
    # The dam across the east channel; its spillway behind a sluice gate.
    (dx, DY), heading = point_on(EAST, 0.45)
    DH = 60.0
    RX0, RX1, RY0, RY1 = 32., 176., -100., DY-4.2
    CON = hexcolor('#b8b4aa')
    CON_DARK = hexcolor('#9c988e')
    # The dam spans the east channel only, its ends buried in the rock
    # walls, its top below the rim; the west river runs free.
    DX0, DX1 = 26., 94.
    rocks.box(DX0, DY - 4, dx - 7, DY + 4, 0.0, DH, CON)
    rocks.box(dx + 7, DY - 4, DX1, DY + 4, 0.0, DH, CON)
    rocks.box(dx - 7, DY - 4, dx + 7, DY + 4, 14.0, DH, CON)
    # Buttresses step down the downstream face, a parapet runs the top.
    for x in (dx - 22., dx - 12., dx + 12., dx + 22.):
        for k, (depth, top) in enumerate(((3., DH - 4.), (6., DH * 0.6), (9., DH * 0.3))):
            rocks.box(x - 1.6, DY + 4 + depth - 3., x + 1.6, DY + 4 + depth, 0.0, top, CON_DARK)
    # Parapet, open where the course crosses the top.
    for x0, x1 in ((DX0, dx - 6.), (dx + 6., DX1)):
        rocks.box(x0, DY + 3.4, x1, DY + 4, DH, DH + 1.2, CON_DARK)
    rocks.finish()
    gate = Builder('gate')
    gate.box(dx - 7, DY - 4.8, dx + 7, DY - 4.2, 0.0, 14.0, hexcolor('#5f6a72'))
    mover(gate, 'gate', (dx, DY - 4.5, 0.0), 'slide', 60.0)
    mover_path('gate', [(dx, DY - 4.5, 13.0)])
    collider('gate', 1, (dx, DY - 4.5, 7.0), (7.0, 0.4, 7.0))
    control=Builder('Dam control deck')
    control.box(DX0,DY-2,DX1,DY+2,DH,DH+.5,hexcolor('#687f85'))
    # The deck spans the gap between the channel walls, its gates in the
    # middle of it, well clear of the rock.
    KX0, KX1 = 40., 78.
    control.box(KX0,DY-12,KX1,DY-3,22.,24.,hexcolor('#687f85'),bottom=True)
    # A railing along the deck's front.
    for x in range(int(KX0)+2, int(KX1), 4):
        control.box(x-.1,DY-11.9,x+.1,DY-11.7,24.,25.,hexcolor('#5f6a72'))
    control.box(KX0,DY-11.9,KX1,DY-11.7,25.,25.2,hexcolor('#5f6a72'),bottom=True)
    for x in (42.,52.,62.,72.):
        beam(control,(x,DY-3,12.),(x,DY-11,23.),.5,hexcolor('#5f6a72'))
    for y in (DY-1.8,DY+1.8):
        for x0,x1 in ((DX0+1,dx-4),(dx+4,DX1-1)):
            beam(control,(x0,y,DH+1.8),(x1,y,DH+1.8),.18,hexcolor('#5f6a72'))
        for x in range(int(DX0)+4,int(DX1),10):
            if abs(x-dx)>4:
                beam(control,(x,y,DH+.5),(x,y,DH+1.8),.18,hexcolor('#5f6a72'))
    # Signal towers at the deck's ends, against the channel walls, clear
    # of its gates.
    SIGNALS = (KX0+1., KX1-1.)
    for x in SIGNALS:
        control.box(x-1.8,DY-6.4,x+1.8,DY-6.25,0,15,hexcolor('#3c505b'))
        control.box(x-1.8,DY-6.4,x+1.8,DY-6.25,16,41,hexcolor('#3c505b'))
    control.finish()
    track('Reservoir circuit',[
        {'at':(-12.,-180.),'z':1.5,'width':8.,'height':5.,'heading':math.pi/2},
        arch_gates[0],
        {'at':(48.,DY-9),'z':24.5,'width':5.,'height':5.,'heading':0.,'floor':lambda x,y:24.},
        {'at':(63.,DY-9),'z':24.5,'width':5.,'height':5.,'heading':0.,'floor':lambda x,y:24.,
         'via':[(71.,DY-9,28.),(71.,DY-9,DH+4),(dx,DY-9,DH+4)]},
        {'at':(dx,DY),'z':DH+1,'width':6.,'height':4.,'heading':math.pi/2,'floor':lambda x,y:DH+.5},
        arch_gates[1],arch_gates[2],slot_gate,
    ])
    signal=Builder('sluice signal')
    for x in SIGNALS:
        for lo,hi,color in ((1,14,'#64d291'),(14,27,'#f6b344')):
            signal.face([(x-1.5,DY-6.2,lo),(x+1.5,DY-6.2,lo),
                         (x+1.5,DY-6.2,hi),(x-1.5,DY-6.2,hi)],
                        Lit(hexcolor(color)),(0,-1,0),flat=True)
    mover(signal,'sluice signal',(dx,DY-6.2,0),'slide',60.)
    mover_path('sluice signal',[(dx,DY-6.2,13.)])
    beacon=Builder('dam beacon')
    octahedron(beacon,1.2,Lit(hexcolor('#f6b344')))
    for vertex in beacon.bm.verts:
        vertex.co += Vector((dx,DY,DH+9))
    mover(beacon,'dam beacon',(dx,DY,DH+9),'spin',6.)
    # Only the enclosed east reservoir and survey galleries cycle.
    # Steady river regions meet it underneath the dam/retaining wall.
    basin = Builder('reservoir')
    basins=[(RX0,RY0,88.,RY1),(88.,RY0,RX1,12.)]
    for index,(x0,y0,x1,y1) in enumerate(basins,1):
        basin.box(x0,y0,x1,y1,-100.,1.,Lit(hexcolor('#3d7ea6')),bottom=True)
        collider('reservoir',index,((x0+x1)/2,(y0+y1)/2,-49.5),((x1-x0)/2,(y1-y0)/2,50.5))
    for face in basin.bm.faces:
        face.material_index = 1
    water = mover(basin,'reservoir',(0,0,0),'slide',60.,phase=0.4)
    water['water'] = '#3d7ea6'
    mover_path('reservoir',[(0.,0.,10.)])
    river = Builder('river')
    extent = HALF+50
    regions = [(-extent,-extent,RX0,extent),(RX1,-extent,extent,extent),
               (RX0,-extent,RX1,RY0),(RX0,RY1,88.,extent),(88.,12.,RX1,extent)]
    for index,(x0,y0,x1,y1) in enumerate(regions,1):
        river.box(x0,y0,x1,y1,-100.,1.,Lit(hexcolor('#3d7ea6')),bottom=True)
        collider('river',index,((x0+x1)/2,(y0+y1)/2,-49.5),((x1-x0)/2,(y1-y0)/2,50.5))
    for face in river.bm.faces:
        face.material_index = 1
    water=mover(river,'river',(0,0,0),'slide',1.)
    water['water']='#3d7ea6'
    mover_path('river',[(0.,0.,0.)])
    # The stream down its channel in steps, then over the rim beside the
    # survey cave's cliff into the reservoir, foam rising and falling with
    # the water.
    stream = Builder('feed stream')
    WATER = Lit(hexcolor('#3d7ea6'))
    steps = []
    for x0 in range(80, 232, 8):
        steps.append((x0, min(height(x0, FEED_Y), height(x0 + 8, FEED_Y)) + 1.5))
    for (x0, z), (x1, z1) in zip(steps, steps[1:] + [(232, None)]):
        stream.flat(x0, FEED_Y - 2.4, x1, FEED_Y + 2.4, z, WATER)
        if z1 is not None and abs(z1 - z) > 0.05:
            sheet(stream, (x1, FEED_Y - 2.4), (x1, FEED_Y + 2.4), min(z, z1), max(z, z1), WATERFALL)
    lip = steps[0][1]
    sheet(stream, (79.6, FEED_Y - 2.8), (79.6, FEED_Y + 2.8), 0., lip, WATERFALL)
    for y0, y1 in ((FEED_Y - 2.4, FEED_Y - 1.2), (FEED_Y + 0.2, FEED_Y + 1.6)):
        sheet(stream, (79.3, y0), (79.3, y1), 0., lip - 1.5, SPRAY_SHEET)
    still(stream, 'feed stream')
    landing = Builder('feed landing')
    landing.flat(70., FEED_Y - 5., 79., FEED_Y + 5., 1.06, Lit(hexcolor('#d7ecf0')))
    mover(landing, 'feed landing', (0., 0., 0.), 'slide', 60., phase=0.4)
    mover_path('feed landing', [(0., 0., 10.)])
    # A second feed: a fall down its east wall into the south arm,
    # foam where it lands; the arm fills and drains with the sluice.
    feed=Builder('reservoir feed')
    sheet(feed,(46.5,-74.),(46.5,-88.),0.,72.,WATERFALL)
    for y0,y1 in ((-86.,-83.),(-80.,-76.)):
        sheet(feed,(46.1,y0),(46.1,y1),0.,68.,SPRAY_SHEET)
    feed.flat(46.,-88.5,47.5,-73.5,72.05,Lit(hexcolor('#eef5f7')))
    still(feed,'reservoir feed')
    splash=Builder('feed foam')
    splash.flat(38.,-90.,46.,-72.,1.06,Lit(hexcolor('#d7ecf0')))
    mover(splash,'feed foam',(0.,0.,0.),'slide',60.,phase=0.4)
    mover_path('feed foam',[(0.,0.,10.)])
    foam=Builder('sluice foam')
    for offset in (-4.,0.,4.):
        foam.flat(dx+offset-1.1,DY+4.5,dx+offset+1.1,DY+8.5,1.06,Lit(hexcolor('#bad8dd')))
    still(foam,'sluice foam')

    # The grotto's waterfall, with the way in behind it.
    # Enclose the existing slot: fly through a cave behind the falls,
    # rather than across an exposed strip ending at a fog plane.
    throat = Builder('Waterfall cave')
    # Flown south into the cliff: the tube's north rim sits in the wall.
    rock_arch(throat, CAVE['cx'], CAVE['y'] - CAVE['depth'] / 2, -math.pi / 2,
              CAVE['span'], CAVE['rise'], CAVE['thick'], CAVE['depth'], CAVE['base'],
              [hexcolor(c) for c in ('#6e4537', '#805441', '#5e3a2f')],
              segments=CAVE['segments'], full=True)
    # The tube's far end is closed: past the mist there is only rock.
    a_, c_ = CAVE['span'] / 2, CAVE['base'] + CAVE['rise'] / 2
    end = CAVE['y'] - CAVE['depth']
    throat.face([(CAVE['cx'] + a_ * math.cos(t), end, c_ + CAVE['rise'] / 2 * math.sin(t))
                 for t in (2 * math.pi * k / 16 for k in range(16))],
                hexcolor('#4e3128'), (0, 1, 0))
    # Glistening drips on the cave roof and crystal clusters along its
    # walls lead in to the mist; the far end glows with it.
    GLOW = Lit(hexcolor('#93d8df'))
    for k, yy in enumerate((-238., -244., -250.)):
        for xx in (-25., -15.):
            prism(throat, xx + (k % 2) * 2., yy, 0.5, 11., 12.5, GLOW, sides=4, bottom=True)
    crystal = random.Random(5)
    for yy in (-236., -241., -246., -251., -256.):
        for side in (-1, 1):
            for _ in range(2):
                cx = CAVE['cx'] + side * crystal.uniform(8.0, 9.6)
                cy = yy + crystal.uniform(-1.5, 1.5)
                prism(throat, cx, cy, crystal.uniform(0.3, 0.6), 0.5, crystal.uniform(1.5, 3.5),
                      Lit(hexcolor(crystal.choice(('#93d8df', '#b6f0ff', '#7fc7e8')))), sides=4,
                      tip=crystal.uniform(0.8, 1.6))
    throat.face([(CAVE['cx'] + (CAVE['span'] / 2 - 0.3) * math.cos(t), end + 0.3,
                  CAVE['base'] + CAVE['rise'] / 2 + (CAVE['rise'] / 2 - 0.3) * math.sin(t))
                 for t in (2 * math.pi * k / 16 for k in range(16))],
                Lit(hexcolor(WATER_FOG)), (0, 1, 0))
    throat.finish()
    # Fluted rock ribs, overlapping and of uneven height, break up the
    # cliff either side of the falls, half sunk in its face.
    ledges = Builder('Cliff ledges')
    ledge = random.Random(9)
    RIB = [hexcolor(c) for c in ('#805441', '#9c4f3d', '#8a4a39', '#a85a43')]
    for x in [-63. + 4.5 * k for k in range(6)] + [1. + 4.5 * k for k in range(6)]:
        rim = height(x, -232.)
        top_ = rim * ledge.uniform(0.45, 0.95)
        prism(ledges, x + ledge.uniform(-1., 1.), -232.8 + ledge.uniform(0., 1.),
              ledge.uniform(2.6, 3.8), 0., top_, ledge.choice(RIB), sides=5,
              tip=ledge.uniform(3., 8.))
    ledges.finish()
    falls = Builder('Waterfall')
    # The curtain over the cave mouth, from the rim: streaks in front of
    # the sheet, a lip of white water, foam where it lands.
    top = height(-20., -232.)
    sheet(falls, (-38.0, -230.6), (-2.0, -230.6), 0.0, top, WATERFALL)
    # Streaks of white water of uneven width and length, at uneven depths.
    streak = random.Random(11)
    x = -37.5
    while x < -3.:
        w = streak.uniform(0.6, 2.4)
        sheet(falls, (x, -230.3 + streak.uniform(0., 0.25)), (x + w, -230.3 + streak.uniform(0., 0.25)),
              0.0, top - streak.uniform(0.5, 9.), streak.choice((SPRAY_SHEET, hexcolor('#d3eef7'))))
        x += w + streak.uniform(0.6, 2.8)
    falls.flat(-39., -231.5, -1., -229.5, top + 0.05, Lit(hexcolor('#eef5f7')))
    # The plunge pool: a ring of foam round the foot of the falls.
    for k in range(9):
        a0, a1 = math.pi * (0.05 + 0.1 * k), math.pi * (0.15 + 0.1 * k)
        ring = [(-20. + r * math.cos(a), -231. + r * math.sin(a)) for r, a in ((18., a0), (24., a0), (24., a1), (18., a1))]
        falls.face([(x_, y_, 1.06) for x_, y_ in ring], Lit(hexcolor('#d7ecf0')), (0, 0, 1), flat=True)
    falls.flat(-39., -230., -1., -224., 1.07, Lit(hexcolor('#eef5f7')))
    still(falls, 'waterfall')
    # Spray hangs at the foot of the falls: flying in, a moment of white.
    fog('falls spray', (-20.0, -229.0, 8.0), (18.0, 1.5, 8.0), WATER_FOG)
    fog('grotto canyon', (-20.0, -252.0, 7.0), (10.0, 1.2, 7.0), WATER_FOG)
    fog_portal('grotto canyon', (-20.0, -252.0, 7.0), math.pi / 2, 9.0, 6.0)
    outlet = Builder('Rock spillway')
    # A natural bridge over the last bend, before the river runs off.
    rock_arch(outlet,0.,238.,math.pi/2,74.,44.,8.,14.,0.,BANDS)
    # Boulders on the lip.
    for x in (-34., -22., -9., 7., 19., 31.):
        prism(outlet, x, 252. + (x % 3), 2.4, 0., 2.6, hexcolor('#6f5a4a'), sides=5)
    # Buttresses narrow the canyon into a gorge at the lip.
    gorge = random.Random(13)
    for side in (-1, 1):
        for y, x in ((222., 44.), (234., 40.), (246., 36.), (256., 34.)):
            prism(outlet, side * (x + gorge.uniform(-2., 2.)), y, gorge.uniform(5., 8.), 0.,
                  gorge.uniform(30., 60.), gorge.choice(BANDS), sides=6, bottom=True)
    outlet.finish()
    # Rapids: foam streaks along the last stretch, thicker toward the lip.
    rapids = Builder('Rapids')
    foam = random.Random(17)
    for _ in range(46):
        y = foam.uniform(196., 250.)
        x = 3. * (262. - y) / 48. + foam.uniform(-22., 22.) * (0.6 + 0.4 * (y - 196.) / 54.)
        rapids.flat(x - 0.5, y - foam.uniform(2., 5.), x + 0.5, y, 1.06,
                    Lit(hexcolor(foam.choice(('#d7ecf0', '#eef5f7', '#b9dbe6')))))
    still(rapids, 'rapids')
    # The edge of the world: white water over the lip, then a wall of
    # spray between the canyon walls, white at the foot, fading to sky.
    spray = Builder('Spray')
    for y0, y1, color in ((246., 251., '#d7ecf0'), (251., 254., '#eef5f7')):
        spray.flat(-44., y0, 44., y1, 1.06, Lit(hexcolor(color)))
    FADE = ('#f2f8fa', '#e7f2f6', '#d9ecf3', '#cae4f0', '#bcdcec', '#aed4e9', '#a2cde7', '#97c7e5')
    for y, height_ in ((256., 30.), (259., 80.)):
        for k in range(len(FADE)):
            z0, z1 = height_ * k / len(FADE), height_ * (k + 1) / len(FADE)
            sheet(spray, (-60.0, y), (60.0, y), z0, z1, Lit(hexcolor(FADE[k])))
    # A rainbow in the spray.
    for k, color in enumerate(('#e8504a', '#f39a3c', '#f5d84a', '#69c86c', '#4f9fe0', '#8a6ad6')):
        r0, r1 = 40. - k * 1.4, 40. - (k + 1) * 1.4
        for n in range(14):
            a0, a1 = math.pi * (0.12 + 0.76 * n / 14), math.pi * (0.12 + 0.76 * (n + 1) / 14)
            spray.face([(r0 * math.cos(a0), 255.4, r0 * math.sin(a0) - 6.),
                        (r0 * math.cos(a1), 255.4, r0 * math.sin(a1) - 6.),
                        (r1 * math.cos(a1), 255.4, r1 * math.sin(a1) - 6.),
                        (r1 * math.cos(a0), 255.4, r1 * math.sin(a0) - 6.)],
                       Lit(hexcolor(color)), (0, -1, 0), flat=True, two=True)
    still(spray, 'spray')
    fog('falls canyon', (0.0, 266.0, 22.0), (30.0, 3.0, 20.0), SPRAY)
    fog_portal('falls canyon', (0.0, 266.0, 22.0), math.pi / 2, 26.0, 16.0)
    # A courier glider down the canyon and back, eagles, a raft.
    glider = Builder('glider')
    glider.face([(0, 2.5, 0), (-6, -1.5, 0), (0, -0.5, 0.2), (6, -1.5, 0)], hexcolor('#f2f2f2'), (0, 0, 1), flat=True, two=True)
    glider.box(-0.3, -2.0, 0.3, 2.0, -0.6, 0.0, hexcolor('#e04a2f'))
    mover(glider, 'glider', (0.0, 0.0, 0.0), 'path', 90.0)
    mover_path('glider', [(x + 6, y, 26) for x, y in MAIN[1:-1]] + [(x - 6, y, 34) for x, y in reversed(MAIN[1:-1])])
    eagles = Builder('eagles')
    for k in range(3):
        a = 2 * math.pi * k / 3
        ex, ey = 5 * math.cos(a), 5 * math.sin(a)
        eagles.face([(ex - 1.2, ey, 0), (ex, ey + 0.6, 0.3), (ex + 1.2, ey, 0)], hexcolor('#3b2a1e'), (0, 0, 1), flat=True, two=True)
    mover(eagles, 'eagles', (0.0, 0.0, 0.0), 'path', 40.0)
    mover_path('eagles', [(30 + 50 * math.cos(a), 10 + 50 * math.sin(a), 110) for a in (2 * math.pi * k / 10 for k in range(10))])
    raft = Builder('raft')
    raft.box(-1.4, -2.4, 1.4, 2.4, 1.05, 1.45, hexcolor('#8a6a45'))
    mover(raft, 'raft', (0.0, 0.0, 0.0), 'path', 130.0)
    mover_path('raft', [(x + 5, y, 0.0) for x, y in MAIN[1:-1]] + [(x - 5, y, 0.0) for x, y in reversed(MAIN[1:-1])])
    journey_sprint('River run',[
        ('journey_canyon','Gate Reservoir circuit 01','forward',6.,4.),
        ('journey_canyon','Gate Reservoir circuit 02','forward',6.,4.),
        ('journey_canyon','Gate Reservoir circuit 03','forward',6.,4.),
        ('journey_canyon','Gate Reservoir circuit 04','forward',6.,4.),
        ('journey_canyon','Gate Reservoir circuit 05','forward',6.,4.),
        ('journey_canyon','Gate Reservoir circuit 06','forward',14.,10.),
        ('journey_canyon','Gate Reservoir circuit 07','forward',14.,10.),
        ('journey_canyon','falls canyon','forward',26.,16.),
        ('journey_falls','Gate Spray spiral 01','forward',6.,6.),
        ('journey_falls','Gate Spray spiral 02','forward',6.,6.),
        ('journey_falls','Gate Spray spiral 03','forward',5.,5.),
    ])
    # The menu preview's shot, chosen by eye from the converter's picks.
    preview(-42.0, -14.0, 13.0, 1.309)
    spawn(-12.0, -200.0, 0.0, math.pi / 2)
    orbit(10.0, -60.0, 40.0, 40.0)

def journey_falls():
    """Stage S3: over the edge, down a 230 m pit of spray past rock spires
    and a turning ring of rock, into the sky."""
    random.seed(33)
    HALF = 130.0
    ground(HALF, hexcolor('#d6e6ec'))
    def height(x, y):
        r = math.hypot(x, y)
        return 222 * smooth((r - 74) / 22) * (0.95 + 0.07 * noise2(x, y, 30.0, 5))
    ROCKS = [hexcolor(c) for c in ('#6f7a80', '#7d878c', '#5f696f')]
    def color(avg, normal):
        return shade(ROCKS[int(avg / 25) % 3], normal)
    terrain('Pit', HALF, 13.0, height, color)
    outlet = Builder('Canyon spillway mouth')
    # Falls already reaches the export ceiling: a shallow cliff lintel
    # leaves the full portal opening beneath it without a taller arch.
    outlet.box(-36.,-67.,36.,-43.,234.8,234.9,ROCKS[1])
    for x in (-40.,40.):
        prism(outlet,x,-55.,8.,192.,234.9,ROCKS[2])
    outlet.finish()
    fog('falls canyon', (0.0, -55.0, 214.0), (30.0, 3.0, 20.0), SPRAY)
    fog_portal('falls canyon', (0.0, -55.0, 214.0), math.pi / 2, 26.0, 16.0)
    water = Builder('Falling water')
    sheet(water, (-14.,-70.),(14.,-70.),130.,228.,WATERFALL)
    sheet(water, (-26.,-52.),(-8.,-52.),65.,145.,WATERFALL)
    sheet(water, (8.,-32.),(22.,-32.),1.,80.,WATERFALL)
    still(water, 'falling water')
    pool = Builder('Plunge pool')
    pool.disc(0.,0.,24.,0.3,hexcolor('#609daa'),sides=16)
    pool.finish()
    spires = Builder('Spires')
    for k in range(11):
        a = 2 * math.pi * k / 11 + 0.4
        d = random.uniform(24, 60)
        x, y = d * math.cos(a), d * math.sin(a)
        top = random.uniform(70, 190)
        prism(spires, x, y, random.uniform(4, 7), 0.0, top, random.choice(ROCKS), tip=random.uniform(8, 16))
        # A ledge or two jutting from the spire.
        for z in (top * 0.45, top * 0.75):
            spires.oriented_box((x + 5 * math.cos(a + 1.3), y + 5 * math.sin(a + 1.3)), a, (5.0, 3.0), z, z + 2.5,
                                random.choice(ROCKS))
    spires.finish()
    # A second ring lower down, turning the other way.
    low = Builder('low ring')
    for k in range(5):
        a = 2 * math.pi * k / 5
        x, y = 30 * math.cos(a), 30 * math.sin(a)
        low.oriented_box((x, y), a + math.pi / 2, (7.0, 2.5), 58.0, 66.0, random.choice(ROCKS))
        collider('low ring', k + 1, (x, y, 62.0), (7.0, 2.5, 4.0), a + math.pi / 2)
    mover(low, 'low ring', (0.0, 0.0, 62.0), 'spin', -18.0)
    # Boulders tumbling down the spray, and up again on the updraft.
    for k in range(4):
        rock = Builder(f'boulder {k}')
        octahedron(rock, 2.4 + k * 0.5, random.choice(ROCKS))
        a = 2 * math.pi * k / 4 + 0.7
        x, y = 48 * math.cos(a), 48 * math.sin(a)
        mover(rock, f'boulder {k}', (x, y, 205.0), 'slide', 9.0 + 2 * k, phase=0.25 * k)
        mover_path(f'boulder {k}', [(x, y, 25.0)])
    ring = Builder('ring')
    for k in range(6):
        a = 2 * math.pi * k / 6
        x, y = 42 * math.cos(a), 42 * math.sin(a)
        ring.oriented_box((x, y), a + math.pi / 2, (8.0, 3.0), 108.0, 118.0, random.choice(ROCKS))
        collider('ring', k + 1, (x, y, 113.0), (8.0, 3.0, 5.0), a + math.pi / 2)
    mover(ring, 'ring', (0.0, 0.0, 113.0), 'spin', 24.0)
    funnel = Builder('Plunge pool outlet')
    rock_throat(funnel,0.,0.,[(2.,32.),(14.,32.),(28.,38.)],6.,ROCKS)
    funnel.finish()
    fog('falls skylands', (0.0, 0.0, 10.0), (22.0, 22.0, 1.5), SPRAY)
    fog_portal('falls skylands', (0.0, 0.0, 10.0), 0.0, 20.0, 20.0, dive=True)
    spawn(0.0, -45.0, 0.0, math.pi / 2)
    orbit(0.0, 0.0, 150.0, 50.0)

def journey_skylands():
    """Region: the sky islands at sunset. You arrive falling through the
    spray under the big island's waterfall. Eighteen islands: ponds
    pouring off their rims, rope bridges between neighbors, ruins, rock
    rings floating to fly through, a castle with a portcullis on the
    middle island; balloons, an airship, birds and a drifting rock. Down
    the dark smoke column to the volcano."""
    random.seed(34)
    HALF = 260.0
    ground(HALF, hexcolor('#8cbede'))
    GRASS, ROCK = hexcolor('#5e9a45'), hexcolor('#7a6a5c')
    POND = hexcolor('#3a8fc4')
    STONE = hexcolor('#c9c2b0')
    isles = Builder('Islands')
    ISLANDS = [(0, -150, 140, 36), (0, 40, 110, 48), (-130, -50, 80, 26), (120, -70, 95, 24), (-100, 120, 130, 22),
               (130, 120, 70, 28), (-190, 50, 50, 18), (70, -180, 60, 16), (-40, -70, 175, 14), (190, -10, 150, 16),
               (-200, -140, 110, 20), (200, -150, 40, 22), (-60, 200, 90, 20), (60, 200, 160, 18), (-180, 190, 60, 16),
               (190, 200, 120, 14), (-70, -200, 30, 18), (110, 30, 30, 15)]
    rims = []
    for k, (x, y, top, r) in enumerate(ISLANDS):
        ring = sky_island(isles, x, y, top, r, GRASS, ROCK, seed=k)
        rims.append(ring)
        if k == 1:
            continue
        for _ in range(int(r / 6)):
            a, d = random.uniform(0, 2 * math.pi), random.uniform(0, r * 0.55)
            isles.cone(x + d * math.cos(a), y + d * math.sin(a), top, random.uniform(5, 9), random.uniform(1.5, 2.4),
                       hexcolor(random.choice(['#2f6b3a', '#367a40'])))
        if k % 3 == 2:
            # Ruins: a ring of broken columns.
            for n in range(6):
                a = 2 * math.pi * n / 6
                prism(isles, x + r * 0.35 * math.cos(a), y + r * 0.35 * math.sin(a), 0.9, top,
                      top + random.uniform(3, 9), STONE, sides=6)
    isles.finish()
    # Ponds, and their streams pouring off the rims.
    falls = Builder('Island falls')
    ponds = Builder('Ponds')
    for k in (0, 2, 4, 5, 9, 12, 13):
        x, y, top, r = ISLANDS[k]
        a = 1.1 * k
        px, py = x + r * 0.25 * math.cos(a), y + r * 0.25 * math.sin(a)
        ponds.disc(px, py, r * 0.22, top + 0.03, POND, sides=8)
        ex, ey = x + r * 0.92 * math.cos(a), y + r * 0.92 * math.sin(a)
        tx, ty = -math.sin(a) * 3, math.cos(a) * 3
        sheet(falls, (ex - tx, ey - ty), (ex + tx, ey + ty), max(0.0, top - 70.0), top, WATERFALL)
    ponds.finish()
    still(falls, 'island falls')
    # Anchored suspension bridges: short planks follow a shallow sag,
    # with posts and continuous hand ropes instead of two broad ramps.
    bridges = Builder('Bridges')
    PLANK, ROPE_C = hexcolor('#8a6a45'), hexcolor('#5a4636')
    bridge_openings = []
    for a, c in ((1, 2), (1, 3), (2, 6), (4, 12), (5, 15), (3, 9), (0, 16), (1, 17)):
        ax, ay, at_, ar = ISLANDS[a]
        cx, cy, ct, cr = ISLANDS[c]
        d = math.hypot(cx - ax, cy - ay)
        if abs(at_ - ct) > 45 or d > 140:
            continue
        ux, uy = (cx - ax) / d, (cy - ay) / d
        p0 = (ax + ux * ar * 0.7, ay + uy * ar * 0.7, at_ + .25)
        p1 = (cx - ux * cr * 0.7, cy - uy * cr * 0.7, ct + .25)
        length = math.dist(p0, p1)
        steps = max(4, round(length / 3.))
        sag = min(4., length * .04)
        def along(t):
            return (p0[0]+(p1[0]-p0[0])*t, p0[1]+(p1[1]-p0[1])*t,
                    p0[2]+(p1[2]-p0[2])*t-4*sag*t*(1-t))
        for n in range(steps):
            lo, hi = n / steps, (n + .93) / steps
            q0, q1 = along(lo), along(hi)
            bridges.face([(q0[0]-uy*1.6,q0[1]+ux*1.6,q0[2]),
                          (q1[0]-uy*1.6,q1[1]+ux*1.6,q1[2]),
                          (q1[0]+uy*1.6,q1[1]-ux*1.6,q1[2]),
                          (q0[0]+uy*1.6,q0[1]-ux*1.6,q0[2])],PLANK,(0,0,1),flat=True,two=True)
            end = along((n+1)/steps)
            for side in (-1,1):
                u, v = -uy*1.6*side, ux*1.6*side
                beam(bridges,(q0[0]+u,q0[1]+v,q0[2]+1.4),
                     (end[0]+u,end[1]+v,end[2]+1.4),.12,ROPE_C)
                if n%3==0:
                    beam(bridges,(q0[0]+u,q0[1]+v,q0[2]-.3),
                         (q0[0]+u,q0[1]+v,q0[2]+1.5),.15,ROPE_C)
        heading=math.atan2(uy,ux)
        for point,direction in ((p0,-1),(p1,1)):
            x,y,z=point
            bridges.oriented_box((x+direction*ux*2,y+direction*uy*2),heading,(2.,2.),z-.35,z,PLANK)
        for point in (p0,p1):
            for side in (-1,1):
                x,y,z=point
                x,y=x-uy*2.*side,y+ux*2.*side
                beam(bridges,(x,y,z-.5),(x,y,z+3.),.35,PLANK)
        mid = along(.5)
        # Fly underneath the open center span, not through its handrails.
        bridge_openings.append((mid,math.atan2(uy,ux)+math.pi/2))
    bridges.finish()
    # Rock rings floating in the open, to fly through.
    rings = Builder('Rings')
    hoops = ((-60, -10, 95, 0.4), (60, 90, 120, 1.9), (150, -110, 75, 0.0), (-150, 120, 90, 2.4), (20, -100, 155, 1.2))
    for cx, cy, z, heading in hoops:
        rock_arch(rings, cx, cy, heading, 18.0, 18.0, 4.0, 5.0, z - 9.0, [ROCK, hexcolor('#6a5a4c')], segments=6, full=True)
    rings.finish()
    # These markers reuse rock hoops and open bridge spans; no duplicate frames.
    sky_stops = [
        {'at': (15.,-150.), 'z': 140.5, 'width': 5., 'heading': math.pi/2, 'floor': lambda x,y: 140.},
        {'at': (20.,-100.), 'z': 149., 'style': 'natural', 'width': 12., 'height': 12., 'heading': 1.2},
        {'at': (-60.,-10.), 'z': 89., 'style': 'natural', 'width': 12., 'height': 12., 'heading': .4},
    ]
    for mid,heading in bridge_openings[:2]:
        sky_stops.append({'at': mid[:2], 'z': mid[2]-8., 'style': 'natural',
                          'width': 9., 'height': 6., 'heading': heading})
    sky_stops += [
        {'at': (0.,16.), 'z': 110.5, 'style': 'natural', 'width': 9., 'height': 8., 'heading': math.pi/2,
         'via': [(-15.,28.,115.),(-15.,56.,115.),(0.,72.,126.)]},
        {'at': (60.,90.), 'z': 114., 'style': 'natural', 'width': 12., 'height': 12., 'heading': 1.9},
        {'at': (-150.,120.), 'z': 84., 'style': 'natural', 'width': 12., 'height': 12., 'heading': 2.4},
        {'at': (70.,190.), 'z': 160.5, 'style': 'flag', 'reach': 8., 'height': 8.,
         'heading': 0., 'floor': lambda x,y: 160.},
        {'at': (150.,-110.), 'z': 69., 'style': 'natural', 'width': 12., 'height': 12., 'heading': math.pi},
    ]
    track('Cloud circuit',sky_stops)
    # The castle on the middle island.
    castle = Builder('Castle')
    ROOF = hexcolor('#8a3b2e')
    cx, cy, base = 0.0, 40.0, 110.0
    H = 24.0
    castle.box(cx - 25, cy - 25, cx - 5, cy - 23, base, base + 12, STONE)
    castle.box(cx + 5, cy - 25, cx + 25, cy - 23, base, base + 12, STONE)
    castle.box(cx - 5, cy - 25, cx + 5, cy - 23, base + 9, base + 12, STONE)
    castle.box(cx - 25, cy + 23, cx + 25, cy + 25, base, base + 12, STONE)
    castle.box(cx - 25, cy - 23, cx - 23, cy + 23, base, base + 12, STONE)
    castle.box(cx + 23, cy - 23, cx + 25, cy + 23, base, base + 12, STONE)
    for tx, ty in ((cx - 25, cy - 25), (cx + 25, cy - 25), (cx - 25, cy + 25), (cx + 25, cy + 25)):
        castle.box(tx - 4, ty - 4, tx + 4, ty + 4, base, base + 20, STONE)
        hip_roof(castle, tx - 4, ty - 4, tx + 4, ty + 4, base + 20, 8.0, ROOF)
    castle.box(cx - 8, cy - 2, cx + 8, cy + 14, base, base + H, STONE)
    hip_roof(castle, cx - 8, cy - 2, cx + 8, cy + 14, base + H, 9.0, ROOF)
    castle.finish()
    port = Builder('portcullis')
    port.box(cx - 5, cy - 24.4, cx + 5, cy - 23.8, base, base + 9, hexcolor('#3a3b3d'))
    mover(port, 'portcullis', (cx, cy - 24.1, base), 'slide', 10.0)
    mover_path('portcullis', [(cx, cy - 24.1, base + 8.5)])
    collider('portcullis', 1, (cx, cy - 24.1, base + 4.5), (5.0, 0.4, 4.5))
    # The big island's waterfall, and the spray you arrive in under it.
    big = Builder('Big falls')
    sheet(big, (-8.0, -187.0), (8.0, -187.0), 30.0, 140.0, WATERFALL)
    still(big, 'big falls')
    outlet = Builder('Island waterfall outlet')
    rock_throat(outlet,0.,-200.,[(68.,32.),(82.,32.),(96.,38.)],6.,
                [hexcolor(c) for c in ('#746b56','#837760','#655f4e')])
    outlet.finish()
    fog('falls skylands', (0.0, -200.0, 82.0), (22.0, 22.0, 1.5), SPRAY)
    fog_portal('falls skylands', (0.0, -200.0, 82.0), 0.0, 20.0, 20.0, dive=True)
    crater = Builder('Ruined smoke crater')
    rock_throat(crater,190.,110.,[(42.,24.),(60.,24.),(80.,32.)],9.,
                [hexcolor(c) for c in ('#746b56','#655f4e','#877864')])
    for k in range(6):
        a = math.tau*k/6
        prism(crater,190.+37.*math.cos(a),110.+37.*math.sin(a),2.5,
              76.,84.+3.*(k%3),hexcolor('#877864'))
    crater.finish()
    # The smoke column: down it to the volcano.
    smoke = Builder('Smoke column')
    smoke_column(smoke, 190.0, 110.0, 18.0, 0.0, 140.0)
    still(smoke, 'smoke column')
    fog('smoke skylands', (190.0, 110.0, 60.0), (14.0, 14.0, 1.5), SMOKE)
    fog_portal('smoke skylands', (190.0, 110.0, 60.0), 0.0, 12.0, 12.0, dive=True)
    journey_sprint('Ash dive',[
        ('journey_skylands',(160.,110.,90.),0.,5.,5.),
        ('journey_skylands','smoke skylands','down',12.,12.),
        ('journey_smoke','Gate Chimney run 05','forward',5.,5.),
        ('journey_smoke','Gate Chimney run 06','forward',5.,5.),
        ('journey_smoke',(45.,0.,10.),0.,4.,3.),
        ('journey_smoke','smoke volcano','up',6.,6.),
        ('journey_volcano',(0.,0.,78.),'up',5.,5.),
        ('journey_volcano','Gate Crater circuit 01','forward',5.,4.),
        ('journey_volcano','Gate Crater circuit 02','forward',5.,4.),
    ])
    # Glowing counter-rotating covers frame both transitions. Keep the
    # centers open; these visual rings have no collision bodies.
    purple = [Lit(hexcolor(c)) for c in ('#a855f7','#7c3aed','#d8b4fe')]
    for name,x,y,z,inner,plane in (('falls portal',0.,-200.,98.,32.,82.),
                                  ('smoke portal',190.,110.,106.,24.,60.)):
        for layer,period in ((0,7.),(1,-11.)):
            cover = Builder(f'{name} ring {layer}')
            r0,r1 = inner+7*layer,inner+7*layer+6
            height = z+1.2*layer
            for k in range(12):
                if k%4==3:
                    continue
                a,b = math.tau*k/12,math.tau*(k+.9)/12
                def point(r,t):
                    return (x+r*math.cos(t),y+r*math.sin(t),height)
                cover.face([point(r0,a),point(r0,b),point(r1,b+.12),point(r1,a+.12)],
                           purple[(k+layer)%len(purple)],(0,0,1),flat=True,two=True)
            mover(cover,f'{name} ring {layer}',(x,y,height),'spin',period)
        # A fly-through energy bowl reaches the actual crossing plane.
        # Its dark surface and bright helical streams make the aperture
        # read as a deep vortex, rather than two decorative flat rings.
        vortex = Builder(f'{name} vortex')
        levels = [(inner,z),(inner*.65,plane+(z-plane)*.6),
                  (inner*.25,plane+2.),(2.,plane+.3)]
        shades = [Lit(hexcolor(c)) for c in ('#261039','#3b165c','#5b258c')]
        for depth,((r0,h0),(r1,h1)) in enumerate(zip(levels,levels[1:])):
            for k in range(12):
                a,b = math.tau*k/12,math.tau*(k+1)/12
                vortex.face([(x+r0*math.cos(a),y+r0*math.sin(a),h0),
                             (x+r0*math.cos(b),y+r0*math.sin(b),h0),
                             (x+r1*math.cos(b),y+r1*math.sin(b),h1),
                             (x+r1*math.cos(a),y+r1*math.sin(a),h1)],
                            shades[depth],(0,0,1),flat=True,two=True)
        # Follow the faceted bowl's height, keeping streams slightly
        # above its surface so depth testing never hides their glow.
        def stream(t,angle):
            segment = min(int(t*3),2)
            u = t*3-segment
            r0,h0 = levels[segment]
            r1,h1 = levels[segment+1]
            r,h = r0+(r1-r0)*u,h0+(h1-h0)*u+.65
            # Match the polygonal cross-section instead of a circle
            # outside it, which would bury streams in the steep smoke bowl.
            r *= math.cos(math.pi/12)/math.cos(angle%(math.tau/12)-math.pi/12)
            return (x+r*math.cos(angle),y+r*math.sin(angle),h)
        for arm in range(3):
            for k in range(12):
                t0,t1 = k/12,(k+1)/12
                a0,a1 = math.tau*arm/3+t0*3.8,math.tau*arm/3+t1*3.8
                vortex.face([stream(t0,a0-.08),stream(t0,a0+.08),
                             stream(t1,a1+.08),stream(t1,a1-.08)],
                            purple[(k//4+arm)%len(purple)],(0,0,1),flat=True,two=True)
        # The small luminous iris hides the seam at the teleport plane.
        for k in range(12):
            a,b = math.tau*k/12,math.tau*(k+1)/12
            vortex.face([(x,y,plane+.35),(x+2*math.cos(a),y+2*math.sin(a),plane+.35),
                         (x+2*math.cos(b),y+2*math.sin(b),plane+.35)],
                        Lit(hexcolor('#f0d9ff')),(0,0,1),flat=True,two=True)
        mover(vortex,f'{name} vortex',(x,y,plane),'spin',8. if name=='falls portal' else -9.)
    # The airship, balloons, a windmill, a drifting rock, birds.
    ship = Builder('airship')
    blimp_mesh(ship, hexcolor('#a37a4a'), hexcolor('#5b3a21'))
    mover(ship, 'airship', (0.0, 0.0, 0.0), 'path', 200.0)
    mover_path('airship', [(x * 0.85, y * 0.85, top + 28) for x, y, top, r in (ISLANDS[2], ISLANDS[4], ISLANDS[12], ISLANDS[13], ISLANDS[5], ISLANDS[3], ISLANDS[7])])
    collider('airship', 1, (0.0, 0.0, -0.5), (4.2, 15.0, 4.8))
    BAL = [(hexcolor('#e0533d'), hexcolor('#f2c14e')), (hexcolor('#3d8be0'), hexcolor('#f2f2f2')), (hexcolor('#5bbf5b'), hexcolor('#f2e05b')),
           (hexcolor('#b05bd0'), hexcolor('#f2f2f2'))]
    for k, (bx, by, bz) in enumerate(((-60.0, 20.0, 120.0), (70.0, 40.0, 140.0), (-20.0, -110.0, 100.0), (150.0, 40.0, 110.0))):
        bb = Builder(f'balloon {k}')
        balloon(bb, bx, by, bz, BAL[k])
        mover(bb, f'balloon {k}', (bx, by, bz), 'slide', 22.0 + 6 * k, phase=0.3 * k)
        mover_path(f'balloon {k}', [(bx, by, bz + 22.0)])
        collider(f'balloon {k}', 1, (bx, by, bz), (4.5, 4.5, 5.0))
    mx, my, mz = 130.0, 120.0, 70.0
    mill = Builder('Windmill')
    mill.box(mx - 3, my - 3, mx + 3, my + 3, mz, mz + 14, hexcolor('#e8e0cc'))
    hip_roof(mill, mx - 3, my - 3, mx + 3, my + 3, mz + 14, 4.0, ROOF)
    mill.finish()
    blades = Builder('blades')
    for k in range(4):
        a = math.pi / 2 * k
        beam(blades, (mx, my - 3.4, mz + 12), (mx + 9 * math.cos(a), my - 3.4, mz + 12 + 9 * math.sin(a)), 1.2, hexcolor('#f5f0e0'))
    mover(blades, 'blades', (mx, my - 3.4, mz + 12), 'spin', 8.0, axis='y')
    drift = Builder('drift')
    sky_island(drift, 55.0, -20.0, 105.0, 9.0, GRASS, ROCK, seed=40)
    mover(drift, 'drift', (55.0, -20.0, 105.0), 'slide', 30.0)
    mover_path('drift', [(85.0, -20.0, 105.0)])
    collider('drift', 1, (55.0, -20.0, 100.0), (9.0, 9.0, 6.0))
    birds = Builder('birds')
    for k in range(7):
        bx, by, bz = random.uniform(-6, 6), random.uniform(-6, 6), random.uniform(-2, 2)
        birds.face([(bx - 0.9, by, bz), (bx, by + 0.5, bz + 0.25), (bx + 0.9, by, bz)], hexcolor('#2d2a2b'), (0, 0, 1), flat=True, two=True)
    mover(birds, 'birds', (0.0, 0.0, 0.0), 'path', 60.0)
    mover_path('birds', [(90 * math.cos(a), -20 + 70 * math.sin(a), 135 + 10 * math.sin(2 * a)) for a in (2 * math.pi * k / 12 for k in range(12))])
    spawn(0.0, 30.0, 110.0, math.pi / 2)
    orbit(0.0, 0.0, 130.0, 130.0)

def journey_smoke():
    """Stage S4: down the volcano's smoke chimney, 230 m, past rock
    outcrops, into a chamber of pistons, out through a vent."""
    random.seed(35)
    HALF = 110.0
    ground(HALF, hexcolor('#24130f'))
    enclosed()
    rock = cave_rock((0.33, 0.27, 0.26))
    def space(x, y):
        h = max(
            column_at(x, y, 0, 0, 32, 228),
            passage_at(x, y, [(0, 0), (30, 0)], 14.0, 24.0),
            dome_at(x, y, 45, 0, 40, 32, 30),
            passage_at(x, y, [(70, 0), (88, 0)], 12.0, 16.0),
            column_at(x, y, 88, 0, 12, 60),
            passage_at(x, y, [(0, 0), (-28, 34), (22, -42), (45, 0)], 9.0, 18.0),
            column_at(x, y, -28, 34, 7, 180),
            column_at(x, y, 22, -42, 6, 160),
        )
        return h if h > 1.0 else 0.0
    def floor(x, y):
        return 1.5 * noise2(x, y, 9.0, 3)
    cave_shell('Smoke', HALF, 5.0, space, floor, rock)
    outcrops = Builder('Outcrops')
    for k, z in enumerate((40, 70, 100, 130, 160, 190)):
        a = 2.4 * k
        radius = 32 - 11.2 * (z / 228) ** 2 - 3
        outcrops.oriented_box((radius * math.cos(a), radius * math.sin(a)), a, (5.0, 3.0), z, z + 4, hexcolor('#4a3530'))
    outcrops.finish()
    throat = Builder('Upper volcanic throat')
    rock_throat(throat,0.,0.,[(204.,19.),(214.,19.),(222.,20.)],3.,
                [hexcolor(c) for c in ('#4a3632','#3a2c2a','#654438')])
    throat.finish()
    fog('smoke skylands', (0.0, 0.0, 214.0), (14.0, 14.0, 1.5), SMOKE)
    fog_portal('smoke skylands', (0.0, 0.0, 214.0), 0.0, 12.0, 12.0, dive=True)
    for k, (px, py) in enumerate(((35.0, -12.0), (48.0, 10.0), (60.0, -6.0))):
        p = Builder(f'piston {k}')
        p.box(px - 3, py - 3, px + 3, py + 3, -24.0, 1.0, hexcolor('#3a2a26'), hexcolor('#ff7a2a'))
        mover(p, f'piston {k}', (px, py, 0.0), 'slide', 6.0, phase=k / 3)
        mover_path(f'piston {k}', [(px, py, 24.0)])
        collider(f'piston {k}', 1, (px, py, -11.5), (3.0, 3.0, 12.5))
    throat = Builder('Lower volcanic throat')
    rock_throat(throat,88.,0.,[(18.,10.),(26.,10.),(42.,11.)],2.,
                [hexcolor(c) for c in ('#4a3632','#3a2c2a','#8a3a22')])
    throat.finish()
    fog('smoke volcano', (88.0, 0.0, 26.0), (7.0, 7.0, 1.5), SMOKE)
    fog_portal('smoke volcano', (88.0, 0.0, 26.0), 0.0, 6.0, 6.0, dive=True)
    # A warm spiral marks the descent without becoming a collision trap.
    for k, z in enumerate((48, 78, 108, 138, 168, 198)):
        ember = Builder(f'vent ember {k}')
        octahedron(ember, 0.7, hexcolor('#ffb347'))
        a = 2.4 * k + math.pi
        x, y = 8 * math.cos(a), 8 * math.sin(a)
        mover(ember, f'vent ember {k}', (x, y, z), 'slide', 5.0 + k, phase=k / 6)
        mover_path(f'vent ember {k}', [(x, y, z + 5)])
    stage_track('Chimney run', [
        (40.0, 0.0, 10.0, math.pi, 4.0, 3.0),
        (14.0, 0.0, 10.0, math.pi, 4.0, 3.0),
        (0.0, 0.0, 60.0, 'up', 5.0, 5.0),
        (0.0, 0.0, 150.0, 'up', 5.0, 5.0, [(0, 0, 190), (0, 0, 150)]),
        (0.0, 0.0, 105.0, 'down', 5.0, 5.0),
        (0.0, 0.0, 30.0, 'down', 5.0, 5.0),
        (-20.0, 24.0, 8.0, 2.25, 3.0, 2.5, [(-28, 34, 8), (-3, -4, 8)]),
        (16.0, -32.0, 8.0, -0.95, 3.0, 2.5, [(22, -42, 8), (45, 0, 10), (54, 0, 10)]),
        (48.0, 0.0, 10.0, math.pi, 4.0, 3.0),
    ], hexcolor('#ffb347'))
    spawn(40.0, 18.0, 0.0, 0.0)
    orbit(40.0, 0.0, 15.0, 10.0)

def journey_volcano():
    """Region: the volcano's crater, a lava lake under a rim 150 m high.
    You arrive in the smoke over the central cone; a spiral of basalt
    platforms climbs round it; lava falls pour down the crater wall, rock
    arches stand over the lava, a rock bridge turns over it, and two
    tunnels open in cliffs of the crater wall: west to the lava tube, east
    to the mineral seam."""
    random.seed(36)
    HALF = 200.0
    ground(HALF, hexcolor('#e8501c'))
    X0 = Y0 = -200.0
    cells = Cells()
    exit_piece(cells, 'lavatube volcano', 'B', (-120.0, 20.0), 'w', LAVA_ROCK, X0, Y0)
    exit_piece(cells, 'seam volcano', 'A', (120.0, -20.0), 'e', SEAM, X0, Y0)
    tunnels = Builder('Volcano tunnels')
    cells.build(tunnels, X0, Y0)
    tunnels.finish()
    def height(x, y):
        r = math.hypot(x, y)
        rim = 150 + 15 * noise2(x, y, 50.0, 2)
        if r < 112:
            h = 0.0
        elif r < 155:
            h = rim * smooth((r - 112) / 43)
        else:
            h = rim - (rim - 60) * smooth((r - 160) / 40)
        # Cliffs where the tunnels come out: the wall stands up steep.
        for cx, cy in ((-120.0, 20.0), (120.0, -20.0)):
            d = math.hypot(x - cx, y - cy)
            if abs(x) >= 120 - 1e-6:
                h = max(h, 34.0 * smooth((40 - d) / 18))
        return h
    BASALT = [hexcolor(c) for c in ('#3a2c2a', '#4a3632', '#2f2422')]
    GLOW = hexcolor('#8a3a22')
    def color(avg, normal):
        return shade(GLOW if avg < 12 else BASALT[int(avg / 25) % 3], normal)
    hole = lambda c: [(c - 4.0, 0.0), (c + 4.0, 0.0), (c + 4.0, BEND_H), (c - 4.0, BEND_H)]
    terrain_mouths('Crater', HALF, 10.0, height, color, [
        {'axis': 'x', 'at': -120.0, 'out': 1, 'span': (-10.0, 50.0), 'hole': hole(20.0), 'rock': BASALT[1]},
        {'axis': 'x', 'at': 120.0, 'out': -1, 'span': (-50.0, 10.0), 'hole': hole(-20.0), 'rock': BASALT[1]},
    ])
    rocks = Builder('Basalt')
    # The central cone, its vent smoking; you arrive in the smoke.
    CONE = 44.0
    ring = [(26 * math.cos(a), 26 * math.sin(a)) for a in (2 * math.pi * k / 10 for k in range(10))]
    top = [(14 * math.cos(a), 14 * math.sin(a)) for a in (2 * math.pi * k / 10 for k in range(10))]
    for k in range(10):
        (ax, ay), (bx, by) = ring[k], ring[(k + 1) % 10]
        (cx, cy), (dx, dy) = top[k], top[(k + 1) % 10]
        rocks.face([(ax, ay, 0), (bx, by, 0), (dx, dy, CONE), (cx, cy, CONE)], random.choice(BASALT),
                   ((ax + bx) / 2, (ay + by) / 2, 6.0))
    inner = [(11 * math.cos(2 * math.pi * k / 10), 11 * math.sin(2 * math.pi * k / 10)) for k in range(10)]
    for k in range(10):
        j = (k + 1) % 10
        rocks.face([(*top[k], CONE), (*top[j], CONE), (*inner[j], CONE), (*inner[k], CONE)], hexcolor('#ff7a2a'), (0, 0, 1), flat=True)
        rocks.face([(*inner[k], CONE), (*inner[j], CONE), (*inner[j], CONE - 12), (*inner[k], CONE - 12)], BASALT[1], (-inner[k][0], -inner[k][1], 0))
    for k in range(4):
        a=math.tau*k/4+.4
        prism(rocks,18*math.cos(a),18*math.sin(a),2.5,CONE-8,CONE+24,BASALT[1],sides=5,tip=5.)
    # A spiral of basalt platforms up round the cone.
    for k in range(9):
        a = 0.8 * k + 0.6
        d = 42 + 3 * k
        prism(rocks, d * math.cos(a), d * math.sin(a), 6.0, 0.0, 4.0 + 5.2 * k, random.choice(BASALT))
    # Columns along the shore, arches over the lava.
    for _ in range(14):
        a = random.uniform(0, 2 * math.pi)
        d = random.uniform(88, 106)
        x, y = d * math.cos(a), d * math.sin(a)
        if min(math.hypot(x + 120, y - 20), math.hypot(x - 120, y + 20)) < 45:
            continue
        for _ in range(4):
            prism(rocks, x + random.uniform(-4, 4), y + random.uniform(-4, 4), random.uniform(1.5, 2.6), 0.0,
                  random.uniform(6, 22), random.choice(BASALT))
    for cx, cy, heading in ((0.0, 85.0, 0.0), (-70.0, -60.0, 0.9)):
        rock_arch(rocks, cx, cy, heading, 26.0, 22.0, 6.0, 8.0, 0.0, BASALT)
    rocks.finish()
    falls = Builder('Lava falls')
    LAVA_FALL = hexcolor('#ff8a2a')
    for a in (1.3, 2.4, 4.4, 5.6):
        x, y = 117 * math.cos(a), 117 * math.sin(a)
        tx, ty = -math.sin(a) * 5, math.cos(a) * 5
        sheet(falls, (x - tx, y - ty), (x + tx, y + ty), 0.0, 60.0, LAVA_FALL)
    still(falls, 'lava falls')
    smoke = Builder('Vent smoke')
    smoke_column(smoke, 0.0, 0.0, 11.0, CONE, CONE + 70.0)
    still(smoke, 'vent smoke')
    throat = Builder('Crater vent throat')
    rock_throat(throat,0.,0.,[(CONE+1.,10.),(CONE+9.,10.),(CONE+25.,11.)],4.,BASALT+[GLOW])
    throat.finish()
    fog('smoke volcano', (0.0, 0.0, CONE + 9.0), (7.0, 7.0, 1.5), SMOKE)
    fog_portal('smoke volcano', (0.0, 0.0, CONE + 9.0), 0.0, 6.0, 6.0, dive=True)
    bridge = Builder('bridge')
    bridge.oriented_box((0.0, -70.0), 0.0, (30.0, 3.0), 16.0, 20.0, BASALT[1])
    mover(bridge, 'bridge', (0.0, -70.0, 18.0), 'spin', 30.0)
    collider('bridge', 1, (0.0, -70.0, 18.0), (30.0, 3.0, 2.0))
    for k, (fx, fy) in enumerate(((40.0, 10.0), (-40.0, -20.0), (20.0, 90.0), (-90.0, 10.0), (60.0, -60.0))):
        f = Builder(f'fireball {k}')
        octahedron(f, 1.6, hexcolor('#ffcf3a'))
        mover(f, f'fireball {k}', (fx, fy, -2.0), 'slide', 5.0 + k, phase=0.25 * k)
        mover_path(f'fireball {k}', [(fx, fy, 40.0 + 8 * k)])
    ember = Builder('ember')
    octahedron(ember, 1.2, hexcolor('#ffe9a8'))
    mover(ember, 'ember', (0.0, 0.0, 0.0), 'path', 50.0)
    mover_path('ember', [(90 * math.cos(a), 90 * math.sin(a), 90 + 20 * math.sin(3 * a)) for a in (2 * math.pi * k / 16 for k in range(16))])
    a = 0.6
    spawn(42 * math.cos(a), 42 * math.sin(a), 4.0, a + math.pi / 2)
    orbit(0.0, 0.0, 90.0, 80.0)

def journey_seam():
    """Stage S5: mine workings along a glowing seam, on three levels, from
    the volcano (in at the bottom) to the mine (out at the top). The
    bottom level: a junction room and a dead end; up a shaft to the
    middle level, with a turntable room whose wall turns to join
    different ways, a long dead-end drift, and a shaft back down (a loop);
    up again to the top level and its way out."""
    random.seed(37)
    HALF = 140.0
    ground(HALF, hexcolor('#2a2420'))
    enclosed()
    X0 = Y0 = -140.0
    L1, L2 = 12.0, 24.0
    cells = Cells()
    exit_piece(cells, 'seam volcano', 'B', (-56.0, -20.0), 'w', SEAM, X0, Y0)
    exit_piece(cells, 'seam mine', 'A', (56.0, 20.0), 'e', SEAM, X0, Y0, dz=L2)
    wall, top, floor, light = SEAM
    SHAFT = hexcolor('#3e342c')
    maze = Cells()
    # Bottom level.
    maze.add(21, 29, 30, 30, 6.0, wall, top)
    maze.add(28, 25, 33, 33, 8.0, wall, top)
    maze.add(30, 18, 31, 24, 6.0, wall, top)
    maze.add(34, 29, 44, 30, 6.0, wall, top)
    # Middle level.
    maze.add(21, 34, 48, 35, L1 + 6.0, wall, top, z0=L1)
    maze.add(33, 31, 38, 38, L1 + 9.0, wall, top, z0=L1)
    maze.add(25, 36, 26, 47, L1 + 6.0, wall, top, z0=L1)
    maze.add(40, 36, 41, 44, L1 + 6.0, wall, top, z0=L1)
    # Top level.
    maze.add(47, 36, 48, 41, L2 + 6.0, wall, top, z0=L2)
    maze.add(30, 39, 46, 40, L2 + 6.0, wall, top, z0=L2)
    maze.add(30, 41, 31, 46, L2 + 6.0, wall, top, z0=L2)
    maze.add(32, 45, 48, 46, L2 + 6.0, wall, top, z0=L2)
    maze.add(25,46,37,47,L1+6,wall,top,z0=L1)
    maze.add(36,39,37,45,L1+6,wall,top,z0=L1)
    maze.light(light, 5)
    cells.merge(maze)
    # Shafts.
    cells.add(43, 29, 44, 30, L1 + 6.0, SHAFT, top)
    cells.add(21, 34, 22, 35, L1 + 6.0, SHAFT, top)
    cells.add(21, 29, 22, 33, 6.0, wall, top)
    cells.add(47, 36, 48, 37, L2 + 6.0, SHAFT, top, z0=L1)
    cells.add(40, 43, 41, 44, L2 + 6.0, SHAFT, top, z0=L1)
    tunnels = Builder('Seam')
    cells.build(tunnels, X0, Y0)
    tunnels.finish()
    at = lambda i, j: (X0 + i * CELL, Y0 + j * CELL)
    # The seam itself: glowing bands along the walls, level by level.
    vein = Builder('Vein')
    GLOW = hexcolor('#ffb347')
    for (i0, j, i1), z in (((21, 29, 30), 2.0), ((21, 34, 48), L1 + 2.5), ((30, 39, 46), L2 + 3.0)):
        x0, y = at(i0, j)
        x1, _ = at(i1 + 1, j)
        vein.face([(x0, y + 0.05, z), (x1, y + 0.05, z + 1.2), (x1, y + 0.05, z + 1.8), (x0, y + 0.05, z + 0.6)], GLOW, (0, 1, 0), flat=True)
    vein.finish()
    tx, ty = at(36, 35)
    tt = Builder('turntable')
    tt.oriented_box((tx, ty), 0.0, (11.0, 0.5), L1, L1 + 8.5, hexcolor('#6a5a48'))
    mover(tt, 'turntable', (tx, ty, L1), 'spin', 16.0)
    collider('turntable', 1, (tx, ty, L1 + 4.25), (11.0, 0.5, 4.25))
    cart = Builder('cart')
    cart.box(-1.2, -2.0, 1.2, 2.0, 0.3, 1.6, hexcolor('#5a4636'), hexcolor('#ffb347'))
    sx, sy = at(22, 30)
    mover(cart, 'cart', (sx, sy - 2.0, 0.0), 'slide', 12.0)
    mover_path('cart', [(at(29, 30)[0], sy - 2.0, 0.0)])
    north, south, east, west = math.pi / 2, -math.pi / 2, 0.0, math.pi
    stage_track('Seam climb', [
        (-36.0, -20.0, 3.0, west, 3.0, 2.2),
        (-52.0, -12.0, 3.0, north, 3.0, 2.2),
        (-52.0, 0.0, 8.0, 'up', 3.5, 3.5),
        (-30.0, 0.0, 15.0, east, 3.0, 2.2),
        (12.0, 0.0, 15.5, east, 3.0, 2.5),
        (52.0, 8.0, 19.0, 'up', 3.5, 3.5),
        (40.0, 20.0, 27.0, west, 3.0, 2.4),
        (-16.0, 34.0, 27.0, north, 3.0, 2.4),
        (20.0, 44.0, 27.0, east, 3.0, 2.4),
        (24.0, 36.0, 18.0, 'down', 3.5, 3.5),
        (24.0, 10.0, 15.0, south, 3.0, 2.2),
        (-20.0, 0.0, 15.0, west, 3.0, 2.2),
        (-52.0, 0.0, 8.0, 'down', 3.5, 3.5),
    ])
    # The menu preview's shot, chosen by eye from the converter's picks.
    preview(-32.0, -20.0, 3.0, 0.0)
    spawn(*at(25, 30), 0.0, 0.0)
    orbit(*at(30, 29), 4.0, 2.0)

def journey_mine():
    """Region: the mine, worked down from the top. You come in from the
    seam on the top level, by the big shaft; the middle level's galleries
    open into a timbered stope and drop down a winze; the bottom level's
    haulage runs past a blast door (or round the ventilation loop with its
    fans) to the freight line. The shaft, 110 m tall with ledges round its
    walls and an elevator, joins all three."""
    random.seed(38)
    HALF = 150.0
    ground(HALF, hexcolor('#2f261f'))
    enclosed()
    X0 = Y0 = -148.0
    LB, LC = 16.0, 32.0
    cells = Cells()
    exit_piece(cells, 'seam mine', 'B', (-60.0, 0.0), 'w', SEAM, X0, Y0, dz=LC)
    exit_piece(cells, 'freight mine', 'A', (60.0, 0.0), 'e', TIMBER, X0, Y0)
    wall, top, floor, light = TIMBER
    ROCKW = hexcolor('#5a4a3a')
    mine = Cells()
    # Top level: in from the seam, round to the shaft.
    mine.add(22, 36, 29, 37, LC + 6.0, wall, top, z0=LC)
    mine.add(28, 38, 29, 41, LC + 6.0, wall, top, z0=LC)
    mine.add(22, 38, 23, 46, LC + 6.0, wall, top, z0=LC)
    mine.add(24,44,29,45,LC+6,wall,top,z0=LC)
    # The shaft.
    mine.add(30, 40, 35, 45, 110.0, ROCKW, top)
    # Middle level: east galleries, the stope, a winze down.
    mine.add(36, 42, 47, 43, LB + 6.0, wall, top, z0=LB)
    mine.add(38, 44, 43, 50, LB + 14.0, ROCKW, top, z0=LB)
    mine.add(44, 36, 45, 41, LB + 6.0, wall, top, z0=LB)
    mine.add(24, 42, 29, 43, LB + 6.0, wall, top, z0=LB)
    mine.add(24, 44, 25, 52, LB + 6.0, wall, top, z0=LB)
    # A survey drift links the west gallery back to the stope.
    mine.add(26,51,39,52,LB+6,wall,top,z0=LB)
    mine.add(38,50,39,50,LB+6,wall,top,z0=LB)
    # Bottom level: the haulage, the vent loop.
    mine.add(22, 36, 51, 37, 6.0, wall, top)
    mine.add(31, 38, 32, 39, 6.0, wall, top)
    mine.add(40, 26, 41, 35, 6.0, wall, top)
    mine.add(40, 26, 49, 27, 6.0, wall, top)
    mine.add(48, 28, 49, 35, 6.0, wall, top)
    mine.light(light, 6)
    cells.merge(mine)
    cells.add(44, 36, 45, 37, LB + 6.0, ROCKW, top)
    tunnels = Builder('Mine')
    cells.build(tunnels, X0, Y0)
    tunnels.finish()
    at = lambda i, j: (X0 + i * CELL, Y0 + j * CELL)
    props = Builder('Timbers')
    WOOD = hexcolor('#7a5a3a')
    def frames(i0, i1, j0, j1, z, along_x=True):
        ga, gb = at(i0, j0)
        gc, gd = at(i1 + 1, j1 + 1)
        if along_x:
            for x in range(int(ga) + 6, int(gc), 12):
                beam(props, (x, gb + 0.3, z + 5.6), (x, gd - 0.3, z + 5.6), 0.5, WOOD)
                beam(props, (x, gb + 0.3, z), (x, gb + 0.3, z + 5.6), 0.5, WOOD)
                beam(props, (x, gd - 0.3, z), (x, gd - 0.3, z + 5.6), 0.5, WOOD)
        else:
            for y in range(int(gb) + 6, int(gd), 12):
                beam(props, (ga + 0.3, y, z + 5.6), (gc - 0.3, y, z + 5.6), 0.5, WOOD)
                beam(props, (ga + 0.3, y, z), (ga + 0.3, y, z + 5.6), 0.5, WOOD)
                beam(props, (gc - 0.3, y, z), (gc - 0.3, y, z + 5.6), 0.5, WOOD)
    frames(22, 51, 36, 37, 0.0)
    frames(22, 29, 36, 37, LC)
    frames(36, 47, 42, 43, LB)
    frames(24, 25, 44, 52, LB, along_x=False)
    gx0, gy0 = at(22, 36)
    gx1, gy1 = at(52, 38)
    for y in (gy0 + 2.6, gy1 - 2.6):
        props.box(gx0, y - 0.15, gx1, y + 0.15, 0.0, 0.25, hexcolor('#4a4a4e'))
    # Timber pillars holding up the stope.
    for i, j in ((39, 46), (42, 46), (39, 49), (42, 49)):
        x, y = at(i, j)
        props.box(x + 1.4, y + 1.4, x + 2.6, y + 2.6, LB, LB + 14.0, WOOD)
    sx0, sy0 = at(30, 40)
    sx1, sy1 = at(36, 46)
    for k in range(8):
        z = 10 + 12 * k
        if abs(z - LB) < 7 or abs(z - LC) < 7:
            continue
        side = k % 4
        if side == 0:
            props.box(sx0, sy0, sx1, sy0 + 4, z, z + 1, WOOD)
        elif side == 1:
            props.box(sx1 - 4, sy0, sx1, sy1, z, z + 1, WOOD)
        elif side == 2:
            props.box(sx0, sy1 - 4, sx1, sy1, z, z + 1, WOOD)
        else:
            props.box(sx0, sy0, sx0 + 4, sy1, z, z + 1, WOOD)
    props.finish()
    lift = Builder('elevator')
    ex, ey = (sx0 + sx1) / 2, (sy0 + sy1) / 2
    lift.box(ex - 4, ey - 4, ex + 4, ey + 4, 0.6, 1.2, hexcolor('#8a8f96'), bottom=True)
    mover(lift, 'elevator', (ex, ey, 0.0), 'slide', 24.0)
    mover_path('elevator', [(ex, ey, 94.0)])
    collider('elevator', 1, (ex, ey, 0.9), (4.0, 4.0, 0.3))
    for k, i in enumerate((43, 46)):
        fx, fy = at(i, 27)
        fan = Builder(f'fan {k}')
        for n in range(3):
            a = 2 * math.pi * n / 3
            beam(fan, (fx, fy, 3.0), (fx, fy + 3.4 * math.cos(a), 3.0 + 3.0 * math.sin(a)), 0.9, hexcolor('#9aa0a6'))
            c = bpy.data.objects.new(f'Collider fan {k} {n + 1:02d}', None)
            c.empty_display_type = 'CUBE'
            c.location = (fx, fy + 1.7 * math.cos(a), 3.0 + 1.5 * math.sin(a))
            c.rotation_euler = (a, 0.0, 0.0)
            c.scale = (0.5, 1.8, 0.45)
            collections['Gates'].objects.link(c)
        mover(fan, f'fan {k}', (fx, fy, 3.0), 'spin', 3.0 + k, axis='x')
    door = Builder('door')
    dx, _ = at(42, 36)
    door.box(dx - 0.4, gy0, dx + 0.4, gy1, 0.0, 6.0, hexcolor('#6f7378'))
    mover(door, 'door', (dx, (gy0 + gy1) / 2, 0.0), 'slide', 14.0)
    mover_path('door', [(dx, (gy0 + gy1) / 2, 6.0)])
    collider('door', 1, (dx, (gy0 + gy1) / 2, 3.0), (0.4, 4.0, 3.0))
    cart = Builder('minecart')
    cart.box(-1.2, -2.0, 1.2, 2.0, 0.3, 1.6, hexcolor('#5a4636'), hexcolor('#3a3a3a'))
    loop = [at(23, 37), at(41, 37), at(41, 27), at(49, 27), at(49, 37), at(51, 37)]
    loop = [(x, y - 1.5, 0.0) for x, y in loop] + [(x, y + 1.5, 0.0) for x, y in reversed(loop)]
    mover(cart, 'minecart', (0.0, 0.0, 0.0), 'path', 40.0)
    mover_path('minecart', loop)
    north, south, east, west = math.pi / 2, -math.pi / 2, 0.0, math.pi
    stage_track('Shaft race', [
        (-44.0, 0.0, LC + 3.0, east, 3.0, 2.2),
        (-32.0, 10.0, LC + 3.0, north, 3.0, 2.2),
        (-16.0, 24.0, 28.0, 'down', 6.0, 6.0),
        (10.0, 24.0, LB + 3.0, east, 3.0, 2.2),
        (16.0, 44.0, LB + 5.0, north, 6.0, 4.0),
        (32.0, 10.0, LB + 3.0, south, 3.0, 2.2),
        (32.0, 0.0, 10.0, 'down', 3.5, 3.5),
        (40.0, 0.0, 3.0, east, 3.0, 2.2),
        (48.0, -20.0, 3.0, south, 3.0, 2.2),
        (30.0, -40.0, 3.0, west, 2.5, 2.2),
        (16.0, -20.0, 3.0, north, 3.0, 2.2),
        (-10.0, 0.0, 3.0, west, 3.0, 2.2),
        (-20.0, 8.0, 3.0, north, 3.0, 2.2),
        (-16.0, 24.0, 9.0, 'up', 6.0, 6.0),
    ], natural=(3, 14))
    # The menu preview's shot, chosen by eye from the converter's picks.
    preview(44.0, 0.0, 3.0, -0.524)
    spawn(*at(26, 37), LC, 0.0)
    orbit(*at(33, 43), 50.0, 1.0)

def journey_freight():
    """Stage S6: the freight hall from the mine to the city. A low hall
    packed with container stacks (a maze: the aisles, or the gap over the
    stacks), a gantry crane sweeping across it, a shunting engine, and up
    in the north corner a shaft to the loading gallery and the city line."""
    random.seed(39)
    HALF = 140.0
    ground(HALF, hexcolor('#33363a'))
    enclosed()
    X0 = Y0 = -140.0
    UP = 18.0
    cells = Cells()
    exit_piece(cells, 'freight mine', 'B', (-64.0, -40.0), 'w', TIMBER, X0, Y0)
    exit_piece(cells, 'freight city', 'A', (64.0, 48.0), 'e', RAILWAY, X0, Y0, dz=UP)
    STEEL, STEEL_TOP = hexcolor('#6a6e72'), hexcolor('#3e4246')
    hall = Cells()
    hall.add(19, 15, 50, 54, 12.0, STEEL, STEEL_TOP)
    hall.add(36, 46, 50, 49, UP + 6.0, STEEL, STEEL_TOP, z0=UP)
    hall.add(36, 50, 37, 63, UP + 6.0, STEEL, STEEL_TOP, z0=UP)
    hall.light(hexcolor('#e8e0b0'), 7)
    cells.merge(hall)
    # A stair from the hall's north side up to the loading gallery.
    cells.stairs(36, 55, 0, 1, 9, 0.0, UP, 2, 7.0, hexcolor('#585c60'), STEEL_TOP)
    tunnels = Builder('Hall')
    cells.build(tunnels, X0, Y0)
    tunnels.finish()
    stacks = Builder('Containers')
    COLORS = [hexcolor(c) for c in ('#b5432f', '#2f6db5', '#3d8f4a', '#c9a227', '#7a4fa0', '#8a8f96')]
    # Five-by-five logical bays; carve a spanning tree then add loops.
    # The center column is the unobstructed crane/haulage aisle. Adjacent
    # bays have six-meter doorways, and remaining partitions are stacks.
    rng = random.Random(391)
    links,seen,visit = set(),{(2,0)},[(2,0)]
    while visit:
        i,j = visit[-1]
        neighbors = [(a,b) for a,b in ((i-1,j),(i+1,j),(i,j-1),(i,j+1))
                     if 0<=a<5 and 0<=b<5 and (a,b) not in seen]
        if not neighbors:
            visit.pop()
            continue
        nxt = rng.choice(neighbors)
        links.add(frozenset(((i,j),nxt)))
        seen.add(nxt)
        visit.append(nxt)
    for edge in (((0,1),(1,1)),((3,3),(4,3)),((1,2),(2,2)),((2,1),(3,1))):
        links.add(frozenset(edge))
    for j in range(4):
        links.add(frozenset(((2,j),(2,j+1))))
    def partition(center,yaw,half,door,color):
        pieces = [(-half,-3),(3,half)] if door else [(-half,half)]
        for lo,hi in pieces:
            middle = (lo+hi)/2
            cx = center[0]+math.cos(yaw)*middle
            cy = center[1]+math.sin(yaw)*middle
            # Stack heights distinguish the two wings; overflight is a
            # harder alternative, while the doorway stays generous.
            h = 9.0 if center[0]<0 else 7.8
            stacks.oriented_box((cx,cy),yaw,((hi-lo)/2,1.25),0,h,color)
    for i in range(4):
        for j in range(5):
            partition((-30+20*i,-48+24*j),math.pi/2,12,
                      frozenset(((i,j),(i+1,j))) in links,COLORS[(i+2*j)%6])
    for i in range(5):
        for j in range(4):
            if i==2:
                continue
            partition((-40+20*i,-36+24*j),0.,10,
                      frozenset(((i,j),(i,j+1))) in links,COLORS[(2*i+j)%6])
    stacks.finish()
    crane = Builder('crane')
    STEEL_Y = hexcolor('#d9a521')
    crane.box(-62.0, -60.0 - 1.0, 62.0, -60.0 + 1.0, 10.6, 11.6, STEEL_Y)
    crane.box(-6.0, -60.0 - 1.25, 6.0, -60.0 + 1.25, 6.4, 9.0, hexcolor('#b5432f'))
    beam(crane, (0.0, -60.0, 9.0), (0.0, -60.0, 10.6), 0.3, hexcolor('#3a3b3d'))
    mover(crane, 'crane', (0.0, -60.0, 0.0), 'slide', 40.0)
    mover_path('crane', [(0.0, 60.0, 0.0)])
    collider('crane', 1, (0.0, -60.0, 11.1), (62.0, 1.0, 0.5))
    collider('crane', 2, (0.0, -60.0, 7.7), (6.0, 1.25, 1.3))
    engine = Builder('engine')
    engine.box(-1.6, -5.0, 1.6, 5.0, 0.4, 3.6, hexcolor('#2d5a3a'), hexcolor('#3a3b3d'))
    mover(engine, 'engine', (0.0, 0.0, 0.0), 'path', 60.0)
    mover_path('engine', loop_points([(-58, -74, 0), (58, -74, 0), (58, 74, 0), (-58, 74, 0)], 10.0))
    north, south, east, west = math.pi / 2, -math.pi / 2, 0.0, math.pi
    stage_track('Container sprint', [
        (-58.0, -60.0, 3.0, north, 2.6, 2.2),
        (0.0, 74.0, 3.0, east, 2.6, 2.2, [(4.0, 78.0, 3.5), (4.0, 86.0, 6.0)]),
        (4.0, 96.0, 11.5, north, 3.0, 3.0, [(5.0, 108.0, 19.0), (8.0, 100.0, 21.0), (8.0, 64.0, 21.0)]),
        (40.0, 56.0, 21.0, east, 3.0, 2.2),
        (20.0, 48.0, 21.0, west, 3.0, 2.2, [(8.0, 60.0, 21.0), (8.0, 108.0, 21.0), (5.0, 113.0, 20.0)]),
        (4.0, 106.0, 17.5, south, 3.0, 4.0, [(4.0, 88.0, 8.5), (4.0, 78.0, 3.5), (40.0, 72.0, 3.0)]),
        (58.0, 0.0, 3.0, south, 2.6, 2.2),
        (0.0, -74.0, 3.0, west, 2.6, 2.2),
    ])
    # The menu preview's shot, chosen by eye from the converter's picks.
    preview(4.0, 78.0, 3.5, -0.785)
    spawn(-56.0, -40.0, 0.0, 0.0)
    orbit(0.0, -74.0, 10.5, 3.0)

def cave_link(b, points, color, seed=0, size=(6.5, 5.5)):
    """A rough tube from one part of a cave to another (both ends square
    to a grid line, with a straight lead in), walled round at both ends.
    Returns both mouths for `cave_shell`."""
    rx, ry = size
    rings = tube(b, points, color, wild=lambda t: 1.0, size=lambda t: (rx, ry), seed=seed)
    return [mouth(b, rings[0], 3.4, None, back=True, build=False), mouth(b, rings[-1], 3.4, None, build=False)]

def journey_lavatube():
    """Stage S7: lava tubes from the crystal caves to the volcano, over a
    river of lava. Five chambers: the west, the great magma hall, the
    east, the north and a dead end south. The low way runs west, hall,
    east, through a passage the lava slowly rises to seal; the high ways
    are tubes up and over, west to north to east (over the low passage),
    and up from the hall to the north. Lava falls pour from the
    ceilings; basalt islands stand in the lava."""
    random.seed(40)
    HALF = 180.0
    ground(HALF, hexcolor('#ff6a1f'))
    enclosed()
    X0 = Y0 = -180.0
    cells = Cells()
    exit_piece(cells, 'lavatube caves', 'B', (-108.0, -52.0), 's', LAVA_ROCK, X0, Y0)
    exit_piece(cells, 'lavatube volcano', 'A', (108.0, 52.0), 'n', LAVA_ROCK, X0, Y0)
    tunnels = Builder('Tubes')
    cells.build(tunnels, X0, Y0)
    rock = cave_rock((0.42, 0.25, 0.2))
    WEST, MID, EAST, NORTH, SOUTH = (-110.0, -20.0), (0.0, 0.0), (110.0, 20.0), (10.0, 110.0), (-20.0, -112.0)
    def space(x, y):
        rough = 0.85 + 0.3 * noise2(x, y, 15.0, 3)
        h = max(
            dome_at(x, y, *WEST, 32, 28, 24) * rough,
            dome_at(x, y, *MID, 44, 38, 34) * rough,
            dome_at(x, y, *EAST, 36, 36, 30) * rough,
            dome_at(x, y, *NORTH, 34, 30, 26) * rough,
            dome_at(x, y, *SOUTH, 34, 26, 24) * rough,
            passage_at(x, y, [(-82, -18), (-38, -6)], 13.0, 17.0) * rough,
            passage_at(x, y, [(40, 2), (82, 14)], 12.0, 13.0),
            passage_at(x, y, [(-6, -34), (-18, -92)], 11.0, 14.0) * rough,
        )
        return h if h > 1.0 else 0.0
    mouths = [
        cave_exit(tunnels, [(-108, -35, 0.5), (-108, -39, 0.5), (-108, -46, 0), (-108, -52, 0)], rock, seed=5),
        cave_exit(tunnels, [(108, 35, 0.5), (108, 39, 0.5), (108, 46, 0), (108, 52, 0)], rock, seed=6),
    ]
    mouths += cave_link(tunnels, [(-110, 0, 4), (-110, 4, 4), (-110, 8, 4), (-100, 38, 18), (-62, 82, 26), (-30, 110, 10),
                                  (-13, 110, 4), (-9, 110, 4), (-5, 110, 4)], rock, seed=7)
    mouths += cave_link(tunnels, [(30, 110, 4), (34, 110, 4), (38, 110, 4), (80, 114, 26), (130, 92, 30), (152, 52, 24),
                                  (150, 16, 8), (142, 15, 4), (138, 15, 4), (134, 15, 4), (130, 15, 4)], rock, seed=8)
    mouths += cave_link(tunnels, [(0, 30, 4), (0, 34, 4), (0, 38, 4), (6, 60, 14), (10, 78, 6), (10, 82, 4), (10, 86, 4), (10, 90, 4)],
                        rock, seed=9)
    mouths += cave_link(tunnels, [(0,-112,4),(4,-112,4),(8,-112,4),
                                  (36,-114,14),(70,-90,22),(96,-48,16),
                                  (110,-12,4),(110,-8,4),(110,-4,4),(110,0,4)],
                        rock, seed=10)
    tunnels.finish()
    cave_shell('Lava tube', HALF, 5.0, space, lambda x, y: 0.0, rock, mouths, floors=False)
    rocks = Builder('Basalt')
    BASALT = [hexcolor(c) for c in ('#3a2c2a', '#4a3632', '#2f2422')]
    for cx, cy, r, n in ((0, 0, 30, 9), (-110, -20, 18, 4), (10, 110, 18, 4), (-20, -112, 14, 3)):
        for _ in range(n):
            a, d = random.uniform(0, 2 * math.pi), random.uniform(0, r)
            x, y = cx + d * math.cos(a), cy + d * math.sin(a)
            if space(x, y) > 10:
                prism(rocks, x, y, random.uniform(2.0, 4.5), 0.0, random.uniform(1.0, 5.0), random.choice(BASALT))
    rocks.finish()
    # Lava falls from cracks in the ceilings.
    falls = Builder('Lava falls')
    LAVA_FALL = hexcolor('#ffa23a')
    for x, y, a in ((18, -18, 0.3), (-22, 14, 1.9), (-104, -4, 0.8), (18, 120, 2.6), (116, 8, 1.2), (-26, -104, 0.4)):
        top = space(x, y) - 0.5
        if top > 4:
            tx, ty = math.cos(a) * 3, math.sin(a) * 3
            sheet(falls, (x - tx, y - ty), (x + tx, y + ty), 0.0, top, LAVA_FALL)
    still(falls, 'lava falls')
    # The lava rising in the low passage, then draining.
    plate = Builder('lava')
    plate.flat(36.0, -14.0, 86.0, 30.0, -0.5, hexcolor('#ff6a1f'))
    mover(plate, 'lava', (0.0, 0.0, 0.0), 'slide', 18.0)
    mover_path('lava', [(0.0, 0.0, 9.0)])
    collider('lava', 1, (61.0, 8.0, -1.5), (25.0, 22.0, 1.0))
    for k in range(6):
        e = Builder(f'ember {k}')
        octahedron(e, 0.5, hexcolor('#ffd27a'))
        x, y = random.choice((MID, NORTH, WEST))
        x, y = x + random.uniform(-15, 15), y + random.uniform(-15, 15)
        mover(e, f'ember {k}', (x, y, 1.0), 'slide', 4.0 + k, phase=0.2 * k)
        mover_path(f'ember {k}', [(x, y, 14.0)])
    stage_track('Magma loop', [
        (-70.0, -15.0, 6.0, 0.27, 4.0, 4.0),
        (60.0, 8.0, 5.0, 0.28, 4.0, 3.5),
        (138.0, 15.0, 9.5, 0.0, 4.0, 4.0),
        (24.0, 110.0, 6.0, math.pi, 4.0, 4.0),
        (10.0, 84.0, 9.5, -math.pi / 2, 4.0, 4.0),
        (0.0, 20.0, 6.0, -math.pi / 2, 5.0, 4.0),
        (-48.0, -9.0, 6.0, math.pi + 0.27, 4.0, 4.0),
    ])
    spawn(-100.0, -20.0, 0.0, 0.0)
    orbit(0.0, 0.0, 14.0, 20.0)


# Every Journey stage has a local race as well as expedition checkpoints.
# These use clear corridors or open air, keeping mandatory gates away from
# the moving reservoir and narrow decorative gaps.
def journey_local_course():
    if kind in ('journey_city', 'journey_city_night'):
        title = 'Neon loop' if kind == 'journey_city_night' else 'Avenue loop'
        # World already stands six meters above water. These are actual
        # roof heights from the seeded buildings, shared by day and night.
        brackets=Builder('Facade gate brackets','Gates')
        for tower_name,x,y,z,end in (('Tower 9',-147.,27.,48.,-158.),('Tower 29',84.,-27.,76.,93.)):
            tower = bpy.data.objects[tower_name]
            hit,point,normal,face = tower.ray_cast(
                tower.matrix_world.inverted() @ Vector((x,y,z+1)),Vector((0,0,-1)))
            assert hit and abs((tower.matrix_world @ point).z-z)<.05, ('gate mount misses roof',tower_name,x,y,z)
            brackets.box(x-1,y-.8,x+1,y+.8,z-.2,z+.2,GATE_DARK)
            beam(brackets,(x,y,z-.5),(x,y,z+.4),.6,GATE_DARK)
            beam(brackets,(x,y,z+.3),(end,y,z+.3),.4,GATE_DARK)
            beam(brackets,(x,y,z-5.),((x+end)/2,y,z+.3),.3,GATE_DARK)
        brackets.finish()
        track(title, [
            {'at': (0.,30.), 'z': 6.5, 'width': 5., 'heading': math.pi/2, 'floor': lambda x,y: 6.},
            {'at': (0.,55.), 'z': 8., 'style': 'natural', 'width': 3., 'height': 4., 'heading': math.pi/2},
            {'at': (-17.,-27.), 'z': 6.5, 'style': 'flag', 'reach': 8., 'height': 8., 'heading': math.pi,
             'floor': lambda x,y: 6., 'via': [(-57.,-54.,11.),(-81.,-54.,11.),(-81.,-47.,11.)]},
            {'at': (-81.,-27.), 'z': 8., 'style': 'natural', 'width': 3., 'height': 6., 'heading': math.pi/2,
             'via': [(-81.,-7.,11.),(-57.,-7.,36.)]},
            {'at': (-72.,-27.), 'z': 58.5, 'width': 5., 'heading': math.pi/2, 'floor': lambda x,y: 58.,
             'via': [(-72.,-4.,61.),(-114.,-4.,61.)]},
            {'at': (-144.,27.), 'z': 48.5, 'width': 5., 'heading': math.pi/2, 'floor': lambda x,y: 48.,
             'via': [(-155.,48.,51.),(-155.,48.,40.)]},
            {'at': (-155.,27.), 'z': 36., 'style': 'hang', 'width': 5., 'heading': -math.pi/2,
             'anchor': lambda x,y: 48.,
             'via': [(-155.,0.,40.),(-114.,0.,40.),(-81.,0.,40.),(-81.,0.,11.),(-81.,7.,11.)]},
            {'at': (-81.,27.), 'z': 8., 'style': 'natural', 'width': 3., 'height': 6., 'heading': math.pi/2,
             'via': [(-81.,47.,11.),(-57.,47.,56.),(-72.,47.,56.)]},
            {'at': (-72.,27.), 'z': 52.5, 'style': 'ladder', 'rungs': 3, 'width': 5., 'height': 4.5,
             'heading': math.pi/2, 'floor': lambda x,y: 52.},
            {'at': (-24.,81.), 'z': 60.5, 'style': 'flag', 'reach': 6., 'height': 8.,
             'heading': math.pi/2, 'floor': lambda x,y: 60.},
            {'at': (0.,20.), 'z': 88.5, 'width': 3., 'heading': 0., 'floor': lambda x,y: 88.},
            {'at': (81.,27.), 'z': 68.5, 'width': 5., 'heading': 0., 'floor': lambda x,y: 68.,
             'via': [(105.,27.,70.),(105.,0.,64.)]},
            {'at': (90.,-27.), 'z': 66., 'style': 'hang', 'width': 5., 'heading': -math.pi/2,
             'anchor': lambda x,y: 76.},
            {'at': (30.,-20.), 'z': 94.5, 'style': 'flag', 'side': 'right', 'reach': 6., 'height': 8.,
             'heading': -math.pi/2, 'floor': lambda x,y: 94.},
            {'at': (0.,-54.), 'z': 28., 'style': 'dive', 'width': 6., 'heading': math.pi/2,
             'floor': lambda x,y: 6.},
        ])
        return
    routes = {
        'journey_caves': ('Crystal circuit', [(0.,-100.,3.25,math.pi/2,2.5,2.,[(5.,-86.,4.),(1.,-72.,4.),(0.,-52.,6.),(0.,-32.,10.)]),(-10.,-20.,10.,math.pi/2,2.5,2.),(-12.,10.,12.,math.pi/2,2.5,2.),(4.,34.,14.,math.pi/2,2.5,2.),(20.,55.,22.,math.pi,3.,2.),(-6.,36.,14.,-math.pi/2,2.5,2.),(-22.,10.,12.,-math.pi/2,2.5,2.),(-20.,-20.,10.,0.,2.5,2.)]),
        'journey_falls': ('Spray spiral', [(0.,-10.,150.,'down',6.,6.),(0.,0.,90.,'down',6.,6.),(0.,0.,34.,0.,5.,5.),(12.,0.,40.,'up',5.,5.),(12.,0.,110.,'up',5.,5.),(12.,-10.,170.,math.pi,5.,5.)]),
        'journey_volcano': ('Crater circuit', [(36.,0.,80.,math.pi/2,5.,4.),(0.,60.,80.,math.pi,5.,4.),(-60.,0.,80.,-math.pi/2,5.,4.),(0.,-60.,80.,0.,5.,4.)]),
    }
    if kind in routes:
        title, stops = routes[kind]
        stage_track(title, stops)

{'town': town, 'mountains': mountains, 'canyon': canyon, 'archipelago': archipelago, 'skylands': skylands, 'garage': garage, 'citytracks': citytracks,
 'journey_city': journey_city, 'journey_city_night': lambda: journey_city(at_night=True), 'journey_subway': journey_subway, 'journey_caves': journey_caves,
 'journey_grotto': journey_grotto, 'journey_canyon': journey_canyon, 'journey_falls': journey_falls,
 'journey_skylands': journey_skylands, 'journey_smoke': journey_smoke, 'journey_volcano': journey_volcano,
 'journey_seam': journey_seam, 'journey_mine': journey_mine, 'journey_freight': journey_freight,
 'journey_lavatube': journey_lavatube}[kind]()
journey_local_course()
finish_file()
