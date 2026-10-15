/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ExpressLRS pages: link status (`render_status`) and the module's own
//! configuration tree (`render_config`, the `elrs.lua` equivalent).

use supren_no_panic::no_panic;

use embedded_graphics::prelude::*;
use matrix_gui::animation::ANIM_SCALE;

use crate::crsf::{ArmState, Field, FieldKind, LinkState, command_status};
use crate::elrs_menu::{Command, ElrsMenu};
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, CENTER_Y, FONT_LARGE_BASELINE, FONT_LARGE_H, ITEM_MARGIN, LEFT_X, ROW_HEIGHT,
};

const DATA_TOP: i32 = 66;
const LINE_H: i32 = 18;

pub struct Line {
    bytes: [u8; 48],
    len: usize,
}
impl Default for Line {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}
impl Line {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            bytes: [0; 48],
            len: 0,
        }
    }
    #[no_panic]
    fn byte(&mut self, byte: u8) {
        if let Some(dst) = self.bytes.get_mut(self.len) {
            *dst = byte;
            self.len += 1;
        } else if let Some(tail) = self.bytes.get_mut(45..) {
            tail.fill(b'.');
        }
    }
    #[no_panic]
    fn put(&mut self, text: &str) -> &mut Self {
        for byte in text.bytes() {
            self.byte(if byte.is_ascii() { byte } else { b'?' });
        }
        self
    }
    #[no_panic]
    fn put_u32_zero_padded(&mut self, mut value: u32, width: usize) -> &mut Self {
        let mut digits = [b'0'; 10];
        let mut count = 0;
        for dst in digits.iter_mut().rev() {
            *dst = b'0' + (value % 10) as u8;
            value /= 10;
            count += 1;
            if value == 0 {
                break;
            }
        }
        for _ in count..width.min(10) {
            self.byte(b'0');
        }
        if let Some(text) = digits.get(10 - count..) {
            for &byte in text {
                self.byte(byte);
            }
        }
        self
    }
    #[no_panic]
    fn put_u32(&mut self, value: u32) -> &mut Self {
        self.put_u32_zero_padded(value, 0)
    }
    #[no_panic]
    fn put_i32(&mut self, value: i32) -> &mut Self {
        if value < 0 {
            self.byte(b'-');
        }
        self.put_u32(value.unsigned_abs())
    }
    #[no_panic]
    pub fn as_str(&self) -> &str {
        // SAFETY: every insertion stores ASCII; len advances only on success.
        unsafe { core::str::from_utf8_unchecked(self.bytes.get(..self.len).unwrap_or_default()) }
    }
}
impl core::ops::Deref for Line {
    type Target = str;
    #[no_panic]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

/// Module text is not guaranteed ASCII; draw only what the fonts have.
#[no_panic]
fn put_bytes(out: &mut Line, bytes: &[u8]) {
    for &byte in bytes {
        out.byte(if (0x20..0x7F).contains(&byte) {
            byte
        } else {
            b'?'
        });
    }
}

#[no_panic]
fn draw<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    text: &str,
    large: bool,
    y: i32,
    window_y0: i32,
    window_height: i32,
) {
    let (font_id, char_w) = if large {
        (common::FONT_LARGE_ID, common::FONT_LARGE_CHAR_W)
    } else {
        (common::FONT_SMALL_ID, common::FONT_SMALL_CHAR_W)
    };
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        font_id,
        text,
        Point::new(LEFT_X, y),
        char_w,
        common::TEXT_COLOR,
    );
}

/// Warning text worth showing: flags above "connected" (bit 0) and bit 1.
#[no_panic]
fn warning(menu: &ElrsMenu) -> Option<&[u8]> {
    (menu.flags > 3 && !menu.message().is_empty()).then(|| menu.message())
}

#[no_panic]
pub fn render_status<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    link: &LinkState,
    window_y0: i32,
    window_height: i32,
) {
    common::render_static_strip(display, glyph_cache, "ELRS", window_y0, window_height);

    let mut lines: [Line; 8] = Default::default();
    {
        let line = &mut lines[0];
        line.put("Module  ");
        if menu.has_device() {
            put_bytes(line, menu.name());
        } else {
            line.put("none");
        }
    }
    if menu.has_device() {
        let (major, minor, rev) = menu.version;
        lines[1]
            .put("Version ")
            .put_u32(u32::from(major))
            .put(".")
            .put_u32(u32::from(minor))
            .put(".")
            .put_u32(u32::from(rev));
        if !menu.is_elrs {
            lines[1].put(" (not ELRS)");
        }
    }
    lines[2].put("Link    ").put(if !link.module_alive {
        "no module"
    } else if link.connected {
        "connected"
    } else {
        "no receiver"
    });
    lines[3].put("Rate    ");
    if link.rate_hz == 0 {
        lines[3].put("-");
    } else {
        lines[3].put_u32(u32::from(link.rate_hz)).put(" Hz");
    }
    lines[3].put("  Baud ").put_u32(link.baud);
    if link.connected {
        lines[4]
            .put("LQ      ")
            .put_u32(u32::from(link.lq))
            .put("%  RSSI -")
            .put_u32(u32::from(link.rssi))
            .put(" dBm");
    }
    lines[5].put("Arm     ").put(match link.arm {
        ArmState::Armed => "ARMED",
        ArmState::Disarmed => "disarmed",
        ArmState::NoSwitch => "set arm switch",
        ArmState::Blocked => "throttle low, flip",
    });
    if let Some(message) = warning(menu) {
        put_bytes(&mut lines[6], message);
    }
    lines[7].put("Center: module settings");

    for (index, line) in lines.iter().enumerate() {
        draw(
            display,
            glyph_cache,
            line,
            false,
            DATA_TOP + index as i32 * LINE_H,
            window_y0,
            window_height,
        );
    }
}

