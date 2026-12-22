/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Local time from Unix time, and the clock drawn over a photo.

use core::fmt::Write;

use crate::fonts::{HUGE, LABEL};
use crate::weather::Weather;
use crate::{Canvas, Font, Rect, rgb};

/// A time zone: its name, standard offset from UTC in minutes, and whether
/// it keeps US daylight saving time.
pub struct Zone {
    pub name: &'static str,
    offset: i32,
    dst: bool,
}

/// The zones to choose from; the settings keep the index, so add new ones
/// at the end.
pub const ZONES: [Zone; 8] = [
    Zone { name: "Hawaii", offset: -600, dst: false },
    Zone { name: "Alaska", offset: -540, dst: true },
    Zone { name: "Pacific", offset: -480, dst: true },
    Zone { name: "Arizona", offset: -420, dst: false },
    Zone { name: "Mountain", offset: -420, dst: true },
    Zone { name: "Central", offset: -360, dst: true },
    Zone { name: "Eastern", offset: -300, dst: true },
    Zone { name: "UTC", offset: 0, dst: false },
];

/// A local date and time, to the minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    /// 0 is Sunday.
    pub weekday: u8,
    /// 1 to 12.
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

const DAY: i64 = 24 * 60;

impl Time {
    /// The time in zone number `zone` at `unix` seconds.
    pub fn local(unix: i64, zone: usize) -> Self {
        let zone = ZONES.get(zone).unwrap_or(&ZONES[ZONES.len() - 1]);
        let standard = unix.div_euclid(60) + i64::from(zone.offset);
        // Daylight saving starts at 2:00 standard time and ends at 2:00
        // daylight time, which is 1:00 standard time.
        let summer = zone.dst && {
            let (year, _, _) = date(standard.div_euclid(DAY));
            let start = sunday(year, 3, 2) * DAY + 120;
            let end = sunday(year, 11, 1) * DAY + 60;
            (start..end).contains(&standard)
        };
        let minutes = standard + if summer { 60 } else { 0 };
        let days = minutes.div_euclid(DAY);
        let (_, month, day) = date(days);
        let minute = minutes.rem_euclid(DAY);
        Self {
            weekday: weekday(days),
            month,
            day,
            hour: (minute / 60) as u8,
            minute: (minute % 60) as u8,
        }
    }
}

/// 1970-01-01 was a Thursday.
fn weekday(days: i64) -> u8 {
    (days + 4).rem_euclid(7) as u8
}

/// The day number of the `n`th Sunday of a month.
fn sunday(year: i64, month: u8, n: i64) -> i64 {
    let first = days(year, month);
    first + (7 - i64::from(weekday(first))) % 7 + 7 * (n - 1)
}

/// Days from 1970-01-01 to the first of the month (Gregorian calendar; the
/// year is counted from March, so a leap day comes last).
fn days(year: i64, month: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let months = (i64::from(month) + 9) % 12;
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (153 * months + 2) / 5 - 719_468
}

/// Year, month and day of a day number.
fn date(day: i64) -> (i64, u8, u8) {
    // At most a year late, then stepped forward.
    let mut year = 1970 + day.div_euclid(366);
    while days(year + 1, 1) <= day {
        year += 1;
    }
    let month = (1..=12).rev().find(|&m| days(year, m) <= day).unwrap_or(1);
    (year, month, (day - days(year, month) + 1) as u8)
}

