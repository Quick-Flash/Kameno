/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Celeste lifecycle — the game already draws its own
//! title screen and (via [`SaveUiMode`]) its own save/load picker; the
//! only chrome this wrapper adds on top is pause (Celeste's pause is a
//! PICO-8-style overlay drawn over the still-visible game, not a separate
//! app page) and the save-slot flash round trip.
//!
//! Split into [`CelestePersisted`] (save slots) and [`CelesteLive`]
//! (the live game + `paused` flag) — see `snake/session.rs`'s module doc
//! for why. Unlike the standard games, `CelesteLive::new` needs no
//! persisted data (Celeste always starts at its own title screen).

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameAudioEvent, GameRequest, SaveUiMode};
use heapless::Vec;
use supren_no_panic::no_panic;

use crate::pico8::renderer::{Pico8AudioEvent, Pico8Screen, Pico8State};

use super::CelesteGame;
use super::data;
use super::save::{CelesteCheckpoint, CelesteSaveSlots, SAVE_SLOTS};

// ── CelestePersisted ─────────────────────────────────────────────────

pub struct CelestePersisted {
    pub(crate) saves: Persisted<CelesteSaveSlots>,
}

impl Default for CelestePersisted {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl CelestePersisted {
    #[no_panic]
    pub fn new() -> Self {
        Self {
            saves: Persisted::new(),
        }
    }

    #[no_panic]
    pub fn set_saves(&mut self, saves: CelesteSaveSlots) {
        self.saves.val = saves;
    }

    #[no_panic]
    pub fn take_pending_saves(&mut self) -> Option<CelesteSaveSlots> {
        self.saves.take_pending()
    }
}

// ── CelesteLive ──────────────────────────────────────────────────────

/// Only resident while Celeste is the active game.
pub struct CelesteLive {
    game: CelesteGame,
    paused: bool,
    pending_audio: Vec<GameAudioEvent, 8>,
}

impl Default for CelesteLive {
    #[no_panic]
    fn default() -> Self {
        Self::new(0)
    }
}

impl CelesteLive {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(destination: *mut Self, seed: u32) {
        unsafe {
            (*destination).game.reset(seed);
            init_game(&mut (*destination).game);
            core::ptr::addr_of_mut!((*destination).paused).write(false);
            core::ptr::addr_of_mut!((*destination).pending_audio).write(Vec::new());
        }
    }

    #[no_panic]
    pub fn new(seed: u32) -> Self {
        let mut game = CelesteGame::new(seed);
        init_game(&mut game);
        Self {
            game,
            paused: false,
            pending_audio: Vec::new(),
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }

    /// Run once-per-frame draw preparation (advance cloud/particle
    /// positions). Must be called before the first strip [`draw`].
    #[no_panic]
    pub fn prepare_draw(&mut self) {
        self.game.prepare_draw();
    }

    #[no_panic]
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        CoreGame::visual_key(&self.game, now_ms)
    }

    // ── Input ────────────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls, p: &mut CelestePersisted) -> UpdateOutput {
        let (redraw, request) = if self.game.save_ui.is_some() {
            (true, self.input_save_ui(c, p))
        } else if self.paused {
            (true, self.input_pause(c))
        } else if self.game.is_title() {
            (true, self.input_title(c))
        } else {
            self.input_play(c)
        };
        self.collect_audio();
        UpdateOutput { redraw, request }
    }

    #[inline(never)]
    #[no_panic]
    fn input_play(&mut self, c: &GameControls) -> (bool, HostRequest) {
        if c.pause_pressed() {
            self.paused = true;
            return (true, HostRequest::None);
        }
        let (changed, _) = CoreGame::handle_input(&mut self.game, c);
        (changed, HostRequest::None)
    }

