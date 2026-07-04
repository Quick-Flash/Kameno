/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::{HighScores, SprintScores};

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::tetris_theme::{
    STACK_H, draw_block, draw_block_word, draw_menu_button, draw_stack, fmt_time, level_color,
    word_width,
};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

const HEADER_BLOCK: i32 = 5;
const HEADER_Y: i32 = 14;

/// Table views, toggled with up/down.
pub const VIEW_MARATHON: u8 = 0;
pub const VIEW_SPRINT: u8 = 1;

/// Rank-block geometry for each score row.
const ROW_X: i32 = 22;
const ROW_Y0: i32 = 66;
const ROW_H: i32 = 34;
const RANK_BLOCK: u32 = 24;

/// High-score tables, in the game's visual language: block-letter header,
/// beveled rank blocks, and the locked-piece stack. Two views (marathon
/// scores / sprint times), toggled by the renderer. `your_score`/`your_time`
/// are shown beneath the matching view when arriving from a finished game,
/// whether or not they placed. Static — repainted on entry and state changes.
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    scores: &HighScores,
    sprint: &SprintScores,
    view: u8,
    your_score: Option<u32>,
    your_time: Option<u32>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let header: &[u8] = if view == VIEW_SPRINT {
        b"SPRINT"
    } else {
        b"HIGH SCORES"
    };
    let header_x = (DISPLAY_WIDTH - word_width(header, HEADER_BLOCK)) / 2;
    draw_block_word(ui, header, Point::new(header_x, HEADER_Y), HEADER_BLOCK);

    let title_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let dim_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_COMMENT);
    let small_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let rank_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_BG);

    for i in 0..supren_games::NUM_SCORES {
        let row_top = ROW_Y0 + i as i32 * ROW_H;
        let text_baseline = row_top + (RANK_BLOCK as i32 + 14) / 2;

        // Beveled rank block with the rank digit on it, colored per rank.
        draw_block(
            ui,
            Point::new(ROW_X, row_top),
            RANK_BLOCK,
            level_color(i as u32),
        );
        let mut rank: String<2> = String::new();
        let _ = write!(rank, "{}", i + 1);
        ui.draw(&Text::with_alignment(
            &rank,
            Point::new(ROW_X + RANK_BLOCK as i32 / 2, text_baseline),
            rank_style,
            Alignment::Center,
        ))
        .ok();

        // Per-view row content: initials + big value + small sub-line.
        let (initials, value, sub, empty): ([u8; 3], String<16>, String<20>, bool) =
            if view == VIEW_SPRINT {
                let e = &sprint.entries[i];
                let mut v: String<16> = String::new();
                fmt_time(e.time_ms, &mut v);
                let mut sub: String<20> = String::new();
                let _ = write!(sub, "L{}", e.level);
                (e.initials, v, sub, e.time_ms == 0)
            } else {
                let e = &scores.entries[i];
                let mut v: String<16> = String::new();
                let _ = write!(v, "{}", e.score);
                let mut sub: String<20> = String::new();
                let _ = write!(sub, "L{}  {} lines", e.level, e.lines);
                (e.initials, v, sub, e.score == 0)
            };

        if empty {
            ui.draw(&Text::with_alignment(
                "---",
                Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
                dim_style,
                Alignment::Left,
            ))
            .ok();
            continue;
        }

        let initials = core::str::from_utf8(&initials).unwrap_or("???");
        ui.draw(&Text::with_alignment(
            initials,
            Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
            title_style,
            Alignment::Left,
        ))
        .ok();
        ui.draw(&Text::with_alignment(
            &value,
            Point::new(218, text_baseline),
            title_style,
            Alignment::Right,
        ))
        .ok();
        ui.draw(&Text::with_alignment(
            &sub,
            Point::new(218, row_top + RANK_BLOCK as i32 + 9),
            small_style,
            Alignment::Right,
        ))
        .ok();
    }

    // The finished game's result, right under its table — even when it
    // didn't make the list. A solid beveled bar so it lands like a result,
    // not a footnote.
    if view == VIEW_MARATHON
        && let Some(score) = your_score
    {
        let mut line: String<24> = String::new();
        let _ = write!(line, "YOUR SCORE  {score}");
        draw_menu_button(
            ui,
            Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
            &line,
            supren_games::tetris::Color::Yellow,
            true,
        );
    }
    if view == VIEW_SPRINT
        && let Some(time) = your_time
    {
        let mut t: String<16> = String::new();
        fmt_time(time, &mut t);
        let mut line: String<24> = String::new();
        let _ = write!(line, "YOUR TIME  {t}");
        draw_menu_button(
            ui,
            Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
            &line,
            supren_games::tetris::Color::Green,
            true,
        );
    }

    draw_stack(ui, Point::new(0, 296 - STACK_H));

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "^v: view   <: back")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
