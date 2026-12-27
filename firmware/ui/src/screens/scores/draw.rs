/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

pub fn draw(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    match g.phase {
        Phase::Setup => draw_setup(c, g, pressed),
        Phase::Name(p) => draw_keyboard(c, g, usize::from(p), pressed),
        Phase::Play => draw_play(c, g, now_ms, pressed),
        Phase::Edit { round, player } => draw_pad(c, g, round, usize::from(player), pressed),
    }
    c.stops(targets(g).iter().map(|t| match t {
        Target::Cell { .. } if g.view == View::Rounds => Stop::item(rect(g, t), 1),
        Target::Earlier | Target::Later => Stop::scroll(rect(g, t), 1, t == Target::Earlier),
        _ => Stop::button(rect(g, t)),
    }));
}

fn draw_pad(c: &mut Canvas<'_>, g: &Game, round: u8, p: usize, pressed: Option<Target>) {
    let mut buf = [0u8; 12];
    let mut sub = [0u8; 24];
    widgets::top_bar(c, "Score", round_label(&mut sub, round, 0), pressed == Some(Target::Back));
    widgets::card(c, ENTRY);
    c.circle(ENTRY.x + 40, ENTRY.y + 46, 14, g.color(p), 255);
    c.text_fit(&LABEL, ENTRY.x + 68, ENTRY.y + 56, ENTRY.w - 90, theme::TEXT, g.name(p));
    c.text_centered(&HUGE, Rect::new(ENTRY.x, ENTRY.y + 84, ENTRY.w, 110), if g.entry_fresh { theme::MUTED } else { theme::TEXT }, number(&mut buf, g.entry, false));
    let total = g.total(p) - i32::from(g.round_score(usize::from(round), p)) + g.entry;
    let mut line = [0u8; 24];
    c.text_centered(&BODY, Rect::new(ENTRY.x, ENTRY.y + 206, ENTRY.w, 40), theme::MUTED, join(&mut line, "Total ", number(&mut buf, total, false)));
    let next = g.after_edit();
    let kind = if next.is_some() { Kind::Quiet } else { Kind::Primary };
    widgets::button(c, rect(g, Target::Save), "Done", kind, pressed == Some(Target::Save));
    if let Some(next) = next {
        widgets::button(c, SAVE_NEXT, join(&mut line, "Next: ", g.name(next)), Kind::Primary, pressed == Some(Target::SaveNext));
    }
    for i in 0..12 {
        let r = pad_key(i);
        let t = pad_target(i);
        let down = pressed == Some(t);
        c.round_rect(r, 16, if down { theme::ACCENT } else if i < 9 || i == 10 { theme::CARD_HI } else { theme::CARD }, 255);
        let label = match t {
            Target::Digit(d) => core::str::from_utf8(core::slice::from_ref(&KEYS[if d == 0 { 9 } else { usize::from(d) - 1 }])).unwrap_or(""),
            Target::Negate => "+/-",
            _ => "Delete",
        };
        c.text_centered(if i < 9 || i == 10 { &TITLE } else { &LABEL }, r, theme::TEXT, label);
    }
}

/// `a` then `b` into `buf`.
fn join<'a>(buf: &'a mut [u8; 24], a: &str, b: &str) -> &'a str {
    let mut len = 0;
    for &byte in a.as_bytes().iter().chain(b.as_bytes()) {
        if let Some(slot) = buf.get_mut(len) {
            *slot = byte;
            len += 1;
        }
    }
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// "Round n" (1-based) into `buf`, with " of `of`" unless it is 0.
pub(super) fn round_label(buf: &mut [u8; 24], round: u8, of: u8) -> &str {
    let mut n = [0u8; 12];
    let mut first = [0u8; 24];
    let head = join(&mut first, "Round ", number(&mut n, i32::from(round) + 1, false));
    if of == 0 {
        return join(buf, head, "");
    }
    let mut second = [0u8; 24];
    let head = join(&mut second, head, " of ");
    join(buf, head, number(&mut n, i32::from(of), false))
}

