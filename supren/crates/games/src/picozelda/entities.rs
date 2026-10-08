/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity update/draw dispatch + spawn helpers.
//!
//! All entity kinds (sword, enemies, pickups, doors, blocks, etc.) are handled
//! here. The update loop clones each entity before processing so `&mut self`
//! is always available for pool modifications (spawning, damage dispatch, etc.).

use super::game::{
    BlockTriggerAction, Entity, EntityKind, EntityName, NoEnemiesAction, PickupAction, PickupData,
    PicoZeldaGame, SwordData,
};
use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;
use supren_no_panic::no_panic;

impl PicoZeldaGame {
    // ── Main entity update loop ──────────────────────────────────────────

    /// Run one frame of entity updates for all non-player entities.
    ///
    /// While `self.pause` is set (a text dialogue is open), only `Text`
    /// entities tick — matching `_update()`'s own `else` branch
    /// (`picozelda.p8:222-229`: `for obj in all(entarr) do if
    /// (obj.name == "text") obj.update(obj) end end`). An earlier pass
    /// here called this same unfiltered loop from both the paused and
    /// unpaused paths, so enemies/doors/pickups/etc. kept simulating
    /// (and could still damage the player) behind an open dialogue box.
    ///
    /// Also guards against a real, previously-unfixed corruption: a
    /// door's own `.update` (`update_door`) calls `dumploop()` +
    /// `loadin()` *from inside this same tick loop*, which wipes and
    /// repopulates the entire pool with the destination room's
    /// entities. Without the generation check below, this function
    /// would still write the door's now-stale pre-teleport clone back
    /// into slot `i` afterward — silently overwriting whatever the new
    /// room legitimately spawned into that same slot (an NPC, another
    /// door, anything), and `to_remove`'s later deferred removals could
    /// just as easily delete a freshly-spawned entity that happened to
    /// land at an index from the old, larger `n`. Root cause of
    /// "teleporting to the wrong place": the destination room's own
    /// door(s) could be silently replaced by a phantom copy of the door
    /// just used, sending the player back the way they came instead of
    /// wherever they actually stepped.
    #[no_panic]
    pub fn update_entities(&mut self) {
        let n = self.entities.count;
        let mut to_remove: heapless::Vec<usize, 16> = heapless::Vec::new();
        let pause = self.pause;

        for i in 1..n {
            let Some(Some(e)) = self.entities.slots.get(i).cloned() else {
                continue;
            };
            if pause && e.name != EntityName::Text {
                continue;
            }
            let generation_before = self.entities.generation;
            let mut cloned = e;
            let keep = self.tick_entity(i, &mut cloned);
            if self.entities.generation != generation_before {
                // The pool was reset out from under this iteration (see
                // doc comment above) -- slot `i`'s old meaning, and every
                // remaining index up to the original `n`, no longer
                // apply. Stop here rather than risk clobbering or
                // deleting anything the reset just legitimately spawned.
                //
                // `to_remove` must also be discarded, not just left to
                // run after the loop: it can already hold indices from
                // entities ticked *earlier this same frame*, before the
                // door, that also happened to expire this frame (e.g. a
                // debris entity hitting its own timer). Those indices
                // were legitimately vacated by `dumploop()` already; if
                // one of them got reused by a freshly-spawned entity
                // from the reset (very likely, since `add()` always
                // fills the lowest free slot), the deferred removal
                // below would delete that new entity instead of doing
                // nothing.
                to_remove.clear();
                break;
            }
            if keep {
                if let Some(slot) = self.entities.slots.get_mut(i) {
                    *slot = Some(cloned);
                }
            } else {
                let _ = to_remove.push(i);
            }
        }
        for &i in to_remove.iter() {
            self.entities.remove(i);
        }
    }

    #[no_panic]
    fn tick_entity(&mut self, idx: usize, e: &mut Entity) -> bool {
        match &e.kind.clone() {
            EntityKind::Sword(_) => self.update_sword(idx, e),
            EntityKind::Held { .. } => self.update_held(idx, e),
            EntityKind::ThrownItem { .. } => self.update_thrown_item(idx, e),
            EntityKind::Proj { .. } => self.update_proj(idx, e),
            EntityKind::Debris { .. } => self.update_debris(idx, e),
            EntityKind::Block { .. } => self.update_block(idx, e),
            EntityKind::Pickup(_) => self.update_pickup(idx, e),
            EntityKind::SmallKey { .. } => self.update_smallkey(idx, e),
            EntityKind::Triforce { .. } => self.update_triforce(idx, e),
            EntityKind::BigHeart { .. } => self.update_bigheart(idx, e),
            EntityKind::OrePickup { .. } => self.update_ore(idx, e),
            EntityKind::Door { .. } => self.update_door(idx, e),
            EntityKind::NoEnemies { .. } => self.update_noenemies(idx, e),
            EntityKind::BlockTrigger { .. } => self.update_blocktrigger(idx, e),
            EntityKind::Npc { .. } => self.update_npc(idx, e),
            EntityKind::Text { .. } => self.update_text(idx, e),
            EntityKind::Octorock => self.update_octorock(idx, e),
            EntityKind::Keese => self.update_keese(idx, e),
            EntityKind::Moblin => self.update_moblin(idx, e),
            EntityKind::Boss1 { .. } => self.update_boss1(idx, e),
            EntityKind::Boss2 { .. } => self.update_boss2(idx, e),
            EntityKind::Laser { .. } => self.update_laser(idx, e),
            EntityKind::Spike { .. } => self.update_spike(idx, e),
            EntityKind::Player(_) => true,
        }
    }

    // ── draw_entities ────────────────────────────────────────────────────

    #[no_panic]
    pub fn draw_entities(&self, screen: &mut Pico8Screen<'_>) {
        let n = self.entities.count;
        for i in 1..n {
            let Some(e) = self.entities.get(i) else {
                continue;
            };
            self.draw_entity(e, screen);
        }
    }

