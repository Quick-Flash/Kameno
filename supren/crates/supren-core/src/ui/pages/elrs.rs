/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ExpressLRS pages: link status (`render_status`) and the module's own
//! configuration tree (`render_config`, the `elrs.lua` equivalent).

use supren_no_panic::no_panic;

use crate::crsf::{ArmState, Field, FieldKind, LinkState, command_status};
use crate::elrs_menu::{Command, ElrsMenu};
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::pages::widgets::{self, Font, Window};
use crate::ui::theme::theme;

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
    pub(super) fn put(&mut self, text: &str) -> &mut Self {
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
    pub(super) fn put_u32(&mut self, value: u32) -> &mut Self {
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

/// Warning text worth showing: flags above "connected" (bit 0) and bit 1.
#[no_panic]
fn warning(menu: &ElrsMenu) -> Option<&[u8]> {
    (menu.flags > 3 && !menu.message().is_empty()).then(|| menu.message())
}

/// Status page items: the channels and settings buttons, then the
/// header's Back.
pub const STATUS_ITEMS: usize = 3;
pub const STATUS_CHANNELS: usize = 0;
pub const STATUS_SETTINGS: usize = 1;
pub const STATUS_BACK: usize = 2;

/// A status page button at `x`, `w` wide: `locked` while armed.
#[no_panic]
fn settings_button<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    win: Window,
    (x, w, label): (i32, i32, &str),
    focused: bool,
    locked: bool,
) {
    let t = theme();
    let (y, h) = (268, 30);
    if focused {
        widgets::focus_box(display, win, x, y, w, h, t.radius);
    } else {
        widgets::card(display, win, x, y, w, h);
    }
    let (font, ink, dim) = widgets::row_ink(focused);
    let ink = if locked && !(focused && widgets::pressed()) {
        t.muted
    } else {
        ink
    };
    widgets::text(display, glyph_cache, win, font, (x + 8, y + 7), label, ink);
    let right = if locked { "locked" } else { ">" };
    widgets::text_right(
        display,
        glyph_cache,
        win,
        font,
        (x + w - 8, y + 7),
        right,
        dim,
    );
}

#[no_panic]
pub fn render_status<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    link: &LinkState,
    selected: usize,
    window_y0: i32,
    window_height: i32,
) {
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);

    let mut module = Line::new();
    if menu.has_device() {
        put_bytes(&mut module, menu.name());
        let (major, minor, rev) = menu.version;
        module
            .put(" ")
            .put_u32(u32::from(major))
            .put(".")
            .put_u32(u32::from(minor))
            .put(".")
            .put_u32(u32::from(rev));
    }
    // The header is the Back item, as on the list pages.
    let back = selected == STATUS_BACK;
    widgets::list_header(display, glyph_cache, win, "ELRS", back);
    let module_ink = if back && widgets::pressed() {
        t.on_accent
    } else {
        t.muted
    };
    widgets::text_right(
        display,
        glyph_cache,
        win,
        Font::Small,
        (223, 14),
        &module,
        module_ink,
    );
    let armed_now = link.arm == ArmState::Armed;
    settings_button(
        display,
        glyph_cache,
        win,
        (9, 110, "Channels"),
        selected == STATUS_CHANNELS,
        // Opens while armed too, to look; changes are locked there.
        false,
    );
    settings_button(
        display,
        glyph_cache,
        win,
        (121, 110, "Module"),
        selected == STATUS_SETTINGS,
        armed_now,
    );

    let armed = armed_now;
    let (state, state_color) = if !link.module_alive {
        ("NO MODULE", t.muted)
    } else if link.connected {
        ("CONNECTED", t.good)
    } else {
        ("NO RECEIVER", t.warn)
    };
    let arm_tag = match link.arm {
        ArmState::Armed => "ARMED",
        ArmState::Disarmed => "DISARMED",
        ArmState::NoSwitch => "NO ARM SWITCH",
        ArmState::Blocked => "THROTTLE LOW",
    };
    // Banner: link state, with the arm state on the right. Armed turns the
    // whole banner red.
    if armed {
        widgets::rect(display, win, (9, 36), 222, 26, t.radius, t.bad);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Bold,
            (17, 41),
            "ARMED",
            t.canvas,
        );
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            (223, 44),
            state,
            t.canvas,
        );
    } else {
        widgets::card(display, win, 9, 36, 222, 26);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Bold,
            (17, 41),
            state,
            state_color,
        );
        let tag_color = if link.arm == ArmState::Disarmed {
            t.muted
        } else {
            t.warn
        };
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            (223, 44),
            arm_tag,
            tag_color,
        );
    }

    if !link.module_alive {
        let mut search = Line::new();
        search
            .put("Searching at ")
            .put_u32(link.baud)
            .put(" baud...");
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (12, 70),
            &search,
            t.muted,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (12, 83),
            "Check the module is seated.",
            t.muted,
        );
        widgets::footer(
            display,
            glyph_cache,
            win,
            "Up/Down: choose",
            "Center: select",
        );
        return;
    }

    // Link quality and RSSI meters; empty without a receiver.
    let lq = if link.connected {
        u32::from(link.lq)
    } else {
        0
    };
    let lq_color = if lq >= 70 {
        t.good
    } else if lq >= 40 {
        t.warn
    } else {
        t.bad
    };
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (12, 74),
        "Link quality",
        t.muted,
    );
    let mut lq_text = Line::new();
    if link.connected {
        lq_text.put_u32(lq).put("%");
    } else {
        lq_text.put("--");
    }
    widgets::text_right(
        display,
        glyph_cache,
        win,
        Font::Big,
        (228, 66),
        &lq_text,
        lq_color,
    );
    widgets::meter(display, win, (9, 90), 222, 8, lq, lq_color);

    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (12, 112),
        "RSSI",
        t.muted,
    );
    let mut rssi_text = Line::new();
    let mut rssi_pct = 0;
    if link.connected {
        rssi_text.put("-").put_u32(u32::from(link.rssi)).put(" dBm");
        // -50 dBm and stronger is full, -130 dBm empty.
        rssi_pct = (130 - u32::from(link.rssi).min(130)).min(80) * 100 / 80;
    } else {
        rssi_text.put("--");
    }
    widgets::text_right(
        display,
        glyph_cache,
        win,
        Font::Body,
        (228, 109),
        &rssi_text,
        t.text,
    );
    widgets::meter(display, win, (9, 128), 222, 6, rssi_pct, t.accent);

    // Info grid.
    let mut rate = Line::new();
    if link.rate_hz == 0 {
        rate.put("-");
    } else {
        rate.put_u32(u32::from(link.rate_hz)).put(" Hz");
    }
    let mut baud = Line::new();
    baud.put_u32(link.baud);
    let mut firmware = Line::new();
    if menu.is_elrs {
        firmware.put("ExpressLRS");
    } else {
        firmware.put("Not ELRS");
    }
    let cells: [(&str, &str); 4] = [
        ("Rate", &rate),
        ("Baud", &baud),
        ("Firmware", &firmware),
        ("Arm", arm_tag),
    ];
    for (i, (label, value)) in cells.into_iter().enumerate() {
        let x = 9 + (i as i32 % 2) * 112;
        let y = 142 + (i as i32 / 2) * 37;
        widgets::card(display, win, x, y, 110, 34);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (x + 7, y + 4),
            label,
            t.muted,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Body,
            (x + 7, y + 16),
            value,
            t.text,
        );
    }

    if let Some(message) = warning(menu) {
        let mut line = Line::new();
        put_bytes(&mut line, message);
        widgets::outline(
            display,
            win,
            (9, 220),
            (222, 20),
            t.radius,
            t.warn,
            t.canvas,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (17, 224),
            &line,
            t.warn,
        );
    }
    if armed {
        widgets::footer(display, glyph_cache, win, "Settings locked while armed", "");
    } else {
        widgets::footer(
            display,
            glyph_cache,
            win,
            "Up/Down: choose",
            "Center: select",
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

/// The right-hand side of a settings row.
#[no_panic]
fn field_value(field: &Field<'_>, edit: Option<i32>) -> Line {
    let mut value = Line::new();
    match field.kind {
        FieldKind::Folder => {
            value.put(">");
        }
        FieldKind::Command { .. } => {
            value.put("[run]");
        }
        _ => {
            if edit.is_some() {
                value.put("< ");
            }
            put_value(&mut value, &field.kind, edit);
            if edit.is_some() {
                value.put(" >");
            }
        }
    }
    value
}

/// Width between a row's left text edge and its right-aligned value edge.
const ROW_TEXT_W: i32 = 223 - 17;
/// Space kept between a row's name and its value.
const ROW_GAP: i32 = 8;

/// First `max` characters of ASCII `text`.
#[no_panic]
fn clip(text: &str, max: usize) -> &str {
    text.get(..max.min(text.len())).unwrap_or(text)
}

/// Font and text for a settings row so name and value never overlap: drop
/// to the small font when the row's own font is too wide, then shorten the
/// value to the row and the name to what is left (scrolling it if focused).
#[no_panic]
fn fit_row<'a>(
    font: Font,
    name: &'a str,
    value: &'a str,
    focused: bool,
) -> (Font, &'a str, &'a str) {
    let font = if font.width(name) + ROW_GAP + font.width(value) > ROW_TEXT_W {
        Font::Small
    } else {
        font
    };
    let char_w = font.char_width().max(1);
    let value = clip(value, (ROW_TEXT_W / char_w) as usize);
    let room = (ROW_TEXT_W - ROW_GAP - font.width(value)).max(0) / char_w;
    let name = if focused {
        widgets::scroll_text(name, room as usize)
    } else {
        clip(name, room as usize)
    };
    (font, name, value)
}

/// Extra top offset that centres `font` where a 16 px row font would sit.
#[no_panic]
fn font_drop(font: Font) -> i32 {
    if matches!(font, Font::Small) { 2 } else { 0 }
}

#[no_panic]
pub fn render_config<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    link: &LinkState,
    (folder, edit): (u8, Option<(u8, i32)>),
    selected: usize,
    (window_y0, window_height): (i32, i32),
) {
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
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    let mut title = Line::new();
    if folder != 0 && !menu.folder_name().is_empty() {
        put_bytes(&mut title, menu.folder_name());
    } else {
        title.put("ELRS settings");
    }
    // The last item, Back, is the header.
    let rows = item_count(menu, folder, link).saturating_sub(1);
    widgets::list_header(display, glyph_cache, win, &title, selected == rows);
    let visible = rows.min(widgets::LIST_ROWS);
    let first = widgets::list_first(selected, rows);
    widgets::list_card(display, win, first, visible, selected);
    let shown = |i: usize| (first..first + visible).contains(&i);
    // (row top, row height, text top) of row `i` when it is in this strip.
    let row = |i: usize| {
        let y = widgets::list_row_y(i, first, selected);
        let h = widgets::list_row_h(i, selected);
        (shown(i) && y < window_y0 + window_height && y + h > window_y0)
            .then(|| (y, h, widgets::row_text_top(y, i == selected)))
    };

    let mut index = 0;
    for (id, field) in menu.visible(folder) {
        if let Some((y, h, top)) = row(index) {
            let value = edit.filter(|&(edit_id, _)| edit_id == id).map(|e| e.1);
            let editing = value.is_some();
            let focused = index == selected;
            if focused {
                widgets::list_focus(display, win, y, h);
            }
            let (font, ink, dim) = widgets::row_ink(focused);
            let mut name = Line::new();
            put_bytes(&mut name, field.name);
            let value = field_value(&field, value);
            let (font, name_text, value_text) = fit_row(font, &name, &value, focused);
            // Small text sits lower to stay centred in the 16 px row.
            let top = top + font_drop(font);
            widgets::text(display, glyph_cache, win, font, (17, top), name_text, ink);
            let value_color = match field.kind {
                _ if focused && widgets::pressed() => ink,
                FieldKind::Command { .. } => t.warn,
                _ if editing => t.accent,
                _ => dim,
            };
            widgets::text_right(
                display,
                glyph_cache,
                win,
                font,
                (223, top),
                value_text,
                value_color,
            );
        }
        index += 1;
    }
    for (present, label) in [
        (menu.has_previous(), "Previous page"),
        (menu.has_next(), "Next page"),
    ] {
        if !present {
            continue;
        }
        if let Some((y, h, top)) = row(index) {
            if index == selected {
                widgets::list_focus(display, win, y, h);
            }
            let (font, ink, _) = widgets::row_ink(index == selected);
            widgets::text(display, glyph_cache, win, font, (17, top), label, ink);
        }
        index += 1;
    }
    if let Some(notice) = notice(menu, link)
        && let Some((y, h, top)) = row(index)
    {
        if index == selected {
            widgets::list_focus(display, win, y, h);
        }
        let mut line = Line::new();
        let color = match notice {
            Notice::Searching => {
                line.put("Searching for module");
                t.muted
            }
            Notice::Armed => {
                line.put("Disarm to configure");
                t.bad
            }
            Notice::Failed => {
                line.put("Request failed; reopen");
                t.warn
            }
            Notice::Loading { done, total } => {
                line.put("Loading ")
                    .put_u32(u32::from(done))
                    .put("/")
                    .put_u32(u32::from(total));
                t.muted
            }
        };
        let (font, ink, _) = widgets::row_ink(index == selected);
        let color = if index == selected { ink } else { color };
        widgets::text(display, glyph_cache, win, font, (17, top), &line, color);
    }
    if edit.is_some() {
        widgets::footer(display, glyph_cache, win, "<> adjust", "Center: save");
    } else {
        widgets::footer(display, glyph_cache, win, "Up/Down: choose", "Center: edit");
    }
}