    #[inline(never)]
    #[no_panic]
    fn input_title(&mut self, c: &GameControls) -> HostRequest {
        let game = &mut self.game as *mut CelesteGame;
        let (_changed, req) = unsafe {
            // SAFETY: `title_input` uses PICO-8 state only through screen;
            // game fields and `pico8` are disjoint.
            let mut screen = Pico8Screen::state_only(&mut (*game).pico8).with_map(
                data::TILEMAP_DATA,
                data::TILE_FLAGS,
                data::MAP_W as i32,
                data::MAP_H as i32,
            );
            (*game).title_input(c, &mut screen)
        };
        match req {
            GameRequest::Quit => HostRequest::Quit,
            GameRequest::OpenSaveUi(mode) => {
                self.game.save_ui = Some(mode);
                self.game.save_sel = 0;
                HostRequest::None
            }
            _ => HostRequest::None,
        }
    }

    #[inline(never)]
    #[no_panic]
    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.cancel_pressed() {
            self.paused = false;
            return HostRequest::None;
        }
        let (changed, req) = self.game.pause_input(c);
        if !changed {
            return HostRequest::None;
        }
        match req {
            GameRequest::Resume => self.paused = false,
            GameRequest::Restart => {
                self.game.reset(c.now_ms as u32);
                init_game(&mut self.game);
                self.paused = false;
            }
            GameRequest::OpenSaveUi(mode) => {
                self.game.save_ui = Some(mode);
                self.game.save_sel = 0;
            }
            _ => {}
        }
        HostRequest::None
    }

    #[inline(never)]
    #[no_panic]
    fn input_save_ui(&mut self, c: &GameControls, p: &mut CelestePersisted) -> HostRequest {
        let Some(mode) = self.game.save_ui else {
            return HostRequest::None;
        };
        use crate::ui::controls::{SlotAction, select_slot};
        match select_slot(c, &mut self.game.save_sel, SAVE_SLOTS) {
            SlotAction::Cancel => {
                self.game.save_ui = None;
                return HostRequest::None;
            }
            SlotAction::None => return HostRequest::None,
            SlotAction::Confirm => {}
        }
        match mode {
            SaveUiMode::Save => {
                if let Some(slot) = p.saves.val.slots.get_mut(self.game.save_sel) {
                    *slot = Some(self.game.checkpoint());
                    p.saves.persist();
                }
                self.game.save_ui = None;
            }
            SaveUiMode::Load => {
                if let Some(&Some(cp)) = p.saves.val.slots.get(self.game.save_sel) {
                    self.load_checkpoint(c.now_ms as u32, cp);
                    self.game.save_ui = None;
                }
                // Empty slot: nothing to load, stay in the picker.
            }
        }
        HostRequest::None
    }

    #[no_panic]
    fn load_checkpoint(&mut self, seed: u32, cp: CelesteCheckpoint) {
        self.game.reset(seed);
        {
            let mut pico8 = self.game.pico8;
            {
                let mut screen = Pico8Screen::state_only(&mut pico8).with_map(
                    data::TILEMAP_DATA,
                    data::TILE_FLAGS,
                    data::MAP_W as i32,
                    data::MAP_H as i32,
                );
                self.game.init(&mut screen);
                self.game.load_checkpoint(&cp, &mut screen);
            }
            self.game.pico8 = pico8;
        }
        self.paused = false;
    }

    // ── Tick ─────────────────────────────────────────────────────────

    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) {
        if self.paused || self.game.save_ui.is_some() {
            return;
        }
        self.game.tick(now_ms);
        self.collect_audio();
    }

    /// Monotonic frame counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }

    #[no_panic]
    fn collect_audio(&mut self) {
        while let Some(event) = self.game.pico8.take_audio_event() {
            let event = match event {
                Pico8AudioEvent::Sfx(id) => GameAudioEvent::CelesteSfx(id),
                Pico8AudioEvent::Music { track, .. } => GameAudioEvent::CelesteMusic(track),
            };
            let _ = self.pending_audio.push(event);
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        if self.pending_audio.is_empty() {
            None
        } else {
            Some(self.pending_audio.remove(0))
        }
    }
}

