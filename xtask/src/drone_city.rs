/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Convert every Drone City world (`assets/drone_city/<name>.blend`) into
//! the game's immutable geometry, `drone_sim/worlds/<name>.rs`, plus the
//! list of worlds in `drone_sim/worlds/mod.rs`.
//!
//! Blender exports each world as glTF; this packs it. The `Ground`
//! collection gives the background color below the horizon and the map's
//! size (its extent, rounded up to whole 10 m chunks) and is not drawn. An
//! object named `Spawn` marks where the drone starts, facing its +Y axis.
//! Empties named `Gate <track> <n>` (in number order) are a race track:
//! each is a box over a gate's opening, its +Y axis the way through; the
//! track name may be left out (`Gate <n>`) when a world has one track.
//! Empties named `Via <track> <n>.<k>` bend the drawn course line between
//! gate `n` and the next (in `k` order), around obstacles. An optional empty
//! named `Orbit` sets the benchmark circle: its center and height, and its
//! X scale as the radius (by default 28 m around x -25, z 0 at 26 m, made
//! for the city).
//! Everything else is map geometry, drawn at every distance and used for
//! collisions. Each triangle goes to the 10 m chunk holding its center and
//! takes the average of its corner colors. The renderer culls back faces;
//! faces with a material whose Backface Culling is off get a reversed copy.
//! Chunks with identical contents share one copy.

use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use supren_build::DynError;

/// Stored units per meter along X, Y, Z (as `drone_sim::world::UNITS`):
/// heights are coarser so they reach 256 m in an i16.
const UNITS: [f64; 3] = [1024.0, 128.0, 1024.0];
/// Highest the drawn course line runs over the bottom of an opening, m.
const LINE_HEIGHT: f64 = 4.0;
/// The flight ceiling: the lowest, and how far above the tallest geometry
/// it stays, in meters.
const CEILING: f64 = 60.0;
const HEADROOM: f64 = 15.0;
/// Draw distance range, meters. Each world draws as far as it can while
/// no spot has more polygons within that distance than the city has
/// within the shortest (all 3,813 of its polygons, at 30 fps on the
/// device).
const NEAR_FAR: i64 = 160;
const FAR_FAR: i64 = 250;
const POLYGON_BUDGET: usize = 3813;
const CHUNK: i64 = 10 * 1024;

/// Three corners, x y z each, and an RGB565 color.
type Triangle = ([i64; 9], u16);

const HEADER: &str = "/* This Source Code Form is subject to the terms of the Mozilla Public\n * License, v. 2.0. If a copy of the MPL was not distributed with this\n * file, You can obtain one at https://mozilla.org/MPL/2.0/. */\n";

pub fn convert(root: &Path) -> Result<(), DynError> {
    let assets = root.join("assets/drone_city");
    let worlds_dir = root.join("supren/crates/games/src/drone_sim/worlds");
    let glb_dir = root.join("target/drone_city");
    fs::create_dir_all(&worlds_dir)?;
    fs::create_dir_all(&glb_dir)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(&assets)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "blend") {
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                return Err(format!(
                    "{}: world file names must be lowercase letters and _",
                    path.display()
                )
                .into());
            }
            names.push(name.to_string());
        }
    }
    names.sort();
    if names.is_empty() {
        return Err("no .blend worlds in assets/drone_city".into());
    }
    // Every world converts before any file changes, so a failure leaves
    // the last good worlds in place.
    let mut scenes = Vec::new();
    for name in &names {
        let glb = glb_dir.join(format!("{name}.glb"));
        export(&assets.join(format!("{name}.blend")), &glb)?;
        let mut scene = read_glb(&fs::read(&glb)?)?;
        scene.portals.sort_by(|a, b| a.0.cmp(&b.0));
        scenes.push(scene);
    }
    let links = link_portals(&names, &scenes)?;
    let mut modules = Vec::new();
    for ((name, scene), links) in names.iter().zip(&scenes).zip(&links) {
        println!("{name}:");
        modules.push(
            pack(name, scene, links, &names, &scenes).map_err(|e| format!("{name}.blend: {e}"))?,
        );
    }
    // Generated modules only: drop worlds whose .blend is gone.
    for entry in fs::read_dir(&worlds_dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "rs") {
            fs::remove_file(path)?;
        }
    }
    let mut files = Vec::new();
    for (name, module) in names.iter().zip(modules) {
        let file = worlds_dir.join(format!("{name}.rs"));
        fs::write(&file, module)?;
        files.push(file);
    }
    let mut list = String::from(HEADER);
    list += "// Generated by `cargo xtask drone-city`. Do not edit.\n";
    list += "//! Asset worlds in name order, followed by the selectable Race Field.\n";
    list += "use super::world::World;\n";
    for name in &names {
        list += &format!("mod {name};\n");
    }
    list += &format!("pub static ALL: [&World; {}] = [\n", names.len() + 1);
    for name in &names {
        list += &format!("    &{name}::WORLD,\n");
    }
    list += "    &super::race_field::WORLD,\n];\n";
    list += "/// The world shown as `name` in the settings.\n";
    list += "#[cfg(test)]\npub fn find(name: &str) -> Option<&'static World> {\n";
    list += "    ALL.iter().copied().find(|world| world.name == name)\n}\n";
    let list_file = worlds_dir.join("mod.rs");
    fs::write(&list_file, list)?;
    files.push(list_file);
    if !Command::new("rustfmt").args(&files).status()?.success() {
        return Err("rustfmt failed on the generated worlds".into());
    }
    Ok(())
}

/// Each world's portals, in name order: the world (module name) each
/// leads to and the matching portal's index there. A portal's name pairs
/// it with the one portal of the same name in another world.
fn link_portals(names: &[String], scenes: &[Scene]) -> Result<Vec<Vec<(String, usize)>>, DynError> {
    let mut found: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for (w, scene) in scenes.iter().enumerate() {
        for (p, (portal, _)) in scene.portals.iter().enumerate() {
            found.entry(portal.as_str()).or_default().push((w, p));
        }
    }
    let mut links = Vec::new();
    for (w, scene) in scenes.iter().enumerate() {
        let mut ours = Vec::new();
        for (portal, matrix) in &scene.portals {
            let ends = &found[portal.as_str()];
            let [a, b] = ends.as_slice() else {
                let worlds: Vec<&str> = ends.iter().map(|&(w, _)| names[w].as_str()).collect();
                return Err(format!(
                    "{portal:?} is in {worlds:?}; each portal name must be in exactly two worlds"
                )
                .into());
            };
            let &(other, exit) = if a.0 == w { b } else { a };
            if other == w {
                return Err(format!("{}.blend has two {portal:?}", names[w]).into());
            }
            let size =
                |m: &Matrix| [0, 1].map(|c| (0..3).map(|r| m[r][c] * m[r][c]).sum::<f64>().sqrt());
            let (here, there) = (size(matrix), size(&scenes[other].portals[exit].1));
            if (0..2).any(|k| (here[k] - there[k]).abs() > 0.01) {
                return Err(format!(
                    "{portal:?} is {here:?} m in {} but {there:?} m in {}; make both the same",
                    names[w], names[other]
                )
                .into());
            }
            ours.push((names[other].clone(), exit));
        }
        links.push(ours);
    }
    Ok(links)
}

/// Reuse physical frames from the stage's first local course.
fn local_gates(scene: &Scene) -> Result<Vec<Matrix>, DynError> {
    let mut gates = scene
        .gates
        .iter()
        .map(|(name, matrix)| Ok((course_order(name)?, *matrix)))
        .collect::<Result<Vec<_>, DynError>>()?;
    gates.retain(|(order, _)| order.2 == 0);
    gates.sort_by(|a, b| a.0.cmp(&b.0));
    let track = gates
        .first()
        .ok_or("journey stage needs local gates")?
        .0
        .0
        .clone();
    Ok(gates
        .into_iter()
        .filter(|(order, _)| order.0 == track)
        .map(|(_, matrix)| matrix)
        .collect())
}

/// Reuse a stage's physical frames along its exit route, rather than
/// forcing a full local lap. Negative numbers cross a frame backwards.
fn leg_gates(scene: &Scene, owner: &str, exit: Option<&str>) -> Result<Vec<Matrix>, DynError> {
    let route: &[i32] = match (owner, exit) {
        ("journey_city", Some("subway city")) => &[1, 2, 12],
        ("journey_subway", Some("subway caves")) => &[1, 2, 3, 4, 5],
        ("journey_caves", Some("grotto caves")) => &[2, 3, 4, 5],
        ("journey_caves", Some("lavatube caves")) => &[6, 7, 8],
        ("journey_grotto", Some("grotto canyon")) => &[1, 2, 3, 4, 5, 6],
        ("journey_grotto", Some("grotto caves")) => &[7, 8, 9, 10],
        ("journey_canyon", Some("falls canyon")) => &[1, 2, 3, 4, 5, 6, 7],
        ("journey_canyon", Some("grotto canyon")) => &[-7, -6, -5, -4, -3, -2, -1],
        ("journey_falls", Some("falls skylands")) => &[1, 2, 3],
        ("journey_falls", Some("falls canyon")) => &[4, 5, 6],
        ("journey_skylands", Some("smoke skylands")) => &[1, 2, 3, 4, 5, 6, 7],
        ("journey_skylands", Some("falls skylands")) => &[-7, -6, -5, -4, -3, -2, -1],
        ("journey_smoke", Some("smoke volcano")) => &[5, 6, -9],
        ("journey_smoke", Some("smoke skylands")) => &[2, 3, 4],
        ("journey_volcano", Some("lavatube volcano")) => &[2, 3],
        ("journey_volcano", Some("smoke volcano")) => &[-3, -2, -1],
        ("journey_volcano", Some("seam volcano")) => &[3, 4, 1],
        ("journey_lavatube", Some("lavatube caves")) => &[5, 6, 7],
        ("journey_lavatube", Some("lavatube volcano")) => &[1, 2, 3],
        ("journey_seam", Some("seam mine")) => &[1, 2, 3, 4, 5, 6, 7],
        ("journey_mine", Some("freight mine")) => &[1, 2, 3, 4, 5, 6, 7, 8],
        ("journey_freight", Some("freight city")) => &[1, 2, 3, 4],
        ("journey_city_night", None) => &[1, 2, 12, 13, 14, 15, 16, 17],
        _ => return Err(format!("missing journey leg for {owner} to {exit:?}").into()),
    };
    let local = local_gates(scene)?;
    route
        .iter()
        .map(|&number| {
            let mut matrix = *local
                .get(number.unsigned_abs() as usize - 1)
                .ok_or_else(|| format!("{owner}: missing leg gate {number}"))?;
            if number < 0 {
                for row in &mut matrix {
                    row[2] = -row[2];
                }
            }
            Ok(matrix)
        })
        .collect()
}