/// Row after the shown fields that is not a field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Searching,
    Armed,
    Loading { done: u8, total: u8 },
    Failed,
}

#[no_panic]
pub fn notice(menu: &ElrsMenu, link: &LinkState) -> Option<Notice> {
    if link.arm == ArmState::Armed {
        Some(Notice::Armed)
    } else if !menu.has_device() {
        Some(Notice::Searching)
    } else {
        menu.loading()
            .map(|done| Notice::Loading {
                done,
                total: menu.field_count(),
            })
            .or_else(|| menu.error.map(|_| Notice::Failed))
    }
}

/// Fields, then an optional notice, then Back.
#[no_panic]
pub fn item_count(menu: &ElrsMenu, folder: u8, link: &LinkState) -> usize {
    menu.visible(folder).count()
        + usize::from(menu.has_previous())
        + usize::from(menu.has_next())
        + usize::from(notice(menu, link).is_some())
        + 1
}

/// Option `index` of a `;`-separated list.
#[no_panic]
pub fn option(options: &[u8], index: u8) -> &[u8] {
    options
        .split(|&byte| byte == b';')
        .nth(usize::from(index))
        .unwrap_or_default()
}

#[no_panic]
fn put_value(line: &mut Line, kind: &FieldKind<'_>, edit: Option<i32>) {
    match *kind {
        FieldKind::Select {
            options,
            value,
            unit,
        } => {
            let index = edit.map_or(value, |v| v as u8);
            put_bytes(line, option(options, index));
            put_bytes(line, unit);
        }
        FieldKind::Selection {
            label, value, unit, ..
        } => {
            if edit.is_none_or(|edit| edit == i32::from(value)) {
                put_bytes(line, label);
            } else {
                line.put("Loading...");
            }
            put_bytes(line, unit);
        }
        FieldKind::Int { value, unit, .. } => {
            line.put_i32(edit.unwrap_or(value));
            put_bytes(line, unit);
        }
        FieldKind::Float {
            value,
            precision,
            unit,
            ..
        } => {
            let scale = 10i32.saturating_pow(u32::from(precision.min(6)));
            let whole = value.checked_div(scale).unwrap_or(0);
            let frac = value.checked_rem(scale).unwrap_or(0).unsigned_abs();
            if value < 0 && whole == 0 {
                line.put("-");
            }
            line.put_i32(whole);
            if precision > 0 {
                line.put(".")
                    .put_u32_zero_padded(frac, usize::from(precision.min(6)));
            }
            put_bytes(line, unit);
        }
        FieldKind::Text { value } | FieldKind::Info { value } => put_bytes(line, value),
        FieldKind::Unknown(_) => {
            line.put("unsupported");
        }
        _ => {}
    }
}

/// One row: `Name: value`, `[Command]`, or `Folder >`. `edit` wraps the
/// pending value in `< >`.
#[no_panic]
pub fn field_line(field: &Field<'_>, edit: Option<i32>) -> Line {
    let mut line = Line::new();
    match field.kind {
        FieldKind::Folder => {
            put_bytes(&mut line, field.name);
            line.put(" >");
        }
        FieldKind::Command { .. } => {
            line.put("[");
            put_bytes(&mut line, field.name);
            line.put("]");
        }
        _ => {
            put_bytes(&mut line, field.name);
            line.put(if edit.is_some() { ": <" } else { ": " });
            put_value(&mut line, &field.kind, edit);
            if edit.is_some() {
                line.put(">");
            }
        }
    }
    line
}

