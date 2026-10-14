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
use crate::Color;
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_COMMENT, UiFont,
};
use crate::ui::game_theme::{cell_shades, draw_title_text};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

/// Title-menu rows, in order.
pub const MENU_FLY: usize = 0;
pub const MENU_RACE: usize = 1;
pub const MENU_RECORDS: usize = 2;
pub const MENU_BENCH: usize = 3;
pub const MENU_SETTINGS: usize = 4;
pub const MENU_BACK: usize = 5;
pub const MENU_COUNT: usize = 6;

pub const PAUSE_RESUME: usize = 0;
pub const PAUSE_RESPAWN: usize = 1;
pub const PAUSE_RESTART: usize = 2;
pub const PAUSE_SETTINGS: usize = 3;
pub const PAUSE_COUNT: usize = 5;

/// Blend in component space; the quarter fractions need only integer shifts.
#[no_panic]
fn shade(pixel: [u8; 2], weight: u16) -> [u8; 2] {
    let source = u16::from_be_bytes(pixel);
    let panel = crate::ui::display::TOKYO_BG.into_storage();
    let mix = |shift: u32, mask: u16| -> u16 {
        (((source >> shift) & mask) * (4 - weight) + ((panel >> shift) & mask) * weight) >> 2
    };
    ((mix(11, 31) << 11) | (mix(5, 63) << 5) | mix(0, 31)).to_be_bytes()
}

/// Tint freshly rendered pixels once, before drawing opaque text and accents.
/// Screen coordinates make blending identical across arbitrary strip boundaries.
#[no_panic]
pub(super) fn shade_strip(
    rows: &mut [supren_render::raw_pixels::PixelRow],
    y0: i32,
    page: super::Page,
) {
    for (index, row) in rows.iter_mut().enumerate() {
        let y = y0 + index as i32;
        match page {
            super::Page::Menu | super::Page::Pick(_) | super::Page::PickTrack(..)
                if !(PREVIEW_TOP..PREVIEW_BOTTOM).contains(&y) =>
            {
                for pixel in row {
                    *pixel = shade(*pixel, 2);
                }
            }
            super::Page::Settings | super::Page::Records(..) => {
                for pixel in row {
                    *pixel = shade(*pixel, 2);
                }
            }
            super::Page::Paused(_) => {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let weight = if (52..272).contains(&y) && (12..228).contains(&x) {
                        2
                    } else {
                        1
                    };
                    *pixel = shade(*pixel, weight);
                }
            }
            _ => {}
        }
    }
}

/// Unfocused rows reveal the tinted scene. Focus remains a solid color accent.
#[no_panic]
fn draw_menu_button<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    rect: Rectangle,
    label: &str,
    color: Color,
    focused: bool,
) {
    if focused {
        crate::ui::game_theme::draw_menu_button(target, rect, label, color, true);
    } else {
        rect.into_styled(embedded_graphics::primitives::PrimitiveStyle::with_stroke(
            cell_shades(color).0,
            1,
        ))
        .draw(target)
        .ok();
        shadowed_with(
            target,
            label,
            Point::new(
                rect.top_left.x + rect.size.width as i32 / 2,
                rect.top_left.y + (rect.size.height as i32 + 14) / 2,
            ),
            TITLE_FONT,
            Rgb565::WHITE,
        );
    }
}

#[no_panic]
fn draw_option_row<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    rect: Rectangle,
    label: &str,
    value: &str,
    color: Color,
    focused: bool,
) {
    if focused {
        crate::ui::game_theme::draw_option_row(target, rect, label, value, color, true);
    } else {
        rect.into_styled(embedded_graphics::primitives::PrimitiveStyle::with_stroke(
            cell_shades(color).0,
            1,
        ))
        .draw(target)
        .ok();
        let y = rect.top_left.y + (rect.size.height as i32 + 14) / 2;
        for (offset, shade) in [(1, Rgb565::BLACK), (0, Rgb565::WHITE)] {
            let style = MultiMonoTextStyle::new(TITLE_FONT, shade);
            draw_text(
                target,
                label,
                Point::new(rect.top_left.x + 10 + offset, y + offset),
                style,
                Alignment::Left,
            );
            draw_text(
                target,
                value,
                Point::new(
                    rect.top_left.x + rect.size.width as i32 - 10 + offset,
                    y + offset,
                ),
                style,
                Alignment::Right,
            );
        }
    }
}