/// Each checkpoint owns an open, obstacle-routed approach in its world.
/// Gate.point ends that approach; the preceding gate's point starts it.
fn journey_track(
    out: &mut String,
    id: &str,
    title: &str,
    checkpoints: &[(&str, Matrix)],
    sprint: bool,
    names: &[String],
    scenes: &[Scene],
) -> Result<String, DynError> {
    let vector = |v: [f64; 3]| format!("{:?}", v.map(|v| v as f32));
    let center = |m: &Matrix| [m[0][3], m[1][3], m[2][3]];
    let through = |m: &Matrix| {
        let t = [m[0][2], m[1][2], m[2][2]].map(|v| -v);
        let length = distance(t, [0.; 3]).max(1e-9);
        t.map(|v| v / length)
    };
    let mut path = Vec::new();
    let mut gates = String::new();
    let mut owners = Vec::new();
    let mut start = [0.; 3];
    let mut obstacles = HashMap::new();
    for (k, &(owner, matrix)) in checkpoints.iter().enumerate() {
        let stage = &scenes[names
            .iter()
            .position(|name| name == owner)
            .ok_or("unknown journey world")?];
        let c = line_point(&matrix);
        let t = through(&matrix);
        let obstacle = obstacles.entry(owner).or_insert_with(|| {
            let reach = stage
                .triangles
                .iter()
                .filter(|(ground, _)| *ground)
                .flat_map(|(_, (xyz, _))| [xyz[0], xyz[2], xyz[3], xyz[5], xyz[6], xyz[8]])
                .map(i64::abs)
                .max()
                .unwrap_or(CHUNK);
            Obstacles::new(&stage.triangles, 2 * ((reach + CHUNK / 2) / CHUNK).max(1))
        });
        let previous = k
            .checked_sub(1)
            .or_else(|| (!sprint).then_some(checkpoints.len() - 1));
        let mut anchors = Vec::new();
        if let Some(previous) = previous {
            let (from_world, from) = &checkpoints[previous];
            if *from_world == owner {
                let c = line_point(from);
                let t = through(from);
                anchors.push(c);
                let after = [0, 1, 2].map(|axis| c[axis] + t[axis] * 4.);
                if clear(obstacle, c, after) {
                    anchors.push(after);
                }
                // Preserve authored corners and stair climbs after reused gates.
                if let Some((name, physical)) =
                    stage.gates.iter().find(|(_, m)| center(m) == center(from))
                {
                    let order = course_order(name)?;
                    let mut vias = stage
                        .gates
                        .iter()
                        .filter_map(|(name, matrix)| {
                            let via = course_order(name).ok()?;
                            (via.0 == order.0 && via.1 == order.1 && via.2 != 0)
                                .then_some((via.2, line_point(matrix)))
                        })
                        .collect::<Vec<_>>();
                    vias.sort_by_key(|(index, _)| *index);
                    if through(from) == through(physical) {
                        anchors.extend(vias.into_iter().map(|(_, point)| point));
                    }
                }
            } else {
                let source = &scenes[names
                    .iter()
                    .position(|name| name == from_world)
                    .ok_or("unknown journey source")?];
                let (link, _) = source
                    .portals
                    .iter()
                    .find(|(_, m)| center(m) == center(from))
                    .ok_or_else(|| format!("{title}: world change must follow a portal"))?;
                let (_, exit) = stage
                    .portals
                    .iter()
                    .find(|(name, _)| name == link)
                    .ok_or("missing journey entry")?;
                // Portals are bidirectional. Begin at the matching opening;
                // geometry routes into the destination's modeled side.
                anchors.push(line_point(exit));
            }
        } else {
            anchors.push([0, 1, 2].map(|axis| c[axis] - t[axis] * 10.));
        }
        if !stage
            .portals
            .iter()
            .any(|(_, portal)| center(portal) == center(&matrix))
        {
            let before = [0, 1, 2].map(|axis| c[axis] - t[axis] * 4.);
            if clear(obstacle, before, c) {
                anchors.push(before);
            } else {
                let before = [0, 1, 2].map(|axis| c[axis] - t[axis]);
                if clear(obstacle, before, c) {
                    anchors.push(before);
                }
            }
        }
        anchors.push(c);
        path.push(anchors[0]);
        for pair in anchors.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            if distance(a, b) < 1e-6 {
                continue;
            }
            if !clear(obstacle, a, b) {
                let detour = detour(obstacle, a, b, 240., PLAN, obstacle.half)
                    .or_else(|| detour(obstacle, a, b, 240., CLEARANCE, obstacle.half))
                    .ok_or_else(|| {
                        format!("{title}: blocked approach in {owner} from {a:?} to {b:?}")
                    })?;
                path.extend(detour);
            }
            path.push(b);
        }
        if k == 0 {
            let back = [10., 5., 2.]
                .into_iter()
                .find(|&back| {
                    let before = [0, 1, 2].map(|axis| c[axis] - t[axis] * back);
                    clear(obstacle, before, c)
                })
                .ok_or_else(|| format!("{title}: no clear race start"))?;
            start = [0, 1, 2].map(|axis| center(&matrix)[axis] - t[axis] * back);
            // A small lift keeps the resting sphere off sloped/quantized floors.
            start[1] = surface(&stage.triangles, start[0], start[2], center(&matrix)[1]) + 0.05;
        }

        gates += &format!(
            "Gate {{ center: {}, across: {}, up: {}, through: {}, point: {} }},\n",
            vector(center(&matrix)),
            vector([matrix[0][0], matrix[1][0], matrix[2][0]]),
            vector([matrix[0][1], matrix[1][1], matrix[2][1]]),
            vector(t),
            path.len() - 1
        );
        owners.push(format!("&super::{owner}::WORLD"));
    }
    *out += &format!("static {id}_PATH: [[f32; 3]; {}] = [\n", path.len());
    for point in path {
        *out += &format!("{},\n", vector(point));
    }
    *out += &format!(
        "];\nstatic {id}_GATES: [Gate; {}] = [\n{gates}];\n",
        checkpoints.len()
    );
    Ok(format!(
        "Track {{ name: {title:?}, gates: &{id}_GATES, gate_worlds: &[{}], sprint: {sprint}, path: &{id}_PATH, start: {} }}",
        owners.join(", "),
        vector(start)
    ))
}

