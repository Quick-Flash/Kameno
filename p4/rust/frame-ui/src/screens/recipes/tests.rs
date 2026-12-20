/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;
use super::*;
use std::boxed::Box;
use std::string::String;

const PANCAKES: &str = "# Fluffy pancakes\r\nServes 4. From Grandma's card.\r\n\r\nIngredients:\r\n- 2 cups flour\r\n- 2 tbsp sugar\r\n- 1 tbsp baking powder\r\n- 1/2 tsp salt\r\n- 1 3/4 cups milk, warmed a little so the butter does not set again\r\n- 2 eggs\r\n- 3 tbsp melted butter\r\n\r\nSteps\r\n1. Whisk the flour, sugar, baking powder and salt in a large bowl.\r\n2. In another bowl beat the milk, eggs and melted butter together, then pour into the dry mix and stir until just combined; a few lumps are fine.\r\n3. Rest the batter 10 minutes.\r\n4) Heat a pan over medium heat and cook 1/4 cup of batter at a time, 2-3 minutes a side.\r\n";

fn book(text: &str) -> Box<Book> {
    // SAFETY: all-zero is a valid Book.
    let mut b: Box<Book> = unsafe { Box::new_zeroed().assume_init() };
    for name in [
        b"Fluffy_pancakes.txt".as_slice(),
        b"Chili.txt",
        b"Bread.TXT",
    ] {
        b.add(name);
    }
    b.text_buffer()[..text.len()].copy_from_slice(text.as_bytes());
    b
}

fn cooking(text: &str) -> Box<Book> {
    let mut b = book(text);
    b.open(0, text.len());
    b
}

fn hit(b: &Book, r: Rect) -> Option<Target> {
    let (x, y) = r.center();
    target(b, x, y)
}

fn typed(b: &mut Book, text: &str) {
    for k in text.bytes() {
        let t = if k.is_ascii_uppercase() {
            if !b.draft.shifted() {
                b.tap(Target::Draft(edit::Target::Shift), 0);
            }
            k.to_ascii_lowercase()
        } else if b.draft.shifted() && k.is_ascii_lowercase() {
            // Typing starts with a capital: undo it for a small letter.
            b.tap(Target::Draft(edit::Target::Shift), 0);
            k
        } else {
            k
        };
        b.tap(Target::Draft(edit::Target::Key(t)), 0);
    }
}

#[test]
fn parses_a_recipe() {
    let r = Recipe::parse(PANCAKES);
    assert_eq!(r.title, "Fluffy pancakes");
    assert_eq!(
        r.notes().collect::<std::vec::Vec<_>>(),
        ["Serves 4. From Grandma's card."]
    );
    assert_eq!(r.ingredients().count(), 7);
    assert_eq!(r.ingredients().next(), Some("2 cups flour"));
    assert_eq!(r.steps().count(), 4);
    assert_eq!(
        r.steps().nth(3),
        Some(
            "Heat a pan over medium heat and cook 1/4 cup of batter at a time, 2-3 minutes a side."
        )
    );
    let plain = Recipe::parse("Toast\nPut bread in the toaster.\nWait 2 min.\n");
    assert_eq!(plain.title, "Toast");
    assert_eq!(plain.ingredients().count(), 0);
    assert_eq!(plain.steps().count(), 2);
}

#[test]
fn durations() {
    assert_eq!(duration("Rest the batter 10 minutes."), Some(600));
    assert_eq!(duration("cook 2-3 minutes a side"), Some(180));
    assert_eq!(duration("Bake 1 hour"), Some(3600));
    assert_eq!(duration("Simmer 1.5 hrs"), Some(5400));
    assert_eq!(duration("Boil 30 sec"), Some(30));
    assert_eq!(duration("Add 2 eggs"), None);
    assert_eq!(duration("Heat to 180 C for 25 min"), Some(1500));
}

#[test]
fn scales_amounts() {
    let s = |line: &str, by: (u32, u32)| {
        let mut buf = [0; 24];
        String::from(scaled(line, by, &mut buf).0)
    };
    assert_eq!(s("2 cups flour", (2, 1)), "4");
    assert_eq!(s("1 3/4 cups milk", (2, 1)), "3 1/2");
    assert_eq!(s("1/2 tsp salt", (1, 2)), "1/4");
    assert_eq!(s("1.5 kg potatoes", (2, 1)), "3");
    assert_eq!(s("2-3 cloves garlic", (3, 2)), "3-4 1/2");
    assert_eq!(s("3 eggs", (1, 2)), "1 1/2");
    assert_eq!(s("1 egg", (1, 2)), "1/2");
    assert_eq!(s("A pinch of salt", (2, 1)), "");
    assert_eq!(amount("1 3/4 cups milk").map(|a| a.2), Some("cups milk"));
    assert_eq!(amount("2 eggs").map(|a| a.2), Some("eggs"));
}

