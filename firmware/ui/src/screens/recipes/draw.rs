/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A round button with a minus or plus.
fn sign(c: &mut Canvas<'_>, r: Rect, plus: bool, pressed: bool) {
    let (cx, cy) = r.center();
    c.circle(
        cx,
        cy,
        r.w / 2,
        if pressed {
            theme::ACCENT
        } else {
            theme::CARD_HI
        },
        255,
    );
    let color = if pressed {
        theme::ON_ACCENT
    } else {
        theme::TEXT
    };
    c.fill_rect(Rect::new(cx - 10, cy - 2, 20, 4), color);
    if plus {
        c.fill_rect(Rect::new(cx - 2, cy - 10, 4, 20), color);
    }
}

/// A line `w` thick from `a` to `b` (two triangles).
fn stroke(c: &mut Canvas<'_>, a: (f32, f32), b: (f32, f32), w: f32, color: Color) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = crate::sqrt(dx * dx + dy * dy).max(1.0);
    let (nx, ny) = (-dy / len * w / 2.0, dx / len * w / 2.0);
    let (a0, a1) = ((a.0 + nx, a.1 + ny), (a.0 - nx, a.1 - ny));
    let (b0, b1) = ((b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny));
    c.triangle([a0, a1, b0], color);
    c.triangle([a1, b1, b0], color);
}

/// A tick mark `s` across, centred on (cx, cy).
fn tick(c: &mut Canvas<'_>, cx: i32, cy: i32, s: f32, color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    let mid = (x - s * 0.12, y + s * 0.3);
    stroke(c, (x - s * 0.45, y), mid, s * 0.2, color);
    stroke(c, mid, (x + s * 0.45, y - s * 0.35), s * 0.2, color);
}

/// A round tick box: empty, or filled and ticked.
fn tick_box(c: &mut Canvas<'_>, cx: i32, cy: i32, radius: i32, ticked: bool) {
    if ticked {
        c.circle(cx, cy, radius, theme::ACCENT, 255);
        tick(c, cx, cy, radius as f32 * 1.3, theme::ON_ACCENT);
    } else {
        c.ring(cx, cy, radius, 2, theme::MUTED);
    }
}

/// The pictures loaded for what is on screen, upright RGB565, a row after
/// another.
#[derive(Default)]
pub struct Pictures<'a> {
    /// For each tile ([`Book::on_tile`]), [`shelf::THUMB`] in size.
    pub tiles: [Option<&'a [u16]>; PAGE],
    /// For the quick look ([`Book::looking`]), [`LOOK_PICTURE`] in size.
    pub look: Option<&'a [u16]>,
}

pub fn draw(c: &mut Canvas<'_>, b: &Book, pictures: &Pictures<'_>, now_ms: u32, pressed: Option<Target>) {
    if b.editing {
        let draft = match pressed {
            Some(Target::Draft(t)) => Some(t),
            _ => None,
        };
        b.draft.draw(
            c,
            draft,
            pressed == Some(Target::Back),
            b.armed == Armed::Delete,
        );
    } else if b.open {
        draw_recipe(c, b, now_ms, pressed);
    } else if let Some(i) = b.looking() {
        draw_look(c, b, i, pictures.look, pressed);
    } else {
        draw_list(c, b, &pictures.tiles, pressed);
    }
    c.stops(targets(b).map(|(t, r)| match t {
        Target::Tag(row) => shelf::stop(row, r),
        Target::Recipe(_) => Stop::item(r, 1),
        Target::Up | Target::Down => Stop::scroll(r, 1, t == Target::Up),
        Target::Ingredient(_) => Stop::item(r, 2),
        Target::MoreUp | Target::MoreDown => Stop::scroll(r, 2, t == Target::MoreUp),
        Target::Draft(edit::Target::Row(_)) => Stop::item(r, 3),
        Target::Draft(d @ (edit::Target::Up | edit::Target::Down)) => Stop::scroll(r, 3, d == edit::Target::Up),
        _ => Stop::button(r),
    }));
}

