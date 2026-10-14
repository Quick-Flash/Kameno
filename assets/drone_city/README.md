# Drone City worlds

Each `.blend` file here is a world. Drone City's Fly, Race, Records and Benchmark each start by
picking one; Race and Records list only worlds with a track, then the track when a world has
several.

- `city.blend`: the Pico3D city (MIT, see `LICENSE.md`), patched for flight with roofs, filled
  blocks, wall caps and props. Two tracks: Streets, 10 gates through its streets and over two
  roofs, and Reverse, the same gates flown the other way. 120 m.
- `town.blend`: a generated town with a 5 × 5 road grid, downtown towers, a fountain plaza,
  mid-rises, houses, a park with a pond, a sports field, warehouses with a water tower and parked
  cars. Around it is countryside: fields and a farm to the north, forest to the east, a lake and
  meadows to the south, an orchard to the west. Two tracks:
  - Roads: a 20-gate lap on the roads.
  - Rooftops: from the plaza, a ladder, flags, between the water tower's legs, over a warehouse
    roof and the tallest tower, and a dive gate at the center crossing.
  - Plaza: tight laps round the fountain and a flag, through the start frame twice a lap.
  300 m.
- `mountains.blend`: generated peaks on a 10 m terrain grid with snow caps, two lakes, pine
  forests and a cabin. Two tracks:
  - Valleys: 15 gates through the valleys.
  - Summit: a dive over a lake, a ladder, gates on two summits, a rock arch, flags.
  300 m.
- `canyon.blend`: a 2.2 km slot canyon winding around a rolling, terraced plateau, with four dead-end
  side canyons, a river, buttes, hoodoos and cacti. Six natural arches span the canyon and two more
  stand free on the plateau. Two tracks:
  - Loop: 30 gates, under every arch, over the rim through a free-standing arch and back in
    through a dive gate.
  - Rim: the loop's first quarter through the same frames, then out over the inner rim across the
    plateau (flags, a ladder, a third free-standing arch) and down into the canyon through a dive
    gate.
  - Side canyon: up a narrowing side canyon through a flag slalom, round a flag at its end, back
    down the same flags and out the way you came in.
  1000 m.
- `archipelago.blend`: islands in open ocean (the ocean is the ground fill): a forest island with a
  village and a lighthouse, a volcano with a glowing crater, twin islands joined by a suspension
  bridge, an atoll, sea stacks, palms and sailboats. Three tracks of 540-630 m, gates about 45 m
  apart:
  - Lighthouse: round the forest island, with flags, a ladder, sea-stack pairs, a sea arch and a
    dive gate.
  - Volcano: round the volcano, up its slope and down into the crater through a dive gate.
  - Sea stacks: through stack pairs and a sea cave, under the bridge, round the twin islands.
  - Slalom: a tight run of flags left and right, a turn round a flag, back through a sea arch.
  600 m.