#[test]
fn ticks_off_and_scales_ingredients() {
    let mut b = cooking(PANCAKES);
    // The note takes two rows.
    assert_eq!(hit(&b, row(1)), None, "a note is not an ingredient");
    assert_eq!(hit(&b, row(2)), Some(Target::Ingredient(0)));
    b.tap(Target::Ingredient(0), 0);
    assert_eq!(b.got, 1);
    b.tap(Target::Ingredient(0), 0);
    assert_eq!(b.got, 0);
    // The milk wraps: each of its rows ticks it.
    let milk: std::vec::Vec<_> = rows(b.recipe()).enumerate().filter(|(_, r)| r.item == Some(4)).map(|(i, _)| i).collect();
    assert!(milk.len() > 1, "{milk:?}");
    assert!(milk.iter().filter(|&&i| i < ROWS).all(|&i| hit(&b, row(i)) == Some(Target::Ingredient(4))));
    b.tap(Target::Smaller, 0);
    assert_eq!(b.scaling(), (1, 2));
    assert_eq!(hit(&b, SMALLER), None, "half is the least");
    for _ in 0..9 {
        b.tap(Target::Bigger, 0);
    }
    assert_eq!(b.scaling(), (4, 1));
}

#[test]
fn steps_and_timers() {
    let mut b = book(PANCAKES);
    assert_eq!(b.tap(Target::Recipe(0), 0), Action::Load(0));
    b.open(0, PANCAKES.len());
    assert_eq!(hit(&b, STEP_TIMER), None, "step 1 names no time");
    assert_eq!(hit(&b, PREV), None);
    b.tap(Target::Next, 0);
    assert_eq!(b.step, 1);
    b.tap(Target::Prev, 0);
    b.tap(Target::Done, 0);
    assert_eq!(b.step, 1);
    b.tap(Target::Done, 0);
    assert_eq!(b.step, 2);
    // Step 3 rests 10 minutes; start it, move on, start step 4's too.
    assert_eq!(hit(&b, STEP_TIMER), Some(Target::StepTimer));
    b.tap(Target::StepTimer, 1000);
    b.tap(Target::Done, 1000);
    assert_eq!(b.step, 3);
    b.tap(Target::StepTimer, 2000);
    assert_eq!(hit(&b, chip(1)), Some(Target::Chip(1)));
    assert!(b.ticking() && !b.ringing(180_000));
    assert!(b.ringing(182_000), "step 4's 3 minutes");
    assert!(
        b.sounding(182_000) && !b.sounding(182_000 + RING_MS),
        "beeps for two minutes"
    );
    b.tap(Target::Chip(1), 182_000);
    assert!(!b.ringing(182_000));
    // A running chip goes to its step; a minute more on it.
    b.tap(Target::Chip(0), 200_000);
    assert_eq!(b.step, 2);
    b.tap(Target::More, 200_000);
    assert!(!b.ringing(601_000) && b.ringing(661_000));
    b.tap(Target::StepTimer, 200_000);
    assert!(!b.ticking(), "stopped");
    // Undo, and Done goes to the step left.
    b.tap(Target::Dot(0), 0);
    b.tap(Target::Done, 0);
    assert_eq!(b.step, 0);
    b.tap(Target::Done, 0);
    assert_eq!(b.step, 3, "the only step left");
    // Back to the list and in again: still where it was.
    assert_eq!(b.tap(Target::Back, 0), Action::None);
    b.clear();
    b.add(b"Fluffy_pancakes.txt");
    assert_eq!(b.tap(Target::Recipe(0), 0), Action::None);
    assert!(b.open && b.step == 3 && b.done != 0);
    // Start over asks first.
    b.tap(Target::StartOver, 0);
    assert!(b.done != 0);
    b.tap(Target::StartOver, 0);
    assert!(b.done == 0 && b.step == 0);
    b.tap(Target::Back, 0);
    assert_eq!(b.tap(Target::Back, 0), Action::Home);
}

#[test]
fn sets_a_timer_by_hand() {
    let mut b = cooking(PANCAKES);
    assert_eq!(hit(&b, STEP_TIMER), None);
    b.tap(Target::More, 0);
    assert_eq!(b.step_secs(0), 60);
    b.tap(Target::StepTimer, 0);
    assert!(b.ringing(60_000));
    // Step 3's 10 minutes: up in fives, down in ones.
    b.tap(Target::Dot(2), 0);
    b.tap(Target::More, 0);
    assert_eq!(b.step_secs(2), 900);
    b.tap(Target::Less, 0);
    b.tap(Target::Less, 0);
    assert_eq!(b.step_secs(2), 540);
    for _ in 0..12 {
        b.tap(Target::Less, 0);
    }
    assert_eq!(b.step_secs(2), 0, "no timer");
    assert_eq!(hit(&b, STEP_TIMER), None);
}

