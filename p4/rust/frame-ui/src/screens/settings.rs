/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings: brightness, volume, photo time, start screen, GBA picture
//! size, the clock, the weather; and the ways to the app's, Wi-Fi's,
//! controller's and status screens.

use crate::clock::ZONES;
use crate::focus::Stop;
use crate::fonts::LABEL;
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

/// What the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model<'a> {
    pub brightness: u8,
    pub volume: u8,
    pub slide_seconds: u16,
    pub start_in_photos: bool,
    /// GBA picture between the controls (smaller) instead of under them.
    pub gba_fit: bool,
    /// The time and date over the photos.
    pub clock: bool,
    /// The time zone, in `clock::ZONES`.
    pub zone: u8,
    /// The weather over the photos.
    pub weather_on: bool,
    /// Its place, or why there is none.
    pub weather: &'a str,
    /// The control under the finger.
    pub pressed: Option<Target>,
}

/// Something on the screen a tap can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Brightness,
    Volume,
    SlideLess,
    SlideMore,
    StartPhotos,
    StartStatus,
    GbaLarge,
    GbaFit,
    ClockOff,
    ClockOn,
    ZoneBack,
    ZoneNext,
    WeatherOff,
    WeatherOn,
    /// Choose the place.
    Place,
    App,
    Wifi,
    Controller,
    Status,
    /// The back button.
    Done,
}

/// What a tap asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Percent.
    Brightness(u8),
    Volume(u8),
    /// One step shorter (false) or longer (true).
    SlideStep(bool),
    StartInPhotos(bool),
    GbaFit(bool),
    Clock(bool),
    Zone(u8),
    Weather(bool),
    /// Choose the weather's place.
    Place,
    App,
    Wifi,
    Controller,
    Status,
    /// Back to Home.
    Done,
}

const CARD: Rect = Rect::new(40, 116, 944, 462);
const ROW_H: i32 = 57;

fn row(i: i32) -> Rect {
    Rect::new(CARD.x, CARD.y + i * ROW_H, CARD.w, ROW_H)
}

fn slider_area(i: i32) -> Rect {
    let c = widgets::setting_control(row(i), 420);
    Rect::new(c.x, c.y, c.w - 90, c.h)
}

fn target_rect(t: Target) -> Rect {
    match t {
        Target::Brightness => slider_area(0),
        Target::Volume => slider_area(1),
        Target::SlideLess => {
            let c = widgets::setting_control(row(2), 300);
            Rect::new(c.x, c.y, 76, c.h)
        }
        Target::SlideMore => {
            let c = widgets::setting_control(row(2), 300);
            Rect::new(c.right() - 76, c.y, 76, c.h)
        }
        Target::StartPhotos => widgets::segment(widgets::setting_control(row(3), 340), 2, 0),
        Target::StartStatus => widgets::segment(widgets::setting_control(row(3), 340), 2, 1),
        Target::GbaLarge => widgets::segment(widgets::setting_control(row(4), 340), 2, 0),
        Target::GbaFit => widgets::segment(widgets::setting_control(row(4), 340), 2, 1),
        Target::ClockOff => widgets::segment(widgets::setting_control(row(5), 340), 2, 0),
        Target::ClockOn => widgets::segment(widgets::setting_control(row(5), 340), 2, 1),
        Target::ZoneBack => {
            let c = widgets::setting_control(row(6), 340);
            Rect::new(c.x, c.y, 76, c.h)
        }
        Target::ZoneNext => {
            let c = widgets::setting_control(row(6), 340);
            Rect::new(c.right() - 76, c.y, 76, c.h)
        }
        Target::WeatherOff => widgets::segment(widgets::setting_control(row(7), 340), 2, 0),
        Target::WeatherOn => widgets::segment(widgets::setting_control(row(7), 340), 2, 1),
        Target::Place => {
            let c = widgets::setting_control(row(7), 340);
            Rect::new(c.x - 146, c.y, 130, c.h)
        }
        Target::Status => Rect::new(844, 30, 140, 56),
        Target::Controller => Rect::new(660, 30, 172, 56),
        Target::Wifi => Rect::new(536, 30, 112, 56),
        Target::App => Rect::new(430, 30, 94, 56),
        Target::Done => widgets::BACK,
    }
}

