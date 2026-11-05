/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A console's ROMs as tiles like the games page. The SD card sends 32 at
//! a time; moving past either end loads the next or previous 32. Back is
//! the header.

use heapless::String;
use supren_no_panic::no_panic;
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN};

use crate::ui::ListFolder;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::widgets::{self, Window};
use crate::ui::pages::{common, games};
use crate::ui::text;
use crate::ui::text::PutText as _;
use crate::ui::theme::theme;

/// Where a listing stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListStatus {
    Loading,
    Ready,
    Failed,
}

/// One page of a console's ROMs: up to 32, from ROM `start` of `total`.
pub struct RomPage<'a> {
    pub folder: ListFolder,
    pub names: &'a [[u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX],
    pub lens: &'a [u8; FILE_LIST_PAGE_MAX],
    pub count: usize,
    pub start: u16,
    pub total: u16,
    pub status: ListStatus,
}

/// Where a focus move lands: a tile or Back (`count`), or the next or
/// previous page of the folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Focus(usize),
    NextPage,
    PreviousPage,
}

impl RomPage<'_> {
    #[no_panic]
    fn more_after(&self) -> bool {
        usize::from(self.start) + self.count < usize::from(self.total)
    }

    /// Down: the tile below, the next page past the last row, then Back.
    #[no_panic]
    pub fn below(&self, i: usize) -> Move {
        if i >= self.count {
            Move::Focus(0)
        } else if i + 2 < self.count {
            Move::Focus(i + 2)
        } else if i / 2 < (self.count - 1) / 2 {
            // The row below exists but is short: its only tile.
            Move::Focus(self.count - 1)
        } else if self.more_after() {
            Move::NextPage
        } else {
            Move::Focus(self.count)
        }
    }

    /// Up: the tile above, the previous page past the first row, then Back.
    #[no_panic]
    pub fn above(&self, i: usize) -> Move {
        if i >= self.count {
            Move::Focus((self.count.saturating_sub(1)) / 2 * 2)
        } else if i >= 2 {
            Move::Focus(i - 2)
        } else if self.start > 0 {
            Move::PreviousPage
        } else {
            Move::Focus(self.count)
        }
    }

    #[no_panic]
    pub fn left(&self, i: usize) -> Option<usize> {
        (i < self.count && i % 2 == 1).then(|| i - 1)
    }

    #[no_panic]
    pub fn right(&self, i: usize) -> Option<usize> {
        (i.is_multiple_of(2) && i + 1 < self.count).then_some(i + 1)
    }

    /// File name of ROM `k`.
    #[no_panic]
    pub fn name(&self, k: usize) -> &[u8] {
        match (self.names.get(k), self.lens.get(k)) {
            (Some(name), Some(&len)) => text::prefix(name, usize::from(len)),
            _ => &[],
        }
    }
}

