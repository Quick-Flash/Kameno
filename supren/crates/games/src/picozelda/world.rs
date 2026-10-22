/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! World/room scripts (`loaddoorsnpcs`, `enemyloc`), game state machine
//! (`_init`, `_update`, `_draw`), and save/load wiring.

use super::game::{
    BlockTriggerAction, GameState, NoEnemiesAction, NpcAction, PicoZeldaGame, PicoZeldaSaveData,
    Wipe, WipeAction,
};
use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;
use supren_no_panic::no_panic;

/// Title screen vector logo data — verbatim from
/// `readvectorst`'s call site (`picozelda.p8:107`). See
/// `PicoZeldaGame::draw_vector_logo`'s doc comment for the encoding.
const LOGO_VECTORS: &str = "020,016,047,016,019,017,016,024,017,025,018,025,019,024,024,019,025,019,042,019,042,020,016,057,016,058,016,063,017,063,043,063,044,062,047,055,045,054,040,059,039,059,020,059,021,058,047,020,047,019,047,017,047,023,071,023,047,024,049,026,049,026,049,051,048,052,046,054,047,054,087,054,065,026,065,051,069,026,069,051,081,026,081,051,085,028,085,049,052,026,052,037,052,041,052,051,053,051,058,051,059,050,061,048,062,053,062,048,063,053,062,054,053,026,058,026,053,037,057,037,053,041,057,041,061,034,061,044,070,051,074,051,093,034,093,043,098,044,098,033,101,023,109,023,109,024,115,050,097,050,104,028,103,042,109,042,094,054,102,054,110,054,118,054,079,023,087,023,086,028,089,029,086,049,089,048,078,048,078,053,062,029,062,024,100,051,103,043,110,043,112,051,101,024,104,027,106,032,104,039,107,031,109,039,105,039,108,039,110,053,112,051,116,051,118,053,100,051,102,053,063,024,064,025,070,025,071,024,079,024,080,025,059,027,061,029,058,036,060,034,058,042,060,044,075,050,077,048,079,053,080,052,102,053,101,052,094,053,096,051,095,050,097,045,095,027,097,032,092,052,094,051,092,025,094,026,088,024,091,024,088,053,091,053,090,047,092,044,090,030,092,033,";

impl PicoZeldaGame {
    // ── startgame / new_game / load_game ─────────────────────────────────

    /// Reads save data (or starts fresh) and enters playing state
    /// immediately, skipping the title screen — used by tests and by
    /// anything else that needs a synchronously-ready game (this file's
    /// own smoke tests all rely on that contract). The real entry point
    /// used by `PicoZeldaLive::new` is [`Self::start_at_title`], which
    /// does the same save-state prep but shows the title screen first —
    /// see its doc comment.
    #[no_panic]
    pub fn startgame(&mut self, has_existing_save: bool) {
        self.pending_sfx = Some(16);
        if has_existing_save {
            self.load_game_state();
        } else {
            self.new_game_state();
        }
        self.enter_playing();
    }

    /// The real boot path (`_init()` -> `startgame()` in the Lua source,
    /// `picozelda.p8:99-145`): prep save state exactly like
    /// [`Self::startgame`], but land on `GameState::StartTitle` (vector
    /// logo + continue/new-game prompt) instead of jumping straight to
    /// gameplay. An earlier pass here always skipped straight to
    /// `Playing` — `GameState::StartTitle` existed as an enum value but
    /// nothing ever entered it, so the title screen simply never
    /// rendered ("there is no intro screen").
    #[no_panic]
    pub fn start_at_title(&mut self, has_existing_save: bool) {
        self.pending_sfx = Some(16);
        if has_existing_save {
            self.load_game_state();
        } else {
            self.new_game_state();
        }
        self.game_state = GameState::StartTitle;
    }

