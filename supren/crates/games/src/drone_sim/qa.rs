/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Checks over the generated journey worlds, run on demand:
//! `cargo test -p supren-games --release journey_qa -- --ignored --nocapture`.
//! Flies a search from each world's spawn through its free space to every
//! portal, and in enclosed worlds looks around from the space it reached
//! for sky showing through a hole.
extern crate std;
use super::collide;
use super::physics::Drone;
use super::renderer::{Camera, HEIGHT, SHOW_SKY, SKY_COLOR, Scratch, WIDTH};
use super::world::World;
use super::worlds;
use std::collections::VecDeque;
use std::vec::Vec;
use std::{println, vec};

/// Search grid spacing, meters.
const STEP: f32 = 3.0;

/// Moving from `from` to `to` touches nothing.
fn clear(world: &World, from: [f32; 3], to: [f32; 3]) -> bool {
    let mut moved = to;
    collide::resolve(world, from, &mut moved, &mut [0.0; 3]);
    moved == to
}

struct Grid {
    origin: [f32; 3],
    size: [usize; 3],
}
impl Grid {
    fn new(world: &World) -> Self {
        let half = world.half() - 1.0;
        // Off every geometry grid (4, 5, 6.25, 10 m), so steps never run
        // exactly along a shared edge.
        let origin = [-half + 0.37, 0.83, -half + 0.61];
        let size = [
            (2.0 * half / STEP) as usize + 1,
            ((world.ceiling - 1.6) / STEP) as usize + 1,
            (2.0 * half / STEP) as usize + 1,
        ];
        Self { origin, size }
    }
    fn point(&self, [i, j, k]: [usize; 3]) -> [f32; 3] {
        [
            self.origin[0] + i as f32 * STEP,
            self.origin[1] + j as f32 * STEP,
            self.origin[2] + k as f32 * STEP,
        ]
    }
    fn index(&self, [i, j, k]: [usize; 3]) -> usize {
        (i * self.size[1] + j) * self.size[2] + k
    }
    fn nearest(&self, p: [f32; 3]) -> [usize; 3] {
        [0, 1, 2].map(|a| {
            (((p[a] - self.origin[a]) / STEP).round().max(0.0) as usize).min(self.size[a] - 1)
        })
    }
}

/// Grid points reachable from the spawn.
fn reach(world: &World) -> (Grid, Vec<[usize; 3]>) {
    let grid = Grid::new(world);
    let mut seen = vec![false; grid.size.iter().product()];
    let mut parent: std::collections::HashMap<[usize; 3], [usize; 3]> = std::collections::HashMap::new();
    let spawn = Drone::spawn(world).position;
    let mut start = grid.nearest([spawn[0], spawn[1] + 1.0, spawn[2]]);
    while grid.point(start)[1] < spawn[1] + 1.0 {
        start[1] += 1;
    }
    let mut queue = VecDeque::from([start]);
    seen[grid.index(start)] = true;
    let mut out = Vec::new();
    while let Some(node) = queue.pop_front() {
        out.push(node);
        let p = grid.point(node);
        for (axis, delta) in [(0, -1i32), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)] {
            let mut next = node;
            let value = node[axis] as i32 + delta;
            if value < 0 || value as usize >= grid.size[axis] {
                continue;
            }
            next[axis] = value as usize;
            let index = grid.index(next);
            if seen[index] || !clear(world, p, grid.point(next)) {
                continue;
            }
            seen[index] = true;
            parent.insert(next, node);
            queue.push_back(next);
        }
    }
    if let Ok(t) = std::env::var("JOURNEY_TRACE") {
        let target: Vec<f32> = t.split(',').map(|v| v.parse().unwrap()).collect();
        let mut node = grid.nearest([target[0], target[1], target[2]]);
        if seen[grid.index(node)] {
            let mut path = Vec::new();
            while let Some(&p) = parent.get(&node) {
                path.push(grid.point(node));
                node = p;
            }
            for p in path.iter().rev() {
                println!("    path {p:?}");
            }
        }
    }
    (grid, out)
}