/// What a recipe is, to decide on it: picture, notes, ingredients.
fn draw_look(c: &mut Canvas<'_>, b: &Book, i: usize, picture: Option<&[u16]>, pressed: Option<Target>) {
    let r = b.looked_at();
    let steps = r.steps().count();
    let minutes = r.steps().filter_map(duration).sum::<u32>().div_ceil(60);
    let at = b.shown().position(|s| s == i).unwrap_or(0) + 1;
    let mut buf = [0u8; 80];
    let mut w = Text { buf: &mut buf, len: 0 };
    {
        use core::fmt::Write;
        let _ = write!(w, "{at} of {}  -  {steps} step{}", b.shown().count(), if steps == 1 { "" } else { "s" });
        let _ = match (minutes / 60, minutes % 60) {
            (0, 0) => Ok(()),
            (0, m) => write!(w, "  -  timers {m} min"),
            (h, 0) => write!(w, "  -  timers {h} h"),
            (h, m) => write!(w, "  -  timers {h} h {m} min"),
        };
    }
    let Text { buf, len } = w;
    widgets::top_bar(c, "", core::str::from_utf8(&buf[..len]).unwrap_or(""), pressed == Some(Target::Back));
    c.text_fit(&TITLE, 116, 62, COOK.x - 132, theme::TEXT, r.title);
    shelf::draw_picture(c, LOOK, picture, r.title);

    let notes = r.notes().filter(|l| tags_line(l).is_none());
    let (x, width) = (BEFORE.right() + 16, AFTER.x - BEFORE.right() - 32);
    for (k, line) in notes.flat_map(|l| wrap(&BODY, l, width)).take(3).enumerate() {
        let w = BODY.width(line).min(width);
        c.text_fit(&BODY, x + (width - w) / 2, LOOK.bottom() + 44 + k as i32 * 34, width, theme::TEXT, line);
    }

    c.round_rect(LOOK_LIST, 20, theme::CARD, 255);
    let x = LOOK_LIST.x + PAD;
    c.text(&LABEL, x, LOOK_LIST.y + 40, theme::ACCENT, "Ingredients");
    // Each ingredient's first line has a dot.
    let lines = r.entries(Section::Ingredients).flat_map(|(part, l)| {
        wrap(&BODY, l, LOOK_LIST.w - 2 * PAD - 20).enumerate().map(move |(k, text)| (k == 0 && !part, part, text))
    });
    let count = lines.clone().count();
    let fit = if count > LOOK_ROWS { LOOK_ROWS - 1 } else { LOOK_ROWS };
    let base = |k: usize| LOOK_LIST.y + 82 + k as i32 * 35;
    for (k, (first, part, text)) in lines.clone().take(fit).enumerate() {
        if first {
            c.circle(x + 5, base(k) - 8, 4, theme::ACCENT, 255);
        }
        let (x, color) = if part { (x, theme::ACCENT) } else { (x + 20, theme::TEXT) };
        c.text_fit(&BODY, x, base(k), LOOK_LIST.w - 2 * PAD - 20, color, text);
    }
    if count > fit {
        let more = lines.skip(fit).filter(|(first, ..)| *first).count();
        let mut buf = [0; 24];
        let more = if more == 0 { "..." } else { format(&mut buf, format_args!("{more} more")) };
        c.text(&BODY, x + 20, base(fit), theme::MUTED, more);
    } else if count == 0 {
        c.text(&BODY, x, base(0), theme::MUTED, "None listed");
    }

    for (t, area) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::Cook => {
                let label = if b.is_cooking(i) {
                    "Keep cooking"
                } else if b.armed == Armed::Cook {
                    "Stop timers?"
                } else {
                    "Cook this"
                };
                widgets::button(c, area, label, Kind::Primary, down);
            }
            Target::Before | Target::After => {
                let (cx, cy) = area.center();
                c.round_rect(area, 14, if down { theme::CARD_HI } else { theme::CARD }, 255);
                let s = if t == Target::After { 1.0 } else { -1.0 };
                let (x, y) = (cx as f32, cy as f32);
                c.triangle([(x + s * 12.0, y), (x - s * 8.0, y - 13.0), (x - s * 8.0, y + 13.0)], theme::TEXT);
            }
            _ => {}
        }
    }
}

