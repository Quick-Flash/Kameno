/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::focus::Stop;
use crate::fonts::{LABEL, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

const SETTINGS: Rect = widgets::BACK;
const PHOTOS: Rect = Rect::new(764, 506, 220, 64);

#[derive(Clone, Copy)]
pub enum Action {
    Settings,
    Photos,
}

pub struct Model<'a> {
    pub panel_rate: &'a str,
    pub core_load: [&'a str; 2],
    pub sd: &'a str,
    pub wifi: &'a str,
    pub photo: &'a str,
}

pub fn hit(x: i32, y: i32) -> Option<Action> {
    [(SETTINGS, Action::Settings), (PHOTOS, Action::Photos)]
        .into_iter()
        .find_map(|(rect, action)| rect.contains(x, y).then_some(action))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "Status", "Kameno", false);
    for (i, (label, value)) in [
        ("Panel refresh", m.panel_rate),
        ("Core 0 load", m.core_load[0]),
        ("Core 1 load", m.core_load[1]),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 40 + i as i32 * 320;
        widgets::card(c, Rect::new(x, 124, 304, 124));
        c.text(&SMALL, x + 22, 160, theme::MUTED, label);
        c.text(&TITLE, x + 22, 216, theme::TEXT, value);
    }

    let card = Rect::new(40, 264, 944, 216);
    widgets::card(c, card);
    for (i, (label, value)) in [("SD card", m.sd), ("Wi-Fi", m.wifi), ("Photo", m.photo)]
        .into_iter()
        .enumerate()
    {
        let y = card.y + i as i32 * 72;
        c.text(&LABEL, 62, y + 44, theme::TEXT, label);
        c.text_fit(&SMALL, 216, y + 43, 742, theme::MUTED, value);
        if i < 2 {
            c.fill_rect(Rect::new(62, y + 71, 900, 1), theme::LINE);
        }
    }
    widgets::button(c, PHOTOS, "Photos", Kind::Primary, false);
    c.stops([PHOTOS, SETTINGS].into_iter().map(Stop::button));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot() {
        let mut pixels = [0; 1024 * 600];
        let model = Model {
            panel_rate: "60.00 Hz",
            core_load: ["18.5%", "7.4%"],
            sd: "SD: 15264 MiB, raw 18920 KiB/s, FAT mounted, 5 root entries",
            wifi: "Wi-Fi connected",
            photo: "Mountain sunset.jpg",
        };
        draw(&mut Canvas::new(&mut pixels, 1024, 600), &model);
        crate::snapshot::save("status", &pixels, 1024, 600);
        crate::focus::reach::all("status", |c| draw(c, &model));
        assert!(matches!(hit(60, 58), Some(Action::Settings)));
        assert!(matches!(hit(850, 540), Some(Action::Photos)));
        assert!(hit(512, 300).is_none());
    }
}
