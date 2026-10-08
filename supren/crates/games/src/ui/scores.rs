/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reusable score-table widget.  Games call this from their own Scores
//! state and add their own header / decoration around it.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::game_theme::{
    draw_block, draw_menu_button, draw_title_text, fill, fmt_time, palette_color,
};
use crate::{Color, HighScores, NUM_SCORES, SprintScores};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

const HEADER_Y: i32 = 14;

/// What to show — the caller builds one per view.
pub enum Model<'a> {
    /// A points table (any game's marathon-style scores).
    Points {
        header: &'static str,
        table: &'a HighScores,
        your_score: Option<u32>,
        /// Unit label for the sub-line, e.g. "lines" or "food".
        sub_unit: &'static str,
        /// Whether to prefix the sub-line with the level (`L{n}`).
        show_level: bool,
    },
    /// A best-times table (e.g. tetris sprint).
    Times {
        table: &'a SprintScores,
        your_time: Option<u32>,
    },
}

/// Rank-block geometry for each score row.
const ROW_X: i32 = 22;
const ROW_Y0: i32 = 66;
const ROW_H: i32 = 34;
const RANK_BLOCK: u32 = 24;

/// Render a score table with a plain-text header.  The caller adds its
/// own decoration (game logo, bottom motif) before or after calling this.
#[no_panic]
pub fn render<D>(target: &mut D, title_color: Rgb565, model: Model<'_>, has_views: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let header: &str = match &model {
        Model::Points { header, .. } => header,
        Model::Times { .. } => "SPRINT",
    };
    draw_title_text(target, header, HEADER_Y + 20, title_color);

    let title_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let dim_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_COMMENT);
    let small_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let rank_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_BG);

    for i in 0..NUM_SCORES {
        let row_top = ROW_Y0 + i as i32 * ROW_H;
        let text_baseline = row_top + (RANK_BLOCK as i32 + 14) / 2;

        draw_block(
            target,
            Point::new(ROW_X, row_top),
            RANK_BLOCK,
            palette_color(i as u32),
        );
        let mut rank: String<2> = String::new();
        rank.field(i + 1);
        draw_text(
            target,
            &rank,
            Point::new(ROW_X + RANK_BLOCK as i32 / 2, text_baseline),
            rank_style,
            Alignment::Center,
        );

        let (initials, value, sub, empty): ([u8; 3], String<16>, String<20>, bool) = match &model {
            Model::Times { table, .. } => {
                let e = &table.entries[i];
                let mut v: String<16> = String::new();
                fmt_time(e.time_ms, &mut v);
                let mut sub: String<20> = String::new();
                sub.put("L").field(e.level);
                (e.initials, v, sub, e.time_ms == 0)
            }
            Model::Points {
                table,
                sub_unit,
                show_level,
                ..
            } => {
                let e = &table.entries[i];
                let mut v: String<16> = String::new();
                v.field(e.score);
                let mut sub: String<20> = String::new();
                if *show_level {
                    sub.put("L")
                        .field(e.level)
                        .put("  ")
                        .field(e.lines)
                        .put(" ")
                        .field(sub_unit);
                } else {
                    sub.field(e.lines).put(" ").field(sub_unit);
                }
                (e.initials, v, sub, e.score == 0)
            }
        };

        if empty {
            draw_text(
                target,
                "---",
                Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
                dim_style,
                Alignment::Left,
            );
            continue;
        }

        let initials = core::str::from_utf8(&initials).unwrap_or("???");
        draw_text(
            target,
            initials,
            Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
            title_style,
            Alignment::Left,
        );
        draw_text(
            target,
            &value,
            Point::new(218, text_baseline),
            title_style,
            Alignment::Right,
        );
        draw_text(
            target,
            &sub,
            Point::new(218, row_top + RANK_BLOCK as i32 + 9),
            small_style,
            Alignment::Right,
        );
    }

    match &model {
        Model::Points {
            your_score: Some(score),
            ..
        } => {
            let mut line: String<24> = String::new();
            line.put("YOUR SCORE  ").field(score);
            draw_menu_button(
                target,
                Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
                &line,
                Color::Yellow,
                true,
            );
        }
        Model::Times {
            your_time: Some(time),
            ..
        } => {
            let mut t: String<16> = String::new();
            fmt_time(*time, &mut t);
            let mut line: String<24> = String::new();
            line.put("YOUR TIME  ").field(t.as_str());
            draw_menu_button(
                target,
                Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
                &line,
                Color::Green,
                true,
            );
        }
        _ => {}
    }

    let hint = if has_views { "^v: view   back" } else { "back" };
    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
