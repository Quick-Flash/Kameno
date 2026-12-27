/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Local time from Unix time, and the clock drawn over a photo.

use core::fmt::Write;
use core::ops::Range;

use crate::fonts::{CLOCK as CLOCK_FONT, DATE};
use crate::weather::Weather;
use crate::{Canvas, Color, Rect, rgb};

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

/// What the clock's corner shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Time(Time),
    /// Why there is no time.
    NoTime(NoTime),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTime {
    Joining,
    NoWifi,
    NoAnswer,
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
pub struct Line {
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
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

/// The hour on a 12-hour clock.
fn twelve(hour: u8) -> u8 {
    if hour.is_multiple_of(12) { 12 } else { hour % 12 }
}

/// `7:42`
pub fn time_line(t: Time) -> Line {
    line(format_args!("{}:{:02}", twelve(t.hour), t.minute))
}

/// `Thu, Dec 24`
pub fn date_line(t: Time) -> Line {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let day = DAYS.get(usize::from(t.weekday)).unwrap_or(&"");
    let month = MONTHS.get(usize::from(t.month).wrapping_sub(1)).unwrap_or(&"");
    line(format_args!("{}, {} {}", day, month, t.day))
}

/// The parts a `Face` is drawn in, each well under a millisecond.
pub const STEPS: usize = 8;

/// `Face` draws only below this row.
pub const TOP: i32 = 464;
/// The clock's corner, lower left, and the weather's, lower right.
const CLOCK: Rect = Rect::new(20, 468, 300, 124);
const WEATHER: Rect = Rect::new(604, 468, 408, 124);
const _: () = assert!(CLOCK.y >= TOP && WEATHER.y >= TOP);
/// Room for the larger of the two.
const AREA_PX: usize = (WEATHER.w * WEATHER.h) as usize;

/// One pixel of a stamp, or a run of them in one solid colour (much less
/// to read from slow memory).
#[derive(Clone, Copy)]
struct Dot {
    /// Its place in the area, row by row.
    at: u16,
    /// Added to what is kept of the photo.
    color: Color,
    /// How much of the photo stays, 0 to 32.
    keep: u8,
    /// Pixels, to the right.
    run: u8,
}

/// A small picture ready to stamp on a photo. Drawing text and shapes takes
/// milliseconds, too long for each frame of a slide; stamping touches only
/// the pixels that change.
struct Stamp {
    dots: [Dot; AREA_PX],
    len: usize,
}

impl Stamp {
    const EMPTY: Self = Self { dots: [Dot { at: 0, color: 0, keep: 0, run: 0 }; AREA_PX], len: 0 };

    /// One of `STEPS` parts of the stamp.
    fn stamp(&self, c: &mut Canvas<'_>, area: Rect, step: usize) {
        let part = self.len.div_ceil(STEPS).max(1);
        let Some(dots) = self.dots.get(..self.len).and_then(|dots| dots.chunks(part).nth(step)) else { return };
        let Some(first) = dots.first() else { return };
        // The dots go row by row; pixel 0 of the row, and which way it runs.
        let step = if c.turned { -1 } else { 1 };
        let mut row = i32::from(first.at) / area.w;
        let mut row_at = row * area.w;
        let mut start = c.index(area.x, area.y + row) as isize;
        for dot in dots {
            let at = i32::from(dot.at);
            while at - row_at >= area.w {
                row += 1;
                row_at += area.w;
                start = c.index(area.x, area.y + row) as isize;
            }
            let i = start + step * (at - row_at) as isize;
            if dot.keep == 0 {
                let more = isize::from(dot.run) - 1;
                let first = if c.turned { i - more } else { i } as usize;
                if let Some(run) = c.px.get_mut(first..first + usize::from(dot.run)) {
                    run.fill(dot.color);
                }
            } else if let Some(p) = c.px.get_mut(i as usize) {
                // The three channels spread apart, scaled in one go.
                const CHANNELS: u32 = 0x07E0_F81F;
                let old = (u32::from(*p) | u32::from(*p) << 16) & CHANNELS;
                let kept = ((old * u32::from(dot.keep)) >> 5) & CHANNELS;
                *p = (kept | kept >> 16) as u16 + dot.color;
            }
        }
    }

    /// Add rows `rows` of what `work` holds.
    fn take(&mut self, work: &Work, area: Rect, rows: Range<usize>) {
        let width = area.w as usize;
        for at in rows.start * width..rows.end * width {
            let color = work.over_black.get(at).copied().unwrap_or(0);
            let clear = u32::from(green(work.over_white.get(at).copied().unwrap_or(0)).saturating_sub(green(color)));
            // The shadow falls a little lower.
            let shadow = at.checked_sub(2 * width).and_then(|i| work.shadow[0].get(i)).map_or(0, |&s| (u32::from(s) * 2).min(255));
            let mut keep = (clear * (255 - shadow * 5 / 8) * 32 / (63 * 255)) as u8;
            // Over white, rounding must not carry into the next channel.
            while keep > 0 && overflows(color, keep) {
                keep -= 1;
            }
            if keep >= 31 && color == 0 {
                continue;
            }
            if let Some(last) = self.len.checked_sub(1).and_then(|i| self.dots.get_mut(i))
                && (keep, last.keep, last.color) == (0, 0, color)
                && usize::from(last.at) + usize::from(last.run) == at
                && !at.is_multiple_of(width)
                && last.run < u8::MAX
            {
                last.run += 1;
            } else if let Some(dot) = self.dots.get_mut(self.len) {
                *dot = Dot { at: at as u16, color, keep, run: 1 };
                self.len += 1;
            }
        }
    }
}

/// What a stamp is made from: a picture drawn over black shows the light it
/// adds; over white, that and what it lets through.
struct Work {
    over_black: [Color; AREA_PX],
    over_white: [Color; AREA_PX],
    /// How dark the shadow is, 0 to 255, and room to blur it.
    shadow: [[u8; AREA_PX]; 2],
}

impl Work {
    const EMPTY: Self = Self { over_black: [0; AREA_PX], over_white: [0; AREA_PX], shadow: [[0; AREA_PX]; 2] };
}

/// What is done to all rows before the next: drawn twice, blurred four
/// times, taken.
const PASSES: usize = 7;
/// Rows done at a time: well under a millisecond or two.
const ROWS: usize = 16;

/// Average rows `rows` over 7 pixels along the row.
fn blur_across(from: &[u8; AREA_PX], to: &mut [u8; AREA_PX], width: usize, rows: Range<usize>) {
    let at = |i: usize| from.get(i).map_or(0, |&v| u32::from(v));
    let start = rows.start * width;
    // The window before the first pixel's: it is moved on first.
    let mut sum: u32 = (0..6).map(|k| (start + k).checked_sub(3).map_or(0, at)).sum();
    for (i, to) in to.iter_mut().enumerate().take(rows.end * width).skip(start) {
        sum += at(i + 3);
        *to = (sum / 7) as u8;
        sum -= i.checked_sub(3).map_or(0, at);
    }
}

/// And over 7 pixels down.
fn blur_down(from: &[u8; AREA_PX], to: &mut [u8; AREA_PX], width: usize, rows: Range<usize>) {
    let row = |y: usize| from.get(y * width..(y + 1) * width).unwrap_or(&[]);
    let mut sums = [0u16; WEATHER.w as usize];
    for y in rows.start.saturating_sub(3)..rows.start + 3 {
        for (sum, &v) in sums.iter_mut().zip(row(y)) {
            *sum += u16::from(v);
        }
    }
    for y in rows {
        for (sum, &v) in sums.iter_mut().zip(row(y + 3)) {
            *sum += u16::from(v);
        }
        for (to, &sum) in to.iter_mut().skip(y * width).zip(sums.iter().take(width)) {
            *to = (sum / 7) as u8;
        }
        if let Some(last) = y.checked_sub(3) {
            for (sum, &v) in sums.iter_mut().zip(row(last)) {
                *sum -= u16::from(v);
            }
        }
    }
}

/// `color` added to `keep` of white passes the most a channel holds.
fn overflows(color: Color, keep: u8) -> bool {
    [(11, 31), (5, 63), (0, 31)].into_iter().any(|(shift, max)| ((u32::from(color) >> shift) & max) + max * u32::from(keep) / 32 > max)
}

fn green(p: Color) -> u8 {
    ((p >> 5) & 63) as u8
}

/// One of the two, to be made into a stamp.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Clock(Corner),
    Weather(Weather),
}

impl Job {
    fn area(self) -> Rect {
        match self {
            Job::Clock(_) => CLOCK,
            Job::Weather(_) => WEATHER,
        }
    }

    fn draw(self, c: &mut Canvas<'_>) {
        match self {
            Job::Clock(Corner::Time(t)) => draw_time(c, t),
            Job::Clock(Corner::NoTime(why)) => draw_no_time(c, why),
            Job::Weather(w) => draw_weather(c, w),
        }
    }
}

/// The clock and the weather over a photo. Large: keep it off the stack.
pub struct Face {
    /// What the stamps show.
    corner: Option<Corner>,
    weather: Option<Weather>,
    /// The clock's, the weather's, and one to make the next in.
    stamps: [Stamp; 3],
    clock: usize,
    sky: usize,
    /// What is being made, and how much of it is done.
    job: Option<Job>,
    done: usize,
    work: Work,
}

impl Face {
    /// Zeroed memory does as well: `set` comes before the first `draw`.
    pub const EMPTY: Self = Self {
        corner: None,
        weather: None,
        stamps: [Stamp::EMPTY; 3],
        clock: 0,
        sky: 0,
        job: None,
        done: 0,
        work: Work::EMPTY,
    };

    /// What to show from now on. Takes tens of milliseconds when it changes.
    pub fn set(&mut self, corner: Option<Corner>, weather: Option<Weather>) {
        while self.advance(corner, weather) {}
    }

    /// Do a small part of [`Self::set`]; what was shown stays until the new
    /// is ready. False once there is nothing left to do.
    pub fn advance(&mut self, corner: Option<Corner>, weather: Option<Weather>) -> bool {
        if corner.is_none() {
            self.corner = None;
        }
        if weather.is_none() {
            self.weather = None;
        }
        let clock = corner.filter(|_| corner != self.corner).map(Job::Clock);
        let sky = weather.filter(|_| weather != self.weather).map(Job::Weather);
        if self.job.is_none() || (self.job != clock && self.job != sky) {
            (self.job, self.done) = (clock.or(sky), 0);
        }
        let Some(job) = self.job else { return false };
        // The one that neither shows.
        let spare = (0..3).find(|&i| i != self.clock && i != self.sky).unwrap_or(0);
        let area = job.area();
        let (width, height) = (area.w as usize, area.h as usize);
        let bands = height.div_ceil(ROWS);
        let (pass, band) = (self.done / bands, self.done % bands);
        let rows = band * ROWS..((band + 1) * ROWS).min(height);
        let pixels = rows.start * width..rows.end * width;
        let work = &mut self.work;
        let [a, b] = &mut work.shadow;
        match pass {
            0 | 1 => {
                let (px, back) = if pass == 0 { (&mut work.over_black, 0) } else { (&mut work.over_white, Color::MAX) };
                if let Some(px) = px.get_mut(pixels.clone()) {
                    px.fill(back);
                    let clip = Rect::new(area.x, area.y + rows.start as i32, area.w, rows.len() as i32);
                    job.draw(&mut Canvas::with_clip_stride(px, 1024, 600, width, clip));
                }
                if pass == 1 {
                    for ((shadow, &white), &black) in a.iter_mut().zip(&work.over_white).zip(&work.over_black).take(pixels.end).skip(pixels.start) {
                        *shadow = 255 - 4 * green(white).saturating_sub(green(black)).min(63);
                    }
                }
            }
            // Twice each way: close to a round blur.
            2 | 4 => blur_across(a, b, width, rows),
            3 | 5 => blur_down(b, a, width, rows),
            _ => {
                if let Some(stamp) = self.stamps.get_mut(spare) {
                    if band == 0 {
                        stamp.len = 0;
                    }
                    stamp.take(work, area, rows);
                }
            }
        }
        self.done += 1;
        if self.done == PASSES * bands {
            match job {
                Job::Clock(_) => (self.clock, self.corner) = (spare, corner),
                Job::Weather(_) => (self.sky, self.weather) = (spare, weather),
            }
            self.job = None;
        }
        true
    }

    /// Draw part `step` of [`STEPS`]: all of them make the picture.
    pub fn draw(&self, c: &mut Canvas<'_>, step: usize) {
        if self.corner.is_some() {
            self.stamps.get(self.clock).into_iter().for_each(|s| s.stamp(c, CLOCK, step));
        }
        if self.weather.is_some() {
            self.stamps.get(self.sky).into_iter().for_each(|s| s.stamp(c, WEATHER, step));
        }
    }
}

const WHITE: Color = rgb(255, 255, 255);

fn draw_time(c: &mut Canvas<'_>, t: Time) {
    c.text(&CLOCK_FONT, 32, 542, WHITE, time_line(t).as_str());
    c.text(&DATE, 36, 577, WHITE, date_line(t).as_str());
}

fn draw_no_time(c: &mut Canvas<'_>, why: NoTime) {
    c.text(&DATE, 36, 577, WHITE, match why {
        NoTime::Joining => "Joining Wi-Fi...",
        NoTime::NoWifi => "No Wi-Fi",
        NoTime::NoAnswer => "Wi-Fi, no internet",
    });
}

/// The sky, the temperature, and what else there is to know, against the
/// right.
fn draw_weather(c: &mut Canvas<'_>, w: Weather) {
    const DEGREE: i32 = 22;
    const GAP: i32 = 14;
    let now = line(format_args!("{}", w.now));
    let now_w = CLOCK_FONT.width(now.as_str()) + DEGREE;
    let (high, low) = (line(format_args!("H {}", w.high)), line(format_args!("L {}", w.low)));
    let (high_w, low_w) = (DATE.width(high.as_str()), DATE.width(low.as_str()));
    let x;
    if let Some((what, hour)) = w.soon() {
        // High and low beside the temperature, what is coming below.
        let coming = line(format_args!("{} {} {}", what, twelve(hour), if hour < 12 { "AM" } else { "PM" }));
        x = 992 - (now_w + GAP + high_w.max(low_w)).max(DATE.width(coming.as_str()));
        c.text(&DATE, x + now_w + GAP, 509, WHITE, high.as_str());
        c.text(&DATE, x + now_w + GAP, 541, WHITE, low.as_str());
        c.text(&DATE, x + 2, 577, WHITE, coming.as_str());
    } else {
        x = 992 - now_w.max(high_w + GAP + low_w);
        c.text(&DATE, x + 2, 577, WHITE, high.as_str());
        c.text(&DATE, x + 2 + high_w + GAP, 577, WHITE, low.as_str());
    }
    c.text(&CLOCK_FONT, x, 542, WHITE, now.as_str());
    // The degree sign, too small in the font.
    c.ring(x + now_w - DEGREE + 11, 497, 9, 4, WHITE);
    crate::sky::draw(c, x - 66, 532, w.sky());
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::weather::SAMPLE;

    fn all(face: &mut Face, c: &mut Canvas<'_>, time: Option<Time>, weather: Option<Weather>) {
        face.set(time.map(Corner::Time), weather);
        (0..STEPS).for_each(|step| face.draw(c, step));
    }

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
        all(&mut face, &mut Canvas::new(&mut std::vec![0; 1024 * 600], 1024, 600), Some(Time { minute: 8, ..t }), None);
        all(&mut face, &mut Canvas::new(&mut px, 1024, 600), Some(t), Some(SAMPLE));

        // Solid parts as drawn straight on the photo; far away, the photo.
        let mut direct = photo.clone();
        let c = &mut Canvas::new(&mut direct, 1024, 600);
        draw_time(c, t);
        draw_weather(c, SAMPLE);
        assert!(px.iter().zip(&direct).filter(|(a, b)| **a == WHITE && **b == WHITE).count() > 2000);
        assert!(px[..1024 * 440] == photo[..1024 * 440]);
        // Turned, the same picture from the other end.
        let mut turned: std::vec::Vec<u16> = photo.iter().rev().copied().collect();
        all(&mut face, &mut Canvas::new(&mut turned, 1024, 600).turned(), Some(t), Some(SAMPLE));
        assert!(turned.iter().rev().eq(&px));
        // And with only the rows from `TOP` down at hand, as in a slide.
        let rows = 600 - TOP;
        let mut band: std::vec::Vec<u16> = photo.iter().rev().take(1024 * rows as usize).copied().collect();
        let clip = Rect::new(0, TOP, 1024, rows);
        all(&mut face, &mut Canvas::with_clip_stride(&mut band, 1024, 600, 1024, clip).turned(), Some(t), Some(SAMPLE));
        assert!(band == turned[..band.len()]);
        crate::snapshot::save("clock", &px, 1024, 600);
    }

    /// Every sky as stamped, on a dark, a middling and a light photo.
    #[test]
    fn skies() {
        const W: usize = 4 * WEATHER.w as usize;
        const H: usize = WEATHER.h as usize;
        let mut sheet = std::vec![0u16; W * 3 * H];
        let mut face = std::boxed::Box::new(Face::EMPTY);
        for (i, w) in crate::weather::samples().enumerate() {
            let back = [rgb(24, 40, 32), rgb(110, 150, 190), rgb(240, 242, 245)][i / 4 % 3];
            let mut px = std::vec![back; 1024 * 600];
            all(&mut face, &mut Canvas::new(&mut px, 1024, 600), None, Some(w));
            for y in 0..H {
                let from = (WEATHER.y as usize + y) * 1024 + WEATHER.x as usize;
                let to = (i / 4 * H + y) * W + i % 4 * WEATHER.w as usize;
                sheet[to..to + WEATHER.w as usize].copy_from_slice(&px[from..from + WEATHER.w as usize]);
            }
        }
        crate::snapshot::save("sky", &sheet, W as u32, 3 * H as u32);
    }
}