    /// Shared tail of `startgame()`'s Lua counterpart (`addplayer(px,py)`
    /// through `loadin()`, `picozelda.p8:135-144`) — spawn the player at
    /// the prepared start position and enter actual gameplay. Called
    /// directly by [`Self::startgame`], and by the title/intro sequence
    /// once the player has made their continue-or-new-game choice.
    #[no_panic]
    fn enter_playing(&mut self) {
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

    /// `startgame()`'s button-wait loop, adapted to per-frame polling
    /// (`picozelda.p8:114-124`: a blocking `while(timer>3) ... flip()`
    /// loop doesn't fit this port's async tick/draw split — same
    /// architectural adaptation already used for `movepboss`). X
    /// (button 5, `❎` in source) continues with whatever save state was
    /// already prepared; O (button 4, `🅾️`) discards it and starts fresh,
    /// then plays the intro cutscene before gameplay begins — matching
    /// `if (timer==2) then newcut(); newgame() end`.
    #[inline(never)]
    #[no_panic]
    fn update_title(&mut self) {
        if self.btnp(5) {
            self.start_wipe(WipeAction::TitleContinue);
        } else if self.btnp(4) {
            self.start_wipe(WipeAction::TitleNewGame);
        }
    }

    /// `newcut()` (`picozelda.p8:18-39`): 3 sequential text boxes over a
    /// black background with the triforce visible throughout, adapted
    /// from a blocking `while count(entarr)>1 do ... flip() end` loop to
    /// per-frame polling. Reuses the real `Text` entity/`update_text`
    /// (typewriter reveal, O-to-close) rather than a bespoke timer, so
    /// the cutscene's dialogue behaves identically to in-game NPC text.
    #[inline(never)]
    #[no_panic]
    fn update_intro(&mut self) {
        let text_idx = self
            .entities
            .iter()
            .find(|(_, e)| e.name == super::game::EntityName::Text)
            .map(|(i, _)| i);
        if let Some(idx) = text_idx {
            let Some(mut e) = self.entities.get(idx).cloned() else {
                return;
            };
            if self.update_text(idx, &mut e) {
                if let Some(slot) = self.entities.get_mut(idx) {
                    *slot = e;
                }
            } else {
                self.entities.remove(idx);
            }
            return;
        }
        // No text box currently up: either just starting, or the
        // previous one just closed — advance to the next line, or (once
        // all 3 have been shown) finish the cutscene and enter gameplay.
        match self.intro_step {
            0 => {
                self.spawn_text("this land is beset by beasts.");
                self.spawn_triforce();
            }
            1 => self.spawn_text("you must find the magic ore\nand slay the evil..."),
            2 => self.spawn_text("now go forth brave one. and\nbring peace..."),
            _ => {
                // `WipeAction::IntroFinished`'s resolution does a full
                // reset, not `dumploop()` — `dumploop()` always preserves
                // whatever's in slot 0 on the assumption it's the player,
                // but during the intro slot 0 holds the cutscene's own
                // `Text`/`Triforce` entity (no player exists yet —
                // `enter_playing()` is what adds one). Leaving that
                // assumption unchecked would carry a leftover intro
                // entity into slot 0 of the just-started game, then
                // `add_player` would land the real player at whatever the
                // next free slot is instead of slot 0 — silently breaking
                // every place that assumes the player lives at index 0.
                self.start_wipe(WipeAction::IntroFinished);
                return;
            }
        }
        self.intro_step += 1;
    }

    /// Apply the transition a completed [`Wipe`] was deferring — see its
    /// doc comment.
    #[no_panic]
    pub(super) fn resolve_wipe(&mut self, action: WipeAction) {
        match action {
            WipeAction::TitleContinue => self.enter_playing(),
            WipeAction::TitleNewGame => {
                self.new_game_state();
                self.intro_step = 0;
                self.game_state = GameState::Intro;
            }
            WipeAction::IntroFinished => {
                self.entities = super::game::EntityPool::new();
                self.enter_playing();
            }
            WipeAction::DoorTeleport { mgo, pgox, pgoy } => {
                let tx = (mgo % 16) * 8;
                let ty = (mgo / 16) * 8;
                self.tmapx = tx;
                self.tmapy = ty;
                self.mapx = tx;
                self.mapy = ty;
                if let Some(p) = self.entities.get_mut(0) {
                    p.x = pgox;
                    p.y = pgoy;
                }
                self.loadin();
            }
            WipeAction::EnterGameOver => self.game_state = GameState::GameOver,
            WipeAction::EnterWinGame => self.game_state = GameState::WinGame,
            WipeAction::WinGameToTitle => {
                self.entities = super::game::EntityPool::new();
                self.start_at_title(true);
            }
        }
    }

    #[no_panic]
    fn new_game_state(&mut self) {
        self.save = PicoZeldaSaveData::new_game();
        self.mapx = 0;
        self.mapy = 24;
        self.tmapx = 0;
        self.tmapy = 24;
        self.start_mapx = 0;
        self.start_mapy = 24;
        self.start_px = 32.0;
        self.start_py = 32.0;
    }

    /// Matches `loadgame()`'s `if mapnum == ... then mapx/mapy/px/py = ...`
    /// table (`picozelda.p8:73-95`) exactly.
    #[no_panic]
    fn load_game_state(&mut self) {
        let mapnum = self.save.mapnum;
        let (mx, my, px, py) = match mapnum {
            1 => (72, 24, 32.0, 48.0),
            2 => (112, 24, 32.0, 48.0),
            3 => (40, 56, 32.0, 48.0),
            _ => (0, 24, 32.0, 32.0),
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

    /// Matches `loadin()` (`picozelda.p8:303-311`) — critically, it sets
    /// the player's `safex`/`safey` (the position `fall_state`
    /// teleports back to after a pit) to their **current** position as
    /// the very first thing it does. An earlier pass here never set
    /// `safex`/`safey` here at all — only during the one frame a room
    /// transition triggers — so falling into a pit anywhere else
    /// respawned the player at a stale position (often the same hazard
    /// tile, or wherever the last room transition happened to leave
    /// them), immediately re-triggering `fall_state` forever: exactly
    /// "pits damage you, then the game stops."
    #[no_panic]
    pub fn loadin(&mut self) {
        if let Some(p) = self.entities.get(0) {
            let (px, py) = (p.x, p.y);
            if let Some(p) = self.entities.get_mut(0)
                && let super::game::EntityKind::Player(ref mut pd) = p.kind
            {
                pd.safex = px;
                pd.safey = py;
            }
        }
        self.last_put();
        self.last_add();
        self.enemyloc();
        let mloc = self.room_index();
        self.loaddoorsnpcs(mloc);
        self.dark = self.save.mapnum != 0;
    }

    #[no_panic]
    fn room_index(&self) -> i32 {
        let rx = self.mapx / 8;
        let ry = self.mapy / 8;
        ry * 16 + rx
    }

    // ── _update ───────────────────────────────────────────────────────────

    #[no_panic]
    pub fn game_update(&mut self) {
        // `fancycls()` in progress: matches the source's total block
        // (nothing else runs, no matter what `game_state` is) — see
        // `Wipe`'s doc comment. Every other kind of update is skipped
        // entirely until the wipe finishes, at which point the
        // transition it was deferring finally applies.
        if let Some(wipe) = self.wipe {
            let step = wipe.step + 1;
            // `> ` (not `>=`): a frame with `step == WIPE_TOTAL_STEPS`
            // still needs to draw once (every bar painted, fully black)
            // before the transition it was deferring applies — otherwise
            // the wipe would cut from "almost fully black" straight to
            // the new scene, missing the one-frame fully-black beat the
            // source's own last `flip()` (inside the loop, before it
            // returns) produces.
            if step > PicoZeldaGame::WIPE_TOTAL_STEPS {
                self.wipe = None;
                self.resolve_wipe(wipe.action);
            } else {
                self.wipe = Some(Wipe { step, ..wipe });
            }
            return;
        }
        match self.game_state {
            GameState::StartTitle => {
                self.update_title();
                return;
            }
            GameState::Intro => {
                self.update_intro();
                return;
            }
            GameState::Playing => {}
            GameState::GameOver => {
                // `gameover()` (`picozelda.p8:265-273`) blocks on
                // `while (btn(❎) == false) do ... end` then does
                // `entarr = {}` (a full reset) *before* calling
                // `startgame()` again, with no wipe on the way out (see
                // `WipeAction::WinGameToTitle`'s doc comment for why
                // `wingame()` differs). An earlier pass here had no way
                // to leave this state at all (once shown, "GAME OVER"
                // was a dead end with no button ever polled) — and even
                // after adding the restart, it never reset
                // `self.entities`. `add_player` only ever overwrites
                // slot 0, so every enemy/pickup/door still alive at the
                // moment of death silently survived the restart and
                // accumulated alongside whatever the reloaded room
                // spawns.
                if self.btnp(5) {
                    self.entities = super::game::EntityPool::new();
                    self.start_at_title(true);
                }
                return;
            }
            GameState::WinGame => {
                // `wingame()` (`picozelda.p8:275-297`) wipes again on
                // its own way out, unlike `gameover()` — see
                // `WipeAction::WinGameToTitle`.
                if self.btnp(5) {
                    self.start_wipe(WipeAction::WinGameToTitle);
                }
                return;
            }
        }
        // `_update()`'s own "check for textboxes" pass (`picozelda.p8:
        // 216-219`): `pause` is recomputed fresh from live entity state
        // every single frame, not persisted across frames. An earlier
        // pass here only ever *set* `self.pause = true` (inside
        // `update_text`) and never recomputed/cleared it once the text
        // entity closed and was removed — so once *any* text box had
        // ever appeared (NPC dialogue, a pickup message, anything),
        // `self.pause` stayed `true` forever, permanently short-
        // circuiting this whole function through the branch below on
        // every subsequent frame: "stuck after the text."
        self.pause = self
            .entities
            .iter()
            .any(|(_, e)| e.name == super::game::EntityName::Text);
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
            // Source's `checkdamage` sets `state=4` (damage/hurt-flash)
            // in the very same frame it lands the killing blow, and
            // `gameover()` (called right after, from `_update()`'s own
            // tail check) blocks immediately — so the normal `_draw()`
            // for *that* frame never runs at all; the frame `fancycls()`
            // wipes over is whichever one last actually drew, which is
            // from *before* the fatal hit, i.e. before `state` became 4.
            // The net effect: the death fade always shows the player
            // looking normal, never mid-hurt-flash. This port's wipe
            // instead freezes live entity state and keeps redrawing it
            // every frame for the wipe's whole duration (see `Wipe`'s
            // doc comment) — so without resetting `state` here, a death
            // that (as it almost always does) lands while `state==4` is
            // still active would render the player hurt-flashing for the
            // entire ~2.3s fade instead of looking normal.
            if let Some(p) = self.entities.get_mut(0) {
                p.state = 0;
                p.hsp = 0.0;
                p.vsp = 0.0;
            }
            self.start_wipe(WipeAction::EnterGameOver);
            return;
        }
        self.update_player();
        if self.tmapx != self.mapx || self.tmapy != self.mapy {
            // check_bounds (inside update_player) just set tmapx/tmapy this
            // frame — start the scroll (see `do_scroll`'s doc comment).
            // Does NOT touch mapx/mapy or call loadin() yet — that
            // happens once the scroll actually completes, and *that's*
            // what updates safex/safey (loadin()'s own job — see its
            // doc comment), not this trigger point.
            //
            // `dumploop()` (clear the entity pool down to just the
            // player) belongs *here*, matching the source's `_update()`
            // (`picozelda.p8:231-248`), which calls it every frame the
            // scroll is in progress, before `mapx` moves — not inside
            // `loadin()` (called once the scroll *completes*), which an
            // earlier pass here did. Old-room enemies/NPCs/pickups have
            // no reason to keep existing once a transition starts (the
            // source's own dumploop wipes them immediately), and with
            // `loadin()` too late to matter, they sat frozen in their old
            // screen position for the entire 16-frame scroll instead of
            // disappearing — "enemies don't scroll, they stay in the
            // same spot on the screen."
            self.entities.dumploop();
            self.scroll_from_x = self.mapx;
            self.scroll_from_y = self.mapy;
            self.scroll_step = 0;
            return;
        }
        self.update_entities();
    }

    /// Ports the Lua source's smooth room-transition scroll
    /// (`picozelda.p8:231-248`) — `mapx += xdif` where `xdif = ±0.5`
    /// tiles/frame, run for 16 frames to cross one 8-tile room, with the
    /// player's own on-screen position shifted `-xdif*8` (4px/frame) the
    /// opposite direction each frame so they appear to walk seamlessly
    /// from one edge of the old room to the matching edge of the new one
    /// while the background steps across underneath. `mapx`/`mapy`
    /// themselves only change once, at the very end (`display_mapx`/
    /// `display_mapy` — not `mapx`/`mapy` directly — is what `draw_map`
    /// actually reads while a scroll is in progress), matching the
    /// source's own floor-at-read semantics without needing `mapx`/`mapy`
    /// to become floats. An earlier pass here just snapped `mapx = tmapx`
    /// instantly on the same frame the transition triggered, skipping
    /// this animation entirely — not merely a missing visual flourish:
    /// entities in the new room (enemies, etc.) would start ticking
    /// immediately while the player was still visually "in" the old
    /// room's screen position, which is part of what made room
    /// transitions feel broken.
    #[no_panic]
    fn do_scroll(&mut self) {
        // `delta_tiles` is in map *tile* units (e.g. 8 for one room); the
        // player position compensation is in *pixels* (1 tile = 8px), so
        // total pixel compensation over 16 frames = delta_tiles * 8 —
        // matching Lua's `obj.x -= xdif*8` (xdif in tiles/frame) summed
        // over the 16-frame scroll.
        let delta_tiles_x = self.tmapx - self.scroll_from_x;
        let delta_tiles_y = self.tmapy - self.scroll_from_y;
        self.scroll_step += 1;
        if let Some(p) = self.entities.get_mut(0) {
            p.x -= delta_tiles_x as f32 * 8.0 / 16.0;
            p.y -= delta_tiles_y as f32 * 8.0 / 16.0;
        }
        if self.scroll_step >= 16 {
            self.mapx = self.tmapx;
            self.mapy = self.tmapy;
            self.loadin();
        }
    }

    // ── _draw ─────────────────────────────────────────────────────────────

    #[no_panic]
    pub fn game_draw(&self, screen: &mut Pico8Screen<'_>) {
        match self.game_state {
            GameState::StartTitle => self.draw_title(screen),
            GameState::Intro => self.draw_intro(screen),
            // `gameover()`/`wingame()` (`picozelda.p8:265-301`) both call
            // `fancycls()` (a black wipe) then `pal()` before their
            // button-wait loop, and draw over that cleared black screen
            // (`wingame()` redraws `mapdrawex(64,0)` -- a fixed decorative
            // room, not the live gameplay one -- as its own backdrop;
            // `gameover()` draws nothing behind its text at all). Neither
            // ever shows the live room/entities the player just died or
            // won in -- an earlier pass here left the live scene drawn
            // underneath a small text box instead, which is a much
            // smaller, very different-looking screen.
            GameState::GameOver => Self::draw_gameover(screen),
            GameState::WinGame => self.draw_win(screen),
            GameState::Playing => {
                screen.rectfill(0, 0, 127, 127, 0);
                if self.dark {
                    PicoZeldaGame::apply_darken_palette(screen);
                }
                self.draw_map(self.display_mapx(), self.display_mapy(), screen);
                self.draw_entities(screen);
                if let Some(p) = self.entities.get(0) {
                    self.draw_player(p, screen);
                }
                if self.dark {
                    screen.pal_reset();
                }
            }
        }
        if let Some(wipe) = self.wipe {
            Self::draw_wipe(wipe, screen);
        }
    }

    /// `fancycls()`'s own drawing half (`picozelda.p8:252-260`): a black
    /// striped wipe drawn *on top of* whatever `game_draw`'s state-specific
    /// branch above just rendered — the pre-transition scene the wipe is
    /// covering (see `Wipe`'s doc comment). Draws every bar from step 0
    /// through the current step every frame, not just the current step's
    /// marginal bar, since the source's stripes accumulate (it never
    /// calls `cls()` between `flip()`s) but this port redraws the whole
    /// backdrop fresh each frame.
    #[no_panic]
    fn draw_wipe(wipe: Wipe, screen: &mut Pico8Screen<'_>) {
        for step in 0..wipe.step {
            let x = (step % 17) as i32;
            let y = (step / 17) as i32;
            let ch = x * 8 + y * 2;
            screen.rectfill(0, ch, 127, ch + 1, 0);
        }
    }

    /// `gameover()` (`picozelda.p8:265-273`, its drawing half): plain
    /// text over the black-wiped screen, no box/backdrop.
    #[inline(never)]
    #[no_panic]
    fn draw_gameover(screen: &mut Pico8Screen<'_>) {
        screen.rectfill(0, 0, 127, 127, 0);
        screen.print("game over", 49, 56, 7);
        screen.print("press X to retry", 32, 64, 7);
    }

    /// `wingame()` (`picozelda.p8:275-289`, its drawing half): the fixed
    /// decorative room at `mapdrawex(64,0)` as a backdrop, not the live
    /// gameplay scene.
    #[inline(never)]
    #[no_panic]
    fn draw_win(&self, screen: &mut Pico8Screen<'_>) {
        screen.rectfill(0, 0, 127, 127, 0);
        self.draw_map(64, 0, screen);
        screen.print("the land is at peace!", 22, 56, 7);
        screen.print("press X to play again!", 18, 64, 7);
    }

    /// `startgame()`'s own drawing (`picozelda.p8:102-119`, the part
    /// before the button-wait loop): a decorative overworld room as
    /// backdrop, the "the legend of ... pico!" wordmark, the vector-line
    /// logo, and the continue/new-game prompt. Source uses the actual
    /// `❎`/`🅾️` PICO-8 button glyphs in the prompt text; this port's
    /// `print()` is 7-bit-ASCII only (see `crate::pico8::renderer::
    /// Pico8Screen::print`), so plain "X"/"O" letters are used instead — same
    /// substitution already used for in-game button-prompt text
    /// elsewhere in this port.
    #[inline(never)]
    #[no_panic]
    fn draw_title(&self, screen: &mut Pico8Screen<'_>) {
        screen.rectfill(0, 0, 127, 127, 0);
        self.draw_map(16, 48, screen);
        screen.print("the legend of", 49, 16, 12);
        Self::draw_vector_logo(screen, 8);
        screen.print("pico!", 49, 56, 12);
        screen.print("2021 thesebonesalone\nX: continue\nO: new game", 16, 65, 7);
    }

    #[inline(never)]
    #[no_panic]
    fn draw_intro(&self, screen: &mut Pico8Screen<'_>) {
        screen.rectfill(0, 0, 127, 127, 0);
        for (_, e) in self.entities.iter() {
            self.draw_entity(e, screen);
        }
    }

    /// `readvectorst(st,col)` (`picozelda.p8:160-175`): draws the title
    /// screen's "zelda" wordmark logo from a compact string encoding —
    /// groups of four 3-digit numbers (`x1,y1,x2,y2`, 16 chars per line
    /// segment including commas) rather than a literal coordinate array,
    /// which is how the original PICO-8 cart keeps this under its token/
    /// char budget. Ported as a direct string-parse (not hand-transcribed
    /// into a Rust array) specifically so the ~90-segment coordinate list
    /// is copied verbatim from source instead of retyped by hand, where a
    /// single mistyped digit among ~360 numbers would be effectively
    /// unreviewable.
    ///
    /// Each segment draws 4 times with a ±0.5 (pre-rounding) offset
    /// jitter applied identically to both endpoints (`for x=-0.5,0.5 do
    /// for y=-0.5,0.5 do ... end end` — a PICO-8 `for` with default step
    /// 1 over that range visits exactly `-0.5` and `0.5`), a cheap
    /// antialiasing/thickening trick. Since every coordinate in the data
    /// is a non-negative integer, `floor(n±0.5)` is always exactly `n` or
    /// `n-1`, so this is ported as 4 integer-offset line draws rather
    /// than needing float coordinates on `line()`.
    #[no_panic]
    fn draw_vector_logo(screen: &mut Pico8Screen<'_>, col: i32) {
        let s = LOGO_VECTORS.as_bytes();
        let digit = |i: usize| (s[i] - b'0') as i32;
        let num3 = |off: usize| digit(off) * 100 + digit(off + 1) * 10 + digit(off + 2);
        let mut pc = 0usize;
        while pc + 16 <= s.len() {
            let (x1, y1, x2, y2) = (num3(pc), num3(pc + 4), num3(pc + 8), num3(pc + 12));
            for (dx, dy) in [(0, 0), (0, -1), (-1, 0), (-1, -1)] {
                screen.line(x1 + dx, y1 + dy, x2 + dx, y2 + dy, col);
            }
            pc += 16;
        }
    }

    // ── enemyloc ─────────────────────────────────────────────────────────

    /// Scan the 8×8 room grid for enemy/spawn markers (146-152) and replace
    /// each with the decorative tile from the adjacent column. Spawn the
    /// corresponding enemy entity.
    #[no_panic]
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

    /// `movepboss()` (`picozelda.p8:989-998`) — the source pans the
    /// "camera" (really just the player's own drawn position, since this
    /// game has no true scrolling camera — see `draw_map`'s doc comment)
    /// by moving the player up 8px over 16 synchronous draw+flip calls
    /// (a blocking render loop bypassing the normal update cycle
    /// entirely — a PICO-8-specific technique with no equivalent here,
    /// since drawing always happens after `tick()` returns, controlled
    /// by the host's own render loop). Applies just the net effect (the
    /// permanent 8px upward shift — nothing in the source ever resets
    /// it back) instantly instead of animating it; music stop/resume is
    /// skipped (audio is a no-op stub throughout this codebase).
    #[no_panic]
    fn movepboss(&mut self) {
        if let Some(p) = self.entities.get_mut(0) {
            p.y -= 8.0;
        }
    }

    /// Ported directly from `loaddoorsnpcs()` (`picozelda.p8:1013-1291`)
    /// as a literal sequence of independent `if` checks — matching the
    /// source's own structure exactly, not a `match`, because several
    /// room indices (e.g. 38) have **two separate, independent** blocks
    /// in the source that must both run; a `match` can't express that
    /// (each pattern must be distinct). An earlier pass here only
    /// covered ~19 of the source's ~44 conditions, with fabricated
    /// content (wrong positions, wrong items, wrong save slots, wrong
    /// door destinations) for the ones it did have — see
    /// `PICOZELDA_PORT_PLAN.md`'s bug-fix log for the full
    /// investigation. `mloc` is the room index (`flr(mapx/8) +
    /// 16*flr(mapy/8)`, matching `room_index()`).
    #[no_panic]
    pub fn loaddoorsnpcs(&mut self, mloc: i32) {
        // ── Dungeon 1 ────────────────────────────────────────────────
        if mloc == 40 && self.save.dungeonsave[4] == 1 {
            self.spawn_noenemies(NoEnemiesAction::Room40BossCleared);
            self.movepboss();
        }
        if mloc == 41 && self.save.has_roc == 0 {
            self.spawn_noenemies(NoEnemiesAction::Room41RocReward);
        }
        if mloc == 56 {
            self.keyblock(3);
        }
        if mloc == 59 {
            self.spawn_smallkey(24.0, 24.0, 1);
        }
        // ── Dungeon 2 ────────────────────────────────────────────────
        if mloc == 12 {
            self.spawn_smallkey(32.0, 16.0, 14);
        }
        if mloc == 29 {
            self.keyblock(13);
        }
        if mloc == 44 && self.save.has_pow == 0 {
            self.spawn_powpup(28.0, 16.0);
        }
        if mloc == 60 {
            if self.save.dungeonsave[12] == 1 {
                self.spawn_noenemies(NoEnemiesAction::Room60);
            } else {
                self.setat(24.0, 8.0, 15);
                self.setat(32.0, 8.0, 15);
            }
        }
        if mloc == 61 {
            self.keyblock(11);
        }
        if mloc == 62 {
            if self.save.mapnum != 2 {
                self.save.mapnum = 2;
            }
            self.spawn_door(32.0, 56.0, 2, 40.0, 48.0);
        }
        if mloc == 46 {
            if self.save.dungeonsave[9] == 1 {
                self.spawn_blocktrigger(24.0, 32.0, BlockTriggerAction::Room46 { save_slot: 9 });
            } else {
                self.setat(8.0, 24.0, 15);
            }
        }
        if mloc == 45 && self.save.dungeonsave[10] == 1 {
            self.spawn_noenemies(NoEnemiesAction::Room45SmallKey);
        }
        // ── Dungeon 3 ────────────────────────────────────────────────
        if mloc == 117 {
            self.spawn_door(32.0, 56.0, 7, 32.0, 40.0);
            if self.save.mapnum != 3 {
                self.save.mapnum = 3;
            }
        }
        if mloc == 116 {
            self.spawn_flippup(28.0, 28.0);
        }
        if mloc == 99 {
            self.spawn_blocktrigger(8.0, 48.0, BlockTriggerAction::Room99);
        }
        if mloc == 102 && self.save.dungeonsave[19] == 1 {
            self.spawn_noenemies(NoEnemiesAction::Room102SmallKey);
        }
        if mloc == 119 {
            self.keyblock(20);
        }
        if mloc == 105 {
            self.spawn_triforce();
        }
        if mloc == 104 {
            if self.save.dungeonsave[21] == 1 {
                self.setat(24.0, 56.0, 100);
                self.movepboss();
                self.spawn_noenemies(NoEnemiesAction::Room104BossCleared);
            } else {
                self.setat(8.0, 24.0, 15);
                self.setat(8.0, 32.0, 15);
            }
        }
        if mloc == 121 {
            let any_ore = (29..=32).any(|i| self.save.dungeonsave[i] == 1);
            if any_ore
                || self.save.dungeonsave[4] == 1
                || self.save.dungeonsave[16] == 1
                || self.save.dungeonsave[21] == 1
            {
                self.spawn_text("something is calling out.\n'bring me ore...'");
            } else {
                self.setat(24.0, 8.0, 15);
                self.setat(32.0, 8.0, 15);
                self.spawn_text("something is calling out.\n'you are worthy...'");
            }
        }
        if mloc == 115 {
            if self.save.dungeonsave[18] == 1 {
                self.spawn_noenemies(NoEnemiesAction::Room115);
            } else {
                self.setat(48.0, 24.0, 15);
                self.setat(48.0, 32.0, 15);
            }
        }
        // ── Overworld ────────────────────────────────────────────────
        if mloc == 49 {
            self.spawn_bigheart(16.0, 24.0, 25);
        }
        if mloc == 7 {
            self.spawn_door(32.0, 32.0, 117, 32.0, 48.0);
            if self.save.mapnum != 0 {
                self.save.mapnum = 0;
            }
        }
        if mloc == 54 {
            self.spawn_bigheart(48.0, 24.0, 26);
        }
        if mloc == 38 {
            self.spawn_bigheart(48.0, 8.0, 27);
        }
        if mloc == 21 {
            self.spawn_bigheart(48.0, 32.0, 28);
        }
        if mloc == 4 {
            self.spawn_orepup(16.0, 24.0, 29);
        }
        if mloc == 55 {
            self.spawn_orepup(32.0, 40.0, 30);
        }
        if mloc == 13 && self.save.dungeonsave[16] == 1 {
            self.movepboss();
            self.setat(32.0, 56.0, 100);
            self.spawn_noenemies(NoEnemiesAction::Room13BossCleared);
        }
        if mloc == 16 {
            self.spawn_door(16.0, 24.0, 96, 16.0, 40.0);
            self.addnpc(168, "welcome to pico village! make\nyourself at home!");
        }
        if mloc == 17 {
            self.spawn_door(40.0, 24.0, 112, 32.0, 40.0);
            let text = if self.save.has_sword == 1 {
                "do be careful with that\nsword!"
            } else {
                "i think the man on the beach\nfound a sword..."
            };
            self.addnpc(184, text);
        }
        if mloc == 112 {
            self.addnpc(167, "find four ore and something\ngood will happen!");
            self.spawn_door(32.0, 48.0, 17, 40.0, 32.0);
        }
        if mloc == 50 {
            self.spawn_door(16.0, 40.0, 113, 32.0, 40.0);
        }
        if mloc == 113 {
            self.spawn_door(32.0, 48.0, 50, 16.0, 48.0);
            if self.save.has_sword == 1 {
                // Source: "press 🅾️ to slice stuff!" — `print()` only
                // handles 7-bit ASCII (masks each byte with `&0x7F`), so
                // the PICO-8 button glyph is spelled out as "O" instead
                // of using the actual emoji (which would render as
                // garbage: multi-byte UTF-8 split across 4 bogus glyph
                // lookups).
                self.spawn_npc(
                    182,
                    32.0,
                    24.0,
                    "press O to slice stuff!\nhave fun!",
                    NpcAction::None,
                );
            } else {
                self.spawn_npc(
                    182,
                    32.0,
                    24.0,
                    "i found this sword washed up.\nyou can have it!",
                    NpcAction::GiveSword,
                );
            }
        }
        if mloc == 0 {
            self.spawn_door(32.0, 32.0, 127, 32.0, 48.0);
        }
        if mloc == 127 {
            self.spawn_door(32.0, 56.0, 0, 32.0, 40.0);
        }
        if mloc == 124 {
            self.spawn_door(32.0, 56.0, 35, 48.0, 32.0);
        }
        if mloc == 126 || mloc == 125 {
            self.spawn_orepup(28.0, 28.0, (mloc - 94) as usize);
        }
        if mloc == 35 {
            self.spawn_door(48.0, 24.0, 124, 32.0, 48.0);
        }
        if mloc == 1 {
            self.spawn_door(24.0, 40.0, 97, 40.0, 40.0);
        }
        if mloc == 2 {
            if self.save.mapnum != 0 {
                self.save.mapnum = 0;
            }
            self.spawn_door(40.0, 40.0, 62, 32.0, 48.0);
        }
        if mloc == 96 {
            self.spawn_door(16.0, 48.0, 16, 16.0, 32.0);
        }
        if mloc == 97 {
            self.spawn_door(40.0, 48.0, 1, 24.0, 48.0);
        }
        if mloc == 38 {
            if self.save.mapnum != 0 {
                self.save.mapnum = 0;
            }
            self.spawn_door(24.0, 32.0, 57, 32.0, 48.0);
        }
        if mloc == 57 {
            if self.save.mapnum != 1 {
                self.save.mapnum = 1;
            }
            self.spawn_door(32.0, 54.0, 38, 24.0, 40.0);
        }
    }

    /// `keyblock(slot, tile, eff)` — if the dungeon-save slot is 0 (already
    /// consumed), replace the key-block tile with the passable floor tile.
    /// Ported directly from `keyblock(place)` (`picozelda.p8:932-946`) —
    /// a single-argument function (an earlier pass here had an invented
    /// 3-arg `(slot, tile, mapeff)` signature that bore no resemblance).
    /// Always looks for tile id 101 specifically (not a caller-supplied
    /// tile id), scans tile-local coordinates `0..=8` **inclusive** (9×9,
    /// not 8×8 — matches the source's own `for x=0,8 do` verbatim; this
    /// reads one tile row/column into the *next* room, which is what the
    /// source does too, not a bug to "fix"), and only ever unlocks the
    /// **last** matching position found (the source's `bx,by` are only
    /// used once, after both loops complete, not applied on
    /// first-match).
    #[no_panic]
    pub fn keyblock(&mut self, place: usize) {
        self.mapeffect = place;
        let (mut bx, mut by) = (0i32, 0i32);
        for xi in 0..=8i32 {
            for yi in 0..=8i32 {
                if self.spcheck(xi as f32 * 8.0, yi as f32 * 8.0) == 101 {
                    bx = xi * 8;
                    by = yi * 8;
                }
            }
        }
        if place < self.save.dungeonsave.len() && self.save.dungeonsave[place] == 0 {
            self.setat(bx as f32, by as f32, 12);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test helper: run `game_update()` until an in-progress `Wipe`
    /// resolves (its deferred transition applies) and the game is out of
    /// the `fancycls()` blocked state entirely. Every state transition
    /// that used to apply immediately (title -> playing/intro, door
    /// teleport, game-over/win-game entry, win-game -> title) now goes
    /// through a 68-frame wipe first -- see `Wipe`'s doc comment -- so
    /// tests that used to assert on the post-transition state after a
    /// single `game_update()` call need to fast-forward through it.
    fn finish_wipe(g: &mut PicoZeldaGame) {
        while g.wipe.is_some() {
            g.game_update();
        }
    }

    /// Regression test for "there is no intro screen": the real entry
    /// point must land on `StartTitle`, not skip straight to `Playing`
    /// (an earlier pass here had `GameState::StartTitle` as an unused
    /// enum value — nothing ever entered it).
    #[test]
    fn start_at_title_lands_on_the_title_screen_not_playing() {
        let mut g = PicoZeldaGame::new();
        g.start_at_title(false);
        assert_eq!(g.game_state, GameState::StartTitle);
        assert!(
            g.entities.get(0).is_none(),
            "no player until a choice is made"
        );
    }

    /// Pressing X (continue) at the title screen must skip the intro
    /// cutscene and enter gameplay directly, using whatever save state
    /// `start_at_title` already prepared.
    #[test]
    fn continue_button_enters_playing_directly() {
        let mut g = PicoZeldaGame::new();
        g.start_at_title(false);
        g.btn_held = 1 << 5; // X
        g.game_update();
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::Playing);
        assert!(g.entities.get(0).is_some(), "player must now exist");
    }

    /// Pressing O (new game) at the title screen must play the 3-text
    /// intro cutscene before gameplay begins, not skip straight to
    /// `Playing` like continue does.
    #[test]
    fn new_game_button_plays_the_intro_cutscene_before_playing() {
        let mut g = PicoZeldaGame::new();
        g.start_at_title(false);
        g.btn_held = 1 << 4; // O
        g.game_update();
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::Intro);
        assert!(
            g.entities.get(0).is_none(),
            "still no player during the cutscene"
        );

        // Drive the cutscene to completion: close each text box (O, once
        // past the reveal-lockout) and let the next one spawn, for all 3
        // lines, then confirm it hands off into real gameplay.
        g.btn_held = 0;
        for _ in 0..3 {
            // Let the typewriter reveal run past the `timer > 4` lockout,
            // then close this text box with O.
            for _ in 0..10 {
                g.game_update();
            }
            g.btn_held = 1 << 4;
            g.game_update();
            g.btn_held = 0;
        }
        // A few more frames for the "no text left" branch to advance
        // intro_step to completion and start the hand-off wipe into
        // enter_playing().
        for _ in 0..3 {
            g.game_update();
        }
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::Playing);
        assert!(
            g.entities.get(0).is_some(),
            "player must exist after the cutscene"
        );
    }

    /// Regression test for "when you die, it's not supposed to show the
    /// damage animation, just the screen fading and the character
    /// looking normal": in the source, the killing blow's own
    /// `checkdamage` sets `state=4` (hurt-flash) the very same frame
    /// `gameover()` is called, but `gameover()` blocks immediately, so
    /// the normal `_draw()` for that frame never actually runs -- the
    /// frame `fancycls()` wipes over is whichever one last drew, which
    /// is from *before* the fatal hit, before `state` became 4. This
    /// port's wipe instead freezes and keeps redrawing live entity state
    /// for the wipe's whole ~2.3s duration (see `Wipe`'s doc comment),
    /// so without resetting `state` at the death trigger, the player
    /// would render hurt-flashing the entire time instead of looking
    /// normal.
    #[test]
    fn death_resets_damage_flash_state_before_the_wipe_starts() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        if let Some(p) = g.entities.get_mut(0) {
            p.hp = 0;
            p.state = 4;
            p.timer = 8.0;
            p.hsp = 1.0;
            p.vsp = -1.0;
        }
        g.game_update();
        assert!(
            g.wipe.is_some(),
            "the killing blow must start a wipe, not cut instantly"
        );
        let p = g.entities.get(0).expect("player");
        assert_eq!(
            p.state, 0,
            "damage/hurt-flash state must be cleared before the death fade begins, \
             not shown throughout it"
        );
        assert_eq!(p.hsp, 0.0, "knockback velocity must also be cleared");
        assert_eq!(p.vsp, 0.0, "knockback velocity must also be cleared");
    }

