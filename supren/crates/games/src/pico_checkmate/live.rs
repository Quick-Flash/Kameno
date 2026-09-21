/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runtime wrapper for PICO-8 Checkmate.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::input::apply_raw_menu_overrides;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;

use super::{data, game::CheckmateGame, render};

pub struct PicoCheckmateLive {
    pub game: CheckmateGame,
    pico8: Pico8State,
    next_tick_ms: Option<u64>,
}

impl PicoCheckmateLive {
    pub fn new() -> Self {
        Self {
            game: CheckmateGame::new(),
            pico8: Pico8State::new(),
            next_tick_ms: None,
        }
    }

    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut bits = 0;
        if c.raw.left {
            bits |= 1 << 0;
        }
        if c.raw.right {
            bits |= 1 << 1;
        }
        if c.raw.up {
            bits |= 1 << 2;
        }
        if c.raw.down {
            bits |= 1 << 3;
        }
        if c.raw.a {
            bits |= 1 << 4;
        }
        if c.raw.b {
            bits |= 1 << 5;
        }
        bits
    }

    fn repeated_to_bits(c: &GameControls) -> u8 {
        let mut bits = 0;
        if c.left == ButtonAction::HeldRepeating {
            bits |= 1 << 0;
        }
        if c.right == ButtonAction::HeldRepeating {
            bits |= 1 << 1;
        }
        if c.up == ButtonAction::HeldRepeating {
            bits |= 1 << 2;
        }
        if c.down == ButtonAction::HeldRepeating {
            bits |= 1 << 3;
        }
        bits
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let mut mapped = *c;
        if matches!(
            self.game.phase,
            super::game::GamePhase::Logo | super::game::GamePhase::Menu
        ) {
            apply_raw_menu_overrides(&mut mapped.raw, c.up, c.down, c.center, c.b, c.encoder);
        }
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

    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 16;
        const MAX_CATCHUP: u8 = 4;
        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut count = 0;
        while now_ms >= deadline && count < MAX_CATCHUP {
            self.game.tick();
            deadline += FRAME_MS;
            count += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen =
            Pico8Screen::with_target(&mut self.pico8, target).with_gfx(&data::GFX_DATA);
        render::draw(&self.game, &mut screen);
    }
}

impl Default for PicoCheckmateLive {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::plugin::GamePlugin for PicoCheckmateLive {
    const DISPLAY_NAME: &'static str = "Checkmate";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CHECKMATE",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    type Options = ();
    type Scores = ();
    type Save = ();

    fn new_session(
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let mut live = Self::new();
        live.game.reseed(ctx.seed as u32);
        live
    }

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
        }
    }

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

    fn is_frozen(&self) -> bool {
        self.game.ui_mode == super::game::UiMode::Over
    }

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

    fn stamp(&self) -> u32 {
        self.game.frame
    }

    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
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
