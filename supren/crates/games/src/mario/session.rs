/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mario title and pause menus, manual saves, and ordered audio delivery.

use super::{
    MarioGame,
    audio::Command,
    blocks::MAX_AUDIO_COMMANDS,
    game::{Character, Scene},
    save::{MarioSaveSlots, SAVE_SLOTS},
};
use crate::pico8::{
    Pico8,
    renderer::{Pico8Screen, Pico8State, ScreenTarget},
};
use crate::text_ext::PutField as _;
use crate::{
    input::GameControls,
    plugin::{
        GameAudioEvent, GameData, GamePlugin, GameRequest, SaveUiMode, SessionContext, StripBuf,
    },
};
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

pub struct MarioLive {
    game: MarioGame,
    paused: bool,
    pause_selection: usize,
    save_ui: Option<SaveUiMode>,
    save_notice: bool,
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
    ) -> std::vec::Vec<supren_render::PixelRow> {
        let mut pixels = std::vec![[[0u8; 3]; (240) / 2]; 128];
        for start in (0..128).step_by(height) {
            let end = (start + height).min(128);
            live.draw_raw(
                StripBuf {
                    rows: &mut pixels[start..end],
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
                b: if frame == 0 {
                    ButtonAction::Pressed
                } else {
                    ButtonAction::None
                },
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
        live.handle_input(
            &GameControls {
                start: ButtonAction::Pressed,
                ..Default::default()
            },
            &mut data,
        );
        assert!(live.is_frozen());
        for _ in 0..3 {
            live.handle_input(
                &GameControls {
                    down: ButtonAction::Pressed,
                    ..Default::default()
                },
                &mut data,
            );
        }
        assert!(matches!(
            live.handle_input(
                &GameControls {
                    b: ButtonAction::Pressed,
                    ..Default::default()
                },
                &mut data
            )
            .1,
            GameRequest::Quit
        ));
    }

    #[test]
    fn pause_save_slots_are_manual_persistent_and_strip_consistent() {
        let mut data = GameData::<MarioLive>::default();
        let mut live = in_place(0);
        live.game.set_buttons(16);
        for frame in 1..=160 {
            live.tick((frame * 1000_u64).div_ceil(60), &mut data);
            live.game.set_buttons(0);
            while live.take_audio_event().is_some() {}
        }
        let entry = live.game.checkpoint().unwrap();
        live.game.blocks.lives -= 1;
        live.game.blocks.coins = 42;
        assert!(data.take_save_if_dirty().is_none());

        let mut c = GameControls {
            start: ButtonAction::Pressed,
            now_ms: 3000,
            ..Default::default()
        };
        live.handle_input(&c, &mut data);
        let key = live.visual_key(3000);
        c.start = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert_ne!(key, live.visual_key(3000));
        c.down = ButtonAction::None;
        c.b = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui == Some(SaveUiMode::Save));
        c.b = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert_eq!(live.pause_selection, 1);
        assert_eq!(render(&mut live, &data, 128), render(&mut live, &data, 16));
        c.down = ButtonAction::None;
        c.b = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert_eq!(data.save.slots, [None, Some(entry), None]);
        assert_eq!(data.take_save_if_dirty(), Some(data.save));
        assert!(data.take_save_if_dirty().is_none());
        assert!(live.save_notice);
        assert!(live.is_frozen());

        let pending = crate::host::PendingGameData::MarioSave(data.save);
        let mut buffer =
            [0; <MarioSaveSlots as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE];
        let bytes = pending.serialize_to(&mut buffer).unwrap();
        assert!(crate::host::ALL_GAME_DATA_KEY_SLOTS.iter().any(|&(key, size)| key == pending.flash_key() && size == <MarioSaveSlots as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE));
        let mut restored = GameData::<MarioLive>::default();
        restored.save = postcard::from_bytes(bytes).unwrap();
        let mut reentered = in_place(9000);
        c = GameControls {
            down: ButtonAction::Pressed,
            now_ms: 9000,
            ..Default::default()
        };
        reentered.handle_input(&c, &mut restored);
        reentered.handle_input(&c, &mut restored);
        c.down = ButtonAction::None;
        c.b = ButtonAction::Pressed;
        reentered.handle_input(&c, &mut restored);
        assert!(reentered.save_ui == Some(SaveUiMode::Load));
        reentered.handle_input(&c, &mut restored); // Empty slot cannot load.
        assert!(reentered.is_frozen());
        c.b = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        reentered.handle_input(&c, &mut restored);
        c.down = ButtonAction::None;
        c.b = ButtonAction::Pressed;
        reentered.handle_input(&c, &mut restored);
        assert!(!reentered.is_frozen());
        assert_eq!(reentered.game.checkpoint(), Some(entry));
        assert_eq!(reentered.game.blocks.lives, entry.lives);
        assert_eq!(reentered.game.blocks.coins, entry.coins);
        assert!(restored.take_save_if_dirty().is_none());
        let frame = reentered.stamp();
        reentered.tick(9000, &mut restored);
        assert_eq!(reentered.stamp(), frame);
    }

    #[test]
    fn title_menu_preserves_source_background_logo_and_font() {
        let data = GameData::<MarioLive>::default();
        let mut live = in_place(0);
        let mut original = std::vec![[[0u8; 3]; (240) / 2]; 128];
        live.game.draw(crate::pico8::renderer::strip_screen_target(
            StripBuf {
                rows: &mut original,
                window_y0: 0,
                display_w: 128,
                display_h: 128,
                back_idx: 0,
            },
            Some(128),
        ));
        for selection in 0..4 {
            live.pause_selection = selection;
            let menu = render(&mut live, &data, 128);
            assert_eq!(menu, render(&mut live, &data, 16));
            assert_ne!(menu, original);
            let geometry = crate::pico8::renderer::fit_geometry(128, 128);
            for y in 0..128 {
                for x in 0..128 {
                    let native_x =
                        (x as i32 - geometry.origin_x) / geometry.scale + geometry.crop_x;
                    let native_y = (y as i32 - geometry.origin_y) / geometry.scale;
                    // Only mushroom cursor, menu rows and relocated score may change.
                    if ((38..46).contains(&native_x) && (70..112).contains(&native_y))
                        || ((47..99).contains(&native_x) && (70..119).contains(&native_y))
                    {
                        continue;
                    }
                    assert_eq!(
                        supren_render::raw_pixels::read_rgb444(&menu[y], x),
                        supren_render::raw_pixels::read_rgb444(&original[y], x),
                        "background pixel ({x}, {y}), selection {selection}"
                    );
                }
            }
        }
    }

    #[test]
    fn title_uses_shared_controls_and_load_picker_returns_without_time_catchup() {
        let mut data = GameData::<MarioLive>::default();
        for confirm_center in [false, true] {
            let mut live = in_place(0);
            let mut c = GameControls {
                encoder: crate::input::EncoderAction::ClockwiseDetent,
                b: ButtonAction::Pressed,
                ..Default::default()
            };
            live.handle_input(&c, &mut data);
            assert_eq!(live.pause_selection, 1); // Navigation wins over confirm.
            live.tick(17, &mut data);
            assert_eq!(live.game.scene(), Scene::Title);
            c.encoder = crate::input::EncoderAction::None;
            if confirm_center {
                c.b = ButtonAction::None;
                c.center = ButtonAction::Pressed;
            }
            live.handle_input(&c, &mut data);
            live.tick(34, &mut data);
            assert!(matches!(live.game.scene(), Scene::Intro { .. }));
            assert_eq!(live.game.selected_character(), Character::Luigi);
        }

        let mut live = in_place(0);
        let mut c = GameControls {
            raw: crate::input::RawButtons {
                a: true,
                ..Default::default()
            },
            ..Default::default()
        };
        live.handle_input(&c, &mut data);
        live.tick(17, &mut data);
        assert_eq!(live.game.scene(), Scene::Title); // Gameplay A is not menu confirm.
        for (index, (left, right)) in [(false, true), (true, false)].into_iter().enumerate() {
            c.raw = crate::input::RawButtons {
                left,
                right,
                ..Default::default()
            };
            c.left = ButtonAction::Pressed;
            c.right = ButtonAction::Pressed;
            live.handle_input(&c, &mut data);
            live.tick(34 + index as u64 * 17, &mut data);
            assert_eq!(live.game.selected_level(), 1);
        }
        c.left = ButtonAction::None;
        c.right = ButtonAction::None;
        c.raw = Default::default();
        c.down = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        live.handle_input(&c, &mut data);
        c.down = ButtonAction::None;
        c.center = ButtonAction::Pressed;
        c.now_ms = 17;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui == Some(SaveUiMode::Load));
        assert!(!live.paused);
        assert!(live.is_frozen());
        assert_eq!(render(&mut live, &data, 128), render(&mut live, &data, 16));
        let frame = live.stamp();
        live.tick(5000, &mut data);
        assert_eq!(live.stamp(), frame);
        c.center = ButtonAction::None;
        c.back = ButtonAction::Pressed;
        c.now_ms = 5000;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui.is_none());
        assert_eq!(live.pause_selection, 2);
        assert!(!live.is_frozen());
        live.tick(5000, &mut data);
        assert_eq!(live.stamp(), frame);
        assert_eq!(render(&mut live, &data, 128), render(&mut live, &data, 16));
        assert!(matches!(
            live.handle_input(&c, &mut data).1,
            GameRequest::Quit
        ));
    }

    #[test]
    fn title_save_disabled_and_picker_cancel_returns_to_pause() {
        let mut data = GameData::<MarioLive>::default();
        let mut live = in_place(0);
        let mut c = GameControls {
            start: ButtonAction::Pressed,
            ..Default::default()
        };
        live.handle_input(&c, &mut data);
        c.start = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        c.b = ButtonAction::Pressed;
        live.handle_input(&c, &mut data); // Navigation consumes simultaneous confirm.
        assert!(live.save_ui.is_none());
        c.down = ButtonAction::None;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui.is_none());
        assert!(data.take_save_if_dirty().is_none());
        c.b = ButtonAction::None;
        c.down = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        c.down = ButtonAction::None;
        c.b = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui == Some(SaveUiMode::Load));
        c.b = ButtonAction::None;
        c.back = ButtonAction::Pressed;
        live.handle_input(&c, &mut data);
        assert!(live.save_ui.is_none());
        assert!(live.is_frozen());
        assert_eq!(live.pause_selection, 2);
        live.handle_input(&c, &mut data);
        assert!(!live.is_frozen());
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
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);
    type Options = ();
    type Scores = ();
    type Save = MarioSaveSlots;

    #[no_panic]
    fn new_session(ctx: SessionContext, _: &GameData<Self>) -> Self {
        let mut game = core::mem::MaybeUninit::<MarioGame>::uninit();
        // SAFETY: constructor initializes every field even if bundled map fails to decode.
        let loaded = unsafe { MarioGame::init_in_place(game.as_mut_ptr(), ctx.now_ms, 0) };
        debug_assert!(loaded.is_ok(), "verified Mario map");
        Self {
            game: unsafe { game.assume_init() },
            paused: false,
            pause_selection: 0,
            save_ui: None,
            save_notice: false,
            audio: heapless::Vec::new(),
        }
    }

    #[no_panic]
    unsafe fn init_session(destination: *mut Self, ctx: SessionContext, _: &GameData<Self>) {
        unsafe {
            let loaded = MarioGame::init_in_place(
                core::ptr::addr_of_mut!((*destination).game),
                ctx.now_ms,
                0,
            );
            debug_assert!(loaded.is_ok(), "verified Mario map");
            core::ptr::addr_of_mut!((*destination).paused).write(false);
            core::ptr::addr_of_mut!((*destination).pause_selection).write(0);
            core::ptr::addr_of_mut!((*destination).save_ui).write(None);
            core::ptr::addr_of_mut!((*destination).save_notice).write(false);
            core::ptr::addr_of_mut!((*destination).audio).write(heapless::Vec::new());
        }
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        controls: &GameControls,
        data: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        if let Some(mode) = self.save_ui {
            use crate::ui::controls::{SlotAction, select_slot};
            let previous = self.pause_selection;
            let action = if controls.pause_pressed() {
                SlotAction::Cancel
            } else {
                select_slot(controls, &mut self.pause_selection, SAVE_SLOTS)
            };
            match action {
                SlotAction::Cancel => {
                    self.save_ui = None;
                    self.pause_selection = if mode == SaveUiMode::Save { 1 } else { 2 };
                    if !self.paused {
                        self.game.synchronize_clock(controls.now_ms);
                    }
                }
                SlotAction::Confirm => match mode {
                    SaveUiMode::Save => {
                        if let Some(checkpoint) = self.game.checkpoint() {
                            if let Some(slot) = data.save.slots.get_mut(self.pause_selection) {
                                *slot = Some(checkpoint);
                                data.mark_save_dirty();
                            }
                            self.save_ui = None;
                            self.pause_selection = 1;
                            self.save_notice = true;
                        }
                    }
                    SaveUiMode::Load => {
                        if let Some(&Some(checkpoint)) = data.save.slots.get(self.pause_selection)
                            && self.game.load_checkpoint(checkpoint, controls.now_ms)
                        {
                            self.audio.clear();
                            for &command in &self.game.blocks.audio_commands {
                                let _ = self.audio.push(command.pack());
                            }
                            self.save_ui = None;
                            self.paused = false;
                            self.save_notice = false;
                        }
                    }
                },
                SlotAction::None => return (previous != self.pause_selection, GameRequest::None),
            }
            return (true, GameRequest::None);
        }
        if !self.paused && self.game.scene() == Scene::Title {
            if controls.cancel_pressed() {
                return (true, GameRequest::Quit);
            }
            let previous = self.pause_selection;
            self.game.set_buttons(0);
            if controls.menu_previous() {
                self.pause_selection = self.pause_selection.saturating_sub(1);
            } else if controls.menu_next() {
                self.pause_selection = (self.pause_selection + 1).min(3);
            } else if controls.confirm_pressed() {
                match self.pause_selection {
                    0 | 1 => {
                        self.game.start_title_game(if self.pause_selection == 0 {
                            Character::Mario
                        } else {
                            Character::Luigi
                        });
                        self.pause_selection = 0;
                    }
                    2 => {
                        self.save_ui = Some(SaveUiMode::Load);
                        self.pause_selection = 0;
                        self.game.set_buttons(0);
                        self.game.synchronize_clock(controls.now_ms);
                    }
                    3 => return (true, GameRequest::Quit),
                    _ => return (false, GameRequest::None),
                }
                return (true, GameRequest::None);
            }
            if !controls.pause_pressed() {
                return (previous != self.pause_selection, GameRequest::None);
            }
        }
        if controls.pause_pressed() || controls.cancel_pressed() {
            self.paused = !self.paused;
            self.pause_selection = 0;
            self.save_notice = false;
            self.game.synchronize_clock(controls.now_ms);
            self.game.set_buttons(0);
            return (true, GameRequest::None);
        }
        if self.paused {
            let previous = self.pause_selection;
            if controls.menu_previous() {
                self.pause_selection = self.pause_selection.saturating_sub(1);
            } else if controls.menu_next() {
                self.pause_selection = (self.pause_selection + 1).min(3);
            }
            let changed = previous != self.pause_selection;
            if changed {
                self.save_notice = false;
            }
            if controls.menu_previous() || controls.menu_next() {
                return (changed, GameRequest::None);
            }
            if controls.confirm_pressed() {
                match self.pause_selection {
                    0 => {
                        self.paused = false;
                        self.game.synchronize_clock(controls.now_ms);
                    }
                    1 if self.game.checkpoint().is_some() => {
                        self.save_ui = Some(SaveUiMode::Save);
                        self.pause_selection = 0;
                    }
                    2 => {
                        self.save_ui = Some(SaveUiMode::Load);
                        self.pause_selection = 0;
                    }
                    3 => return (true, GameRequest::Quit),
                    _ => {}
                }
                return (true, GameRequest::None);
            }
            return (changed, GameRequest::None);
        }
        self.game.set_buttons(controls.raw.pico8_bits());
        (false, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, now_ms: u64, _: &mut GameData<Self>) -> GameRequest {
        if self.is_frozen() {
            self.game.synchronize_clock(now_ms);
        } else {
            // The audio buffer is sized for the four-frame catch-up cap.
            let ticked = self.game.tick_with_audio(now_ms, |command| {
                let pushed = self.audio.push(command.pack());
                debug_assert!(pushed.is_ok(), "drain Mario audio after each host update");
            });
            debug_assert!(ticked.is_ok(), "verified Mario simulation bounds");
        }
        GameRequest::None
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.paused || self.save_ui.is_some()
    }
    #[no_panic]
    fn stamp(&self) -> u32 {
        self.game.frame()
    }
    #[no_panic]
    fn visual_key(&self, _: u64) -> u64 {
        u64::from(self.game.frame())
            | (u64::from(self.paused) << 32)
            | ((self.pause_selection as u64) << 33)
            | (u64::from(self.save_notice) << 35)
            | (u64::from(self.save_ui.is_some()) << 36)
            | (u64::from(self.save_ui == Some(SaveUiMode::Load)) << 37)
    }
    #[no_panic]
    fn take_audio_event(&mut self) -> Option<GameAudioEvent> {
        if self.audio.is_empty() {
            None
        } else {
            Some(GameAudioEvent::Mario(Command::unpack(self.audio.remove(0))))
        }
    }
    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }
    #[no_panic]
    fn draw_raw(&mut self, buf: StripBuf<'_>, data: &GameData<Self>) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.game.draw_with_title_menu(
            ScreenTarget {
                buf: &mut *target.buf,
                origin_x: target.origin_x,
                origin_y: target.origin_y,
                scale: target.scale,
                crop_x: target.crop_x,
                native_h: target.native_h,
            },
            Some(self.pause_selection),
        );
        if self.paused || self.save_ui.is_some() {
            let mut state = Pico8State::new();
            let mut screen = Pico8Screen::with_target(&mut state, target);
            screen.rectfill(20, 26, 108, 105, 7);
            screen.rectfill(21, 27, 107, 104, 0);
            if let Some(mode) = self.save_ui {
                screen.print(
                    if mode == SaveUiMode::Save {
                        "SAVE PROGRESS"
                    } else {
                        "LOAD PROGRESS"
                    },
                    40,
                    33,
                    7,
                );
                for (index, slot) in data.save.slots.iter().enumerate() {
                    let y = 48 + index as i32 * 14;
                    let mut label = heapless::String::<32>::new();
                    if let Some(checkpoint) = slot.filter(|checkpoint| checkpoint.is_valid()) {
                        label
                            .field(index + 1)
                            .put(": ")
                            .field(checkpoint.level.div_ceil(4))
                            .put("-")
                            .field((checkpoint.level - 1) % 4 + 1)
                            .put(" L")
                            .field(checkpoint.lives)
                            .put(" C")
                            .field(checkpoint.coins);
                    } else {
                        label.field(index + 1).put(": EMPTY");
                    }
                    if index == self.pause_selection {
                        screen.print(">", 26, y, 10);
                    }
                    screen.print(&label, 34, y, 7);
                }
                screen.print(
                    if self.paused {
                        "BACK: PAUSE MENU"
                    } else {
                        "BACK: TITLE"
                    },
                    32,
                    94,
                    7,
                );
            } else {
                screen.print("PAUSED", 52, 33, 7);
                for (index, label) in ["RESUME", "SAVE PROGRESS", "LOAD PROGRESS", "QUIT"]
                    .iter()
                    .enumerate()
                {
                    let y = 46 + index as i32 * 10;
                    if index == self.pause_selection {
                        screen.print(">", 28, y, 10);
                    }
                    let enabled = index != 1 || self.game.checkpoint().is_some();
                    screen.print(label, 36, y, if enabled { 7 } else { 5 });
                }
                screen.print(
                    if self.save_notice {
                        "PROGRESS SAVED"
                    } else {
                        "BACK: RESUME"
                    },
                    36,
                    94,
                    7,
                );
            }
        }
        true
    }
}
