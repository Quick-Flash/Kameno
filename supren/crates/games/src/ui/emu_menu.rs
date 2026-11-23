/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Emulator settings menu, opened by center during Game Boy and NES play:
//! resume, volume, backlight, quit. The machine is paused while it shows.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::draw_text;

use crate::Color;
use crate::input::GameControls;
use crate::ui::MenuNav;
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::{draw_menu_button, draw_title_text, fill};

/// Volume and backlight, in percent, as the global settings hold them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Levels {
    pub volume: u8,
    pub backlight: u8,
}

/// What the player did on the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmuMenuAction {
    Resume,
    Quit,
    /// The menu's levels changed; the new value is to be saved.
    Volume(u8),
    Backlight(u8),
}

const RESUME: usize = 0;
const VOLUME: usize = 1;
const BACKLIGHT: usize = 2;
const ITEM_COUNT: usize = 4;
/// Percent per left/right step.
const STEP: u8 = 5;
/// The setting ranges (`GlobalSettings`).
const VOLUME_MIN: u8 = 0;
const BACKLIGHT_MIN: u8 = 5;

/// The selected row when it is a level (volume or backlight).
#[no_panic]
pub fn level_row(nav: &MenuNav) -> Option<usize> {
    matches!(nav.sel, VOLUME | BACKLIGHT).then_some(nav.sel)
}

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 82 + i as i32 * 44), Size::new(200, 32))
}

#[no_panic]
fn adjust(value: u8, min: u8, up: bool) -> u8 {
    if up {
        value.saturating_add(STEP).min(100)
    } else {
        value.saturating_sub(STEP).max(min)
    }
}

/// Navigates, adjusts the selected level with left/right, and activates
/// Resume/Quit with confirm. Back resumes from any row. `levels` is updated
/// in place when a level changes.
#[no_panic]
pub fn handle_input(
    c: &GameControls,
    nav: &mut MenuNav,
    levels: &mut Levels,
) -> Option<EmuMenuAction> {
    if c.cancel_pressed() {
        return Some(EmuMenuAction::Resume);
    }
    nav.step(c, ITEM_COUNT);
    let left = c.left.pressed_or_repeated();
    let right = c.right.pressed_or_repeated();
    if left != right {
        match nav.sel {
            VOLUME => {
                let v = adjust(levels.volume, VOLUME_MIN, right);
                if v != levels.volume {
                    levels.volume = v;
                    return Some(EmuMenuAction::Volume(v));
                }
            }
            BACKLIGHT => {
                let v = adjust(levels.backlight, BACKLIGHT_MIN, right);
                if v != levels.backlight {
                    levels.backlight = v;
                    return Some(EmuMenuAction::Backlight(v));
                }
            }
            _ => {}
        }
    }
    if c.confirm_pressed() {
        return match nav.sel {
            RESUME => Some(EmuMenuAction::Resume),
            VOLUME | BACKLIGHT => None,
            _ => Some(EmuMenuAction::Quit),
        };
    }
    None
}

/// "NAME  < 50% >" for a level row.
#[no_panic]
fn level_label<'a>(buf: &'a mut [u8; 20], name: &str, value: u8) -> &'a str {
    let mut len = 0;
    let mut push = |bytes: &[u8]| {
        for &b in bytes {
            if let Some(slot) = buf.get_mut(len) {
                *slot = b;
                len += 1;
            }
        }
    };
    push(name.as_bytes());
    push(b"  < ");
    let value = value.min(100);
    if value >= 100 {
        push(b"1");
    }
    if value >= 10 {
        push(&[b'0' + value / 10 % 10]);
    }
    push(&[b'0' + value % 10, b'%', b' ', b'>']);
    core::str::from_utf8(buf.get(..len).unwrap_or_default()).unwrap_or_default()
}

