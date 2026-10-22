/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude level select — a list of the built-in levels with each one's
//! best move-count (once earned) and a lock on the ones not yet reached.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use super::NUM_LEVELS;
use super::theme::ACCENT;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::game_theme::{draw_title_text, fill};

const ROW_Y0: i32 = 40;
const ROW_H: i32 = 22;
const ROW_GAP: i32 = 2;

#[no_panic]
fn row_rect(i: usize) -> Rectangle {
    Rectangle::new(
        Point::new(16, ROW_Y0 + i as i32 * (ROW_H + ROW_GAP)),
        Size::new(208, ROW_H as u32),
    )
}

/// Renders the level list. `selected` is highlighted; levels at index
/// `>= unlocked` are locked. `best[i] == 0` means no best recorded yet.
#[no_panic]
pub fn render<D>(target: &mut D, selected: usize, best: &[u16; NUM_LEVELS], unlocked: usize)
where
    D: DrawTarget<Color = Rgb444>,
{
    draw_title_text(target, "SELECT LEVEL", 24, ACCENT);

    for (i, &best_i) in best.iter().enumerate() {
        let locked = i >= unlocked;
        let r = row_rect(i);
        let sel = i == selected;
        r.into_styled(fill(if sel { TOKYO_COMMENT } else { TOKYO_BG }))
            .draw(target)
            .ok();

        let name_color = if sel {
            TOKYO_BG
        } else if locked {
            TOKYO_COMMENT
        } else {
            TOKYO_FG
        };
        let y = r.top_left.y + 15;
        let mut name: String<12> = String::new();
        name.put("LEVEL ").field(i + 1);
        draw_text(
            target,
            &name,
            Point::new(r.top_left.x + 8, y),
            MultiMonoTextStyle::new(BODY_FONT, name_color),
            Alignment::Left,
        );

        let mut info: String<12> = String::new();
        if locked {
            info.put("LOCKED");
        } else if best_i > 0 {
            info.put("BEST ").field(best_i);
        } else {
            info.put("-");
        }
        let info_color = if sel { TOKYO_BG } else { TOKYO_COMMENT };
        draw_text(
            target,
            &info,
            Point::new(r.top_left.x + r.size.width as i32 - 8, y),
            MultiMonoTextStyle::new(BODY_FONT, info_color),
            Alignment::Right,
        );
    }

    draw_text(
        target,
        "back   ^v: nav   ctr: play",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
