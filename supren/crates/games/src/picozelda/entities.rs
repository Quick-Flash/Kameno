/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity update/draw dispatch + spawn helpers.
//!
//! All entity kinds (sword, enemies, pickups, doors, blocks, etc.) are handled
//! here. The update loop clones each entity before processing so `&mut self`
//! is always available for pool modifications (spawning, damage dispatch, etc.).

use super::game::{
    BlockTriggerAction, Entity, EntityKind, EntityName, NoEnemiesAction, PickupAction,
    PickupData, PicoZeldaGame, SwordData,
};
use crate::celeste::pico8::Pico8;
use crate::celeste::renderer::Pico8Screen;

impl PicoZeldaGame {
    // ── Main entity update loop ──────────────────────────────────────────

    /// Run one frame of entity updates for all non-player entities.
    pub fn update_entities(&mut self) {
        let n = self.entities.count;
        let mut to_remove: heapless::Vec<usize, 16> = heapless::Vec::new();

        for i in 1..n {
            let Some(e) = self.entities.slots[i].clone() else { continue; };
            let mut cloned = e;
            let keep = self.tick_entity(i, &mut cloned);
            if keep {
                self.entities.slots[i] = Some(cloned);
            } else {
                let _ = to_remove.push(i);
            }
        }
        for i in to_remove {
            self.entities.remove(i);
        }
    }

    fn tick_entity(&mut self, idx: usize, e: &mut Entity) -> bool {
        match &e.kind.clone() {
            EntityKind::Sword(_) => self.update_sword(idx, e),
            EntityKind::Held { .. } => self.update_held(idx, e),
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
            EntityKind::Player(_) => true,
        }
    }

    // ── draw_entities ────────────────────────────────────────────────────

    pub fn draw_entities(&self, screen: &mut Pico8Screen<'_>) {
        let n = self.entities.count;
        for i in 1..n {
            let Some(e) = self.entities.get(i) else { continue; };
            self.draw_entity(e, screen);
        }
    }

