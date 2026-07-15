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
use multi_mono_font::MultiMonoTextStyle;
use supren_games::{GameId, HighScores, SprintScores};

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::game_decor;
use crate::ui::pages::game_theme::{
    DECOR_H, draw_block, draw_block_word, draw_menu_button, draw_title_text, fill, fmt_time,
    palette_color, word_width,
};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

const HEADER_BLOCK: i32 = 5;
const HEADER_Y: i32 = 14;

/// Table views, toggled with up/down (only tetris has a second view).
pub const VIEW_MARATHON: u8 = 0;
pub const VIEW_SPRINT: u8 = 1;

/// What to show — the renderer builds one per active game and view, so this
/// page knows nothing about which games exist.
pub enum Model<'a> {
    /// A points table (any game's marathon-style scores).
    Points {
        header: &'static [u8],
        table: &'a HighScores,
        your_score: Option<u32>,
        /// Unit label for the sub-line, e.g. "lines" or "food".
        sub_unit: &'static str,
        /// Whether to prefix the sub-line with the level (`L{n}`). Games with
        /// no levels (e.g. 2048, where `lines` carries the best tile) omit it.
        show_level: bool,
    },
    /// A best-times table (tetris sprint).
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

/// A score table, in the games' shared visual language: block-letter header,
/// beveled rank blocks, and the locked-piece stack. The "your result" bar
/// appears beneath the table when arriving from a finished game, whether or
/// not it placed. Static — repainted on entry and state changes.
pub fn render<D>(target: &mut D, game: GameId, model: Model<'_>, has_views: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let header: &[u8] = match &model {
        Model::Points { header, .. } => header,
        Model::Times { .. } => b"SPRINT",
    };
    // Block letters are Tetris's signature; other games get plain text.
    if game == GameId::Tetris {
        let header_x = (DISPLAY_WIDTH - word_width(header, HEADER_BLOCK)) / 2;
        draw_block_word(target, header, Point::new(header_x, HEADER_Y), HEADER_BLOCK);
    } else {
        let text = core::str::from_utf8(header).unwrap_or("SCORES");
        draw_title_text(target, text, HEADER_Y + 20, crate::ui::display::ACCENT_TITLE);
    }

    let title_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let dim_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_COMMENT);
    let small_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let rank_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_BG);

    for i in 0..supren_games::NUM_SCORES {
        let row_top = ROW_Y0 + i as i32 * ROW_H;
        let text_baseline = row_top + (RANK_BLOCK as i32 + 14) / 2;

        // Beveled rank block with the rank digit on it, colored per rank.
        draw_block(
            target,
            Point::new(ROW_X, row_top),
            RANK_BLOCK,
            palette_color(i as u32),
        );
        let mut rank: String<2> = String::new();
        let _ = write!(rank, "{}", i + 1);
        Text::with_alignment(
            &rank,
            Point::new(ROW_X + RANK_BLOCK as i32 / 2, text_baseline),
            rank_style,
            Alignment::Center,
        )
        .draw(target)
        .ok();

        // Per-model row content: initials + big value + small sub-line.
        let (initials, value, sub, empty): ([u8; 3], String<16>, String<20>, bool) = match &model {
            Model::Times { table, .. } => {
                let e = &table.entries[i];
                let mut v: String<16> = String::new();
                fmt_time(e.time_ms, &mut v);
                let mut sub: String<20> = String::new();
                let _ = write!(sub, "L{}", e.level);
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
                let _ = write!(v, "{}", e.score);
                let mut sub: String<20> = String::new();
                if *show_level {
                    let _ = write!(sub, "L{}  {} {}", e.level, e.lines, sub_unit);
                } else {
                    let _ = write!(sub, "{} {}", e.lines, sub_unit);
                }
                (e.initials, v, sub, e.score == 0)
            }
        };

        if empty {
            Text::with_alignment(
                "---",
                Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
                dim_style,
                Alignment::Left,
            )
            .draw(target)
            .ok();
            continue;
        }

        let initials = core::str::from_utf8(&initials).unwrap_or("???");
        Text::with_alignment(
            initials,
            Point::new(ROW_X + RANK_BLOCK as i32 + 14, text_baseline),
            title_style,
            Alignment::Left,
        )
        .draw(target)
        .ok();
        Text::with_alignment(
            &value,
            Point::new(218, text_baseline),
            title_style,
            Alignment::Right,
        )
        .draw(target)
        .ok();
        Text::with_alignment(
            &sub,
            Point::new(218, row_top + RANK_BLOCK as i32 + 9),
            small_style,
            Alignment::Right,
        )
        .draw(target)
        .ok();
    }

    // The finished game's result, right under its table — even when it
    // didn't make the list. A solid beveled bar so it lands like a result,
    // not a footnote.
    match &model {
        Model::Points {
            your_score: Some(score),
            ..
        } => {
            let mut line: String<24> = String::new();
            let _ = write!(line, "YOUR SCORE  {score}");
            draw_menu_button(
                target,
                Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
                &line,
                supren_games::Color::Yellow,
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
            let _ = write!(line, "YOUR TIME  {t}");
            draw_menu_button(
                target,
                Rectangle::new(Point::new(28, 238), Size::new(184, 24)),
                &line,
                supren_games::Color::Green,
                true,
            );
        }
        _ => {}
    }

    game_decor::draw(game, target, Point::new(0, 296 - DECOR_H));

    let hint = if has_views { "^v: view   back" } else { "back" };
    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    Text::with_alignment(
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    )
    .draw(target)
    .ok();
}