/// One world's module source. `links` are its portals' destinations.
fn pack(
    name: &str,
    scene: &Scene,
    links: &[(String, usize)],
    names: &[String],
    scenes: &[Scene],
) -> Result<String, DynError> {
    // Nothing hides geometry below the ground (it is only a background
    // color), so it is cut off there.
    let triangles: Vec<(bool, Triangle)> = scene
        .triangles
        .iter()
        .flat_map(|&(ground, (xyz, color))| {
            let pieces = if ground { vec![xyz] } else { above_ground(xyz) };
            pieces
                .into_iter()
                .map(move |piece| (ground, (piece, color)))
        })
        .collect();
    let ground = triangles
        .iter()
        .find(|(ground, _)| *ground)
        .map(|(_, (_, color))| *color)
        .ok_or("no triangles in the Ground collection")?;
    // Ground extent, in whole chunks from the center.
    let reach = triangles
        .iter()
        .filter(|(ground, _)| *ground)
        .flat_map(|(_, (xyz, _))| [xyz[0], xyz[2], xyz[3], xyz[5], xyz[6], xyz[8]])
        .map(i64::abs)
        .max()
        .unwrap_or(0);
    let grid = Grid {
        size: 2 * ((reach + CHUNK / 2) / CHUNK).max(1),
    };
    let spawn = scene.spawn.ok_or("no object named Spawn")?;
    // On the surface under the Spawn object, which may sit a little above
    // or below it.
    let spawn_at = [
        spawn[0][3],
        surface(&triangles, spawn[0][3], spawn[2][3], spawn[1][3] + 3.0),
        spawn[2][3],
    ];
    // Blender's +Y is glTF's -Z.
    let heading = [-spawn[0][2], 0.0, -spawn[2][2]];
    let length = (heading[0] * heading[0] + heading[2] * heading[2]).sqrt();
    if length < 1e-6 {
        return Err("Spawn's +Y axis points straight up or down".into());
    }
    let spawn_forward = heading.map(|v| v / length);

    // Per chunk (row-major gx, gy), local coordinates.
    let mut chunks: Vec<Vec<Triangle>> = vec![Vec::new(); (grid.size * grid.size) as usize];
    let pieces = triangles
        .iter()
        .filter(|(ground, _)| !ground)
        .flat_map(|&(_, (xyz, color))| {
            grid.split_at_chunks(xyz)
                .into_iter()
                .map(move |piece| (piece, color))
        });
    for (xyz, color) in pieces {
        let (index, local) = grid.local(xyz).ok_or_else(|| {
            format!(
                "triangle at {:?} m is more than 256 m above or below the ground",
                meters(xyz)
            )
        })?;
        chunks[index].push((local, color));
    }

    // Give every chunk a compact local vertex table. Runtime can transform
    // each unique vertex once, then fetch transformed coordinates without
    // cache tags.
    let mut packed_vertices: Vec<[i64; 3]> = Vec::new();
    let mut packed_polygons: Vec<([usize; 4], u16)> = Vec::new();
    let mut entries = Vec::new();
    // Keyed by sorted contents: identical chunks match whatever their order.
    let mut packed: HashMap<Vec<Triangle>, String> = HashMap::new();
    let mut max_chunk_vertices = 0;
    let mut shared = 0;
    // How far any chunk's polygons reach past its own 10 m square, in
    // chunks (local coordinates are centered on the square).
    let mut reach = 0;
    // Polygons drawn per chunk, for the draw distance.
    let mut counts = Vec::with_capacity(chunks.len());
    let mut counted: HashMap<Vec<Triangle>, usize> = HashMap::new();
    for (index, chunk) in chunks.iter().enumerate() {
        if chunk.is_empty() {
            entries.push(chunk_entry(0, 0, 0, 0, [0; 3], [0; 3]));
            counts.push(0);
            continue;
        }
        let mut key = chunk.clone();
        key.sort_unstable();
        if let Some(entry) = packed.get(&key) {
            entries.push(entry.clone());
            counts.push(counted[&key]);
            shared += 1;
            continue;
        }
        let (mut lower, mut upper) = ([i64::MAX; 3], [i64::MIN; 3]);
        let mut local_vertices: HashMap<[i64; 3], usize> = HashMap::new();
        let mut points: Vec<[i64; 3]> = Vec::new();
        let mut chunk_triangles = Vec::new();
        for (xyz, color) in chunk {
            let mut indices = [0; 3];
            for (corner, slot) in indices.iter_mut().enumerate() {
                let point = [xyz[corner * 3], xyz[corner * 3 + 1], xyz[corner * 3 + 2]];
                for axis in 0..3 {
                    lower[axis] = lower[axis].min(point[axis]);
                    upper[axis] = upper[axis].max(point[axis]);
                }
                *slot = *local_vertices.entry(point).or_insert_with(|| {
                    points.push(point);
                    points.len() - 1
                });
            }
            chunk_triangles.push((indices, *color));
        }
        if points.len() > 0x100 {
            let (ox, oz) = grid.chunk_origin(index);
            return Err(format!(
                "chunk at x {} m, z {} m has {} vertices; at most 256 fit a u8 index",
                ox as f64 / UNITS[0],
                oz as f64 / UNITS[2],
                points.len()
            )
            .into());
        }
        for value in [lower[0], lower[2], upper[0], upper[2]] {
            let past = value.abs() - CHUNK / 2;
            reach = reach.max((past + CHUNK - 1).div_euclid(CHUNK));
        }
        let chunk_polygons = merge_quads(&chunk_triangles, &points);
        max_chunk_vertices = max_chunk_vertices.max(points.len());
        let entry = chunk_entry(
            packed_polygons.len(),
            chunk_polygons.len(),
            packed_vertices.len(),
            points.len(),
            lower,
            upper,
        );
        packed_vertices.extend(points);
        counts.push(chunk_polygons.len());
        counted.insert(key.clone(), chunk_polygons.len());
        packed_polygons.extend(chunk_polygons);
        packed.insert(key, entry.clone());
        entries.push(entry);
    }

    let mut out = String::from(HEADER);
    out += &format!(
        "// Generated by `cargo xtask drone-city` from assets/drone_city/{name}.blend. Do not edit.\n"
    );
    // Gate directions can land near constants such as 1/sqrt(2).
    out += "#![allow(clippy::approx_constant)]\n";
    out += "use super::super::renderer::{Chunk, IndexedPolygon};\n";
    out += "use super::super::world::{Gate, Portal, Track, World};\n";
    out += &format!(
        "static VERTICES: [[i16; 3]; {}] = [\n",
        packed_vertices.len()
    );
    for [x, y, z] in &packed_vertices {
        out += &format!("    [{x}, {y}, {z}],\n");
    }
    out += "];\n";
    out += &format!(
        "static POLYGONS: [IndexedPolygon; {}] = [\n",
        packed_polygons.len()
    );
    for ([a, b, c, d], color) in &packed_polygons {
        out += &format!(
            "    IndexedPolygon {{ vertices: [{a}, {b}, {c}, {d}], color: 0x{color:04x} }},\n"
        );
    }
    out += "];\n";
    out += &format!("static CHUNKS: [Chunk; {}] = [\n", entries.len());
    for entry in &entries {
        out += entry;
    }
    out += "];\n";
    let float = |v: f64| format!("{:?}", v as f32);
    let vector = |v: [f64; 3]| format!("[{}, {}, {}]", float(v[0]), float(v[1]), float(v[2]));
    // Gates: the marker box's local X, Y (glTF; Blender Z) and -Z
    // (Blender +Y) axes, scaled, are half the width, half the height and
    // the way through. Each track's drawn course runs through its gate
    // centers and the Via points after each gate.
    let mut markers = Vec::new();
    for (name, m) in &scene.gates {
        markers.push((course_order(name)?, name, m));
    }
    markers.sort_by(|a, b| a.0.cmp(&b.0));
    for pair in markers.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(format!("two course markers named like {}", pair[1].1).into());
        }
    }
    let mut tracks: Vec<String> = markers
        .iter()
        .map(|(order, _, _)| order.0.clone())
        .collect();
    tracks.dedup();
    // Above the tallest geometry and gate, in 10 m steps.
    let top = triangles
        .iter()
        .filter(|(ground, _)| !ground)
        .flat_map(|(_, (xyz, _))| [xyz[1], xyz[4], xyz[7]])
        .max()
        .map_or(0.0, |y| y as f64 / UNITS[1])
        .max(
            markers
                .iter()
                .map(|(_, _, m)| m[1][3] + m[1][1].abs())
                .fold(0.0, f64::max),
        );
    let ceiling = CEILING.max(((top + HEADROOM) / 10.0).ceil() * 10.0);
    if ceiling * UNITS[1] > f64::from(i16::MAX) {
        // The ceiling goes up in 10 m steps and must fit an i16.
        let highest = (f64::from(i16::MAX) / UNITS[1] / 10.0).floor() * 10.0 - HEADROOM;
        return Err(format!("geometry reaches {top:.0} m; at most {highest:.0} m fit").into());
    }
    let obstacles = Obstacles::new(&triangles, grid.size);
    // Where the menu preview may stand: the courses' lines and the spawn.
    let mut vantages = vec![[spawn_at[0], spawn_at[1] + 1.5, spawn_at[2]]];
    let mut added = 0;
    let mut gate_count = 0;
    let mut track_entries = Vec::new();
    for (t, track) in tracks.iter().enumerate() {
        let mut gates = Vec::new();
        // Path points, each with its gate's index where the line crosses a gate.
        let mut points = Vec::new();
        let ours = markers.iter().filter(|(order, _, _)| &order.0 == track);
        for (order, _, m) in ours.clone() {
            if order.2 == 0 {
                gates.push((0, *m));
            }
            points.push((line_point(m), (order.2 == 0).then(|| gates.len() - 1)));
        }
        if ours
            .clone()
            .next()
            .is_some_and(|(order, _, _)| order.2 != 0)
        {
            return Err(
                format!("track {track:?} starts with a Via point, not its first gate").into(),
            );
        }
        let matrices: Vec<Matrix> = gates.iter().map(|(_, m)| **m).collect();
        added += route(&obstacles, &mut points, &matrices, ceiling);
        let mut path = Vec::new();
        vantages.extend(points.iter().map(|(point, _)| *point));
        for (point, gate) in points {
            if let Some(gate) = gate {
                gates[gate].0 = path.len();
            }
            path.push(point);
        }
        out += &format!("static PATH_{t}: [[f32; 3]; {}] = [\n", path.len());
        for point in &path {
            out += &format!("    {},\n", vector(*point));
        }
        out += "];\n";
        out += &format!("static GATES_{t}: [Gate; {}] = [\n", gates.len());
        let mut start = spawn_at;
        for (k, (point, m)) in gates.iter().enumerate() {
            let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
            let through = column(2).map(|v| -v);
            let length = through.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
            let center = [m[0][3], m[1][3], m[2][3]];
            if k == 0 {
                // The race starts landed 10 m before the start gate, on
                // whatever is under that spot below the gate.
                let flat = (through[0] * through[0] + through[2] * through[2]).sqrt();
                if flat > 1e-6 {
                    let (x, z) = (
                        center[0] - through[0] / flat * 10.0,
                        center[2] - through[2] / flat * 10.0,
                    );
                    start = [x, surface(&triangles, x, z, center[1]), z];
                }
            }
            out += &format!(
                "    Gate {{ center: {}, across: {}, up: {}, through: {}, point: {point} }},\n",
                vector(center),
                vector(column(0)),
                vector(column(1)),
                vector(through.map(|v| v / length)),
            );
        }
        out += "];\n";
        gate_count += gates.len();
        track_entries.push(format!(
            "Track {{ name: {:?}, gates: &GATES_{t}, gate_worlds: &[], sprint: false, path: &PATH_{t}, start: {} }}",
            track.to_uppercase(),
            vector(start)
        ));
    }
    if name == "journey_caves" {
        let route = [
            ("journey_caves", "grotto caves"),
            ("journey_grotto", "grotto canyon"),
            ("journey_canyon", "falls canyon"),
            ("journey_falls", "falls skylands"),
            ("journey_skylands", "smoke skylands"),
            ("journey_smoke", "smoke volcano"),
            ("journey_volcano", "lavatube volcano"),
            ("journey_lavatube", "lavatube caves"),
        ];
        for reverse in [false, true] {
            let id = if reverse { "FIRE_SKY" } else { "SKY_FIRE" };
            let mut checkpoints = Vec::new();
            for k in 0..route.len() {
                let index = if reverse {
                    (route.len() - k) % route.len()
                } else {
                    k
                };
                let world = route[index].0;
                let portal = if reverse {
                    route[(index + route.len() - 1) % route.len()].1
                } else {
                    route[index].1
                };
                let scene = names
                    .iter()
                    .position(|name| name == world)
                    .and_then(|n| scenes.get(n))
                    .ok_or_else(|| format!("journey race world {world} missing"))?;
                let matrix = scene
                    .portals
                    .iter()
                    .find(|(name, _)| name == portal)
                    .map(|(_, matrix)| matrix)
                    .ok_or_else(|| format!("journey race portal {portal} missing in {world}"))?;
                checkpoints.push((world, matrix));
            }
            let mut expanded = Vec::new();
            for (world, portal) in checkpoints {
                let stage = &scenes[names.iter().position(|name| name == world).unwrap()];
                let exit = stage
                    .portals
                    .iter()
                    .find(|(_, matrix)| matrix == portal)
                    .map(|(name, _)| name.as_str())
                    .ok_or("missing leg exit")?;
                for matrix in leg_gates(stage, world, Some(exit))? {
                    expanded.push((world, matrix));
                }
                expanded.push((world, *portal));
            }
            track_entries.push(journey_track(
                &mut out,
                id,
                if reverse {
                    "FIRE TO SKY"
                } else {
                    "SKY TO FIRE"
                },
                &expanded,
                false,
                names,
                scenes,
            )?);
        }
    }

    if name == "journey_city" {
        // The lava-tube detour revisits the cave hub before continuing to the
        // mine branch. Interior gates prevent an immediate portal bounce.
        let expedition = [
            ("journey_city", Some("subway city")),
            ("journey_subway", Some("subway caves")),
            ("journey_caves", Some("grotto caves")),
            ("journey_grotto", Some("grotto canyon")),
            ("journey_canyon", Some("falls canyon")),
            ("journey_falls", Some("falls skylands")),
            ("journey_skylands", Some("smoke skylands")),
            ("journey_smoke", Some("smoke volcano")),
            ("journey_volcano", Some("lavatube volcano")),
            ("journey_lavatube", Some("lavatube caves")),
            ("journey_caves", Some("lavatube caves")),
            ("journey_lavatube", Some("lavatube volcano")),
            ("journey_volcano", Some("seam volcano")),
            ("journey_seam", Some("seam mine")),
            ("journey_mine", Some("freight mine")),
            ("journey_freight", Some("freight city")),
            ("journey_city_night", None),
        ];
        let mut checkpoints = Vec::new();
        for (owner, exit) in expedition {
            let stage = names
                .iter()
                .position(|name| name == owner)
                .and_then(|index| scenes.get(index))
                .ok_or_else(|| format!("expedition stage {owner} missing"))?;
            for matrix in leg_gates(stage, owner, exit)? {
                checkpoints.push((owner, matrix));
            }
            if let Some(exit) = exit {
                let (_, matrix) = stage
                    .portals
                    .iter()
                    .find(|(link, _)| link == exit)
                    .ok_or_else(|| format!("expedition exit {exit} missing in {owner}"))?;
                checkpoints.push((owner, *matrix));
            }
        }
        track_entries.push(journey_track(
            &mut out,
            "EXPEDITION",
            "GRAND JOURNEY",
            &checkpoints,
            true,
            names,
            scenes,
        )?);
        gate_count += checkpoints.len();
    }
    let mut sprint_names = scene
        .sprints
        .iter()
        .filter_map(|(marker, _, _)| {
            marker
                .strip_prefix("Sprint ")
                .and_then(|name| name.rsplit_once(' ').map(|(name, _)| name.to_string()))
        })
        .collect::<Vec<_>>();
    sprint_names.sort();
    sprint_names.dedup();
    for (index, title) in sprint_names.iter().enumerate() {
        let mut checkpoints = scene
            .sprints
            .iter()
            .filter(|(marker, _, _)| {
                marker
                    .strip_prefix("Sprint ")
                    .and_then(|name| name.rsplit_once(' '))
                    .is_some_and(|(name, _)| name == title)
            })
            .collect::<Vec<_>>();
        checkpoints.sort_by(|a, b| a.0.cmp(&b.0));
        let mut resolved = Vec::new();
        for (_, marker, extras) in &checkpoints {
            let owner = extras["world"]
                .as_str()
                .ok_or("sprint checkpoint needs a world")?;
            let stage = names
                .iter()
                .position(|name| name == owner)
                .and_then(|index| scenes.get(index))
                .ok_or("unknown sprint world")?;
            let mut matrix = if let Some(link) = extras["portal"].as_str() {
                stage
                    .portals
                    .iter()
                    .find(|(name, _)| name == link)
                    .ok_or_else(|| format!("sprint portal {link} missing in {owner}"))?
                    .1
            } else if let Some(gate) = extras["gate"].as_str() {
                stage
                    .gates
                    .iter()
                    .find(|(name, _)| name == gate)
                    .ok_or_else(|| format!("sprint gate {gate} missing in {owner}"))?
                    .1
            } else {
                *marker
            };
            if extras["reverse"].as_bool().unwrap_or(false) {
                for row in &mut matrix {
                    row[2] = -row[2];
                }
            }
            resolved.push((owner, matrix));
        }
        track_entries.push(journey_track(
            &mut out,
            &format!("SPRINT_{index}"),
            &title.to_uppercase(),
            &resolved,
            true,
            names,
            scenes,
        )?);
        gate_count += checkpoints.len();
    }
    out += &format!("static TRACKS: [Track; {}] = [\n", track_entries.len());
    for entry in &track_entries {
        out += &format!("    {entry},\n");
    }
    out += "];\n";
    // Portals: the marker box like a gate's, its +Y the same way through
    // in both worlds.
    out += &format!("static PORTALS: [Portal; {}] = [\n", links.len());
    for ((_, m), (to, exit)) in scene.portals.iter().zip(links) {
        let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
        let through = column(2).map(|v| -v);
        let length = through.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        out += &format!(
            "    Portal {{ opening: Gate {{ center: {}, across: {}, up: {}, through: {}, point: 0 }}, to: &super::{to}::WORLD, exit: {exit} }},\n",
            vector([m[0][3], m[1][3], m[2][3]]),
            vector(column(0)),
            vector(column(1)),
            vector(through.map(|v| v / length)),
        );
    }
    out += "];\n";
    let mover_count = scene.movers.len();
    if mover_count > 0 {
        out += "use super::super::movers::{Collider, Motion, Mover};\n";
    }
    out += &movers(scene)?;
    out += &format!(
        "static FOGS: [super::super::world::Fog; {}] = [\n",
        scene.fogs.len()
    );
    for (m, color) in &scene.fogs {
        let hex = u32::from_str_radix(color.trim_start_matches('#'), 16)
            .map_err(|_| format!("fog color {color:?}: write it #rrggbb"))?;
        let [r, g, b] = [hex >> 16, (hex >> 8) & 0xff, hex & 0xff];
        let rgb565 = (r * 31 / 255) << 11 | (g * 63 / 255) << 5 | (b * 31 / 255);
        let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
        out += &format!(
            "    super::super::world::Fog {{ center: {}, axes: [{}, {}, {}], color: 0x{rgb565:04x} }},\n",
            vector([m[0][3], m[1][3], m[2][3]]),
            vector(column(0)),
            vector(column(1)),
            vector(column(2))
        );
    }
    out += "];\n";
    let far = draw_distance(&grid, &counts);
    // Blender's +Y is glTF's -Z.
    let view = match scene.preview {
        Some(m) => [m[0][3], m[1][3], m[2][3], (-m[2][2]).atan2(-m[0][2])],
        None => vantage(&obstacles, &vantages, name),
    };
    let view_text = format!(
        "[{}, {}, {}, {}]",
        float(view[0]),
        float(view[1]),
        float(view[2]),
        float(view[3])
    );
    out += &format!(
        "pub static WORLD: World = World {{ name: {:?}, size: {}, chunks: &CHUNKS, vertices: &VERTICES, polygons: &POLYGONS, reach: {reach}, ground: 0x{ground:04x}, ceiling: {}, far: {}, spawn: {}, spawn_forward: {}, orbit: {}, view: {}, tracks: &TRACKS, portals: &PORTALS, enclosed: {}, movers: &MOVERS, fogs: &FOGS, sky: 0x{:04x}, clouds: 0x{:04x}, sun: {} }};\n",
        name.to_uppercase().replace('_', " "),
        grid.size,
        float(ceiling),
        float(far as f64),
        vector(spawn_at),
        vector(spawn_forward),
        match scene.orbit {
            Some(m) => {
                let radius = (m[0][0] * m[0][0] + m[1][0] * m[1][0] + m[2][0] * m[2][0]).sqrt();
                format!(
                    "[{}, {}, {}, {}]",
                    float(m[0][3]),
                    float(m[1][3]),
                    float(m[2][3]),
                    float(radius)
                )
            }
            None => "[-25.0, 26.0, 0.0, 28.0]".to_string(),
        },
        view_text,
        scene.enclosed,
        sky_color(scene, "color", 0x8dfb)?,
        sky_color(scene, "clouds", 0xef7d)?,
        scene
            .sky
            .as_ref()
            .and_then(|s| s["sun"].as_bool())
            .unwrap_or(true),
    );
    let quads = packed_polygons.iter().filter(|(v, _)| v[3] != v[2]).count();
    println!(
        "  {} m square, {} polygons ({quads} quads), {} vertices, max {max_chunk_vertices} vertices/chunk, {shared} chunks shared, {} tracks, {gate_count} gates, {added} course bends added, {mover_count} movers, ceiling {ceiling} m, draws {far} m",
        grid.size * 10,
        packed_polygons.len(),
        packed_vertices.len(),
        track_entries.len(),
    );
    Ok(out)
}

