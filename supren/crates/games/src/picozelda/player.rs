/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player state machine — port of the Lua addplayer / movestate / attackstate
//! / jumpstate / carrystate / damagestate / swimstate / fallstate functions.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

use super::game::{Entity, EntityKind, EntityName, PicoZeldaGame, PlayerData};
use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;

impl PicoZeldaGame {
    // ── addplayer ────────────────────────────────────────────────────────

    #[no_panic]
    pub fn add_player(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 4.0,
            br: 7.0,
            bb: 7.0,
            sp: 112,
            hp: 3,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Player,
            kind: EntityKind::Player(PlayerData::new(x, y)),
        };
        self.entities.slots[0] = Some(e);
        if self.entities.count == 0 {
            self.entities.count = 1;
        }
    }

    // ── update_player ────────────────────────────────────────────────────

    /// Called each frame for entity 0. Returns false only to signal game-over.
    #[no_panic]
    pub fn update_player(&mut self) {
        let Some(mut e) = self.entities.slots[0].clone() else {
            return;
        };
        if e.state != 4 {
            e.hsp = 0.0;
            e.vsp = 0.0;
        }
        match e.state {
            0 => self.move_state(&mut e),
            1 => self.attack_state(&mut e),
            2 => self.jump_state(&mut e),
            3 => self.carry_state(&mut e),
            4 => self.damage_state(&mut e),
            5 => self.swim_state(&mut e),
            6 => self.fall_state(&mut e),
            _ => {}
        }
        self.entities.slots[0] = Some(e);
    }

    /// `movestate(this)` (`picozelda.p8:576-597`). One subtlety an
    /// earlier pass here got wrong: the hazard-tile branch (falling into
    /// a pit) does **not** return early in the source — it sets
    /// `state=6`/`timer=8` and then unconditionally falls through to
    /// `getinput`/`getuse`/`applycol`/`checkinteract`/`check_bounds` for
    /// the *same* frame (only the *next* frame actually dispatches to
    /// `fallstate` instead, since the state machine already committed to
    /// `movestate` for this frame before `this.state` changed). An
    /// earlier pass here `return`ed immediately after setting the fall
    /// state, skipping that whole tail — mostly unobservable, but it
    /// does mean e.g. `getuse` (sword/roc-jump) can still fire on the
    /// exact same frame a pit is triggered in the source, silently
    /// overwriting the fall state back to attack/jump. Matching exactly
    /// rather than guessing which divergence is "safe".
    #[no_panic]
    fn move_state(&mut self, e: &mut Entity) {
        let curs = self.spcheck(e.x + 4.0, e.y + 4.0);
        if self.fget(curs, 3) {
            let is_water_with_flips = curs == 21 && self.save.has_flips != 0;
            if !is_water_with_flips {
                e.hp -= 1;
                self.pending_sfx = Some(10);
                e.state = 6;
                e.timer = 8.0;
            }
        }
        e.sp = 112;
        Self::get_input_inner(e, self.btn_held);
        self.get_use(e);
        self.applycol(e, false);
        Self::check_interact_inner(e, self);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
        if self.fget(self.spcheck(e.x + 4.0, e.y + 4.0), 2) && self.save.has_flips != 0 {
            e.state = 5;
            let (ex, ey) = (e.x, e.y);
            self.spawn_debris(ex, ey, 177);
        }
    }

    #[no_panic]
    fn attack_state(&mut self, e: &mut Entity) {
        e.sp = 112;
        self.applycol(e, false);
        if e.timer == 0.0 {
            e.state = 0;
        }
        e.timer -= 1.0;
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

    #[no_panic]
    fn jump_state(&mut self, e: &mut Entity) {
        let jsp = if let EntityKind::Player(ref mut p) = e.kind {
            let j = p.jsp;
            p.jsp -= 0.25;
            j
        } else {
            0.0
        };
        e.z += jsp;
        Self::get_input_inner(e, self.btn_held);
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
        if e.z <= 0.0 {
            e.z = 0.0;
            e.state = 0;
            self.pending_sfx = Some(1);
        }
    }

    #[no_panic]
    fn carry_state(&mut self, e: &mut Entity) {
        e.sp = 120;
        if self.btnp(4) {
            e.state = 0;
        }
        Self::get_input_inner(e, self.btn_held);
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

    #[no_panic]
    fn damage_state(&mut self, e: &mut Entity) {
        if e.timer == 0.0 {
            e.state = 0;
        }
        e.timer -= 1.0;
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

    #[no_panic]
    fn swim_state(&mut self, e: &mut Entity) {
        e.sp = 116;
        Self::get_input_inner(e, self.btn_held);
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
        if !self.fget(self.spcheck(e.x + 4.0, e.y + 4.0), 2) {
            e.state = 0;
        }
    }

    #[no_panic]
    fn fall_state(&mut self, e: &mut Entity) {
        if e.timer == 0.0 {
            e.state = 0;
            if let EntityKind::Player(ref p) = e.kind {
                e.x = p.safex;
                e.y = p.safey;
            }
            return;
        }
        e.timer -= 1.0;
    }

    // ── getinput (reads btn_held bitmask) ────────────────────────────────

    #[no_panic]
    fn get_input_inner(e: &mut Entity, held: u8) {
        let btn = |b: u8| held & (1 << b) != 0;
        if btn(1) {
            e.hsp = 1.0;
            e.direction = 0;
            if let EntityKind::Player(ref mut p) = e.kind {
                p.gx = e.x + 9.0;
                p.gy = e.y + 4.0;
            }
        }
        if btn(0) {
            e.hsp = -1.0;
            e.direction = 2;
            if let EntityKind::Player(ref mut p) = e.kind {
                p.gx = e.x - 1.0;
                p.gy = e.y + 4.0;
            }
        }
        if btn(3) {
            e.vsp = 1.0;
            e.direction = 1;
            if let EntityKind::Player(ref mut p) = e.kind {
                p.gx = e.x + 4.0;
                p.gy = e.y + 9.0;
            }
        }
        if btn(2) {
            e.vsp = -1.0;
            e.direction = 3;
            if let EntityKind::Player(ref mut p) = e.kind {
                p.gx = e.x + 4.0;
                p.gy = e.y - 1.0;
            }
        }
    }

    #[no_panic]
    fn get_use(&mut self, e: &mut Entity) {
        if self.btnp(5) && self.save.has_sword != 0 {
            e.timer = 6.0;
            e.state = 1;
            let (ex, ey, dir) = (e.x, e.y, e.direction);
            self.spawn_sword(ex, ey, dir);
            return;
        }
        let (interact, gx, gy) = if let EntityKind::Player(ref p) = e.kind {
            (p.interact, p.gx, p.gy)
        } else {
            (false, e.x + 4.0, e.y + 4.0)
        };
        if interact {
            if self.btnp(4) {
                let dir = e.direction;
                let (ex, ey) = (e.x, e.y);
                self.interaction(gx, gy, dir, ex, ey, e);
            }
        } else if self.btnp(4) && self.save.has_roc != 0 {
            if let EntityKind::Player(ref mut p) = e.kind {
                p.jsp = 2.0;
            }
            e.state = 2;
            self.pending_sfx = Some(0);
        }
    }

    #[no_panic]
    fn check_interact_inner(e: &mut Entity, g: &PicoZeldaGame) {
        let (gx, gy) = if let EntityKind::Player(ref p) = e.kind {
            (p.gx, p.gy)
        } else {
            (e.x + 4.0, e.y + 4.0)
        };
        let flag = g.fget(g.spcheck(gx, gy), 6);
        if let EntityKind::Player(ref mut p) = e.kind {
            p.interact = flag;
        }
    }

    /// Matches `check_bounds(this)` (`picozelda.p8:554-571`) exactly —
    /// **exact equality**, not `>=`/`<=`. This is load-bearing, not a
    /// simplification: each branch pushes `e.x`/`e.y` further past the
    /// threshold (never back under it), so a `>=`/`<=` version stays true
    /// on every subsequent frame once crossed, re-firing forever — an
    /// infinite `tmapx`/`tmapy` runaway (room-reload every frame, map
    /// coordinates spiraling out of the valid range) that reproduces
    /// exactly as "walk off any edge, then the game gets stuck and the
    /// map looks wrong." Safe to rely on exact equality here because
    /// `hsp`/`vsp` are always whole-number steps (see `get_input_inner`),
    /// so `e.x`/`e.y` reliably lands on the boundary value precisely,
    /// same assumption the original Lua itself makes.
    #[no_panic]
    fn check_bounds_inner(e: &mut Entity, tmapx: &mut i32, tmapy: &mut i32) {
        if e.x == 60.0 {
            e.x += 4.0;
            *tmapx += 8;
        }
        if e.x == -4.0 {
            e.x -= 4.0;
            *tmapx -= 8;
        }
        if e.y == 60.0 {
            e.y += 4.0;
            *tmapy += 8;
        }
        if e.y == -4.0 {
            e.y -= 4.0;
            *tmapy -= 8;
        }
    }

    #[no_panic]
    fn interaction(&mut self, gx: f32, gy: f32, dir: i32, px: f32, py: f32, e: &mut Entity) {
        let val = self.spcheck(gx, gy);
        if self.save.has_pow != 0 && (val == 30 || val == 31) {
            self.setat(gx, gy, 13);
            e.state = 3;
            let sp = 135 + val;
            self.spawn_held(sp, px, py);
        }
        if val == 169 {
            // `interaction()` (`picozelda.p8:704-710`): `newtext(obj.text)`
            // then `obj.action(obj)` — the dialogue box was never spawned
            // here at all, only the NPC's side-effect (`action`) applied,
            // so talking to an NPC silently gave/did whatever the NPC's
            // `action` was with no text ever appearing on screen.
            let npc = self.entities.iter().find_map(|(_, en)| {
                if en.name == EntityName::Npc
                    && let EntityKind::Npc { text, action } = en.kind
                {
                    return Some((text, action));
                }
                None
            });
            if let Some((text, act)) = npc {
                self.spawn_text(text);
                self.apply_npc_action(act, e);
            }
        }
        if val == 101 {
            // `dungeonkeys` (`picozelda.p8:59-98`) is really indexed by
            // dungeon number 1..3 (Lua table keys 1,2,3 — index 0/mapnum
            // 0 is the overworld and never used). This port's array is
            // sized `[i32;3]` for the 3 real dungeons, so the correct
            // index is `mapnum - 1`, not `mapnum` directly — an earlier
            // pass here indexed by `mapnum` with a `mapnum < 3` guard,
            // which used slot 0 (meant to be unreachable) for dungeon 1
            // and silently dropped dungeon 3 entirely (its keys could
            // never be collected or spent — `mapnum==3` always failed
            // the guard). Also restores the source's `else` branch,
            // entirely missing before: with no keys, source shows "you
            // need a small key" — this port just did nothing at all.
            let mn = self.save.mapnum as usize;
            let eff = self.mapeffect;
            let keys = mn
                .checked_sub(1)
                .filter(|_| (1..=3).contains(&mn))
                .and_then(|key| self.save.dungeonkeys.get(key).copied());
            if keys.is_some_and(|keys| keys > 0) {
                self.setat(gx, gy, 12);
                if let Some(keys) = self.save.dungeonkeys.get_mut(mn - 1) {
                    *keys -= 1;
                }
                if let Some(saved) = self.save.dungeonsave.get_mut(eff) {
                    *saved = 0;
                }
            } else {
                self.spawn_text("you need a small key");
            }
        }
        if val == 28 {
            let tx = if dir == 0 {
                px + 17.0
            } else if dir == 2 {
                px - 9.0
            } else {
                px + 4.0
            };
            let ty = if dir == 1 {
                py + 17.0
            } else if dir == 3 {
                py - 9.0
            } else {
                py + 4.0
            };
            let fl = self.spcheck(tx, ty);
            if !self.fget(fl, 0) && !self.fget(fl, 2) && !self.fget(fl, 3) {
                self.setat(gx, gy, 15);
                let bx = supren_math::floor(gx / 8.0) * 8.0;
                let by_ = supren_math::floor(gy / 8.0) * 8.0;
                self.spawn_block(bx, by_, dir);
            }
        }
    }

    #[no_panic]
    fn apply_npc_action(&mut self, action: super::game::NpcAction, _e: &mut Entity) {
        use super::game::NpcAction;
        match action {
            NpcAction::None => {}
            NpcAction::GiveSword => {
                self.save.has_sword = 1;
            }
        }
    }

    // ── draw_player ──────────────────────────────────────────────────────

    /// Draw the player entity.
    ///
    /// Most states use `get_4way_spr` (directional sprite, 2× zoom — see
    /// `PicoZeldaGame::draw_map`'s doc comment). State 6 is the
    /// fall-into-hole animation: a fixed 8×8 source (`16,55`) stretched
    /// into a shrinking `dw×dw` destination square via real `sspr`
    /// scaling, matching the Lua source
    /// (`sspr(16,55,8,8,x*2+off,y*2+off,16-off*2,16-off*2,...)`) exactly
    /// — `off = 8 - timer` grows from 0 to 8 as `timer` counts down,
    /// shrinking the destination to nothing.
    #[no_panic]
    pub fn draw_player(&self, e: &Entity, screen: &mut Pico8Screen<'_>) {
        if e.z != 0.0 {
            let cx = ((e.x + 4.0) * 2.0) as i32;
            let cy = ((e.y + 4.0) * 2.0) as i32;
            screen.circfill(cx, cy, 4, 0);
        }
        if e.state != 6 {
            let y_draw = e.y - e.z;
            Self::get_4way_spr(
                e.x,
                y_draw,
                e.sp,
                e.direction,
                e.hsp,
                e.vsp,
                self.anim,
                screen,
            );
            if e.state == 4 && (e.timer as i32) % 2 == 0 {
                Self::hurtpal(e, screen);
            }
        } else {
            let off = 8.0 - e.timer;
            let dw = (16.0 - off * 2.0) as i32;
            if dw > 0 {
                let dx = (e.x * 2.0 + off) as i32;
                let dy = (e.y * 2.0 + off) as i32;
                screen.sspr(16, 55, 8, 8, dx, dy, dw, dw, false, false);
            }
        }
        let (gx, gy, interact) = if let EntityKind::Player(ref p) = e.kind {
            (p.gx, p.gy, p.interact)
        } else {
            (0.0, 0.0, false)
        };
        if interact {
            let nx = ((gx - gx % 8.0) * 2.0) as i32;
            let ny = ((gy - gy % 8.0) * 2.0) as i32;
            let (sx, sy) = PicoZeldaGame::getsco(153);
            screen.sspr(sx, sy, 8, 8, nx, ny, 8, 8, false, false);
        }
        let hpmax = if let EntityKind::Player(ref p) = e.kind {
            p.hpmax
        } else {
            3
        };
        for i in 1..=hpmax {
            let sp = if e.hp >= i { 176 } else { 177 };
            screen.spr(sp, (i - 1) * 8, 0, 1, 1, false, false);
        }
        // `player.draw`'s HUD dungeon-key counter (`picozelda.p8:539-
        // 547`): a key icon plus "x{count}" outlined in black then
        // overlaid in white — same technique `newtext`'s box uses. Was
        // entirely unimplemented (a documented, never-fixed gap since
        // round 6): only the key icon sprite was drawn, the count text
        // itself never appeared at all.
        if self.save.mapnum != 0 {
            screen.spr(161, 110, 0, 1, 1, false, false);
            let mn = self.save.mapnum as usize;
            let count = if (1..=3).contains(&mn) {
                self.save.dungeonkeys[mn - 1]
            } else {
                0
            };
            let mut s: heapless::String<8> = heapless::String::new();
            s.put("x").field(count);
            for xx in -1i32..=1 {
                for yy in -1i32..=1 {
                    screen.print(&s, 118 + xx, yy, 0);
                }
            }
            screen.print(&s, 118, 0, 7);
        }
    }

    // ── get_4way_spr ─────────────────────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn get_4way_spr(
        x: f32,
        y: f32,
        spos: i32,
        direction: i32,
        hsp: f32,
        vsp: f32,
        anim: bool,
        screen: &mut Pico8Screen<'_>,
    ) {
        let mut hflip = false;
        let mut sp = spos;
        if direction == 0 || direction == 2 {
            if anim && (hsp != 0.0 || vsp != 0.0) {
                sp += 1;
            }
            if direction == 2 {
                hflip = true;
            }
        } else {
            if anim && (hsp != 0.0 || vsp != 0.0) {
                hflip = true;
            }
            sp += 2;
            if direction == 3 {
                sp += 1;
            }
        }
        Self::outline_sprite(sp, 0, x, y, hflip, false, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_player_entity(x: f32, y: f32) -> Entity {
        Entity {
            alive: true,
            x,
            y,
            hsp: 0.0,
            vsp: 0.0,
            z: 0.0,
            bl: 1.0,
            bt: 4.0,
            br: 7.0,
            bb: 7.0,
            sp: 112,
            hp: 3,
            state: 0,
            timer: 0.0,
            direction: 0,
            hflip: false,
            vflip: false,
            name: EntityName::Player,
            kind: EntityKind::Player(super::super::game::PlayerData::new(x, y)),
        }
    }

    /// Regression test for a real bug: `check_bounds_inner` must fire
    /// exactly once per boundary crossing (matching the Lua source's
    /// exact-equality `this.x == 60`), not every frame the entity
    /// remains past the threshold. A `>=`/`<=` version re-fires forever
    /// (each firing pushes `e.x` further past 60, never back under it),
    /// causing an infinite `tmapx` runaway — this is what previously
    /// made the game get stuck and show a wrong map after walking off
    /// any edge.
    #[test]
    fn check_bounds_fires_once_not_every_frame_past_threshold() {
        let mut e = make_player_entity(60.0, 30.0);
        let mut tmapx = 0i32;
        let mut tmapy = 24i32;
        PicoZeldaGame::check_bounds_inner(&mut e, &mut tmapx, &mut tmapy);
        assert_eq!(tmapx, 8, "first frame at exactly x=60 must trigger once");
        assert_eq!(e.x, 64.0);

        // Subsequent frames: e.x is now 64.0 (past 60, never landing on it
        // again) — must NOT re-trigger.
        PicoZeldaGame::check_bounds_inner(&mut e, &mut tmapx, &mut tmapy);
        assert_eq!(tmapx, 8, "must not re-fire once past the threshold");
        assert_eq!(e.x, 64.0);
    }

    /// Regression test for "the NPCs aren't appearing" / "text didn't
    /// show up when talking to NPC": `interaction()`'s `val == 169`
    /// branch (`picozelda.p8:704-710`) must spawn a `Text` entity with
    /// the NPC's own dialogue *and* apply its `action` — an earlier pass
    /// here only applied the action, so talking to an NPC silently did
    /// whatever the NPC's side effect was (e.g. handing over the sword)
    /// with no dialogue box ever appearing.
    #[test]
    fn interacting_with_an_npc_spawns_its_dialogue_text() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_npc(
            112,
            40.0,
            40.0,
            "hello there!",
            super::super::game::NpcAction::None,
        );
        g.setat(40.0, 40.0, 169);
        let mut e = make_player_entity(40.0, 40.0);
        g.interaction(40.0, 40.0, 1, 40.0, 40.0, &mut e);
        let has_text = g
            .entities
            .iter()
            .any(|(_, en)| matches!(en.kind, EntityKind::Text { st } if st == "hello there!"));
        assert!(has_text, "expected a Text entity with the NPC's dialogue");
    }

    /// Regression test: `dungeonkeys` is indexed by dungeon number 1..3
    /// (Lua table keys), so this port's `[i32;3]` array must be indexed
    /// `mapnum - 1` — an earlier pass here indexed by `mapnum` directly
    /// with a `mapnum < 3` guard, which silently dropped dungeon 3
    /// entirely (its keydoors could never be unlocked with a key).
    #[test]
    fn dungeon_3_keydoor_unlocks_with_a_key() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.save.mapnum = 3;
        g.save.dungeonkeys[2] = 1; // dungeon 3 -> index 3-1=2
        g.setat(40.0, 40.0, 101);
        let mut e = make_player_entity(40.0, 40.0);
        g.interaction(40.0, 40.0, 1, 40.0, 40.0, &mut e);
        assert_eq!(g.save.dungeonkeys[2], 0, "the key must be spent");
        assert_eq!(g.mget(5, g.mapy + 5), 12, "the keydoor tile must unlock");
    }

    /// Regression test: source's `interaction()` val==101 branch has an
    /// `else` showing "you need a small key" when the player has none —
    /// an earlier pass here had no `else` at all, so trying a keydoor
    /// with no keys silently did nothing.
    #[test]
    fn interaction_shows_need_a_key_text_when_out_of_keys() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.save.mapnum = 1;
        g.save.dungeonkeys[0] = 0;
        g.setat(40.0, 40.0, 101);
        let mut e = make_player_entity(40.0, 40.0);
        g.interaction(40.0, 40.0, 1, 40.0, 40.0, &mut e);
        let has_text = g.entities.iter().any(
            |(_, en)| matches!(en.kind, EntityKind::Text { st } if st == "you need a small key"),
        );
        assert!(has_text, "expected the 'need a small key' message");
        assert_eq!(g.mget(5, g.mapy + 5), 101, "the keydoor must stay locked");
    }

    #[test]
    fn check_bounds_fires_for_each_of_the_four_edges_independently() {
        let mut tmapx = 0i32;
        let mut tmapy = 0i32;

        let mut left = make_player_entity(-4.0, 30.0);
        PicoZeldaGame::check_bounds_inner(&mut left, &mut tmapx, &mut tmapy);
        assert_eq!(tmapx, -8);

        let mut top = make_player_entity(30.0, -4.0);
        tmapx = 0;
        PicoZeldaGame::check_bounds_inner(&mut top, &mut tmapx, &mut tmapy);
        assert_eq!(tmapy, -8);

        let mut bottom = make_player_entity(30.0, 60.0);
        tmapy = 0;
        PicoZeldaGame::check_bounds_inner(&mut bottom, &mut tmapx, &mut tmapy);
        assert_eq!(tmapy, 8);
    }
}
