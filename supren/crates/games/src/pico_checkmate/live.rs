/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runtime wrapper for PICO-8 Checkmate.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::input::GameControls;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use heapless::Vec;
use supren_no_panic::no_panic;

use super::{data, game::CheckmateGame, render};

pub struct PicoCheckmateLive {
    pub game: CheckmateGame,
    pico8: Pico8State,
    next_tick_ms: Option<u64>,
    pending_sfx: Vec<u8, 4>,
    pending_music: Option<i16>,
    reported_cursor: (i8, i8),
    reported_mode: super::game::UiMode,
}

impl PicoCheckmateLive {
    #[no_panic]
    pub fn new() -> Self {
        Self {
            game: CheckmateGame::new(),
            pico8: Pico8State::new(),
            next_tick_ms: None,
            pending_sfx: Vec::new(),
            pending_music: None,
            reported_cursor: (3, 3),
            reported_mode: super::game::UiMode::Select,
        }
    }

    #[no_panic]
    fn controls_to_bits(c: &GameControls) -> u8 {
        c.raw.pico8_bits()
    }

    #[no_panic]
    fn repeated_to_bits(c: &GameControls) -> u8 {
        crate::input::RawButtons {
            left: c.left == ButtonAction::HeldRepeating,
            right: c.right == ButtonAction::HeldRepeating,
            up: c.up == ButtonAction::HeldRepeating,
            down: c.down == ButtonAction::HeldRepeating,
            ..crate::input::RawButtons::default()
        }
        .pico8_bits()
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let mut mapped = *c;
        mapped.raw = c.raw_for_menu(matches!(
            self.game.phase,
            super::game::GamePhase::Logo | super::game::GamePhase::Menu
        ));
        self.game
            .set_buttons(Self::controls_to_bits(&mapped), Self::repeated_to_bits(c));
        if self.game.phase == super::game::GamePhase::Game
            && self.game.ui_mode == super::game::UiMode::Over
            && c.confirm_pressed()
        {
            self.game.start_game();
        } else if self.game.phase == super::game::GamePhase::Logo && c.confirm_pressed() {
            self.game.show_menu();
        }
        UpdateOutput {
            redraw: true,
            request: HostRequest::None,
        }
    }

    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 16;

        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            self.game.tick();
            self.collect_audio();
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    #[no_panic]
    fn collect_audio(&mut self) {
        if let Some(track) = self.game.take_music() {
            self.pending_music = Some(track);
        }
        let cursor = (self.game.cursor_x, self.game.cursor_y);
        if cursor != self.reported_cursor {
            let _ = self.pending_sfx.push(0);
            self.reported_cursor = cursor;
        }
        let mode = self.game.ui_mode;
        if mode != self.reported_mode {
            let sfx = match (self.reported_mode, mode) {
                (super::game::UiMode::Move, super::game::UiMode::Select) => 1,
                (_, super::game::UiMode::Move | super::game::UiMode::Animation) => 3,
                _ => 3,
            };
            let _ = self.pending_sfx.push(sfx);
            self.reported_mode = mode;
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        if let Some(track) = self.pending_music.take() {
            return Some(crate::plugin::GameAudioEvent::PicoCheckmateMusic(track));
        }
        if self.pending_sfx.is_empty() {
            None
        } else {
            Some(crate::plugin::GameAudioEvent::PicoCheckmateSfx(
                self.pending_sfx.remove(0),
            ))
        }
    }

    #[no_panic]
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen =
            Pico8Screen::with_target(&mut self.pico8, target).with_gfx(&data::GFX_DATA);
        render::draw(&self.game, &mut screen);
    }
}

impl Default for PicoCheckmateLive {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl crate::plugin::GamePlugin for PicoCheckmateLive {
    // In-place entry chain uses 1,120 B in audited release graph.
    // Resident search/position storage never becomes constructor temporary.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Checkmate";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CHECKMATE",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);
    type Options = ();
    type Scores = ();
    type Save = ();

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let mut live = Self::new();
        live.game.reseed(ctx.seed as u32);
        live
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) {
        unsafe {
            CheckmateGame::init(core::ptr::addr_of_mut!((*destination).game));
            (*destination).game.reseed(ctx.seed as u32);
            core::ptr::addr_of_mut!((*destination).pico8).write(Pico8State::new());
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
            core::ptr::addr_of_mut!((*destination).pending_sfx).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
            core::ptr::addr_of_mut!((*destination).reported_cursor).write((3, 3));
            core::ptr::addr_of_mut!((*destination).reported_mode)
                .write(super::game::UiMode::Select);
        }
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &GameControls,
        _data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = self.handle_input(c);
        let request = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, request)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        _data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        match self.tick(now_ms) {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.game.ui_mode == super::game::UiMode::Over
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        let game = &self.game;
        let mut key = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |value: u64| {
            key ^= value;
            key = key.wrapping_mul(0x1000_0000_01b3);
        };
        add(game.phase as u8 as u64);
        add(game.ui_mode as u8 as u64);
        add(game.board.poskey as u64);
        add(game.cursor_x as u8 as u64);
        add(game.cursor_y as u8 as u64);
        add(game.selected_x as u8 as u64);
        add(game.selected_y as u8 as u64);
        add(game.seloffset as u8 as u64);
        add(game.game_menu_selection as u64);
        add(game.white_difficulty as u8 as u64);
        add(game.black_difficulty as u8 as u64);
        add(game.game_menu_height as u16 as u64);
        add(game.promotion_selection as u64);
        add(game.promotion_height as u16 as u64);
        add(game.logo_y as u16 as u64);
        add(game.menu_scroll_x as u16 as u64);
        add(game.menu_scroll_y as u16 as u64);
        add(game.fade_perc.to_bits() as u64);
        add(game.whiteout as u64);
        for byte in game.info_display.as_bytes() {
            add(*byte as u64);
        }
        if game.ui_mode == super::game::UiMode::Animation
            || !game.big_text.is_empty()
            || game.fade_perc > 0.0
            || game.whiteout > 0
            || game.cputurn()
        {
            add(game.frame as u64);
        }
        key
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.game.frame
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        PicoCheckmateLive::take_audio_event(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target);
        true
    }
}