/// Runs `init()` on a freshly-constructed game — needs `pico8` copied out
/// and back in around the call (see `CelesteGame::tick`'s doc comment for
/// why: `init` takes `&mut dyn Pico8` built from `game.pico8`, so it can't
/// also borrow `game` itself for the duration of the call).
#[no_panic]
fn init_game(game: &mut CelesteGame) {
    let mut pico8 = game.pico8;
    {
        let mut screen = Pico8Screen::state_only(&mut pico8).with_map(
            data::TILEMAP_DATA,
            data::TILE_FLAGS,
            data::MAP_W as i32,
            data::MAP_H as i32,
        );
        game.init(&mut screen);
    }
    game.pico8 = pico8;
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::celeste::menu as celeste_menu;
    use crate::pico8::renderer::ScreenTarget;

    impl CelesteLive {
        #[no_panic]
        pub fn draw(&mut self, target: ScreenTarget<'_>, saves: &CelesteSaveSlots) {
            if let Some(mode) = self.game.save_ui {
                let mut menu_pico8 = Pico8State::new();
                let mut screen = Pico8Screen::with_target(&mut menu_pico8, target);
                celeste_menu::render_save_slots(&mut screen, mode, saves, self.game.save_sel);
                return;
            }
            let mut pico8 = self.game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(data::GFX_DATA)
                .with_map(
                    data::TILEMAP_DATA,
                    data::TILE_FLAGS,
                    data::MAP_W as i32,
                    data::MAP_H as i32,
                );
            self.game.draw(&mut screen);
            if self.paused {
                crate::pico8::menu::render_pause_overlay(&mut screen, self.game.pause_sel);
            } else if self.game.is_title() {
                celeste_menu::render_title_menu(&mut screen, self.game.title_sel);
            }
            self.game.pico8 = pico8;
        }
    }
}

// ── impl GamePlugin for CelesteLive ───────────────────────────────────

impl crate::plugin::GamePlugin for CelesteLive {
    const DISPLAY_NAME: &'static str = "Celeste";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CELESTE",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = CelesteSaveSlots;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        CelesteLive::new(ctx.now_ms as u32)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) {
        unsafe { CelesteLive::init_session(destination, ctx.now_ms as u32) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = CelestePersisted {
            saves: {
                let mut x = crate::host::Persisted::new();
                x.val = data.save;
                x
            },
        };
        let out = CelesteLive::handle_input(self, c, &mut p);
        if p.take_pending_saves().is_some() {
            data.save = p.saves.val;
            data.mark_save_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        _data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        CelesteLive::tick(self, now_ms);
        crate::plugin::GameRequest::None
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        CelesteLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        CelesteLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        CelesteLive::stamp(self)
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        CelesteLive::take_audio_event(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    /// Advances cloud / particle / snow positions — visual-only state that
    /// must move exactly once per frame, not once per strip.
    #[no_panic]
    fn prepare_draw(&mut self) {
        CelesteLive::prepare_draw(self);
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target, &data.save);
        true
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// Sessions are built in reused screen storage, zeroed at boot; zero
    /// bytes read as an open "SAVE GAME" picker unless `reset` clears it.
    #[test]
    fn in_place_session_opens_on_title_not_save_picker() {
        for fill in [0x00, 0xff] {
            let mut slot = std::boxed::Box::new(core::mem::MaybeUninit::<CelesteLive>::uninit());
            // SAFETY: the box is valid for writes; `init_session` writes the
            // session in place over the filled bytes.
            let live = unsafe {
                slot.as_mut_ptr().write_bytes(fill, 1);
                CelesteLive::init_session(slot.as_mut_ptr(), 0);
                slot.assume_init_mut()
            };
            assert!(live.game.save_ui.is_none(), "fill {fill:#x}");
            assert_eq!(live.game.save_sel, 0, "fill {fill:#x}");
            assert!(live.game.is_title(), "fill {fill:#x}");
        }
    }
}
