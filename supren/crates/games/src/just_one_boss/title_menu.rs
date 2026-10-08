/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Just One Boss's own title menu — not part of the source cart, which has
//! no menu at all, just a blinking "press to start" prompt that also hides
//! a "for hard mode" line behind a `dget(0)>0` check. That made hard mode
//! (and, at the model level, the intro-skip) invisible until a player
//! stumbled onto it, and gave no way back to the games list without first
//! starting a run and pausing. This replaces it with an explicit,
//! always-legible menu: start (with or without the tutorial intro), pick
//! easy/hard mode, view high scores, or leave. Drawn as an overlay in
//! JOB's own pixel font/palette, mirroring how Celeste's `menu.rs` layers
//! its title/pause menus over that game's own screen.

use crate::pico8::Pico8;
use crate::scores::{HighScores, ScoreEntry};
use supren_no_panic::no_panic;

use super::movement::print_centered;

/// Menu rows, in display order. `Intro`/`Mode` are only present once the
/// player has beaten the boss at least once (`unlocked`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TitleMenuItem {
    Start,
    Intro,
    Mode,
    Scores,
    Quit,
}

pub const TITLE_MENU_MAX_ITEMS: usize = 5;

/// Build the current item list. Returns the items and the count (always all five).
#[no_panic]
pub fn title_menu_items() -> ([TitleMenuItem; TITLE_MENU_MAX_ITEMS], usize) {
    (
        [
            TitleMenuItem::Start,
            TitleMenuItem::Intro,
            TitleMenuItem::Mode,
            TitleMenuItem::Scores,
            TitleMenuItem::Quit,
        ],
        TITLE_MENU_MAX_ITEMS,
    )
}

/// Write `prefix` then `label` into `buf`, returning the written slice as a
/// `str`. No heap, no `heapless` — `drawing.rs` stays usable in host tests
/// without the `render` feature, so this follows the same manual fixed
/// buffer pattern as `draw_prompt`.
#[no_panic]
fn menu_row(buf: &mut [u8; 24], is_selected: bool) -> &mut [u8] {
    buf[0] = if is_selected { b'>' } else { b' ' };
    buf[1] = b' ';
    buf
}

#[no_panic]
fn write_label(buf: &mut [u8; 24], label: &[u8]) -> usize {
    let n = label.len().min(buf.len() - 2);
    buf[2..2 + n].copy_from_slice(&label[..n]);
    2 + n
}

/// Draw the title menu (item list, or the high-score table). Called after
/// the title screen's own background art.
#[no_panic]
pub fn draw_title_menu(
    p8: &mut dyn Pico8,
    selected: usize,
    intro_enabled: bool,
    hard_mode: bool,
    showing_scores: bool,
    scores: &HighScores,
) {
    p8.camera(0, 0);
    p8.pal_reset();

    if showing_scores {
        draw_high_scores(p8, scores);
        return;
    }

    let (items, count) = title_menu_items();
    let top = 96; // Below title logo (sprite bottom ≈ y=87); native_h extended to 144
    for (i, item) in items[..count].iter().enumerate() {
        let y = top + 9 * i as i32;
        let is_selected = i == selected;
        let color = if is_selected { 7 } else { 6 };
        let mut buf = [0u8; 24];
        menu_row(&mut buf, is_selected);
        let label: &[u8] = match item {
            TitleMenuItem::Start => b"start",
            TitleMenuItem::Intro if intro_enabled => b"intro: on",
            TitleMenuItem::Intro => b"intro: off",
            TitleMenuItem::Mode if hard_mode => b"mode: hard",
            TitleMenuItem::Mode => b"mode: easy",
            TitleMenuItem::Scores => b"high scores",
            TitleMenuItem::Quit => b"quit",
        };
        let total = write_label(&mut buf, label);
        if let Ok(s) = core::str::from_utf8(&buf[..total]) {
            print_centered(p8, s, 64, y, color);
        }
    }
}

/// Format a `u32` into `buf`, right-aligned, returning the written slice.
#[no_panic]
fn format_number(n: u32, buf: &mut [u8; 6]) -> usize {
    if n == 0 {
        buf[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 6];
    let mut n = n;
    let mut len = 0;
    while n > 0 && len < tmp.len() {
        tmp[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    for i in 0..len {
        buf[i] = tmp[len - 1 - i];
    }
    len
}

#[no_panic]
fn draw_score_row(p8: &mut dyn Pico8, rank: usize, entry: &ScoreEntry, y: i32) {
    let mut buf = [0u8; 24];
    let mut pos = 0;
    buf[pos] = b'0' + rank as u8;
    pos += 1;
    buf[pos] = b'.';
    pos += 1;
    buf[pos] = b' ';
    pos += 1;
    let mut nbuf = [0u8; 6];
    let nlen = format_number(entry.score, &mut nbuf);
    buf[pos..pos + nlen].copy_from_slice(&nbuf[..nlen]);
    pos += nlen;
    buf[pos] = b' ';
    pos += 1;
    let tlen = format_number(entry.lines as u32, &mut nbuf);
    buf[pos..pos + tlen].copy_from_slice(&nbuf[..tlen]);
    pos += tlen;
    buf[pos] = b's';
    pos += 1;
    if let Ok(s) = core::str::from_utf8(&buf[..pos]) {
        print_centered(p8, s, 64, y, 6);
    }
}

#[no_panic]
fn draw_high_scores(p8: &mut dyn Pico8, scores: &HighScores) {
    p8.rectfill(0, 0, 127, 127, 0);
    print_centered(p8, "high scores", 64, 4, 7);

    print_centered(p8, "easy", 64, 18, 6);
    let mut easy_count = 0usize;
    for entry in &scores.entries {
        if entry.score == 0 || entry.level >= 2 {
            continue;
        }
        if easy_count >= 3 {
            break;
        }
        draw_score_row(p8, easy_count + 1, entry, 27 + easy_count as i32 * 9);
        easy_count += 1;
    }
    if easy_count == 0 {
        print_centered(p8, "no scores yet", 64, 27, 5);
    }

    print_centered(p8, "hard", 64, 62, 6);
    let mut hard_count = 0usize;
    for entry in &scores.entries {
        if entry.score == 0 || entry.level < 2 {
            continue;
        }
        if hard_count >= 3 {
            break;
        }
        draw_score_row(p8, hard_count + 1, entry, 71 + hard_count as i32 * 9);
        hard_count += 1;
    }
    if hard_count == 0 {
        print_centered(p8, "no scores yet", 64, 71, 5);
    }

    print_centered(p8, "b: back", 64, 118, 5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_always_shows_all_items() {
        let (items, count) = title_menu_items();
        assert_eq!(count, TITLE_MENU_MAX_ITEMS);
        assert!(items[..count].iter().any(|i| *i == TitleMenuItem::Start));
        assert!(items[..count].iter().any(|i| *i == TitleMenuItem::Intro));
        assert!(items[..count].iter().any(|i| *i == TitleMenuItem::Mode));
        assert!(items[..count].iter().any(|i| *i == TitleMenuItem::Scores));
        assert!(items[..count].iter().any(|i| *i == TitleMenuItem::Quit));
    }

    #[test]
    fn format_number_basic() {
        let mut buf = [0u8; 6];
        let n = format_number(0, &mut buf);
        assert_eq!(&buf[..n], b"0");
        let n = format_number(12300, &mut buf);
        assert_eq!(&buf[..n], b"12300");
    }
}