fn draw_setup(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    widgets::top_bar(c, "Players", "Tap a name to change it", pressed == Some(Target::Back));
    let n = g.players();
    for p in 0..n {
        let r = slot(p);
        let down = pressed == Some(Target::Rename(p as u8));
        c.round_rect(r, 20, if down { theme::CARD_HI } else { theme::CARD }, 255);
        let color = g.color(p);
        c.circle(r.x + 36, r.y + r.h / 2, 14, color, 255);
        let right = if n > 2 { remove_button(p).0 - 36 } else { r.right() - 20 };
        c.text_fit(&LABEL, r.x + 66, r.y + r.h / 2 + 10, right - r.x - 66, theme::TEXT, g.name(p));
        if n > 2 {
            let (x, y, radius) = remove_button(p);
            let down = pressed == Some(Target::Remove(p as u8));
            c.circle(x, y, radius, if down { theme::DANGER } else { theme::LINE }, 255);
            sign(c, (x, y), 10, false, theme::TEXT);
        }
    }
    if n < MAX_PLAYERS {
        let r = slot(n);
        let down = pressed == Some(Target::AddPlayer);
        c.round_rect(r, 20, if down { theme::CARD_HI } else { theme::BG_BOTTOM }, if down { 255 } else { 120 });
        c.round_outline(r, 20, 2, theme::LINE);
        c.circle(r.x + 36, r.y + r.h / 2, 16, theme::ACCENT, 255);
        sign(c, (r.x + 36, r.y + r.h / 2), 8, true, theme::TEXT);
        c.text(&LABEL, r.x + 66, r.y + r.h / 2 + 10, theme::MUTED, "Add player");
    }
    c.text(&LABEL, TIMER.x, TIMER.y - 16, theme::TEXT, "Turn timer");
    widgets::segments(c, TIMER, &["Off", "30s", "1m", "2m"], preset(g.limit));
    // Any time, in 15 s steps.
    for ((x, y, radius), plus, t) in [
        (LIMIT_LESS, false, Target::LimitLess),
        (LIMIT_MORE, true, Target::LimitMore),
        (FEWER_ROUNDS, false, Target::FewerRounds),
        (MORE_ROUNDS, true, Target::MoreRounds),
    ] {
        c.circle(x, y, radius, if pressed == Some(t) { theme::ACCENT } else { theme::CARD_HI }, 255);
        sign(c, (x, y), 11, plus, theme::TEXT);
    }
    let mut buf = [0u8; 12];
    let value = if g.limit == 0 { "Off" } else { clock_text(&mut buf, i32::from(g.limit)) };
    let between = Rect::new(LIMIT_LESS.0 + LIMIT_LESS.2, CUSTOM_Y - 30, LIMIT_MORE.0 - LIMIT_MORE.2 - LIMIT_LESS.0 - LIMIT_LESS.2, 60);
    c.text_centered(&TITLE, between, theme::TEXT, value);
    c.text(&LABEL, TIMER.x, ROUNDS_Y - 50, theme::TEXT, "Rounds");
    let value = if g.rounds_total == 0 { "Open" } else { number(&mut buf, i32::from(g.rounds_total), false) };
    c.text_centered(&TITLE, Rect::new(between.x, ROUNDS_Y - 30, between.w, 60), theme::TEXT, value);
    widgets::button(c, START, if g.in_progress() { "Back to game" } else { "Start" }, Kind::Primary, pressed == Some(Target::Start));
}

fn draw_keyboard(c: &mut Canvas<'_>, g: &Game, p: usize, pressed: Option<Target>) {
    widgets::top_bar(c, "Name", "Up to 12 letters", pressed == Some(Target::Back));
    widgets::card(c, FIELD);
    c.circle(FIELD.x + 40, FIELD.y + FIELD.h / 2, 14, g.color(p), 255);
    let w = c.text(&TITLE, FIELD.x + 72, FIELD.y + 56, theme::TEXT, g.name(p));
    // The cursor.
    c.fill_rect(Rect::new(FIELD.x + 76 + w, FIELD.y + 18, 3, 48), theme::ACCENT);
    for i in 0..KEYS.len() {
        let r = key(i);
        let down = pressed == Some(Target::Key(i as u8));
        c.round_rect(r, 12, if down { theme::ACCENT } else { theme::CARD_HI }, 255);
        let label = core::str::from_utf8(KEYS.get(i..i + 1).unwrap_or(&[])).unwrap_or("");
        c.text_centered(&LABEL, r, theme::TEXT, label);
    }
    for (r, label, t) in [(SPACE, "Space", Target::Space), (BACKSPACE, "Delete", Target::Backspace)] {
        c.round_rect(r, 12, if pressed == Some(t) { theme::ACCENT } else { theme::CARD }, 255);
        c.text_centered(&BODY, r, theme::TEXT, label);
    }
    widgets::button(c, DONE, "Done", Kind::Primary, pressed == Some(Target::Done));
}

