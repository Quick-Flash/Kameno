# Drone City: the world network

Design for a new map: six regions joined by seven small transition stages,
flown as one connected world.

Progress: every region and stage exists, linked and checked (every exit
reachable from the spawn, no holes; `journey_qa`). Third pass done: stairs
in the subway and freight hall, a bigger multi-level subway, an open grotto,
a rebuilt maze-like lava tube with lava falls, the night city (reached
through the freight yard), a fixed skylands castle roof, enclosed worlds
filling their background with the floor color, and a race track in every
stage spanning its levels. Not yet: switches, visibility lists, tracks
across worlds (Grand Tour, Figure Eight), follow targets; the smoke and
grotto stages could use more polish.

## The map

```
 CITY ── S1 subway ── CRYSTAL CAVES ── S2 waterfall grotto ── CANYON
  │                        │                                    │
 S6 freight yard        S7 lava tube                       S3 the falls
  │                        │                                    │
 MINE ── S5 mineral seam ── VOLCANO ── S4 crater smoke ───── SKYLANDS
```

- Grand loop: City → Caves → Canyon → Skylands → Volcano → Mine → City.
- The lava tube makes two shorter loops through the caves and the volcano:
  - City → Caves → Volcano → Mine → City.
  - Caves → Canyon → Skylands → Volcano → Caves.
- Each link is its own small stage. Every stage has two ends, and each end is a
  seamless switch into the next world.
- The links tell one story:
  - the subway is abandoned and turns into crystal;
  - the canyon river comes out of the cave waterfall and pours off the edge of
    the world into the sky;
  - the volcano's smoke is the cloud you dive through from Skylands;
  - the mine follows the same mineral seam into the volcano;
  - freight from the mine runs back into the city.

Shared shapes and colors at each end make the switch read as one place
turning into the next.

### Day and night

The city has one set of geometry, drawn by day or by night depending on how
you arrive:

- through the subway, the city is in daylight;
- through the freight yard, it is night, with lit windows, street lamps and
  neon.

The grand loop starts at noon and ends in the same city at night: the
journey takes all day. Night costs no flash, because it recolors the same
polygons as they are drawn (see Engine).

## Regions

Each region is a full world, 300–600 m across and up to 256 m tall, built to
the same polygon density budget as the city.

### City (day / night)

Streets, rooftop climbs, garage shortcuts, a central avenue.

- Moving:
  - cars on loops through the streets (decorative, no collision);
  - a blimp drifting a slow circuit between the towers.
- Night: lit windows chosen per polygon, lamps, neon signs slowly changing
  hue.
- No blockers: the city is the calm start and finish.
- Exits:
  - a subway station stairway (S1);
  - a freight rail tunnel portal (S6).

### Crystal caves (hub)

A huge central chamber with a crystal forest, low side passages, a vertical
chimney and a hidden chamber.

- Ambient: a bat swarm on a loop; crystals slowly changing hue; a bright wisp
  drifting through the crystal forest into the hidden chamber.
- Blockers:
  - a rotating crystal slab, a slowly turning wall that leaves the way to the
    hidden chamber open for part of each turn;
  - a geode door that opens for a few seconds when you fly through a switch
    ring.
- Exits: subway (S1), waterfall grotto (S2), lava tube (S7).

### Canyon

Fast skimming along the river, natural arches, a waterfall climb, and a dam
as a landmark.

- Ambient: a courier glider flying the river route; eagles circling; a raft
  on the river.
- Blockers:
  - dam sluice gates: the shortcut through the dam is open only while they are
    raised;
  - a rope bridge swinging across a narrow slot.
- Exits:
  - upstream into the waterfall grotto (S2);
  - downstream where the river runs off the edge of the world (S3).

### Skylands (sunset)

Open drops, island underpasses, hanging ruins, a castle.

- Ambient: a small airship threading the islands; drifting balloons; a flock
  of birds; a windmill.