/// An RGB565 color from the `Sky` object's property `key`, or `default`.
fn sky_color(scene: &Scene, key: &str, default: u16) -> Result<u16, DynError> {
    let Some(value) = scene.sky.as_ref().and_then(|s| s[key].as_str()) else {
        return Ok(default);
    };
    rgb565(value)
}

/// `#rrggbb` as RGB565.
fn rgb565(value: &str) -> Result<u16, DynError> {
    let hex = u32::from_str_radix(value.trim_start_matches('#'), 16)
        .map_err(|_| format!("color {value:?}: write it #rrggbb"))?;
    let [r, g, b] = [hex >> 16, (hex >> 8) & 0xff, hex & 0xff];
    Ok(((r * 31 / 255) << 11 | (g * 63 / 255) << 5 | (b * 31 / 255)) as u16)
}

// ---- Movers ----

/// The `MOVERS` static and its parts, as `world::Mover`s: vertices in
/// meters from the object's origin (in the object's own frame for a path,
/// so it can face along it; world axes otherwise), paths smoothed into
/// points every 2 m, colliders in the same frame as the vertices.
fn movers(scene: &Scene) -> Result<String, DynError> {
    let float = |v: f64| format!("{:?}", v as f32);
    let vector = |v: [f64; 3]| format!("[{}, {}, {}]", float(v[0]), float(v[1]), float(v[2]));
    let mut out = String::new();
    let mut entries = Vec::new();
    for (k, mover) in scene.movers.iter().enumerate() {
        let name = &mover.name;
        let m = &mover.matrix;
        let origin = [m[0][3], m[1][3], m[2][3]];
        let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
        let unit = |v: [f64; 3]| {
            let length = v.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
            v.map(|x| x / length)
        };
        let motion = mover.extras["motion"].as_str().unwrap_or("");
        let period = mover.extras["period"].as_f64().unwrap_or(8.0);
        let phase = mover.extras["phase"].as_f64().unwrap_or(0.0);
        // Blender's object X, Y, Z are glTF's X, -Z, Y.
        let axis = match mover.extras["axis"].as_str().unwrap_or("z") {
            "x" => unit(column(0)),
            "y" => unit(column(2)).map(|v| -v),
            _ => unit(column(1)),
        };
        // A path mover's frame: the object's rotation, to undo.
        let frame = [unit(column(0)), unit(column(1)), unit(column(2))];
        let local = |p: [f64; 3]| {
            let d = [0, 1, 2].map(|i| p[i] - origin[i]);
            if matches!(motion, "path" | "rail") {
                frame.map(|axis| axis[0] * d[0] + axis[1] * d[1] + axis[2] * d[2])
            } else {
                d
            }
        };
        let markers = |list: &[(String, Matrix)], kind: &str| -> Vec<Matrix> {
            let prefix = format!("{kind} {name} ");
            let mut found: Vec<(&String, Matrix)> = list
                .iter()
                .filter(|(n, _)| n.starts_with(&prefix))
                .map(|(n, m)| (n, *m))
                .collect();
            // A long route has markers 99, 100, ...: lexical ordering
            // would splice it through buildings after marker 10.
            let number = |name: &str| {
                name.rsplit_once(' ')
                    .and_then(|(_, n)| n.parse::<usize>().ok())
                    .unwrap_or(usize::MAX)
            };
            found.sort_by(|a, b| number(a.0).cmp(&number(b.0)).then_with(|| a.0.cmp(b.0)));
            found.into_iter().map(|(_, m)| m).collect()
        };
        let path: Vec<[f64; 3]> = markers(&scene.paths, "Path")
            .iter()
            .map(|m| [m[0][3], m[1][3], m[2][3]])
            .collect();

        // Vertices shared by position, polygons merged into quads.
        let mut points: Vec<[i64; 3]> = Vec::new();
        let mut index: HashMap<[i64; 3], usize> = HashMap::new();
        let mut triangles = Vec::new();
        for (xyz, color) in &mover.triangles {
            let mut corners = [0; 3];
            for (c, slot) in corners.iter_mut().enumerate() {
                let p = [xyz[c * 3], xyz[c * 3 + 1], xyz[c * 3 + 2]];
                *slot = *index.entry(p).or_insert_with(|| {
                    points.push(p);
                    points.len() - 1
                });
            }
            triangles.push((corners, *color));
        }
        if points.len() > 0x100 {
            return Err(
                format!("mover {name:?} has {} vertices; at most 256", points.len()).into(),
            );
        }
        let polygons = merge_quads(&triangles, &points);
        let meters: Vec<[f64; 3]> = points
            .iter()
            .map(|p| local([0, 1, 2].map(|i| p[i] as f64 / UNITS[i])))
            .collect();
        let colliders: Vec<([f64; 3], [[f64; 3]; 3])> = markers(&scene.colliders, "Collider")
            .iter()
            .map(|c| {
                let center = local([c[0][3], c[1][3], c[2][3]]);
                let axes = [0, 1, 2].map(|a| {
                    let v = [c[0][a], c[1][a], c[2][a]];
                    if matches!(motion, "path" | "rail") {
                        frame.map(|f| f[0] * v[0] + f[1] * v[1] + f[2] * v[2])
                    } else {
                        v
                    }
                });
                (center, axes)
            })
            .collect();
        let length = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
        let radius = meters
            .iter()
            .map(|&p| length(p))
            .chain(
                colliders
                    .iter()
                    .map(|(c, axes)| length(*c) + axes.iter().map(|&a| length(a)).sum::<f64>()),
            )
            .fold(0.0, f64::max);
        let motion_source = match motion {
            "path" | "rail" => {
                if path.len() < 3 {
                    return Err(format!(
                        "mover {name:?} follows a path: give it 3 or more Path {name} NN empties"
                    )
                    .into());
                }
                let mut smooth = Vec::new();
                let n = path.len();
                for i in 0..n {
                    let p = [
                        path[(i + n - 1) % n],
                        path[i],
                        path[(i + 1) % n],
                        path[(i + 2) % n],
                    ];
                    let steps = (distance(p[1], p[2]) / 2.0).ceil().max(1.0) as usize;
                    for s in 0..steps {
                        smooth.push(catmull_rom(p, s as f64 / steps as f64));
                    }
                }
                // Include the closing endpoint; runtime binary-searches
                // cumulative distances instead of measuring every segment.
                let mut distance = 0.0f32;
                let points = smooth
                    .iter()
                    .map(|p| p.map(|v| v as f32))
                    .collect::<Vec<_>>();
                out += &format!(
                    "static MOVER_{k}_PATH: [[f32; 4]; {}] = [\n",
                    points.len() + 1
                );
                for (index, point) in points.iter().chain(points.first()).enumerate() {
                    if index != 0 {
                        let before = points[index - 1];
                        distance += (0..3)
                            .map(|axis| (point[axis] - before[axis]).powi(2))
                            .sum::<f32>()
                            .sqrt();
                    }
                    out += &format!(
                        "    [{:?}, {:?}, {:?}, {distance:?}],\n",
                        point[0], point[1], point[2]
                    );
                }
                out += "];\n";
                let variant = if motion == "rail" { "Rail" } else { "Path" };
                format!("Motion::{variant}(&MOVER_{k}_PATH)")
            }
            "slide" => {
                let to = path.first().ok_or_else(|| {
                    format!(
                        "mover {name:?} slides: give it an empty Path {name} 01 where it slides to"
                    )
                })?;
                format!(
                    "Motion::Slide {{ from: {}, to: {} }}",
                    vector(origin),
                    vector(*to)
                )
            }
            "spin" => format!(
                "Motion::Spin {{ origin: {}, axis: {} }}",
                vector(origin),
                vector(axis)
            ),
            "swing" => format!(
                "Motion::Swing {{ origin: {}, axis: {}, amplitude: {} }}",
                vector(origin),
                vector(axis),
                float(
                    mover.extras["amplitude"]
                        .as_f64()
                        .unwrap_or(30.0)
                        .to_radians()
                )
            ),
            other => {
                return Err(format!(
                    "mover {name:?}: motion {other:?}; use path, rail, slide, spin or swing"
                )
                .into());
            }
        };
        out += &format!(
            "static MOVER_{k}_VERTICES: [[f32; 3]; {}] = [\n",
            meters.len()
        );
        for p in &meters {
            out += &format!("    {},\n", vector(*p));
        }
        out += "];\n";
        out += &format!(
            "static MOVER_{k}_POLYGONS: [IndexedPolygon; {}] = [\n",
            polygons.len()
        );
        for ([a, b, c, d], color) in &polygons {
            out += &format!(
                "    IndexedPolygon {{ vertices: [{a}, {b}, {c}, {d}], color: 0x{color:04x} }},\n"
            );
        }
        out += "];\n";
        out += &format!(
            "static MOVER_{k}_COLLIDERS: [Collider; {}] = [\n",
            colliders.len()
        );
        for (center, axes) in &colliders {
            out += &format!(
                "    Collider {{ center: {}, axes: [{}, {}, {}] }},\n",
                vector(*center),
                vector(axes[0]),
                vector(axes[1]),
                vector(axes[2])
            );
        }
        out += "];\n";
        let water = if let Some(color) = mover.extras["water"].as_str() {
            format!("Some(0x{:04x})", rgb565(color)?)
        } else {
            "None".to_string()
        };
        entries.push(format!(
            "Mover {{ vertices: &MOVER_{k}_VERTICES, polygons: &MOVER_{k}_POLYGONS, radius: {}, motion: {motion_source}, period: {}, phase: {}, colliders: &MOVER_{k}_COLLIDERS, water: {water} }}",
            float(radius),
            float(period),
            float(phase)
        ));
    }
    out += &format!(
        "static MOVERS: [super::super::movers::Mover; {}] = [\n",
        entries.len()
    );
    for entry in &entries {
        out += &format!("    {entry},\n");
    }
    out += "];\n";
    Ok(out)
}