fn draw_play(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    let mut sub = [0u8; 24];
    widgets::top_bar(c, "Scores", round_label(&mut sub, g.round, g.rounds_total), pressed == Some(Target::Back));
    let confirming = g.confirming(now_ms);
    widgets::button(c, NEW_GAME, if confirming { "Tap to clear" } else { "New game" }, if confirming { Kind::Normal } else { Kind::Quiet }, pressed == Some(Target::NewGame));
    if confirming {
        c.round_outline(NEW_GAME, NEW_GAME.h / 2, 2, theme::DANGER);
    }
    widgets::segments(c, VIEWS, &["Board", "Rounds"], if g.view == View::Board { 0 } else { 1 });

    match g.view {
        View::Board => {
            draw_turn(c, g, now_ms, pressed);
            draw_board(c, g, pressed);
            widgets::segments(c, STEP_SEGMENTS, &["+1", "+5", "+10"], usize::from(g.step));
        }
        View::Rounds => draw_rounds(c, g, pressed),
    }

    widgets::button(c, UNDO, "Undo", Kind::Quiet, pressed == Some(Target::Undo));
    widgets::button(c, PLAYERS, "Players", Kind::Quiet, pressed == Some(Target::Players));
    if g.round < g.final_round() {
        widgets::button(c, NEXT_ROUND, "Next round", Kind::Primary, pressed == Some(Target::NextRound));
    } else {
        widgets::button(c, NEXT_ROUND, "Last round", Kind::Quiet, false);
    }
}

/// Whose turn, and the clock.
fn draw_turn(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    let mut buf = [0u8; 12];
    widgets::card(c, TURN);
    let turn = usize::from(g.turn);
    c.circle(TURN.x + 34, TURN.y + 40, 14, g.color(turn), 255);
    let w = LABEL.width(g.name(turn)).min(300);
    c.text_fit(&LABEL, TURN.x + 60, TURN.y + 50, 300, theme::TEXT, g.name(turn));
    c.text(&BODY, TURN.x + 72 + w, TURN.y + 50, theme::MUTED, "to play");
    let secs = g.clock(now_ms);
    let over = g.limit > 0 && secs <= 0;
    let clock = clock_text(&mut buf, secs);
    c.text(&TITLE, NEXT_TURN.x - 32 - TITLE.width(clock), TURN.y + 54, if over { theme::DANGER } else { theme::TEXT }, clock);
    widgets::button(c, NEXT_TURN, "Next turn", Kind::Primary, pressed == Some(Target::NextTurn));
}

fn draw_board(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    let n = g.players();
    let mut buf = [0u8; 12];
    let best = (0..n).map(|p| g.total(p)).max().unwrap_or(0);
    for p in 0..n {
        let r = card(n, p);
        let color = g.color(p);
        let name = g.name(p);
        let turn = usize::from(g.turn) == p;
        let down = pressed == Some(Target::Player(p as u8)) || pressed == Some(Target::Cell { round: g.round, player: p as u8 });
        c.round_rect(r, 22, if down { theme::LINE } else if turn { theme::CARD_HI } else { theme::CARD }, 255);
        if turn {
            c.round_outline(r, 22, 3, color);
        }
        let total = number(&mut buf, g.total(p), false);
        // The leader's total in their colour, as in the table.
        let ink = if g.in_progress() && g.total(p) == best { color } else { theme::TEXT };
        let [minus, plus] = card_buttons(n, p);
        let this_round = g.round_score(usize::from(g.round), p);
        if r.h > 200 {
            c.circle(r.x + 30, r.y + 36, 10, color, 255);
            c.text_fit(&LABEL, r.x + 50, r.y + 45, r.w - 70, theme::TEXT, name);
            c.text_centered(&HUGE, Rect::new(r.x, r.y + 64, r.w, 100), ink, total);
            if this_round != 0 {
                let mut b2 = [0u8; 12];
                c.text_centered(&LABEL, Rect::new(r.x, r.y + 158, r.w, 34), color, number(&mut b2, i32::from(this_round), true));
            }
        } else {
            c.circle(r.x + 26, r.y + 32, 9, color, 255);
            c.text_fit(&BODY, r.x + 44, r.y + 41, r.w - 64, theme::TEXT, name);
            c.text(&TITLE, r.x + 18, r.y + 100, ink, total);
            if this_round != 0 {
                let mut b2 = [0u8; 12];
                c.text(&SMALL, r.x + 18, r.y + 128, color, number(&mut b2, i32::from(this_round), true));
            }
        }
        for ((x, y, radius), is_plus, t) in [(minus, false, Target::Minus(p as u8)), (plus, true, Target::Plus(p as u8))] {
            let down = pressed == Some(t);
            c.circle(x, y, radius, if down { color } else { theme::LINE }, 255);
            sign(c, (x, y), radius * 2 / 5, is_plus, theme::TEXT);
        }
    }
}