    /// Regression test for "colors get darker in dungeons and this isn't
    /// happening": `draw_darken`'s old body was a literal no-op stub (`let
    /// _ = screen;`), so `self.dark` was set correctly but had zero
    /// visible effect. Renders the exact same room content twice, once
    /// with `dark=false` and once with `dark=true`, and checks the
    /// rendered pixels actually differ (not just that no panic occurs).
    #[test]
    fn dungeon_rooms_render_visibly_darker_than_the_overworld() {
        use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

        fn render(dark: bool) -> [supren_render::PixelRow; 128] {
            let mut g = PicoZeldaGame::new();
            g.startgame(false);
            g.spawn_octorock(40.0, 40.0);
            g.dark = dark;
            let mut buf = [[[0u8; 3]; (240) / 2]; 128];
            let mut state = Pico8State::new();
            let target = ScreenTarget {
                buf: &mut buf,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            };
            let mut screen =
                Pico8Screen::with_target(&mut state, target).with_gfx(super::super::data::GFX_DATA);
            g.game_draw(&mut screen);
            buf
        }

        let lit = render(false);
        let dark = render(true);
        assert_ne!(
            lit, dark,
            "a dungeon room (dark=true) must render different pixels than \
             the same room lit (dark=false), not silently ignore the flag"
        );
        // The palette must actually reset after drawing, not leak into
        // whatever renders next -- draw the same lit scene again through
        // a screen that just finished a `dark` pass and confirm it's
        // unaffected.
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_octorock(40.0, 40.0);
        g.dark = true;
        let mut buf = [[[0u8; 3]; (240) / 2]; 128];
        let mut state = Pico8State::new();
        let target = ScreenTarget {
            buf: &mut buf,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        };
        let mut screen =
            Pico8Screen::with_target(&mut state, target).with_gfx(super::super::data::GFX_DATA);
        g.game_draw(&mut screen); // dark pass
        g.dark = false;
        g.game_draw(&mut screen); // lit pass, same screen/state reused
        assert_eq!(
            buf,
            render(false),
            "palette must be fully reset after a dark draw, not bleed into a later lit one"
        );
    }