const GRID_Y: i32 = 36;
/// Tile rows that fit above the footer.
const ROWS_SHOWN: usize = ((302 - GRID_Y + 3) / games::TILE_STEP) as usize;

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    page: &RomPage<'_>,
    selected: usize,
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
    let title = match page.folder {
        ListFolder::GameBoy => "Game Boy",
        _ => "NES",
    };
    widgets::list_header(display, glyph_cache, win, title, selected >= page.count);
    let mut count: String<12> = String::new();
    if page.status == ListStatus::Ready {
        count.put_u32(u32::from(page.total)).put(" ROMs");
    }
    widgets::text_right(
        display,
        glyph_cache,
        win,
        widgets::Font::Small,
        223,
        14,
        &count,
        t.muted,
    );

    let folder = match page.folder {
        ListFolder::GameBoy => "/GB on the SD card",
        _ => "/NES on the SD card",
    };
    let notice = match page.status {
        ListStatus::Loading => Some("Reading the SD card..."),
        ListStatus::Failed => Some("No ROM folder on the SD card"),
        ListStatus::Ready if page.count == 0 => Some("No ROMs in the folder"),
        ListStatus::Ready => None,
    };
    if let Some(notice) = notice {
        widgets::card(display, win, 9, widgets::LIST_Y, 222, 26);
        widgets::text(
            display,
            glyph_cache,
            win,
            widgets::Font::Body,
            17,
            widgets::LIST_Y + 5,
            notice,
            t.muted,
        );
        widgets::footer(display, glyph_cache, win, folder, "");
        return;
    }

    // Two to a row like the games page, scrolling with the focus.
    let rows = page.count.div_ceil(2);
    let first_row = if selected < page.count {
        (selected / 2)
            .saturating_sub(ROWS_SHOWN / 2)
            .min(rows.saturating_sub(ROWS_SHOWN))
    } else {
        0
    };
    for k in first_row * 2..((first_row + ROWS_SHOWN) * 2).min(page.count) {
        let x = 9 + (k % 2) as i32 * 112;
        let y = GRID_Y + (k / 2 - first_row) as i32 * games::TILE_STEP;
        if y >= window_y0 + window_height || y + games::TILE_H <= window_y0 {
            continue;
        }
        let mut name: String<40> = String::new();
        push_title(&mut name, page.name(k), 40, false);
        games::tile(display, glyph_cache, win, x, y, &name, k == selected);
    }
    // Which ROMs of the folder are on screen.
    let start = u32::from(page.start);
    let mut range: String<24> = String::new();
    range
        .put_u32(start + first_row as u32 * 2 + 1)
        .put("-")
        .put_u32(start + ((first_row + ROWS_SHOWN) * 2).min(page.count) as u32)
        .put(" of ")
        .put_u32(u32::from(page.total));
    widgets::footer(display, glyph_cache, win, &range, "Center: play");
}

/// The ROM's name without its extension, clipped to `max` characters.
#[no_panic]
fn push_title(out: &mut String<40>, name: &[u8], max: usize, scroll: bool) {
    let stem = match name.iter().rposition(|&b| b == b'.') {
        Some(dot) => name.get(..dot).unwrap_or(name),
        None => name,
    };
    let Ok(stem) = core::str::from_utf8(stem) else {
        return;
    };
    if scroll {
        let _ = out.push_str(widgets::scroll_text(stem, max));
        return;
    }
    if stem.chars().count() <= max {
        let _ = out.push_str(stem);
        return;
    }
    for ch in stem.chars().take(max.saturating_sub(3)) {
        let _ = out.push(ch);
    }
    let _ = out.push_str("...");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_pages_through_the_folder() {
        let names = [[0u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX];
        let lens = [0u8; FILE_LIST_PAGE_MAX];
        let page = RomPage {
            folder: ListFolder::Nes,
            names: &names,
            lens: &lens,
            count: 5,
            start: 32,
            total: 40,
            status: ListStatus::Ready,
        };
        assert_eq!(page.above(1), Move::PreviousPage);
        assert_eq!(page.above(3), Move::Focus(1));
        assert_eq!(page.below(3), Move::Focus(4));
        assert_eq!(page.below(4), Move::NextPage);
        assert_eq!(page.right(4), None);
        assert_eq!(page.left(3), Some(2));
        assert_eq!(page.above(5), Move::Focus(4));
        let last = RomPage {
            start: 0,
            total: 5,
            ..page
        };
        assert_eq!(last.below(4), Move::Focus(5));
        assert_eq!(last.above(0), Move::Focus(5));
    }

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_roms -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_roms() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let mut names = [[0u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX];
        let mut lens = [0u8; FILE_LIST_PAGE_MAX];
        for (i, n) in [
            "Super Mario Bros.nes",
            "The Legend of Zelda.nes",
            "Metroid.nes",
            "Mega Man 2.nes",
        ]
        .iter()
        .enumerate()
        {
            names[i][..n.len()].copy_from_slice(n.as_bytes());
            lens[i] = n.len() as u8;
        }
        let page = RomPage {
            folder: ListFolder::Nes,
            names: &names,
            lens: &lens,
            count: 4,
            start: 0,
            total: 4,
            status: ListStatus::Ready,
        };
        widgets::dump_page("roms", |strip, y0| {
            render_strip(strip, &mut cache, &page, 1, y0, 32);
        });
    }
}
