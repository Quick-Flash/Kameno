/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Input primitives shared between the games crate and the UI framework.
//! Canonical game controls, menu semantics and console button layouts.
//! `supren-core` re-exports the shared hardware-neutral primitives.

use supren_no_panic::no_panic;

/// Edge-triggered button state fed to games each frame.
#[derive(Copy, Clone, PartialEq, Debug, Default)]
pub enum ButtonAction {
    #[default]
    None,
    Pressed,
    Released,
    Tapped,
    DoubleTapped,
    Held,
    HeldRepeating,
}

/// Rotary encoder state.
#[derive(Copy, Clone, PartialEq, Debug, Default)]
pub enum EncoderAction {
    ClockwiseBetween,
    CounterClockwiseBetween,
    ClockwiseDetent,
    CounterClockwiseDetent,
    #[default]
    None,
}

/// Flight-control sticks after the global stick-mode mapping. Throttle
/// 0..=1 (stick bottom is zero); yaw, pitch, roll -1..=1. Positive pitch is
/// stick forward; positive roll and yaw are stick right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    pub throttle: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

/// Per-button currently-down snapshot, separate from event pulses.
/// Names refer to logical buttons after firmware input decoding.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct RawButtons {
    pub left: bool,
    pub up: bool,
    pub right: bool,
    pub down: bool,
    pub center: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub start: bool,
    pub back: bool,
}

/// Logical controls fed to every game. Hardware decoding happens upstream.
/// Both event pulses and held levels belong to the same logical buttons.
/// Future per-game remapping must transform both together before dispatch;
/// game code must never decode physical GPIO or firmware UI state.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct GameControls {
    pub up: ButtonAction,
    pub down: ButtonAction,
    pub left: ButtonAction,
    pub right: ButtonAction,
    pub a: ButtonAction,
    pub b: ButtonAction,
    pub x: ButtonAction,
    pub y: ButtonAction,
    pub center: ButtonAction,
    pub start: ButtonAction,
    pub back: ButtonAction,
    pub encoder: EncoderAction,
    pub raw: RawButtons,
    /// Current wall-clock time, for games whose input needs a timestamp
    /// (e.g. Minesweeper stamping `end_ms` on the revealing move that wins
    /// or loses).
    pub now_ms: u64,
}

impl GameControls {
    /// Shared menu contract: Up/CCW moves toward earlier item; Down/CW moves
    /// toward later item. Held d-pad input repeats through a list.
    #[no_panic]
    pub fn menu_previous(self) -> bool {
        is_menu_previous(self.up, self.encoder)
    }

    #[no_panic]
    pub fn menu_next(self) -> bool {
        is_menu_next(self.down, self.encoder)
    }

    /// Shared menu confirm control.
    #[no_panic]
    pub fn confirm_pressed(self) -> bool {
        is_menu_confirm(self.center, self.b)
    }

    /// Shared cancel/back control.
    #[no_panic]
    pub fn cancel_pressed(self) -> bool {
        is_menu_cancel(self.back)
    }

    /// Shared gameplay pause control.
    #[no_panic]
    pub fn pause_pressed(self) -> bool {
        is_game_pause(self.start)
    }
}

/// Canonical PICO-8 held-button layout. Bits 0..5 are left/right/up/down/A/B.
/// Start stays separate: most ports implement pause outside PICO-8.
impl RawButtons {
    #[no_panic]
    pub fn pico8_bits(self) -> u8 {
        u8::from(self.left)
            | (u8::from(self.right) << 1)
            | (u8::from(self.up) << 2)
            | (u8::from(self.down) << 3)
            | (u8::from(self.a) << 4)
            | (u8::from(self.b) << 5)
    }

    /// TIC-80 layout: up/down/left/right/A/B/X/Y.
    #[no_panic]
    pub fn tic80_bits(self) -> u8 {
        u8::from(self.up)
            | (u8::from(self.down) << 1)
            | (u8::from(self.left) << 2)
            | (u8::from(self.right) << 3)
            | (u8::from(self.a) << 4)
            | (u8::from(self.b) << 5)
            | (u8::from(self.x) << 6)
            | (u8::from(self.y) << 7)
    }
}

impl ButtonAction {
    /// Discrete navigation pulse. Never use this as a held-button level:
    /// `None` also occurs between repeat pulses during a continuous hold.
    #[no_panic]
    pub fn pressed_or_repeated(self) -> bool {
        matches!(self, Self::Pressed | Self::Held | Self::HeldRepeating)
    }
}

impl GameControls {
    /// Add shared menu navigation only while a game's own menu is active.
    /// Gameplay keeps its unmodified logical held-button snapshot.
    #[no_panic]
    pub fn raw_for_menu(self, menu_active: bool) -> RawButtons {
        let mut raw = self.raw;
        if menu_active {
            raw.up |= self.menu_previous();
            raw.down |= self.menu_next();
            raw.b |= self.confirm_pressed();
        }
        raw
    }

    /// Consume event pulses after a simulation step without releasing held buttons.
    /// Catch-up ticks must not replay one physical edge more than once.
    #[no_panic]
    pub fn clear_events(&mut self) {
        *self = Self {
            raw: self.raw,
            now_ms: self.now_ms,
            ..Self::default()
        };
    }
}

/// True when input requests previous item in a vertical menu.
///
/// Shared contract: Up and counter-clockwise encoder movement go toward the
/// earlier item. A held D-pad repeats navigation.
#[no_panic]
pub fn is_menu_previous(up: ButtonAction, encoder: EncoderAction) -> bool {
    up.pressed_or_repeated() || encoder == EncoderAction::CounterClockwiseDetent
}