    #[no_panic]
    pub(super) fn draw_entity(&self, e: &Entity, screen: &mut Pico8Screen<'_>) {
        match &e.kind {
            // All of Sword/Held/Proj/Debris/Block draw via `outline_sprite`
            // in the Lua source (2x zoom + solid-color outline), not a bare
            // `sspr` — see each constructor's `.draw` closure.
            EntityKind::Sword(_s) => {
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, e.hflip, e.vflip, screen);
            }
            EntityKind::Held { .. } => {
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, false, false, screen);
            }
            EntityKind::Proj { .. } => {
                // `project()`'s own draw (enemy shots) is a plain
                // outline_sprite, no circfill/z-offset — that shape
                // belongs to `ThrownItem` (`newproj`) below.
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, false, false, screen);
            }
            EntityKind::ThrownItem { .. } => {
                // `newproj(sp,player).draw` (`picozelda.p8:897-900`): a
                // ground shadow (circfill) at the item's fixed x/y, plus
                // the sprite itself offset upward by `z` (the arc).
                let cx = ((e.x + 4.0) * 2.0) as i32;
                let cy = ((e.y + 4.0) * 2.0) as i32;
                screen.circfill(cx, cy, 4, 0);
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y - e.z, false, false, screen);
            }
            EntityKind::Debris { .. } => {
                // `newdebris(x,y,sp).draw` (`picozelda.p8:912-919`): 4
                // copies expanding diagonally outward from the fixed
                // spawn origin (`e.x,e.y`, never moved — see
                // `update_debris`'s doc comment), only on even timer
                // frames (odd frames draw nothing at all, a visible
                // flicker as it bursts apart).
                if (e.timer as i32) % 2 == 0 {
                    let t = e.timer;
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x - t, e.y - t, false, false, screen);
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x - t, e.y + t, false, false, screen);
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x + t, e.y + t, false, false, screen);
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x + t, e.y - t, false, false, screen);
                }
            }
            EntityKind::Block { .. } => {
                PicoZeldaGame::outline_sprite(28, 0, e.x, e.y, false, false, screen);
            }
            EntityKind::Pickup(_)
            | EntityKind::SmallKey { .. }
            | EntityKind::BigHeart { .. }
            | EntityKind::OrePickup { .. } => {
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y - e.z, false, false, screen);
            }
            EntityKind::Triforce { .. } => {
                // `triforce()`'s own `.draw` (picozelda.p8:1854-1859):
                // two pulsing halo circles centered on the *screen*
                // (64,64), not the triforce's own position, plus a small
                // vertical sine-bob on the sprite itself. `self.stamp`
                // (frames since spawn) substitutes for the source's own
                // slowly-incrementing per-entity `this.timer` (draw_entity
                // takes `&self`, so nothing here can mutate the entity —
                // same reasoning as the laser's flicker color).
                let t = self.stamp as f32 * 0.02 * 2.0 * core::f32::consts::PI;
                let s = supren_math::sin(t);
                screen.circfill(64, 64, (32.0 - s) as i32, 10);
                screen.circfill(64, 64, (25.0 - s) as i32, 7);
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y - s, false, false, screen);
            }
            EntityKind::Door { .. } => {}
            EntityKind::Npc { .. } => {
                // `newnpc(x,y,sp)`'s own `.draw` (picozelda.p8:1953-1955):
                // outline color 0 (not 7) and the flip argument is the
                // *global* `anim` toggle (a slow left-right flicker), not
                // a per-entity static `hflip` (which `update_npc` never
                // actually sets — it's a no-op update).
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, self.anim, false, screen);
            }
            EntityKind::Text { st } => {
                // `newtext(st)`'s `.draw` closure (`picozelda.p8:1977-
                // 1990`): a bordered box near the top of the screen
                // (`rectfill`/`rect` at (4,6)-(124,26)), the revealed
                // prefix only (`this.x` chars, typewriter effect — see
                // `update_text`'s doc comment), drawn with the same
                // 9-way-offset black-outline + white-fill technique as
                // `outline_sprite` uses for real sprites. An earlier
                // pass here drew the *entire* string (no reveal), with
                // no border, no outline, at the bottom of the screen in
                // a plain solid-color bar instead — a different UI
                // entirely, not just a style difference.
                screen.rectfill(4, 6, 124, 26, 10);
                screen.rect(4, 6, 124, 26, 0);
                let reveal = (e.timer as usize).min(st.len());
                let s = st.get(..reveal).unwrap_or(st);
                for xx in -1i32..=1 {
                    for yy in -1i32..=1 {
                        screen.print(s, 7 + xx, 11 + yy, 0);
                    }
                }
                screen.print(s, 7, 11, 7);
            }
            // Each enemy/boss draws differently in the source — an earlier
            // pass here shared one generic "hurtpal-if-state-2-else-plain-
            // outline_sprite" arm across all of them, which is wrong for
            // every one individually (see each arm's own doc comment).
            EntityKind::Octorock => {
                // `octorock(x,y)`'s `.draw` (picozelda.p8:1613-1617):
                // `octodraw` first picks sp/flip from `direction`+`anim`,
                // then the hurt-flash flicker gates on `anim_time % 2`,
                // not "state==2 for its whole duration" (which an earlier
                // pass here drew as a solid flash instead of a flicker).
                let (sp, hflip, vflip) = self.octodraw(e);
                PicoZeldaGame::outline_sprite(sp, 0, e.x, e.y, hflip, vflip, screen);
                if e.state == 2 && self.anim_time.is_multiple_of(2) {
                    PicoZeldaGame::hurtpal(e, screen);
                }
            }
            EntityKind::Keese => {
                // `keese(x,y)`'s `.draw` (picozelda.p8:1642-1647): never
                // flips, never flashes on hit (keese has no state-2 draw
                // case in the source at all — its own `.update` doesn't
                // even dispatch on state 2, see `update_keese`'s doc
                // comment).
                if e.state == 1 {
                    Self::twospenemy(e, self.anim, screen);
                } else {
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, false, false, screen);
                }
            }
            EntityKind::Moblin => {
                // `moblin(x,y)`'s `.draw` (picozelda.p8:1680-1683) uses
                // `get_4way_spr` (already correctly ported in player.rs),
                // not a bare `outline_sprite` — direction-dependent sprite
                // selection was previously computed in `update_moblin`
                // and then drawn via the generic arm, silently ignoring
                // `get_4way_spr`'s own anim/flip logic.
                PicoZeldaGame::get_4way_spr(
                    e.x,
                    e.y,
                    e.sp,
                    e.direction,
                    e.hsp,
                    e.vsp,
                    self.anim,
                    screen,
                );
                if e.state == 2 && self.anim_time.is_multiple_of(2) {
                    PicoZeldaGame::hurtpal(e, screen);
                }
            }
            EntityKind::Boss1 { soff } => {
                // `boss1(x,y)`'s `.draw` (picozelda.p8:1559-1563) — note
                // the flicker gates on `this.timer % 2`, not `anim_time`
                // like octorock/moblin (a real, source-verified
                // difference, not an inconsistency to "fix").
                PicoZeldaGame::outline_sprite(e.sp + soff, 0, e.x, e.y, false, false, screen);
                if e.state == 2 && (e.timer as i32) % 2 == 0 {
                    PicoZeldaGame::hurtpal(e, screen);
                }
            }
            EntityKind::Boss2 { lastx, lasty } => {
                // `boss2(x,y)`'s `.draw` (picozelda.p8:1526-1531): two
                // afterimage sprites from its own trailing-position ring
                // buffer (`lastx[1]`/`lastx[4]` 1-indexed in Lua ==
                // `lastx[0]`/`lastx[3]` here) plus the main sprite — all
                // three with outline color 3, not the default 0 every
                // other enemy uses.
                PicoZeldaGame::outline_sprite(157, 3, lastx[0], lasty[0], false, false, screen);
                PicoZeldaGame::outline_sprite(156, 3, lastx[3], lasty[3], false, false, screen);
                PicoZeldaGame::outline_sprite(e.sp, 3, e.x, e.y, e.hflip, e.vflip, screen);
                if e.state == 2 && (e.timer as i32) % 2 == 0 {
                    PicoZeldaGame::hurtpal(e, screen);
                }
            }
            EntityKind::Laser { .. } => {
                // `laser(other)`'s `.draw` (picozelda.p8:1580-1584): 3
                // horizontal lines spanning the full screen width, each
                // with its *own independently random* reddish color
                // (8/9/10) — `rnd(3)` is called separately per line. An
                // earlier pass here used a single `anim_time % 3` value
                // shared by all 3 lines, which is a different visual
                // effect (all 3 lines change together, in a slow
                // deterministic 3-frame cycle, instead of each
                // flickering independently every frame) — `draw_entity`
                // takes `&self`, so it can't call the mutating `rnd()`,
                // but `self.stamp` (which does change every frame) mixed
                // with each line's own index via a cheap multiplicative
                // hash gets the same "each line looks independently
                // noisy" effect without needing `&mut self`.
                let ly = (e.y * 2.0) as i32;
                for i in 3..=5 {
                    let mixed = self.stamp.wrapping_add((i as u32).wrapping_mul(2654435761));
                    let color = 8 + (mixed % 3) as i32;
                    screen.line(0, ly + i, 128, ly + i, color);
                }
            }
            EntityKind::Spike { .. } => {
                // `spike(x,y)`'s `.draw` (picozelda.p8:1477-1479): plain,
                // no flip, no hurt-flicker (nothing can damage it).
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, false, false, screen);
            }
            EntityKind::NoEnemies { .. } | EntityKind::BlockTrigger { .. } => {}
            EntityKind::Player(_) => {}
        }
    }

    // ── Sword ────────────────────────────────────────────────────────────

    #[no_panic]
    fn update_sword(&mut self, idx: usize, e: &mut Entity) -> bool {
        let timer = self.entities.get(0).map_or(0.0, |p| p.timer);
        let pstate = self.entities.get(0).map_or(-1, |p| p.state);
        if timer == 0.0 || pstate != 1 {
            return false;
        }
        self.ckenemydmg(idx, 1);
        let t = (6.0 - timer) as i32;
        let t = t - t % 2;
        let t = (t / 2) as usize;
        let dir = e.direction;
        let loc = (dir as usize * 2 + t) % 8;
        const SPS: [i32; 8] = [163, 164, 162, 164, 163, 164, 162, 164];
        const VFLIPS: [bool; 8] = [false, false, false, true, true, true, false, false];
        const HFLIPS: [bool; 8] = [false, false, false, false, false, true, true, true];
        const XOFFS: [f32; 8] = [0.0, 8.0, 8.0, 8.0, 0.0, -8.0, -8.0, -8.0];
        const YOFFS: [f32; 8] = [-8.0, -8.0, 0.0, 8.0, 8.0, 8.0, 0.0, -8.0];
        e.sp = SPS[loc];
        e.vflip = VFLIPS[loc];
        e.hflip = HFLIPS[loc];
        let xoff = XOFFS[loc];
        let yoff = YOFFS[loc];
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        e.x = px + xoff;
        e.y = py + yoff;
        if let EntityKind::Sword(ref mut s) = e.kind {
            s.xoff = xoff;
            s.yoff = yoff;
        }
        let (l, t2, r, b) = PicoZeldaGame::getbbox(e);
        self.cutat(l, t2);
        self.cutat(r, t2);
        self.cutat(l, b);
        self.cutat(r, b);
        true
    }

    // ── Held item ────────────────────────────────────────────────────────

    /// `newheld(sp,player).update` (`picozelda.p8:842-850`): follows the
    /// player at a fixed offset while carried; once the player leaves
    /// carry-state (released, e.g. by walking into something or
    /// pressing O again), the source throws it — `newproj(this.sp,
    /// this.player)` — before deleting the held entity. An earlier pass
    /// here deleted the held item with no throw at all, so releasing a
    /// carried block/pot just made it vanish ("no dialog"-adjacent but
    /// actually a missing mechanic entirely: nothing was ever thrown).
    #[no_panic]
    fn update_held(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (px, py, pstate, pdir) = self
            .entities
            .get(0)
            .map_or((0.0, 0.0, -1, 0), |p| (p.x, p.y, p.state, p.direction));
        e.x = px;
        e.y = py - 8.0;
        if pstate != 3 {
            let sp = if let EntityKind::Held { sp } = e.kind {
                sp
            } else {
                return false;
            };
            self.spawn_thrown_item(sp, px, py, pdir);
            return false;
        }
        true
    }

    // ── Player-thrown item ──────────────────────────────────────────────

    /// `newproj(sp,player)` (`picozelda.p8:863-901`) — released from a
    /// carried block/pot: a z-arc toss in the player's current facing
    /// direction, landing (or hitting a wall/hazard) and puffing into
    /// debris. This is a distinct entity from the enemy-shot `Proj`
    /// (`project()`) despite the similar Lua name — different motion
    /// model (arc + shadow vs. straight line), different spawner.
    #[no_panic]
    pub fn spawn_thrown_item(&mut self, sp: i32, px: f32, py: f32, direction: i32) {
        let (hsp, vsp) = match direction {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
        let e = Entity {
            alive: true,
            x: px,
            y: py + 4.0,
            hsp,
            vsp,
            z: 12.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::ThrownItem { sp },
        };
        self.entities.add(e);
        self.pending_sfx = Some(12);
    }

    /// `newproj(sp,player).update` (`picozelda.p8:877-884`): falls until
    /// `z` hits 0, or `colcheck` reports a collision earlier (a solid
    /// tile always stops it; a hazard tile only stops it once it's
    /// landed, `z<=0` — matching `colcheck`'s own `this.name != "enemy"`
    /// branch, which this entity hits since it's named `"generic"`).
    #[no_panic]
    fn update_thrown_item(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let colv = self.spcheck(e.x, e.y);
        let collided = if self.fget(colv, 3) && e.z > 0.0 {
            false
        } else {
            self.fget(colv, 0)
        };
        if e.z <= 0.0 || collided {
            let (ex, ey) = (e.x, e.y);
            self.spawn_debris(ex, ey, 177);
            return false;
        }
        e.z -= 1.0;
        e.x += e.hsp * 2.0;
        e.y += e.vsp * 2.0;
        true
    }

    // ── Projectile ───────────────────────────────────────────────────────

    /// `project()`'s own `.update` — an enemy-fired shot (the only
    /// spawner is `spawn_proj`, called by octorock). No bounds check in
    /// the source at all (only the solid-tile/player-hit check stops
    /// it) — trusting room walls to eventually block it, same as the
    /// source; room transitions reset the entity pool regardless.
    #[no_panic]
    fn update_proj(&mut self, idx: usize, e: &mut Entity) -> bool {
        e.x += e.hsp;
        e.y += e.vsp;
        let sp = self.spcheck(e.x + 4.0, e.y + 4.0);
        // Source: `fget(...,0) or checkdamage(this,1)` — `or`
        // short-circuits, so a wall hit never also runs `checkdamage`
        // (which has the side effect of damaging the player) that same
        // frame. `checkdamage` must only run when the wall check misses.
        let hit_wall = self.fget(sp, 0);
        let hit_player = !hit_wall && self.checkdamage(idx);
        if hit_wall || hit_player {
            let (ex, ey) = (e.x, e.y);
            self.spawn_debris(ex, ey, 177);
            return false;
        }
        true
    }

    // ── Debris ───────────────────────────────────────────────────────────

    /// `newdebris(x,y,sp).update` (`picozelda.p8:907-910`): `this.timer
    /// += 1`, delete at exactly `timer == 8`. An earlier pass here
    /// invented a velocity+gravity single-particle model (decrementing
    /// timer, moving `e.x`/`e.y` via random `ox`/`oy` upvalues) with no
    /// basis in source — real debris never moves at all; see
    /// `draw_entity`'s `Debris` arm for what actually creates the
    /// "burst" look (4 static-origin copies expanding outward as
    /// `timer` climbs, not physical motion).
    #[no_panic]
    fn update_debris(&mut self, _idx: usize, e: &mut Entity) -> bool {
        e.timer += 1.0;
        e.timer < 8.0
    }

    // ── Push block ───────────────────────────────────────────────────────

    /// `newblock(x,y,player)`'s `.update` closure
    /// (`picozelda.p8:1786-1795`): slides unconditionally for exactly 8
    /// frames at speed 1 (no collision checking during the slide at
    /// all), then deletes itself and leaves a permanent tile-27 floor
    /// tile behind via `setat`. An earlier pass here invented mid-slide
    /// wall collision (blocks source doesn't check), ran at half the
    /// real speed (`spawn_block`'s `hsp`/`vsp` were 0.5, not 1 — see its
    /// own doc comment), and never actually finished sliding/settled at
    /// all — `blocktrigger`'s tile-27 check (see its own doc comment)
    /// could therefore never fire.
    #[no_panic]
    fn update_block(&mut self, _idx: usize, e: &mut Entity) -> bool {
        e.timer -= 1.0;
        e.x += e.hsp;
        e.y += e.vsp;
        if e.timer == 0.0 {
            let (ex, ey) = (e.x, e.y);
            self.setat(ex, ey, 27);
            return false;
        }
        true
    }

    // ── Generic pickup ───────────────────────────────────────────────────

    /// `pickup(x,y,sp)`'s `.update` closure (`picozelda.p8:1820-1827`):
    /// on player contact, fire the action and delete; otherwise just
    /// decay `z` linearly toward 0 (a "settling" pop-in effect — `z` is
    /// read as a draw-time `y - z` offset, see `draw_entity`'s `Pickup`
    /// arm). An earlier pass here replaced this with an invented
    /// sine-wave bob that continued forever (never settling) and wrote
    /// directly into `e.y` (corrupting the pickup's actual world
    /// position over time, not just its drawn position).
    #[no_panic]
    fn update_pickup(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (action, sfx) = if let EntityKind::Pickup(ref p) = e.kind {
            (p.action, p.sfx)
        } else {
            return false;
        };
        if e.z > 0.0 {
            e.z -= 0.5;
        }
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let Some(p) = self.entities.get(0) else {
            return true;
        };
        let (pl, pt, pr, pb) = PicoZeldaGame::getbbox(p);
        if PicoZeldaGame::boxcol(l, t, r, b, pl, pt, pr, pb) {
            self.apply_pickup(action);
            self.pending_sfx = Some(sfx);
            return false;
        }
        true
    }

    #[no_panic]
    pub(super) fn apply_pickup(&mut self, action: PickupAction) {
        match action {
            PickupAction::Heart => {
                if let Some(p) = self.entities.get_mut(0) {
                    let hpmax = if let EntityKind::Player(ref pd) = p.kind {
                        pd.hpmax
                    } else {
                        3
                    };
                    p.hp = (p.hp + 1).min(hpmax);
                }
            }
            PickupAction::RocFeather => {
                self.save.has_roc = 1;
                self.spawn_text("you got roc's feather! press\nO to hop around!");
            }
            PickupAction::PowerBracelet => {
                self.save.has_pow = 1;
                self.spawn_text("you got the power bracelet!\npress O to lift stuff!");
            }
            PickupAction::Flippers => {
                self.save.has_flips = 1;
                self.spawn_text("you got the flippers! you\ncan swim safely now!");
            }
            PickupAction::SmallKey { place } => {
                // Same off-by-one fixed in `interaction()`'s val==101
                // branch: `dungeonkeys` is indexed by dungeon number
                // 1..3, so `mapnum - 1`, not `mapnum` directly — the old
                // `mapnum < 3` guard silently dropped every small key
                // picked up in dungeon 3.
                let mn = self.save.mapnum as usize;
                if (1..=3).contains(&mn) {
                    self.save.dungeonkeys[mn - 1] += 1;
                }
                if place < self.save.dungeonsave.len() {
                    self.save.dungeonsave[place] = 0;
                }
            }
            PickupAction::BigHeart { place } => {
                if let Some(p) = self.entities.get_mut(0)
                    && let EntityKind::Player(ref mut pd) = p.kind
                {
                    pd.hpmax += 1;
                    p.hp = pd.hpmax;
                    // Source's `bigheart(...).action` also does
                    // `maxhp = p.hpmax` (`picozelda.p8:1873`) — `maxhp` is
                    // the *save-persisted* copy (`savegame()`'s
                    // `dset(42,maxhp)`), separate from the live entity's
                    // `pd.hpmax`. Without this, the stat increase only
                    // lived on the in-memory player entity: the pickup
                    // itself correctly never respawned (guarded by
                    // `dungeonsave[place]` below), but `enter_playing()`
                    // reloads `pd.hpmax` from `self.save.maxhp` on every
                    // restart (death, or continuing from the title
                    // screen), silently reverting the max-HP increase
                    // even though the item was "collected."
                    self.save.maxhp = pd.hpmax;
                }
                if place < self.save.dungeonsave.len() {
                    self.save.dungeonsave[place] = 0;
                }
                self.spawn_text("you got a heart container!\nyour life increased!");
            }
            PickupAction::OrePickup { place } => {
                if place < self.save.dungeonsave.len() {
                    self.save.dungeonsave[place] = 0;
                }
                self.spawn_text("you got magic ore! there\nmay be more hidden!");
            }
            PickupAction::Triforce => {
                self.start_wipe(super::game::WipeAction::EnterWinGame);
            }
        }
    }

    #[no_panic]
    fn update_smallkey(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    #[no_panic]
    fn update_bigheart(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    #[no_panic]
    fn update_ore(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    /// `pickup()`'s shared `.update` (triforce is built on the same base
    /// as every other pickup, `local this = pickup(28,28,154)`) — plain
    /// collision-triggers-action, no sprite/anim logic at all (that
    /// belongs to `draw`, see `draw_entity`'s `Triforce` arm).
    #[no_panic]
    fn update_triforce(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let Some(p) = self.entities.get(0) else {
            return true;
        };
        let (pl, pt, pr, pb) = PicoZeldaGame::getbbox(p);
        if PicoZeldaGame::boxcol(l, t, r, b, pl, pt, pr, pb) {
            self.start_wipe(super::game::WipeAction::EnterWinGame);
            return false;
        }
        true
    }

    // ── Door ─────────────────────────────────────────────────────────────

    /// Ported directly from `newdoor(x,y,mgo,pgox,pgoy)`'s `.update`
    /// closure (`picozelda.p8:1737-1762`). Two real bugs fixed:
    ///
    /// 1. **Collision test**: the source checks the player's *center
    ///    point* (`p.x+4,p.y+4`, a single point, both `left==right` and
    ///    `top==bottom`), not their full bounding box — an earlier pass
    ///    here used the full bbox, a meaningfully larger/eager trigger
    ///    area.
    /// 2. **`mgo` semantics** (the actual root cause of "doors don't
    ///    work"): `mgo` is a room index (`mloc`-style, same encoding as
    ///    `room_index()`), decoded directly into tile coordinates via
    ///    `(mgo % 16) * 8` / `flr(mgo / 16) * 8` — **not** a "which
    ///    dungeon" 0-3 selector. An earlier pass here invented a
    ///    `mapnum_go` lookup table keyed on 0-3 that bore no resemblance
    ///    to this — every door's actual destination room was wrong.
    ///    Also: door transitions set `mapx`/`tmapx` to the *same* value
    ///    directly (no gradual scroll — that's only for `check_bounds`-
    ///    triggered edge crossings) and don't touch `save.mapnum` at all
    ///    (that's set by specific room scripts in `loaddoorsnpcs`, not
    ///    generically by every door).
    #[no_panic]
    pub(super) fn update_door(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (mgo, pgox, pgoy) = match e.kind {
            EntityKind::Door { mgo, pgox, pgoy } => (mgo, pgox, pgoy),
            _ => return true,
        };
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let Some(p) = self.entities.get(0) else {
            return true;
        };
        let (px, py) = (p.x + 4.0, p.y + 4.0);
        if PicoZeldaGame::boxcol(l, t, r, b, px, py, px, py) {
            // `dumploop()` here matches the source's own door `.update`
            // (`this.name=="generic"` in `newdoor`, `picozelda.p8:1739`:
            // `dumploop(); fancycls(); tmapx=...`) — clear every entity
            // but the player *before* teleporting, same reasoning as the
            // scroll-trigger's own `dumploop()` call (see `game_update`'s
            // doc comment for the full explanation). `loadin()` itself no
            // longer calls `dumploop()` (moved to the two actual trigger
            // points — here and the scroll trigger — matching the
            // source, where `loadin()` never calls it either), so this
            // call is load-bearing: without it, entities from the room
            // being left would carry over into the destination room.
            self.entities.dumploop();
            // The actual teleport (map coords + `loadin()`) is deferred
            // behind a `fancycls()` wipe, matching source's own
            // `dumploop(); fancycls(); tmapx=...` ordering — see `Wipe`'s
            // doc comment. This also sidesteps the entity-pool-corruption
            // hazard earlier rounds hit here: `loadin()` spawns new
            // entities, and doing that immediately would mutate the pool
            // *mid-iteration* over the very entity list `update_entities`
            // (this function's caller) is still walking. Deferring it to
            // `resolve_wipe`, called from `game_update`'s own top level
            // once the wipe finishes (never mid-iteration), avoids that
            // entirely rather than needing a generation-check workaround.
            self.start_wipe(super::game::WipeAction::DoorTeleport { mgo, pgox, pgoy });
        }
        true
    }

    // ── NoEnemies trigger ─────────────────────────────────────────────────

    #[no_panic]
    fn update_noenemies(&mut self, _idx: usize, e: &mut Entity) -> bool {
        if !self.entities.no_enemies() {
            return true;
        }
        let action = if let EntityKind::NoEnemies { action } = e.kind {
            action
        } else {
            return false;
        };
        self.fire_noenemies(action);
        false
    }

    #[no_panic]
    fn fire_noenemies(&mut self, action: NoEnemiesAction) {
        match action {
            NoEnemiesAction::Room40BossCleared => {
                self.spawn_bigheart(28.0, 28.0, 4);
                self.pending_sfx = Some(13);
            }
            NoEnemiesAction::Room41RocReward => {
                self.spawn_rocpup(32.0, 24.0);
                self.spawn_debris(32.0, 24.0, 177);
                self.pending_sfx = Some(13);
            }
            NoEnemiesAction::Room60 => {
                self.setat(24.0, 8.0, 15);
                self.setat(32.0, 8.0, 15);
                self.save.dungeonsave[12] = 0;
            }
            NoEnemiesAction::Room45SmallKey => {
                self.spawn_smallkey(8.0, 24.0, 10);
            }
            NoEnemiesAction::Room102SmallKey => {
                self.spawn_smallkey(28.0, 28.0, 19);
            }
            NoEnemiesAction::Room104BossCleared => {
                self.spawn_bigheart(28.0, 28.0, 21);
                self.setat(24.0, 56.0, 15);
                self.setat(8.0, 24.0, 15);
                self.setat(8.0, 32.0, 15);
            }
            NoEnemiesAction::Room115 => {
                self.save.dungeonsave[18] = 0;
                self.setat(48.0, 24.0, 15);
                self.setat(48.0, 32.0, 15);
            }
            NoEnemiesAction::Room13BossCleared => {
                self.setat(32.0, 56.0, 15);
                self.spawn_bigheart(28.0, 28.0, 16);
            }
        }
    }

    // ── BlockTrigger ─────────────────────────────────────────────────────

    /// `blocktrigger(x,y)` (`picozelda.p8:2017-2029`): fires when the
    /// *tile* at `(x,y)` becomes 27 (the "settled pushed block" tile —
    /// see `update_block`), checked via `spcheck` — not, as an earlier
    /// pass here had it, by scanning for a nearby `Block` *entity*. The
    /// distinction matters: a block that's been pushed into place and
    /// already turned into the permanent floor tile no longer has a
    /// live `Block` entity at all (`update_block` deletes it and calls
    /// `setat(...,27)` — see its own doc comment), so the entity-scan
    /// version could never actually fire once the block had finished
    /// settling.
    #[no_panic]
    fn update_blocktrigger(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (bx, by, action) = if let EntityKind::BlockTrigger { bx, by, action } = e.kind {
            (bx, by, action)
        } else {
            return false;
        };
        if self.spcheck(bx, by) != 27 {
            return true;
        }
        match action {
            BlockTriggerAction::Room46 { save_slot } => {
                if let Some(saved) = self.save.dungeonsave.get_mut(save_slot) {
                    *saved = 0;
                }
                self.setat(8.0, 24.0, 15);
            }
            BlockTriggerAction::Room99 => {
                self.setat(24.0, 48.0, 15);
                self.setat(32.0, 48.0, 15);
            }
        }
        false
    }

    // ── NPC ──────────────────────────────────────────────────────────────

    #[no_panic]
    fn update_npc(&mut self, _idx: usize, _e: &mut Entity) -> bool {
        true
    }

    // ── Text box ─────────────────────────────────────────────────────────

    /// `newtext(st)`'s `.update` closure (`picozelda.p8:1965-1990`): a
    /// typewriter reveal, not an instant show — `this.x` (reused here as
    /// `e.timer`, since `Entity.x` is a real position field) counts up
    /// every frame; O closes only once at least 5 characters have been
    /// revealed (`this.x > 4`), X jumps straight to fully revealed
    /// (`this.x = 100`) rather than closing immediately. An earlier pass
    /// here closed on *either* button on the very first frame, skipping
    /// the reveal animation entirely and making a dialogue box readable
    /// for at most one frame before vanishing.
    #[no_panic]
    pub(super) fn update_text(&mut self, _idx: usize, e: &mut Entity) -> bool {
        self.pause = true;
        e.timer += 1.0;
        if self.btnp(4) && e.timer > 4.0 {
            return false;
        }
        if self.btnp(5) {
            e.timer = 100.0;
        }
        true
    }

    // ── Octorock ─────────────────────────────────────────────────────────

    /// Ported directly from `octorock(x,y)`'s `.update` closure
    /// (`picozelda.p8:1592-1618`) — a real 4-state machine (0=wait,
    /// 1=move, 2=hitstun, 3=shoot-once-then-reset), not the distance/
    /// timer-modulo-gated single path an earlier pass here had.
    /// `octorock(x,y).update` (`picozelda.p8:1596-1611`). The `hp<=0`
    /// check is a one-line `if` in the source with no `then`/`end` —
    /// it does **not** short-circuit the rest of the function.
    /// `destroyenemy(this)` runs, then execution falls straight through
    /// to `checkdamage`/the state dispatch *on the same frame*, using
    /// the entity's now-stale (but still valid) position/state — e.g. a
    /// killed-this-frame octorock can still land one more contact hit
    /// on the player, or still fire its shot if it happened to be in
    /// state 3. An earlier pass here `return`ed immediately after
    /// `destroy_enemy`, skipping that tail — same divergence class as
    /// `movestate`'s hazard branch (see its own doc comment).
    #[no_panic]
    fn update_octorock(&mut self, idx: usize, e: &mut Entity) -> bool {
        let dead = e.hp <= 0;
        if dead {
            let (ex, ey) = (e.x, e.y);
            self.destroy_enemy(ex, ey);
        }
        self.checkdamage(idx);
        match e.state {
            0 => {
                self.waitran(e);
                if self.rnd(100.0) < 2.0 {
                    e.state = 3;
                }
            }
            1 => self.move_enemy(e, 1.0),
            2 => self.damage_enemy(e),
            3 => {
                let (ex, ey, dir) = (e.x, e.y, e.direction);
                self.spawn_proj(ex, ey, dir, 160);
                e.state = 0;
            }
            _ => {}
        }
        if dead {
            return false;
        }
        true
    }

    // ── Keese ────────────────────────────────────────────────────────────

    /// Ported directly from `keese(x,y)`'s `.update` closure
    /// (`picozelda.p8:1621-1640`) — a 2-state machine (0=idle/watching,
    /// 1=erratic flight), no hitstun-with-its-own-timer state at all
    /// (unlike octorock/moblin/bosses): a sword hit still sets
    /// `state=2`/`hp-=1` via `ckenemydmg`, but keese's own `update`
    /// simply doesn't dispatch on state 2 (neither `if` branch matches),
    /// so it freezes in place — moot in practice, since keese has only 1
    /// HP (`buildenemy(136,1)`) and the `hp<=0` check above always fires
    /// on the very next frame regardless of state. Also does **not**
    /// reassign `e.sp` (an earlier pass here hardcoded 130/131 based on
    /// `anim`, overriding the sprite `buildenemy`/`spawn_keese` set —
    /// keese's own sprite is fixed at spawn and only `twospenemy`'s
    /// draw-time `+aon` varies it).
    /// Same "`hp<=0` doesn't short-circuit" fall-through as
    /// `update_octorock` (see its own doc comment) — source's one-line
    /// `if` still runs `checkdamage`/the state dispatch on the death
    /// frame.
    #[no_panic]
    fn update_keese(&mut self, idx: usize, e: &mut Entity) -> bool {
        let dead = e.hp <= 0;
        if dead {
            let (ex, ey) = (e.x, e.y);
            self.destroy_enemy(ex, ey);
        }
        self.checkdamage(idx);
        match e.state {
            0 => self.get_close(e),
            1 => self.move_keese(e),
            _ => {}
        }
        !dead
    }

    // ── Moblin ───────────────────────────────────────────────────────────

    /// Ported directly from `moblin(x,y)`'s `.update` closure
    /// (`picozelda.p8:1667-1679`) — the same 3-state wait/move/hitstun
    /// shape as octorock, but moblin's own `update` never reassigns
    /// `e.sp`/`e.hflip` at all (an earlier pass here computed a sprite
    /// id from `direction` here, but the *draw* side already does that
    /// correctly via `get_4way_spr` — see its own draw arm — so setting
    /// it here just got overwritten/never used).
    #[no_panic]
    fn update_moblin(&mut self, idx: usize, e: &mut Entity) -> bool {
        let dead = e.hp <= 0;
        if dead {
            let (ex, ey) = (e.x, e.y);
            self.destroy_enemy(ex, ey);
        }
        self.checkdamage(idx);
        match e.state {
            0 => self.waitran(e),
            1 => self.move_enemy(e, 1.0),
            2 => self.damage_enemy(e),
            _ => {}
        }
        !dead
    }

    // ── Boss1 (eye boss) ──────────────────────────────────────────────────

    /// Ported directly from `boss1(x,y)`'s `.update` closure
    /// (`picozelda.p8:1545-1558`) — boss1 **never moves at all**: no
    /// `get_close`/chase, no `applycol`. It's a stationary turret that
    /// only cycles a sprite-offset animation (`soff`, via the `t%8`/
    /// `t%9`/`t%10` checks below) — the actual damage source is the
    /// separate `laser` entity spawned once alongside it (see
    /// `spawn_boss1`), not boss1 itself (an earlier pass here had boss1
    /// actively chasing and colliding with the player, plus periodically
    /// re-spawning laser entities every 20 frames — neither exists in
    /// the source). Also does **not** call `checkdamage` (no contact
    /// damage from boss1 itself) and does **not** call `fire_noenemies`
    /// directly on death — that's already handled by the room's own
    /// `NoEnemies` trigger entity (`update_noenemies`, spawned via
    /// `loaddoorsnpcs`'s room-40 script) polling for "no enemies left"
    /// each frame; calling it here too would fire the reward twice.
    ///
    /// The `timer`/`t` mechanism is shared between the idle animation
    /// cycle *and* hitstun recovery: `ckenemydmg` sets `state=2,timer=10`
    /// on a hit, and this same countdown (at 0.5/frame, half the rate
    /// every other enemy's `timer` moves at) automatically returns
    /// `state` to 0 once it completes — there's no separate hitstun
    /// timer/branch the way octorock/moblin have.
    #[no_panic]
    fn update_boss1(&mut self, idx: usize, e: &mut Entity) -> bool {
        let _ = idx; // boss1 deals no contact damage itself; laser does.
        e.timer -= 0.5;
        let t = supren_math::floor(e.timer) as i32;
        if e.state == 0 {
            if e.hp <= 0 {
                let (ex, ey) = (e.x, e.y);
                self.destroy_enemy(ex, ey);
                return false;
            }
            let mut s = 0;
            if t % 8 == 0 || t % 10 == 0 {
                s = 1;
            }
            if t % 9 == 0 {
                s = 2;
            }
            if let EntityKind::Boss1 { ref mut soff } = e.kind {
                *soff = s;
            }
            if t == 0 {
                e.timer = 11.0;
            }
        } else {
            if let EntityKind::Boss1 { ref mut soff } = e.kind {
                *soff = 0;
            }
            if t == 0 {
                e.state = 0;
            }
        }
        true
    }

    // ── Boss2 (snake boss) ────────────────────────────────────────────────

    /// Ported directly from `boss2(x,y)`'s `.update` closure
    /// (`picozelda.p8:1596-1620`) — fixed per-direction diagonal
    /// velocity/flip lookup tables (a true "bouncing snake" — 4 fixed
    /// diagonals, re-picked only when `applycol` zeroes an axis on wall
    /// contact), not the earlier pass's invented "chase toward the
    /// player's x/y" logic. Also no `keepbounds` call at all in the
    /// source (an earlier pass added one) — only wall collision via
    /// `applycol` constrains it. The trailing-position ring buffer
    /// (`lastx`/`lasty`, used by `draw_entity`'s afterimage sprites) is
    /// Lua's `add(...)`-at-the-end / `deli(...,1)`-from-the-front, i.e.
    /// **oldest sample at index 0, newest at the last index** — an
    /// earlier pass here shifted the *other* direction (newest at index
    /// 0), which would have shown the afterimages in the wrong positions
    /// relative to the main sprite.
    #[no_panic]
    fn update_boss2(&mut self, idx: usize, e: &mut Entity) -> bool {
        if let EntityKind::Boss2 {
            ref mut lastx,
            ref mut lasty,
        } = e.kind
        {
            for i in 0..5 {
                lastx[i] = lastx[i + 1];
                lasty[i] = lasty[i + 1];
            }
            lastx[5] = e.x;
            lasty[5] = e.y;
        }
        // Same "hp<=0 doesn't short-circuit" fall-through as
        // `update_octorock` (see its own doc comment).
        let dead = e.hp <= 0;
        if dead {
            let (ex, ey) = (e.x, e.y);
            self.destroy_enemy(ex, ey);
        }
        self.checkdamage(idx);
        match e.state {
            0 => {
                const HSP: [f32; 4] = [1.0, 1.0, -1.0, -1.0];
                const VSP: [f32; 4] = [-1.5, 1.5, 1.5, -1.5];
                const HFLIP: [bool; 4] = [false, false, true, true];
                const VFLIP: [bool; 4] = [false, true, true, false];
                let d = e.direction.rem_euclid(4) as usize;
                e.hsp = HSP[d];
                e.vsp = VSP[d];
                e.hflip = HFLIP[d];
                e.vflip = VFLIP[d];
                self.applycol(e, true);
                if e.vsp == 0.0 || e.hsp == 0.0 {
                    e.direction = supren_math::floor(self.rnd(4.0)) as i32;
                }
            }
            2 => {
                e.timer -= 1.0;
                e.direction = supren_math::floor(self.rnd(4.0)) as i32;
                if e.timer == 0.0 {
                    e.state = 0;
                }
            }
            _ => {}
        }
        !dead
    }

    // ── Laser ────────────────────────────────────────────────────────────

    /// `laser(other)`'s `.update` closure (`picozelda.p8:1576-1580`):
    /// deals contact damage to the player every frame (its bbox spans
    /// the full screen width), self-deletes once `other` (boss1) is
    /// dead, and otherwise just bounces vertically between y=7 and y=57
    /// — no x movement, no timer countdown, no wall/bounds collision at
    /// all (an earlier pass here invented all of that, plus a
    /// homing-toward-the-player velocity that doesn't exist in the
    /// source — the real laser's `x` never moves from 0).
    #[no_panic]
    fn update_laser(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.checkdamage(idx);
        let EntityKind::Laser { other_idx } = e.kind else {
            return false;
        };
        // Source holds a genuine reference to the boss table (`other`),
        // so `other.hp` always reads the *same* object. This port only
        // has a pool index — if the boss's slot is ever freed (removed)
        // and later reused by an unrelated entity before this laser's
        // own removal is processed, checking `hp > 0` alone would read
        // that unrelated entity's hp instead, potentially keeping this
        // laser alive indefinitely pointed at the wrong thing. Requiring
        // the slot to still hold a `Boss1` closes that window: a reused
        // slot holds a different `EntityKind`, which reports "boss is
        // gone" correctly regardless of the new occupant's hp.
        let boss_alive = self
            .entities
            .get(other_idx)
            .is_some_and(|o| o.hp > 0 && matches!(o.kind, EntityKind::Boss1 { .. }));
        if !boss_alive {
            return false;
        }
        e.y += e.vsp;
        if e.y > 57.0 || e.y < 7.0 {
            e.vsp *= -1.0;
        }
        true
    }

    // ── Spike ────────────────────────────────────────────────────────────

    /// Ported directly from `spike(x,y)`'s `.update` closure
    /// (`picozelda.p8:1425-1479`) — a 3-state lunge trap, not the moblin
    /// clone an earlier pass here mistakenly spawned instead (`sp=136`,
    /// `EntityKind::Moblin`, using moblin's own wait/move/hitstun AI —
    /// spike has none of that). States: 0 = watching two perpendicular
    /// "tripwire" strips (a wide horizontal band and a tall vertical
    /// band centered on the spike) for the player's bounding box, 1 =
    /// lunging at speed 2 along whichever axis tripped, 2 = returning to
    /// the origin point (`sx`/`sy`) at speed 1. `name` is
    /// `EntityName::Spike`, not `Enemy` — the source's own
    /// `enemy.name = "spike"` override, which (like the boss1 laser)
    /// makes it immune to sword hits (`ckenemydmg` only ever targets
    /// `name == "enemy"`) and invisible to "no enemies left" room
    /// triggers (`ckforenemies`/`no_enemies` also only check
    /// `name == "enemy"`) — both intentional, matching a spike trap
    /// being an indestructible environmental hazard, not a foe to clear.
    #[no_panic]
    fn update_spike(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.checkdamage(idx);
        let (sx, sy) = match e.kind {
            EntityKind::Spike { sx, sy } => (sx, sy),
            _ => (e.x, e.y),
        };
        match e.state {
            0 => {
                let Some(p) = self.entities.get(0) else {
                    return true;
                };
                let (px, py) = (p.x, p.y);
                let (pl, pt, pr, pb) = PicoZeldaGame::getbbox(p);
                // Horizontal tripwire: a wide band at spike's row.
                let (bl, bt, br, bb) = (e.x - 64.0, e.y, e.x + 64.0, e.y + 8.0);
                if PicoZeldaGame::boxcol(bl, bt, br, bb, pl, pt, pr, pb) {
                    e.state = 1;
                    e.vsp = 0.0;
                    e.hsp = if e.x > px { -2.0 } else { 2.0 };
                }
                // Vertical tripwire: a tall band at spike's column.
                let (bl, bt, br, bb) = (e.x, e.y - 64.0, e.x + 8.0, e.y + 64.0);
                if PicoZeldaGame::boxcol(bl, bt, br, bb, pl, pt, pr, pb) {
                    e.state = 1;
                    e.hsp = 0.0;
                    e.vsp = if e.y > py { -2.0 } else { 2.0 };
                }
            }
            1 => {
                // `colcheck`'s "enemy" branch (blocks on solid *or*
                // hazard) only applies when `this.name == "enemy"`
                // (`picozelda.p8:356-362`) — spike's own name is
                // literally `"spike"` (`picozelda.p8:1431`), so it takes
                // colcheck's generic branch instead: blocks on solid
                // tiles only (hazard tiles never block it, since its `z`
                // is always 0). An earlier pass here passed `is_enemy:
                // true` here, making spikes incorrectly stop dead at
                // pit/hazard edges instead of lunging straight over them
                // like the source.
                self.applycol(e, false);
                if e.hsp == 0.0 && e.vsp == 0.0 {
                    e.state = 2;
                }
            }
            2 => {
                // Two separate unconditional `if`s in the source, not an
                // if/elseif — if an axis already equals its origin
                // exactly, that axis's velocity is left untouched rather
                // than explicitly zeroed. Faithful, not simplified.
                if sx > e.x {
                    e.hsp = 1.0;
                }
                if sy > e.y {
                    e.vsp = 1.0;
                }
                if sx < e.x {
                    e.hsp = -1.0;
                }
                if sy < e.y {
                    e.vsp = -1.0;
                }
                // Same `is_enemy: false` reasoning as the state-1 lunge
                // above — spike is not named "enemy".
                self.applycol(e, false);
                if (e.hsp == 0.0 && e.vsp == 0.0) || (sx == e.x && sy == e.y) {
                    e.state = 0;
                    if let EntityKind::Spike {
                        sx: ref mut nsx,
                        sy: ref mut nsy,
                    } = e.kind
                    {
                        *nsx = e.x;
                        *nsy = e.y;
                    }
                }
            }
            _ => {}
        }
        true
    }

    // ── Enemy shared helpers ─────────────────────────────────────────────
    //
    // Ported directly from picozelda.p8's own shared enemy functions
    // (waitran/moveenemy/movekeese/getclose/damageenemy/destroyenemy/
    // octodraw/twospenemy) — an earlier pass here reinvented these with
    // different signatures/semantics (an invented `prob` parameter on
    // `waitran`, a "chase the player" `move_keese` where the source's
    // `movekeese` is actually undirected/erratic, `get_close` setting a
    // `state = 3` that doesn't exist in the source's keese state machine
    // at all, etc.) — every enemy built on top of them inherited that
    // drift. Re-verified line-by-line against the source this round.

    /// `waitran(this)` — while waiting, re-picks a random direction and
    /// transitions to the "move" state (1) every 12 frames. Unconditional
    /// (no probability gate — the Lua source's `waitran` takes only
    /// `this`, nothing else).
    #[no_panic]
    fn waitran(&mut self, e: &mut Entity) {
        e.hsp = 0.0;
        e.vsp = 0.0;
        if e.timer == 0.0 {
            e.state = 1;
            e.timer = 12.0;
            e.direction = supren_math::floor(self.rnd(4.0)) as i32;
        }
        e.timer -= 1.0;
    }

    /// `moveenemy(this, sp)` — moves in `this.direction` at speed `sp`
    /// for 12 frames, then reverts to the "wait" state (0).
    #[no_panic]
    fn move_enemy(&mut self, e: &mut Entity, sp: f32) {
        if e.timer == 0.0 {
            e.state = 0;
            e.timer = 12.0;
        }
        e.hsp = 0.0;
        e.vsp = 0.0;
        match e.direction {
            0 => e.hsp = sp,
            2 => e.hsp = -sp,
            3 => e.vsp = sp,
            1 => e.vsp = -sp,
            _ => {}
        }
        self.applycol(e, true);
        PicoZeldaGame::keepbounds(e);
        e.timer -= 1.0;
    }

    /// `movekeese(this)` — erratic/undirected movement: every 12 frames
    /// re-picks one of 4 fixed diagonal directions and drifts that way at
    /// half a pixel/frame, ignoring collision entirely (no `applycol`
    /// call in the source) — keese are meant to fly through walls.
    #[no_panic]
    fn move_keese(&mut self, e: &mut Entity) {
        if e.timer == 0.0 {
            e.direction = supren_math::floor(self.rnd(4.0)) as i32;
            e.timer = 12.0;
        }
        const HS: [f32; 4] = [1.0, 1.0, -1.0, -1.0];
        const VS: [f32; 4] = [1.0, -1.0, -1.0, 1.0];
        let d = e.direction.rem_euclid(4) as usize;
        e.hsp = HS[d];
        e.vsp = VS[d];
        e.x += e.hsp / 2.0;
        e.y += e.vsp / 2.0;
        PicoZeldaGame::keepbounds(e);
        e.timer -= 1.0;
    }

    /// `getclose(this)` — only ever called by keese: if the player's
    /// bounding box overlaps an 8px-padded region around the enemy,
    /// transitions to the "move" state (1) — not state 3 (an earlier
    /// pass here used 3, a value that doesn't correspond to anything in
    /// keese's own 2-state `update` dispatch, effectively freezing it).
    #[no_panic]
    fn get_close(&mut self, e: &mut Entity) {
        let Some(p) = self.entities.get(0) else {
            return;
        };
        let (pl, pt, pr, pb) = PicoZeldaGame::getbbox(p);
        let (el, et, er, eb) = (e.x - 8.0, e.y - 8.0, e.x + 16.0, e.y + 16.0);
        if PicoZeldaGame::boxcol(el, et, er, eb, pl, pt, pr, pb) {
            e.state = 1;
        }
    }

    /// `damageenemy(this)` — generic hitstun handler: keeps applying
    /// collision/bounds while counting `timer` down from 12, then reverts
    /// to state 0.
    #[no_panic]
    fn damage_enemy(&mut self, e: &mut Entity) {
        self.applycol(e, true);
        PicoZeldaGame::keepbounds(e);
        e.timer -= 1.0;
        if e.timer == 0.0 {
            e.state = 0;
            e.timer = 12.0;
        }
    }

    /// `destroyenemy(this)` — exactly one debris (sprite 177, matching
    /// the source's `newdebris(this.x,this.y,177)`), 20% (not 30%) chance
    /// of a heart drop at the enemy's own position (not offset).
    #[no_panic]
    fn destroy_enemy(&mut self, ex: f32, ey: f32) {
        self.spawn_debris(ex, ey, 177);
        if self.rnd(100.0) < 20.0 {
            self.spawn_heartpup(ex, ey);
        }
        self.pending_sfx = Some(5);
    }

    /// `octodraw(this)` — direction-dependent sprite/flip selection for
    /// octorock, run at draw time in the source (not update time), since
    /// it only ever affects how the entity is drawn this frame.
    /// Returns `(sp, hflip, vflip)` rather than mutating `e` in place
    /// (unlike the Lua source's draw-time mutation of `this.sp`/
    /// `this.hflip`/`this.vflip`) — `draw_entity` only has shared access
    /// to entities, and since `octodraw` unconditionally recomputes all
    /// three outputs from just `direction`/`anim` every call, nothing is
    /// lost by not persisting them back onto the entity between frames.
    #[no_panic]
    fn octodraw(&self, e: &Entity) -> (i32, bool, bool) {
        let mut sp = 132;
        let mut hflip = false;
        let mut vflip = false;
        if e.direction == 0 {
            hflip = true;
        }
        if e.direction == 3 {
            vflip = true;
            sp = 134;
        }
        if e.direction == 1 {
            sp = 134;
        }
        if self.anim {
            sp += 1;
        }
        (sp, hflip, vflip)
    }

    /// `twospenemy(this)` — 2-frame animation, no flip ever (used by
    /// keese while actively moving).
    #[no_panic]
    fn twospenemy(e: &Entity, anim: bool, screen: &mut Pico8Screen<'_>) {
        let aon = if anim { 1 } else { 0 };
        PicoZeldaGame::outline_sprite(e.sp + aon, 0, e.x, e.y, false, false, screen);
    }

    #[no_panic]
    fn dir_to_vel(&self, dir: i32) -> (f32, f32) {
        match dir {
            0 => (1.0, 0.0),
            2 => (-1.0, 0.0),
            1 => (0.0, -1.0),
            3 => (0.0, 1.0),
            _ => (1.0, 0.0),
        }
    }

    // ── Spawn helpers ────────────────────────────────────────────────────

    #[no_panic]
    pub fn spawn_sword(&mut self, px: f32, py: f32, direction: i32) {
        let e = Entity {
            alive: true,
            x: px,
            y: py,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 163,
            hp: 100,
            state: 0,
            timer: 0.0,
            direction,
            hflip: false,
            vflip: false,
            name: EntityName::Sword,
            kind: EntityKind::Sword(SwordData {
                player_idx: 0,
                xoff: 0.0,
                yoff: 0.0,
            }),
        };
        self.entities.add(e);
        self.pending_sfx = Some(4);
    }

    /// `newheld(sp,player)` (`picozelda.p8:835-861`): spawns at exactly
    /// `player.x, player.y - 8` — an earlier pass here used `+1.0,-6.0`,
    /// a small but real positional offset (every lifted rock/pot render
    /// a few pixels off from directly above the player).
    #[no_panic]
    pub fn spawn_held(&mut self, sp: i32, px: f32, py: f32) {
        let e = Entity {
            alive: true,
            x: px,
            y: py - 8.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Held { sp },
        };
        self.entities.add(e);
        self.pending_sfx = Some(11);
    }

    /// `project(x, y, direction, sp)` — an enemy-fired shot (only ever
    /// called by octorock's `projstate`). Velocity is fixed at spawn time
    /// (1.5px/frame in `direction`, matching the source's `hd`/`vd`
    /// tables scaled by 1.5), not the entity's own `direction` field
    /// re-read each frame — the projectile's direction never changes
    /// after spawn anyway, so this is equivalent to the source's
    /// per-frame recompute.
    ///
    /// Distinct from the Lua source's *other* projectile constructor,
    /// `newproj` (a player-thrown item, arcing on `z`, different speed/
    /// collision) — that one isn't wired up to any spawn path in this
    /// port yet (the player's carry-and-throw mechanic is a separate,
    /// pre-existing gap, not part of the enemy-AI rework this fixes).
    #[no_panic]
    pub fn spawn_proj(&mut self, x: f32, y: f32, direction: i32, sp: i32) {
        let (dx, dy) = self.dir_to_vel(direction);
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: dx * 1.5,
            vsp: dy * 1.5,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp,
            hp: 10,
            state: 0,
            timer: 12.0,
            direction,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Proj { sp },
        };
        self.entities.add(e);
    }

    /// `newdebris(x,y,sp)` (`picozelda.p8:902-921`) — `timer` starts at
    /// 0 (counts *up* to 8, see `update_debris`), and `x,y` is a fixed
    /// origin the entity never moves from. An earlier pass here also
    /// gave it a random initial offset/velocity that doesn't exist in
    /// source.
    #[no_panic]
    pub fn spawn_debris(&mut self, x: f32, y: f32, sp: i32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Debris { sp },
        };
        self.entities.add(e);
        self.pending_sfx = Some(3);
    }

    /// `newblock(x,y,player)` (`picozelda.p8:1773-1795`): speed 1, not
    /// 0.5 — an earlier pass here halved it (the direction mapping
    /// itself, `dir 0/2 = ±hsp, dir 1/3 = ±vsp` with `dir==1` meaning
    /// *down* and `dir==3` meaning *up*, was already correct — that's
    /// the *player's own* direction convention (`getinput()`,
    /// `picozelda.p8:655-680`), which is the opposite sense from
    /// `dir_to_vel`'s enemy-side convention (`moveenemy`'s `dir==1` is
    /// *up*). Both conventions genuinely coexist in the source itself —
    /// not a bug to unify, just two different systems that happen to
    /// number directions differently).
    #[no_panic]
    pub fn spawn_block(&mut self, x: f32, y: f32, direction: i32) {
        let (hsp, vsp) = match direction {
            0 => (1.0, 0.0),
            2 => (-1.0, 0.0),
            1 => (0.0, 1.0),
            3 => (0.0, -1.0),
            _ => (0.0, 0.0),
        };
        let e = Entity {
            alive: true,
            x,
            y,
            hsp,
            vsp,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp: 28,
            hp: 1,
            state: 0,
            timer: 8.0,
            direction,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Block { sx: x, sy: y },
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_door(&mut self, x: f32, y: f32, mgo: i32, pgox: f32, pgoy: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp: 0,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Door { mgo, pgox, pgoy },
        };
        self.entities.add(e);
    }

    /// `addnpc(sp,st)` (`picozelda.p8:1000-1011`) — scans the current
    /// room's tile-local `0..8` grid for the NPC marker tile (id 169)
    /// via `spcheck`, and spawns the NPC there (no explicit action —
    /// `addnpc`'s own callers only ever pass text, matching
    /// `NpcAction::None`). This was entirely missing — the room scripts
    /// that use `addnpc` instead of a direct `newnpc(x,y,sp)` call rely
    /// on the room's own marker tile for placement, so without this scan
    /// those NPCs simply never spawned anywhere.
    #[no_panic]
    pub fn addnpc(&mut self, sp: i32, text: &'static str) {
        for xi in 0..8i32 {
            for yi in 0..8i32 {
                if self.spcheck(xi as f32 * 8.0, yi as f32 * 8.0) == 169 {
                    self.spawn_npc(
                        sp,
                        xi as f32 * 8.0,
                        yi as f32 * 8.0,
                        text,
                        super::game::NpcAction::None,
                    );
                    return;
                }
            }
        }
    }

    #[no_panic]
    pub fn spawn_npc(
        &mut self,
        sp: i32,
        x: f32,
        y: f32,
        text: &'static str,
        action: super::game::NpcAction,
    ) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Npc,
            kind: EntityKind::Npc { text, action },
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_text(&mut self, st: &'static str) {
        self.pause = true;
        let e = Entity {
            alive: true,
            x: 0.0,
            y: 0.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 0.0,
            bb: 0.0,
            sp: 0,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Text,
            kind: EntityKind::Text { st },
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_noenemies(&mut self, action: NoEnemiesAction) {
        let e = Entity {
            alive: true,
            x: 0.0,
            y: 0.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 0.0,
            bb: 0.0,
            sp: 0,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::NoEnemies { action },
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_blocktrigger(&mut self, bx: f32, by: f32, action: BlockTriggerAction) {
        let e = Entity {
            alive: true,
            x: bx,
            y: by,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp: 0,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::BlockTrigger { bx, by, action },
        };
        self.entities.add(e);
    }

    /// `pickup(x,y,sp)` (`picozelda.p8:1810-1832`): full 8×8 bounding
    /// box (`bl,bt=0`, `br,bb=8`), not the 1..7 inset every enemy uses —
    /// pickups are meant to be easy to walk into. `z` is the spawn-pop
    /// height (0 for small keys, 4 for most other pickups per each
    /// caller's own `this.z = ...` line — passed in here, not
    /// hardcoded).
    #[no_panic]
    fn spawn_pickup(&mut self, sp: i32, x: f32, y: f32, z: f32, action: PickupAction, sfx: u8) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Pickup(PickupData { action, sfx }),
        };
        self.entities.add(e);
    }

    /// `smallkey(x,y,place)` (`picozelda.p8:1833-1845`): sprite 161,
    /// `z=0` (no spawn-pop), plus a sprite-177 debris poof — an earlier
    /// pass here had the right sprite id but no debris and (via the
    /// shared `spawn_pickup` bug) a broken `z`.
    #[no_panic]
    pub fn spawn_smallkey(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 {
            return;
        }
        self.spawn_debris(x, y, 177);
        self.spawn_pickup(161, x, y, 0.0, PickupAction::SmallKey { place }, 14);
    }

    /// `bigheart(x,y,place)` (`picozelda.p8:1863-1879`): sprite 176,
    /// `z=4`, plus a sprite-177 debris poof.
    #[no_panic]
    pub fn spawn_bigheart(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 {
            return;
        }
        self.spawn_debris(x, y, 177);
        self.spawn_pickup(176, x, y, 4.0, PickupAction::BigHeart { place }, 14);
    }

    /// `heartpup(x,y)` (`picozelda.p8:1883-1895`): sprite 178 — an
    /// earlier pass here used 175 (wrong).
    #[no_panic]
    pub fn spawn_heartpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(178, x, y, 4.0, PickupAction::Heart, 7);
    }

    /// `rocpup(x,y)` (`picozelda.p8:1897-1906`): sprite 180 — an earlier
    /// pass here used 158 (wrong).
    #[no_panic]
    pub fn spawn_rocpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(180, x, y, 4.0, PickupAction::RocFeather, 14);
    }

    /// `powpup(x,y)` (`picozelda.p8:1908-1917`): sprite 181 — an earlier
    /// pass here used 159 (wrong).
    #[no_panic]
    pub fn spawn_powpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(181, x, y, 4.0, PickupAction::PowerBracelet, 14);
    }

    /// `flippup(x,y)` (`picozelda.p8:1919-1929`): sprite 185 (an earlier
    /// pass here used 160), plus the source's own `if hasflips==1 then
    /// return` guard (an earlier pass here was missing it entirely, so
    /// a second flippers pickup would spawn/be collectible even after
    /// already having them).
    #[no_panic]
    pub fn spawn_flippup(&mut self, x: f32, y: f32) {
        if self.save.has_flips == 1 {
            return;
        }
        self.spawn_pickup(185, x, y, 4.0, PickupAction::Flippers, 14);
    }

    /// `orepup(x,y,place)` (`picozelda.p8:1931-1941`): sprite 139 — an
    /// earlier pass here used 173 (wrong).
    #[no_panic]
    pub fn spawn_orepup(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 {
            return;
        }
        self.spawn_pickup(139, x, y, 4.0, PickupAction::OrePickup { place }, 14);
    }

    /// `triforce()` (`picozelda.p8:1847-1861`): takes **no** position
    /// args in the source — always spawns at the fixed room-center point
    /// `(28,28)` — and its sprite is 154 (an earlier pass here spawned
    /// it at a caller-supplied position with sprite 179, plus an
    /// invented `anim`-based sprite toggle in `update_triforce` that
    /// doesn't exist in the source; the real "shimmer" is the two pulsing
    /// halo circles + sine-bob drawn around the fixed sprite — see
    /// `draw_entity`'s own `Triforce` arm).
    #[no_panic]
    pub fn spawn_triforce(&mut self) {
        let e = Entity {
            alive: true,
            x: 28.0,
            y: 28.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 154,
            hp: 1,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Triforce { ftimer: 0.0 },
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_octorock(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 132,
            hp: 2,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Octorock,
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_keese(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 136,
            hp: 1,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Keese,
        };
        self.entities.add(e);
    }

    #[no_panic]
    pub fn spawn_moblin(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 128,
            hp: 4,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Moblin,
        };
        self.entities.add(e);
    }

    /// `spike(x,y)` (`picozelda.p8:1425-1479`): `buildenemy(144,50)`,
    /// `name` overridden to `"spike"` (`EntityName::Spike`, not
    /// `Enemy`), origin point `sx,sy` initialized to the spawn position.
    #[no_panic]
    pub fn spawn_spike(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 144,
            hp: 50,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Spike,
            kind: EntityKind::Spike { sx: x, sy: y },
        };
        self.entities.add(e);
    }

    /// `boss1(x,y)` (`picozelda.p8:1539-1564`): `buildenemy(141,4)`, then
    /// `laser(enemy)` spawns the companion hazard beam once, immediately
    /// — not periodically re-spawned from `update_boss1`.
    #[no_panic]
    pub fn spawn_boss1(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 141,
            hp: 4,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Boss1 { soff: 0 },
        };
        if let Some(boss_idx) = self.entities.add(e) {
            self.spawn_laser(boss_idx);
        }
    }

    /// `boss2(x,y)` (`picozelda.p8:1487-1536`): `buildenemy(155,5)`,
    /// default bounding box (7,7 — an earlier pass here used 15,15),
    /// random initial direction (`flr(rnd(4))`, not always 0).
    #[no_panic]
    pub fn spawn_boss2(&mut self, x: f32, y: f32) {
        let direction = supren_math::floor(self.rnd(4.0)) as i32;
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 155,
            hp: 5,
            state: 0,
            timer: 12.0,
            direction,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Boss2 {
                lastx: [x; 6],
                lasty: [y; 6],
            },
        };
        self.entities.add(e);
    }

    /// `laser(other)` (`picozelda.p8:1567-1589`) — spawned exactly once,
    /// alongside `other` (boss1), not periodically re-spawned. A
    /// full-width horizontal hazard beam: `x` is always 0 and the huge
    /// `br=64` bounding box (vs. `buildenemy`'s default 7) is what makes
    /// it span the whole screen; it only ever moves vertically, bouncing
    /// between y=7 and y=57. `name` is the source's own odd literal
    /// `"name"` (not `"enemy"`) — deliberately not `EntityName::Enemy`,
    /// so `ckenemydmg` (which only ever targets `name=="enemy"`) can
    /// never register a sword hit against it; `hp=1000` is source-exact
    /// too (effectively unkillable directly).
    #[no_panic]
    fn spawn_laser(&mut self, boss_idx: usize) {
        let y = supren_math::floor(self.rnd(8.0)) + 16.0;
        let vsp = self.rnd(1.0) + 0.5;
        let e = Entity {
            alive: true,
            x: 0.0,
            y,
            hsp: 0.0,
            vsp,
            z: 0.0,
            bl: 1.0,
            bt: 4.0,
            br: 64.0,
            bb: 5.0,
            sp: 0,
            hp: 1000,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Laser {
                other_idx: boss_idx,
            },
        };
        self.entities.add(e);
    }
}