#[no_panic]
pub fn render_pause<D: DrawTarget<Color = Rgb565>>(target: &mut D, selected: usize) {
    shadowed_with(
        target,
        "PAUSED",
        Point::new(120, 78),
        TITLE_FONT,
        ACCENT_TITLE,
    );
    for (row, label) in ["RESUME", "RESPAWN", "RESTART", "SETTINGS", "MAIN MENU"]
        .into_iter()
        .enumerate()
    {
        draw_menu_button(
            target,
            Rectangle::new(Point::new(24, 94 + row as i32 * 32), Size::new(192, 26)),
            label,
            Color::Cyan,
            selected == row,
        );
    }
    hint(target, "back/start: resume   ^v: nav");
}

/// The scene occupies the whole display; tinted panels keep selection readable.
pub const PREVIEW_TOP: i32 = 32;
pub const PREVIEW_BOTTOM: i32 = 192;

#[no_panic]
fn preview_panel<D: DrawTarget<Color = Rgb565>>(target: &mut D, title: &str, subtitle: &str) {
    use embedded_graphics::primitives::PrimitiveStyle;
    Rectangle::new(Point::new(0, PREVIEW_BOTTOM), Size::new(240, 2))
        .into_styled(PrimitiveStyle::with_fill(ACCENT_TITLE))
        .draw(target)
        .ok();
    shadowed_with(target, title, Point::new(120, 24), TITLE_FONT, ACCENT_TITLE);
    shadowed(target, subtitle, Point::new(120, 207), Alignment::Center);
    shadowed(
        target,
        "LEVEL PREVIEW",
        Point::new(120, 184),
        Alignment::Center,
    );
}

#[no_panic]
pub fn render_menu<D: DrawTarget<Color = Rgb565>>(target: &mut D, selected: usize) {
    preview_panel(target, "DRONE CITY", "CHOOSE YOUR FLIGHT");
    let first = selected.saturating_sub(1).min(MENU_COUNT - 3);
    for (row, label, color) in [
        (MENU_FLY, "FLY", Color::Green),
        (MENU_RACE, "RACE", Color::Purple),
        (MENU_RECORDS, "RECORDS", Color::Yellow),
        (MENU_BENCH, "BENCHMARK", Color::Orange),
        (MENU_SETTINGS, "SETTINGS", Color::Cyan),
        (MENU_BACK, "BACK", Color::Blue),
    ]
    .into_iter()
    .skip(first)
    .take(3)
    {
        let rect = Rectangle::new(
            Point::new(20, 216 + (row - first) as i32 * 28),
            Size::new(200, 24),
        );
        draw_menu_button(target, rect, label, color, selected == row);
    }
    hint(target, "back   ^v: nav   ctr: select");
}

/// Compact destination list keeps the selected world's view visible.
#[no_panic]
pub fn render_pick<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    mode: Mode,
    within: Option<&str>,
    names: impl Iterator<Item = &'static str> + Clone,
    selected: usize,
) {
    let (title, color) = match mode {
        Mode::Fly => ("FLY", Color::Green),
        Mode::Race => ("RACE", Color::Purple),
        Mode::Records => ("RECORDS", Color::Yellow),
        Mode::Bench => ("BENCHMARK", Color::Orange),
    };
    let names = names.chain(["BACK"]);
    let count = names.clone().count();
    preview_panel(
        target,
        names.clone().nth(selected).unwrap_or("BACK"),
        within.unwrap_or(title),
    );
    let first = selected.saturating_sub(1).min(count.saturating_sub(3));
    for (slot, (row, name)) in names.enumerate().skip(first).take(3).enumerate() {
        let rect = Rectangle::new(Point::new(20, 216 + slot as i32 * 28), Size::new(200, 24));
        draw_menu_button(
            target,
            rect,
            name,
            if row + 1 == count { Color::Blue } else { color },
            selected == row,
        );
    }
    hint(target, "back   ^v: nav   ctr: select");
}

