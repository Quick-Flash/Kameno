/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Host lifecycle for Cryomancer.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::GameControls;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameAudioEvent;
use supren_no_panic::no_panic;

use super::{CryomancerGame, CryomancerSaveData, data};

pub struct CryomancerLive {
    pub pico8: Pico8State,
    pub game: CryomancerGame,
    save: CryomancerSaveData,
    save_dirty: bool,
    last_tick_ms: Option<u64>,
    tick_accum: u32,
}

impl CryomancerLive {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(destination: *mut Self, save: &CryomancerSaveData) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).pico8).write(Pico8State::new());
            CryomancerGame::init_in_place(core::ptr::addr_of_mut!((*destination).game), save);
            core::ptr::addr_of_mut!((*destination).save).write(*save);
            core::ptr::addr_of_mut!((*destination).save_dirty).write(false);
            core::ptr::addr_of_mut!((*destination).last_tick_ms).write(None);
            core::ptr::addr_of_mut!((*destination).tick_accum).write(0);
        }
    }

    #[no_panic]
    pub fn new(save: &CryomancerSaveData) -> Self {
        Self {
            pico8: Pico8State::new(),
            game: CryomancerGame::new(save),
            save: *save,
            save_dirty: false,
            last_tick_ms: None,
            tick_accum: 0,
        }
    }

    #[no_panic]
    pub fn take_pending_save(&mut self) -> Option<CryomancerSaveData> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.save)
        } else {
            None
        }
    }

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }
    #[no_panic]
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.stamp as u64
    }

    #[no_panic]
    fn controls_to_bits(c: &GameControls) -> u8 {
        c.raw.pico8_bits()
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        self.game.set_buttons(Self::controls_to_bits(c));
        UpdateOutput {
            redraw: true,
            request: HostRequest::None,
        }
    }

    #[no_panic]
    pub fn tick(&mut self, now_ms: u64, save: &mut CryomancerSaveData) -> HostRequest {
        // Cryomancer cart defines `_update`, not `_update60`; PICO-8 runs it
        // at exactly 30 Hz. Keep fractional milliseconds in accumulator.
        let previous = self.last_tick_ms.replace(now_ms).unwrap_or(now_ms);
        let elapsed = now_ms.saturating_sub(previous).min(250) as u32;
        self.tick_accum = self.tick_accum.saturating_add(elapsed * 30);
        let mut frames = 0;
        while self.tick_accum >= 1_000 && frames < 4 {
            self.tick_accum -= 1_000;
            let before = *save;
            self.game.tick(save);
            self.save = *save;
            if *save != before {
                self.save_dirty = true;
            }
            frames += 1;
        }
        HostRequest::None
    }

    #[no_panic]
    pub fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        self.game
            .take_sfx()
            .map(GameAudioEvent::CryomancerSfx)
            .or_else(|| {
                self.game
                    .take_music()
                    .map(|(track, fade, mask)| GameAudioEvent::CryomancerMusic {
                        track,
                        fade,
                        mask,
                    })
            })
    }

    #[no_panic]
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA)
            .with_map(
                data::MAP_DATA,
                data::SPRITE_FLAGS,
                data::MAP_W as i32,
                data::MAP_H as i32,
            );
        // Audio events drain through GamePlugin::take_audio_event once per UI
        // frame. Strip drawing may run several times and must stay side-effect free.
        self.game.draw(&mut screen);
    }
}

impl crate::plugin::GamePlugin for CryomancerLive {
    const DISPLAY_NAME: &'static str = "Cryomancer";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CRYOMANCER",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = CryomancerSaveData;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = ctx;
        CryomancerLive::new(&data.save)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        _ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) {
        unsafe { CryomancerLive::init_session(destination, &data.save) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = CryomancerLive::handle_input(self, c);
        let _ = data;
        let req = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        CryomancerLive::tick(self, now_ms, &mut data.save);
        if CryomancerLive::take_pending_save(self).is_some() {
            data.mark_save_dirty();
        }
        crate::plugin::GameRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        CryomancerLive::take_audio_event(self)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        CryomancerLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        CryomancerLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        CryomancerLive::stamp(self)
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
