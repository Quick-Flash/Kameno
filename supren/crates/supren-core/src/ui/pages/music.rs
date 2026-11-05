/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Music: what is playing, the transport buttons, and the `/MUSIC` tracks.

use crate::ui::text;
use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;

use heapless::String;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::pages::widgets::{self, Font, Window};
use crate::ui::theme::theme;
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN};

/// Renders a track name, trimming padding and clipping to available columns.
#[no_panic]
fn push_name(out: &mut String<40>, bytes: &[u8], max_chars: usize, scroll: bool) {
    let Ok(s) = core::str::from_utf8(bytes) else {
        return;
    };
    let name = s.trim_end_matches('\0');
    // Every track is a WAV: the extension says nothing.
    let name = match name
        .len()
        .checked_sub(4)
        .and_then(|i| name.get(i..).map(|e| (i, e)))
    {
        Some((i, ext)) if ext.eq_ignore_ascii_case(".wav") => name.get(..i).unwrap_or(name),
        _ => name,
    };
    if scroll {
        let _ = out.push_str(widgets::scroll_text(name, max_chars));
        return;
    }
    if name.chars().count() <= max_chars {
        let _ = out.push_str(name);
        return;
    }
    for ch in name.chars().take(max_chars.saturating_sub(3)) {
        let _ = out.push(ch);
    }
    let _ = out.push_str("...");
}

/// What the music page shows.
pub struct MusicView<'a> {
    /// Track index, then Shuffle all, then Back (the header).
    pub selected: usize,
    pub track_names: &'a [[u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX],
    pub track_lens: &'a [u8; FILE_LIST_PAGE_MAX],
    /// Each track's length in seconds; 0 when unknown.
    pub track_secs: &'a [u32; FILE_LIST_PAGE_MAX],
    pub track_count: usize,
    pub now_playing: &'a [u8],
    pub playing: bool,
    pub shuffle: bool,
    /// Seconds played and length of the playing track.
    pub elapsed_s: u32,
    pub length_s: u32,
}

/// Appends `secs` as m:ss.
#[no_panic]
fn put_time(out: &mut String<16>, secs: u32) {
    out.put_u32(secs / 60)
        .put(":")
        .put_u32_zero_padded(secs % 60, 2);
}

/// A small right-pointing triangle, 5 wide and 9 tall, top-left at
/// `(x, y)`: marks what is playing.
#[no_panic]
fn play_mark<D: RawPixelBytes>(display: &mut D, win: Window, x: i32, y: i32, color: Rgb444) {
    for i in 0..5 {
        widgets::rect(display, win, (x + i, y + i), 1, 9 - 2 * i, 0, color);
    }
}

const CARD_Y: i32 = 36;
const BUTTONS_Y: i32 = CARD_Y + 62;
const TRACKS_Y: i32 = 136;
/// Track rows that fit between the tracks card top and the footer.
const TRACK_ROWS: usize =
    ((302 - TRACKS_Y - 6 - widgets::FOCUS_GROW) / widgets::LIST_ROW_H) as usize;