- Blockers:
  - the castle portcullis rising and falling;
  - a drifting rock island that slides across a gap and closes it
    periodically.
- Exits:
  - the falls (S3), arriving under islands whose waterfalls pour off the same
    way;
  - a dark smoke column over a hole in the clouds (S4).

### Volcano

A wide furnace chamber, a lava lake, a corkscrew ascent to the crater.

- Ambient: an ember spirit rising through the shaft and circling the crater;
  rising fireballs; lava bubbles; lava slowly changing hue.
- Blockers:
  - basalt pistons rising and falling in the corkscrew shaft;
  - a rotating rock bridge.
- Exits: crater smoke (S4), lava tube (S7), mineral seam (S5).

### Mine

Rails, timber frames, a shaft with spiral galleries.

- Ambient: a minecart on a track that bends around a chamber and climbs
  toward the exit; an elevator platform in the shaft; rail traffic.
- Blockers:
  - ventilation fans: fly through the blade gaps or wait;
  - the elevator platform: in your way, or your ride;
  - a blast door opened by a switch ring.
- Exits: mineral seam (S5), freight yard (S6).

## Transition stages

Small worlds, 100–250 m, mostly enclosed. Each one is a short, maze-like
puzzle with a fast risky line and a slower safe one. Dead ends are short (2–3
seconds) and visible as dead ends before you commit. A trail of color
(painted arrows, lit crystals, glowing ore) marks the way.

| Stage | Links | Layout | Moving things | Ends |
|---|---|---|---|---|
| S1 Subway | City ↔ Caves | Abandoned station and two bores joined by crossovers. A collapse forces a detour through the ticket hall and maintenance tunnels. The walls turn to crystal toward the far end. | A work train shuttling in one bore, which fills it: use the crossovers. Flickering lights. | Station stairway S-bend; crystal tunnel S-bend |
| S2 Waterfall grotto | Caves ↔ Canyon | Wet chambers at several heights linked by chimneys and pools. | An old mill's water wheel (turning blocker); glowworms changing hue. | Cave S-bend; waterfall curtain into the canyon |
| S3 The falls | Canyon ↔ Skylands | Vertical: over the edge and down a 250 m mist shaft through rock spires and a slowly turning rock ring. | Tumbling rocks drifting; birds; the rock ring (blocker). | Whiteout in the spray at both ends |
| S4 Crater smoke | Skylands ↔ Volcano | Down through branching volcanic vents and chimneys into the caldera. | Basalt pistons pulsing in two of the vents. | Whiteout in the smoke; vent S-bend |
| S5 Mineral seam | Volcano ↔ Mine | A rail junction maze through hot rock along a glowing vein. | A turntable that rotates to connect different passages (opens and closes paths); ore carts. | Rail tunnel S-bends |
| S6 Freight yard | Mine ↔ City (night) | Stacked shipping containers form a maze inside a huge freight hall. | A gantry crane sweeping a container across an aisle (blocker); a shunting engine. | Rail tunnel S-bend; freight tunnel into the night city |
| S7 Lava tube | Caves ↔ Volcano | Branching lava tubes over a glowing lava river. | A lava floor that slowly rises to seal a low branch, then drains. Embers drifting. | Cave S-bend; tube S-bend |

## Moving things

Two kinds, all defined in Blender and exported by the converter:

- **Ambient**: decoration on a fixed path or spin. No collision.
- **Blocker**: a mover with box colliders. When it moves into the drone, it
  pushes the drone with its own velocity: a closing door shoves you out, it
  never passes through you.

Rules for blockers:

- **No crush points.** A closed blocker leaves a gap against walls or slides
  into a slot, so the drone can't be pinned between it and the map.
- **Deterministic.** Blockers run on the world clock, so racers can learn the
  rhythm.
- **A race never hinges on a long wait.** Either the cycle is short (a second
  or two) or there is a slower way around.

