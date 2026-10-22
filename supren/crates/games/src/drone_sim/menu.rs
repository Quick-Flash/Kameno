/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Title menu and settings page, drawn with the shared game-menu widgets.
use super::Mode;
use super::options::{
    DroneOptions, ITEM_AIR_DENSITY, ITEM_AIRCRAFT, ITEM_BACK, ITEM_CAMERA_TILT, ITEM_COUNT,
    ITEM_DRAG_XY, ITEM_DRAG_Z, ITEM_FORWARD_DRAG, ITEM_FOV, ITEM_HUD, ITEM_IDLE, ITEM_INFLOW_CURVE,
    ITEM_LIFT, ITEM_LIFT_SPEED, ITEM_MOTOR_TIME, ITEM_PITCH_SPEED, ITEM_PROP_BRAKE, ITEM_PROP_FALL,
    ITEM_PROP_SIDE, ITEM_RATE_LAG, ITEM_RATES, ITEM_THRUST, ITEM_THRUST_CURVE, ITEM_UNLOAD,
    ITEM_YAW_LAG,
};
use super::race::{Lap, Race, STREAK};
use super::records::TrackRecords;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, UiFont, rgb444};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

/// Title-menu rows, in order.
pub const MENU_FLY: usize = 0;
pub const MENU_RACE: usize = 1;
pub const MENU_RECORDS: usize = 2;
pub const MENU_BENCH: usize = 3;
pub const MENU_SETTINGS: usize = 4;
pub const MENU_COUNT: usize = 6;

pub const PAUSE_RESUME: usize = 0;
pub const PAUSE_RESPAWN: usize = 1;
pub const PAUSE_RESTART: usize = 2;
pub const PAUSE_SETTINGS: usize = 3;
pub const PAUSE_COUNT: usize = 5;

/// Menu look, after StickTime's: the scene clear above, a tinted panel
/// below with an orange rule, the focused row filled orange.
const PANEL: Rgb444 = rgb444(0x0E121C);
const ACCENT: Rgb444 = rgb444(0xFF8A00);
const ACCENT2: Rgb444 = rgb444(0xFFD640);
const DIM: Rgb444 = rgb444(0xAAB2C0);

/// Rows of the scene left clear above the menu panel; the preview camera
/// frames the course in them.
pub const VIEW_BOTTOM: i32 = 180;
const LIST_X: i32 = 10;
const LIST_W: i32 = 220;
const ROW_H: i32 = 24;

/// Blend in component space; the quarter fractions need only integer shifts.
#[no_panic]
fn shade(pixel: [u8; 2], weight: u16) -> [u8; 2] {
    let source = u16::from_be_bytes(pixel);
    let panel = PANEL.into_storage();
    let mix = |shift: u32, mask: u16| -> u16 {
        (((source >> shift) & mask) * (4 - weight) + ((panel >> shift) & mask) * weight) >> 2
    };
    ((mix(8, 15) << 8) | (mix(4, 15) << 4) | mix(0, 15)).to_be_bytes()
}

/// Darken freshly rendered pixels under the menu panels, before their
/// text: the scene stays visible through them. Screen coordinates make
/// blending identical across strip boundaries.
#[no_panic]
pub(super) fn shade_strip(
    rows: &mut [supren_render::raw_pixels::PixelRow],
    y0: i32,
    page: super::Page,
) {
    for (index, row) in rows.iter_mut().enumerate() {
        let weight = match page {
            super::Page::Settings | super::Page::Records(..) => 3,
            super::Page::Paused(_) => 2,
            super::Page::Menu | super::Page::Pick(_) | super::Page::PickTrack(..)
                if y0 + index as i32 >= VIEW_BOTTOM =>
            {
                3
            }
            _ => continue,
        };
        for x in 0..supren_render::STRIP_WIDTH {
            let pixel = supren_render::raw_pixels::read_color_bytes(row, x);
            supren_render::raw_pixels::write_color_bytes(row, x, shade(pixel, weight));
        }
    }
}

