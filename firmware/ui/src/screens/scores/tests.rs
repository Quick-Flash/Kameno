/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

fn tap(g: &mut Game, t: Target) {
    assert_eq!(target(g, rect(g, t).center().0, rect(g, t).center().1), Some(t), "{t:?} is where it is drawn");
    g.tap(t, 0);
}

/// A game of `n` players, started.
fn playing(n: usize) -> Game {
    let mut g = Game::new();
    while g.players() < n {
        tap(&mut g, Target::AddPlayer);
    }
    tap(&mut g, Target::Start);
    g
}

#[test]
fn setup_names_and_removing() {
    let mut g = Game::new();
    assert_eq!((g.phase(), g.players(), g.name(1)), (Phase::Setup, 2, "Blue"));
    tap(&mut g, Target::Rename(1));
    for _ in 0..4 {
        tap(&mut g, Target::Backspace);
    }
    // "ANN LEE": capitals start words, double spaces are dropped.
    for ch in b"ANN" {
        let i = KEYS.iter().position(|k| k == ch).unwrap() as u8;
        tap(&mut g, Target::Key(i));
    }
    tap(&mut g, Target::Space);
    tap(&mut g, Target::Space);
    for ch in b"LEE" {
        let i = KEYS.iter().position(|k| k == ch).unwrap() as u8;
        tap(&mut g, Target::Key(i));
    }
    tap(&mut g, Target::Done);
    assert_eq!((g.phase(), g.name(1)), (Phase::Setup, "Ann Lee"));
    // An emptied name gets its colour back.
    tap(&mut g, Target::Rename(0));
    for _ in 0..3 {
        tap(&mut g, Target::Backspace);
    }
    tap(&mut g, Target::Back);
    assert_eq!(g.name(0), "Red");
    tap(&mut g, Target::AddPlayer);
    tap(&mut g, Target::Start);
    tap(&mut g, Target::Plus(1));
    tap(&mut g, Target::Plus(2));
    tap(&mut g, Target::Plus(2));
    tap(&mut g, Target::Players);
    tap(&mut g, Target::Remove(1));
    assert_eq!((g.players(), g.name(1), g.total(1)), (2, "Green", 2), "scores follow their player");
    assert!(target(&g, remove_button(0).0, remove_button(0).1) != Some(Target::Remove(0)), "two players stay");
    // A new player takes the free colour.
    tap(&mut g, Target::AddPlayer);
    assert_eq!((g.name(2), g.total(2)), ("Blue", 0));
}

#[test]
fn scoring_rounds_and_undo() {
    let mut g = playing(4);
    tap(&mut g, Target::Plus(0));
    tap(&mut g, Target::Step(1));
    tap(&mut g, Target::Plus(1));
    tap(&mut g, Target::Minus(2));
    assert_eq!((g.total(0), g.total(1), g.total(2)), (1, 5, -5));
    tap(&mut g, Target::NextRound);
    tap(&mut g, Target::Plus(0));
    assert_eq!(g.total(0), 6);
    assert_eq!(g.round_score(1, 0), 5);
    tap(&mut g, Target::Undo);
    tap(&mut g, Target::Undo);
    assert_eq!((g.round, g.total(0)), (0, 1));
    tap(&mut g, Target::Undo);
    assert_eq!(g.total(2), 0);
}

#[test]
fn turns_players_and_new_game() {
    let mut g = playing(4);
    tap(&mut g, Target::NextTurn);
    tap(&mut g, Target::NextTurn);
    assert_eq!(g.turn, 2);
    tap(&mut g, Target::Player(0));
    assert_eq!(g.turn, 0);
    tap(&mut g, Target::Players);
    tap(&mut g, Target::AddPlayer);
    tap(&mut g, Target::Start);
    assert_eq!(g.players(), 5);
    // Cards move to two rows: Plus(4) is on the second row.
    tap(&mut g, Target::Plus(4));
    assert_eq!(g.total(4), 1);
    g.tap(Target::NewGame, 0);
    assert_eq!(g.total(4), 1, "one tap only asks");
    g.tap(Target::NewGame, 1000);
    assert_eq!((g.total(4), g.players(), g.phase()), (0, 5, Phase::Setup));
    tap(&mut g, Target::Start);
    g.tap(Target::NewGame, 0);
    g.tap(Target::NewGame, 5000);
    assert!(g.confirm_until.is_some(), "a late second tap asks again");
}