/// One page: the now-playing card with the transport buttons, then the
/// track list.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    view: &MusicView<'_>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    let rows = view.track_count + 1;
    widgets::list_header(display, glyph_cache, win, "Music", view.selected == rows);

    // Now playing.
    widgets::card(display, win, 9, CARD_Y, 222, 84);
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (17, CARD_Y + 6),
        "NOW PLAYING",
        t.muted,
    );
    // Stopped: the last track stays, dimmed, under a pause mark.
    let has_track = !view.now_playing.is_empty();
    let mut name_line: String<40> = String::new();
    if has_track {
        push_name(&mut name_line, view.now_playing, 25, false);
    } else {
        let _ = name_line.push_str("Pick a track");
    }
    let name_color = if view.playing { t.accent } else { t.muted };
    if view.playing {
        play_mark(display, win, 17, CARD_Y + 21, t.accent);
    } else if has_track {
        widgets::rect(display, win, (17, CARD_Y + 21), 2, 9, 0, t.muted);
        widgets::rect(display, win, (21, CARD_Y + 21), 2, 9, 0, t.muted);
    }
    let name_x = if has_track { 27 } else { 17 };
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Bold,
        (name_x, CARD_Y + 18),
        &name_line,
        name_color,
    );
    // "1:24 / 3:02" and a progress bar; dimmed while stopped.
    let mut time: String<16> = String::new();
    if has_track {
        put_time(&mut time, view.elapsed_s.min(view.length_s));
        time.put(" / ");
        put_time(&mut time, view.length_s);
    }
    let time_color = if view.playing { t.text } else { t.muted };
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (17, CARD_Y + 37),
        &time,
        time_color,
    );
    let pct = if has_track && view.length_s > 0 {
        view.elapsed_s.min(view.length_s) * 100 / view.length_s
    } else {
        0
    };
    let bar = if view.playing { t.accent } else { t.muted };
    widgets::meter(display, win, (17, CARD_Y + 52), 206, 4, pct, bar);
    let shuffle_text = if view.shuffle {
        "Shuffle on"
    } else {
        "Shuffle off"
    };
    let shuffle_color = if view.shuffle { t.accent } else { t.muted };
    widgets::text_right(
        display,
        glyph_cache,
        win,
        Font::Small,
        (223, CARD_Y + 37),
        shuffle_text,
        shuffle_color,
    );

    // Transport: the buttons that drive it.
    let play_label = if view.playing { "A Stop" } else { "A Play" };
    for (i, label) in ["< Prev", play_label, "Next >", "Y Shuf"]
        .into_iter()
        .enumerate()
    {
        let x = 17 + i as i32 * 52;
        widgets::rect(display, win, (x, BUTTONS_Y), 46, 15, t.radius - 2, t.select);
        let tx = x + (46 - Font::Small.width(label)) / 2;
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (tx, BUTTONS_Y + 2),
            label,
            t.text,
        );
    }

    // Tracks, then Shuffle all: rows like every list; the playing track has
    // the play mark and accent text.
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (12, TRACKS_Y - 12),
        "TRACKS",
        t.muted,
    );
    let visible = rows.min(TRACK_ROWS);
    let first = if view.selected >= rows {
        0
    } else {
        view.selected
            .saturating_sub(TRACK_ROWS / 2)
            .min(rows.saturating_sub(TRACK_ROWS))
    };
    let grow = if (first..first + visible).contains(&view.selected) {
        widgets::FOCUS_GROW
    } else {
        0
    };
    widgets::card(
        display,
        win,
        9,
        TRACKS_Y,
        222,
        visible as i32 * widgets::LIST_ROW_H + 6 + grow,
    );
    for i in first..first + visible {
        // Same offsets as `widgets::list_row_y`, from this card's top.
        let y = widgets::list_row_y(i, first, view.selected) - widgets::LIST_Y + TRACKS_Y;
        let h = widgets::list_row_h(i, view.selected);
        if y >= window_y0 + window_height || y + h <= window_y0 {
            continue;
        }
        let focused = i == view.selected;
        if focused {
            widgets::list_focus(display, win, y, h);
        }
        let (font, ink, _) = widgets::row_ink(focused);
        let top = widgets::row_text_top(y, focused);
        if i == view.track_count {
            widgets::text(
                display,
                glyph_cache,
                win,
                font,
                (27, top),
                "Shuffle all",
                ink,
            );
            continue;
        }
        let name = match (view.track_names.get(i), view.track_lens.get(i)) {
            (Some(name), Some(&len)) => text::prefix(name, usize::from(len)),
            _ => &[],
        };
        let playing = view.playing && name == view.now_playing;
        let mut line: String<40> = String::new();
        push_name(&mut line, name, if focused { 19 } else { 24 }, focused);
        let pressed = focused && widgets::pressed();
        let color = if playing && !pressed { t.accent } else { ink };
        if playing {
            play_mark(display, win, 17, top + 4, color);
        }
        widgets::text(display, glyph_cache, win, font, (27, top), &line, color);
        // The focused track's length.
        let secs = view.track_secs.get(i).copied().unwrap_or(0);
        if focused && secs > 0 {
            let mut len: String<16> = String::new();
            put_time(&mut len, secs);
            let (_, _, dim) = widgets::row_ink(true);
            widgets::text_right(
                display,
                glyph_cache,
                win,
                Font::Small,
                (223, top + 2),
                &len,
                dim,
            );
        }
    }
    widgets::footer(
        display,
        glyph_cache,
        win,
        "<>: skip  A: stop  Y: shuffle",
        "",
    );
}

#[cfg(test)]
mod dump_tests {
    use super::*;

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_music -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_music() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let mut names = [[0u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX];
        let mut lens = [0u8; FILE_LIST_PAGE_MAX];
        let tracks = [
            "01 Overworld.wav",
            "02 Dungeon.wav",
            "03 Cave.wav",
            "04 Boss Theme.wav",
        ];
        for (i, n) in tracks.iter().enumerate() {
            names[i][..n.len()].copy_from_slice(n.as_bytes());
            lens[i] = n.len() as u8;
        }
        widgets::dump_page("music", |strip, y0| {
            let view = MusicView {
                selected: 1,
                track_names: &names,
                track_lens: &lens,
                track_secs: &[161; FILE_LIST_PAGE_MAX],
                track_count: 4,
                now_playing: b"01 Overworld.wav",
                playing: true,
                shuffle: false,
                elapsed_s: 84,
                length_s: 182,
            };
            render_strip(strip, &mut cache, &view, y0, 32);
        });
    }
}