/// Journey entries show their stage while previewing that stage's approach.
#[no_panic]
pub fn render_track_pick<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    mode: Mode,
    title: &str,
    tracks: impl Iterator<Item = (&'static super::World, usize, &'static super::Track)> + Clone,
    selected: usize,
) {
    let count = tracks.clone().count() + 1;
    let current = tracks.clone().nth(selected);
    preview_panel(
        target,
        title,
        current.map_or("BACK", |(world, _, _)| {
            world.name.strip_prefix("JOURNEY ").unwrap_or(world.name)
        }),
    );
    let first = selected.saturating_sub(1).min(count.saturating_sub(3));
    let color = if mode == Mode::Records {
        Color::Yellow
    } else {
        Color::Purple
    };
    for (slot, row) in (first..count).take(3).enumerate() {
        let entry = tracks.clone().nth(row);
        draw_menu_button(
            target,
            Rectangle::new(Point::new(20, 216 + slot as i32 * 28), Size::new(200, 24)),
            entry.map_or("BACK", |(_, _, track)| track.name),
            if entry.is_some() { color } else { Color::Blue },
            selected == row,
        );
    }
    hint(target, "back   ^v: nav   ctr: select");
}

/// Settings rows on screen at once; the list scrolls to keep the selection
/// visible.
const VISIBLE_ROWS: usize = 8;

#[no_panic]
pub fn render_settings<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    options: &DroneOptions,
    selected: usize,
    editing: bool,
) {
    draw_title_text(target, "SETTINGS", 44, ACCENT_TITLE);
    let count = options.item_count();
    let first = selected
        .saturating_sub(VISIBLE_ROWS - 1)
        .min(count.saturating_sub(VISIBLE_ROWS));
    for (slot, row) in (first..count).take(VISIBLE_ROWS).enumerate() {
        let item = options.item(row);
        let rect = Rectangle::new(Point::new(4, 58 + slot as i32 * 30), Size::new(232, 26));
        if item == ITEM_BACK {
            draw_menu_button(target, rect, "BACK", Color::Blue, selected == row);
            continue;
        }
        let (label, color) = row_label(item);
        let value = options.value_label(item);
        let mut shown: String<16> = String::new();
        if editing && selected == row {
            shown.put("< ").put(&value).put(" >");
        } else {
            shown.put(&value);
        }
        draw_option_row(target, rect, label, &shown, color, selected == row);
    }
    const _: () = assert!(ITEM_BACK + 1 == ITEM_COUNT && VISIBLE_ROWS <= ITEM_COUNT);
    hint(
        target,
        if editing {
            "^v: change   ctr: done   back: cancel"
        } else {
            "back   ^v: nav   ctr: edit"
        },
    );
}

#[no_panic]
fn row_label(row: usize) -> (&'static str, Color) {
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
    const AXIS_COLORS: [Color; 3] = [Color::Purple, Color::Yellow, Color::Green];
    match row {
        ITEM_AIRCRAFT => ("AIRCRAFT", Color::Green),
        ITEM_FORWARD_DRAG => ("FWD DRAG %", Color::Red),
        ITEM_LIFT => ("SIDE LIFT", Color::Cyan),
        ITEM_LIFT_SPEED => ("LIFT SPEED", Color::Cyan),
        ITEM_PROP_SIDE => ("PROP SIDE", Color::Red),
        ITEM_RATE_LAG => ("RP RESPONSE", Color::Purple),
        ITEM_YAW_LAG => ("YAW RESPONSE", Color::Green),
        ITEM_HUD => ("HUD", Color::Blue),
        ITEM_CAMERA_TILT => ("CAMERA", Color::Cyan),
        ITEM_FOV => ("FOV", Color::Cyan),
        ITEM_THRUST => ("THRUST", Color::Orange),
        ITEM_THRUST_CURVE => ("THR CURVE", Color::Orange),
        ITEM_IDLE => ("IDLE", Color::Orange),
        ITEM_MOTOR_TIME => ("MOTOR LAG", Color::Orange),
        ITEM_UNLOAD => ("UNLOAD", Color::Orange),
        ITEM_PITCH_SPEED => ("PITCH SPD", Color::Cyan),
        ITEM_INFLOW_CURVE => ("INFLOW CURVE", Color::Cyan),
        ITEM_DRAG_XY => ("XY DRAG", Color::Red),
        ITEM_DRAG_Z => ("Z DRAG", Color::Red),
        ITEM_PROP_BRAKE => ("PROP BRAKE", Color::Red),
        ITEM_PROP_FALL => ("PROP FALL", Color::Red),
        ITEM_AIR_DENSITY => ("AIR", Color::Blue),
        _ => {
            let index = row.saturating_sub(ITEM_RATES);
            (
                RATES.get(index).copied().unwrap_or(""),
                AXIS_COLORS.get(index / 3).copied().unwrap_or(Color::Blue),
            )
        }
    }
}