/// The screen rows this target draws: text elsewhere is skipped whole,
/// rather than glyph by glyph in every strip.
#[derive(Clone, Copy)]
struct Rows(i32, i32);
impl Rows {
    #[no_panic]
    fn of<D: supren_render::RawPixelBytes>(target: &D) -> Self {
        target
            .window_rows()
            .map_or(Self(i32::MIN, i32::MAX), |(y0, rows)| Self(y0, y0 + rows))
    }
    #[no_panic]
    fn shows(self, top: i32, bottom: i32) -> bool {
        top < self.1 && bottom > self.0
    }
}

/// Text at baseline `at`, with a drop shadow when `shadow`.
#[no_panic]
#[allow(clippy::too_many_arguments)]
fn text<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    rows: Rows,
    text: &str,
    at: Point,
    font: UiFont<'static>,
    color: Rgb444,
    alignment: Alignment,
    shadow: bool,
) {
    if !rows.shows(at.y - 20, at.y + 8) {
        return;
    }
    if shadow {
        draw_text(
            target,
            text,
            at + Point::new(1, 1),
            MultiMonoTextStyle::new(font, Rgb444::BLACK),
            alignment,
        );
    }
    draw_text(
        target,
        text,
        at,
        MultiMonoTextStyle::new(font, color),
        alignment,
    );
}

#[no_panic]
fn fill<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: Rgb444,
) {
    target
        .fill_solid(
            &Rectangle::new(
                Point::new(x, y),
                Size::new(w.max(0) as u32, h.max(0) as u32),
            ),
            color,
        )
        .ok();
}

/// Title and subtitle over the scene, a line about the selection at the
/// scene's foot, and the panel's rule below (`shade_strip` tints the panel).
#[no_panic]
fn header<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    rows: Rows,
    title: &str,
    subtitle: &str,
    info: &str,
) {
    text(
        target,
        rows,
        title,
        Point::new(10, 24),
        TITLE_FONT,
        Rgb444::WHITE,
        Alignment::Left,
        true,
    );
    text(
        target,
        rows,
        subtitle,
        Point::new(11, 38),
        BODY_FONT,
        ACCENT2,
        Alignment::Left,
        true,
    );
    text(
        target,
        rows,
        info,
        Point::new(10, VIEW_BOTTOM - 8),
        BODY_FONT,
        Rgb444::WHITE,
        Alignment::Left,
        true,
    );
    fill(target, 0, VIEW_BOTTOM, 240, 2, ACCENT);
}

/// A scrolling list of `count` rows, `visible` at a time from `top`;
/// `item` gives a row's label and value.
#[no_panic]
#[allow(clippy::too_many_arguments)]
fn list<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    rows: Rows,
    top: i32,
    visible: usize,
    count: usize,
    selected: usize,
    editing: bool,
    item: impl Fn(usize) -> (&'static str, String<16>),
) {
    let shown = visible.min(count);
    let first = selected
        .saturating_sub(visible / 2)
        .min(count.saturating_sub(visible));
    let height = shown as i32 * ROW_H;
    if !rows.shows(top - 12, top + height + 12) {
        return;
    }
    fill(target, LIST_X, top - 2, LIST_W, 1, ACCENT);
    for slot in 0..shown {
        let row = first + slot;
        let y = top + slot as i32 * ROW_H;
        if !rows.shows(y, y + ROW_H) {
            continue;
        }
        let focused = row == selected;
        if focused {
            fill(
                target,
                LIST_X + 2,
                y,
                LIST_W - 4,
                ROW_H,
                if editing { ACCENT2 } else { ACCENT },
            );
        }
        let color = match (focused, editing) {
            (true, true) => Rgb444::BLACK,
            (true, false) => Rgb444::WHITE,
            _ => DIM,
        };
        let (label, value) = item(row);
        let baseline = y + 17;
        text(
            target,
            rows,
            label,
            Point::new(LIST_X + 10, baseline),
            TITLE_FONT,
            color,
            Alignment::Left,
            false,
        );
        if !value.is_empty() {
            let mut shown: String<20> = String::new();
            if focused && editing {
                shown.put("< ").put(&value).put(" >");
            } else {
                shown.put(&value);
            }
            text(
                target,
                rows,
                &shown,
                Point::new(LIST_X + LIST_W - 10, baseline),
                TITLE_FONT,
                if focused { color } else { Rgb444::WHITE },
                Alignment::Right,
                false,
            );
        }
    }
    let right = Point::new(LIST_X + LIST_W - 2, 0);
    if first > 0 {
        text(
            target,
            rows,
            "^",
            right + Point::new(0, top - 5),
            BODY_FONT,
            DIM,
            Alignment::Right,
            false,
        );
    }
    if first + shown < count {
        text(
            target,
            rows,
            "v",
            right + Point::new(0, top + height + 10),
            BODY_FONT,
            DIM,
            Alignment::Right,
            false,
        );
    }
}