#[cfg(test)]
mod enemy_ai_tests {
    use super::*;

    fn game_with_player() -> PicoZeldaGame {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g
    }

    // ── octodraw ─────────────────────────────────────────────────────────

    #[test]
    fn octodraw_matches_lua_direction_table() {
        let g = PicoZeldaGame::new();
        let mut e = Entity {
            alive: true,
            x: 0.0,
            y: 0.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 1.0,
            br: 7.0,
            bb: 7.0,
            sp: 132,
            hp: 2,
            state: 0,
            timer: 12.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Octorock,
        };
        e.direction = 0;
        assert_eq!(g.octodraw(&e), (132, true, false));
        e.direction = 1;
        assert_eq!(g.octodraw(&e), (134, false, false));
        e.direction = 2;
        assert_eq!(g.octodraw(&e), (132, false, false));
        e.direction = 3;
        assert_eq!(g.octodraw(&e), (134, false, true));
    }

    // ── octorock ─────────────────────────────────────────────────────────

    #[test]
    fn octorock_state_stays_within_the_real_4_state_machine() {
        let mut g = game_with_player();
        g.spawn_octorock(30.0, 30.0);
        let idx = g.entities.count - 1;
        for _ in 0..2000 {
            let mut e = g.entities.get(idx).cloned().unwrap();
            let keep = g.update_octorock(idx, &mut e);
            assert!(
                (0..=3).contains(&e.state),
                "octorock must only ever be in states 0-3, got {}",
                e.state
            );
            if !keep {
                break;
            }
            g.entities.slots[idx] = Some(e);
        }
    }