/// Flight overlay along the top edge; drawn only into strips that reach it.
pub const HUD_BOTTOM: i32 = 14;

/// `altitude` meters, `speed` meters per second.
#[no_panic]
pub fn render_hud<D: DrawTarget<Color = Rgb565>>(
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
pub fn render_race_hud<D: DrawTarget<Color = Rgb565>>(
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
pub fn render_journey_exit<D: DrawTarget<Color = Rgb565>>(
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
pub fn render_lap_banner<D: DrawTarget<Color = Rgb565>>(target: &mut D, number: u32, lap: &Lap) {
    let center = |y| Point::new(DISPLAY_WIDTH / 2, y);
    let mut text: String<40> = String::new();
    text.put("LAP ").put_u32(number).put("  ");
    lap_time(&mut text, lap.time);
    shadowed_with(target, &text, center(64), TITLE_FONT, Rgb565::WHITE);
    let mut line: String<40> = String::new();
    let color = match (lap.rank, lap.delta) {
        (Some(0), _) => {
            line.put("NEW RECORD!");
            Rgb565::YELLOW
        }
        (Some(rank), _) => {
            line.put("RECORD #").put_u32(rank as u32 + 1);
            Rgb565::YELLOW
        }
        (None, Some(delta)) => {
            line.put(if delta < 0.0 { "-" } else { "+" });
            tenths(&mut line, delta.abs());
            if delta < 0.0 {
                Rgb565::GREEN
            } else {
                Rgb565::RED
            }
        }
        (None, None) => Rgb565::WHITE,
    };
    shadowed_with(target, &line, center(82), BODY_FONT, color);
    if let Some(streak) = lap.streak {
        let mut line: String<40> = String::new();
        line.put_u32(STREAK as u32).put(" LAPS ");
        lap_time(&mut line, streak);
        if let Some(rank) = lap.streak_rank {
            line.put("  #").put_u32(rank as u32 + 1);
        }
        shadowed_with(target, &line, center(96), BODY_FONT, Rgb565::CYAN);
    }
}

/// A world's record tables.
#[no_panic]
pub fn render_records<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    world: &str,
    track: &str,
    records: &TrackRecords,
) {
    draw_title_text(target, world, 44, ACCENT_TITLE);
    let style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    draw_text(
        target,
        track,
        Point::new(DISPLAY_WIDTH / 2, 62),
        style,
        Alignment::Center,
    );
    let mut header: String<40> = String::new();
    header.put("BEST ").put_u32(STREAK as u32).put(" LAPS");
    for (y, title, table) in [
        (88, "BEST LAP", &records.laps[..]),
        (186, header.as_str(), &records.streaks[..]),
    ] {
        let style = MultiMonoTextStyle::new(TITLE_FONT, ACCENT_TITLE);
        draw_text(
            target,
            title,
            Point::new(DISPLAY_WIDTH / 2, y),
            style,
            Alignment::Center,
        );
        for (rank, &tenths) in table.iter().enumerate() {
            let y = y + 22 + rank as i32 * 16;
            let color = if rank == 0 && tenths > 0 {
                Rgb565::YELLOW
            } else {
                Rgb565::WHITE
            };
            let style = MultiMonoTextStyle::new(BODY_FONT, color);
            let mut place: String<40> = String::new();
            place.put_u32(rank as u32 + 1).put(".");
            draw_text(target, &place, Point::new(60, y), style, Alignment::Left);
            let mut time: String<40> = String::new();
            if tenths == 0 {
                time.put("-:--.-");
            } else {
                lap_time(&mut time, f32::from(tenths) / 10.0);
            }
            draw_text(target, &time, Point::new(180, y), style, Alignment::Right);
        }
    }
    hint(target, "back");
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
fn shadowed<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    text: &str,
    at: Point,
    alignment: Alignment,
) {
    for (offset, color) in [(1, Rgb565::BLACK), (0, Rgb565::WHITE)] {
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
fn shadowed_with<D: DrawTarget<Color = Rgb565>>(
    target: &mut D,
    text: &str,
    at: Point,
    font: UiFont<'static>,
    color: Rgb565,
) {
    for (offset, color) in [(1, Rgb565::BLACK), (0, color)] {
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

#[no_panic]
fn hint<D: DrawTarget<Color = Rgb565>>(target: &mut D, text: &str) {
    draw_text(
        target,
        text,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