#[no_panic]
fn hint<D: DrawTarget<Color = Rgb444>>(target: &mut D, rows: Rows, hint: &str) {
    text(
        target,
        rows,
        hint,
        Point::new(120, 312),
        BODY_FONT,
        DIM,
        Alignment::Center,
        false,
    );
}

#[no_panic]
fn plain(label: &'static str) -> (&'static str, String<16>) {
    (label, String::new())
}

/// Rows the list pages show under the scene.
const PANEL_ROWS: usize = 4;
const PANEL_TOP: i32 = VIEW_BOTTOM + 12;

#[no_panic]
pub fn render_pause<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    selected: usize,
) {
    let rows = Rows::of(target);
    text(
        target,
        rows,
        "PAUSED",
        Point::new(LIST_X, 96),
        TITLE_FONT,
        ACCENT,
        Alignment::Left,
        true,
    );
    const ITEMS: [&str; PAUSE_COUNT] = ["RESUME", "RESPAWN", "RESTART", "SETTINGS", "MAIN MENU"];
    list(
        target,
        rows,
        110,
        PAUSE_COUNT,
        PAUSE_COUNT,
        selected,
        false,
        |row| plain(ITEMS.get(row).copied().unwrap_or("")),
    );
    hint(target, rows, "back/start: resume   ^v: nav");
}

#[no_panic]
pub fn render_menu<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    selected: usize,
    showing: &str,
) {
    let rows = Rows::of(target);
    header(target, rows, "DRONE CITY", "FPV SIMULATOR", showing);
    const ITEMS: [&str; MENU_COUNT] = ["FLY", "RACE", "RECORDS", "BENCHMARK", "SETTINGS", "BACK"];
    list(
        target,
        rows,
        PANEL_TOP,
        PANEL_ROWS,
        MENU_COUNT,
        selected,
        false,
        |row| plain(ITEMS.get(row).copied().unwrap_or("")),
    );
    hint(target, rows, "back   ^v: nav   ctr: select");
}

#[no_panic]
fn mode_title(mode: Mode) -> &'static str {
    match mode {
        Mode::Fly => "FLY",
        Mode::Race => "RACE",
        Mode::Records => "RECORDS",
        Mode::Bench => "BENCHMARK",
    }
}

/// World list under the selected world's view.
#[no_panic]
pub fn render_pick<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    mode: Mode,
    within: Option<&str>,
    names: impl Iterator<Item = &'static str> + Clone,
    selected: usize,
) {
    let rows = Rows::of(target);
    let names = names.chain(["BACK"]);
    let count = names.clone().count();
    header(
        target,
        rows,
        within.unwrap_or(mode_title(mode)),
        "CHOOSE A WORLD",
        names.clone().nth(selected).unwrap_or(""),
    );
    list(
        target,
        rows,
        PANEL_TOP,
        PANEL_ROWS,
        count,
        selected,
        false,
        |row| plain(names.clone().nth(row).unwrap_or("")),
    );
    hint(target, rows, "back   ^v: nav   ctr: select");
}

/// Course list under the selected course's view; `best` is its record lap
/// in tenths, 0 for none. Journey entries name the stage they run in.
#[no_panic]
pub fn render_track_pick<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    mode: Mode,
    title: &str,
    tracks: impl Iterator<Item = (&'static super::World, usize, &'static super::Track)> + Clone,
    selected: usize,
    best: u16,
) {
    let rows = Rows::of(target);
    let count = tracks.clone().count() + 1;
    let mut info: String<40> = String::new();
    if let Some((world, _, track)) = tracks.clone().nth(selected) {
        info.put(world.name.strip_prefix("JOURNEY ").unwrap_or(world.name))
            .put("  ")
            .put_u32(track.gates.len() as u32)
            .put(" GATES  BEST ");
        if best == 0 {
            info.put("--");
        } else {
            lap_time(&mut info, f32::from(best) / 10.0);
        }
    }
    let _ = mode;
    header(target, rows, title, "CHOOSE A COURSE", &info);
    list(
        target,
        rows,
        PANEL_TOP,
        PANEL_ROWS,
        count,
        selected,
        false,
        |row| {
            plain(
                tracks
                    .clone()
                    .nth(row)
                    .map_or("BACK", |(_, _, track)| track.name),
            )
        },
    );
    hint(target, rows, "back   ^v: nav   ctr: select");
}