#[test]
fn writes_a_recipe() {
    let mut b = book("");
    assert_eq!(b.tap(Target::New, 0), Action::None);
    typed(&mut b, "Chili");
    b.tap(Target::Draft(edit::Target::Done), 0);
    // The rows: title, Notes, add note, Ingredients, add, Steps, add.
    b.tap(Target::Draft(edit::Target::Row(4)), 0);
    typed(&mut b, "2 cans beans");
    b.tap(Target::Draft(edit::Target::Done), 0);
    b.tap(Target::Draft(edit::Target::Row(7)), 0);
    typed(&mut b, "Simmer 20 min");
    b.tap(Target::Back, 0);
    // Now Steps, the simmering, then its add row.
    b.tap(Target::Draft(edit::Target::Row(8)), 0);
    typed(&mut b, "Brown the onions");
    b.tap(Target::Draft(edit::Target::Earlier), 0);
    b.tap(Target::Draft(edit::Target::Done), 0);
    // An empty line goes away.
    b.tap(Target::Draft(edit::Target::Row(5)), 0);
    b.tap(Target::Draft(edit::Target::Done), 0);
    assert_eq!(b.tap(Target::Draft(edit::Target::Save), 0), Action::Save);
    let (name, text) = b.saved();
    assert_eq!(name, b"Chili_2.txt", "Chili.txt is taken");
    assert_eq!(
        std::str::from_utf8(text).unwrap(),
        "Chili\n\nIngredients\n- 2 cans beans\n\nSteps\n1. Brown the onions\n2. Simmer 20 min\n"
    );
    assert!(b.replaced().is_none());
    assert!(b.open);
    let r = b.recipe();
    assert_eq!(
        (r.title, r.ingredients().count(), r.steps().count()),
        ("Chili", 1, 2)
    );
}

#[test]
fn changes_a_recipe() {
    let mut b = cooking(PANCAKES);
    b.tap(Target::Edit, 0);
    // Rename it: the title, then erase and retype.
    b.tap(Target::Draft(edit::Target::Row(0)), 0);
    for _ in 0.."pancakes".len() {
        b.tap(Target::Draft(edit::Target::Backspace), 0);
    }
    typed(&mut b, "waffles");
    b.tap(Target::Draft(edit::Target::Done), 0);
    assert_eq!(b.tap(Target::Draft(edit::Target::Save), 0), Action::Save);
    assert_eq!(b.saved().0, b"Fluffy_waffles.txt");
    assert_eq!(b.replaced(), Some(b"Fluffy_pancakes.txt".as_slice()));
    let r = b.recipe();
    assert_eq!(
        (
            r.notes().count(),
            r.ingredients().count(),
            r.steps().count()
        ),
        (1, 7, 4),
        "all kept"
    );
    // Delete asks first.
    b.tap(Target::Edit, 0);
    assert_eq!(b.tap(Target::Draft(edit::Target::Delete), 0), Action::None);
    assert_eq!(
        b.tap(Target::Draft(edit::Target::Delete), 0),
        Action::Delete
    );
    assert_eq!(b.cooking(), b"Fluffy_waffles.txt");
    b.forget();
    assert!(!b.open && b.cooking().is_empty());
}

#[test]
fn wraps() {
    let lines: std::vec::Vec<_> = wrap(
        &BODY,
        "one two three four five six seven eight nine ten",
        200,
    )
    .collect();
    assert!(lines.len() > 1);
    assert!(lines.iter().all(|l| BODY.width(l) <= 200));
    assert_eq!(
        lines.join(" "),
        "one two three four five six seven eight nine ten"
    );
}

#[test]
fn snapshot() {
    let mut px = std::vec![0u16; 1024 * 600];
    let mut shot = |b: &Book, now: u32, name: &str| {
        draw(&mut Canvas::new(&mut px, 1024, 600), b, now, None);
        crate::snapshot::save(name, &px, 1024, 600);
    };
    let mut b = book(PANCAKES);
    shot(&b, 0, "recipes");
    b.open(0, PANCAKES.len());
    b.tap(Target::Ingredient(0), 0);
    b.tap(Target::Ingredient(4), 0);
    b.tap(Target::Done, 0);
    shot(&b, 0, "recipes-step");
    b.tap(Target::Bigger, 0);
    b.tap(Target::Bigger, 0);
    b.tap(Target::Done, 0);
    b.tap(Target::StepTimer, 0);
    b.tap(Target::Done, 0);
    b.tap(Target::StepTimer, 0);
    shot(&b, 61_000, "recipes-timer");
    shot(&b, 180_000, "recipes-ringing");
    b.tap(Target::Edit, 0);
    shot(&b, 0, "recipes-edit");
    b.tap(Target::Draft(edit::Target::Row(6)), 0);
    shot(&b, 0, "recipes-keyboard");
    b.tap(Target::Back, 0);
    b.tap(Target::Back, 0);
    b.tap(Target::Back, 0);
    shot(&b, 0, "recipes-list");
    b.clear();
    shot(&b, 0, "recipes-empty");
}

