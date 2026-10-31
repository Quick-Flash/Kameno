/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Celeste 2 lifecycle — same shape as Celeste 1's
//! `CelesteLive`/`CelestePersisted`, using the same shared PICO-8
//! platform (`crate::pico8::renderer`) with Celeste 2's own sprite-sheet
//! reader and save types.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::GameControls;
use crate::pico8::renderer::{Pico8AudioEvent, Pico8Screen};
use crate::plugin::{CoreGame, GameAudioEvent, GameRequest, SaveUiMode};
use heapless::Vec;
use supren_no_panic::no_panic;

use super::Celeste2Game;
use super::save::{Celeste2Checkpoint, Celeste2SaveSlots, SAVE_SLOTS};

/// A state-only PICO-8 screen (no draw target) bound to Celeste 2's sprite
/// sheet, for calls that only need button-state/camera side effects
/// (`title_input`, `init`, `load_checkpoint`) — see `Pico8Screen::
/// state_only`'s doc comment for why no destination buffer is needed there.
#[no_panic]
fn state_only_screen(state: &mut crate::pico8::renderer::Pico8State) -> Pico8Screen<'_> {
    Pico8Screen::state_only(state).with_gfx(crate::celeste2::data::GFX_DATA)
}

// ── Celeste2Persisted ────────────────────────────────────────────────

pub struct Celeste2Persisted {
    pub(crate) saves: Persisted<Celeste2SaveSlots>,
}

impl Default for Celeste2Persisted {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl Celeste2Persisted {
    #[no_panic]
    pub fn new() -> Self {
        Self {
            saves: Persisted::new(),
        }
    }

    #[no_panic]
    pub fn set_saves(&mut self, saves: Celeste2SaveSlots) {
        self.saves.val = saves;
    }

    #[no_panic]
    pub fn take_pending_saves(&mut self) -> Option<Celeste2SaveSlots> {
        self.saves.take_pending()
    }
}

// ── Celeste2Live ─────────────────────────────────────────────────────

pub struct Celeste2Live {
    game: Celeste2Game,
    paused: bool,
    pending_audio: Vec<GameAudioEvent, 8>,
}

impl Default for Celeste2Live {
    #[no_panic]
    fn default() -> Self {
        Self::new(0)
    }
}

impl Celeste2Live {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(destination: *mut Self, seed: u32) {
        unsafe {
            Celeste2Game::init_in_place(core::ptr::addr_of_mut!((*destination).game), seed);
            init_game(&mut (*destination).game);
            core::ptr::addr_of_mut!((*destination).paused).write(false);
            core::ptr::addr_of_mut!((*destination).pending_audio).write(Vec::new());
        }
    }

    #[no_panic]
    pub fn new(seed: u32) -> Self {
        let mut game = Celeste2Game::new(seed);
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

    /// Run once-per-frame draw preparation (advance snow/cloud drift).
    /// Must be called before the first strip [`draw`].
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
    pub fn handle_input(&mut self, c: &GameControls, p: &mut Celeste2Persisted) -> UpdateOutput {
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
        // `title_input` mutates game fields and receives its PICO-8 state as
        // separate argument. Keep state in place; copying `Pico8State` here
        // adds a multi-kilobyte task-stack frame.
        let game = &mut self.game as *mut Celeste2Game;
        let (_changed, req) = unsafe {
            // SAFETY: `title_input` touches game fields other than `pico8`
            // and uses that field only through supplied `screen`.
            let mut screen = state_only_screen(&mut (*game).pico8);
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
    fn input_save_ui(&mut self, c: &GameControls, p: &mut Celeste2Persisted) -> HostRequest {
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
            }
        }
        HostRequest::None
    }

    #[no_panic]
    fn load_checkpoint(&mut self, seed: u32, cp: Celeste2Checkpoint) {
        self.game.reset(seed);
        {
            let mut pico8 = self.game.pico8;
            {
                let mut screen = state_only_screen(&mut pico8);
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
        let bank = self.game.level_index.clamp(0, 8) as u8;
        while let Some(event) = self.game.pico8.take_audio_event() {
            let event = match event {
                Pico8AudioEvent::Sfx(id) => GameAudioEvent::Celeste2Sfx { bank, id },
                Pico8AudioEvent::Music { track, .. } => {
                    GameAudioEvent::Celeste2Music { bank, track }
                }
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

#[no_panic]
fn init_game(game: &mut Celeste2Game) {
    let mut pico8 = game.pico8;
    {
        let mut screen = state_only_screen(&mut pico8);
        game.init(&mut screen);
    }
    game.pico8 = pico8;
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::celeste2::menu as celeste2_menu;
    use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

    impl Celeste2Live {
        #[no_panic]
        pub fn draw(&mut self, target: ScreenTarget<'_>, saves: &Celeste2SaveSlots) {
            if let Some(mode) = self.game.save_ui {
                let mut menu_pico8 = Pico8State::new();
                let mut screen = Pico8Screen::with_target(&mut menu_pico8, target)
                    .with_gfx(crate::celeste2::data::GFX_DATA);
                celeste2_menu::render_save_slots_c2(&mut screen, mode, saves, self.game.save_sel);
                return;
            }
            let mut pico8 = self.game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(crate::celeste2::data::GFX_DATA);
            self.game.draw(&mut screen);
            if self.paused {
                crate::pico8::menu::render_pause_overlay(&mut screen, self.game.pause_sel);
            } else if self.game.is_title() {
                celeste2_menu::render_title_menu_c2(&mut screen, self.game.title_sel);
            }
            self.game.pico8 = pico8;
        }
    }
}

// ── impl GamePlugin for Celeste2Live ──────────────────────────────────

impl crate::plugin::GamePlugin for Celeste2Live {
    const DISPLAY_NAME: &'static str = "Celeste Classic 2";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CELESTE CLASSIC 2",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = Celeste2SaveSlots;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        Celeste2Live::new(ctx.now_ms as u32)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) {
        unsafe { Celeste2Live::init_session(destination, ctx.now_ms as u32) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = Celeste2Persisted {
            saves: {
                let mut x = crate::host::Persisted::new();
                x.val = data.save;
                x
            },
        };
        let out = Celeste2Live::handle_input(self, c, &mut p);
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
        Celeste2Live::tick(self, now_ms);
        crate::plugin::GameRequest::None
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        Celeste2Live::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        Celeste2Live::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        Celeste2Live::stamp(self)
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        Celeste2Live::take_audio_event(self)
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
        Celeste2Live::prepare_draw(self);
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