/// A running module command (such as Bind) as a dialog: the module's
/// message and what the buttons do.
#[no_panic]
fn render_command<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    menu: &ElrsMenu,
    command: &Command,
    window_y0: i32,
    window_height: i32,
) {
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::header(display, glyph_cache, win, "ELRS settings");

    let mut title = Line::new();
    if let Some(field) = menu.field(command.field) {
        put_bytes(&mut title, field.name);
    }
    let mut info = Line::new();
    put_bytes(&mut info, command.info());
    widgets::outline(
        display,
        win,
        (19, 80),
        (202, 92),
        t.radius,
        t.warn,
        t.surface,
    );
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Bold,
        (29, 88),
        &title,
        t.warn,
    );
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (29, 110),
        &info,
        t.text,
    );
    match command.status {
        command_status::ASK_CONFIRM => {
            widgets::rect(display, win, (29, 140), 86, 22, t.radius - 2, t.warn);
            let cx = 29 + (86 - Font::Small.width("Center: OK")) / 2;
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                (cx, 145),
                "Center: OK",
                t.canvas,
            );
            widgets::outline(
                display,
                win,
                (125, 140),
                (86, 22),
                t.radius - 2,
                t.line,
                t.surface,
            );
            let bx = 125 + (86 - Font::Small.width("Back: cancel")) / 2;
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                (bx, 145),
                "Back: cancel",
                t.text,
            );
        }
        command_status::EXECUTING => {
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                (29, 145),
                "Running...",
                t.muted,
            );
            widgets::footer(display, glyph_cache, win, "", "Back: cancel");
        }
        _ => {
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                (29, 145),
                "Working...",
                t.muted,
            );
        }
    }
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
        assert_eq!(field_value(&field, None).as_str(), "25mW");
        assert_eq!(field_value(&field, Some(2)).as_str(), "< 100mW >");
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
        assert_eq!(field_value(&float, None).as_str(), "-0.5");
    }
}