/// Sky pixels in a view from `position` along `forward`.
fn sky_seen(world: &World, scratch: &mut Scratch, rows: &mut [[[u8; 2]; WIDTH]], position: [f32; 3], forward: [f32; 3]) -> usize {
    let norm = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        a.map(|v| v / l)
    };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let helper = if forward[1].abs() > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let right = norm(cross(forward, helper));
    let up = cross(right, forward);
    scratch.prepare(Camera { position, basis: [right, up, forward], focal: 120.0 }, world, 0.0, None);
    scratch.draw(rows, 0);
    let sky = SKY_COLOR.to_be_bytes();
    rows.iter().flatten().filter(|&&pixel| pixel == sky).count()
}

#[test]
#[ignore]
fn journey_qa() {
    SHOW_SKY.store(true, core::sync::atomic::Ordering::Relaxed);
    let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
    let mut rows = vec![[[0u8; 2]; WIDTH]; HEIGHT];
    let only = std::env::var("JOURNEY_WORLD").ok();
    for world in worlds::ALL.iter().filter(|w| w.name.starts_with("JOURNEY")) {
        if only.as_deref().is_some_and(|name| name != world.name) {
            continue;
        }
        let (grid, reached) = reach(world);
        let near = |target: [f32; 3]| {
            reached.iter().any(|&node| {
                let p = grid.point(node);
                (0..3).all(|a| (p[a] - target[a]).abs() <= STEP * 1.5)
            })
        };
        let mut problems = 0;
        for track in world.tracks {
            for (n, gate) in track.gates.iter().enumerate() {
                if !near(gate.center) {
                    println!("  {}: {} gate {} at {:?} unreachable", world.name, track.name, n + 1, gate.center);
                    problems += 1;
                }
            }
        }
        for portal in world.portals {
            if !near(portal.opening.center) {
                println!("  {}: portal to {} at {:?} unreachable", world.name, portal.to.name, portal.opening.center);
                problems += 1;
            }
        }
        if world.enclosed {
            // Outside the rock nothing is overhead: the search got out.
            let stride = (reached.len() / 400).max(1);
            let mut escapes = 0;
            for &node in reached.iter().step_by(stride) {
                let p = grid.point(node);
                if crossings(world, p, [p[0], world.ceiling + 50.0, p[2]]).is_empty() {
                    if escapes < 3 {
                        println!("  {}: outside the rock at {p:?}", world.name);
                    }
                    escapes += 1;
                }
            }
            problems += escapes;
            if escapes > 0 {
                // The first point outside, in search order (by distance), is
                // at the hole.
                let outside = |node: [usize; 3]| {
                    let p = grid.point(node);
                    crossings(world, p, [p[0], world.ceiling + 50.0, p[2]]).is_empty()
                };
                let coarse = reached.iter().position(|&n| outside(n)).unwrap_or(0);
                let first = reached[coarse.saturating_sub(0)];
                println!("  {}: first outside at {:?}", world.name, grid.point(first));
            }
        }
        if world.enclosed {
            let stride = (reached.len() / std::env::var("JOURNEY_VIEWS").ok().and_then(|v| v.parse().ok()).unwrap_or(120)).max(1);
            for &node in reached.iter().step_by(stride) {
                let p = grid.point(node);
                if world.fogs.iter().any(|fog| fog.contains(p)) {
                    continue;
                }
                // Right against a surface the near plane cuts it open.
                let crowded = [[1.5, 0.0, 0.0], [-1.5, 0.0, 0.0], [0.0, 1.5, 0.0], [0.0, -1.5, 0.0], [0.0, 0.0, 1.5], [0.0, 0.0, -1.5]]
                    .iter()
                    .any(|d| !clear(world, p, [p[0] + d[0], p[1] + d[1], p[2] + d[2]]));
                if crowded {
                    continue;
                }
                for forward in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
                    let sky = sky_seen(world, &mut scratch, &mut rows, p, forward);
                    if sky > std::env::var("JOURNEY_SKY").ok().and_then(|v| v.parse().ok()).unwrap_or(1500) {
                        println!("  {}: {sky} sky pixels from {p:?} looking {forward:?}", world.name);
                        problems += 1;
                        break;
                    }
                }
            }
        }
        println!("{}: {} m3 reachable, {problems} problems", world.name, reached.len() as f32 * STEP * STEP * STEP);
    }
}

