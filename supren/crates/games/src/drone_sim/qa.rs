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

#[test]
fn race_field_selection_uses_matching_preview_and_physical_course() {
    let _serial = super::parallel::test_support::SERIAL.lock().unwrap();
    use super::{DroneSim, Mode, Page, choices, race_field};
    use crate::plugin::{GameData, GamePlugin, SessionContext};
    let data = GameData::<DroneSim>::default();
    let mut session = DroneSim::new_session(SessionContext { now_ms: 0, seed: 0 }, &data);
    let place = choices(Mode::Race)
        .position(|world| race_field::is_field(world))
        .unwrap();
    for index in 0..race_field::WORLD.tracks.len() {
        session.page = Page::PickTrack(Mode::Race, place);
        session.track_nav.sel = index;
        let (preview, track) = session.preview_scene().unwrap();
        assert!(core::ptr::eq(
            track.unwrap(),
            &race_field::WORLD.tracks[index]
        ));
        session.start(Mode::Race, &race_field::WORLD, index);
        assert!(core::ptr::eq(session.world, preview));
        assert!(core::ptr::eq(session.home_scene(), preview));
        assert_eq!(session.drone.position[0], track.unwrap().start[0]);
        session.start(Mode::Fly, &race_field::WORLD, index);
        assert!(core::ptr::eq(session.world, preview));
        assert_eq!(session.drone.position[0], track.unwrap().start[0]);
        session.page = Page::PickTrack(Mode::Race, place);
        session.frame = 180;
        session.prepare_draw();
        let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        session.draw_raw(
            crate::plugin::StripBuf {
                rows: &mut rows,
                window_y0: 0,
                display_w: WIDTH as i32,
                display_h: HEIGHT as i32,
                back_idx: 0,
            },
            &data,
        );
        if let Ok(dir) = std::env::var("DRONE_PREVIEW_DIR") {
            std::fs::write(
                std::format!("{dir}/RACE-FIELD-{index}.raw"),
                crate::plugin::test_rows::pixels(&rows)
                    .flatten()
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
}

#[test]
fn flying_the_journey_picks_a_course_and_starts_on_it() {
    let _serial = super::parallel::test_support::SERIAL.lock().unwrap();
    use super::{DroneSim, Mode, Page, choices, tracks};
    use crate::plugin::{GameData, GamePlugin, SessionContext};
    let data = GameData::<DroneSim>::default();
    let mut session = DroneSim::new_session(SessionContext { now_ms: 0, seed: 0 }, &data);
    let confirm = crate::GameControls {
        center: crate::input::ButtonAction::Pressed,
        ..Default::default()
    };
    let place = choices(Mode::Fly)
        .position(|world| world.name.starts_with("JOURNEY "))
        .unwrap();
    session.page = Page::Pick(Mode::Fly);
    session.pick_nav.sel = place;
    session.input_pick(&confirm, Mode::Fly);
    assert!(session.page == Page::PickTrack(Mode::Fly, place));
    let journey = choices(Mode::Fly).nth(place).unwrap();
    for (index, (stage, _, track)) in tracks(journey).enumerate() {
        session.page = Page::PickTrack(Mode::Fly, place);
        session.track_nav.sel = index;
        session.input_pick_track(&confirm, Mode::Fly, place);
        assert!(session.page == Page::Fly, "{}", track.name);
        assert!(core::ptr::eq(session.home, stage));
        let start = track.start;
        let d = (0..3)
            .map(|k| (session.drone.position[k] - start[k]).powi(2))
            .sum::<f32>();
        assert!(d < 4.0, "{} starts {d} m^2 from its start", track.name);
    }
}

#[test]
fn preview_navigation_timing_and_strip_rendering() {
    let _serial = super::parallel::test_support::SERIAL.lock().unwrap();
    use super::{DroneSim, Mode, Page, choices, tracks};
    use crate::plugin::{GameData, GamePlugin, SessionContext, StripBuf};
    let mut data = GameData::<DroneSim>::default();
    let mut session = DroneSim::new_session(SessionContext { now_ms: 0, seed: 0 }, &data);
    assert!(session.scratch.is_some());
    let original_position = session.drone.position;
    let original_key = session.visual_key(0);
    session.tick(34, &mut data);
    assert_eq!(session.visual_key(34), original_key);
    session.tick(67, &mut data);
    assert_ne!(session.visual_key(67), original_key);
    assert_eq!(session.drone.position, original_position);
    assert!(session.stats().is_none());

    let journey = choices(Mode::Race)
        .position(|world| world.name == "JOURNEY CITY")
        .unwrap();
    let journey_world = choices(Mode::Race).nth(journey).unwrap();
    let cave = tracks(journey_world)
        .position(|(world, _, track)| world.name == "JOURNEY CAVES" && track.gate_worlds.is_empty())
        .unwrap();
    let city = choices(Mode::Fly)
        .position(|world| world.name == "CITY")
        .unwrap();
    let garage = choices(Mode::Fly)
        .position(|world| world.name == "GARAGE")
        .unwrap();
    for (label, page, selection) in [
        ("TITLE", Page::Menu, 0),
        ("CITY", Page::Pick(Mode::Fly), city),
        ("GARAGE", Page::Pick(Mode::Fly), garage),
        ("JOURNEY-CAVES", Page::PickTrack(Mode::Race, journey), cave),
        ("SETTINGS", Page::Settings, 0),
        ("PAUSED", Page::Paused(Mode::Fly), 0),
    ] {
        session.page = page;
        session.pick_nav.sel = selection;
        session.track_nav.sel = selection;
        session.frame = 180;
        if label == "PAUSED" {
            session.world = worlds::find("CITY").unwrap();
            let (camera, _) = super::preview::camera(6000, session.world, None);
            session.drone.position = camera.position;
            [session.drone.right, session.drone.up, session.drone.forward] = camera.basis;
            session.options.camera_tilt_degrees = 0;
        }
        session.prepare_draw();
        if label == "JOURNEY-CAVES" {
            assert_eq!(session.preview_scene().unwrap().0.name, "JOURNEY CAVES");
        }
        let mut full = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let mut strips = full.clone();
        session.draw_raw(
            StripBuf {
                rows: &mut full,
                window_y0: 0,
                display_w: WIDTH as i32,
                display_h: HEIGHT as i32,
                back_idx: 0,
            },
            &data,
        );
        for (index, rows) in strips.chunks_mut(7).enumerate() {
            session.draw_raw(
                StripBuf {
                    rows,
                    window_y0: (index * 7) as i32,
                    display_w: WIDTH as i32,
                    display_h: HEIGHT as i32,
                    back_idx: 0,
                },
                &data,
            );
        }
        assert!(full == strips, "{label} strip seams");
        if let Ok(dir) = std::env::var("DRONE_PREVIEW_DIR") {
            std::fs::write(
                std::format!("{dir}/UI-{label}.raw"),
                full.iter().flatten().flatten().copied().collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
    session.page = Page::Bench(session.frame);
    assert!(session.stats().is_some());
    assert!(session.preview_scene().is_none());
    session.page = Page::Settings;
    assert!(session.rendering_world());
}

#[test]
fn pause_preserves_flight_clock_checkpoint_and_settings_return() {
    let _serial = super::parallel::test_support::SERIAL.lock().unwrap();
    use super::{DroneSim, Mode, Page, menu};
    use crate::input::{ButtonAction, GameControls, Sticks};
    use crate::plugin::{GameData, GamePlugin, SessionContext};
    let mut data = GameData::<DroneSim>::default();
    let mut session = DroneSim::new_session(SessionContext { now_ms: 0, seed: 0 }, &data);
    let world = worlds::find("CITY").unwrap();
    session.start(Mode::Race, world, 0);
    let gate = &session.track().unwrap().gates[0];
    session.drone.position = [0, 1, 2].map(|i| gate.center[i] - 0.5 * gate.through[i]);
    session.drone.velocity = gate.through.map(|v| v * 30.0);
    session.tick(34, &mut data);
    assert_eq!(session.race.next, 1);
    assert_eq!(session.respawn.position, session.drone.position);
    assert_eq!(session.respawn.velocity, [0.0; 3]);
    session.drone.position[1] += 10.0;
    session.set_sticks(Sticks {
        throttle: 0.4,
        ..Sticks::default()
    });
    session.tick(1000, &mut data);
    session.race.lap_start = Some(0.25);
    session.race.best = Some(12.0);
    session.remember_respawn();
    let position = session.drone.position;
    let velocity = session.drone.velocity;
    let spin = session.drone.spin;
    let rates = session.drone.angular_rates;
    let race = session.race;
    let clock = session.clock();
    let elapsed = race.elapsed(session.now());
    session.handle_input(
        &GameControls {
            start: ButtonAction::Pressed,
            now_ms: 1000,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.is_frozen());
    let key = session.visual_key(1000);
    session.tick(20_000, &mut data);
    assert_eq!(session.visual_key(20_000), key);
    assert_eq!(session.drone.position, position);
    assert_eq!(session.drone.velocity, velocity);
    assert_eq!(session.drone.spin, spin);
    assert_eq!(session.drone.angular_rates, rates);
    assert_eq!(session.race, race);
    assert_eq!(session.clock(), clock);
    assert_eq!(session.race.elapsed(session.now()), elapsed);

    session.pause_nav.sel = menu::PAUSE_SETTINGS;
    session.handle_input(
        &GameControls {
            center: ButtonAction::Pressed,
            now_ms: 20_000,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.page == Page::Settings && session.is_frozen());
    session.tick(40_000, &mut data);
    session.handle_input(
        &GameControls {
            back: ButtonAction::Pressed,
            now_ms: 40_000,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.page == Page::Paused(Mode::Race));
    assert_eq!(session.pause_nav.sel, menu::PAUSE_SETTINGS);
    assert_eq!(session.clock(), clock);
    session.handle_input(
        &GameControls {
            start: ButtonAction::Pressed,
            now_ms: 60_000,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.page == Page::Race && !session.is_frozen());
    assert_eq!(session.frame, 1800);
    assert_eq!(session.drone.velocity, velocity);
    session.tick(60_034, &mut data);
    assert!((session.race.elapsed(session.now()) - elapsed - 1.0 / 30.0).abs() < 0.0001);

    session.handle_input(
        &GameControls {
            back: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    session.pause_nav.sel = menu::PAUSE_RESPAWN;
    session.handle_input(
        &GameControls {
            center: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    assert_eq!(session.drone.position, position);
    assert_eq!(session.drone.velocity, [0.0; 3]);
    assert_eq!(session.race.lap_start, race.lap_start);

    session.handle_input(
        &GameControls {
            start: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    session.pause_nav.sel = menu::PAUSE_RESTART;
    session.handle_input(
        &GameControls {
            center: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.page == Page::Race);
    assert_eq!(session.race.lap_start, None);
    assert_eq!(session.race.next, 0);
    assert_eq!(session.race.best, Some(12.0));
    assert_eq!(session.clock(), 0.0);
    assert_eq!(session.drone.position, session.race_start().position);

    session.handle_input(
        &GameControls {
            start: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    session.pause_nav.sel = menu::PAUSE_COUNT - 1;
    session.handle_input(
        &GameControls {
            center: ButtonAction::Pressed,
            now_ms: 60_034,
            ..GameControls::default()
        },
        &mut data,
    );
    assert!(session.page == Page::Menu);
}

/// Search grid spacing, meters.
const STEP: f32 = 3.0;

/// Moving from `from` to `to` touches nothing.
fn clear(world: &World, from: [f32; 3], to: [f32; 3]) -> bool {
    let mut moved = to;
    collide::resolve(world, from, &mut moved, &mut [0.0; 3]);
    // Chunk-relative subtraction/addition can change an arbitrary path
    // sample by a few ulps even when no surface touched it.
    (0..3).all(|axis| (moved[axis] - to[axis]).abs() < 1e-4)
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
    let mut parent: std::collections::HashMap<[usize; 3], [usize; 3]> =
        std::collections::HashMap::new();
    let spawn = Drone::spawn(world, super::collide::RADIUS).position;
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
fn sky_seen(
    world: &World,
    scratch: &mut Scratch,
    rows: &mut [[[u8; 3]; (WIDTH) / 2]],
    position: [f32; 3],
    forward: [f32; 3],
) -> usize {
    let norm = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        a.map(|v| v / l)
    };
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let helper = if forward[1].abs() > 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = norm(cross(forward, helper));
    let up = cross(right, forward);
    scratch.prepare(
        Camera {
            position,
            basis: [right, up, forward],
            focal: 120.0,
        },
        world,
        0.0,
        None,
    );
    scratch.draw(rows, 0);
    let sky = SKY_COLOR.to_be_bytes();
    crate::plugin::test_rows::pixels(&rows)
        .filter(|&pixel| pixel == sky)
        .count()
}

#[test]
fn journey_race_starts_and_vertical_vent_are_clear() {
    let caves = worlds::find("JOURNEY CAVES").unwrap();
    for track in caves.tracks {
        let start = Drone::race_start(caves, track, collide::RADIUS).position;
        assert!(
            clear(caves, start, start),
            "{} starts in scenery",
            track.name
        );
        let gate = &track.gates[0];
        let approach = [0, 1, 2].map(|axis| gate.center[axis] - gate.through[axis]);
        assert!(clear(caves, [start[0], gate.center[1], start[2]], approach));
    }
    for (name, other) in [
        ("JOURNEY SMOKE", "JOURNEY VOLCANO"),
        ("JOURNEY VOLCANO", "JOURNEY SMOKE"),
        ("JOURNEY SMOKE", "JOURNEY SKYLANDS"),
        ("JOURNEY SKYLANDS", "JOURNEY SMOKE"),
    ] {
        let world = worlds::find(name).unwrap();
        let gate = &world
            .portals
            .iter()
            .find(|portal| portal.to.name == other)
            .unwrap()
            .opening;
        assert_eq!(gate.through[1].abs(), 1.0);
        for across in [-1., 0., 1.] {
            for up in [-1., 0., 1.] {
                let center = [0, 1, 2].map(|axis| {
                    gate.center[axis] + gate.across[axis] * across + gate.up[axis] * up
                });
                let from = [0, 1, 2].map(|axis| center[axis] - gate.through[axis] * 4.);
                let to = [0, 1, 2].map(|axis| center[axis] + gate.through[axis] * 4.);
                assert!(clear(world, from, to), "{name} vent blocks descent");
                assert!(clear(world, to, from), "{name} vent blocks ascent");
            }
        }
    }
}

#[test]
fn outdoor_transition_openings_clear_full_flight_corridors() {
    for (name, other) in [
        ("JOURNEY CANYON", "JOURNEY FALLS"),
        ("JOURNEY FALLS", "JOURNEY CANYON"),
        ("JOURNEY FALLS", "JOURNEY SKYLANDS"),
        ("JOURNEY SKYLANDS", "JOURNEY FALLS"),
        ("JOURNEY SKYLANDS", "JOURNEY SMOKE"),
        ("JOURNEY SMOKE", "JOURNEY SKYLANDS"),
        ("JOURNEY SMOKE", "JOURNEY VOLCANO"),
        ("JOURNEY VOLCANO", "JOURNEY SMOKE"),
    ] {
        let world = worlds::find(name).unwrap();
        let gate = &world
            .portals
            .iter()
            .find(|p| p.to.name == other)
            .unwrap()
            .opening;
        for across in [-0.85, 0., 0.85] {
            for up in [-0.85, 0., 0.85] {
                let center = [0, 1, 2].map(|axis| {
                    gate.center[axis] + gate.across[axis] * across + gate.up[axis] * up
                });
                let from = [0, 1, 2].map(|axis| center[axis] - gate.through[axis] * 6.);
                let to = [0, 1, 2].map(|axis| center[axis] + gate.through[axis] * 6.);
                assert!(
                    clear(world, from, to),
                    "{name} to {other}: blocked entrance at {center:?}"
                );
                assert!(
                    clear(world, to, from),
                    "{name} to {other}: blocked exit at {center:?}"
                );
            }
        }
    }
}

#[test]
#[ignore]
fn journey_qa() {
    SHOW_SKY.store(true, core::sync::atomic::Ordering::Relaxed);
    let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
    let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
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
                if track
                    .gate_worlds
                    .get(n)
                    .is_none_or(|owner| core::ptr::eq(*owner, *world))
                    && !near(gate.center)
                {
                    println!(
                        "  {}: {} gate {} at {:?} unreachable",
                        world.name,
                        track.name,
                        n + 1,
                        gate.center
                    );
                    problems += 1;
                }
            }
        }
        for portal in world.portals {
            if !near(portal.opening.center) {
                println!(
                    "  {}: portal to {} at {:?} unreachable",
                    world.name, portal.to.name, portal.opening.center
                );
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
            let stride = (reached.len()
                / std::env::var("JOURNEY_VIEWS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(120))
            .max(1);
            for &node in reached.iter().step_by(stride) {
                let p = grid.point(node);
                if world.fogs.iter().any(|fog| fog.contains(p)) {
                    continue;
                }
                // Right against a surface the near plane cuts it open.
                let crowded = [
                    [1.5, 0.0, 0.0],
                    [-1.5, 0.0, 0.0],
                    [0.0, 1.5, 0.0],
                    [0.0, -1.5, 0.0],
                    [0.0, 0.0, 1.5],
                    [0.0, 0.0, -1.5],
                ]
                .iter()
                .any(|d| !clear(world, p, [p[0] + d[0], p[1] + d[1], p[2] + d[2]]));
                if crowded {
                    continue;
                }
                for forward in [
                    [1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, -1.0],
                    [0.0, 1.0, 0.0],
                    [0.0, -1.0, 0.0],
                ] {
                    let sky = sky_seen(world, &mut scratch, &mut rows, p, forward);
                    if sky
                        > std::env::var("JOURNEY_SKY")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1500)
                    {
                        println!(
                            "  {}: {sky} sky pixels from {p:?} looking {forward:?}",
                            world.name
                        );
                        problems += 1;
                        break;
                    }
                }
            }
        }
        println!(
            "{}: {} m3 reachable, {problems} problems",
            world.name,
            reached.len() as f32 * STEP * STEP * STEP
        );
        assert_eq!(problems, 0, "{} has layout problems", world.name);
    }
}

/// Every map triangle the segment from `a` to `b` passes through.
fn crossings(world: &World, a: [f32; 3], b: [f32; 3]) -> Vec<[[f32; 3]; 3]> {
    use super::world::UNITS;
    let mut hits = Vec::new();
    let size = world.size as i32;
    for gx in 0..size {
        for gy in 0..size {
            let Some(chunk) = world.chunk(gx, gy) else {
                continue;
            };
            let (x, z) = world.origin(gx, gy);
            for polygon in world.polygons.iter().skip(chunk.start).take(chunk.count) {
                let corner = |k: usize| {
                    let v = world.vertices[chunk.vertex_start + usize::from(polygon.vertices[k])];
                    [
                        v[0] as f32 / UNITS[0] + x,
                        v[1] as f32 / UNITS[1],
                        v[2] as f32 / UNITS[2] + z,
                    ]
                };
                let quad = polygon.vertices[3] != polygon.vertices[2];
                let tris: &[[usize; 3]] = if quad {
                    &[[0, 1, 2], [0, 2, 3]]
                } else {
                    &[[0, 1, 2]]
                };
                for t in tris {
                    let [p, q, r] = t.map(corner);
                    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
                    let cross = |u: [f32; 3], v: [f32; 3]| {
                        [
                            u[1] * v[2] - u[2] * v[1],
                            u[2] * v[0] - u[0] * v[2],
                            u[0] * v[1] - u[1] * v[0],
                        ]
                    };
                    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
                    let n = cross(sub(q, p), sub(r, p));
                    let (da, db) = (dot(sub(a, p), n), dot(sub(b, p), n));
                    if da * db > 0.0 || da == db {
                        continue;
                    }
                    let t = da / (da - db);
                    let h = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
                    let slack = 1e-3 * dot(n, n).sqrt();
                    let inside = [(p, q), (q, r), (r, p)].iter().all(|&(u, v)| {
                        dot(cross(sub(v, u), sub(h, u)), n)
                            >= -slack * dot(sub(v, u), sub(v, u)).sqrt()
                    });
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
        println!(
            "{:?} -> {:?}: clear {} crosses {:?}",
            pair[0],
            pair[1],
            clear(world, pair[0], pair[1]),
            hits
        );
    }
}

/// Polygons and spans from every 10 m at four heights, eight headings.
#[test]
#[ignore]
fn journey_budget() {
    let only = std::env::var("JOURNEY_WORLD").ok();
    for world in worlds::ALL
        .iter()
        .filter(|w| w.name.starts_with("JOURNEY") && only.as_deref().is_none_or(|n| n == w.name))
    {
        let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
        let half = world.half() - 10.0;
        let (mut worst, mut at, mut dropped, mut spans) = (0, (0.0, 0.0, 0.0), 0, 0u32);
        let mut rows = std::vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
        let mut x = -half;
        let mut n = 0;
        while x <= half {
            let mut z = -half;
            while z <= half {
                for y in [3.0f32, 12.0, 40.0, 100.0] {
                    if y > world.ceiling {
                        continue;
                    }
                    for h in 0..8 {
                        let a = h as f32 * core::f32::consts::TAU / 8.0;
                        let (s, c) = (a.sin(), a.cos());
                        let cam = Camera {
                            position: [x, y, z],
                            basis: [[c, 0.0, -s], [0.0, 1.0, 0.0], [-s, 0.0, -c]],
                            focal: 120.0,
                        };
                        scratch.prepare(cam, world, 3.0, None);
                        dropped += scratch.stats.dropped;
                        if scratch.polygon_count() > worst {
                            worst = scratch.polygon_count();
                            at = (x, y, z);
                        }
                        n += 1;
                        if n % 7 == 0 {
                            scratch.draw(&mut rows, 0);
                            spans = spans.max(scratch.stats.spans);
                        }
                    }
                }
                z += 10.0;
            }
            x += 10.0;
        }
        std::println!(
            "{} worst {worst} at {at:?} dropped {dropped} max spans {spans}",
            world.name
        );
    }
}

#[test]
fn journey_sprint_checkpoints_are_reachable_in_their_assigned_worlds() {
    let mut count = 0;
    for home in worlds::ALL {
        for track in home.tracks.iter().filter(|track| track.sprint) {
            count += 1;
            assert!(core::ptr::eq(track.gate_worlds[0], home));
        }
    }
    assert_eq!(count, 4);
    // Search each stage once, even when several courses or a hub detour
    // contain multiple checkpoints in it.
    for world in worlds::ALL
        .iter()
        .copied()
        .filter(|world| world.name.starts_with("JOURNEY "))
    {
        let (grid, reached) = reach(world);
        for home in worlds::ALL {
            for track in home.tracks.iter().filter(|track| track.sprint) {
                for (_, gate) in track
                    .gate_worlds
                    .iter()
                    .zip(track.gates)
                    .filter(|(owner, _)| core::ptr::eq(**owner, world))
                {
                    let from = [0, 1, 2].map(|axis| gate.center[axis] - gate.through[axis]);
                    let to = [0, 1, 2].map(|axis| gate.center[axis] + gate.through[axis]);
                    assert!(
                        clear(world, from, to),
                        "{} {} checkpoint is blocked at {:?}",
                        world.name,
                        track.name,
                        gate.center
                    );
                    assert!(
                        reached.iter().any(|&node| {
                            let point = grid.point(node);
                            (0..3).all(|axis| (point[axis] - gate.center[axis]).abs() < STEP * 1.5)
                        }),
                        "{} checkpoint in {} is unreachable",
                        track.name,
                        world.name
                    );
                }
            }
        }
    }
}

#[test]
fn reservoir_lifts_low_drones_only_inside_its_regions() {
    let world = worlds::find("JOURNEY CANYON").unwrap();
    let water = world
        .movers
        .iter()
        .find(|mover| mover.water.is_some())
        .unwrap();
    for clock in 0..60 {
        for x in [40., 62., 104., 160.] {
            for z in [18., 48., 96.] {
                let mut position = [x, 0.3, z];
                let before = position;
                assert!(water.push(
                    clock as f32,
                    1. / 120.,
                    collide::RADIUS,
                    &mut position,
                    &mut [0.; 3]
                ));
                assert!(
                    position[1] > before[1],
                    "water pushed a low drone downward at {clock}"
                );
                assert!((position[0] - before[0]).abs() < 0.001);
                assert!((position[2] - before[2]).abs() < 0.001);
                assert!(
                    water.water_depth(clock as f32, position).unwrap() <= -collide::RADIUS + 0.001
                );
            }
        }
    }
}

#[test]
fn downstream_water_stays_level_and_tile_seams_never_push_sideways() {
    let world = worlds::find("JOURNEY CANYON").unwrap();
    let river = world
        .movers
        .iter()
        .find(|m| m.water.is_some() && m.period == 1.)
        .unwrap();
    for clock in [0., 6., 16., 30., 36., 59.] {
        for point in [
            [-12., 0.3, 180.],
            [-150., 0.3, -18.],
            [40., 0.3, -160.],
            [32., 0.3, -160.],
            [88., 0.3, -160.],
            [176., 0.3, -160.],
        ] {
            assert!((river.water_depth(clock, point).unwrap() - 0.7).abs() < 0.001);
            let mut moved = point;
            let mut velocity = [0.; 3];
            assert!(river.push(clock, 1. / 120., collide::RADIUS, &mut moved, &mut velocity));
            assert!((moved[1] - 1.3).abs() < 0.001);
            assert_eq!(moved[0], point[0]);
            assert_eq!(moved[2], point[2]);
        }
    }
    assert!(river.water_depth(6., [62., 5., 18.]).is_none());
}

#[test]
fn city_crossing_trains_remain_in_place_between_worlds() {
    for (source, destination) in [
        ("JOURNEY CITY", "JOURNEY SUBWAY"),
        ("JOURNEY CITY NIGHT", "JOURNEY FREIGHT"),
    ] {
        let world = worlds::find(source).unwrap();
        let portal = world
            .portals
            .iter()
            .find(|portal| portal.to.name == destination)
            .unwrap();
        assert!(
            portal
                .opening
                .through
                .iter()
                .any(|axis| axis.abs() > 0.9999)
        );
        let train = world
            .movers
            .iter()
            .find(|mover| mover.period == 42.)
            .unwrap();
        let counterpart = portal
            .to
            .movers
            .iter()
            .find(|mover| mover.period == 42.)
            .unwrap();
        assert_eq!(train.colliders.len(), 2);
        for step in 0..85 {
            let clock = step as f32 * 0.5;
            let pose = train.pose(clock);
            let other = counterpart.pose(clock);
            let carried = portal.carry_point(pose.position);
            assert!((0..3).all(|axis| (carried[axis] - other.position[axis]).abs() < 0.0001));
            for vertex in train.vertices {
                let carried = portal.carry_point(pose.point(*vertex));
                assert!(
                    counterpart.vertices.iter().any(|vertex| {
                        let matching = other.point(*vertex);
                        (0..3).all(|axis| (carried[axis] - matching[axis]).abs() < 0.0002)
                    }),
                    "{source} train changes shape at its crossing"
                );
            }
            for (stage, vehicle) in [(world, train), (portal.to, counterpart)] {
                let pose = vehicle.pose(clock);
                for collider in vehicle.colliders {
                    for a in [-0.7, 0., 0.7] {
                        for c in [-0.8, 0., 0.8] {
                            let local = [0, 1, 2].map(|axis| {
                                collider.center[axis]
                                    + a * collider.axes[0][axis]
                                    + c * collider.axes[2][axis]
                            });
                            let point = pose.point(local);
                            assert!(
                                clear(stage, point, point),
                                "{} train clips scenery at {clock}: {point:?}",
                                stage.name
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Car body samples throughout a full trip, including tunnel mouths and
/// graded viaducts. Existing reachability tests cannot catch moving trains
/// clipping scenery.
#[test]
fn journey_rail_cars_clear_scenery() {
    use super::movers::Motion;
    let mut checked = 0;
    let mut blocked = Vec::new();
    for world in worlds::ALL {
        for mover in world.movers {
            if !matches!(mover.motion, Motion::Rail(_)) {
                continue;
            }
            for n in 0..600 {
                let clock = mover.period.abs() * n as f32 / 600.0;
                let pose = mover.pose(clock);
                for collider in mover.colliders {
                    for a in [-0.95, 0.0, 0.95] {
                        for c in [-0.95, 0.0, 0.95] {
                            let local = [0, 1, 2].map(|k| {
                                collider.center[k]
                                    + a * collider.axes[0][k]
                                    + c * collider.axes[2][k]
                            });
                            let point = pose.point(local);
                            if !clear(world, point, point) && blocked.len() < 12 {
                                blocked.push((world.name, clock, point));
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no generated rail cars checked");
    assert!(
        blocked.is_empty(),
        "rail cars hit static scenery: {blocked:?}"
    );
}

#[test]
fn journey_freight_siding_clears_metro_piers() {
    for name in ["JOURNEY CITY", "JOURNEY CITY NIGHT"] {
        let world = worlds::find(name).unwrap();
        for x in [-59., -58., -57., -56., -55., -54., -53.] {
            for y in [7.7, 10., 15.] {
                for z in [-53., -54., -55.] {
                    let point = [x, y, z];
                    assert!(
                        clear(world, point, point),
                        "{name}: metro pier blocks freight siding at {point:?}"
                    );
                }
            }
        }
    }
}

/// Check the new routes themselves, beyond existing race gates/portals.
#[test]
fn journey_new_branches_are_reachable() {
    let targets: &[(&str, &[[f32; 3]])] = &[
        ("JOURNEY CITY", &[[0., 2., 78.], [0., 9., -120.]]),
        ("JOURNEY CITY NIGHT", &[[0., 2., 78.], [0., 9., -120.]]),
        ("JOURNEY SUBWAY", &[[-2., 3., 20.], [-26., 16., -52.]]),
        ("JOURNEY SEAM", &[[-34., 15., -50.]]),
        ("JOURNEY MINE", &[[-42., 35., -30.], [-34., 19., -58.]]),
        ("JOURNEY LAVATUBE", &[[70., 28., 90.]]),
    ];
    for &(name, targets) in targets {
        let world = worlds::find(name).expect("journey map");
        let (grid, reached) = reach(world);
        for &target in targets {
            assert!(
                reached.iter().any(|&node| {
                    let p = grid.point(node);
                    (0..3).all(|a| (p[a] - target[a]).abs() <= STEP * 1.5)
                }),
                "{name}: new branch at {target:?} is unreachable"
            );
        }
    }
    let world = worlds::find("JOURNEY FREIGHT").expect("freight map");
    let (grid, reached) = reach(world);
    for i in 0..5 {
        for j in 0..5 {
            let target = [-40. + i as f32 * 20., 3., 48. - j as f32 * 24.];
            assert!(
                reached.iter().any(|&node| {
                    let p = grid.point(node);
                    (0..3).all(|a| (p[a] - target[a]).abs() <= STEP * 1.5)
                }),
                "freight bay {i},{j} is unreachable"
            );
        }
    }
}

#[test]
fn canyon_reservoir_reveals_the_survey_cave() {
    use super::movers::Motion;
    let world = worlds::find("JOURNEY CANYON").unwrap();
    let water = world
        .movers
        .iter()
        .find(|m| {
            m.water.is_some()
                && matches!(
                    m.motion,
                    Motion::Slide {
                        from: [0.0, 0.0, 0.0],
                        to: [0.0, 10.0, 0.0]
                    }
                )
        })
        .expect("reservoir");
    let gate = world
        .movers
        .iter()
        .find(|m| {
            matches!(m.motion,
        Motion::Slide { from, to } if (to[1]-from[1]-13.).abs()<0.01)
        })
        .expect("sluice");
    let level = |t| water.pose(t).position[1] + 1.;
    assert!(level(0.) > 9. && gate.pose(0.).position[1] < 0.01);
    assert!((level(6.) - 11.).abs() < 0.01);
    assert!((level(36.) - 1.).abs() < 0.01);
    assert!(gate.pose(30.).position[1] > 12. && level(30.) < 3.);
    let open_seconds = (0..60).filter(|&n| level(n as f32) < 2.7).count();
    assert!(
        open_seconds >= 14,
        "{open_seconds} seconds of full doorway clearance"
    );
    let mouth = [79.8, 4., 24.];
    assert!(!water.push(
        36.,
        1. / 120.,
        collide::RADIUS,
        &mut mouth.clone(),
        &mut [0.; 3]
    ));
    assert!(water.push(
        0.,
        1. / 120.,
        collide::RADIUS,
        &mut mouth.clone(),
        &mut [0.; 3]
    ));
    for point in [[-12., 5., 180.], [-150., 5., -18.], [40., 5., -160.]] {
        for clock in [6., 36.] {
            assert!(
                !water.push(
                    clock,
                    1. / 120.,
                    collide::RADIUS,
                    &mut point.clone(),
                    &mut [0.; 3]
                ),
                "reservoir floods river outside dam at {point:?}"
            );
        }
    }
    assert!(
        !water.push(
            6.,
            1. / 120.,
            collide::RADIUS,
            &mut [156., 14., 88.],
            &mut [0.; 3]
        ),
        "upper survey chamber is not a dry refuge"
    );
    let (grid, reached) = reach(world);
    for target in [
        [92., 5., 24.],
        [120., 5., 24.],
        [146., 6., 36.],
        [116., 5., -4.],
        [148., 14., 74.],
        [156., 14., 88.],
    ] {
        assert!(
            reached.iter().any(|&node| {
                let p = grid.point(node);
                (0..3).all(|a| (p[a] - target[a]).abs() < STEP * 1.5)
            }),
            "survey cave path is not reachable at {target:?}"
        );
    }
}

#[test]
fn journey_picker_and_expedition_cover_every_stage() {
    use super::{Mode, choices, pick_name, tracks};
    for mode in [Mode::Fly, Mode::Race, Mode::Records, Mode::Bench] {
        assert_eq!(
            choices(mode)
                .filter(|world| pick_name(world) == "JOURNEY")
                .count(),
            1
        );
    }
    let home = worlds::find("JOURNEY CITY").unwrap();
    let races = tracks(home).collect::<Vec<_>>();
    assert_eq!(races[0].2.name, "GRAND JOURNEY");
    let expedition = races[0].2;
    assert!(expedition.sprint);
    for stage in worlds::ALL
        .iter()
        .filter(|world| world.name.starts_with("JOURNEY "))
    {
        assert!(
            expedition
                .gate_worlds
                .iter()
                .any(|world| core::ptr::eq(*world, *stage)),
            "expedition misses {}",
            stage.name
        );
        assert!(
            stage
                .tracks
                .iter()
                .any(|track| track.gate_worlds.is_empty()),
            "no local race in {}",
            stage.name
        );
    }
    let names = races
        .iter()
        .filter(|(_, _, track)| !track.gate_worlds.is_empty())
        .map(|(_, _, track)| track.name)
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "GRAND JOURNEY",
            "SKY TO FIRE",
            "FIRE TO SKY",
            "RIVER RUN",
            "ASH DIVE",
            "COMMUTER CHASE"
        ]
    );
    let expected = worlds::ALL
        .iter()
        .filter(|world| world.name.starts_with("JOURNEY "))
        .map(|world| world.tracks.len())
        .sum::<usize>();
    assert_eq!(races.len(), expected, "Journey picker omitted a course");
    // Every change of world follows a real portal checkpoint.
    for index in 0..expedition.gates.len() - 1 {
        let world = expedition.gate_worlds[index];
        let next = expedition.gate_worlds[index + 1];
        if !core::ptr::eq(world, next) {
            assert!(
                world
                    .portals
                    .iter()
                    .any(|portal| core::ptr::eq(portal.to, next)
                        && portal.opening.center == expedition.gates[index].center)
            );
        }
    }
}

#[test]
fn journey_legs_use_partial_local_courses() {
    for home in worlds::ALL {
        for track in home
            .tracks
            .iter()
            .filter(|track| matches!(track.name, "GRAND JOURNEY" | "SKY TO FIRE" | "FIRE TO SKY"))
        {
            let mut start = 0;
            while start < track.gates.len() {
                let owner = track.gate_worlds[start];
                let mut end = start + 1;
                while end < track.gates.len() && core::ptr::eq(owner, track.gate_worlds[end]) {
                    end += 1;
                }
                let frames = track.gates[start..end]
                    .iter()
                    .filter(|gate| {
                        !owner
                            .portals
                            .iter()
                            .any(|p| p.opening.center == gate.center)
                    })
                    .count();
                let local = owner
                    .tracks
                    .iter()
                    .find(|t| t.gate_worlds.is_empty())
                    .unwrap();
                assert!(
                    frames >= 2 && frames < local.gates.len(),
                    "{} forces a full lap or skips racing in {}: {frames}/{}",
                    track.name,
                    owner.name,
                    local.gates.len()
                );
                start = end;
            }
        }
    }
}

#[test]
fn journey_approaches_cross_shared_frames_in_course_direction() {
    for home in worlds::ALL {
        for track in home
            .tracks
            .iter()
            .filter(|track| !track.gate_worlds.is_empty())
        {
            let mut shared = 0;
            for (index, (gate, owner)) in track.gates.iter().zip(track.gate_worlds).enumerate() {
                let path = track.approach(index);
                assert!(path.len() >= 2, "{} missing approach {index}", track.name);
                let portal = owner
                    .portals
                    .iter()
                    .any(|portal| portal.opening.center == gate.center);
                if !portal {
                    assert!(
                        super::race::crossing(gate, path[path.len() - 2], *path.last().unwrap())
                            .is_some(),
                        "{} approach {index} crosses its frame backwards",
                        track.name
                    );
                    shared += usize::from(
                        owner
                            .tracks
                            .iter()
                            .filter(|local| local.gate_worlds.is_empty())
                            .flat_map(|local| local.gates)
                            .any(|frame| {
                                frame.center == gate.center
                                    && frame.across == gate.across
                                    && frame.up == gate.up
                            }),
                    );
                }
            }
            assert!(
                shared >= track.gates.len() / 2,
                "{} does not reuse enough frames",
                track.name
            );
        }
    }
}

#[test]
fn every_journey_local_gate_has_clear_space() {
    for world in worlds::ALL
        .iter()
        .filter(|world| world.name.starts_with("JOURNEY "))
    {
        let (grid, reached) = reach(world);
        for track in world
            .tracks
            .iter()
            .filter(|track| track.gate_worlds.is_empty())
        {
            for gate in track.gates {
                let from = [0, 1, 2].map(|axis| gate.center[axis] - gate.through[axis]);
                let to = [0, 1, 2].map(|axis| gate.center[axis] + gate.through[axis]);
                assert!(
                    clear(world, from, to),
                    "{} {} blocked gate {:?}",
                    world.name,
                    track.name,
                    gate.center
                );
                assert!(
                    reached.iter().any(|&node| {
                        let point = grid.point(node);
                        (0..3).all(|axis| (point[axis] - gate.center[axis]).abs() < STEP * 1.5)
                    }),
                    "{} {} has an unreachable gate {:?}",
                    world.name,
                    track.name,
                    gate.center
                );
            }
        }
    }
}

#[test]
fn survey_climb_has_no_step_faces_or_final_ledge() {
    let world = worlds::find("JOURNEY CANYON").unwrap();
    let point = |z: f32| [146., 3. + 9. * ((z - 44.) / 28.).min(1.) + 0.65, z];
    for n in 0..64 {
        let from = point(44. + n as f32 * 0.5);
        let to = point(44. + (n + 1) as f32 * 0.5);
        assert!(
            clear(world, from, to),
            "survey ramp blocks ascent at {to:?}"
        );
        assert!(
            clear(world, to, from),
            "survey ramp blocks descent at {from:?}"
        );
    }
}

#[test]
fn subway_and_freight_climbs_have_continuous_clear_floors() {
    for (name, origin, flights) in [
        (
            "JOURNEY SUBWAY",
            [-80., -150.],
            &[
                (3, 29, -1, 0, 6, 0., 13.),
                (7, 35, 0, 1, 6, 0., 13.),
                (2, 55, 0, 1, 6, 0., 13.),
                (7, 65, 0, 1, 6, 13., 24.),
                (14, 73, 1, 0, 10, 0., 24.),
            ][..],
        ),
        (
            "JOURNEY FREIGHT",
            [-140., -140.],
            &[(36, 55, 0, 1, 9, 0., 18.)][..],
        ),
    ] {
        let world = worlds::find(name).unwrap();
        for &(i, j, di, dj, steps, lo, hi) in flights {
            let length = (steps - 1) as f32 * 4.;
            let point = |distance: f32| {
                let x = origin[0]
                    + i as f32 * 4.
                    + if di < 0 {
                        4.
                    } else if di == 0 {
                        2.
                    } else {
                        0.
                    };
                let y = origin[1]
                    + j as f32 * 4.
                    + if dj < 0 {
                        4.
                    } else if dj == 0 {
                        2.
                    } else {
                        0.
                    };
                [
                    x + di as f32 * distance,
                    lo + (hi - lo) * (distance / length).min(1.) + 0.65,
                    -(y + dj as f32 * distance),
                ]
            };
            for n in 0..steps * 8 - 1 {
                let from = point(n as f32 * 0.5);
                let to = point((n + 1) as f32 * 0.5);
                assert!(
                    clear(world, from, to),
                    "{name} ramp {i},{j} blocks ascent at {to:?}"
                );
                assert!(
                    clear(world, to, from),
                    "{name} ramp {i},{j} blocks descent at {from:?}"
                );
                let mut falling = from;
                falling[1] -= 1.;
                collide::resolve(world, from, &mut falling, &mut [0.; 3]);
                assert!(
                    falling[1] > from[1] - 0.6,
                    "{name} ramp {i},{j} has no supporting floor at {from:?}"
                );
            }
        }
    }
}

#[test]
fn ramp_landings_open_into_the_upper_passages() {
    for (name, from, to) in [
        ("JOURNEY SUBWAY", [14., 24.65, -144.], [14., 24.65, -148.]),
        ("JOURNEY FREIGHT", [6., 18.65, -114.], [10., 18.65, -114.]),
    ] {
        let world = worlds::find(name).unwrap();
        assert!(
            clear(world, from, to),
            "{name} landing blocks the upper passage"
        );
        assert!(
            clear(world, to, from),
            "{name} upper passage blocks the landing"
        );
    }
}

#[test]
fn separate_upper_floors_stay_solid_above_ramp_entrances() {
    for (name, position) in [
        ("JOURNEY SUBWAY", [-50., 13.65, 8.]),
        ("JOURNEY FREIGHT", [6., 18.65, -82.]),
    ] {
        let world = worlds::find(name).unwrap();
        let mut next = position;
        next[1] -= 1.;
        collide::resolve(world, position, &mut next, &mut [0.; 3]);
        assert!(
            next[1] > position[1] - 0.5,
            "{name} lost its separate upper floor"
        );
    }
}

#[test]
fn ramp_sidewalls_keep_the_rock_sealed_below_the_incline() {
    let world = worlds::find("JOURNEY SUBWAY").unwrap();
    // The incline rises above a low station passage here. Its side wall
    // still seals the rock underneath, below the sloping floor's edge.
    assert!(!clear(world, [-49.5, 3.83, 2.61], [-46.5, 3.83, 2.61]));
    assert!(!clear(world, [-48.63, 3.83, 2.61], [-48.63, 0.83, 2.61]));
}

/// Renders one view to a raw RGB444 file, for looking at a world:
/// `VIEW_WORLD`, `VIEW_TRACK` (course index for the race field),
/// `VIEW_EYE` and `VIEW_AT` ("x,y,z"), `VIEW_OUT` (file).
#[test]
#[ignore]
fn view_capture() {
    let parse = |key: &str| -> [f32; 3] {
        let text = std::env::var(key).unwrap();
        let v: Vec<f32> = text.split(',').map(|v| v.trim().parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    };
    let world = worlds::find(&std::env::var("VIEW_WORLD").unwrap()).unwrap();
    let track = std::env::var("VIEW_TRACK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let world = super::race_field::scene(world, track);
    let (eye, at) = (parse("VIEW_EYE"), parse("VIEW_AT"));
    // `VIEW_MARK` paints the background below the horizon magenta;
    // `VIEW_CLOCK` sets the movers' clock, seconds.
    let mark = std::env::var("VIEW_MARK").is_ok();
    super::renderer::MARK_GROUND.store(
        if mark { 0xf81f } else { 0 },
        core::sync::atomic::Ordering::Relaxed,
    );
    let clock = std::env::var("VIEW_CLOCK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let norm = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        a.map(|v| v / l)
    };
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let forward = norm([at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]]);
    let right = norm(cross(forward, [0.0, 1.0, 0.0]));
    let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
    let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
    // `VIEW_HEADING` frames a menu preview standpoint at `VIEW_EYE`.
    let camera = match std::env::var("VIEW_HEADING")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        Some(heading) => super::preview::framed(eye, [heading.cos(), -0.12, heading.sin()]),
        None => Camera {
            position: eye,
            basis: [right, cross(right, forward), forward],
            focal: 120.0,
        },
    };
    scratch.prepare(camera, world, clock, None);
    scratch.draw(&mut rows, 0);
    super::renderer::MARK_GROUND.store(0, core::sync::atomic::Ordering::Relaxed);
    println!(
        "{} triangles, {} dropped",
        scratch.polygon_count(),
        scratch.stats.dropped
    );
    let bytes: Vec<u8> = crate::plugin::test_rows::pixels(&rows).flatten().collect();
    std::fs::write(std::env::var("VIEW_OUT").unwrap(), bytes).unwrap();
}

/// Looks for holes in an open world: from points spread over the space
/// reachable from the spawn, low enough to be below the terrain's rim,
/// looks around with the background below the horizon painted magenta.
/// Water and terrain cover everything below the horizon, so magenta
/// showing is a hole. `HOLE_WORLD` names the world; `HOLE_OUT` saves the
/// worst views.
#[test]
#[ignore]
fn hole_hunt() {
    use super::renderer::MARK_GROUND;
    const MARK: u16 = 0xf81f;
    MARK_GROUND.store(MARK, core::sync::atomic::Ordering::Relaxed);
    let world = worlds::find(&std::env::var("HOLE_WORLD").unwrap()).unwrap();
    let mut scratch = std::boxed::Box::new(Scratch::EMPTY);
    let mut rows = vec![[[0u8; 3]; (WIDTH) / 2]; HEIGHT];
    let (grid, reached) = reach(world);
    let stride = (reached.len() / 3000).max(1);
    let mut found = Vec::new();
    for &node in reached.iter().step_by(stride) {
        let p = grid.point(node);
        // Low down, the lower screen rows reach the ground well inside the
        // draw distance: magenta there is not just the far plane.
        let limit = std::env::var("HOLE_HEIGHT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(40.0);
        if world.fogs.iter().any(|fog| fog.contains(p)) || p[1] > limit {
            continue;
        }
        for forward in [
            [1.0f32, -0.3, 0.0],
            [-1.0, -0.3, 0.0],
            [0.0, -0.3, 1.0],
            [0.0, -0.3, -1.0],
        ] {
            let norm =
                (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2])
                    .sqrt();
            let forward = forward.map(|v| v / norm);
            let right = {
                let r = [-forward[2], 0.0, forward[0]];
                let l = (r[0] * r[0] + r[2] * r[2]).sqrt();
                r.map(|v| v / l)
            };
            let up = [
                right[1] * forward[2] - right[2] * forward[1],
                right[2] * forward[0] - right[0] * forward[2],
                right[0] * forward[1] - right[1] * forward[0],
            ];
            scratch.prepare(
                Camera {
                    position: p,
                    basis: [right, up, forward],
                    focal: 120.0,
                },
                world,
                0.0,
                None,
            );
            scratch.draw(&mut rows, 0);
            let mark = MARK.to_be_bytes();
            let from: usize = std::env::var("HOLE_ROW")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200);
            let count = crate::plugin::test_rows::pixels(&rows[from..])
                .filter(|&pixel| pixel == mark)
                .count();
            if count > 30 {
                found.push((count, p, forward));
                if let Ok(dir) = std::env::var("HOLE_OUT") {
                    let bytes: Vec<u8> =
                        crate::plugin::test_rows::pixels(&rows).flatten().collect();
                    std::fs::write(std::format!("{dir}/hole-{}.raw", found.len()), bytes).unwrap();
                }
            }
        }
    }
    MARK_GROUND.store(0, core::sync::atomic::Ordering::Relaxed);
    for (count, p, forward) in &found {
        println!("{count:6} px from {p:?} looking {forward:?}");
    }
    println!("{} views with holes", found.len());
}