/// Settings rows on screen at once; the list scrolls to keep the selection
/// visible.
const VISIBLE_ROWS: usize = 11;

#[no_panic]
pub fn render_settings<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    options: &DroneOptions,
    selected: usize,
    editing: bool,
) {
    let rows = Rows::of(target);
    text(
        target,
        rows,
        "SETTINGS",
        Point::new(LIST_X, 24),
        TITLE_FONT,
        ACCENT,
        Alignment::Left,
        true,
    );
    let count = options.item_count();
    list(
        target,
        rows,
        38,
        VISIBLE_ROWS,
        count,
        selected,
        editing,
        |row| {
            let item = options.item(row);
            if item == ITEM_BACK {
                return plain("BACK");
            }
            let mut value: String<16> = String::new();
            value.put(&options.value_label(item));
            (row_label(item), value)
        },
    );
    const _: () = assert!(ITEM_BACK + 1 == ITEM_COUNT && VISIBLE_ROWS <= ITEM_COUNT);
    hint(
        target,
        rows,
        if editing {
            "^v: change   ctr: done   back: cancel"
        } else {
            "back   ^v: nav   ctr: edit"
        },
    );
}

#[no_panic]
fn row_label(row: usize) -> &'static str {
    const RATES: [&str; 9] = [
        "ROLL RATE",
        "ROLL SUPER",
        "ROLL EXPO",
        "PITCH RATE",
        "PITCH SUPER",
        "PITCH EXPO",
        "YAW RATE",
        "YAW SUPER",
        "YAW EXPO",
    ];
    match row {
        ITEM_AIRCRAFT => "AIRCRAFT",
        ITEM_FORWARD_DRAG => "FWD DRAG %",
        ITEM_LIFT => "SIDE LIFT",
        ITEM_LIFT_SPEED => "LIFT SPEED",
        ITEM_PROP_SIDE => "PROP SIDE",
        ITEM_RATE_LAG => "RP RESPONSE",
        ITEM_YAW_LAG => "YAW RESPONSE",
        ITEM_HUD => "HUD",
        ITEM_CAMERA_TILT => "CAMERA",
        ITEM_FOV => "FOV",
        ITEM_THRUST => "THRUST",
        ITEM_THRUST_CURVE => "THR CURVE",
        ITEM_IDLE => "IDLE",
        ITEM_MOTOR_TIME => "MOTOR LAG",
        ITEM_UNLOAD => "UNLOAD",
        ITEM_PITCH_SPEED => "PITCH SPD",
        ITEM_INFLOW_CURVE => "INFLOW CURVE",
        ITEM_DRAG_XY => "XY DRAG",
        ITEM_DRAG_Z => "Z DRAG",
        ITEM_PROP_BRAKE => "PROP BRAKE",
        ITEM_PROP_FALL => "PROP FALL",
        ITEM_AIR_DENSITY => "AIR",
        _ => RATES
            .get(row.saturating_sub(ITEM_RATES))
            .copied()
            .unwrap_or(""),
    }
}

/// Flight overlay along the top edge; drawn only into strips that reach it.
pub const HUD_BOTTOM: i32 = 14;

/// `altitude` meters, `speed` meters per second.
#[no_panic]
pub fn render_hud<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    fps: u32,
    altitude: f32,
    speed: f32,
) {
    let mut text: String<40> = String::new();
    text.put("FPS ").put_u32(fps).put("  ALT ");
    tenths(&mut text, altitude);
    text.put(" M  SPD ");
    tenths(&mut text, speed);
    text.put(" M/S");
    shadowed(target, &text, Point::new(4, 10), Alignment::Left);
}

