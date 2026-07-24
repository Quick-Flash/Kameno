/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! World/room scripts (`loaddoorsnpcs`, `enemyloc`), game state machine
//! (`_init`, `_update`, `_draw`), and save/load wiring.

use super::game::{
    BlockTriggerAction, GameState, NoEnemiesAction, NpcAction, PicoZeldaGame,
    PicoZeldaSaveData,
};
use crate::celeste::pico8::Pico8;
use crate::celeste::renderer::Pico8Screen;

impl PicoZeldaGame {
    // ── startgame / new_game / load_game ─────────────────────────────────

    /// Called once at boot — reads save data (or starts fresh) and enters
    /// playing state. Equivalent to `startgame()` + `loadin()` in Lua.
    pub fn startgame(&mut self, has_existing_save: bool) {
        if has_existing_save {
            self.load_game_state();
        } else {
            self.new_game_state();
        }
        let (px, py) = (self.start_px, self.start_py);
        self.add_player(px, py);
        if let Some(p) = self.entities.get_mut(0) {
            let hpmax = self.save.maxhp;
            p.hp = hpmax;
            if let super::game::EntityKind::Player(ref mut pd) = p.kind {
                pd.hpmax = hpmax;
            }
        }
        self.loadin();
        self.game_state = GameState::Playing;
    }

    fn new_game_state(&mut self) {
        self.save = PicoZeldaSaveData::new_game();
        self.mapx = 0;
        self.mapy = 24;
        self.tmapx = 0;
        self.tmapy = 24;
        self.start_mapx = 0;
        self.start_mapy = 24;
        self.start_px = 4.0;
        self.start_py = 28.0;
    }

    fn load_game_state(&mut self) {
        let mapnum = self.save.mapnum;
        let (mx, my, px, py) = match mapnum {
            1 => (56, 16, 28.0, 44.0),
            2 => (96, 0, 28.0, 44.0),
            3 => (96, 40, 28.0, 44.0),
            _ => (0, 24, 4.0, 28.0),
        };
        self.mapx = mx;
        self.mapy = my;
        self.tmapx = mx;
        self.tmapy = my;
        self.start_mapx = mx;
        self.start_mapy = my;
        self.start_px = px;
        self.start_py = py;
    }

    /// `loadin()` — set up the current room's entities: snapshot, spawn
    /// enemies, place doors/npcs/triggers.
    pub fn loadin(&mut self) {
        self.last_put();
        self.last_add();
        self.entities.dumploop();
        self.enemyloc();
        let mloc = self.room_index();
        self.loaddoorsnpcs(mloc);
        self.dark = self.save.mapnum != 0;
    }

    fn room_index(&self) -> i32 {
        let rx = self.mapx / 8;
        let ry = self.mapy / 8;
        ry * 16 + rx
    }

    // ── _update ───────────────────────────────────────────────────────────

    pub fn game_update(&mut self) {
        if self.game_state != GameState::Playing {
            return;
        }
        if self.pause {
            self.update_entities();
            return;
        }
        if self.tmapx != self.mapx || self.tmapy != self.mapy {
            self.do_scroll();
            return;
        }
        let p_hp = self.entities.get(0).map_or(1, |p| p.hp);
        if p_hp <= 0 {
            self.game_state = GameState::GameOver;
            return;
        }
        self.update_player();
        if self.tmapx != self.mapx || self.tmapy != self.mapy {
            let (nx, ny) = (self.tmapx, self.tmapy);
            let (px, py) = if let Some(p) = self.entities.get(0) {
                (p.x, p.y)
            } else {
                (32.0, 32.0)
            };
            if let Some(p) = self.entities.get_mut(0)
                && let super::game::EntityKind::Player(ref mut pd) = p.kind
            {
                pd.safex = px;
                pd.safey = py;
            }
            self.mapx = nx;
            self.mapy = ny;
            self.loadin();
            return;
        }
        self.update_entities();
    }

    fn do_scroll(&mut self) {
        let dx = (self.tmapx - self.mapx).signum();
        let dy = (self.tmapy - self.mapy).signum();
        self.mapx += dx;
        self.mapy += dy;
        if self.mapx == self.tmapx && self.mapy == self.tmapy {
            self.loadin();
        }
    }

    // ── _draw ─────────────────────────────────────────────────────────────

    pub fn game_draw(&self, screen: &mut Pico8Screen<'_>) {
        screen.rectfill(0, 0, 127, 127, 0);
        self.draw_map(self.mapx, self.mapy, screen);
        self.draw_entities(screen);
        if let Some(p) = self.entities.get(0) {
            self.draw_player(p, screen);
        }
        if self.dark {
            Self::draw_darken(screen);
        }
        if self.game_state == GameState::GameOver {
            Self::draw_gameover(screen);
        }
        if self.game_state == GameState::WinGame {
            Self::draw_win(screen);
        }
    }

    fn draw_gameover(screen: &mut Pico8Screen<'_>) {
        screen.rectfill(32, 52, 95, 68, 0);
        screen.print("GAME OVER", 40, 58, 8);
    }

    fn draw_win(screen: &mut Pico8Screen<'_>) {
        screen.rectfill(20, 52, 107, 68, 0);
        screen.print("YOU WIN!", 44, 58, 10);
    }

    // ── enemyloc ─────────────────────────────────────────────────────────