    #[test]
    fn spawn_octorock_matches_buildenemy_132_2() {
        let mut g = PicoZeldaGame::new();
        g.spawn_octorock(10.0, 10.0);
        let e = g.entities.get(g.entities.count - 1).unwrap();
        assert_eq!(e.sp, 132);
        assert_eq!(e.hp, 2);
        assert_eq!(e.name, EntityName::Enemy);
    }

    // ── keese ────────────────────────────────────────────────────────────

    #[test]
    fn spawn_keese_matches_buildenemy_136_1() {
        let mut g = PicoZeldaGame::new();
        g.spawn_keese(10.0, 10.0);
        let e = g.entities.get(g.entities.count - 1).unwrap();
        assert_eq!(e.sp, 136);
        assert_eq!(e.hp, 1);
    }

    #[test]
    fn keese_never_enters_the_invented_state_3() {
        let mut g = game_with_player();
        g.spawn_keese(30.0, 30.0);
        let idx = g.entities.count - 1;
        for _ in 0..500 {
            let mut e = g.entities.get(idx).cloned().unwrap();
            g.update_keese(idx, &mut e);
            assert!(
                e.state == 0 || e.state == 1,
                "keese's own update only ever dispatches on state 0/1, got {}",
                e.state
            );
            g.entities.slots[idx] = Some(e);
        }
    }