/// Race lines along the top edge, rows `0..RACE_HUD_BOTTOM`: lap, gate
/// and lap time; the best lap this session, the frame rate when the HUD
/// setting is on, and the track record.
pub const RACE_HUD_BOTTOM: i32 = 38;

#[no_panic]
pub fn render_race_hud<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    race: &Race,
    gates: usize,
    elapsed: f32,
    record: u16,
    fps: Option<u32>,
) {
    let mut left: String<40> = String::new();
    if race.finished {
        left.put("FINISHED - A TO RESTART");
    } else if race.lap_start.is_none() {
        left.put("FLY THROUGH THE START");
    } else {
        // Gate 0 is the finish once the lap has begun.
        let shown = if race.next == 0 { gates } else { race.next };
        left.put("LAP ")
            .put_u32(race.laps + 1)
            .put("  GATE ")
            .put_u32(shown as u32)
            .put("/")
            .put_u32(gates as u32);
    }
    if race.finished || race.lap_start.is_some() {
        let mut time: String<40> = String::new();
        lap_time(&mut time, elapsed);
        shadowed(
            target,
            &time,
            Point::new(DISPLAY_WIDTH - 4, 10),
            Alignment::Right,
        );
    }
    shadowed(target, &left, Point::new(4, 10), Alignment::Left);
    if let Some(best) = race.best {
        let mut text: String<40> = String::new();
        text.put("BEST ");
        lap_time(&mut text, best);
        shadowed(target, &text, Point::new(4, 22), Alignment::Left);
    }
    if let Some(fps) = fps {
        let mut text: String<40> = String::new();
        text.put("FPS ").put_u32(fps);
        shadowed(
            target,
            &text,
            Point::new(DISPLAY_WIDTH / 2, 22),
            Alignment::Center,
        );
    }
    if record > 0 {
        let mut text: String<40> = String::new();
        text.put("RECORD ");
        lap_time(&mut text, f32::from(record) / 10.0);
        shadowed(
            target,
            &text,
            Point::new(DISPLAY_WIDTH - 4, 22),
            Alignment::Right,
        );
    }
}

/// Destination for the next Journey crossing; a detour keeps its checkpoint.
#[no_panic]
pub fn render_journey_exit<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    destination: &str,
    returning: bool,
    bearing: &str,
) {
    shadowed(
        target,
        if returning { "RETURN:" } else { "NEXT:" },
        Point::new(4, 34),
        Alignment::Left,
    );
    shadowed(target, destination, Point::new(48, 34), Alignment::Left);
    shadowed(
        target,
        bearing,
        Point::new(DISPLAY_WIDTH - 4, 34),
        Alignment::Right,
    );
}

/// Lap banner, rows `BANNER_TOP..BANNER_BOTTOM`, shown `BANNER_SECONDS`
/// after each lap.
pub const BANNER_TOP: i32 = 44;
pub const BANNER_BOTTOM: i32 = 104;
pub const BANNER_SECONDS: f32 = 3.0;

/// `number`'s time, then its record place or its gap to the best lap
/// before it, then the streak.
#[no_panic]
pub fn render_lap_banner<D: DrawTarget<Color = Rgb444>>(target: &mut D, number: u32, lap: &Lap) {
    let center = |y| Point::new(DISPLAY_WIDTH / 2, y);
    let mut text: String<40> = String::new();
    text.put("LAP ").put_u32(number).put("  ");
    lap_time(&mut text, lap.time);
    shadowed_with(target, &text, center(64), TITLE_FONT, Rgb444::WHITE);
    let mut line: String<40> = String::new();
    let color = match (lap.rank, lap.delta) {
        (Some(0), _) => {
            line.put("NEW RECORD!");
            Rgb444::YELLOW
        }
        (Some(rank), _) => {
            line.put("RECORD #").put_u32(rank as u32 + 1);
            Rgb444::YELLOW
        }
        (None, Some(delta)) => {
            line.put(if delta < 0.0 { "-" } else { "+" });
            tenths(&mut line, delta.abs());
            if delta < 0.0 {
                Rgb444::GREEN
            } else {
                Rgb444::RED
            }
        }
        (None, None) => Rgb444::WHITE,
    };
    shadowed_with(target, &line, center(82), BODY_FONT, color);
    if let Some(streak) = lap.streak {
        let mut line: String<40> = String::new();
        line.put_u32(STREAK as u32).put(" LAPS ");
        lap_time(&mut line, streak);
        if let Some(rank) = lap.streak_rank {
            line.put("  #").put_u32(rank as u32 + 1);
        }
        shadowed_with(target, &line, center(96), BODY_FONT, Rgb444::CYAN);
    }
}

