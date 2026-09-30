/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mario's own title/demo plus host pause and ordered audio delivery.

use super::{MarioGame, audio::Command, blocks::MAX_AUDIO_COMMANDS};
use crate::pico8::{
    Pico8,
    renderer::{Pico8Screen, Pico8State, ScreenTarget},
};
use crate::{
    input::GameControls,
    plugin::{GameAudioEvent, GameData, GamePlugin, GameRequest, SessionContext, StripBuf},
};

pub struct MarioLive {
    game: MarioGame,
    paused: bool,
    // Game caps catchup at four frames. Keep every command from those frames.
    audio: heapless::Vec<u8, { 4 * MAX_AUDIO_COMMANDS }>,
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::input::ButtonAction;

    fn context(now_ms: u64) -> SessionContext {
        SessionContext {
            now_ms,
            seed: now_ms,
        }
    }

    fn in_place(now_ms: u64) -> std::boxed::Box<MarioLive> {
        let mut storage = std::boxed::Box::<MarioLive>::new_uninit();
        unsafe {
            // Poison storage: initializer must establish every valid field.
            storage.as_mut_ptr().write_bytes(0xa5, 1);
            MarioLive::init_session(storage.as_mut_ptr(), context(now_ms), &GameData::default());
            storage.assume_init()
        }
    }

    fn render(
        live: &mut MarioLive,
        data: &GameData<MarioLive>,
        height: usize,
    ) -> std::vec::Vec<u8> {
        let mut pixels = std::vec![0; 128 * 128 * 2];
        for start in (0..128).step_by(height) {
            let end = (start + height).min(128);
            live.draw_raw(
                StripBuf {
                    dst: &mut pixels[start * 256..end * 256],
                    stride_px: 128,
                    strip_height: end - start,
                    window_y0: start as i32,
                    display_w: 128,
                    display_h: 128,
                    back_idx: 0,
                },
                data,
            );
        }
        pixels
    }

    #[test]
    fn poisoned_in_place_session_matches_regular_constructor_through_live_play() {
        let mut data = GameData::<MarioLive>::default();
        let mut direct = MarioLive::new_session(context(100), &data);
        let mut placed = in_place(100);
        assert_eq!(
            render(&mut direct, &data, 128),
            render(&mut placed, &data, 16)
        );
        for frame in 0..600 {
            let now_ms = 100 + (frame + 1) * 1000 / 60;
            let controls = GameControls {
                now_ms,
                raw: crate::input::RawButtons {
                    a: frame == 0 || frame % 120 < 10,
                    right: frame > 160,
                    b: frame > 160,
                    ..Default::default()
                },
                ..Default::default()
            };
            direct.handle_input(&controls, &mut data);
            placed.handle_input(&controls, &mut data);
            direct.tick(now_ms, &mut data);
            placed.tick(now_ms, &mut data);
            assert_eq!(direct.game.player, placed.game.player, "frame {frame}");
            assert!(
                direct
                    .game
                    .blocks
                    .actors
                    .iter()
                    .eq(placed.game.blocks.actors.iter()),
                "frame {frame}"
            );
            assert_eq!(direct.game.scene(), placed.game.scene(), "frame {frame}");
            assert_eq!(direct.game.frame(), placed.game.frame());
            loop {
                let event = direct.take_audio_event();
                assert_eq!(event, placed.take_audio_event());
                if event.is_none() {
                    break;
                }
            }
        }
        assert_eq!(
            render(&mut direct, &data, 128),
            render(&mut placed, &data, 16)
        );
    }

    #[test]
    fn four_frame_catchup_preserves_single_frame_audio_order_and_pixels() {
        let mut data = GameData::<MarioLive>::default();
        let mut single = in_place(100);
        let mut catchup = in_place(100);
        for frame in 1_u64..=160 {
            let held = if frame == 1 { 16 } else { 0 };
            let now_ms = 100 + (frame * 1000).div_ceil(60);
            single.game.set_buttons(held);
            catchup.game.set_buttons(held);
            single.tick(now_ms, &mut data);
            catchup.tick(now_ms, &mut data);
            while let Some(event) = single.take_audio_event() {
                assert_eq!(catchup.take_audio_event(), Some(event));
            }
            assert_eq!(catchup.take_audio_event(), None);
        }
        let mut events = 0;
        for chunk in 0_u64..200 {
            let held = 2 | 32 | if chunk % 10 < 5 { 16 } else { 0 };
            catchup.game.set_buttons(held);
            let mut expected = std::vec::Vec::new();
            for offset in 1..=4 {
                let frame = 160 + chunk * 4 + offset;
                single.game.set_buttons(held);
                single.tick(100 + (frame * 1000).div_ceil(60), &mut data);
                while let Some(event) = single.take_audio_event() {
                    expected.push(event);
                }
            }
            catchup.tick(100 + ((164 + chunk * 4) * 1000).div_ceil(60), &mut data);
            let mut actual = std::vec::Vec::new();
            while let Some(event) = catchup.take_audio_event() {
                actual.push(event);
            }
            events += expected.len();
            assert_eq!(actual, expected, "chunk {chunk}");
            assert_eq!(catchup.stamp(), single.stamp());
            if chunk % 20 == 0 {
                assert_eq!(
                    render(&mut catchup, &data, 16),
                    render(&mut single, &data, 128)
                );
            }
        }
        assert!(events > 0);
    }