const TARGETS: [Target; 20] = [
    Target::Brightness,
    Target::Volume,
    Target::SlideLess,
    Target::SlideMore,
    Target::StartPhotos,
    Target::StartStatus,
    Target::GbaLarge,
    Target::GbaFit,
    Target::ClockOff,
    Target::ClockOn,
    Target::ZoneBack,
    Target::ZoneNext,
    Target::WeatherOff,
    Target::WeatherOn,
    Target::Place,
    Target::App,
    Target::Wifi,
    Target::Controller,
    Target::Status,
    Target::Done,
];

/// Slide time steps: 2 s to an hour.
pub const SLIDE_STEPS: [u16; 9] = [2, 4, 8, 15, 30, 60, 300, 900, 3600];

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "Settings", "Saved as you change them", m.pressed == Some(Target::Done));
    widgets::card(c, CARD);
    for i in 1..8 {
        c.fill_rect(Rect::new(CARD.x + 24, row(i).y, CARD.w - 48, 1), theme::LINE);
    }
    let mut buf = [0u8; 16];

    widgets::setting_label(c, row(0), "Brightness", "");
    widgets::slider(c, slider_area(0), f32::from(m.brightness) / 100.0);
    let s = percent(&mut buf, m.brightness);
    c.text(&LABEL, slider_area(0).right() + 34, row(0).y + 38, theme::TEXT, s);

    widgets::setting_label(c, row(1), "Volume", "");
    widgets::slider(c, slider_area(1), f32::from(m.volume) / 100.0);
    let s = if m.volume == 0 { "Off" } else { percent(&mut buf, m.volume) };
    c.text(&LABEL, slider_area(1).right() + 34, row(1).y + 38, theme::TEXT, s);

    widgets::setting_label(c, row(2), "Each photo for", "Slideshow time");
    let step = widgets::setting_control(row(2), 300);
    for t in [Target::SlideLess, Target::SlideMore] {
        let r = target_rect(t);
        c.round_rect(r, 18, if m.pressed == Some(t) { theme::ACCENT } else { theme::CARD_HI }, 255);
        c.text_centered(&LABEL, r, theme::TEXT, if t == Target::SlideLess { "-" } else { "+" });
    }
    c.text_centered(&LABEL, Rect::new(step.x + 76, step.y, step.w - 152, step.h), theme::TEXT, duration(&mut buf, m.slide_seconds));

    widgets::setting_label(c, row(3), "Start in", "And go back to when unused");
    widgets::segments(c, widgets::setting_control(row(3), 340), &["Photos", "Status"], if m.start_in_photos { 0 } else { 1 });

    widgets::setting_label(c, row(4), "GBA picture", "Under the controls, or between");
    widgets::segments(c, widgets::setting_control(row(4), 340), &["Large", "Fit"], if m.gba_fit { 1 } else { 0 });

    widgets::setting_label(c, row(5), "Clock on photos", "Set over the home Wi-Fi");
    widgets::segments(c, widgets::setting_control(row(5), 340), &["Off", "On"], if m.clock { 1 } else { 0 });

    widgets::setting_label(c, row(6), "Time zone", "");
    let zone = widgets::setting_control(row(6), 340);
    for t in [Target::ZoneBack, Target::ZoneNext] {
        let r = target_rect(t);
        c.round_rect(r, 18, if m.pressed == Some(t) { theme::ACCENT } else { theme::CARD_HI }, 255);
        c.text_centered(&LABEL, r, theme::TEXT, if t == Target::ZoneBack { "<" } else { ">" });
    }
    let name = ZONES.get(usize::from(m.zone)).map_or("", |z| z.name);
    c.text_centered(&LABEL, Rect::new(zone.x + 76, zone.y, zone.w - 152, zone.h), theme::TEXT, name);

    widgets::setting_label(c, row(7), "Weather on photos", m.weather);
    widgets::button(c, target_rect(Target::Place), "Place", Kind::Normal, m.pressed == Some(Target::Place));
    widgets::segments(c, widgets::setting_control(row(7), 340), &["Off", "On"], if m.weather_on { 1 } else { 0 });

    widgets::button(c, target_rect(Target::App), "App", Kind::Quiet, m.pressed == Some(Target::App));
    widgets::button(c, target_rect(Target::Wifi), "Wi-Fi", Kind::Quiet, m.pressed == Some(Target::Wifi));
    widgets::button(c, target_rect(Target::Controller), "Controller", Kind::Quiet, m.pressed == Some(Target::Controller));
    widgets::button(c, target_rect(Target::Status), "Status", Kind::Quiet, m.pressed == Some(Target::Status));
    c.stops(TARGETS.into_iter().map(|t| match t {
        Target::Brightness => Stop::slider(target_rect(t), m.brightness),
        Target::Volume => Stop::slider(target_rect(t), m.volume),
        _ => Stop::button(target_rect(t)),
    }));
}