/// Every map triangle the segment from `a` to `b` passes through.
fn crossings(world: &World, a: [f32; 3], b: [f32; 3]) -> Vec<[[f32; 3]; 3]> {
    use super::world::UNITS;
    let mut hits = Vec::new();
    let size = world.size as i32;
    for gx in 0..size {
        for gy in 0..size {
            let Some(chunk) = world.chunk(gx, gy) else { continue };
            let (x, z) = world.origin(gx, gy);
            for polygon in world.polygons.iter().skip(chunk.start).take(chunk.count) {
                let corner = |k: usize| {
                    let v = world.vertices[chunk.vertex_start + usize::from(polygon.vertices[k])];
                    [v[0] as f32 / UNITS[0] + x, v[1] as f32 / UNITS[1], v[2] as f32 / UNITS[2] + z]
                };
                let quad = polygon.vertices[3] != polygon.vertices[2];
                let tris: &[[usize; 3]] = if quad { &[[0, 1, 2], [0, 2, 3]] } else { &[[0, 1, 2]] };
                for t in tris {
                    let [p, q, r] = t.map(corner);
                    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
                    let cross = |u: [f32; 3], v: [f32; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
                    let n = cross(sub(q, p), sub(r, p));
                    let (da, db) = (dot(sub(a, p), n), dot(sub(b, p), n));
                    if da * db > 0.0 || da == db {
                        continue;
                    }
                    let t = da / (da - db);
                    let h = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
                    let slack = 1e-3 * dot(n, n).sqrt();
                    let inside = [(p, q), (q, r), (r, p)].iter().all(|&(u, v)| dot(cross(sub(v, u), sub(h, u)), n) >= -slack * dot(sub(v, u), sub(v, u)).sqrt());
                    if inside {
                        hits.push([p, q, r]);
                    }
                }
            }
        }
    }
    hits
}

#[test]
#[ignore]
fn journey_trace_check() {
    let world = worlds::find(&std::env::var("JOURNEY_WORLD").unwrap()).unwrap();
    let path: Vec<[f32; 3]> = std::env::var("JOURNEY_PATH")
        .unwrap()
        .split(';')
        .map(|p| {
            let v: Vec<f32> = p.split(',').map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    for pair in path.windows(2) {
        let hits = crossings(world, pair[0], pair[1]);
        println!("{:?} -> {:?}: clear {} crosses {:?}", pair[0], pair[1], clear(world, pair[0], pair[1]), hits);
    }
}

/// Polygons and spans from every 10 m at four heights, eight headings.
#[test]
#[ignore]
fn journey_budget() {
    let only = std::env::var("JOURNEY_WORLD").ok();
    for world in worlds::ALL.iter().filter(|w| w.name.starts_with("JOURNEY") && only.as_deref().is_none_or(|n| n == w.name)) {
        let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
        let half = world.half() - 10.0;
        let (mut worst, mut at, mut dropped, mut spans) = (0, (0.0, 0.0, 0.0), 0, 0u32);
        let mut rows = std::vec![[[0u8; 2]; WIDTH]; HEIGHT];
        let mut x = -half;
        let mut n = 0;
        while x <= half {
            let mut z = -half;
            while z <= half {
                for y in [3.0f32, 12.0, 40.0, 100.0] {
                    if y > world.ceiling { continue; }
                    for h in 0..8 {
                        let a = h as f32 * core::f32::consts::TAU / 8.0;
                        let (s, c) = (a.sin(), a.cos());
                        let cam = Camera { position: [x, y, z], basis: [[c, 0.0, -s], [0.0, 1.0, 0.0], [-s, 0.0, -c]], focal: 120.0 };
                        scratch.prepare(cam, world, 3.0, None);
                        dropped += scratch.stats.dropped;
                        if scratch.polygon_count() > worst { worst = scratch.polygon_count(); at = (x, y, z); }
                        n += 1;
                        if n % 7 == 0 { scratch.draw(&mut rows, 0); spans = spans.max(scratch.stats.spans); }
                    }
                }
                z += 10.0;
            }
            x += 10.0;
        }
        std::println!("{} worst {worst} at {at:?} dropped {dropped} max spans {spans}", world.name);
    }
}