    /// `draw_title`/`draw_intro` (including the vector logo parser) must
    /// not panic — sweeps every reachable `game_state`.
    #[test]
    fn title_and_intro_draw_without_panicking() {
        use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
        let mut buf = [[[0u8; 3]; (240) / 2]; 128];
        let mut state = Pico8State::new();
        let target = ScreenTarget {
            buf: &mut buf,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        };
        let mut screen = Pico8Screen::with_target(&mut state, target);

        let mut g = PicoZeldaGame::new();
        g.start_at_title(false);
        g.game_draw(&mut screen);

        g.btn_held = 1 << 4; // O -- enter the intro cutscene
        g.game_update();
        g.game_draw(&mut screen);
    }

    /// Regression test: `startgame(false)` (fresh game) must land at the
    /// exact `mapx/mapy/px/py` the Lua source's `loadgame()`'s
    /// `mapnum == 0` branch uses (`picozelda.p8:73-78`) — an earlier pass
    /// here used unrelated placeholder values (`px=4,py=28` instead of
    /// `32,32`), spawning the player at the wrong tile in the room.
    #[test]
    fn new_game_spawns_at_the_source_overworld_position() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        assert_eq!(g.mapx, 0);
        assert_eq!(g.mapy, 24);
        let p = g.entities.get(0).expect("player must exist");
        assert_eq!(p.x, 32.0);
        assert_eq!(p.y, 32.0);
    }

    /// Regression test for "no animation going to the second page": an
    /// earlier pass here snapped `mapx = tmapx` on the very same frame
    /// the transition triggered — instant, no scroll. The real
    /// transition must take exactly 16 frames (matching the Lua source's
    /// 0.5-tiles/frame scroll), with `display_mapx()` interpolating
    /// smoothly in between and the player's screen position compensated
    /// so they end up at the mirroring edge of the new room, not
    /// teleported to its center.
    #[test]
    fn room_transition_scrolls_over_16_frames_not_instantly() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.btn_held = 1 << 1; // hold "right"
        // Place the player directly on the boundary rather than walking
        // there from spawn — the straight-right path from this room's
        // actual spawn point is blocked by a solid wall tile before x=60
        // (a real room-layout detail, decoupling this test from it keeps
        // it a direct test of the scroll pipeline, not room pathing).
        g.entities.get_mut(0).expect("player").x = 60.0;

        let starting_mapx = g.mapx;
        g.game_update();
        assert_eq!(g.tmapx, starting_mapx + 8, "check_bounds must have fired");
        assert_eq!(g.mapx, starting_mapx, "mapx must not snap immediately");
        assert_eq!(g.tmapx, starting_mapx + 8);

        // Mid-scroll: display position must be strictly between the old
        // and new room (not equal to either), and mapx itself still
        // hasn't moved.
        for _ in 0..8 {
            g.game_update();
        }
        assert_eq!(
            g.mapx, starting_mapx,
            "mapx only changes when the scroll completes"
        );
        let mid = g.display_mapx();
        assert!(
            mid > starting_mapx && mid < starting_mapx + 8,
            "expected a mid-scroll position, got {mid}"
        );

        // Finish the scroll (16 frames total from divergence).
        for _ in 0..8 {
            g.game_update();
        }
        assert_eq!(g.mapx, starting_mapx + 8, "must have completed the scroll");
        assert_eq!(g.tmapx, g.mapx);
        assert_eq!(g.display_mapx(), g.mapx);
    }

    /// End-to-end regression test for the actual reported bug ("walk off
    /// any edge, the game gets stuck, the map looks wrong"): drive the
    /// real game loop (not just the isolated `check_bounds_inner` unit)
    /// by holding "right" once the player is at the room edge, then keep
    /// ticking well past that. Before the `check_bounds_inner` fix, this
    /// would never stabilize — `mapx`/`tmapx` grew without bound every
    /// single frame once the boundary was crossed. Player is placed
    /// directly at the boundary rather than walked there from spawn —
    /// this room's actual straight-right path from spawn is blocked by a
    /// solid wall tile before x=60 (confirmed separately: an earlier
    /// version of this test that walked from spawn was passing
    /// vacuously, since `tmapx == mapx` is trivially true when the
    /// transition never triggers at all).
    #[test]
    fn walking_off_the_right_edge_transitions_once_and_stabilizes() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.btn_held = 1 << 1; // hold "right"
        g.entities.get_mut(0).expect("player").x = 60.0;
        let starting_mapx = g.mapx;

        let mut ever_diverged = false;
        for _ in 0..300 {
            g.game_update();
            if g.tmapx != g.mapx {
                ever_diverged = true;
            }
            assert!(
                g.mapx <= starting_mapx + 8 && g.mapx >= starting_mapx - 8,
                "mapx must settle at most one room over, got {} (started at {})",
                g.mapx,
                starting_mapx
            );
        }
        assert!(ever_diverged, "transition must actually have triggered");
        assert_eq!(
            g.mapx,
            starting_mapx + 8,
            "must have completed the transition"
        );
        assert_eq!(
            g.tmapx, g.mapx,
            "must reach a stable room, not remain mid-transition forever"
        );
    }

    /// Regression test for "enemies don't scroll — they stay in the same
    /// spot on the screen": the source's `dumploop()` (clear every
    /// entity but the player) runs at the *start* of a room transition,
    /// every frame it's in progress (`picozelda.p8:231-248`), not once
    /// the scroll finishes. An earlier pass here only called it from
    /// `loadin()` (i.e. once the 16-frame scroll had already completed),
    /// so the old room's enemies sat alive and undrawn-moving for the
    /// entire scroll — frozen in their last screen position while the
    /// Regression test for "I get stuck after the text, same for any NPC
    /// dialog": `self.pause` must be recomputed fresh every frame from
    /// live entity state (`_update()`'s own "check for textboxes" pass,
    /// `picozelda.p8:216-219`), not just set to `true` once (inside
    /// `update_text`) and left there forever. An earlier pass here never
    /// cleared it once a text box's own entity was removed, so
    /// `game_update`'s `if self.pause { ...; return; }` branch
    /// permanently short-circuited every frame after the very first text
    /// box the player ever saw.
    #[test]
    fn game_resumes_after_a_text_box_closes_instead_of_staying_paused_forever() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_text("hello");
        g.game_update();
        assert!(g.pause, "must be paused while the text box is up");

        // Reveal past the close-lockout, then close with O.
        for _ in 0..10 {
            g.game_update();
        }
        g.btn_held = 1 << 4; // O
        g.game_update();
        g.btn_held = 0;
        assert!(
            !g.entities
                .iter()
                .any(|(_, e)| e.name == super::super::game::EntityName::Text),
            "text entity must actually be gone"
        );

        // The very next frame must un-pause and resume normal play, not
        // stay stuck forever.
        g.game_update();
        assert!(!g.pause, "must un-pause once the text box is gone");

        // Prove the game is actually running again: player movement
        // must take effect.
        let start_x = g.entities.get(0).unwrap().x;
        g.btn_held = 1 << 1; // hold right
        for _ in 0..5 {
            g.game_update();
        }
        assert!(
            g.entities.get(0).unwrap().x > start_x,
            "player must be able to move again after the text box closes"
        );
    }

    /// Regression test for "picking up the jump power up gave no
    /// dialog": every real pickup that shows a message in the source
    /// (`rocpup`/`powpup`/`flippup`/`orepup`/`bigheart` all call
    /// `newtext(...)` from their own `.action`) must actually spawn a
    /// `Text` entity, not just apply the stat change silently.
    #[test]
    fn powerup_pickups_spawn_their_reward_text() {
        use super::super::game::PickupAction;
        let cases = [
            PickupAction::RocFeather,
            PickupAction::PowerBracelet,
            PickupAction::Flippers,
            PickupAction::OrePickup { place: 5 },
            PickupAction::BigHeart { place: 5 },
        ];
        for action in cases {
            let mut g = PicoZeldaGame::new();
            g.startgame(false);
            g.apply_pickup(action);
            assert!(
                g.entities
                    .iter()
                    .any(|(_, e)| e.name == super::super::game::EntityName::Text),
                "expected a Text entity after applying {action:?}"
            );
        }
    }

    /// Regression test: picking up a small key in dungeon 3 must credit
    /// `dungeonkeys` — an earlier pass here indexed `dungeonkeys[mapnum]`
    /// directly with a `mapnum < 3` guard, which silently dropped every
    /// key collected in dungeon 3 (`mapnum == 3` always failed it).
    #[test]
    fn small_key_pickup_credits_dungeon_3() {
        use super::super::game::PickupAction;
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.save.mapnum = 3;
        g.apply_pickup(PickupAction::SmallKey { place: 20 });
        assert_eq!(g.save.dungeonkeys[2], 1, "dungeon 3 -> index 3-1=2");
    }

    /// Regression test: `gameover()`/`wingame()` (`picozelda.p8:265-301`)
    /// both restart via X once shown — an earlier pass here never polled
    /// any button from either state at all, so "GAME OVER"/"YOU WIN!"
    /// was a permanent dead end.
    #[test]
    fn game_over_restarts_on_x_press() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.game_state = GameState::GameOver;
        g.btn_held = 1 << 5; // X
        g.game_update();
        assert_eq!(g.game_state, GameState::StartTitle);
    }

    /// Regression test: source's `gameover()`/`wingame()` both do
    /// `entarr = {}` (a full reset) *before* calling `startgame()` again
    /// (`picozelda.p8:265-297`). This port's restart handler never
    /// cleared the entity pool at all — `add_player` only ever
    /// overwrites slot 0, so every enemy/pickup/door still alive at the
    /// moment of death survived straight through the restart, then got
    /// *added to* (not replaced by) whatever the reloaded room spawns,
    /// silently accumulating leftover entities from the death room on
    /// every single game over.
    #[test]
    fn dying_and_restarting_does_not_leak_entities_from_the_death_room() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_octorock(20.0, 20.0);
        g.spawn_moblin(24.0, 24.0);
        g.spawn_keese(28.0, 28.0);
        let count_with_enemies = g.entities.count;
        assert!(count_with_enemies >= 4, "player + 3 enemies");

        g.game_state = GameState::GameOver;
        g.btn_held = 1 << 5; // X: restart to title
        g.game_update();
        assert_eq!(g.game_state, GameState::StartTitle);

        g.btn_held = 1 << 5; // X: continue straight into gameplay
        g.btn_prev = 0;
        g.game_update();
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::Playing);

        assert!(
            g.entities.count < count_with_enemies,
            "the death room's enemies must not survive into the restarted \
             game (had {count_with_enemies}, now {})",
            g.entities.count
        );
    }

    /// Regression test for "collect a heart container, die, and the max
    /// HP increase is gone": `apply_pickup`'s `BigHeart` arm bumped the
    /// live player entity's `hpmax` but never wrote `self.save.maxhp`,
    /// the field `enter_playing()` (called on every death-restart) reloads
    /// `hpmax` from. The pickup entity itself correctly never respawned
    /// (guarded by `dungeonsave[place]`), but the stat benefit silently
    /// reverted anyway, making the whole pickup a no-op across a death.
    #[test]
    fn heart_container_max_hp_increase_survives_death_and_restart() {
        use super::super::game::PickupAction;
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        assert_eq!(g.save.maxhp, 3, "fresh game starts at 3 max hp");

        g.apply_pickup(PickupAction::BigHeart { place: 25 });
        assert_eq!(
            g.save.maxhp, 4,
            "collecting the heart container must persist +1 max hp"
        );

        g.game_state = GameState::GameOver;
        g.btn_held = 1 << 5; // X: restart to title
        g.game_update();
        assert_eq!(g.game_state, GameState::StartTitle);

        g.btn_held = 1 << 5; // X: continue with the existing save
        g.btn_prev = 0;
        g.game_update();
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::Playing);

        assert_eq!(
            g.save.maxhp, 4,
            "max hp increase must survive a death+restart, not revert to 3"
        );
        let p = g.entities.get(0).expect("player");
        assert_eq!(
            p.hp, 4,
            "player must actually spawn with the increased max hp"
        );
        assert_eq!(
            g.save.dungeonsave[25], 0,
            "the pickup itself must still be marked collected"
        );
    }

    #[test]
    fn win_game_restarts_on_x_press() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.game_state = GameState::WinGame;
        g.btn_held = 1 << 5; // X
        g.game_update();
        finish_wipe(&mut g);
        assert_eq!(g.game_state, GameState::StartTitle);
    }

    /// map visibly panned underneath them.
    #[test]
    fn scroll_trigger_clears_non_player_entities_immediately() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_octorock(16.0, 16.0);
        assert_eq!(g.entities.count, 2, "player + the spawned octorock");
        g.btn_held = 1 << 1; // hold "right"
        g.entities.get_mut(0).expect("player").x = 60.0;
        g.game_update();
        assert_eq!(g.tmapx, g.mapx + 8, "check_bounds must have fired");
        assert_eq!(
            g.entities.count, 1,
            "the octorock must be gone the instant the scroll starts, \
             not still sitting there for the next 16 frames"
        );
    }

    /// Regression test: `startgame(true)` (continuing a save) must use
    /// `loadgame()`'s exact per-`mapnum` table (`picozelda.p8:79-95`) —
    /// an earlier pass here had every one of these four values wrong
    /// (both the room position and the player's spawn position).
    #[test]
    fn load_game_spawns_at_the_source_position_for_each_mapnum() {
        let cases: [(i32, i32, i32, f32, f32); 4] = [
            (0, 0, 24, 32.0, 32.0),
            (1, 72, 24, 32.0, 48.0),
            (2, 112, 24, 32.0, 48.0),
            (3, 40, 56, 32.0, 48.0),
        ];
        for (mapnum, mx, my, px, py) in cases {
            let mut g = PicoZeldaGame::new();
            g.save.mapnum = mapnum;
            g.startgame(true);
            assert_eq!(g.mapx, mx, "mapnum {mapnum}: mapx");
            assert_eq!(g.mapy, my, "mapnum {mapnum}: mapy");
            let p = g.entities.get(0).expect("player must exist");
            assert_eq!(p.x, px, "mapnum {mapnum}: player x");
            assert_eq!(p.y, py, "mapnum {mapnum}: player y");
        }
    }

    /// Regression test for "pits damage you, then the game stops":
    /// `loadin()` must snapshot the player's *current* position into
    /// `safex`/`safey` every time a room loads, not just during the one
    /// frame a `check_bounds` transition triggers.
    #[test]
    fn loadin_updates_safex_safey_to_current_position() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0;
            p.y = 20.0;
        }
        g.loadin();
        let p = g.entities.get(0).unwrap();
        let super::super::game::EntityKind::Player(ref pd) = p.kind else {
            panic!("expected player");
        };
        assert_eq!((pd.safex, pd.safey), (40.0, 20.0));
    }

    /// Regression test for "the animation for entering a room isn't
    /// happening" (same underlying gap as the start-menu-exit and death
    /// wipes, since they're all `fancycls()`): a door teleport must not
    /// cut instantly to the new room. The map coords must stay put for
    /// the wipe's full duration, `game_draw` must actually paint visible
    /// black stripes over the *old* room while it's in progress (not
    /// just skip straight to a blank/new frame), and the transition must
    /// take exactly `WIPE_TOTAL_STEPS + 1` `game_update()` calls to
    /// complete -- matching `fancycls()`'s own 68 `flip()` calls.
    #[test]
    fn door_teleport_plays_a_wipe_animation_instead_of_cutting_instantly() {
        use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_door(40.0, 24.0, 112, 32.0, 40.0);
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0 - 4.0;
            p.y = 24.0 - 4.0;
        }
        g.update_entities();
        assert!(
            g.wipe.is_some(),
            "the door trigger must start a wipe, not teleport instantly"
        );
        assert_eq!(g.mapx, 0, "map must not move until the wipe resolves");

        let mut buf = [[[0u8; 3]; (240) / 2]; 128];
        let mut state = Pico8State::new();
        let target = ScreenTarget {
            buf: &mut buf,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        };
        let mut screen =
            Pico8Screen::with_target(&mut state, target).with_gfx(super::super::data::GFX_DATA);
        // A few steps in: some stripes painted, but not the whole screen
        // -- the old room must still be partially visible underneath.
        for _ in 0..10 {
            g.game_update();
        }
        g.game_draw(&mut screen);
        let black_pixels = buf
            .iter()
            .flat_map(|row| (0..128).map(move |x| supren_render::raw_pixels::read_rgb444(row, x)))
            .filter(|&pixel| pixel == 0)
            .count();
        assert!(
            black_pixels > 0,
            "some wipe stripes must already be painted"
        );
        assert!(
            black_pixels < 128 * 128,
            "the wipe must still be in progress, not already fully black"
        );

        let mut calls = 10;
        while g.wipe.is_some() {
            g.game_update();
            calls += 1;
            assert!(calls <= 200, "wipe must not run forever");
        }
        assert_eq!(
            calls,
            PicoZeldaGame::WIPE_TOTAL_STEPS as i32 + 1,
            "must take exactly WIPE_TOTAL_STEPS + 1 update calls, matching fancycls()'s 68 flip()s"
        );
        assert_eq!(g.mapx, 0, "(112 % 16) * 8");
        assert_eq!(g.mapy, 56, "(112 / 16) * 8");
    }

    /// Regression test for "doors don't work": `mgo` is a room index
    /// (decoded via `%16*8`/`/16*8`), not a 0-3 "which dungeon" selector.
    /// Room 17's door (`newdoor(40,24,112,32,40)`) must land at room 112
    /// (tile coords `(112%16)*8=0`... wait: `(112%16)=0`, so
    /// `tx=0,ty=(112/16)*8=56`), not some `mapnum`-table position.
    #[test]
    fn door_mgo_decodes_to_the_correct_room_tile_coords() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_door(40.0, 24.0, 112, 32.0, 40.0);
        let idx = g.entities.count - 1;
        // Put the player at the door's own single-point trigger center.
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0 - 4.0;
            p.y = 24.0 - 4.0;
        }
        let mut e = g.entities.get(idx).cloned().unwrap();
        g.update_door(idx, &mut e);
        finish_wipe(&mut g);
        assert_eq!(g.tmapx, 0, "(112 % 16) * 8");
        assert_eq!(g.tmapy, 56, "(112 / 16) * 8");
        assert_eq!(
            g.mapx, g.tmapx,
            "door transitions are instant, not scrolled"
        );
        let p = g.entities.get(0).unwrap();
        assert_eq!((p.x, p.y), (32.0, 40.0), "player lands at pgox,pgoy");
    }

    /// Repro for "teleporting to the wrong place": when a door fires
    /// through the real `update_entities()` iteration (not called
    /// directly like the test above), it calls `dumploop()` + `loadin()`
    /// *from inside its own tick*, which repopulates the entity pool —
    /// but `update_entities` still writes the door's now-stale
    /// pre-teleport clone back into its own old slot afterward,
    /// silently overwriting whatever the new room legitimately spawned
    /// there. Walks through the real mloc17->112 door (both real rooms,
    /// real content) and checks the new room's first-spawned entity
    /// (an NPC) survives intact instead of being replaced by a phantom
    /// leftover of the door just used.
    #[test]
    fn door_teleport_does_not_clobber_the_new_rooms_first_spawned_entity() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        // Load room mloc=17 (mapx=8,mapy=8 -> rx=1,ry=1,mloc=17), whose
        // real loaddoorsnpcs content is: door(40,24,mgo=112,32,40), then
        // an NPC via addnpc.
        g.mapx = 8;
        g.mapy = 8;
        g.tmapx = 8;
        g.tmapy = 8;
        g.loadin();
        let door_idx = g
            .entities
            .iter()
            .find(|(_, e)| {
                matches!(
                    e.kind,
                    super::super::game::EntityKind::Door { mgo: 112, .. }
                )
            })
            .map(|(i, _)| i)
            .expect("mloc17 must spawn a door to room 112");
        // Stand at the door's trigger point and let the real update loop
        // process it (not a direct `update_door` call, which bypasses
        // `update_entities`'s write-back entirely).
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0 - 4.0;
            p.y = 24.0 - 4.0;
        }
        g.update_entities();
        finish_wipe(&mut g);
        assert_eq!(g.mapx, 112 % 16 * 8, "must have landed in room 112");
        assert_eq!(g.mapy, 112 / 16 * 8);
        let has_npc = g
            .entities
            .iter()
            .any(|(_, e)| e.name == super::super::game::EntityName::Npc);
        assert!(
            has_npc,
            "room 112's NPC must survive, not be overwritten by the \
             stale door that just teleported here (slot {door_idx})"
        );
    }

    /// Same corruption class as the test above, but through the
    /// *deferred removal* path instead of the write-back path: an
    /// entity ticked *before* the door in the same frame, that also
    /// happens to expire that same frame (queued in `to_remove`), must
    /// not have its now-stale index used to delete whatever the door's
    /// teleport just legitimately spawned into that same slot.
    #[test]
    fn door_teleport_does_not_let_a_stale_deferred_removal_delete_the_new_room() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        // Spawn a debris entity *before* loading the door's room, so it
        // lands at a lower pool index than the door.
        g.spawn_debris(1.0, 1.0, 126);
        let debris_idx = g.entities.count - 1;
        if let Some(e) = g.entities.get_mut(debris_idx) {
            e.timer = 7.0; // one update away from its own deletion
        }
        g.mapx = 8;
        g.mapy = 8;
        g.tmapx = 8;
        g.tmapy = 8;
        g.loadin(); // spawns mloc17's door(mgo=112) + NPC after the debris
        if let Some(p) = g.entities.get_mut(0) {
            p.x = 40.0 - 4.0;
            p.y = 24.0 - 4.0;
        }
        // One frame: the debris expires (queued for deferred removal)
        // *and* the door fires (resets + repopulates the pool), all in
        // the same `update_entities()` call.
        g.update_entities();
        finish_wipe(&mut g);
        assert_eq!(g.mapx, 112 % 16 * 8, "must have landed in room 112");
        let has_npc = g
            .entities
            .iter()
            .any(|(_, e)| e.name == super::super::game::EntityName::Npc);
        assert!(
            has_npc,
            "room 112's NPC must survive a same-frame deferred removal \
             from an unrelated entity that expired before the door"
        );
    }

    /// Regression test: `keyblock(place)` must find the tile-101 marker
    /// in the *current room* and unlock it (not require a caller-
    /// supplied tile id/position, an earlier pass here's invented
    /// 3-argument signature).
    #[test]
    fn keyblock_finds_and_unlocks_tile_101_in_the_current_room() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        // Place a tile-101 keydoor marker in the current room (local
        // tile 3,3) and gate it on dungeonsave slot 5 (already consumed).
        g.mset(g.mapx + 3, g.mapy + 3, 101);
        g.save.dungeonsave[5] = 0;
        g.keyblock(5);
        assert_eq!(
            g.mget(g.mapx + 3, g.mapy + 3),
            12,
            "unlocked to the passable tile"
        );
    }

    /// Every real room index the source's `loaddoorsnpcs` checks against
    /// must run without panicking (array-index bugs, etc.) — sweeps the
    /// full possible `mloc` range since specific real values are scattered
    /// non-contiguously (0-127).
    #[test]
    fn loaddoorsnpcs_does_not_panic_for_any_room_index() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        for mloc in -5..140 {
            g.loaddoorsnpcs(mloc);
        }
    }
}