- `skylands.blend`: floating islands from just above the floor to 95 m, most of them low, over open
  sky (the ground fill is the sky's color, so the game draws its boundary grid on the floor too);
  twelve have a pond whose stream pours off the edge as a waterfall. Ruins, rope bridges, hot-air
  balloons and a castle on the central island. Every gate hangs from a balloon or belongs to an
  island:
  - Balloons: out through the castle gateway, round a ring of gates hung under balloons (every
    third a dive gate), and back over the wall.
  - Islands: a tour of every island. Gates stand on tops, hang under rims or under balloons on long
    hops, and pass through rock arches, floating rock rings and under a rope bridge.
  - Castle: two tight laps round the castle in one, through the gateway and over the north wall
    twice, with flags and a ladder flown the same way.
  500 m, ceiling 120 m.
- `garage.blend`: a four-level parking garage in a downtown block, with ramps, parked cars and a stair
  tower. Two tracks:
  - Garage: 16 gates in through the ground floor, up every ramp, across the roof, then a dive to
    the street and back through a skybridge between two towers.
  - Rooftops: from the garage roof over downtown from tower top to tower top, diving to street
    crossings on long hops and under the skybridge.
  - Ground floor: a flag slalom down the ground floor's aisle, out between two columns, round
    through the Garage track's last frames.
  300 m.

- The journey (`journey_*.blend`): thirteen worlds joined by portals into one network (see
  `docs/drone-world-network.md`).
  - Regions:
    - `journey_city`: towers, a fountain plaza, elevated metro platforms and
      low brick waterfront courts, a canal 6 m below the streets with arched bridges and a
      steel avenue bridge. The three-car metro descends into a hillside station; each car
      follows bends and gradients independently. Gentle park slopes surround small subway
      and freight entrance buildings. Night lighting uses a separate seed, preserving the
      daytime building layout.
    - `journey_caves`: the crystal hub.
    - `journey_canyon`: a river split round a mesa, a bank-to-bank dam with a western
      river opening, eastern sluice, broad deck and gated service balcony, a slot-canyon loop, arches, hoodoos;
      a short rock cave behind the southern waterfall frames the grotto crossing;
      the river runs off the edge of the world. A bounded upstream east-channel reservoir and hidden survey galleries rise together
      behind the dam and natural terrain bank. Main river, western slot, and downstream water stay level. Draining
      exposes the survey entrance; a loop and stairs lead to a larger upper chamber that stays dry.
      The cycle takes 60 seconds; water lags the gate by 6 seconds. The grotto crossing is
      above the maximum water level.
    - `journey_skylands`: eighteen islands, waterfalls, suspension boardwalks with anchored
      landings, ruins, rock rings, a castle. Cloud circuit uses five rock hoops, bridge
      openings, the castle gateway, and an island flag.
    - `journey_volcano`: a lava lake round a smoking cone, basalt spirals, lava falls; tunnels in
      the crater wall's cliffs.
    - `journey_mine`: three levels round a 110 m shaft; the top survey drift and middle
      west gallery reconnect to the shaft and stope.
  - Stages between them:
    - `journey_subway`: three levels, a maintenance loop beside the east bore, a control-room
      circuit off the concourse, and three separately colliding work-train cars.
    - `journey_grotto`: mill ruins beside the moving water wheel; Mill climb loops through the pool, up the chimney and back from the high shelf.
    - `journey_falls`: cascading water leads from the canyon entrance toward a plunge pool.
    - `journey_smoke`: linked side vents and glowing embers; Chimney run climbs and dives the main shaft, then loops through the side passages.
    - `journey_seam`: three levels; the long middle drift reconnects to the junction.
    - `journey_freight`: designed container bays with six-meter doorways, several loops,
      two different stack heights, and an unobstructed central crane aisle; a loading gallery
      connects to the city.
    - `journey_lavatube`: upper and lower loops plus a southern passage into the east chamber.

  Multi-world loops and Grand Journey reuse selected local frames in authored exit
  order, including reverse crossings. Each leg uses part of a course; local races keep full loops. Commuter chase,
  River run and Ash dive also reference local gates instead of overlapping checkpoint openings.
  Every multi-world checkpoint draws an open approach line in its assigned world, routed around
  static geometry and through authored stair/corner points. Lines stop at portals; their next
  segment starts at the matching destination opening. All sections assigned to the current
  world render together, including return legs, with the next approach and gate highlighted.
  Lines never join across portal breaks. Only portal checkpoints accept crossings
  in either direction. City day/night loops have seventeen checkpoints each: outer rooftop frames, hanging facade gates with roof-verified mounts, narrow building alleys,
  three alternating ladder rungs on a roof, plaza/roof flags, the skybridge roof, and a street dive.

  Moving paths store cumulative distances at export time. Runtime finds each car/train segment
  with binary search, avoiding per-frame path-length measurements. City facades use fewer window
  bands; viaduct supports stay clear of the descending branches and freight siding; compact metro cars clear the return bend.

  `cargo test -p supren-games --release journey_qa -- --ignored --nocapture` flies a search from
  each journey world's spawn to every portal and looks for sky showing inside caves and tunnels;
  `journey_budget` sweeps the polygons and spans drawn;
  `journey_mover_budget` compares the baked path lookup with the former per-pose scan on the host.

To add a world, save a new `.blend` here with a lowercase name; the name shown in the game is the
file name. After editing any world, run `cargo xtask drone-city`. It exports every `.blend` with
Blender (which must be on PATH) and writes `supren/crates/games/src/drone_sim/worlds/`. Then
build and flash. The generated worlds are committed, so only world edits need Blender.

## The world generator

Every world but the city is made by `generate.py`, a Blender script:

```sh
blender -b -noaudio --factory-startup --python assets/drone_city/generate.py -- town assets/drone_city/town.blend
```

The world names are `town`, `mountains`, `canyon`, `archipelago`, `skylands`, `garage`,
`journey_city`, `journey_subway` and `journey_caves`. Each
world is seeded, so the script remakes the same file. Edit the script rather than the generated
`.blend`: a hand edit is lost the next time the world is generated.

It is also a worked example of everything below:
- building faces with baked sun shading (`Builder`), and terrain from a height function
  (`terrain`);
- keeping chunks under the vertex limit (the garage's `pieces`);
- laying out tracks with `track()`, which takes a list of stops and makes the frames, flags,
  ladders, natural openings, repeats and the `Gate`/`Spawn` empties.
- tunnels and rooms on a grid of 4 m columns, each holding spans at any height, so levels stack
  and tall spans are shafts between them (`Cells`); caves as a ceiling height field over a floor
  one (`cave_shell`), with tubes from cave rock to tunnels (`cave_exit`) and walls fitted to the
  cave's own outline where they meet; hills and cliffs with tunnel mouths in a wall on a grid line
  (`terrain_mouths`); the shared gently curved bore around a portal (`s_bend`, `exit_piece`).

The city is the Pico3D city patched by hand. `citytracks` only named its course and added the
reversed track.

## What a world needs

- **Ground collection.** A plane whose color fills everything below the horizon. It isn't drawn as
  geometry: that's the grass, so don't model flat grass. Its size sets the map size, rounded to 10 m
  chunks around the origin; the fence stands at its edge.
- **Spawn object.** An empty named `Spawn`, on the ground. The drone starts on the surface under it
  (within 3 m above or below), facing the empty's green (+Y) arrow. In the generated worlds it sits
  10 m behind the start gate.
- **Gate empties (optional, for races).** A Cube empty per gate named `Gate <track> 01`,
  `Gate <track> 02`, ..., flown in number order; `01` is the start and finish. Each track name is
  its own race (shown uppercase, in name order); a world with one track may leave the name out
  (`Gate 01`). Records are kept per world and track name, so renaming a track starts its records
  over. The game keeps records for 22 tracks. Each covers its gate's opening: center at
  the opening's center, scaled to half the opening's width (X) and height (Z), its +Y axis the way
  through. Any orientation works: a dive gate is a flat one whose +Y points down. The race starts
  the drone 10 m before `Gate 01`, landed on whatever is under that spot, so `Gate 01` should stand
  upright. The gate frames themselves are ordinary geometry.
- **Gate styles.** Only the empty matters to the race; the frame around it is ordinary geometry,
  so any opening can be a gate:
  - a standing frame, or one hung from a balloon or under an island;
  - a dive frame lying flat;
  - a ladder: stacked openings, flown either way in turn or all the same way, looping round
    between them;
  - a flag: a race feather flag to pass on one side (its banner hangs on the other), its empty
    covering everything beside it on that side, out to 6-12 m and 20 m up;
  - a natural opening with no frame at all (a rock arch, a sea cave, the gap between two sea stacks,
    the space under a bridge), its empty as big as the whole opening, so anywhere through it counts.
  
  The empty can be bigger than the hole: only crossing its rectangle forward counts, and rock still
  blocks. To fly a gate again in the same lap, give it another empty with the next number in the
  same place, turned round to fly it the other way.
- **The course line.** The race draws a line through the gates, at most 4 m above the bottom of
  a tall opening (a flag's side, a high arch), so it stays low. The converter lays it out
  itself: straight through each gate, and around anything in the way (it searches a 2 m grid for
  the shortest way, going around before going over), keeping 1 m from geometry. Where it
  cannot, it prints a warning with the spot. To steer it, add empties named
  `Via <track> 03.1`, `Via <track> 03.2`, ... : points the line passes after that track's gate
  03, in order.
- **Portal empties (optional).** A Cube empty named `Portal <name>` joins this world to the one
  other world with a `Portal <name>`: crossing its rectangle either way moves the drone to the same
  spot around the other one. Place it like a gate (X half the width, Z half the height, +Y the way
  through), the same way round in both worlds, in the middle of a piece both worlds model exactly
  alike, such as a gently curved tunnel whose ends are out of sight from the portal. Both must be the
  same size. The generator's `s_bend` builds such a piece, and a test checks that the
  surroundings match.
- **Fog empties (optional).** A Cube empty named `Fog <name>` with a custom property `color`
  (`#rrggbb`) fades the view into that color over a 3 m approach, becoming fully opaque inside the box: spray, smoke, a
  waterfall's curtain. Journey crossings use thin matching curtains and visible exit glimmers
  rather than long opaque chambers. A portal inside a fog needs no matching surroundings, only room to fly
  through the fog in both worlds. The generator's `fog` and `fog_portal` place them.
- **Enclosed empty (optional).** An empty named `Enclosed` marks a world that is all inside rock
  (caves, tunnels): the game draws no clouds and no boundary fence there.
- **Movers (optional).** A mesh named `Mover <name>` moves on the world clock instead of being
  part of the map. Its custom properties: `motion` (`path`, `rail`, `slide`, `spin` or `swing`), `period`
  (seconds per loop, turn, swing, or there and back), `phase` (0-1, where it starts), `axis` (`x`,
  `y` or `z`, the object's own, for spin and swing) and `amplitude` (degrees, for swing). Its
  origin is the point it turns about or slides from.
  - A path: empties `Path <name> 01`, `02`, ... around a closed loop (smoothed); model the mover at
    its origin facing +Y, and it faces along the path, upright. A `rail` follows the same
    markers but also pitches with the slope; use separate rail movers for train carriages.
  - A slide: one empty `Path <name> 01`, where it slides to.
  - Cube empties `Collider <name> 01`, ... make it block the drone, pushing it along when it moves
    into it. Without them it is scenery the drone flies through.
  At most 256 vertices each; keep them small, as every mover in range is drawn every frame.
- **Orbit empty (optional).** Sets the benchmark's circle: an empty named `Orbit` at the circle's
  center and height, its X scale the radius. Without one the benchmark circles x -25, z 0 at 26 m
  with a 28 m radius (made for the city), which can end up inside the scenery of other maps.
- **Everything else** is drawn and used for collisions. Anything below the ground is cut off: the
  ground is only a background color, so nothing would hide it. Collection and object names don't matter
  (the generated worlds use `Map` and `Gates`). There is one level of detail: what you model is
  drawn at every distance, so keep it low poly.

The converter cuts each world into 10 m chunks:

- Each triangle goes to the chunk holding its center.
- Triangles too big to store in one chunk, like a long road, are split at every third chunk border
  automatically. Each piece's corners all count toward one chunk's vertex limit, so in a busy area,
  cut long faces into 10 m pieces yourself.
- Chunks with identical contents are stored once.

Modifiers are applied on export.

## Painting and faces

- **Color.** Each triangle takes the average of its corner colors from the active color attribute
  (Vertex Paint), which must also be the render color (the camera icon in Object Data > Color
  Attributes).
  - Objects without one stop the converter with an error naming them.
  - Materials don't set colors.
  - The viewport shows the attribute (Solid mode, Color: Attribute).
  - The game draws no lighting, so shade walls by hand. The generated worlds bake in sunlight from the game's sun direction: darker colors on walls
    facing away from the sun.
- **No stacked surfaces.** The depth buffer cannot tell apart surfaces a few centimeters apart once
  they are far away, so they flicker. Don't lay a decal (window, road line, path, pond) on top of
  another face: cut it into the face instead, so the pieces sit side by side. Anything flat on the
  ground can lie on the ground fill directly, since the ground isn't geometry.
- **Faces.** The game culls back faces, so normals must point outward (Mesh > Normals > Recalculate
  Outside). Use the material **Two-sided** (Backface Culling off) on faces that need to be seen from
  both sides, such as thin walls. Everything else uses **One-sided**.

## Limits

- **Vertices per chunk.** At most 256 vertices per 10 m chunk, counting each unique position once.
  The converter names the chunk that goes over.
- **Height.** Everything must stay within 235 m of the ground. The flight ceiling is 60 m, or 15 m
  above the tallest geometry or gate if that is higher (in 10 m steps); the game's clouds drift
  30 m above it, out of reach.
- **Ground color.** Give the Ground the sky's color (`#8cbede`) for a world over open sky: the
  game then draws the boundary grid on the floor as well as the ceiling.
- **Units.** Positions are rounded to 1/1024 m across and 1/128 m in height, and colors to RGB565.
- **Draw distance.** The game draws at least 160 m around the drone, and farther (up to 250 m)
  in sparse worlds: the converter picks the farthest distance at which no spot has more polygons
  within reach than the whole city (3,813, which runs at 30 fps). It skips polygons smaller than a
  pixel, so far details (windows, lamps, cars, trees) fade out on their own. Anything beyond the
  draw distance pops in as you approach.
- **Performance.** Frame time follows what is within the draw distance (vertices transformed and
  polygon rows drawn), not the map's total. On the benchmark orbit the city averages about 4,900
  vertices and 16,500 rows a frame, about 21 ms on the device (the 30 fps budget is 33 ms).
  The game draws at most 2,048 polygons a frame; past that, the farthest are dropped.
  `cargo test -p supren-games drone_sim -- --nocapture` prints these numbers for every world.

Journey appears as one destination. Its race/records list puts cross-world
courses first: Grand Journey, the eight-world laps, River Run, Ash Dive, and
Commuter Chase; then local races grouped
by their starting stage. Stage subtitles identify where each race starts.
GRAND JOURNEY runs from City to Night City through all fourteen worlds,
with interior gates in every stage and a lava-tube detour through the cave hub.
SKY TO FIRE and FIRE TO SKY start in the caves.
They follow the eight-world circuit through the grotto, canyon, falls,
skylands, smoke shaft, volcano, and lava tube in opposite directions.
Each exit is a checkpoint in its own world; timing continues through crossings,
and the HUD names the next destination with a camera-relative exit bearing,
including when the exit is beyond the draw distance. A detour preserves the
next checkpoint.
The exporter creates these courses from the paired portal markers so changes
to entrances also move their checkpoints.

Smoke sleeves have open ends and two-sided contrasting bands, so entering
one keeps the column visible around the pilot. The smoke/volcano crossing is
vertical above an open crater vent, with a matching shaft in the smoke stage.
City facade bands are spaced farther apart, and viaduct strips use fewer
samples than the train's motion path. The two central ramp decks are narrow
enough to remain separate.

The city/subway and night-city/freight crossings use straight 72 m shared
bores instead of the offset tunnel piece. Each pair contains the same two-car
commuter shuttle, driven by the same 42-second cycle and phase. Its position,
shape, and colliders agree through the portal transform; crossing worlds
keeps the train in place. A high bypass and side clearance let drones pass it.
Other journey connections retain their shallow bends.

One-way Journey sprints are available in the combined Journey race list:
Commuter Chase (city to subway), River Run (canyon to falls), and Ash Dive
(skylands through smoke to the volcano). They finish at their final checkpoint,
keep the result on screen, and restart with A. The eight-world lap courses
continue to work as before. Sprint empties carry a world and optionally a
paired portal name, so entrances remain the authoritative checkpoint location.

Canyon reservoir uses bounded, closed, two-sided volumes with deep colliders.
Separate steady volumes cover the remaining river. Water contact lifts drones to
the surface without sideways pushes at internal volume seams. Its water metadata supplies underwater tint and a clipped
near-plane surface cap, preventing close views from exposing the riverbed.
Underwater views retain tinted geometry. Dam status windows follow the sluice:
amber when shut, green when open. Downstream foam stays level. Reservoir water floods and reveals the survey
entrance while an ancient pump turns in the dry survey refuge. Shared tunnel signs name both destinations. Skylands waterfall and smoke crossings
have glowing purple segmented rims rotating in opposite directions around deep
fly-through violet vortices, spiral streams and bright central irises; basalt spikes frame the volcanic vent.

Journey outdoor crossings use physical entrance geometry around their fog:
canyon/falls has a rock spillway and matching cliff mouth; falls/skylands has
paired open rock funnels; skylands/smoke descends through a ruined island crater
and basalt throat; smoke/volcano uses paired scorched vent throats. Openings
retain portal clearance and existing race approaches.

Every Journey world has a local gate course. Tunnel stair flights use
continuous sloping floors, meet the destination floor without a final ledge,
and retain their overhead clearance. Race record capacity is forty tracks;
complete thirty-two-track saves from older firmware remain readable.