/// A world's record tables.
#[no_panic]
pub fn render_records<D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes>(
    target: &mut D,
    world: &str,
    track: &str,
    records: &TrackRecords,
) {
    let rows = Rows::of(target);
    text(
        target,
        rows,
        world,
        Point::new(LIST_X, 24),
        TITLE_FONT,
        ACCENT,
        Alignment::Left,
        true,
    );
    text(
        target,
        rows,
        track,
        Point::new(LIST_X + 1, 38),
        BODY_FONT,
        ACCENT2,
        Alignment::Left,
        true,
    );
    let mut header: String<40> = String::new();
    header.put("BEST ").put_u32(STREAK as u32).put(" LAPS");
    for (y, title, table) in [
        (70, "BEST LAP", &records.laps[..]),
        (176, header.as_str(), &records.streaks[..]),
    ] {
        text(
            target,
            rows,
            title,
            Point::new(LIST_X + 10, y),
            TITLE_FONT,
            Rgb444::WHITE,
            Alignment::Left,
            false,
        );
        let height = table.len() as i32 * 16 + 8;
        if rows.shows(y + 4, y + 8 + height) {
            fill(target, LIST_X, y + 6, LIST_W, 1, ACCENT);
        }
        for (rank, &tenths) in table.iter().enumerate() {
            let y = y + 24 + rank as i32 * 16;
            let color = if rank == 0 && tenths > 0 {
                ACCENT2
            } else {
                Rgb444::WHITE
            };
            let mut place: String<40> = String::new();
            place.put_u32(rank as u32 + 1).put(".");
            text(
                target,
                rows,
                &place,
                Point::new(LIST_X + 14, y),
                BODY_FONT,
                DIM,
                Alignment::Left,
                false,
            );
            let mut time: String<40> = String::new();
            if tenths == 0 {
                time.put("-:--.-");
            } else {
                lap_time(&mut time, f32::from(tenths) / 10.0);
            }
            text(
                target,
                rows,
                &time,
                Point::new(LIST_X + LIST_W - 14, y),
                BODY_FONT,
                color,
                Alignment::Right,
                false,
            );
        }
    }
    hint(target, rows, "back");
}

/// `m:ss.s`.
#[no_panic]
fn lap_time(text: &mut String<40>, seconds: f32) {
    let tenths = (seconds.max(0.0) * 10.0 + 0.5) as u32;
    let (minutes, rest) = (tenths / 600, tenths % 600);
    text.put_u32(minutes).put(":");
    if rest < 100 {
        text.put("0");
    }
    text.put_u32(rest / 10).put(".").put_u32(rest % 10);
}

/// White text with a black shadow, readable over sky and ground alike.
#[no_panic]
fn shadowed<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    text: &str,
    at: Point,
    alignment: Alignment,
) {
    for (offset, color) in [(1, Rgb444::BLACK), (0, Rgb444::WHITE)] {
        draw_text(
            target,
            text,
            at + Point::new(offset, offset),
            MultiMonoTextStyle::new(BODY_FONT, color),
            alignment,
        );
    }
}

/// Centered shadowed text in `font` and `color`.
#[no_panic]
fn shadowed_with<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    text: &str,
    at: Point,
    font: UiFont<'static>,
    color: Rgb444,
) {
    for (offset, color) in [(1, Rgb444::BLACK), (0, color)] {
        draw_text(
            target,
            text,
            at + Point::new(offset, offset),
            MultiMonoTextStyle::new(font, color),
            Alignment::Center,
        );
    }
}

/// Non-negative value with one decimal.
#[no_panic]
fn tenths(text: &mut String<40>, value: f32) {
    let tenths = (value.max(0.0) * 10.0 + 0.5) as u32;
    text.put_u32(tenths / 10).put(".").put_u32(tenths % 10);
}