#[cfg(test)]
mod exploration_smoke_tests {
    use super::*;

    /// Broader smoke test than `walking_off_the_right_edge_...`: walk off
    /// every edge in turn (fresh game each time, since west/north from the
    /// start room goes negative) and keep ticking for 1000 frames after —
    /// looking for a panic (index out of bounds, overflow, etc.), not just
    /// a specific known value. Diagnostic for "the game breaks after
    /// moving off the first screen."
    #[test]
    fn walking_off_each_edge_does_not_panic_over_many_frames() {
        for &btn in &[1u8 << 1, 1u8 << 0, 1u8 << 2, 1u8 << 3] {
            let mut g = PicoZeldaGame::new();
            g.startgame(false);
            g.btn_held = btn;
            for frame in 0..1000 {
                g.game_update();
                assert!(
                    g.entities.count <= super::super::game::MAX_ENTITIES,
                    "entity pool overflowed at frame {frame} (btn={btn:#04b})"
                );
            }
        }
    }

    /// Broad, semi-randomized playthrough simulation: cycles through
    /// every direction plus attack/interact/jump presses over a long
    /// run (long enough to cross many real rooms in every direction,
    /// including dungeons), looking for panics or player/entity-index
    /// invariant violations that a narrowly-targeted test wouldn't
    /// stumble into. Deterministic (uses the game's own `rnd()`, seeded
    /// the same way every run) so a failure here is reproducible.
    #[test]
    fn long_semi_random_playthrough_does_not_panic_or_corrupt_invariants() {
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        let mut visited_dungeon = false;
        let mut ever_had_enemy = false;
        // Direction held for a long stretch (enough to cross several
        // rooms) so the walk actually travels somewhere, instead of
        // dithering in place -- a short hold (originally 20 frames)
        // never left the starting room, since re-rolling direction that
        // often rarely lets the player cross even one room's 64px width
        // before reversing.
        const HOLD_FRAMES: u32 = 220;
        for frame in 0..80_000u32 {
            // A true random walk essentially never finds its way into a
            // dungeon (needs a precise sequence of door/room crossings,
            // not just "wander long enough") -- halfway through, jump
            // straight into dungeon 1's entrance room so the back half
            // of this simulation actually exercises dungeon-specific
            // code (bosses, keyblocks, dungeon keys) instead of only
            // ever wandering the overworld.
            if frame == 40_000 {
                g.mapx = 64; // mloc=56: dungeon 1, keyblock(3) room
                g.mapy = 24;
                g.tmapx = g.mapx;
                g.tmapy = g.mapy;
                g.save.mapnum = 1;
                g.loadin();
                // Not every dungeon room's marker scan happens to drop
                // an enemy at this exact spot -- spawn one directly so
                // the back half of this simulation is guaranteed to
                // exercise real combat (sword hits, hitstun, damage,
                // death+debris), not just movement/room-transition code.
                g.spawn_octorock(20.0, 20.0);
            }
            if frame.is_multiple_of(HOLD_FRAMES) {
                let dir_bit = 1u8 << (supren_math::floor(g.rnd(4.0)) as u8);
                let mut bits = dir_bit;
                if g.rnd(100.0) < 15.0 {
                    bits |= 1 << 5; // X: attack
                }
                if g.rnd(100.0) < 15.0 {
                    bits |= 1 << 4; // O: interact/jump
                }
                g.btn_held = bits;
            }
            g.btn_prev = if frame.is_multiple_of(HOLD_FRAMES) {
                0
            } else {
                g.btn_held
            };
            g.game_update();

            assert!(
                g.entities.count <= super::super::game::MAX_ENTITIES,
                "entity pool overflowed at frame {frame}"
            );
            // The player must always exist at slot 0 while actually
            // playing -- this is an invariant huge swaths of this port
            // assume unconditionally (`entities.get(0)` for the player
            // is never checked against "is this really the player").
            if g.game_state == GameState::Playing {
                assert!(
                    g.entities.get(0).is_some_and(|e| {
                        matches!(e.kind, super::super::game::EntityKind::Player(_))
                    }),
                    "slot 0 must always be the player while Playing (frame {frame})"
                );
            }
            if g.save.mapnum != 0 {
                visited_dungeon = true;
            }
            if g.entities
                .iter()
                .any(|(_, e)| e.name == super::super::game::EntityName::Enemy)
            {
                ever_had_enemy = true;
            }
        }
        assert!(visited_dungeon, "the walk never reached a dungeon room");
        assert!(ever_had_enemy, "the walk never encountered a live enemy");
    }

    /// Regression test pinning "an octorock only ever has one shot in
    /// flight at a time" (matching `octorock`'s own state machine:
    /// state 3 fires exactly one `project()` then immediately resets to
    /// state 0) — drives the real `game_update()` loop for a long run,
    /// not just a single isolated call.
    #[test]
    fn octorock_never_has_more_than_one_shot_in_flight() {
        use super::super::game::EntityKind;
        let mut g = PicoZeldaGame::new();
        g.startgame(false);
        g.spawn_octorock(20.0, 20.0);
        let mut max_proj = 0;
        for _ in 0..3000 {
            g.game_update();
            let proj_count = g
                .entities
                .iter()
                .filter(|(_, e)| matches!(e.kind, EntityKind::Proj { .. }))
                .count();
            max_proj = max_proj.max(proj_count);
        }
        assert!(
            max_proj <= 1,
            "expected at most 1 simultaneous Proj from one octorock, saw {max_proj}"
        );
    }
}