    #[test]
    fn pause_freezes_demo_and_resume_discards_elapsed_pause_time() {
        let mut data = GameData::<MarioLive>::default();
        let mut live = in_place(0);
        live.tick(17, &mut data);
        let frame = live.stamp();
        live.handle_input(
            &GameControls {
                start: ButtonAction::Pressed,
                now_ms: 17,
                ..Default::default()
            },
            &mut data,
        );
        let paused = render(&mut live, &data, 128);
        assert_eq!(paused, render(&mut live, &data, 16));
        live.tick(5000, &mut data);
        assert_eq!(live.stamp(), frame);
        assert!(live.is_frozen());
        live.handle_input(
            &GameControls {
                start: ButtonAction::Pressed,
                now_ms: 5000,
                ..Default::default()
            },
            &mut data,
        );
        live.tick(5000, &mut data);
        assert_eq!(live.stamp(), frame);
        live.tick(5017, &mut data);
        assert_eq!(live.stamp(), frame + 1);
        assert!(!live.is_frozen());
        assert!(matches!(
            live.handle_input(
                &GameControls {
                    back: ButtonAction::Pressed,
                    ..Default::default()
                },
                &mut data
            )
            .1,
            GameRequest::Quit
        ));
    }
}

impl GamePlugin for MarioLive {
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Super Mario Bros.";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"MARIO",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    type Options = ();
    type Scores = ();
    type Save = ();

    fn new_session(ctx: SessionContext, _: &GameData<Self>) -> Self {
        Self {
            game: MarioGame::new(ctx.now_ms, 0).expect("verified Mario map"),
            paused: false,
            audio: heapless::Vec::new(),
        }
    }

    unsafe fn init_session(destination: *mut Self, ctx: SessionContext, _: &GameData<Self>) {
        unsafe {
            MarioGame::init_in_place(core::ptr::addr_of_mut!((*destination).game), ctx.now_ms, 0)
                .expect("verified Mario map");
            core::ptr::addr_of_mut!((*destination).paused).write(false);
            core::ptr::addr_of_mut!((*destination).audio).write(heapless::Vec::new());
        }
    }

    fn handle_input(
        &mut self,
        controls: &GameControls,
        _: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        if controls.cancel_pressed() {
            return (true, GameRequest::Quit);
        }
        if controls.pause_pressed() {
            self.paused = !self.paused;
            self.game.synchronize_clock(controls.now_ms);
        }
        self.game.set_buttons(if self.paused {
            0
        } else {
            controls.raw.pico8_bits()
        });
        (controls.pause_pressed(), GameRequest::None)
    }

    fn tick(&mut self, now_ms: u64, _: &mut GameData<Self>) -> GameRequest {
        if self.paused {
            self.game.synchronize_clock(now_ms);
        } else {
            self.game
                .tick_with_audio(now_ms, |command| {
                    self.audio
                        .push(command.pack())
                        .expect("drain Mario audio after each host update");
                })
                .expect("verified Mario simulation bounds");
        }
        GameRequest::None
    }

    fn is_frozen(&self) -> bool {
        self.paused
    }
    fn stamp(&self) -> u32 {
        self.game.frame()
    }
    fn visual_key(&self, _: u64) -> u64 {
        u64::from(self.game.frame()) | (u64::from(self.paused) << 32)
    }
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        if self.audio.is_empty() {
            None
        } else {
            Some(GameAudioEvent::Mario(Command::unpack(self.audio.remove(0))))
        }
    }
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }
    fn draw_raw(&mut self, buf: StripBuf<'_>, _: &GameData<Self>) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.game.draw(ScreenTarget {
            buf: &mut *target.buf,
            stride_px: target.stride_px,
            origin_x: target.origin_x,
            origin_y: target.origin_y,
            scale: target.scale,
            crop_x: target.crop_x,
            native_h: target.native_h,
        });
        if self.paused {
            let mut state = Pico8State::new();
            let mut screen = Pico8Screen::with_target(&mut state, target);
            screen.rectfill(20, 44, 108, 84, 7);
            screen.rectfill(21, 45, 107, 83, 0);
            screen.print("PAUSED", 52, 50, 7);
            screen.print("START: RESUME", 40, 62, 7);
            screen.print("BACK: QUIT", 44, 72, 7);
        }
        true
    }
}
