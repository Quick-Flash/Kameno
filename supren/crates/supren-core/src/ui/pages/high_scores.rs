/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::HighScores;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::tetris_theme::{
    STACK_H, draw_block, draw_block_word, draw_stack, level_color, word_width,
};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

const HEADER_WORD: &[u8] = b"HIGH SCORES";
const HEADER_BLOCK: i32 = 5;
const HEADER_Y: i32 = 14;

/// Rank-block geometry for each score row.
const ROW_X: i32 = 22;
const ROW_Y0: i32 = 66;
const ROW_H: i32 = 38;
const RANK_BLOCK: u32 = 24;

/// High-score table, in the game's visual language: block-letter header,
/// beveled rank blocks, and the locked-piece stack. Static — repainted on
/// page entry (and when the renderer force-redraws after a new score lands).
/// `your_score` is shown beneath the table when arriving from a finished
/// game, whether or not it placed.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, scores: &HighScores, your_score: Option<u32>)
where
    D: DrawTarget<Color = Rgb565>,
{
    let header_x = (DISPLAY_WIDTH - word_width(HEADER_WORD, HEADER_BLOCK)) / 2;
    draw_block_word(
        ui,
        HEADER_WORD,
        Point::new(header_x, HEADER_Y),
        HEADER_BLOCK,
    );

    let title_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let dim_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_COMMENT);
    let small_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let rank_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_BG);

    for (i, e) in scores.entries.iter().enumerate() {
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

        if e.score == 0 {
            ui.draw(&Text::with_alignment(
                "---",
                Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
                dim_style,
                Alignment::Left,
            ))
            .ok();
            continue;
        }

        // Initials left, score right, level/lines in small type below-right.
        let initials = core::str::from_utf8(&e.initials).unwrap_or("???");
        ui.draw(&Text::with_alignment(
            initials,
            Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
            title_style,
            Alignment::Left,
        ))
        .ok();
        let mut score: String<12> = String::new();
        let _ = write!(score, "{}", e.score);
        ui.draw(&Text::with_alignment(
            &score,
            Point::new(218, text_baseline),
            title_style,
            Alignment::Right,
        ))
        .ok();
        let mut sub: String<20> = String::new();
        let _ = write!(sub, "L{}  {} lines", e.level, e.lines);
        ui.draw(&Text::with_alignment(
            &sub,
            Point::new(218, row_top + RANK_BLOCK as i32 + 9),
            small_style,
            Alignment::Right,
        ))
        .ok();
    }

    // The finished game's score, right under the table — even when it
    // didn't make the list.
    if let Some(score) = your_score {
        let mut line: String<24> = String::new();
        let _ = write!(line, "YOUR SCORE  {score}");
        ui.draw(&Text::with_alignment(
            &line,
            Point::new(DISPLAY_WIDTH / 2, 262),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
            Alignment::Center,
        ))
        .ok();
    }

    draw_stack(ui, Point::new(0, 296 - STACK_H));

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "< back")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