/// Short text built without allocating.
struct Line {
    buf: [u8; 32],
    len: usize,
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        self.buf.get_mut(self.len..end).ok_or(core::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn line(args: core::fmt::Arguments<'_>) -> Line {
    let mut line = Line { buf: [0; 32], len: 0 };
    let _ = line.write_fmt(args);
    line
}

impl Line {
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

fn time_line(t: Time) -> Line {
    let hour = if t.hour.is_multiple_of(12) { 12 } else { t.hour % 12 };
    line(format_args!("{}:{:02}", hour, t.minute))
}

fn date_line(t: Time) -> Line {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let day = DAYS.get(usize::from(t.weekday)).unwrap_or(&"");
    let month = MONTHS.get(usize::from(t.month).wrapping_sub(1)).unwrap_or(&"");
    line(format_args!("{}, {} {}", day, month, t.day))
}

/// Where the clock is on the screen: the lower left corner.
const AREA: Rect = Rect::new(28, 484, 580, 104);
const AREA_PX: usize = (AREA.w * AREA.h) as usize;

/// One pixel of the clock.
#[derive(Clone, Copy)]
struct Dot {
    /// Its place in `AREA`, row by row.
    at: u16,
    /// Grey added, 0 to 63.
    light: u8,
    /// How much of the photo stays, 0 to 63.
    keep: u8,
}

/// The clock and the weather ready to stamp on a photo. Drawing the text takes several
/// milliseconds, too long for each frame of a slide; stamping touches only
/// the pixels that change. Large: keep it off the stack.
pub struct Face {
    shown: (Option<Time>, Option<Weather>),
    dots: [Dot; AREA_PX],
    len: usize,
    scratch: [u16; AREA_PX],
}

impl Face {
    /// All zeros, so it can also be made in zeroed memory.
    pub const EMPTY: Self = Self { shown: (None, None), dots: [Dot { at: 0, light: 0, keep: 0 }; AREA_PX], len: 0, scratch: [0; AREA_PX] };

    /// Draw the time and date, and the weather beside them, over a photo.
    pub fn draw(&mut self, c: &mut Canvas<'_>, time: Option<Time>, weather: Option<Weather>) {
        if self.shown != (time, weather) {
            self.shown = (time, weather);
            self.prepare();
        }
        // The dots go row by row; pixel 0 of the row, and which way it runs.
        let step = if c.turned { -1 } else { 1 };
        let (mut row, mut row_at, mut start) = (0, 0, c.index(AREA.x, AREA.y) as isize);
        for dot in self.dots.get(..self.len).unwrap_or(&[]) {
            let at = i32::from(dot.at);
            while at - row_at >= AREA.w {
                row += 1;
                row_at += AREA.w;
                start = c.index(AREA.x, AREA.y + row) as isize;
            }
            let Some(p) = c.px.get_mut((start + step * (at - row_at) as isize) as usize) else { continue };
            let (light, keep) = (u32::from(dot.light), u32::from(dot.keep));
            *p = if keep == 0 {
                (light >> 1 << 11 | light << 5 | light >> 1) as u16
            } else {
                let old = u32::from(*p);
                let part = |shift: u32, max: u32| (((old >> shift) & max) * keep + light * max) / 63;
                (part(11, 31) << 11 | part(5, 63) << 5 | part(0, 31)) as u16
            };
        }
    }

    /// Over black the text shows the light it adds; over white, that and
    /// what it lets through.
    fn prepare(&mut self) {
        self.text(0);
        for (dot, &p) in self.dots.iter_mut().zip(&self.scratch) {
            dot.light = green(p);
        }
        self.text(u16::MAX);
        self.len = 0;
        for (at, &p) in self.scratch.iter().enumerate() {
            if p == u16::MAX && self.dots.get(at).is_some_and(|d| d.light == 0) {
                continue;
            }
            // Never ahead of `at`: the light still to be read stays.
            let light = self.dots.get(at).map_or(0, |d| d.light);
            if let Some(dot) = self.dots.get_mut(self.len) {
                *dot = Dot { at: at as u16, light, keep: green(p).saturating_sub(light) };
                self.len += 1;
            }
        }
    }

    fn text(&mut self, background: u16) {
        self.scratch.fill(background);
        let c = &mut Canvas::with_clip_stride(&mut self.scratch, 1024, 600, AREA.w as usize, AREA);
        texts(c, self.shown);
    }
}

fn texts(c: &mut Canvas<'_>, (time, weather): (Option<Time>, Option<Weather>)) {
    let mut x = 32;
    if let Some(t) = time {
        let (time, date) = (time_line(t), date_line(t));
        shadowed(c, &HUGE, x, 536, time.as_str());
        shadowed(c, &LABEL, x + 2, 574, date.as_str());
        x += HUGE.width(time.as_str()).max(LABEL.width(date.as_str()) + 2) + 36;
    }
    if let Some(w) = weather {
        let now = line(format_args!("{}", w.now));
        shadowed(c, &HUGE, x, 536, now.as_str());
        // The degree sign, which the fonts lack.
        let (cx, cy) = (x + HUGE.width(now.as_str()) + 10, 500);
        c.ring(cx + 2, cy + 2, 8, 4, rgb(0, 0, 0));
        c.ring(cx, cy, 8, 4, rgb(255, 255, 255));
        let sky = line(format_args!("{}  {} / {}", w.words(), w.high, w.low));
        shadowed(c, &LABEL, x + 2, 574, sky.as_str());
    }
}

fn green(p: u16) -> u8 {
    ((p >> 5) & 63) as u8
}

/// White text with a dark edge, readable on any photo.
fn shadowed(c: &mut Canvas<'_>, font: &Font, x: i32, y: i32, text: &str) {
    for (dx, dy) in [(-1, 0), (0, -1), (2, 2)] {
        c.text(font, x + dx, y + dy, rgb(0, 0, 0), text);
    }
    c.text(font, x, y, rgb(255, 255, 255), text);
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::weather::SAMPLE;

    const MOUNTAIN: usize = 4;

    fn at(unix: i64, zone: usize) -> (u8, u8, u8, u8, u8) {
        let t = Time::local(unix, zone);
        (t.weekday, t.month, t.day, t.hour, t.minute)
    }

    #[test]
    fn dates() {
        const UTC: usize = 7;
        assert_eq!(at(0, UTC), (4, 1, 1, 0, 0));
        assert_eq!(at(951_782_400, UTC), (2, 2, 29, 0, 0)); // 2000-02-29
        assert_eq!(at(1_798_761_599, UTC), (4, 12, 31, 23, 59)); // 2026-12-31
        assert_eq!(at(1_798_761_600, UTC), (5, 1, 1, 0, 0)); // 2027-01-01
        assert_eq!(ZONES[MOUNTAIN].name, "Mountain");
        assert_eq!(ZONES[UTC].name, "UTC");
    }

    /// Every day number up to 2100 gives the day after the one before.
    #[test]
    fn calendar_is_continuous() {
        let mut last = date(0);
        for day in 1..47_482 {
            let (y, m, d) = date(day);
            let next = if d > 1 { (last.0, last.1, last.2 + 1) } else if m > 1 { (last.0, last.1 + 1, 1) } else { (last.0 + 1, 1, 1) };
            assert_eq!((y, m, d), next);
            last = (y, m, d);
        }
    }

    #[test]
    fn daylight_saving() {
        // 2026: March 8 and November 1, in Mountain time.
        assert_eq!(at(1_772_960_399, MOUNTAIN), (0, 3, 8, 1, 59));
        assert_eq!(at(1_772_960_400, MOUNTAIN), (0, 3, 8, 3, 0));
        assert_eq!(at(1_793_519_999, MOUNTAIN), (0, 11, 1, 1, 59));
        assert_eq!(at(1_793_520_000, MOUNTAIN), (0, 11, 1, 1, 0));
        // Arizona stays on standard time.
        assert_eq!(at(1_772_960_400, 3), (0, 3, 8, 2, 0));
    }

    #[test]
    fn text() {
        let t = Time { weekday: 1, month: 12, day: 21, hour: 0, minute: 5 };
        assert_eq!(time_line(t).as_str(), "12:05");
        assert_eq!(time_line(Time { hour: 13, ..t }).as_str(), "1:05");
        assert_eq!(date_line(t).as_str(), "Mon, Dec 21");
    }

    #[test]
    fn snapshot() {
        // Over dark, light and busy.
        let mut px = std::vec![0u16; 1024 * 600];
        for (i, p) in px.iter_mut().enumerate() {
            let (x, y) = (i % 1024, i / 1024);
            *p = if x < 90 { rgb(250, 250, 250) } else if x < 150 { rgb(20, 40, 30) } else if (x / 6 + y / 6) % 2 == 0 { rgb(200, 180, 90) } else { rgb(60, 110, 170) };
        }
        let photo = px.clone();
        let mut face = std::boxed::Box::new(Face::EMPTY);
        let t = Time { weekday: 3, month: 11, day: 28, hour: 22, minute: 48 };
        // The second time replaces the first.
        face.draw(&mut Canvas::new(&mut std::vec![0; 1024 * 600], 1024, 600), Some(Time { minute: 8, ..t }), None);
        face.draw(&mut Canvas::new(&mut px, 1024, 600), Some(t), Some(SAMPLE));

        // As the text drawn straight on the photo, but for rounding.
        let mut direct = photo.clone();
        let c = &mut Canvas::new(&mut direct, 1024, 600);
        texts(c, (Some(t), Some(SAMPLE)));
        for (a, b) in px.iter().zip(&direct) {
            let (a, b) = (crate::expand(*a), crate::expand(*b));
            assert!(a.0.abs_diff(b.0) <= 25 && a.1.abs_diff(b.1) <= 25 && a.2.abs_diff(b.2) <= 25, "{a:?} {b:?}");
        }
        assert!(px != photo);
        // Turned, the same picture from the other end.
        let mut turned: std::vec::Vec<u16> = photo.iter().rev().copied().collect();
        face.draw(&mut Canvas::new(&mut turned, 1024, 600).turned(), Some(t), Some(SAMPLE));
        assert!(turned.iter().rev().eq(&px));
        crate::snapshot::save("clock", &px, 1024, 600);
    }
}