#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn render_config<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    link: &LinkState,
    folder: u8,
    edit: Option<(u8, i32)>,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    window_y0: i32,
    window_height: i32,
) {
    let mut title = Line::new();
    if folder != 0 && !menu.folder_name().is_empty() {
        put_bytes(&mut title, menu.folder_name());
    } else {
        title.put("ELRS SETTINGS");
    }
    if let Some(command) = menu.command() {
        render_command(
            display,
            glyph_cache,
            menu,
            command,
            window_y0,
            window_height,
        );
        return;
    }
    let window_y1 = window_y0 + window_height;
    common::render_static_strip(display, glyph_cache, &title, window_y0, window_height);

    let row_y = |index: usize, selected_row: bool| {
        let pos = if selected_row {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let item_pos = index as i32 * ANIM_SCALE;
        CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32
    };
    let in_window = |y: i32| y + ITEM_MARGIN > window_y0 && y - ITEM_MARGIN < window_y1;

    let selected_y = row_y(selected, true);
    if in_window(selected_y) {
        common::draw_selection_bar_windowed(
            display,
            selected_y,
            FONT_LARGE_BASELINE,
            FONT_LARGE_H,
            window_y0,
            window_height,
        );
    }

    let mut index = 0;
    for (id, field) in menu.visible(folder) {
        let is_selected = index == selected;
        let y = row_y(index, is_selected);
        if in_window(y) {
            let value = edit.filter(|&(edit_id, _)| edit_id == id).map(|e| e.1);
            let line = field_line(&field, value);
            draw(
                display,
                glyph_cache,
                &line,
                is_selected,
                y,
                window_y0,
                window_height,
            );
        }
        index += 1;
    }
    for (shown, label) in [
        (menu.has_previous(), "Previous page"),
        (menu.has_next(), "Next page"),
    ] {
        if shown {
            let y = row_y(index, index == selected);
            if in_window(y) {
                draw(
                    display,
                    glyph_cache,
                    label,
                    index == selected,
                    y,
                    window_y0,
                    window_height,
                );
            }
            index += 1;
        }
    }
    if let Some(notice) = notice(menu, link) {
        let y = row_y(index, index == selected);
        if in_window(y) {
            let mut line = Line::new();
            match notice {
                Notice::Searching => {
                    line.put("Searching for module");
                }
                Notice::Armed => {
                    line.put("Disarm to configure");
                }
                Notice::Failed => {
                    line.put("Module request failed; reopen to retry");
                }
                Notice::Loading { done, total } => {
                    line.put("Loading ")
                        .put_u32(u32::from(done))
                        .put("/")
                        .put_u32(u32::from(total));
                }
            }
            draw(
                display,
                glyph_cache,
                &line,
                index == selected,
                y,
                window_y0,
                window_height,
            );
        }
        index += 1;
    }
    let y = row_y(index, index == selected);
    if in_window(y) {
        draw(
            display,
            glyph_cache,
            "Back",
            index == selected,
            y,
            window_y0,
            window_height,
        );
    }
}

#[no_panic]
fn render_command<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    command: &Command,
    window_y0: i32,
    window_height: i32,
) {
    let mut title = Line::new();
    if let Some(field) = menu.field(command.field) {
        put_bytes(&mut title, field.name);
    }
    common::render_static_strip(display, glyph_cache, &title, window_y0, window_height);

    let mut info = Line::new();
    put_bytes(&mut info, command.info());
    let hint = match command.status {
        command_status::ASK_CONFIRM => "Center: confirm  Back: cancel",
        command_status::EXECUTING => "Back: cancel",
        _ => "Working...",
    };
    draw(
        display,
        glyph_cache,
        &info,
        false,
        CENTER_Y,
        window_y0,
        window_height,
    );
    draw(
        display,
        glyph_cache,
        hint,
        false,
        CENTER_Y + ROW_HEIGHT * 2,
        window_y0,
        window_height,
    );
}

/// Next value when editing `kind` one step in `direction`: select skips
/// hidden (empty) options; integers clamp to their range.
#[no_panic]
pub fn step_value(kind: &FieldKind<'_>, value: i32, direction: i32) -> i32 {
    match *kind {
        FieldKind::Select { options, .. } => {
            let count = options.split(|&byte| byte == b';').count() as i32;
            let mut next = value;
            loop {
                next += direction;
                if next < 0 || next >= count {
                    return value;
                }
                if !option(options, next as u8).is_empty() {
                    return next;
                }
            }
        }
        FieldKind::Int { min, max, .. } => (value + direction).clamp(min, max.max(min)),
        _ => value,
    }
}

/// Editable kinds and their current value.
#[no_panic]
pub fn edit_start(kind: &FieldKind<'_>) -> Option<i32> {
    match *kind {
        FieldKind::Select { value, .. } | FieldKind::Selection { value, .. } => {
            Some(i32::from(value))
        }
        FieldKind::Int { value, .. } => Some(value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_step_skips_hidden_options_and_stops_at_ends() {
        let kind = FieldKind::Select {
            options: b"25Hz;;100Hz;250Hz",
            value: 0,
            unit: b"",
        };
        assert_eq!(step_value(&kind, 0, 1), 2);
        assert_eq!(step_value(&kind, 2, -1), 0);
        assert_eq!(step_value(&kind, 3, 1), 3);
        assert_eq!(step_value(&kind, 0, -1), 0);
    }

    #[test]
    fn lines() {
        let field = Field {
            parent: 0,
            hidden: false,
            name: b"Max Power",
            kind: FieldKind::Select {
                options: b"10;25;100",
                value: 1,
                unit: b"mW",
            },
        };
        assert_eq!(field_line(&field, None).as_str(), "Max Power: 25mW");
        assert_eq!(field_line(&field, Some(2)).as_str(), "Max Power: <100mW>");
        let float = Field {
            kind: FieldKind::Float {
                value: -5,
                min: -100,
                max: 100,
                precision: 1,
                step: 1,
                unit: b"",
            },
            ..field
        };
        assert_eq!(field_line(&float, None).as_str(), "Max Power: -0.5");
    }
}