    /// Scan the 8×8 room grid for enemy/spawn markers (146-152) and replace
    /// each with the decorative tile from the adjacent column. Spawn the
    /// corresponding enemy entity.
    pub fn enemyloc(&mut self) {
        if self.save.dungeonsave[4] == 0 {
            self.mset(66, 16, 188);
            self.mset(69, 16, 188);
        }
        if self.save.dungeonsave[16] == 0 {
            self.mset(106, 1, 15);
            self.mset(109, 1, 15);
        }
        if self.save.dungeonsave[21] == 0 {
            self.mset(66, 48, 188);
            self.mset(69, 48, 188);
            self.mset(67, 49, 15);
        }
        for xi in 0..8i32 {
            for yi in 0..8i32 {
                let ex = xi * 8;
                let ey = yi * 8;
                let m = self.mget(ex / 8 + self.mapx, ey / 8 + self.mapy);
                if m > 145 && m < 153 {
                    let replace = self.mget(ex / 8 + self.mapx + 1, ey / 8 + self.mapy);
                    self.mset(ex / 8 + self.mapx, ey / 8 + self.mapy, replace);
                    let fx = ex as f32;
                    let fy = ey as f32;
                    match m {
                        146 => self.spawn_octorock(fx, fy),
                        147 => self.spawn_moblin(fx, fy),
                        148 => self.spawn_keese(fx, fy),
                        149 => self.spawn_boss1(fx, fy),
                        150 => self.spawn_boss2(fx, fy),
                        151 => {
                            self.spawn_spike(fx, fy);
                            self.mset(ex / 8 + self.mapx, ey / 8 + self.mapy, 15);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // ── loaddoorsnpcs ─────────────────────────────────────────────────────

    /// Port of the Lua `loaddoorsnpcs(mloc)` function. `mloc` is the room
    /// index (0-based: row * 16 + col of the 8-tile grid).
    pub fn loaddoorsnpcs(&mut self, mloc: i32) {
        match mloc {
            // ── Overworld ─────────────────────────────────────────────
            3 => {
                self.spawn_door(56.0, 0.0, 0, 28.0, 56.0);
                self.spawn_npc(169, 32.0, 24.0, "Hi! Find the sword!", NpcAction::GiveSword);
            }
            13 => {
                if self.save.dungeonsave[16] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::OWBossCleared);
                }
            }
            14 => {
                self.spawn_door(56.0, 32.0, 1, 28.0, 44.0);
            }
            25 => {
                self.spawn_door(56.0, 24.0, 2, 28.0, 44.0);
            }
            28 => {
                self.spawn_door(56.0, 32.0, 3, 28.0, 44.0);
            }
            // ── Dungeon 1 ──────────────────────────────────────────────
            38 => {
                self.spawn_smallkey(28.0, 28.0, 0);
            }
            39 => {
                self.keyblock(1, 101, 38);
                self.keyblock(2, 101, 39);
            }
            40 => {
                if self.save.dungeonsave[4] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::BossRoom1Cleared);
                }
            }
            41 => {
                if self.save.dungeonsave[5] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::RocRoom);
                }
            }
            44 => {
                self.keyblock(6, 101, 43);
                if self.save.dungeonsave[7] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::PowRoom);
                }
            }
            45 => {
                if self.save.dungeonsave[10] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::SmallKey45);
                }
                self.spawn_blocktrigger(8.0, 24.0, BlockTriggerAction::D2Room46 { save_slot: 9 });
            }
            46 => {
                self.spawn_smallkey(8.0, 24.0, 10);
            }
            // ── Dungeon 2 ──────────────────────────────────────────────
            56 => {
                self.spawn_smallkey(28.0, 28.0, 11);
            }
            57 => {
                self.keyblock(12, 101, 56);
            }
            60 => {
                if self.save.dungeonsave[20] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::D2Boss {
                        tx1: 107, ty1: 1, tx2: 108, ty2: 1, save_slot: 20,
                    });
                }
            }
            // ── Dungeon 3 ──────────────────────────────────────────────
            98 => {
                self.spawn_flippup(28.0, 28.0);
            }
            99 => {
                self.spawn_blocktrigger(24.0, 48.0, BlockTriggerAction::D3Room99);
                self.spawn_blocktrigger(32.0, 48.0, BlockTriggerAction::D3Room99);
            }
            100 => {
                self.spawn_smallkey(28.0, 28.0, 17);
            }
            102 => {
                if self.save.dungeonsave[19] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::SmallKey102);
                }
            }
            104 => {
                if self.save.dungeonsave[24] == 1 {
                    self.spawn_noenemies(NoEnemiesAction::D3Boss2Cleared);
                }
            }
            115 => {
                if self.save.dungeonsave[18] == 1 {
                    self.spawn_orepup(28.0, 28.0, 25);
                    self.spawn_noenemies(NoEnemiesAction::D3Room115Cleared);
                }
                self.spawn_triforce(28.0, 28.0);
            }
            121 => {
                self.spawn_noenemies(NoEnemiesAction::ObeliskRoom);
            }
            _ => {}
        }
    }

    /// `keyblock(slot, tile, eff)` — if the dungeon-save slot is 0 (already
    /// consumed), replace the key-block tile with the passable floor tile.
    pub fn keyblock(&mut self, slot: usize, tile: i32, mapeff: usize) {
        self.mapeffect = mapeff;
        if slot < self.save.dungeonsave.len() && self.save.dungeonsave[slot] == 0 {
            for xi in 0..8i32 {
                for yi in 0..8i32 {
                    let tx = xi + self.mapx;
                    let ty = yi + self.mapy;
                    if self.mget(tx, ty) == tile {
                        self.mset(tx, ty, 12);
                    }
                }
            }
        }
    }
}