/// True when input requests next item in a vertical menu.
#[no_panic]
pub fn is_menu_next(down: ButtonAction, encoder: EncoderAction) -> bool {
    down.pressed_or_repeated() || encoder == EncoderAction::ClockwiseDetent
}

/// True when input confirms a menu item.
#[no_panic]
pub fn is_menu_confirm(center: ButtonAction, b: ButtonAction) -> bool {
    center == ButtonAction::Pressed || b == ButtonAction::Pressed
}

/// True when input cancels or goes back.
#[no_panic]
pub fn is_menu_cancel(back: ButtonAction) -> bool {
    back == ButtonAction::Pressed
}

/// True when input opens or closes a gameplay pause screen.
#[no_panic]
pub fn is_game_pause(start: ButtonAction) -> bool {
    start == ButtonAction::Pressed
}

/// True when firmware should open its top-level menu.
///
/// Center deliberately needs a hold here, unlike menu confirmation. This
/// prevents a normal center press from leaving an active page by accident.
#[no_panic]
pub fn is_system_menu_open(center: ButtonAction, start: ButtonAction) -> bool {
    center == ButtonAction::Held || is_game_pause(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_cover_all_combinations_without_menu_buttons_leaking() {
        for bits in 0..=255u8 {
            let raw = RawButtons {
                left: bits & 1 != 0,
                right: bits & 2 != 0,
                up: bits & 4 != 0,
                down: bits & 8 != 0,
                a: bits & 16 != 0,
                b: bits & 32 != 0,
                x: bits & 64 != 0,
                y: bits & 128 != 0,
                center: true,
                start: true,
                back: true,
            };
            assert_eq!(raw.pico8_bits(), bits & 63);
            assert_eq!(
                raw.tic80_bits(),
                (bits & 0xf0) | ((bits & 3) << 2) | ((bits & 12) >> 2)
            );
        }
    }

    #[test]
    fn catch_up_consumes_every_event_but_keeps_held_levels_and_timestamp() {
        let mut c = GameControls {
            left: ButtonAction::Pressed,
            right: ButtonAction::Released,
            up: ButtonAction::Held,
            down: ButtonAction::HeldRepeating,
            a: ButtonAction::Tapped,
            b: ButtonAction::DoubleTapped,
            x: ButtonAction::Pressed,
            y: ButtonAction::Pressed,
            center: ButtonAction::Pressed,
            start: ButtonAction::Pressed,
            back: ButtonAction::Pressed,
            encoder: EncoderAction::ClockwiseDetent,
            raw: RawButtons {
                left: true,
                a: true,
                start: true,
                ..RawButtons::default()
            },
            now_ms: 1234,
        };
        let expected = GameControls {
            raw: c.raw,
            now_ms: c.now_ms,
            ..GameControls::default()
        };
        c.clear_events();
        assert_eq!(c, expected);
        assert_eq!(c.raw.pico8_bits(), 1 | 16);
        assert!(!c.pause_pressed());
        c.clear_events();
        assert_eq!(c, expected);
    }

    #[test]
    fn menu_overrides_do_not_change_gameplay_or_source_snapshot() {
        let c = GameControls {
            center: ButtonAction::Pressed,
            encoder: EncoderAction::ClockwiseDetent,
            raw: RawButtons {
                left: true,
                ..RawButtons::default()
            },
            ..GameControls::default()
        };
        assert_eq!(c.raw_for_menu(false).pico8_bits(), 1);
        assert_eq!(c.raw_for_menu(true).pico8_bits(), 1 | 8 | 32);
        assert_eq!(c.raw.pico8_bits(), 1);
    }

    #[test]
    fn event_gaps_never_release_held_buttons() {
        let mut c = GameControls {
            raw: RawButtons {
                a: true,
                ..RawButtons::default()
            },
            ..GameControls::default()
        };
        for action in [
            ButtonAction::Pressed,
            ButtonAction::None,
            ButtonAction::Held,
            ButtonAction::None,
            ButtonAction::HeldRepeating,
        ] {
            c.a = action;
            assert_eq!(c.raw.pico8_bits(), 16);
        }
        c.a = ButtonAction::Released;
        c.raw.a = false;
        assert_eq!(c.raw.pico8_bits(), 0);
    }

    #[test]
    fn menu_contract_matches_dpad_and_encoder() {
        assert!(is_menu_previous(ButtonAction::Pressed, EncoderAction::None));
        assert!(is_menu_previous(
            ButtonAction::None,
            EncoderAction::CounterClockwiseDetent
        ));
        assert!(is_menu_next(
            ButtonAction::HeldRepeating,
            EncoderAction::None
        ));
        assert!(is_menu_next(
            ButtonAction::None,
            EncoderAction::ClockwiseDetent
        ));
        assert!(is_menu_confirm(ButtonAction::Pressed, ButtonAction::None));
        assert!(is_menu_cancel(ButtonAction::Pressed));
        assert!(is_game_pause(ButtonAction::Pressed));
        assert!(is_system_menu_open(ButtonAction::Held, ButtonAction::None));

        let raw = GameControls {
            center: ButtonAction::Pressed,
            encoder: EncoderAction::ClockwiseDetent,
            ..GameControls::default()
        }
        .raw_for_menu(true);
        assert!(raw.down);
        assert!(raw.b);
    }
}