Optional, later: **follow targets**, an ambient mover (the blimp, the wisp,
the airship) that waits for you and runs ahead along a route. Not part of the
first build; most ambient paths above are drawn so they could become one.

Motions:

- follow a path at a speed;
- slide back and forth between two points;
- spin about an axis;
- swing like a pendulum.

Each motion has a period and a phase, so several blockers can be set out of
step. A switch ring holds a door open for a set time after you fly through
it: one timer per switch.

## Engine work

Each piece is small and runs per frame or per physics step, not per pixel.

1. **Taller worlds.** Heights go from 1/256 m to 1/128 m steps, for 256 m of
   height at 7.8 mm precision. Existing worlds are regenerated.
2. **Portals.** A portal is a plane at the middle of an S-bend, curtain or
   whiteout, present in both worlds with the same geometry around it. Crossing
   it moves the drone (position, velocity, attitude) into the other world's
   coordinates and switches the world drawn. Whiteouts fill the screen with
   the cloud or spray color while the drone is inside their volume.
3. **Visibility for enclosed stages.** Without it, a maze inside rock draws
   every tunnel behind the walls. The converter computes, for each chunk,
   which chunks can be seen from it by sampling rays between them. The
   renderer skips chunks not on that list: one bit lookup per chunk. Stages
   are small (about 400 chunks, about 20 KB of bits), so the cost is flash
   only. Regions can use the same lists later to skip buildings hidden behind
   buildings.
4. **Movers.** A mesh, a motion, optional box colliders, and an optional
   switch role. Each frame their polygons are posed and added to the
   frame, about 300 polygons at most per region. Each physics step tests the
   drone's sphere against the few colliders nearby.
5. **Time of day.** Each world entry has a time of day (dawn, day, sunset or
   night) that recolors polygons as they are drawn and sets the sky color.
   Colors marked as lights (windows, lamps, neon, lava, crystals) stay
   bright; at night a hash of the polygon picks which windows are lit. Marked
   colors can also slowly change hue.
6. **Tracks across worlds.** A track's gates can be in several worlds. Records
   stay per track.

### In Blender

The generator writes, and the converter reads, named empties, like gates
today:

- `Portal <name>`: the switch plane; the same name in both worlds pairs them.
- `Mover <name>`: the mesh object, with custom properties for its motion,
  period, phase and role.
- `Path <name> NN`: its path points.
- `Collider <name>`: cube empties parented to the mover.
- `Switch <name>`: a ring that opens the named door for a set time.

## Races

- **Grand Tour**: the full loop through every region and stage.
- **Figure Eight**: the longest race. Caves → grotto → Canyon → falls →
  Skylands → smoke → Volcano → lava tube → Caves, then back through the lava
  tube by its other branch → Volcano → seam → Mine → freight → City → subway
  → Caves. The lava tube has two tubes that cross in the middle, so it is
  flown twice, once each way, and the course crosses itself there.
- **Wet route** (through the canyon and skylands) and **Fire route** (through
  the volcano and mine).
- **Stage sprints**: each transition stage as its own short track.
- **Region tracks**: two or three per region, like today's maps.

## Budgets

| | Estimate |
|---|---|
| Flash, regions | 6 × 200–300 KB |
| Flash, stages | 7 × 50–100 KB, plus about 20 KB of visibility bits each |
| Flash, total | about 2–2.5 MB of about 4.4 MB free |
| RAM | Flat: one world drawn at a time; movers and switches need a few hundred bytes |
| Frame | Same density budget as the city; stages cheaper thanks to visibility lists |

## Build order

1. Taller worlds, portals and tracks across worlds. Proof: City (day) → S1
   subway → Crystal caves, static, checked on the device.
2. Movers with colliders and switches; visibility lists; time of day.
   Proof: the S1 work train, the blimp and the rotating crystal slab.
3. The remaining regions and stages, one at a time, each checked on the device
   for frame rate before the next.