fn draw_list(c: &mut Canvas<'_>, b: &Book, pictures: &[Option<&[u16]>; PAGE], pressed: Option<Target>) {
    let total = b.shown().count();
    let mut sub = [0u8; 48];
    let subtitle = match (b.count, total) {
        (0, _) => "Tap a recipe to look at it",
        (_, 1) => "1 recipe",
        (_, n) => format(&mut sub, format_args!("{n} recipes")),
    };
    widgets::top_bar(c, "", subtitle, pressed == Some(Target::Back));
    let room = if b.filter != 0 { CHANGE.x } else { NEW.x };
    c.text_fit(&TITLE, 116, 62, room - 136, theme::TEXT, b.tag_shown().unwrap_or("Recipes"));
    for (t, r) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::New => widgets::button(c, r, "New recipe", Kind::Primary, down),
            Target::Change => widgets::button(c, r, "Change", Kind::Normal, down),
            Target::Tag(Side::At(i)) => {
                let tag = i.checked_sub(1).filter(|&t| t < b.tag_count);
                let bit = tag.map_or(0, |t| 1u32 << t);
                let look = match (i, tag) {
                    (1.., None) => Look::New,
                    _ if bit == b.filter => Look::On,
                    _ => Look::Plain,
                };
                let (name, count) = match (i, tag) {
                    (0, _) => ("All recipes", Some(b.count)),
                    (_, Some(t)) => (b.tag(t), Some(b.recipe_tags[..b.count].iter().filter(|m| **m & bit != 0).count())),
                    (_, None) => ("+ New tag", None),
                };
                if i == 1 && b.row < 1 {
                    shelf::part(c, r);
                }
                shelf::draw_row(c, r, name, count, look, down);
            }
            Target::Recipe(i) => {
                let Some(index) = b.on_tile(i) else {
                    continue;
                };
                let mut buf = [0; NAME_MAX];
                let cooking = b.is_cooking(index);
                let tile = Tile {
                    name: display_name(b.name(index), &mut buf),
                    note: if cooking { "Cooking now" } else { "" },
                    picture: pictures[i],
                    on: cooking,
                    tick: false,
                };
                shelf::draw_tile(c, r, &tile, down);
            }
            Target::Up | Target::Tag(Side::Up) => widgets::scroll_button(c, r, true, down),
            Target::Down | Target::Tag(Side::Down) => widgets::scroll_button(c, r, false, down),
            _ => {}
        }
    }
    let note = if !b.message.is_empty() {
        b.message
    } else if b.count == 0 {
        "No recipes yet: tap New recipe, or send some from the app."
    } else {
        ""
    };
    if !note.is_empty() {
        c.text(&BODY, 512 - BODY.width(note) / 2, 320, theme::MUTED, note);
    }
}