    // ── moblin ───────────────────────────────────────────────────────────

    #[test]
    fn spawn_moblin_matches_buildenemy_128_4() {
        let mut g = PicoZeldaGame::new();
        g.spawn_moblin(10.0, 10.0);
        let e = g.entities.get(g.entities.count - 1).unwrap();
        assert_eq!(e.sp, 128);
        assert_eq!(e.hp, 4);
    }

    #[test]
    fn moblin_update_never_touches_sp_or_hflip() {
        // moblin's own `.update` never reassigns `sp`/`hflip` in the
        // source — that's entirely `get_4way_spr`'s job at draw time.
        let mut g = game_with_player();
        g.spawn_moblin(30.0, 30.0);
        let idx = g.entities.count - 1;
        for _ in 0..100 {
            let mut e = g.entities.get(idx).cloned().unwrap();
            g.update_moblin(idx, &mut e);
            assert_eq!(e.sp, 128, "moblin's own sp must never change");
            assert!(!e.hflip, "moblin's own hflip must never change");
            g.entities.slots[idx] = Some(e);
        }
    }

    // ── boss1 + laser ────────────────────────────────────────────────────

    #[test]
    fn spawn_boss1_also_spawns_exactly_one_laser() {
        let mut g = PicoZeldaGame::new();
        let before = g.entities.count;
        g.spawn_boss1(30.0, 30.0);
        assert_eq!(g.entities.count, before + 2, "boss1 + one laser");
        let laser_count = g
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Laser { .. }))
            .count();
        assert_eq!(laser_count, 1);
    }

    /// Regression test: source's `if (this.hp<=0) destroyenemy(this)` is
    /// a one-line `if` with no `then`/`end` — it does not return early,
    /// so an octorock killed on the exact frame it was about to shoot
    /// (state 3) still fires its shot before being removed. An earlier
    /// pass here returned immediately after `destroy_enemy`, silently
    /// dropping that last shot.
    #[test]
    fn octorock_still_fires_its_shot_on_the_frame_it_dies() {
        let mut g = game_with_player();
        g.spawn_octorock(20.0, 20.0);
        let idx = g
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Octorock))
            .map(|(i, _)| i)
            .unwrap();
        let mut e = g.entities.get(idx).cloned().unwrap();
        e.hp = 0;
        e.state = 3;
        let before = g.entities.count;
        let keep = g.update_octorock(idx, &mut e);
        assert!(!keep, "the dying octorock must still be removed");
        assert!(
            g.entities.count > before,
            "the shot (a Proj entity) must still spawn on the death frame"
        );
    }

    /// A `Proj`'s `checkdamage` (source: `fget(...,0) or checkdamage(
    /// this,1)`) must short-circuit on a wall hit, matching Lua's `or` —
    /// an earlier pass here called both unconditionally, so a
    /// wall-impact frame could still deal player damage it shouldn't.
    #[test]
    fn proj_hitting_a_wall_does_not_also_damage_the_player() {
        let mut g = game_with_player();
        // Solid wall tile directly ahead; player standing right there
        // too (contrived, but isolates the short-circuit specifically).
        let (wx, wy) = (g.mapx + 3, g.mapy + 3);
        g.mset(wx, wy, 64); // tile 64 has the solid flag (fget bit 0)
        assert!(g.fget(g.mget(wx, wy), 0), "tile 64 must be solid");
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 24.0;
            p.y = 24.0;
            p.hp = 3;
        }
        g.spawn_proj(24.0, 24.0, 0, 160);
        let idx = g.entities.count - 1;
        let mut e = g.entities.get(idx).cloned().unwrap();
        e.hsp = 0.0;
        e.vsp = 0.0; // stay put, right on the wall tile
        g.update_proj(idx, &mut e);
        let hp_after = g.entities.get(0).unwrap().hp;
        assert_eq!(hp_after, 3, "wall hit must not also trigger player damage");
    }

    /// Regression test: `update_laser`'s boss-liveness check must not
    /// be fooled by an unrelated entity reusing the dead boss's pool
    /// slot — an earlier pass here checked only `hp > 0` on the stored
    /// index, which a same-slot, unrelated, positive-hp entity would
    /// satisfy, keeping the laser alive indefinitely pointed at the
    /// wrong thing.
    #[test]
    fn laser_stops_once_its_slot_is_reused_by_an_unrelated_entity() {
        let mut g = game_with_player();
        g.spawn_boss1(20.0, 20.0);
        let boss_idx = g
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Boss1 { .. }))
            .map(|(i, _)| i)
            .unwrap();
        let laser_idx = g
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Laser { .. }))
            .map(|(i, _)| i)
            .unwrap();
        // Kill and remove the boss, freeing its slot.
        g.entities.slots[boss_idx] = None;
        // A different, unrelated, alive entity reuses that exact slot.
        g.entities.slots[boss_idx] = Some(Entity {
            alive: true,
            x: 0.0,
            y: 0.0,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 0.0,
            bt: 0.0,
            br: 8.0,
            bb: 8.0,
            sp: 1,
            hp: 5,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Debris { sp: 1 },
        });
        let mut e = g.entities.get(laser_idx).cloned().unwrap();
        let keep = g.update_laser(laser_idx, &mut e);
        assert!(
            !keep,
            "the laser must recognize its boss is gone, not track the impostor"
        );
    }

    /// Regression test: `checkcolent`'s search stops at the *first*
    /// bbox-overlapping `"enemy"`, regardless of its state — the
    /// state==2 check only gates what `ckenemydmg` does with that one
    /// result, it never makes the search skip ahead to a different
    /// enemy. If the sword overlaps an already-hitstunned enemy and a
    /// fresh one at the same position, source deals no damage that
    /// frame at all (blocked by the first, hitstunned one) — an earlier
    /// pass here filtered state==2 out of the search itself, so it
    /// would go on to damage the second (fresh) enemy instead.
    #[test]
    fn ckenemydmg_stops_at_a_hitstunned_enemy_instead_of_hitting_the_next_one() {
        let mut g = game_with_player();
        g.spawn_moblin(20.0, 20.0);
        let hitstunned_idx = g.entities.count - 1;
        if let Some(e) = g.entities.get_mut(hitstunned_idx) {
            e.state = 2;
        }
        g.spawn_moblin(20.0, 20.0); // exact same position: both overlap
        let fresh_idx = g.entities.count - 1;
        let fresh_hp_before = g.entities.get(fresh_idx).unwrap().hp;
        g.spawn_sword(20.0, 20.0, 0);
        let sword_idx = g.entities.count - 1;
        let hit = g.ckenemydmg(sword_idx, 1);
        assert_eq!(
            hit, None,
            "source deals no damage when blocked by the first match"
        );
        assert_eq!(
            g.entities.get(fresh_idx).unwrap().hp,
            fresh_hp_before,
            "the fresh enemy behind the hitstunned one must not take damage"
        );
    }

    #[test]
    fn boss1_never_moves_even_with_the_player_adjacent() {
        let mut g = game_with_player();
        g.spawn_boss1(30.0, 30.0);
        let boss_idx = g
            .entities
            .iter()
            .find(|(_, e)| matches!(e.kind, EntityKind::Boss1 { .. }))
            .map(|(i, _)| i)
            .unwrap();
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 30.0;
            p.y = 30.0;
        }
        let (x0, y0) = {
            let e = g.entities.get(boss_idx).unwrap();
            (e.x, e.y)
        };
        for _ in 0..200 {
            let mut e = g.entities.get(boss_idx).cloned().unwrap();
            g.update_boss1(boss_idx, &mut e);
            g.entities.slots[boss_idx] = Some(e);
        }
        let e = g.entities.get(boss_idx).unwrap();
        assert_eq!((e.x, e.y), (x0, y0), "boss1 is a stationary turret");
    }

    // ── boss2 ────────────────────────────────────────────────────────────

    #[test]
    fn spawn_boss2_matches_buildenemy_155_5_default_bbox() {
        let mut g = PicoZeldaGame::new();
        g.spawn_boss2(30.0, 30.0);
        let e = g.entities.get(g.entities.count - 1).unwrap();
        assert_eq!(e.sp, 155);
        assert_eq!(e.hp, 5);
        assert_eq!((e.bl, e.bt, e.br, e.bb), (1.0, 1.0, 7.0, 7.0));
    }

    #[test]
    fn boss2_velocity_matches_the_fixed_diagonal_table() {
        let mut g = game_with_player();
        g.spawn_boss2(30.0, 30.0);
        let idx = g.entities.count - 1;
        let mut e = g.entities.get(idx).cloned().unwrap();
        e.direction = 0;
        e.state = 0;
        g.update_boss2(idx, &mut e);
        assert_eq!((e.hsp, e.vsp), (1.0, -1.5));
        assert!(!e.hflip && !e.vflip);
    }

    // ── spike ────────────────────────────────────────────────────────────

    #[test]
    fn spawn_spike_is_a_real_spike_not_a_moblin() {
        let mut g = PicoZeldaGame::new();
        g.spawn_spike(20.0, 20.0);
        let e = g.entities.get(g.entities.count - 1).unwrap();
        assert_eq!(e.sp, 144);
        assert_eq!(e.hp, 50);
        assert_eq!(e.name, EntityName::Spike);
        assert!(matches!(e.kind, EntityKind::Spike { sx, sy } if sx == 20.0 && sy == 20.0));
    }

    #[test]
    fn spike_lunges_when_player_crosses_its_horizontal_tripwire() {
        let mut g = game_with_player();
        g.spawn_spike(30.0, 30.0);
        let idx = g.entities.count - 1;
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0;
            p.y = 30.0;
        }
        let mut e = g.entities.get(idx).cloned().unwrap();
        g.update_spike(idx, &mut e);
        assert_eq!(
            e.state, 1,
            "player in the horizontal band must trigger a lunge"
        );
        assert_eq!(e.hsp, 2.0, "player is to the right, so spike lunges right");
        assert_eq!(e.vsp, 0.0);
    }

    /// Regression test: spike's Lua `.name` is literally `"spike"`, not
    /// `"enemy"` — `colcheck`'s "also block on hazard tiles" branch only
    /// applies to entities named exactly `"enemy"`. An earlier pass
    /// here passed `is_enemy: true` to spike's own `applycol` calls,
    /// making it incorrectly stop dead at a pit/hazard tile edge instead
    /// of lunging straight over it like the source does.
    #[test]
    fn spike_lunges_straight_over_a_hazard_tile_without_stopping() {
        let mut g = game_with_player();
        g.spawn_spike(20.0, 20.0);
        let idx = g.entities.count - 1;
        // Tile 21 has the hazard flag (fget bit 3) set, no solid flag.
        // Spike's bbox (bl=1,bt=1,br=7,bb=7 from `buildenemy`) spans two
        // tile rows at y=20, so flood a whole band of hazard tiles ahead
        // of it (covering both rows `applycol`'s top/bottom checks can
        // land on, across every column it'll pass through) so the only
        // thing under test is "hazard doesn't block", not accidentally
        // hitting an unrelated real wall tile from the default map.
        for tx in 2..8 {
            for ty in 2..5 {
                g.mset(g.mapx + tx, g.mapy + ty, 21);
            }
        }
        let mut e = g.entities.get(idx).cloned().unwrap();
        e.state = 1;
        e.hsp = 2.0;
        e.vsp = 0.0;
        for _ in 0..8 {
            g.update_spike(idx, &mut e);
        }
        assert!(
            e.x > 30.0,
            "spike must keep lunging across the hazard tile, not stop at it (x={})",
            e.x
        );
    }

    #[test]
    fn spike_is_excluded_from_no_enemies_and_sword_targeting() {
        // Both `ckforenemies`/`no_enemies` and `ckenemydmg`'s
        // `checkcolent(this,"enemy")` only ever match `name == "enemy"`.
        let mut g = PicoZeldaGame::new();
        g.spawn_spike(20.0, 20.0);
        assert!(
            g.entities.no_enemies(),
            "a spike alone must not block a room-cleared check"
        );
    }

    // ── destroy_enemy ────────────────────────────────────────────────────

    #[test]
    fn destroy_enemy_spawns_a_single_sprite_177_debris() {
        let mut g = PicoZeldaGame::new();
        let before = g.entities.count;
        g.destroy_enemy(10.0, 10.0);
        let debris: heapless::Vec<_, 4> = g
            .entities
            .iter()
            .filter(|(_, e)| matches!(e.kind, EntityKind::Debris { sp: 177, .. }))
            .collect();
        assert_eq!(debris.len(), 1, "exactly one sprite-177 debris");
        // Plus, maybe, a heart drop (20% chance) -- either way, count
        // must not exceed debris(1) + heart(1).
        assert!(g.entities.count - before <= 2);
    }

    /// Regression test: `newdebris` has no velocity/gravity — it's a
    /// fixed-origin burst effect, `timer` counting 0..8, deleted at
    /// exactly `timer==8`. An earlier pass here invented a random
    /// initial offset and gravity-driven motion with no basis in
    /// source, moving `e.x`/`e.y` every frame.
    #[test]
    fn debris_never_moves_and_deletes_after_exactly_8_frames() {
        let mut g = PicoZeldaGame::new();
        g.spawn_debris(10.0, 10.0, 126);
        let idx = g.entities.count - 1;
        let mut e = g.entities.get(idx).cloned().unwrap();
        for i in 0..7 {
            assert!(g.update_debris(idx, &mut e), "must survive frame {i}");
            assert_eq!((e.x, e.y), (10.0, 10.0), "debris must never move");
        }
        assert!(!g.update_debris(idx, &mut e), "must delete at timer==8");
    }

    // ── Held item / thrown item ─────────────────────────────────────────

    /// Regression test: releasing a carried block/pot (leaving player
    /// carry-state) must throw it (`newproj`), not just delete the held
    /// entity with nothing spawned in its place — an earlier pass here
    /// had no `ThrownItem`/`newproj` equivalent wired up at all.
    #[test]
    fn releasing_a_held_item_throws_it_instead_of_deleting_silently() {
        let mut g = game_with_player();
        g.spawn_held(135, 32.0, 32.0);
        let held_idx = g.entities.count - 1;
        if let Some(p) = g.entities.get_mut(0) {
            p.state = 3; // carrying
            p.direction = 0; // facing right
        }
        // Still carrying: the held item survives untouched.
        let mut e = g.entities.get(held_idx).cloned().unwrap();
        assert!(g.update_held(held_idx, &mut e));

        // Release (leave carry-state): must throw, not vanish silently.
        if let Some(p) = g.entities.get_mut(0) {
            p.state = 0;
        }
        assert!(
            !g.update_held(held_idx, &mut e),
            "held entity must delete itself"
        );
        let thrown = g
            .entities
            .iter()
            .any(|(_, en)| matches!(en.kind, EntityKind::ThrownItem { sp: 135 }));
        assert!(
            thrown,
            "releasing carry must spawn a ThrownItem, not nothing"
        );
    }

    /// `newproj`'s direction->velocity table (`picozelda.p8:871-876`):
    /// 0=right(+hsp), 1=down(+vsp), 2=left(-hsp), 3=up(-vsp) — the
    /// *player's* own direction convention (0=right/1=down/2=left/3=up,
    /// confirmed via `getinput()`), not the enemy convention used
    /// elsewhere in this port.
    #[test]
    fn thrown_item_velocity_matches_player_direction_table() {
        let mut g = PicoZeldaGame::new();
        let cases = [(0, 1.0, 0.0), (1, 0.0, 1.0), (2, -1.0, 0.0), (3, 0.0, -1.0)];
        for (dir, hsp, vsp) in cases {
            g.spawn_thrown_item(135, 10.0, 10.0, dir);
            let (_, e) = g.entities.iter().last().unwrap();
            assert_eq!((e.hsp, e.vsp), (hsp, vsp), "direction {dir}");
        }
    }

    /// A thrown item must arc (decaying `z`) and land/puff into debris,
    /// not fly forever.
    #[test]
    fn thrown_item_lands_and_turns_into_debris() {
        let mut g = game_with_player();
        g.spawn_thrown_item(135, 10.0, 10.0, 0);
        let idx = g.entities.count - 1;
        let mut e = g.entities.get(idx).cloned().unwrap();
        let mut landed = false;
        for _ in 0..20 {
            if !g.update_thrown_item(idx, &mut e) {
                landed = true;
                break;
            }
        }
        assert!(landed, "thrown item must eventually land (z reaches 0)");
    }
}