// ---- Course line ----

/// How far the drawn course line keeps from geometry and the ground, and
/// its sampling step, meters.
const CLEARANCE: f64 = 1.0;
const SAMPLE: f64 = 0.5;
/// Clearance of the bends found around obstacles: wider, so the curve
/// through them has room to round their corners.
const PLAN: f64 = 2.0;

/// Map triangles in meters, binned by 10 m cell for nearby lookups.
struct Obstacles {
    triangles: Vec<[[f64; 3]; 3]>,
    bins: HashMap<(i64, i64), Vec<usize>>,
    half: f64,
}
impl Obstacles {
    fn new(triangles: &[(bool, Triangle)], size: i64) -> Self {
        let mut out = Self {
            triangles: Vec::new(),
            bins: HashMap::new(),
            half: size as f64 * 5.0,
        };
        for (ground, (xyz, _)) in triangles {
            if *ground {
                continue;
            }
            let t = [0, 3, 6].map(|k| [0, 1, 2].map(|axis| xyz[k + axis] as f64 / UNITS[axis]));
            let index = out.triangles.len();
            out.triangles.push(t);
            let range = |axis: usize| {
                let low = t.iter().map(|p| p[axis]).fold(f64::MAX, f64::min) - PLAN;
                let high = t.iter().map(|p| p[axis]).fold(f64::MIN, f64::max) + PLAN;
                (low / 10.0).floor() as i64..=(high / 10.0).floor() as i64
            };
            for x in range(0) {
                for z in range(2) {
                    out.bins.entry((x, z)).or_default().push(index);
                }
            }
        }
        out
    }

    /// Whether a point is within `CLEARANCE` of geometry or the ground, or
    /// off the map.
    fn blocked(&self, p: [f64; 3]) -> bool {
        self.within(p, CLEARANCE)
    }

    /// Whether a point is within `margin` (at most `PLAN`) of geometry or
    /// the ground, or off the map.
    fn within(&self, p: [f64; 3], margin: f64) -> bool {
        if p[1] < margin || p[0].abs() > self.half || p[2].abs() > self.half {
            return true;
        }
        let cell = ((p[0] / 10.0).floor() as i64, (p[2] / 10.0).floor() as i64);
        self.bins.get(&cell).into_iter().flatten().any(|&k| {
            let q = closest_on_triangle(p, &self.triangles[k]);
            (0..3).map(|axis| (p[axis] - q[axis]).powi(2)).sum::<f64>() < margin * margin
        })
    }
}

impl Obstacles {
    /// Distance along the unit ray from `p` to the first triangle, the
    /// ground or the map's edge, at most `limit`.
    fn ray(&self, p: [f64; 3], d: [f64; 3], limit: f64) -> f64 {
        let mut best = limit;
        if d[1] < 0.0 {
            best = best.min(-p[1] / d[1]);
        }
        for axis in [0, 2] {
            if d[axis] != 0.0 {
                let edge = self.half * d[axis].signum();
                best = best.min(((edge - p[axis]) / d[axis]).max(0.0));
            }
        }
        // The cells the ray passes, in 5 m steps.
        let mut seen = std::collections::HashSet::new();
        let mut t = 0.0;
        while t <= best + 5.0 {
            let cell = (
                ((p[0] + d[0] * t) / 10.0).floor() as i64,
                ((p[2] + d[2] * t) / 10.0).floor() as i64,
            );
            for &k in self.bins.get(&cell).into_iter().flatten() {
                if seen.insert(k)
                    && let Some(hit) = ray_triangle(p, d, &self.triangles[k])
                {
                    best = best.min(hit);
                }
            }
            t += 5.0;
        }
        best
    }
}

/// The menu preview's standpoint: of the candidate points, the one with
/// the roomiest 90 degree view, and the heading (radians from +X toward
/// +Z) it looks along. X, Y, Z, heading. A view is scored by the square
/// roots of its rays' reaches at three pitches, so a chamber open all
/// round beats one long tunnel; points with less than 3 m round them, or
/// anything within 8 m in view, count only when nothing better exists.
fn vantage(obstacles: &Obstacles, candidates: &[[f64; 3]], name: &str) -> [f64; 4] {
    const DIRECTIONS: usize = 24;
    const LIMIT: f64 = 60.0;
    const PITCHES: [f64; 3] = [-0.35, -0.1, 0.25];
    let mut best = (f64::MIN, [0.0; 4]);
    let mut all = Vec::new();
    for p in candidates {
        let reach: Vec<[f64; 3]> = (0..DIRECTIONS)
            .map(|k| {
                let a = k as f64 * std::f64::consts::TAU / DIRECTIONS as f64;
                PITCHES.map(|pitch| {
                    let flat = (1.0 - pitch * pitch).sqrt();
                    obstacles.ray(*p, [a.cos() * flat, pitch, a.sin() * flat], LIMIT)
                })
            })
            .collect();
        let room = reach.iter().map(|r| r[1]).fold(LIMIT, f64::min);
        for k in 0..DIRECTIONS {
            let window: Vec<[f64; 3]> = (-3..=3_i64)
                .map(|o| reach[(k as i64 + o).rem_euclid(DIRECTIONS as i64) as usize])
                .collect();
            let nearest = window.iter().flatten().fold(LIMIT, |a, &b| a.min(b));
            let mut score: f64 = window.iter().flatten().map(|r| r.sqrt()).sum();
            if room < 3.0 {
                score -= 1000.0;
            }
            if nearest < 8.0 {
                score -= 500.0;
            }
            let a = k as f64 * std::f64::consts::TAU / DIRECTIONS as f64;
            all.push((score, [p[0], p[1], p[2], a]));
            if score > best.0 {
                best = (score, [p[0], p[1], p[2], a]);
            }
        }
    }
    // `DRONE_VIEWS=<world>` lists the best few distinct standpoints, for
    // choosing a `Preview` by eye.
    if std::env::var("DRONE_VIEWS").is_ok_and(|w| w == name) {
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut shown: Vec<[f64; 4]> = Vec::new();
        for (score, v) in all {
            if shown
                .iter()
                .all(|s| (0..3).map(|k| (s[k] - v[k]).powi(2)).sum::<f64>() > 400.0)
            {
                println!(
                    "view {name} {score:.0}: {:.1},{:.1},{:.1} heading {:.3}",
                    v[0], v[1], v[2], v[3]
                );
                shown.push(v);
                if shown.len() == 8 {
                    break;
                }
            }
        }
    }
    best.1
}

/// Distance along the unit ray from `p` to triangle `t`, either side
/// (Moller-Trumbore).
fn ray_triangle(p: [f64; 3], d: [f64; 3], t: &[[f64; 3]; 3]) -> Option<f64> {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = sub(p, t[0]);
    let u = dot(s, h) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = dot(e2, q) / det;
    (distance > 0.0).then_some(distance)
}