fn draw_recipe(c: &mut Canvas<'_>, b: &Book, now_ms: u32, pressed: Option<Target>) {
    let r = b.recipe();
    let steps = r.steps().count();
    let done = (0..steps).filter(|&s| bit(b.done, s)).count();
    let mut sub = [0u8; 40];
    let subtitle = match steps {
        0 => "No steps",
        n if done == n => format(&mut sub, format_args!("All {n} steps done")),
        n => format(
            &mut sub,
            format_args!("Step {} of {n}, {done} done", b.step + 1),
        ),
    };
    widgets::top_bar(c, "", subtitle, pressed == Some(Target::Back));
    let pictures = b.cooking_pictures();
    let title_end = if pictures > 0 { PICTURES.x } else { START_OVER.x };
    c.text_fit(&TITLE, 116, 62, title_end - 132, theme::TEXT, r.title);

    // Ingredients.
    let (list, card) = b.cards();
    let lower = b.lower();
    c.round_rect(list, 20, theme::CARD, 255);
    let items = rows(r, b.part).filter(|l| l.first).filter_map(|l| l.item);
    let total = items.clone().count();
    let got = items.filter(|&i| bit(b.got, i)).count();
    let x = list.x + PAD;
    let end = x + c.text(&LABEL, x, list.y + 40, theme::ACCENT, "Ingredients");
    if total > 0 {
        let mut buf = [0; 16];
        c.text(
            &SMALL,
            end + 12,
            list.y + 40,
            theme::MUTED,
            format(&mut buf, format_args!("{got} of {total}")),
        );
    }
    let scaling = b.scale != 0;
    for (i, line) in rows(r, b.part).skip(b.more).take(b.fit()).enumerate() {
        let area = row(i, lower);
        let base = area.y + 26;
        let Some(item) = line.item else {
            c.text(&BODY, x, base, if line.part { theme::ACCENT } else { theme::TEXT }, line.text);
            continue;
        };
        if pressed == Some(Target::Ingredient(item)) {
            c.fill_rect(
                Rect::new(area.x + 8, area.y, area.w - 16, area.h),
                theme::CARD_HI,
            );
        }
        let ticked = bit(b.got, item);
        let color = if ticked { theme::MUTED } else { theme::TEXT };
        let tx = x + 36;
        // Scaled, the amount is swapped in where the written one was.
        let mut buf = [0; 24];
        let (amount, rest) = match amount(line.text).filter(|_| scaling && line.first) {
            Some((_, _, rest)) => (scaled(line.text, b.scaling(), &mut buf).0, rest),
            None => ("", line.text),
        };
        if line.first {
            tick_box(c, x + 12, area.y + ROW_H / 2, 12, ticked);
        }
        let mut w = 0;
        if !amount.is_empty() {
            w = c.text(&BODY, tx, base, if ticked { theme::MUTED } else { theme::ACCENT }, amount);
            w += BODY.width(" ");
        }
        w += c.text(&BODY, tx + w, base, color, rest);
        if ticked && w > 0 {
            c.fill_rect(Rect::new(tx, base - 9, w, 2), theme::MUTED);
        }
    }
    if rows(r, b.part).next().is_none() {
        c.text(&BODY, x, ROWS_Y + lower + 26, theme::MUTED, "None listed");
    }
    if total > 0 {
        let label = SCALE_NAMES[(b.scale + 1) as usize];
        let between = Rect::new(
            SMALLER.right(),
            SMALLER.y,
            BIGGER.x - SMALLER.right(),
            SMALLER.h,
        );
        c.text_centered(
            &SMALL,
            between,
            if scaling { theme::ACCENT } else { theme::MUTED },
            label,
        );
    }

    // The step.
    c.round_rect(card, 20, theme::CARD, 255);
    if let Some(part) = b.step_label() {
        c.text_fit(&BODY, card.x + PAD, card.y + PAD + BODY.ascent, card.w - 2 * PAD - 60, theme::ACCENT, part);
    }
    let (page, last) = b.step_page();
    let finished = bit(b.done, b.step);
    let color = if finished { theme::MUTED } else { theme::TEXT };
    let lines = wrap(page.font, b.step_text(), page.width).skip(b.line.min(last)).take(page.lines);
    for (i, line) in lines.enumerate() {
        c.text(page.font, card.x + PAD, page.top + page.font.ascent + i as i32 * page.line_h, color, line);
    }
    // The step's number is ticked too: a long step has no room here.
    if finished && last == 0 {
        tick_box(c, card.right() - 34, card.y + 34, 16, true);
    }
    let secs = b.step_secs(b.step);
    let has_timer = targets(b).any(|(t, _)| t == Target::StepTimer);
    if steps > 0 && !has_timer {
        let note = if b.timer_for(b.step).is_none() && secs > 0 {
            "3 timers running"
        } else {
            "No timer"
        };
        c.text_centered(&BODY, STEP_TIMER, theme::MUTED, note);
    }

    for (t, area) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::StartOver => {
                let (label, kind) = if b.armed == Armed::StartOver {
                    ("Sure?", Kind::Primary)
                } else {
                    ("Start over", Kind::Quiet)
                };
                widgets::button(c, area, label, kind, down);
            }
            Target::Edit => widgets::button(c, area, "Change", Kind::Normal, down),
            Target::Pictures => {
                let mut buf = [0; 16];
                let label = format(&mut buf, format_args!("Photos {pictures}"));
                widgets::button(c, area, label, Kind::Normal, down);
            }
            Target::Part(i) => {
                let name = i.checked_sub(1).map_or("All", |i| r.parts().nth(i).unwrap_or(""));
                let on = i == b.part;
                let back = if on { theme::ACCENT } else if down { theme::CARD_HI } else { theme::CARD };
                c.round_rect(area, area.h / 2, back, 255);
                let w = BODY.width(name).min(area.w - 24);
                let color = if on { theme::ON_ACCENT } else { theme::TEXT };
                c.text_fit(&BODY, area.x + (area.w - w) / 2, area.y + 32, area.w - 24, color, name);
            }
            Target::Smaller | Target::Less => sign(c, area, false, down),
            Target::Bigger | Target::More => sign(c, area, true, down),
            Target::MoreUp | Target::StepUp => widgets::scroll_button(c, area, true, down),
            Target::MoreDown | Target::StepDown => widgets::scroll_button(c, area, false, down),
            Target::Prev => widgets::button(c, area, "Back", Kind::Normal, down),
            Target::Next => widgets::button(c, area, "Next", Kind::Normal, down),
            Target::Dot(s) => {
                let (cx, cy) = area.center();
                if bit(b.done, s) {
                    c.circle(cx, cy, DOT / 2, theme::ACCENT_DIM, 255);
                    tick(c, cx, cy, 20.0, theme::ACCENT);
                } else {
                    c.circle(
                        cx,
                        cy,
                        DOT / 2,
                        if down { theme::CARD_HI } else { theme::CARD },
                        255,
                    );
                    let mut buf = [0; 8];
                    let n = format(&mut buf, format_args!("{}", s + 1));
                    c.text_centered(
                        &SMALL,
                        area,
                        if s == b.step {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        },
                        n,
                    );
                }
                if s == b.step {
                    c.ring(cx, cy, DOT / 2, 3, theme::ACCENT);
                }
            }
            Target::Done => {
                let (label, kind) = if finished {
                    ("Undo", Kind::Normal)
                } else {
                    ("Done", Kind::Primary)
                };
                widgets::button(c, area, label, kind, down);
            }
            Target::StepTimer => match b.timer_for(b.step).map(|i| b.timers[i]) {
                Some(timer) if timer.rung(now_ms) => ringing(c, area, now_ms, "Stop"),
                Some(timer) => {
                    c.round_rect(
                        area,
                        area.h / 2,
                        if down {
                            theme::CARD_HI
                        } else {
                            theme::ACCENT_DIM
                        },
                        255,
                    );
                    let (mut buf, mut out) = ([0; 16], [0; 32]);
                    let label = format(
                        &mut out,
                        format_args!("{}  Stop", clock(left(timer, now_ms), &mut buf)),
                    );
                    c.text_centered(&LABEL, area, theme::TEXT, label);
                }
                None => {
                    let mut buf = [0; 24];
                    widgets::button(c, area, timer_label(secs, &mut buf), Kind::Normal, down);
                }
            },
            Target::Chip(i) => {
                let timer = b.timers[i];
                let mut buf = [0; 16];
                let name = format(&mut buf, format_args!("Step {}", timer.step));
                if timer.rung(now_ms) {
                    ringing(c, area, now_ms, name);
                    continue;
                }
                let here = timer.step() == Some(b.step);
                c.round_rect(
                    area,
                    16,
                    if down || here {
                        theme::CARD_HI
                    } else {
                        theme::CARD
                    },
                    255,
                );
                c.text(&SMALL, area.x + 12, area.y + 24, theme::MUTED, name);
                let mut buf = [0; 16];
                let time = clock(left(timer, now_ms), &mut buf);
                let font = if LABEL.width(time) <= area.w - 20 {
                    &LABEL
                } else {
                    &BODY
                };
                c.text(font, area.x + 12, area.y + 54, theme::TEXT, time);
            }
            _ => {}
        }
    }
}

/// A timer that has run out: flashes each half second until tapped.
fn ringing(c: &mut Canvas<'_>, r: Rect, now_ms: u32, label: &str) {
    let on = now_ms / 500 % 2 == 0;
    c.round_rect(r, 16, if on { theme::DANGER } else { theme::CARD_HI }, 255);
    c.text_centered(&LABEL, r, theme::TEXT, label);
}
