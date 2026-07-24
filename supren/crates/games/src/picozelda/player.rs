/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player state machine — port of the Lua addplayer / movestate / attackstate
//! / jumpstate / carrystate / damagestate / swimstate / fallstate functions.

use super::game::{
    Entity, EntityKind, EntityName, PicoZeldaGame, PlayerData,
};
use crate::celeste::pico8::Pico8;
use crate::celeste::renderer::Pico8Screen;

impl PicoZeldaGame {
    // ── addplayer ────────────────────────────────────────────────────────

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
    pub fn update_player(&mut self) {
        let Some(mut e) = self.entities.slots[0].clone() else { return; };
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

    fn move_state(&mut self, e: &mut Entity) {
        let curs = self.spcheck(e.x + 4.0, e.y + 4.0);
        if self.fget(curs, 3) {
            let is_water_with_flips = curs == 21 && self.save.has_flips != 0;
            if !is_water_with_flips {
                e.hp -= 1;
                e.state = 6;
                e.timer = 8.0;
                return;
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

    fn attack_state(&mut self, e: &mut Entity) {
        e.sp = 112;
        self.applycol(e, false);
        if e.timer == 0.0 {
            e.state = 0;
        }
        e.timer -= 1.0;
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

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
        }
    }

    fn carry_state(&mut self, e: &mut Entity) {
        e.sp = 120;
        if self.btnp(4) {
            e.state = 0;
        }
        Self::get_input_inner(e, self.btn_held);
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

    fn damage_state(&mut self, e: &mut Entity) {
        if e.timer == 0.0 {
            e.state = 0;
        }
        e.timer -= 1.0;
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
    }

    fn swim_state(&mut self, e: &mut Entity) {
        e.sp = 116;
        Self::get_input_inner(e, self.btn_held);
        self.applycol(e, false);
        Self::check_bounds_inner(e, &mut self.tmapx, &mut self.tmapy);
        if !self.fget(self.spcheck(e.x + 4.0, e.y + 4.0), 2) {
            e.state = 0;
        }
    }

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
        }
    }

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

    fn check_bounds_inner(e: &mut Entity, tmapx: &mut i32, tmapy: &mut i32) {
        if e.x >= 60.0 {
            e.x += 4.0;
            *tmapx += 8;
        }
        if e.x <= -4.0 {
            e.x -= 4.0;
            *tmapx -= 8;
        }
        if e.y >= 60.0 {
            e.y += 4.0;
            *tmapy += 8;
        }
        if e.y <= -4.0 {
            e.y -= 4.0;
            *tmapy -= 8;
        }
    }

    fn interaction(&mut self, gx: f32, gy: f32, dir: i32, px: f32, py: f32, e: &mut Entity) {
        let val = self.spcheck(gx, gy);
        if self.save.has_pow != 0 && (val == 30 || val == 31) {
            self.setat(gx, gy, 13);
            e.state = 3;
            let sp = 135 + val;
            self.spawn_held(sp, px, py);
        }
        if val == 169 {
            let npc_action = self.entities.iter().find_map(|(_, en)| {
                if en.name == EntityName::Npc
                    && let EntityKind::Npc { action, .. } = en.kind
                {
                    return Some(action);
                }
                None
            });
            if let Some(act) = npc_action {
                self.apply_npc_action(act, e);
            }
        }
        if val == 101 {
            let mn = self.save.mapnum as usize;
            let eff = self.mapeffect;
            if mn < 3 && self.save.dungeonkeys[mn] > 0 {
                self.setat(gx, gy, 12);
                self.save.dungeonkeys[mn] -= 1;
                self.save.dungeonsave[eff] = 0;
            }
        }
        if val == 28 {
            let tx = if dir == 0 { px + 17.0 } else if dir == 2 { px - 9.0 } else { px + 4.0 };
            let ty = if dir == 1 { py + 17.0 } else if dir == 3 { py - 9.0 } else { py + 4.0 };
            let fl = self.spcheck(tx, ty);
            if !self.fget(fl, 0) && !self.fget(fl, 2) && !self.fget(fl, 3) {
                self.setat(gx, gy, 15);
                let bx = libm::floorf(gx / 8.0) * 8.0;
                let by_ = libm::floorf(gy / 8.0) * 8.0;
                self.spawn_block(bx, by_, dir);
            }
        }
    }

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
    /// Most states use `get_4way_spr` (directional sprite). State 6 is the
    /// fall-into-hole animation: the Lua source scaled 8×8 → shrinking dw×dw
    /// via `sspr`; this port approximates it by center-cropping the source
    /// instead (show the inner dw×dw region at 1:1), avoiding any stretch
    /// blit while producing the same visible-area-shrinks effect.
    pub fn draw_player(&self, e: &Entity, screen: &mut Pico8Screen<'_>) {
        if e.z != 0.0 {
            screen.circfill(e.x as i32 + 4, e.y as i32 + 4, 2, 0);
        }
        if e.state != 6 {
            let y_draw = e.y - e.z;
            Self::get_4way_spr(e.x, y_draw, e.sp, e.direction, e.hsp, e.vsp, self.anim, screen);
            if e.state == 4 && (e.timer as i32) % 2 == 0 {
                Self::hurtpal(e, screen);
            }
        } else {
            let off = (8.0 - e.timer) as i32 / 2;
            let dw = 8 - off * 2;
            if dw > 0 {
                screen.sspr(
                    16 + off, 55 + off, dw, dw,
                    e.x as i32 + off, e.y as i32 + off,
                    false, false,
                );
            }
        }
        let (gx, gy, interact) = if let EntityKind::Player(ref p) = e.kind {
            (p.gx, p.gy, p.interact)
        } else {
            (0.0, 0.0, false)
        };
        if interact {
            let nx = (gx - gx % 8.0) as i32;
            let ny = (gy - gy % 8.0) as i32;
            let (sx, sy) = PicoZeldaGame::getsco(153);
            screen.sspr(sx, sy, 8, 8, nx, ny, false, false);
        }
        let hpmax = if let EntityKind::Player(ref p) = e.kind { p.hpmax } else { 3 };
        for i in 1..=hpmax {
            let sp = if e.hp >= i { 176 } else { 177 };
            screen.spr(sp, (i - 1) * 8, 0, 1, 1, false, false);
        }
        if self.save.mapnum != 0 {
            let mn = self.save.mapnum as usize;
            if mn < 3 {
                screen.spr(161, 110, 0, 1, 1, false, false);
            }
        }
    }

    // ── get_4way_spr ─────────────────────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    pub fn get_4way_spr(
        x: f32, y: f32, spos: i32, direction: i32,
        hsp: f32, vsp: f32, anim: bool,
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