/// The control at (x, y).
pub fn target(x: i32, y: i32) -> Option<Target> {
    TARGETS.into_iter().find(|&t| {
        let r = target_rect(t);
        // Easier to hit with the whole height of the row; sliders also
        // with some slack at the ends.
        let r = match t {
            Target::Status | Target::Controller | Target::Wifi | Target::App | Target::Done => r,
            Target::Brightness | Target::Volume => Rect::new(r.x - 20, r.y - 5, r.w + 40, r.h + 10),
            _ => Rect::new(r.x, r.y - 5, r.w, r.h + 10),
        };
        r.contains(x, y)
    })
}

/// What a tap (or a drag along a slider) at (x, y) does.
pub fn hit(m: &Model<'_>, x: i32, y: i32) -> Option<Action> {
    Some(match target(x, y)? {
        Target::Brightness => slider_action(Target::Brightness, x)?,
        Target::Volume => slider_action(Target::Volume, x)?,
        Target::SlideLess => Action::SlideStep(false),
        Target::SlideMore => Action::SlideStep(true),
        Target::StartPhotos => Action::StartInPhotos(true),
        Target::StartStatus => Action::StartInPhotos(false),
        Target::GbaLarge => Action::GbaFit(false),
        Target::GbaFit => Action::GbaFit(true),
        Target::ClockOff => Action::Clock(false),
        Target::ClockOn => Action::Clock(true),
        Target::ZoneBack => Action::Zone(((usize::from(m.zone) + ZONES.len() - 1) % ZONES.len()) as u8),
        Target::ZoneNext => Action::Zone(((usize::from(m.zone) + 1) % ZONES.len()) as u8),
        Target::WeatherOff => Action::Weather(false),
        Target::WeatherOn => Action::Weather(true),
        Target::Place => Action::Place,
        Target::App => Action::App,
        Target::Wifi => Action::Wifi,
        Target::Controller => Action::Controller,
        Target::Status => Action::Status,
        Target::Done => Action::Done,
    })
    .filter(|a| !matches!(a, Action::StartInPhotos(p) if *p == m.start_in_photos))
    .filter(|a| !matches!(a, Action::GbaFit(f) if *f == m.gba_fit))
    .filter(|a| !matches!(a, Action::Clock(on) if *on == m.clock))
    .filter(|a| !matches!(a, Action::Weather(on) if *on == m.weather_on))
}

/// A captured slider continues to track horizontally outside its hit area.
pub fn slider_action(target: Target, x: i32) -> Option<Action> {
    let percent = (widgets::slider_value(target_rect(target), x) * 100.0 + 0.5) as u8;
    match target {
        Target::Brightness => Some(Action::Brightness(percent.max(5))),
        Target::Volume => Some(Action::Volume(percent)),
        _ => None,
    }
}

/// The next slide time from `current`.
pub fn slide_step(current: u16, longer: bool) -> u16 {
    let i = SLIDE_STEPS.iter().position(|&s| s >= current).unwrap_or(SLIDE_STEPS.len() - 1);
    let i = if longer { (i + 1).min(SLIDE_STEPS.len() - 1) } else { i.saturating_sub(1) };
    SLIDE_STEPS.get(i).copied().unwrap_or(current)
}