#[test]
fn custom_limit() {
    let mut g = Game::new();
    tap(&mut g, Target::Limit(2));
    tap(&mut g, Target::LimitMore);
    tap(&mut g, Target::LimitMore);
    assert_eq!((g.limit, preset(g.limit)), (90, LIMITS.len()));
    for _ in 0..8 {
        tap(&mut g, Target::LimitLess);
    }
    assert_eq!(g.limit, 0, "down to Off and no further");
    for _ in 0..200 {
        g.tap(Target::LimitMore, 0);
    }
    assert_eq!(g.limit, LIMIT_MAX);
}

#[test]
fn edit_an_old_round() {
    let mut g = playing(3);
    for _ in 0..7 {
        tap(&mut g, Target::Plus(1));
        tap(&mut g, Target::NextRound);
    }
    tap(&mut g, Target::View(View::Rounds));
    // Rounds 4-8 show; page back to round 1.
    assert_eq!(g.first_shown(), 3);
    tap(&mut g, Target::Earlier);
    assert_eq!(g.first_shown(), 0);
    tap(&mut g, Target::Cell { round: 1, player: 1 });
    assert_eq!(g.entry, 1);
    // The first digit replaces the old value.
    tap(&mut g, Target::Digit(1));
    tap(&mut g, Target::Digit(2));
    tap(&mut g, Target::Negate);
    tap(&mut g, Target::Save);
    assert_eq!((g.phase(), g.round_score(1, 1), g.total(1)), (Phase::Play, -12, 7 - 1 - 12));
    tap(&mut g, Target::Undo);
    assert_eq!(g.round_score(1, 1), 1, "undo puts it back");
    // Back without saving changes nothing.
    tap(&mut g, Target::Cell { round: 0, player: 0 });
    tap(&mut g, Target::Digit(9));
    tap(&mut g, Target::Back);
    assert_eq!(g.round_score(0, 0), 0);
    tap(&mut g, Target::Later);
    assert_eq!(g.first_shown(), 3, "back to following the current round");
}

#[test]
fn types_everyones_score() {
    let mut g = playing(3);
    // The card itself opens the pad; its name gives the turn.
    tap(&mut g, Target::Cell { round: 0, player: 0 });
    for (digits, last) in [([2u8, 5], false), ([0, 7], false), ([4, 0], true)] {
        for d in digits {
            tap(&mut g, Target::Digit(d));
        }
        assert_eq!(targets(&g).iter().any(|t| t == Target::SaveNext), !last);
        tap(&mut g, if last { Target::Save } else { Target::SaveNext });
    }
    assert_eq!((g.phase(), g.total(0), g.total(1), g.total(2)), (Phase::Play, 25, 7, 40));
}

#[test]
fn drags_the_table() {
    let mut g = playing(2);
    for _ in 0..19 {
        tap(&mut g, Target::NextRound);
    }
    let on = TABLE.center();
    assert!(!g.drag(0, on, ROW_H), "the board does not scroll");
    tap(&mut g, Target::View(View::Rounds));
    let anchor = g.first_shown();
    assert_eq!(anchor, 15);
    assert!(g.drag(anchor, on, 2 * ROW_H));
    assert_eq!(g.first_shown(), 13);
    assert!(!g.drag(anchor, on, 2 * ROW_H + 5), "nothing new to draw");
    g.drag(anchor, on, 5000);
    assert_eq!(g.first_shown(), 0);
    g.drag(anchor, on, -5000);
    assert_eq!(g.first_shown(), 15);
    assert!(!g.drag(anchor, UNDO.center(), 5000));
}

#[test]
fn set_number_of_rounds() {
    let mut g = Game::new();
    tap(&mut g, Target::FewerRounds);
    assert_eq!(g.rounds_total, 0, "stays open");
    for _ in 0..6 {
        tap(&mut g, Target::MoreRounds);
    }
    assert_eq!(g.rounds_total, 6);
    tap(&mut g, Target::Start);
    assert_eq!(g.view, View::Rounds, "starts on the score sheet");
    // Every round is there to fill in, in any order.
    tap(&mut g, Target::Later);
    tap(&mut g, Target::Cell { round: 5, player: 1 });
    tap(&mut g, Target::Digit(7));
    tap(&mut g, Target::Save);
    assert_eq!((g.total(1), g.round), (7, 0));
    for _ in 0..10 {
        g.tap(Target::NextRound, 0);
    }
    assert_eq!(g.round, 5, "stops at the last round");
    let mut buf = [0u8; 24];
    assert_eq!(draw::round_label(&mut buf, g.round, g.rounds_total), "Round 6 of 6");
    // Can't drop below what is used; then it opens up.
    tap(&mut g, Target::Players);
    tap(&mut g, Target::FewerRounds);
    assert_eq!((g.rounds_total, g.round), (0, 5));
}

