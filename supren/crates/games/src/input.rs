/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Input primitives shared between the games crate and the UI framework.
//! These are the canonical definitions; `supren-core` re-exports them so
//! its existing call-sites continue to compile unchanged.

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

/// Per-button "physically down this instant" snapshot.
#[derive(Copy, Clone, Default)]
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

/// True when input requests previous item in a vertical menu.
///
/// Shared contract: Up and counter-clockwise encoder movement go toward the
/// earlier item. A held D-pad repeats navigation.
pub fn is_menu_previous(up: ButtonAction, encoder: EncoderAction) -> bool {
    matches!(
        up,
        ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
    ) || encoder == EncoderAction::CounterClockwiseDetent
}

/// True when input requests next item in a vertical menu.
pub fn is_menu_next(down: ButtonAction, encoder: EncoderAction) -> bool {
    matches!(
        down,
        ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
    ) || encoder == EncoderAction::ClockwiseDetent
}

/// True when input confirms a menu item.
pub fn is_menu_confirm(center: ButtonAction, b: ButtonAction) -> bool {
    center == ButtonAction::Pressed || b == ButtonAction::Pressed
}

/// True when input cancels or goes back.
pub fn is_menu_cancel(back: ButtonAction) -> bool {
    back == ButtonAction::Pressed
}

/// True when input opens or closes a gameplay pause screen.
pub fn is_game_pause(start: ButtonAction) -> bool {
    start == ButtonAction::Pressed
}

/// True when firmware should open its top-level menu.
///
/// Center deliberately needs a hold here, unlike menu confirmation. This
/// prevents a normal center press from leaving an active page by accident.
pub fn is_system_menu_open(center: ButtonAction, start: ButtonAction) -> bool {
    center == ButtonAction::Held || is_game_pause(start)
}

/// Add shared menu controls to raw input for a self-managed game.
///
/// Call only while that game displays one of its own menus. Applying this
/// during gameplay would turn Center and encoder input into game actions.
pub fn apply_raw_menu_overrides(
    raw: &mut RawButtons,
    up: ButtonAction,
    down: ButtonAction,
    center: ButtonAction,
    b: ButtonAction,
    encoder: EncoderAction,
) {
    raw.up |= is_menu_previous(up, encoder);
    raw.down |= is_menu_next(down, encoder);
    raw.b |= is_menu_confirm(center, b);
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let mut raw = RawButtons::default();
        apply_raw_menu_overrides(
            &mut raw,
            ButtonAction::None,
            ButtonAction::None,
            ButtonAction::Pressed,
            ButtonAction::None,
            EncoderAction::ClockwiseDetent,
        );
        assert!(raw.down);
        assert!(raw.b);
    }
}