/// Closest point to `p` on triangle `t` (Ericson, Real-Time Collision
/// Detection, 5.1.5).
fn closest_on_triangle(p: [f64; 3], t: &[[f64; 3]; 3]) -> [f64; 3] {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let along =
        |a: [f64; 3], d: [f64; 3], s: f64| [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s];
    let [a, b, c] = *t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return along(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return along(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    [0, 1, 2].map(|axis| a[axis] + ab[axis] * v + ac[axis] * w)
}

/// Point `u` of the centripetal Catmull-Rom curve from `p1` to `p2`, as
/// the game draws the course (`renderer::catmull_rom`).
fn catmull_rom(p: [[f64; 3]; 4], u: f64) -> [f64; 3] {
    let [p0, p1, p2, p3] = p;
    let knot = |a: [f64; 3], b: [f64; 3]| distance(a, b).sqrt().max(1e-3);
    let t1 = knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let t = t1 + (t2 - t1) * u;
    let mix = |a: [f64; 3], b: [f64; 3], ta: f64, tb: f64| {
        let w = (t - ta) / (tb - ta);
        [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * w)
    };
    let a1 = mix(p0, p1, 0.0, t1);
    let a2 = mix(p1, p2, t1, t2);
    let a3 = mix(p2, p3, t2, t3);
    let b1 = mix(a1, a2, 0.0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

/// The curve's first blocked sample from path point `k` to the next.
fn first_blocked(
    obstacles: &Obstacles,
    path: &[([f64; 3], Option<usize>)],
    k: usize,
) -> Option<[f64; 3]> {
    let n = path.len();
    let p = [k + n - 1, k, k + 1, k + 2].map(|i| path[i % n].0);
    let steps = (distance(p[1], p[2]) / SAMPLE).ceil().max(1.0) as usize;
    (1..=steps)
        .map(|step| catmull_rom(p, step as f64 / steps as f64))
        .find(|&q| obstacles.blocked(q))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (a[axis] - b[axis]).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// Whether the straight line from `a` to `b` keeps `margin` clear.
fn clear_by(obstacles: &Obstacles, a: [f64; 3], b: [f64; 3], margin: f64) -> bool {
    let steps = (distance(a, b) / SAMPLE).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        let t = step as f64 / steps as f64;
        !obstacles.within(
            [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * t),
            margin,
        )
    })
}

fn clear(obstacles: &Obstacles, a: [f64; 3], b: [f64; 3]) -> bool {
    clear_by(obstacles, a, b, CLEARANCE)
}

/// Search grid spacing and how far around a stretch it searches, meters.
const GRID: f64 = 2.0;
const SEARCH: f64 = 40.0;

/// A clear line from `a` to `b` around obstacles, as the points between
/// them: A* over a `GRID` lattice keeping `plan` from geometry (climbing
/// costs double, so it goes around before it goes over), then
/// string-pulled to the fewest points that still see each other. `None`
/// if there is no way within `SEARCH`.
fn detour(
    obstacles: &Obstacles,
    a: [f64; 3],
    b: [f64; 3],
    ceiling: f64,
    plan: f64,
    search: f64,
) -> Option<Vec<[f64; 3]>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    type Node = (i64, i64, i64);
    let at = |(i, j, k): Node| {
        [
            i as f64 * GRID,
            CLEARANCE + j as f64 * GRID,
            k as f64 * GRID,
        ]
    };
    let low = [0, 1, 2].map(|axis| a[axis].min(b[axis]) - search);
    let high = [0, 1, 2].map(|axis| a[axis].max(b[axis]) + search);
    let inside = |p: [f64; 3]| {
        (0..3).all(|axis| p[axis] >= low[axis] && p[axis] <= high[axis])
            && p[1] <= ceiling - CLEARANCE
    };
    let cost = |p: [f64; 3], q: [f64; 3]| {
        let flat = ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
        flat + (p[1] - q[1]).abs() * 2.0
    };
    let mut free: HashMap<Node, bool> = HashMap::new();
    let mut is_free = |node: Node| {
        *free
            .entry(node)
            .or_insert_with(|| !obstacles.within(at(node), plan))
    };
    let near = |p: [f64; 3]| -> Vec<Node> {
        let base = (
            (p[0] / GRID).round() as i64,
            ((p[1] - CLEARANCE) / GRID).round() as i64,
            (p[2] / GRID).round() as i64,
        );
        // Nodes within two steps: a gate low in a valley may have few
        // clear nodes right beside it.
        let mut out = Vec::new();
        for di in -2..=2 {
            for dj in -2..=2 {
                for dk in -2..=2 {
                    out.push((base.0 + di, base.1 + dj, base.2 + dk));
                }
            }
        }
        out
    };
    // Scores in millimeters, for an integer heap.
    let score = |v: f64| (v * 1000.0) as i64;
    let mut best: HashMap<Node, i64> = HashMap::new();
    let mut from: HashMap<Node, Option<Node>> = HashMap::new();
    let mut open = BinaryHeap::new();
    for node in near(a) {
        if is_free(node) && clear(obstacles, a, at(node)) {
            let g = score(cost(a, at(node)));
            best.insert(node, g);
            from.insert(node, None);
            open.push(Reverse((g + score(cost(at(node), b)), g, node)));
        }
    }
    let goals: Vec<Node> = near(b)
        .into_iter()
        .filter(|&n| is_free(n) && clear(obstacles, at(n), b))
        .collect();
    let mut found = None;
    let mut expanded = 0;
    while let Some(Reverse((_, g, node))) = open.pop() {
        if best.get(&node).is_some_and(|&known| known < g) {
            continue;
        }
        if goals.contains(&node) {
            found = Some(node);
            break;
        }
        expanded += 1;
        if expanded > 400_000 {
            break;
        }
        for di in -1..=1 {
            for dj in -1..=1 {
                for dk in -1..=1 {
                    if (di, dj, dk) == (0, 0, 0) {
                        continue;
                    }
                    let next = (node.0 + di, node.1 + dj, node.2 + dk);
                    let (p, q) = (at(node), at(next));
                    if !inside(q) || !is_free(next) {
                        continue;
                    }
                    // Every step can cross a thin floor or wall between
                    // free nodes, including axis-aligned steps.
                    if obstacles.within([0, 1, 2].map(|axis| (p[axis] + q[axis]) / 2.0), plan) {
                        continue;
                    }
                    let g2 = g + score(cost(p, q));
                    if best.get(&next).is_none_or(|&known| g2 < known) {
                        best.insert(next, g2);
                        from.insert(next, Some(node));
                        open.push(Reverse((g2 + score(cost(q, b)), g2, next)));
                    }
                }
            }
        }
    }
    let mut node = found?;
    let mut line = vec![b, at(node)];
    while let Some(Some(previous)) = from.get(&node) {
        node = *previous;
        line.push(at(node));
    }
    line.push(a);
    line.reverse();
    // String pulling: from each kept point, jump to the farthest one it
    // sees.
    // The ends (a and b) need only the curve's clearance.
    let mut kept = Vec::new();
    let mut i = 0;
    while i + 1 < line.len() {
        let margin = |j: usize| {
            if i == 0 || j + 1 == line.len() {
                CLEARANCE
            } else {
                plan
            }
        };
        let j = (i + 1..line.len())
            .rev()
            .find(|&j| clear_by(obstacles, line[i], line[j], margin(j)))
            .unwrap_or(i + 1);
        if j + 1 < line.len() {
            kept.push(line[j]);
        }
        i = j;
    }
    Some(kept)
}

/// Lays the drawn course line clear of geometry by `CLEARANCE`:
/// - a point 4 m before and after each gate, so the line runs straight
///   through it;
/// - around obstacles between points, the bends `detour` finds;
/// - where the curve through the points still cuts a corner, the middle
///   of that straight stretch, until the curve hugs the clear lines.
///
/// Returns how many points it added; a stretch it cannot clear is reported
/// and left.
fn route(
    obstacles: &Obstacles,
    path: &mut Vec<([f64; 3], Option<usize>)>,
    gates: &[Matrix],
    ceiling: f64,
) -> usize {
    let before = path.len();
    let mut lined = Vec::new();
    for &(point, gate) in path.iter() {
        let through = gate.map(|g| {
            let m = &gates[g];
            let t = [m[0][2], m[1][2], m[2][2]].map(|v| -v);
            let l = distance(t, [0.0; 3]).max(1e-9);
            t.map(|v| v / l)
        });
        let offset = |s: f64| through.map(|t| [0, 1, 2].map(|axis| point[axis] + t[axis] * s));
        if let Some(p) = offset(-4.0).filter(|&p| clear(obstacles, p, point)) {
            lined.push((p, None));
        }
        lined.push((point, gate));
        if let Some(p) = offset(4.0).filter(|&p| clear(obstacles, point, p)) {
            lined.push((p, None));
        }
    }
    *path = lined;
    let mut routed = Vec::new();
    for k in 0..path.len() {
        let (a, b) = (path[k].0, path[(k + 1) % path.len()].0);
        routed.push(path[k]);
        if !clear(obstacles, a, b) {
            // Tight spaces, like a garage deck, only fit the curve's margin.
            let found = detour(obstacles, a, b, ceiling, PLAN, SEARCH)
                .or_else(|| detour(obstacles, a, b, ceiling, CLEARANCE, SEARCH));
            match found {
                Some(points) => routed.extend(points.into_iter().map(|p| (p, None))),
                None => println!(
                    "  warning: no clear course line near {:?} m; add Via points there",
                    a.map(|v| v.round())
                ),
            }
        }
    }
    *path = routed;
    let mut k = 0;
    let mut tries = 0;
    while k < path.len() && tries < 5000 {
        if first_blocked(obstacles, path, k).is_none() {
            k += 1;
            continue;
        }
        tries += 1;
        let n = path.len();
        let point = |i: usize| path[i % n].0;
        let middle = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|axis| (a[axis] + b[axis]) / 2.0);
        if distance(point(k), point(k + 1)) >= 2.0 && clear(obstacles, point(k), point(k + 1)) {
            path.insert(k + 1, (middle(point(k), point(k + 1)), None));
        } else if distance(point(k + n - 1), point(k)) >= 1.0
            || distance(point(k + 1), point(k + 2)) >= 1.0
        {
            // A short stretch overshooting a sharp bend: points close in
            // on both sides shorten its curve's tangents.
            let (before, after) = (point(k + n - 1), point(k + 2));
            let (a, b) = (point(k), point(k + 1));
            if distance(b, after) >= 1.0 {
                path.insert((k + 2) % (n + 1), (middle(b, after), None));
            }
            if distance(before, a) >= 1.0 {
                path.insert(k, (middle(before, a), None));
            }
        } else {
            println!(
                "  warning: course line cuts a corner near {:?} m",
                point(k).map(|v| v.round())
            );
            k += 1;
            continue;
        }
        // The new points reshape the stretches before too.
        k = k.saturating_sub(2);
    }
    path.len() - before
}

/// Where the drawn course line crosses a marker's opening: its center,
/// but no higher than `LINE_HEIGHT` over the bottom of an upright opening,
/// so a tall one (a flag's side, a high arch) keeps the line low.
fn line_point(m: &Matrix) -> [f64; 3] {
    let center = [m[0][3], m[1][3], m[2][3]];
    let up = [m[0][1], m[1][1], m[2][1]];
    let half = distance(up, [0.0; 3]);
    if half <= LINE_HEIGHT || up[1].abs() < 0.7 * half {
        return center;
    }
    let drop = (half - LINE_HEIGHT) / half;
    [0, 1, 2].map(|axis| center[axis] - up[axis] * drop)
}

/// A course marker's track and place: `Gate Lagoon 03` is ("Lagoon", 3,
/// 0), `Via Lagoon 03.2` is ("Lagoon", 3, 2); without a track name, the
/// track is "".
fn course_order(name: &str) -> Result<(String, u32, u32), DynError> {
    let bad = || format!("course marker {name}: name it Gate <track> <n> or Via <track> <n>.<k>");
    let split = |rest: &str| -> (String, String) {
        match rest.trim().rsplit_once(' ') {
            Some((track, number)) => (track.trim().to_string(), number.to_string()),
            None => (String::new(), rest.trim().to_string()),
        }
    };
    if let Some(rest) = name.strip_prefix("Gate ") {
        let (track, number) = split(rest);
        return Ok((track, number.parse().map_err(|_| bad())?, 0));
    }
    let (track, place) = split(name.strip_prefix("Via ").ok_or_else(bad)?);
    let (gate, k) = place.split_once('.').ok_or_else(bad)?;
    let k: u32 = k.parse().map_err(|_| bad())?;
    if k == 0 {
        return Err(bad().into());
    }
    Ok((track, gate.parse().map_err(|_| bad())?, k))
}

/// Height of the highest surface under `x`, `z` (meters) no higher than
/// `below`; 0, the ground, if none.
fn surface(triangles: &[(bool, Triangle)], x: f64, z: f64, below: f64) -> f64 {
    let mut best: f64 = 0.0;
    for (ground, (xyz, _)) in triangles {
        if *ground {
            continue;
        }
        let p = [0, 3, 6].map(|k| {
            [
                xyz[k] as f64 / UNITS[0],
                xyz[k + 1] as f64 / UNITS[1],
                xyz[k + 2] as f64 / UNITS[2],
            ]
        });
        // Barycentric weights of (x, z) in the triangle's XZ projection.
        let d =
            (p[1][2] - p[2][2]) * (p[0][0] - p[2][0]) + (p[2][0] - p[1][0]) * (p[0][2] - p[2][2]);
        if d.abs() < 1e-9 {
            continue;
        }
        let a = ((p[1][2] - p[2][2]) * (x - p[2][0]) + (p[2][0] - p[1][0]) * (z - p[2][2])) / d;
        let b = ((p[2][2] - p[0][2]) * (x - p[2][0]) + (p[0][0] - p[2][0]) * (z - p[2][2])) / d;
        let c = 1.0 - a - b;
        if a < 0.0 || b < 0.0 || c < 0.0 {
            continue;
        }
        let y = a * p[0][1] + b * p[1][1] + c * p[2][1];
        if y <= below && y > best {
            best = y;
        }
    }
    best
}

/// Draw distance in meters: the farthest, in 10 m steps from `NEAR_FAR` to
/// `FAR_FAR`, at which no chunk has more than `POLYGON_BUDGET` polygons in
/// the chunks around it within that distance; `NEAR_FAR` at least.
fn draw_distance(grid: &Grid, counts: &[usize]) -> i64 {
    let size = grid.size;
    let most_within = |far: i64| {
        let rings = far / 10;
        let mut most = 0;
        for gx in 0..size {
            for gy in 0..size {
                let mut sum = 0;
                for dx in -rings..=rings {
                    for dy in -rings..=rings {
                        let (x, y) = (gx + dx, gy + dy);
                        if (0..size).contains(&x)
                            && (0..size).contains(&y)
                            && (dx * dx + dy * dy) * 100 <= far * far
                        {
                            sum += counts[(x * size + y) as usize];
                        }
                    }
                }
                most = most.max(sum);
            }
        }
        most
    };
    (NEAR_FAR..=FAR_FAR)
        .step_by(10)
        .take_while(|&far| far == NEAR_FAR || most_within(far) <= POLYGON_BUDGET)
        .last()
        .unwrap_or(NEAR_FAR)
}

/// Export `blend` as glTF with Blender, applying modifiers.
fn export(blend: &Path, glb: &Path) -> Result<(), DynError> {
    let script = format!(
        "import bpy; bpy.ops.export_scene.gltf(filepath={:?}, export_format='GLB', \
         export_vertex_color='ACTIVE', export_normals=False, export_texcoords=False, \
         export_materials='EXPORT', export_apply=True, export_hierarchy_full_collections=True, \
         export_extras=True)",
        glb.to_str().ok_or("non-UTF-8 path")?
    );
    let _ = fs::remove_file(glb);
    let output = Command::new("blender")
        .arg("--background")
        .arg("-noaudio")
        .arg(blend)
        .args(["--python-exit-code", "1", "--python-expr", &script])
        .output()
        .map_err(|e| format!("could not run Blender (is it installed and on PATH?): {e}"))?;
    if !output.status.success() || !glb.exists() {
        eprintln!("{}", String::from_utf8_lossy(&output.stdout));
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(format!("Blender's glTF export of {} failed", blend.display()).into());
    }
    Ok(())
}

/// A world's chunk grid: `size` x `size` chunks centered on the origin.
struct Grid {
    size: i64,
}
impl Grid {
    /// World offset of chunk (0, 0)'s lower corner.
    fn map_origin(&self) -> i64 {
        -self.size * CHUNK / 2
    }

    /// Cuts a triangle too large to store relative to the chunk holding its
    /// center along every third chunk border it crosses: pieces at most
    /// 30 m across always fit, and fewer cuts mean fewer polygons to draw.
    /// The borders are the same for every triangle, so shared edges cut at
    /// the same rounded point from either side and no cracks open.
    fn split_at_chunks(&self, xyz: [i64; 9]) -> Vec<[i64; 9]> {
        if self.local(xyz).is_some() {
            return vec![xyz];
        }
        let mut polygons = vec![vec![
            [xyz[0], xyz[1], xyz[2]],
            [xyz[3], xyz[4], xyz[5]],
            [xyz[6], xyz[7], xyz[8]],
        ]];
        for axis in [0, 2] {
            for k in (3..self.size).step_by(3) {
                let line = self.map_origin() + k * CHUNK;
                polygons = polygons
                    .into_iter()
                    .flat_map(|polygon| cut(&polygon, axis, line))
                    .filter(|polygon| polygon.len() >= 3)
                    .collect();
            }
        }
        let mut out = Vec::new();
        for polygon in polygons {
            for k in 1..polygon.len() - 1 {
                let [a, b, c] = [polygon[0], polygon[k], polygon[k + 1]];
                if a != b && b != c && a != c {
                    out.push([a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]);
                }
            }
        }
        out
    }

    /// The chunk holding a triangle's center, and the triangle relative to
    /// that chunk if it fits the stored i16 coordinates.
    fn local(&self, xyz: [i64; 9]) -> Option<(usize, [i64; 9])> {
        let cell = |axis: usize| {
            let center = (xyz[axis] + xyz[axis + 3] + xyz[axis + 6]).div_euclid(3);
            (center - self.map_origin())
                .div_euclid(CHUNK)
                .clamp(0, self.size - 1)
        };
        let index = (cell(2) * self.size + cell(0)) as usize;
        let (ox, oz) = self.chunk_origin(index);
        let mut local = xyz;
        for corner in 0..3 {
            local[corner * 3] -= ox;
            local[corner * 3 + 2] -= oz;
        }
        local
            .iter()
            .all(|v| i16::try_from(*v).is_ok())
            .then_some((index, local))
    }

    fn chunk_origin(&self, index: usize) -> (i64, i64) {
        let (gx, gy) = (index as i64 / self.size, index as i64 % self.size);
        (
            self.map_origin() + gy * CHUNK + CHUNK / 2,
            self.map_origin() + gx * CHUNK + CHUNK / 2,
        )
    }
}

/// The parts of a convex polygon at or below `line` and at or above it on
/// `axis`; a polygon on one side comes back whole, the other part empty.
fn cut(polygon: &[[i64; 3]], axis: usize, line: i64) -> [Vec<[i64; 3]>; 2] {
    if polygon.iter().all(|p| p[axis] <= line) || polygon.iter().all(|p| p[axis] >= line) {
        return [polygon.to_vec(), Vec::new()];
    }
    let [mut below, mut above] = [Vec::new(), Vec::new()];
    for (k, &p) in polygon.iter().enumerate() {
        let q = polygon[(k + 1) % polygon.len()];
        if p[axis] <= line {
            below.push(p);
        }
        if p[axis] >= line {
            above.push(p);
        }
        if (p[axis] < line && q[axis] > line) || (p[axis] > line && q[axis] < line) {
            // Same endpoint order from either polygon sharing this edge.
            let (a, b) = if p < q { (p, q) } else { (q, p) };
            let t = (line - a[axis]) as f64 / (b[axis] - a[axis]) as f64;
            let mut point = [0; 3];
            for (i, value) in point.iter_mut().enumerate() {
                *value = a[i] + ((b[i] - a[i]) as f64 * t).round() as i64;
            }
            point[axis] = line;
            below.push(point);
            above.push(point);
        }
    }
    [below, above]
}

/// The part of a triangle at or above the ground (y 0), as triangles.
fn above_ground(xyz: [i64; 9]) -> Vec<[i64; 9]> {
    let corners = [0, 3, 6].map(|k| [xyz[k], xyz[k + 1], xyz[k + 2]]);
    if corners.iter().all(|p| p[1] >= 0) {
        return vec![xyz];
    }
    if corners.iter().all(|p| p[1] <= 0) {
        return Vec::new();
    }
    let [_, above] = cut(&corners, 1, 0);
    (1..above.len().saturating_sub(1))
        .map(|k| {
            let [a, b, c] = [above[0], above[k], above[k + 1]];
            [a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]
        })
        .collect()
}

fn meters(xyz: [i64; 9]) -> [f64; 9] {
    let mut out = [0.0; 9];
    for (k, value) in xyz.iter().enumerate() {
        out[k] = *value as f64 / UNITS[k % 3];
    }
    out
}

fn chunk_entry(
    start: usize,
    count: usize,
    vertex_start: usize,
    vertex_count: usize,
    lower: [i64; 3],
    upper: [i64; 3],
) -> String {
    format!(
        "    Chunk {{ start: {start}, count: {count}, vertex_start: {vertex_start}, vertex_count: {vertex_count}, lower: [{}, {}, {}], upper: [{}, {}, {}] }},\n",
        lower[0], lower[1], lower[2], upper[0], upper[1], upper[2]
    )
}

// ---- glTF ----

/// Every triangle in the scene, in world `UNITS`, with whether it belongs
/// to the Ground collection; and the Spawn object's transform.
/// A `Mover <name>` object: its world matrix, triangles in map units, and
/// custom properties (`motion`, `period`, `phase`, `axis`, `amplitude`).
struct MoverMesh {
    name: String,
    matrix: Matrix,
    triangles: Vec<Triangle>,
    extras: Value,
}

struct Scene {
    sprints: Vec<(String, Matrix, Value)>,
    triangles: Vec<(bool, Triangle)>,
    spawn: Option<Matrix>,
    /// Gate markers by name.
    gates: Vec<(String, Matrix)>,
    /// Portal markers by their name after `Portal `.
    portals: Vec<(String, Matrix)>,
    /// An object named `Enclosed`: the world is all inside rock.
    enclosed: bool,
    /// `Mover <name>` meshes, kept out of the map's triangles.
    movers: Vec<MoverMesh>,
    /// `Path <name> NN` and `Collider <name> NN` markers by full name.
    paths: Vec<(String, Matrix)>,
    colliders: Vec<(String, Matrix)>,
    /// `Fog <name>` boxes and their `color` property (`#rrggbb`).
    fogs: Vec<(Matrix, String)>,
    /// An object named `Sky`: its properties `color`, `clouds` (`#rrggbb`)
    /// and `sun` (true or false).
    sky: Option<Value>,
    orbit: Option<Matrix>,
    /// `Preview`: where the menu preview stands and looks (its +Y axis).
    preview: Option<Matrix>,
}

fn read_glb(data: &[u8]) -> Result<Scene, DynError> {
    let word = |at: usize| -> Result<usize, DynError> {
        let bytes = data.get(at..at + 4).ok_or("truncated glb")?;
        Ok(u32::from_le_bytes(bytes.try_into()?) as usize)
    };
    if data.get(..4) != Some(b"glTF") {
        return Err("not a glb file".into());
    }
    let json_len = word(12)?;
    let json: Value = serde_json::from_slice(data.get(20..20 + json_len).ok_or("truncated glb")?)?;
    let bin_at = 20 + json_len;
    let bin = data
        .get(bin_at + 8..bin_at + 8 + word(bin_at)?)
        .ok_or("truncated glb")?;
    let gltf = Gltf { json: &json, bin };
    let mut out = Scene {
        triangles: Vec::new(),
        spawn: None,
        gates: Vec::new(),
        portals: Vec::new(),
        enclosed: false,
        movers: Vec::new(),
        sprints: Vec::new(),
        paths: Vec::new(),
        colliders: Vec::new(),
        fogs: Vec::new(),
        sky: None,
        orbit: None,
        preview: None,
    };
    let scene = &json["scenes"][json["scene"].as_u64().unwrap_or(0) as usize];
    for root in scene["nodes"].as_array().into_iter().flatten() {
        gltf.visit(index(root)?, IDENTITY, false, &mut out)?;
    }
    Ok(out)
}

type Matrix = [[f64; 4]; 4];
const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn index(value: &Value) -> Result<usize, DynError> {
    Ok(value.as_u64().ok_or("bad glTF index")? as usize)
}

fn floats(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect()
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 4];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

/// A node's local transform; glTF stores matrices column-major.
fn node_matrix(node: &Value) -> Matrix {
    let m = floats(&node["matrix"]);
    if m.len() == 16 {
        let mut out = [[0.0; 4]; 4];
        for (k, value) in m.iter().enumerate() {
            out[k % 4][k / 4] = *value;
        }
        return out;
    }
    let t = floats(&node["translation"]);
    let r = floats(&node["rotation"]);
    let s = floats(&node["scale"]);
    let [tx, ty, tz] = if t.len() == 3 {
        [t[0], t[1], t[2]]
    } else {
        [0.0; 3]
    };
    let [x, y, z, w] = if r.len() == 4 {
        [r[0], r[1], r[2], r[3]]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let [sx, sy, sz] = if s.len() == 3 {
        [s[0], s[1], s[2]]
    } else {
        [1.0; 3]
    };
    [
        [
            (1.0 - 2.0 * (y * y + z * z)) * sx,
            2.0 * (x * y - z * w) * sy,
            2.0 * (x * z + y * w) * sz,
            tx,
        ],
        [
            2.0 * (x * y + z * w) * sx,
            (1.0 - 2.0 * (x * x + z * z)) * sy,
            2.0 * (y * z - x * w) * sz,
            ty,
        ],
        [
            2.0 * (x * z - y * w) * sx,
            2.0 * (y * z + x * w) * sy,
            (1.0 - 2.0 * (x * x + y * y)) * sz,
            tz,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

struct Gltf<'a> {
    json: &'a Value,
    bin: &'a [u8],
}
impl Gltf<'_> {
    fn visit(
        &self,
        node_index: usize,
        parent: Matrix,
        ground: bool,
        out: &mut Scene,
    ) -> Result<(), DynError> {
        let node = &self.json["nodes"][node_index];
        let name = node["name"].as_str().unwrap_or("");
        // Collections export as nodes named after them.
        let ground = ground || name == "Ground";
        let matrix = multiply(&parent, &node_matrix(node));
        if name == "Spawn" {
            out.spawn = Some(matrix);
        }
        if name == "Orbit" {
            out.orbit = Some(matrix);
        }
        if name == "Preview" {
            out.preview = Some(matrix);
        }
        if name == "Enclosed" {
            out.enclosed = true;
        }
        if name.starts_with("Sprint ") {
            out.sprints
                .push((name.to_string(), matrix, node["extras"].clone()));
        }
        if name == "Sky" {
            out.sky = Some(node["extras"].clone());
        }
        if (name.starts_with("Gate ") || name.starts_with("Via ")) && node.get("mesh").is_none() {
            out.gates.push((name.to_string(), matrix));
        }
        if let Some(portal) = name.strip_prefix("Portal ")
            && node.get("mesh").is_none()
        {
            out.portals.push((portal.trim().to_string(), matrix));
        }
        if node.get("mesh").is_none() {
            if name.starts_with("Path ") {
                out.paths.push((name.to_string(), matrix));
            }
            if name.starts_with("Collider ") {
                out.colliders.push((name.to_string(), matrix));
            }
            if name.starts_with("Fog ") {
                let color = node["extras"]["color"].as_str().unwrap_or("#ffffff");
                out.fogs.push((matrix, color.to_string()));
            }
        }
        if let Some(mesh) = node["mesh"].as_u64() {
            let start = out.triangles.len();
            self.mesh(
                name,
                &self.json["meshes"][mesh as usize],
                &matrix,
                ground,
                out,
            )?;
            if let Some(mover) = name.strip_prefix("Mover ") {
                let triangles = out
                    .triangles
                    .split_off(start)
                    .into_iter()
                    .map(|(_, t)| t)
                    .collect();
                out.movers.push(MoverMesh {
                    name: mover.trim().to_string(),
                    matrix,
                    triangles,
                    extras: node["extras"].clone(),
                });
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            self.visit(index(child)?, matrix, ground, out)?;
        }
        Ok(())
    }

    fn mesh(
        &self,
        name: &str,
        mesh: &Value,
        matrix: &Matrix,
        ground: bool,
        out: &mut Scene,
    ) -> Result<(), DynError> {
        for primitive in mesh["primitives"].as_array().into_iter().flatten() {
            if primitive["mode"].as_u64().unwrap_or(4) != 4 {
                continue; // points or lines
            }
            let attributes = &primitive["attributes"];
            let two_sided = primitive["material"].as_u64().is_some_and(|material| {
                self.json["materials"][material as usize]["doubleSided"]
                    .as_bool()
                    .unwrap_or(false)
            });
            let positions = self.accessor(index(&attributes["POSITION"])?)?;
            let colors = match attributes.get("COLOR_0") {
                Some(color) => self.accessor(index(color)?)?,
                None => {
                    return Err(
                        format!("object {name} has no color attribute; vertex paint it").into(),
                    );
                }
            };
            let indices: Vec<usize> = match primitive.get("indices") {
                Some(accessor) => self
                    .accessor(index(accessor)?)?
                    .iter()
                    .map(|v| v[0] as usize)
                    .collect(),
                None => (0..positions.len()).collect(),
            };
            for corners in indices.as_chunks::<3>().0 {
                let mut xyz = [0; 9];
                let mut srgb = [0.0; 3];
                for (corner, &vertex) in corners.iter().enumerate() {
                    let p = positions.get(vertex).ok_or("glTF index out of range")?;
                    for (axis, row) in matrix.iter().take(3).enumerate() {
                        let world = row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3];
                        xyz[corner * 3 + axis] = (world * UNITS[axis]).round() as i64;
                    }
                    let c = colors.get(vertex).ok_or("glTF index out of range")?;
                    for channel in 0..3 {
                        srgb[channel] += to_srgb(c[channel]) / 3.0;
                    }
                }
                let channel = |value: f64, max: f64| (value.clamp(0.0, 1.0) * max).round() as u16;
                let color = channel(srgb[0], 31.0) << 11
                    | channel(srgb[1], 63.0) << 5
                    | channel(srgb[2], 31.0);
                out.triangles.push((ground, (xyz, color)));
                if two_sided {
                    let [a, b, c] = [0, 3, 6].map(|k| [xyz[k], xyz[k + 1], xyz[k + 2]]);
                    let reversed = [a, c, b].concat().try_into().unwrap_or(xyz);
                    out.triangles.push((ground, (reversed, color)));
                }
            }
        }
        Ok(())
    }

    /// An accessor's elements as floats, normalized integers scaled to 0..1.
    fn accessor(&self, accessor_index: usize) -> Result<Vec<Vec<f64>>, DynError> {
        let accessor = &self.json["accessors"][accessor_index];
        let view = &self.json["bufferViews"][index(&accessor["bufferView"])?];
        let width = match accessor["type"].as_str() {
            Some("SCALAR") => 1,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            other => return Err(format!("unsupported glTF accessor type {other:?}").into()),
        };
        let (size, scale) = match accessor["componentType"].as_u64() {
            Some(5121) => (1, 255.0),
            Some(5123) => (2, 65535.0),
            Some(5125) => (4, 1.0),
            Some(5126) => (4, 1.0),
            other => return Err(format!("unsupported glTF component type {other:?}").into()),
        };
        let float = accessor["componentType"].as_u64() == Some(5126);
        let normalized = accessor["normalized"].as_bool().unwrap_or(false);
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = view["byteStride"]
            .as_u64()
            .map_or(size * width, |s| s as usize);
        let count = accessor["count"].as_u64().unwrap_or(0) as usize;
        let mut out = Vec::with_capacity(count);
        for element in 0..count {
            let mut values = Vec::with_capacity(width);
            for component in 0..width {
                let at = start + element * stride + component * size;
                let bytes = self
                    .bin
                    .get(at..at + size)
                    .ok_or("glTF accessor out of range")?;
                let value = match (size, float) {
                    (1, _) => f64::from(bytes[0]),
                    (2, _) => f64::from(u16::from_le_bytes([bytes[0], bytes[1]])),
                    (_, true) => f64::from(f32::from_le_bytes(bytes.try_into()?)),
                    _ => f64::from(u32::from_le_bytes(bytes.try_into()?)),
                };
                values.push(if normalized { value / scale } else { value });
            }
            out.push(values);
        }
        Ok(out)
    }
}

/// glTF vertex colors are linear; colors are chosen and stored as sRGB.
fn to_srgb(linear: f64) -> f64 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

/// Pair triangles sharing an edge into one quad when exactly coplanar,
/// same color and strictly convex. The quad covers exactly the same surface;
/// the renderer then walks each scanline once instead of twice. Triangles
/// repeat their last vertex: vertices[3] == vertices[2].
fn merge_quads(triangles: &[([usize; 3], u16)], points: &[[i64; 3]]) -> Vec<([usize; 4], u16)> {
    let point = |k: usize| points[k].map(i128::from);
    let sub = |a: [i128; 3], b: [i128; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [i128; 3], b: [i128; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [i128; 3], b: [i128; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let distinct = |v: &[usize; 3]| v[0] != v[1] && v[1] != v[2] && v[0] != v[2];
    let mut paired: Vec<Option<usize>> = vec![None; triangles.len()];
    let mut quads: Vec<Option<[usize; 4]>> = vec![None; triangles.len()];
    for (i, &(a, color)) in triangles.iter().enumerate() {
        if paired[i].is_some() {
            continue;
        }
        for (j, &(b, other_color)) in triangles.iter().enumerate().skip(i + 1) {
            if paired[j].is_some() || color != other_color || !distinct(&a) || !distinct(&b) {
                continue;
            }
            let shared: Vec<usize> = a.iter().copied().filter(|v| b.contains(v)).collect();
            if shared.len() != 2 {
                continue;
            }
            // Rotate a so its shared edge is (r1, r2); insert b's opposite vertex.
            let Some(r) = (0..3)
                .map(|turn| [a[turn], a[(turn + 1) % 3], a[(turn + 2) % 3]])
                .find(|r| shared.contains(&r[1]) && shared.contains(&r[2]))
            else {
                continue;
            };
            let Some(&opposite) = b.iter().find(|v| !shared.contains(v)) else {
                continue;
            };
            let quad = [r[0], r[1], opposite, r[2]];
            let [p0, p1, p2, p3] = quad.map(point);
            let normal = cross(sub(p1, p0), sub(p3, p0));
            if dot(normal, sub(p2, p0)) != 0 {
                continue;
            }
            // Strict convexity: every corner turns the same way around normal.
            let q = [p0, p1, p2, p3];
            let turns = [0, 1, 2, 3].map(|k| {
                dot(
                    normal,
                    cross(
                        sub(q[(k + 1) % 4], q[k]),
                        sub(q[(k + 2) % 4], q[(k + 1) % 4]),
                    ),
                )
            });
            if !(turns.iter().all(|&t| t > 0) || turns.iter().all(|&t| t < 0)) {
                continue;
            }
            paired[i] = Some(j);
            paired[j] = Some(i);
            quads[i] = Some(quad);
            break;
        }
    }
    triangles
        .iter()
        .enumerate()
        .filter(|&(k, _)| paired[k].is_none_or(|other| other > k))
        .map(|(k, &(v, color))| (quads[k].unwrap_or([v[0], v[1], v[2], v[2]]), color))
        .collect()
}
