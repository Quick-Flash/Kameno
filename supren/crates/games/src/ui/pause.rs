/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reusable pause-overlay widget.  Games call this from their own Pause
//! state and add their own decoration around it.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::{Alignment, Text};
use multi_mono_font::MultiMonoTextStyle;

use crate::Color;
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

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// What the player picked on the pause menu.
pub enum PauseAction {
    Resume,
    Restart,
    Quit,
}

/// Render the pause overlay.  The caller is responsible for drawing its
/// own header decoration (block letters, game logo, etc.) and bottom
/// decoration before or after calling this.
///
/// If `activate` is true, the currently-selected item is returned as a
/// `PauseAction`.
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
        return Some(match selected {
            0 => PauseAction::Resume,
            1 => PauseAction::Restart,
            _ => PauseAction::Quit,
        });
    }

    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    Text::with_alignment(
        "back: resume   ^v: nav   ctr: select",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    )
    .draw(target)
    .ok();

    None
}
