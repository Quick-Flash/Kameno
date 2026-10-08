/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reusable pause-overlay widget.  Games call this from their own Pause
//! state and add their own decoration around it.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::text::draw_text;

use crate::Color;
use crate::input::GameControls;
use crate::ui::MenuNav;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{draw_menu_button, draw_title_text, fill};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

/// Number of menu items.
pub const ITEM_COUNT: usize = 3;

const ITEMS: [(&str, Color); ITEM_COUNT] = [
    ("RESUME", Color::Green),
    ("RESTART", Color::Yellow),
    ("QUIT", Color::Red),
];

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// What the player picked on the pause menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Restart,
    Quit,
}

/// Navigate first, then activate selected row. Confirm wins over simultaneous
/// Back, matching existing sessions; Back alone resumes from any row.
#[no_panic]
pub fn handle_input(c: &GameControls, nav: &mut MenuNav) -> Option<PauseAction> {
    nav.step(c, ITEM_COUNT);
    if c.confirm_pressed() {
        Some(selected_action(nav.sel))
    } else if c.cancel_pressed() {
        Some(PauseAction::Resume)
    } else {
        None
    }
}

#[no_panic]
fn selected_action(selected: usize) -> PauseAction {
    match selected {
        0 => PauseAction::Resume,
        1 => PauseAction::Restart,
        _ => PauseAction::Quit,
    }
}

/// Render the pause overlay.  The caller is responsible for drawing its
/// own header decoration (block letters, game logo, etc.) and bottom
/// decoration before or after calling this.
///
/// If `activate` is true, the currently-selected item is returned as a
/// `PauseAction`.
#[no_panic]
pub fn render<D>(
    target: &mut D,
    title_color: Rgb565,
    selected: usize,
    activate: bool,
) -> Option<PauseAction>
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_title_text(target, "PAUSED", 34, title_color);

    for (i, (label, color)) in ITEMS.iter().enumerate() {
        draw_menu_button(target, item_rect(i), label, *color, i == selected);
    }

    if activate {
        return Some(selected_action(selected));
    }

    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        "back: resume   ^v: nav   ctr: select",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{ButtonAction, EncoderAction};

    #[test]
    fn confirm_selects_each_action_and_back_always_resumes() {
        for (sel, expected) in [PauseAction::Resume, PauseAction::Restart, PauseAction::Quit]
            .into_iter()
            .enumerate()
        {
            let mut nav = MenuNav { sel };
            for c in [
                GameControls {
                    center: ButtonAction::Pressed,
                    ..GameControls::default()
                },
                GameControls {
                    b: ButtonAction::Pressed,
                    ..GameControls::default()
                },
            ] {
                assert_eq!(handle_input(&c, &mut nav), Some(expected));
            }
            let back = GameControls {
                back: ButtonAction::Pressed,
                ..GameControls::default()
            };
            assert_eq!(handle_input(&back, &mut nav), Some(PauseAction::Resume));
            assert_eq!(nav.sel, sel);
        }
    }

    #[test]
    fn navigation_wraps_and_runs_before_confirmation() {
        let mut nav = MenuNav::new();
        let up = GameControls {
            up: ButtonAction::HeldRepeating,
            ..GameControls::default()
        };
        assert_eq!(handle_input(&up, &mut nav), None);
        assert_eq!(nav.sel, ITEM_COUNT - 1);
        let clockwise = GameControls {
            encoder: EncoderAction::ClockwiseDetent,
            ..GameControls::default()
        };
        assert_eq!(handle_input(&clockwise, &mut nav), None);
        assert_eq!(nav.sel, 0);
        let combined = GameControls {
            down: ButtonAction::Pressed,
            b: ButtonAction::Pressed,
            back: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert_eq!(
            handle_input(&combined, &mut nav),
            Some(PauseAction::Restart)
        );
    }

    #[test]
    fn idle_held_confirm_and_start_do_not_activate() {
        let mut nav = MenuNav { sel: 2 };
        for c in [
            GameControls::default(),
            GameControls {
                b: ButtonAction::Held,
                center: ButtonAction::HeldRepeating,
                start: ButtonAction::Pressed,
                ..GameControls::default()
            },
        ] {
            assert_eq!(handle_input(&c, &mut nav), None);
            assert_eq!(nav.sel, 2);
        }
    }
}