#[test]
fn clock_counts_up_or_down() {
    let mut g = playing(2);
    assert_eq!(g.clock(65_000), 65);
    g.tap(Target::Limit(1), 1000);
    assert_eq!(g.clock(11_000), 20);
    assert_eq!(g.clock(41_000), -10);
    let mut buf = [0u8; 12];
    assert_eq!(clock_text(&mut buf, 65), "1:05");
    assert_eq!(clock_text(&mut buf, -10), "-0:10");
}

#[test]
fn snapshot() {
    let mut g = Game::new();
    let mut px = [0u16; 1024 * 600];
    g.tap(Target::AddPlayer, 0);
    g.tap(Target::AddPlayer, 0);
    g.tap(Target::Limit(2), 0);
    g.tap(Target::LimitMore, 0);
    g.tap(Target::LimitMore, 0);
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Rename(1)));
    crate::snapshot::save("scores-setup", &px, 1024, 600);
    crate::focus::reach::all("scores-setup", |c| draw(c, &g, 0, Some(Target::Rename(1))));
    g.tap(Target::Rename(1), 0);
    for _ in 0..4 {
        g.tap(Target::Backspace, 0);
    }
    for ch in b"SAM" {
        g.tap(Target::Key(KEYS.iter().position(|k| k == ch).unwrap() as u8), 0);
    }
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Key(3)));
    crate::snapshot::save("scores-name", &px, 1024, 600);
    crate::focus::reach::all("scores-name", |c| draw(c, &g, 0, Some(Target::Key(3))));
    g.tap(Target::Done, 0);
    g.tap(Target::Limit(0), 0);
    g.tap(Target::Start, 0);
    for (t, times) in [(Target::Plus(0), 12), (Target::Plus(1), 7), (Target::Plus(3), 3), (Target::Minus(2), 2)] {
        for _ in 0..times {
            g.tap(t, 0);
        }
    }
    g.tap(Target::NextRound, 0);
    g.tap(Target::Plus(1), 0);
    g.tap(Target::NextTurn, 0);
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 42_000, Some(Target::Plus(1)));
    crate::snapshot::save("scores", &px, 1024, 600);
    crate::focus::reach::all("scores", |c| draw(c, &g, 42_000, Some(Target::Plus(1))));
    g.tap(Target::Players, 0);
    g.tap(Target::AddPlayer, 0);
    g.tap(Target::AddPlayer, 0);
    g.tap(Target::Limit(1), 0);
    g.tap(Target::Start, 0);
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 34_000, None);
    crate::snapshot::save("scores-six", &px, 1024, 600);
    crate::focus::reach::all("scores-six", |c| draw(c, &g, 34_000, None));
    for _ in 0..6 {
        g.tap(Target::Plus(2), 0);
        g.tap(Target::NextRound, 0);
    }
    g.tap(Target::View(View::Rounds), 0);
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Cell { round: 5, player: 2 }));
    crate::snapshot::save("scores-rounds", &px, 1024, 600);
    crate::focus::reach::all("scores-rounds", |c| draw(c, &g, 0, Some(Target::Cell { round: 5, player: 2 })));
    g.tap(Target::Cell { round: 5, player: 2 }, 0);
    g.tap(Target::Digit(1), 0);
    g.tap(Target::Digit(5), 0);
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Digit(5)));
    crate::snapshot::save("scores-edit", &px, 1024, 600);
    crate::focus::reach::all("scores-edit", |c| draw(c, &g, 0, Some(Target::Digit(5))));

    let mut g = Game::new();
    for _ in 0..10 {
        g.tap(Target::MoreRounds, 0);
    }
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, None);
    crate::snapshot::save("scores-setup-rounds", &px, 1024, 600);
    crate::focus::reach::all("scores-setup-rounds", |c| draw(c, &g, 0, None));
    g.tap(Target::Start, 0);
    for (round, a, b) in [(0u8, 12, 8), (1, 5, 9), (2, 0, 3)] {
        for (player, v) in [(0u8, a), (1, b)] {
            g.tap(Target::Cell { round, player }, 0);
            for d in [v / 10, v % 10] {
                g.tap(Target::Digit(d as u8), 0);
            }
            g.tap(Target::Save, 0);
        }
    }
    draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, None);
    crate::snapshot::save("scores-sheet", &px, 1024, 600);
    crate::focus::reach::all("scores-sheet", |c| draw(c, &g, 0, None));
}