/// A "-" or "+" `size` from the centre to each end.
fn sign(c: &mut Canvas<'_>, (cx, cy): (i32, i32), size: i32, plus: bool, color: Color) {
    let t = (size / 3).max(3);
    c.round_rect(Rect::new(cx - size, cy - t / 2 - t % 2, 2 * size, t + t % 2), t / 2, color, 255);
    if plus {
        c.round_rect(Rect::new(cx - t / 2 - t % 2, cy - size, t + t % 2, 2 * size), t / 2, color, 255);
    }
}

fn draw_rounds(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    let n = g.players();
    let mut buf = [0u8; 12];
    widgets::card(c, TABLE);
    // Names.
    c.text(&SMALL, TABLE.x + 24, TABLE.y + 34, theme::MUTED, "Round");
    for p in 0..n {
        let r = column(n, p);
        let w = LABEL.width(g.name(p)).min(r.w - 8);
        c.text_fit(&LABEL, r.x + (r.w - w) / 2, TABLE.y + 36, r.w - 8, g.color(p), g.name(p));
    }
    c.fill_rect(Rect::new(TABLE.x + 20, TABLE.y + 48, TABLE.w - 40, 1), theme::LINE);
    // A page of rounds; tap a score to change it.
    let current = g.round;
    let first = g.first_shown();
    let last = g.last_row();
    for round in first..=last.min(first + SHOWN as u8 - 1) {
        let y = cell(g, round, 0).y;
        if round == current {
            c.round_rect(Rect::new(TABLE.x + 12, y, TABLE.w - 24, ROW_H - 2), 10, theme::CARD_HI, 255);
        }
        c.text(&BODY, TABLE.x + 30, y + 37, theme::MUTED, number(&mut buf, i32::from(round) + 1, false));
        for p in 0..n {
            let r = cell(g, round, p as u8);
            if pressed == Some(Target::Cell { round, player: p as u8 }) {
                c.round_rect(r.inset(2), 8, theme::ACCENT, 255);
            }
            let v = g.round_score(usize::from(round), p);
            // Rounds still to come are empty, not zero.
            let text = if round >= g.used_rows() { "-" } else { number(&mut buf, i32::from(v), false) };
            c.text_centered(&LABEL, r, if v == 0 { theme::MUTED } else { theme::TEXT }, text);
        }
    }
    for (r, up, t) in [(EARLIER, true, Target::Earlier), (LATER, false, Target::Later)] {
        if if up { first > 0 } else { first < g.last_page() } {
            widgets::scroll_button(c, r, up, pressed == Some(t));
        }
    }
    // Totals.
    let y = TABLE.bottom() - 48;
    c.fill_rect(Rect::new(TABLE.x + 20, y, TABLE.w - 40, 1), theme::LINE);
    c.text(&LABEL, TABLE.x + 24, y + 31, theme::TEXT, "Total");
    // The leader's total in their colour.
    let best = (0..n).map(|p| g.total(p)).max().unwrap_or(0);
    for p in 0..n {
        let r = column(n, p);
        let lead = g.in_progress() && g.total(p) == best;
        c.text_centered(&LABEL, Rect::new(r.x, y + 4, r.w, 40), if lead { g.color(p) } else { theme::TEXT }, number(&mut buf, g.total(p), false));
    }
}