    fn draw_entity(&self, e: &Entity, screen: &mut Pico8Screen<'_>) {
        match &e.kind {
            EntityKind::Sword(_s) => {
                let (sx, sy) = PicoZeldaGame::getsco(e.sp);
                screen.sspr(sx, sy, 8, 8, e.x as i32, e.y as i32, e.hflip, e.vflip);
            }
            EntityKind::Held { .. } | EntityKind::Proj { .. } => {
                let (sx, sy) = PicoZeldaGame::getsco(e.sp);
                screen.sspr(sx, sy, 8, 8, e.x as i32, e.y as i32, e.hflip, e.vflip);
            }
            EntityKind::Debris { .. } => {
                let (sx, sy) = PicoZeldaGame::getsco(e.sp);
                screen.sspr(sx, sy, 8, 8, e.x as i32, e.y as i32, false, false);
            }
            EntityKind::Block { .. } => {
                let (sx, sy) = PicoZeldaGame::getsco(e.sp);
                screen.sspr(sx, sy, 8, 8, e.x as i32, e.y as i32, false, false);
            }
            EntityKind::Pickup(_) | EntityKind::SmallKey { .. } | EntityKind::BigHeart { .. } |
            EntityKind::OrePickup { .. } | EntityKind::Triforce { .. } => {
                PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y - e.z, false, false, screen);
            }
            EntityKind::Door { .. } => {}
            EntityKind::Npc { .. } => {
                PicoZeldaGame::outline_sprite(e.sp, 7, e.x, e.y, e.hflip, false, screen);
            }
            EntityKind::Text { st } => {
                let lines: &[&str] = &[st];
                screen.rectfill(0, 110, 127, 127, 1);
                screen.print(lines[0], 4, 112, 7);
            }
            EntityKind::Octorock | EntityKind::Keese | EntityKind::Moblin => {
                if e.state == 2 {
                    PicoZeldaGame::hurtpal(e, screen);
                } else {
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, e.hflip, false, screen);
                }
            }
            EntityKind::Boss1 { .. } | EntityKind::Boss2 { .. } | EntityKind::Laser { .. } => {
                if e.state == 2 {
                    PicoZeldaGame::hurtpal(e, screen);
                } else {
                    PicoZeldaGame::outline_sprite(e.sp, 0, e.x, e.y, e.hflip, false, screen);
                }
            }
            EntityKind::NoEnemies { .. } | EntityKind::BlockTrigger { .. } => {}
            EntityKind::Player(_) => {}
        }
    }

    // ── Sword ────────────────────────────────────────────────────────────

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

    fn update_held(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        let pstate = self.entities.get(0).map_or(-1, |p| p.state);
        e.x = px + 1.0;
        e.y = py - 6.0;
        if pstate != 3 {
            return false;
        }
        true
    }

    // ── Projectile ───────────────────────────────────────────────────────

    fn update_proj(&mut self, idx: usize, e: &mut Entity) -> bool {
        e.x += e.hsp;
        e.y += e.vsp;
        if e.x < 0.0 || e.x > 63.0 || e.y < 0.0 || e.y > 63.0 {
            return false;
        }
        let sp = self.spcheck(e.x + 4.0, e.y + 4.0);
        if self.fget(sp, 0) {
            return false;
        }
        self.checkdamage(idx);
        let _px = self.entities.get(0).map_or(-100.0, |p| p.x);
        let _py = self.entities.get(0).map_or(-100.0, |p| p.y);
        let anim = self.anim;
        e.hflip = anim;
        true
    }

    // ── Debris ───────────────────────────────────────────────────────────

    fn update_debris(&mut self, _idx: usize, e: &mut Entity) -> bool {
        if let EntityKind::Debris { ox, oy, .. } = e.kind {
            e.x += ox;
            e.y += oy;
        }
        if let EntityKind::Debris { ref mut oy, .. } = e.kind {
            *oy += 0.2;
        }
        e.timer -= 1.0;
        e.timer > 0.0
    }

    // ── Push block ───────────────────────────────────────────────────────

    fn update_block(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (_sx, _sy) = if let EntityKind::Block { sx, sy } = e.kind {
            (sx, sy)
        } else {
            (0.0, 0.0)
        };
        e.sp = if e.timer as i32 % 2 == 0 { 28 } else { 29 };
        if e.timer > 0.0 {
            let _frac = e.timer / 8.0;
            let tx = e.x + e.hsp;
            let ty = e.y + e.vsp;
            let sp = self.spcheck(tx + 4.0, ty + 4.0);
            if !self.fget(sp, 0) && !self.fget(sp, 2) && !self.fget(sp, 3) {
                e.x += e.hsp;
                e.y += e.vsp;
            } else {
                e.hsp = 0.0;
                e.vsp = 0.0;
            }
            e.timer -= 1.0;
        } else {
            e.hsp = 0.0;
            e.vsp = 0.0;
        }
        true
    }

    // ── Generic pickup ───────────────────────────────────────────────────

    fn update_pickup(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let action = if let EntityKind::Pickup(ref p) = e.kind {
            p.action
        } else {
            return false;
        };
        e.timer += 0.1;
        e.y = {
            let base = if let EntityKind::Pickup(ref p) = e.kind { p.z } else { e.y };
            base + libm::sinf(e.timer) * 2.0
        };
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let px = self.entities.get(0).map_or(-100.0, |p| p.x + p.bl);
        let py = self.entities.get(0).map_or(-100.0, |p| p.y + p.bt);
        let pr = self.entities.get(0).map_or(-100.0, |p| p.x + p.br);
        let pb = self.entities.get(0).map_or(-100.0, |p| p.y + p.bb);
        if PicoZeldaGame::boxcol(l, t, r, b, px, py, pr, pb) {
            self.apply_pickup(action);
            return false;
        }
        true
    }

    fn apply_pickup(&mut self, action: PickupAction) {
        match action {
            PickupAction::Heart => {
                if let Some(p) = self.entities.get_mut(0) {
                    let hpmax = if let EntityKind::Player(ref pd) = p.kind { pd.hpmax } else { 3 };
                    p.hp = (p.hp + 1).min(hpmax);
                }
            }
            PickupAction::RocFeather => {
                self.save.has_roc = 1;
            }
            PickupAction::PowerBracelet => {
                self.save.has_pow = 1;
            }
            PickupAction::Flippers => {
                self.save.has_flips = 1;
            }
            PickupAction::SmallKey { place } => {
                let mn = self.save.mapnum as usize;
                if mn < 3 {
                    self.save.dungeonkeys[mn] += 1;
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
                }
                if place < self.save.dungeonsave.len() {
                    self.save.dungeonsave[place] = 0;
                }
            }
            PickupAction::OrePickup { place } => {
                if place < self.save.dungeonsave.len() {
                    self.save.dungeonsave[place] = 0;
                }
            }
            PickupAction::Triforce => {
                self.game_state = super::game::GameState::WinGame;
            }
        }
    }

    fn update_smallkey(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    fn update_bigheart(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    fn update_ore(&mut self, idx: usize, e: &mut Entity) -> bool {
        self.update_pickup(idx, e)
    }

    fn update_triforce(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let anim = self.anim;
        e.sp = if anim { 179 } else { 180 };
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let px = self.entities.get(0).map_or(-100.0, |p| p.x + p.bl);
        let py = self.entities.get(0).map_or(-100.0, |p| p.y + p.bt);
        let pr = self.entities.get(0).map_or(-100.0, |p| p.x + p.br);
        let pb = self.entities.get(0).map_or(-100.0, |p| p.y + p.bb);
        if PicoZeldaGame::boxcol(l, t, r, b, px, py, pr, pb) {
            self.game_state = super::game::GameState::WinGame;
            return false;
        }
        true
    }

    // ── Door ─────────────────────────────────────────────────────────────

    fn update_door(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (mgo, pgox, pgoy) =
            if let EntityKind::Door { mgo, pgox, pgoy } = e.kind { (mgo, pgox, pgoy) } else { return true; };
        let (l, t, r, b) = PicoZeldaGame::getbbox(e);
        let px = self.entities.get(0).map_or(-100.0, |p| p.x + p.bl);
        let py = self.entities.get(0).map_or(-100.0, |p| p.y + p.bt);
        let pr = self.entities.get(0).map_or(-100.0, |p| p.x + p.br);
        let pb = self.entities.get(0).map_or(-100.0, |p| p.y + p.bb);
        if PicoZeldaGame::boxcol(l, t, r, b, px, py, pr, pb) {
            self.mapnum_go(mgo);
            if let Some(p) = self.entities.get_mut(0) {
                p.x = pgox;
                p.y = pgoy;
            }
        }
        true
    }

    fn mapnum_go(&mut self, mgo: i32) {
        self.save.mapnum = mgo;
        let (x, y, px, py) = match mgo {
            1 => (56, 16, 28.0, 52.0),
            2 => (96, 0, 28.0, 52.0),
            3 => (96, 40, 28.0, 52.0),
            _ => (0, 24, 28.0, 4.0),
        };
        self.tmapx = x;
        self.tmapy = y;
        self.start_mapx = x;
        self.start_mapy = y;
        self.start_px = px;
        self.start_py = py;
    }

    // ── NoEnemies trigger ─────────────────────────────────────────────────

    fn update_noenemies(&mut self, _idx: usize, e: &mut Entity) -> bool {
        if !self.entities.no_enemies() {
            return true;
        }
        let action = if let EntityKind::NoEnemies { action } = e.kind { action } else { return false; };
        self.fire_noenemies(action);
        false
    }

    fn fire_noenemies(&mut self, action: NoEnemiesAction) {
        match action {
            NoEnemiesAction::BossRoom1Cleared => {
                self.spawn_bigheart(28.0, 28.0, 4);
            }
            NoEnemiesAction::RocRoom => {
                self.spawn_rocpup(28.0, 28.0);
            }
            NoEnemiesAction::PowRoom => {
                self.spawn_powpup(28.0, 28.0);
            }
            NoEnemiesAction::D2Boss { tx1, ty1, tx2, ty2, save_slot } => {
                self.mset(tx1, ty1, 15);
                self.mset(tx2, ty2, 15);
                self.save.dungeonsave[save_slot] = 0;
            }
            NoEnemiesAction::SmallKey45 => {
                self.spawn_smallkey(8.0, 24.0, 10);
            }
            NoEnemiesAction::SmallKey102 => {
                self.spawn_smallkey(28.0, 28.0, 19);
            }
            NoEnemiesAction::D3Boss2Cleared => {
                self.spawn_bigheart(28.0, 28.0, 24);
            }
            NoEnemiesAction::D3Room115Cleared => {
                self.save.dungeonsave[18] = 0;
            }
            NoEnemiesAction::OWBossCleared => {
                self.spawn_bigheart(28.0, 28.0, 16);
            }
            NoEnemiesAction::ObeliskRoom => {}
        }
    }

    // ── BlockTrigger ─────────────────────────────────────────────────────

    fn update_blocktrigger(&mut self, _idx: usize, e: &mut Entity) -> bool {
        let (bx, by, action) = if let EntityKind::BlockTrigger { bx, by, action } = e.kind {
            (bx, by, action)
        } else {
            return false;
        };
        let has_block = self.entities.iter().any(|(_, en)| {
            matches!(en.kind, EntityKind::Block { .. })
                && (en.x - bx).abs() < 4.0
                && (en.y - by).abs() < 4.0
        });
        if !has_block {
            return true;
        }
        match action {
            BlockTriggerAction::D2Room46 { save_slot } => {
                self.save.dungeonsave[save_slot] = 0;
                self.setat(bx, by, 15);
            }
            BlockTriggerAction::D3Room99 => {
                self.setat(24.0, 48.0, 15);
                self.setat(32.0, 48.0, 15);
            }
        }
        false
    }

    // ── NPC ──────────────────────────────────────────────────────────────

    fn update_npc(&mut self, _idx: usize, _e: &mut Entity) -> bool {
        true
    }

    // ── Text box ─────────────────────────────────────────────────────────

    fn update_text(&mut self, _idx: usize, _e: &mut Entity) -> bool {
        self.pause = true;
        if self.btnp(4) || self.btnp(5) {
            self.pause = false;
            return false;
        }
        true
    }

    // ── Octorock ─────────────────────────────────────────────────────────

    fn update_octorock(&mut self, idx: usize, e: &mut Entity) -> bool {
        if e.state == 2 {
            if e.timer > 0.0 {
                e.timer -= 1.0;
                if e.hp <= 0 {
                    let (ex, ey) = (e.x, e.y);
                    self.destroy_enemy(ex, ey);
                    return false;
                }
                return true;
            }
            e.state = 0;
        }
        self.waitran(e, 0.7);
        let dir = e.direction;
        self.move_enemy(e, 0.5);
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        if Self::dist(e.x, e.y, px, py) < 48.0 && e.timer as i32 % 12 == 0 {
            let (hsp, vsp) = self.dir_to_vel(dir);
            self.spawn_proj(e.x + 4.0, e.y + 4.0, hsp, vsp, 165);
        }
        self.checkdamage(idx);
        true
    }

    // ── Keese ────────────────────────────────────────────────────────────

    fn update_keese(&mut self, idx: usize, e: &mut Entity) -> bool {
        if e.state == 2 {
            if e.timer > 0.0 {
                e.timer -= 1.0;
                if e.hp <= 0 {
                    let (ex, ey) = (e.x, e.y);
                    self.destroy_enemy(ex, ey);
                    return false;
                }
                return true;
            }
            e.state = 0;
        }
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        self.get_close(e, px, py, 40.0);
        if e.state != 0 {
            self.move_keese(e, 0.6, px, py);
        } else {
            self.waitran(e, 0.5);
            self.move_enemy(e, 0.3);
        }
        let anim = self.anim;
        e.sp = if anim { 131 } else { 130 };
        self.checkdamage(idx);
        true
    }

    fn move_keese(&self, e: &mut Entity, sp: f32, px: f32, py: f32) {
        if px > e.x { e.hsp = sp; } else { e.hsp = -sp; }
        if py > e.y { e.vsp = sp; } else { e.vsp = -sp; }
        self.applycol(e, true);
        PicoZeldaGame::keepbounds(e);
    }

    // ── Moblin ───────────────────────────────────────────────────────────

    fn update_moblin(&mut self, idx: usize, e: &mut Entity) -> bool {
        if e.state == 2 {
            if e.timer > 0.0 {
                e.timer -= 1.0;
                if e.hp <= 0 {
                    let (ex, ey) = (e.x, e.y);
                    self.destroy_enemy(ex, ey);
                    return false;
                }
                return true;
            }
            e.state = 0;
        }
        self.waitran(e, 0.8);
        self.move_enemy(e, 0.7);
        let anim = self.anim;
        let dir = e.direction;
        e.sp = if dir == 0 || dir == 2 {
            if anim { 133 } else { 132 }
        } else if dir == 1 {
            134
        } else {
            135
        };
        e.hflip = dir == 2;
        self.checkdamage(idx);
        true
    }

    // ── Boss1 (eye boss) ──────────────────────────────────────────────────

    fn update_boss1(&mut self, idx: usize, e: &mut Entity) -> bool {
        if e.state == 2 {
            if e.timer > 0.0 {
                e.timer -= 1.0;
                if e.hp <= 0 {
                    let (ex, ey) = (e.x, e.y);
                    self.destroy_enemy(ex, ey);
                    self.fire_noenemies(NoEnemiesAction::BossRoom1Cleared);
                    return false;
                }
                return true;
            }
            e.state = 0;
        }
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        self.get_close(e, px, py, 64.0);
        if e.state != 0 {
            if e.hsp > px { e.hsp = -0.5; } else { e.hsp = 0.5; }
            if e.vsp > py { e.vsp = -0.5; } else { e.vsp = 0.5; }
            self.applycol(e, true);
            PicoZeldaGame::keepbounds(e);
        } else {
            self.waitran(e, 0.6);
            self.move_enemy(e, 0.5);
        }
        let soff = if let EntityKind::Boss1 { soff } = e.kind { soff } else { 0 };
        let anim = self.anim;
        e.sp = 138 + soff + if anim { 2 } else { 0 };
        if e.timer as i32 % 20 == 0 {
            self.spawn_laser(idx, e.x, e.y);
        }
        self.checkdamage(idx);
        true
    }

    // ── Boss2 (snake boss) ────────────────────────────────────────────────

    fn update_boss2(&mut self, idx: usize, e: &mut Entity) -> bool {
        if e.state == 2 {
            if e.timer > 0.0 {
                e.timer -= 1.0;
                if e.hp <= 0 {
                    let (ex, ey) = (e.x, e.y);
                    self.destroy_enemy(ex, ey);
                    return false;
                }
                return true;
            }
            e.state = 0;
        }
        let px = self.entities.get(0).map_or(0.0, |p| p.x);
        let py = self.entities.get(0).map_or(0.0, |p| p.y);
        let sp = 0.4;
        if px > e.x + 4.0 { e.hsp = sp; e.hflip = false; }
        else if px < e.x - 4.0 { e.hsp = -sp; e.hflip = true; }
        if py > e.y + 4.0 { e.vsp = sp; }
        else if py < e.y - 4.0 { e.vsp = -sp; }
        self.applycol(e, true);
        PicoZeldaGame::keepbounds(e);
        let anim = self.anim;
        e.sp = if anim { 143 } else { 142 };
        if let EntityKind::Boss2 { ref mut lastx, ref mut lasty } = e.kind {
            for i in (1..6).rev() {
                lastx[i] = lastx[i - 1];
                lasty[i] = lasty[i - 1];
            }
            lastx[0] = e.x;
            lasty[0] = e.y;
        }
        self.checkdamage(idx);
        true
    }

    // ── Laser ────────────────────────────────────────────────────────────

    fn update_laser(&mut self, idx: usize, e: &mut Entity) -> bool {
        e.timer -= 1.0;
        if e.timer <= 0.0 {
            return false;
        }
        e.x += e.hsp;
        e.y += e.vsp;
        if e.x < 0.0 || e.x > 63.0 || e.y < 0.0 || e.y > 63.0 {
            return false;
        }
        let sp = self.spcheck(e.x + 4.0, e.y + 4.0);
        if self.fget(sp, 0) {
            return false;
        }
        self.checkdamage(idx);
        true
    }

    // ── Enemy shared helpers ─────────────────────────────────────────────

    fn waitran(&mut self, e: &mut Entity, prob: f32) {
        if e.state == 0 {
            e.state = 1;
            e.timer = 12.0;
        }
        if e.timer == 0.0 {
            e.state = 1;
            e.timer = 12.0;
            if self.rnd(1.0) < prob {
                e.direction = libm::floorf(self.rnd(4.0)) as i32;
            }
        }
        e.timer -= 1.0;
    }

    fn move_enemy(&mut self, e: &mut Entity, sp: f32) {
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
    }

    fn get_close(&self, e: &mut Entity, px: f32, py: f32, range: f32) {
        if Self::dist(e.x, e.y, px, py) < range && (e.state == 0 || e.state == 1) {
            e.state = 3;
        }
    }

    fn destroy_enemy(&mut self, ex: f32, ey: f32) {
        self.spawn_debris(ex, ey, 0);
        self.spawn_debris(ex + 4.0, ey, 0);
        self.spawn_debris(ex, ey + 4.0, 0);
        if self.rnd(1.0) < 0.3 {
            self.spawn_heartpup(ex + 2.0, ey + 2.0);
        }
    }

    fn dir_to_vel(&self, dir: i32) -> (f32, f32) {
        match dir {
            0 => (1.0, 0.0),
            2 => (-1.0, 0.0),
            1 => (0.0, -1.0),
            3 => (0.0, 1.0),
            _ => (1.0, 0.0),
        }
    }

    fn dist(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
        let dx = x2 - x1;
        let dy = y2 - y1;
        libm::sqrtf(dx * dx + dy * dy)
    }

    // ── Spawn helpers ────────────────────────────────────────────────────

    pub fn spawn_sword(&mut self, px: f32, py: f32, direction: i32) {
        let e = Entity {
            alive: true,
            x: px, y: py,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 163, hp: 100, state: 0, timer: 0.0,
            direction,
            hflip: false, vflip: false,
            name: EntityName::Sword,
            kind: EntityKind::Sword(SwordData { player_idx: 0, xoff: 0.0, yoff: 0.0 }),
        };
        self.entities.add(e);
    }

    pub fn spawn_held(&mut self, sp: i32, px: f32, py: f32) {
        let e = Entity {
            alive: true,
            x: px + 1.0, y: py - 6.0,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 8.0, bb: 8.0,
            sp, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Held { sp },
        };
        self.entities.add(e);
    }

    pub fn spawn_proj(&mut self, x: f32, y: f32, hsp: f32, vsp: f32, sp: i32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp, vsp, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Proj { sp },
        };
        self.entities.add(e);
    }

    pub fn spawn_debris(&mut self, x: f32, y: f32, sp: i32) {
        let ox = self.rnd(2.0) - 1.0;
        let oy = -(self.rnd(1.0) + 0.5);
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 8.0, bb: 8.0,
            sp, hp: 1, state: 0, timer: 8.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Debris { ox, oy, sp },
        };
        self.entities.add(e);
    }

    pub fn spawn_block(&mut self, x: f32, y: f32, direction: i32) {
        let (hsp, vsp) = match direction {
            0 => (0.5, 0.0),
            2 => (-0.5, 0.0),
            1 => (0.0, 0.5),
            3 => (0.0, -0.5),
            _ => (0.0, 0.0),
        };
        let e = Entity {
            alive: true,
            x, y,
            hsp, vsp, z: 0.0,
            bl: 0.0, bt: 0.0, br: 8.0, bb: 8.0,
            sp: 28, hp: 1, state: 0, timer: 8.0,
            direction,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Block { sx: x, sy: y },
        };
        self.entities.add(e);
    }

    pub fn spawn_door(&mut self, x: f32, y: f32, mgo: i32, pgox: f32, pgoy: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 8.0, bb: 8.0,
            sp: 0, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Door { mgo, pgox, pgoy },
        };
        self.entities.add(e);
    }

    pub fn spawn_npc(&mut self, sp: i32, x: f32, y: f32, text: &'static str, action: super::game::NpcAction) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Npc,
            kind: EntityKind::Npc { text, action },
        };
        self.entities.add(e);
    }

    pub fn spawn_text(&mut self, st: &'static str) {
        self.pause = true;
        let e = Entity {
            alive: true,
            x: 0.0, y: 0.0,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 0.0, bb: 0.0,
            sp: 0, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Text,
            kind: EntityKind::Text { st },
        };
        self.entities.add(e);
    }

    pub fn spawn_noenemies(&mut self, action: NoEnemiesAction) {
        let e = Entity {
            alive: true,
            x: 0.0, y: 0.0,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 0.0, bb: 0.0,
            sp: 0, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::NoEnemies { action },
        };
        self.entities.add(e);
    }

    pub fn spawn_blocktrigger(&mut self, bx: f32, by: f32, action: BlockTriggerAction) {
        let e = Entity {
            alive: true,
            x: bx, y: by,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 0.0, bt: 0.0, br: 8.0, bb: 8.0,
            sp: 0, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::BlockTrigger { bx, by, action },
        };
        self.entities.add(e);
    }

    pub fn spawn_pickup(&mut self, sp: i32, x: f32, y: f32, action: PickupAction) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Pickup(PickupData { z: y, snd: 0, action }),
        };
        self.entities.add(e);
    }

    pub fn spawn_smallkey(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 { return; }
        self.spawn_pickup(161, x, y, PickupAction::SmallKey { place });
    }

    pub fn spawn_bigheart(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 { return; }
        self.spawn_pickup(176, x, y, PickupAction::BigHeart { place });
    }

    pub fn spawn_heartpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(175, x, y, PickupAction::Heart);
    }

    pub fn spawn_rocpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(158, x, y, PickupAction::RocFeather);
    }

    pub fn spawn_powpup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(159, x, y, PickupAction::PowerBracelet);
    }

    pub fn spawn_flippup(&mut self, x: f32, y: f32) {
        self.spawn_pickup(160, x, y, PickupAction::Flippers);
    }

    pub fn spawn_orepup(&mut self, x: f32, y: f32, place: usize) {
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 { return; }
        self.spawn_pickup(173, x, y, PickupAction::OrePickup { place });
    }

    pub fn spawn_triforce(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 179, hp: 1, state: 0, timer: 0.0,
            direction: 0,
            hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Triforce { ftimer: 0.0 },
        };
        self.entities.add(e);
    }

    pub fn spawn_octorock(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 128, hp: 1, state: 0, timer: 12.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Octorock,
        };
        self.entities.add(e);
    }

    pub fn spawn_keese(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 130, hp: 1, state: 0, timer: 12.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Keese,
        };
        self.entities.add(e);
    }

    pub fn spawn_moblin(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 132, hp: 2, state: 0, timer: 12.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Moblin,
        };
        self.entities.add(e);
    }

    pub fn spawn_spike(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 136, hp: 3, state: 0, timer: 12.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Moblin,
        };
        self.entities.add(e);
    }

    pub fn spawn_boss1(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 7.0, bb: 7.0,
            sp: 138, hp: 5, state: 0, timer: 12.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Boss1 { soff: 0 },
        };
        self.entities.add(e);
    }

    pub fn spawn_boss2(&mut self, x: f32, y: f32) {
        let e = Entity {
            alive: true,
            x, y,
            hsp: 0.0, vsp: 0.0, z: 0.0,
            bl: 1.0, bt: 1.0, br: 15.0, bb: 15.0,
            sp: 142, hp: 8, state: 0, timer: 0.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Enemy,
            kind: EntityKind::Boss2 {
                lastx: [x; 6],
                lasty: [y; 6],
            },
        };
        self.entities.add(e);
    }

    fn spawn_laser(&mut self, boss_idx: usize, bx: f32, by: f32) {
        let px = self.entities.get(0).map_or(bx, |p| p.x);
        let py = self.entities.get(0).map_or(by, |p| p.y);
        let dx = px - bx;
        let dy = py - by;
        let len = libm::sqrtf(dx * dx + dy * dy).max(1.0);
        let hsp = dx / len * 1.5;
        let vsp = dy / len * 1.5;
        let e = Entity {
            alive: true,
            x: bx + 4.0, y: by + 4.0,
            hsp, vsp, z: 0.0,
            bl: 1.0, bt: 1.0, br: 3.0, bb: 3.0,
            sp: 166, hp: 1, state: 0, timer: 40.0,
            direction: 0, hflip: false, vflip: false,
            name: EntityName::Generic,
            kind: EntityKind::Laser { other_idx: boss_idx },
        };
        self.entities.add(e);
    }
}