/// Draws the whole menu screen.
#[no_panic]
pub fn render<D>(target: &mut D, selected: usize, levels: Levels)
where
    D: DrawTarget<Color = Rgb444>,
{
    Rectangle::new(
        Point::zero(),
        Size::new(DISPLAY_WIDTH as u32, DISPLAY_HEIGHT as u32),
    )
    .into_styled(fill(TOKYO_BG))
    .draw(target)
    .ok();
    draw_title_text(target, "PAUSED", 34, TOKYO_FG);
    let mut volume = [0; 20];
    let mut backlight = [0; 20];
    let items: [(&str, Color); ITEM_COUNT] = [
        ("RESUME", Color::Green),
        (
            level_label(&mut volume, "VOLUME", levels.volume),
            Color::Cyan,
        ),
        (
            level_label(&mut backlight, "BACKLIGHT", levels.backlight),
            Color::Yellow,
        ),
        ("QUIT", Color::Red),
    ];
    for (i, (label, color)) in items.iter().enumerate() {
        draw_menu_button(target, item_rect(i), label, *color, i == selected);
    }
    draw_text(
        target,
        "back: resume  <>: adjust  ctr: select",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::ButtonAction;

    fn levels() -> Levels {
        Levels {
            volume: 25,
            backlight: 80,
        }
    }

    #[test]
    fn confirm_resumes_or_quits_and_back_resumes() {
        let center = GameControls {
            center: ButtonAction::Pressed,
            ..GameControls::default()
        };
        let mut l = levels();
        let mut nav = MenuNav { sel: RESUME };
        assert_eq!(
            handle_input(&center, &mut nav, &mut l),
            Some(EmuMenuAction::Resume)
        );
        let mut nav = MenuNav { sel: 3 };
        assert_eq!(
            handle_input(&center, &mut nav, &mut l),
            Some(EmuMenuAction::Quit)
        );
        let mut nav = MenuNav { sel: VOLUME };
        assert_eq!(handle_input(&center, &mut nav, &mut l), None);
        let back = GameControls {
            back: ButtonAction::Pressed,
            ..GameControls::default()
        };
        assert_eq!(
            handle_input(&back, &mut nav, &mut l),
            Some(EmuMenuAction::Resume)
        );
    }

    #[test]
    fn left_right_step_levels_within_their_ranges() {
        let right = GameControls {
            right: ButtonAction::Pressed,
            ..GameControls::default()
        };
        let left = GameControls {
            left: ButtonAction::HeldRepeating,
            ..GameControls::default()
        };
        let mut l = levels();
        let mut nav = MenuNav { sel: VOLUME };
        assert_eq!(
            handle_input(&right, &mut nav, &mut l),
            Some(EmuMenuAction::Volume(30))
        );
        l.volume = 0;
        assert_eq!(handle_input(&left, &mut nav, &mut l), None);
        let mut nav = MenuNav { sel: BACKLIGHT };
        l.backlight = 100;
        assert_eq!(handle_input(&right, &mut nav, &mut l), None);
        l.backlight = 8;
        assert_eq!(
            handle_input(&left, &mut nav, &mut l),
            Some(EmuMenuAction::Backlight(5))
        );
        assert_eq!(l.backlight, 5);
        let mut nav = MenuNav { sel: RESUME };
        assert_eq!(handle_input(&right, &mut nav, &mut l), None);
        assert_eq!(level_row(&nav), None);
        assert_eq!(level_row(&MenuNav { sel: VOLUME }), Some(VOLUME));
        assert_eq!(level_row(&MenuNav { sel: BACKLIGHT }), Some(BACKLIGHT));
        assert_eq!(level_row(&MenuNav { sel: 3 }), None);
    }

    #[test]
    fn level_labels() {
        let mut buf = [0; 20];
        assert_eq!(level_label(&mut buf, "VOLUME", 0), "VOLUME  < 0% >");
        assert_eq!(level_label(&mut buf, "VOLUME", 45), "VOLUME  < 45% >");
        assert_eq!(
            level_label(&mut buf, "BACKLIGHT", 100),
            "BACKLIGHT  < 100% >"
        );
    }
}