fn percent(buf: &mut [u8; 16], v: u8) -> &str {
    let mut n = write_num(buf, u32::from(v), 0);
    if let Some(slot) = buf.get_mut(n) {
        *slot = b'%';
        n += 1;
    }
    core::str::from_utf8(buf.get(..n).unwrap_or(&[])).unwrap_or("")
}

fn duration(buf: &mut [u8; 16], s: u16) -> &str {
    let (v, unit): (u32, &[u8]) = if s >= 3600 { (u32::from(s) / 3600, b" h") } else if s >= 60 { (u32::from(s) / 60, b" min") } else { (u32::from(s), b" s") };
    let mut n = write_num(buf, v, 0);
    for &b in unit {
        if let Some(slot) = buf.get_mut(n) {
            *slot = b;
            n += 1;
        }
    }
    core::str::from_utf8(buf.get(..n).unwrap_or(&[])).unwrap_or("")
}

/// Decimal digits of `v` at `buf[at..]`; returns the end.
pub(crate) fn write_num(buf: &mut [u8], mut v: u32, at: usize) -> usize {
    let mut digits = [0u8; 10];
    let mut n = 0;
    loop {
        if let Some(d) = digits.get_mut(n) {
            *d = b'0' + (v % 10) as u8;
        }
        n += 1;
        v /= 10;
        if v == 0 || n == digits.len() {
            break;
        }
    }
    let mut end = at;
    for i in (0..n).rev() {
        if let (Some(slot), Some(&d)) = (buf.get_mut(end), digits.get(i)) {
            *slot = d;
            end += 1;
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model<'static> {
        Model { brightness: 70, volume: 25, slide_seconds: 8, start_in_photos: true, gba_fit: false, clock: true, zone: 4, weather_on: true, weather: "Denver, Colorado", pressed: Some(Target::Done) }
    }

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), &model());
        crate::snapshot::save("settings", &px, 1024, 600);
        crate::focus::reach::all("settings", |c| draw(c, &model()));
    }

    #[test]
    fn taps() {
        let m = model();
        let b = target_rect(Target::Brightness);
        assert_eq!(hit(&m, b.x, b.y + b.h / 2), Some(Action::Brightness(5)));
        assert_eq!(hit(&m, b.right(), b.y + b.h / 2), Some(Action::Brightness(100)));
        let (x, y) = target_rect(Target::Done).center();
        assert_eq!(hit(&m, x, y), Some(Action::Done));
        let (x, y) = target_rect(Target::StartStatus).center();
        assert_eq!(hit(&m, x, y), Some(Action::StartInPhotos(false)));
        let (x, y) = target_rect(Target::StartPhotos).center();
        assert_eq!(hit(&m, x, y), None, "already selected");
        let (x, y) = target_rect(Target::GbaFit).center();
        assert_eq!(hit(&m, x, y), Some(Action::GbaFit(true)));
        let (x, y) = target_rect(Target::ZoneNext).center();
        assert_eq!(hit(&m, x, y), Some(Action::Zone(5)));
        assert_eq!(hit(&Model { zone: 7, ..m }, x, y), Some(Action::Zone(0)));
        let (x, y) = target_rect(Target::ZoneBack).center();
        assert_eq!(hit(&Model { zone: 0, ..m }, x, y), Some(Action::Zone(7)));
        let (x, y) = target_rect(Target::ClockOff).center();
        assert_eq!(hit(&m, x, y), Some(Action::Clock(false)));
        let (x, y) = target_rect(Target::WeatherOff).center();
        assert_eq!(hit(&m, x, y), Some(Action::Weather(false)));
        let (x, y) = target_rect(Target::WeatherOn).center();
        assert_eq!(hit(&m, x, y), None, "already on");
        let (x, y) = target_rect(Target::Place).center();
        assert_eq!(hit(&m, x, y), Some(Action::Place));
        let (x, y) = target_rect(Target::App).center();
        assert_eq!(hit(&m, x, y), Some(Action::App));
        assert_eq!(slide_step(8, true), 15);
        assert_eq!(slide_step(2, false), 2);
    }
}
