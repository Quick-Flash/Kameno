/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

extern crate std;
use super::*;
use super::parser::unmarked;
use std::boxed::Box;
use std::string::String;

const PANCAKES: &str = "# Fluffy pancakes\r\nServes 4. From Grandma's card.\r\n\r\nIngredients:\r\n- 2 cups flour\r\n- 2 tbsp sugar\r\n- 1 tbsp baking powder\r\n- 1/2 tsp salt\r\n- 1 3/4 cups milk, warmed a little so the butter does not set again\r\n- 2 eggs\r\n- 3 tbsp melted butter\r\n\r\nSteps\r\n1. Whisk the flour, sugar, baking powder and salt in a large bowl.\r\n2. In another bowl beat the milk, eggs and melted butter together, then pour into the dry mix and stir until just combined; a few lumps are fine.\r\n3. Rest the batter 10 minutes.\r\n4) Heat a pan over medium heat and cook 1/4 cup of batter at a time, 2-3 minutes a side.\r\n";

const ROLLS: &str = "Cinnamon rolls\nMakes 12.\n\nIngredients\nDough:\n- 1 cup warm milk\n- 2 1/2 tsp instant yeast\n- 2 eggs\n- 1/3 cup butter, melted\n- 4 1/2 cups flour\n- 1/2 cup sugar\nCinnamon filling:\n- 1 cup brown sugar\n- 3 tbsp cinnamon\n- 1/3 cup butter, soft\nFrosting:\n- 4 oz cream cheese\n- 1/4 cup butter, soft\n- 1 1/2 cups powdered sugar\n- 1/2 tsp vanilla\n\nSteps\n1. Butter a 9x13 pan.\nDough:\n2. Mix the milk, yeast, eggs, butter, flour and sugar; knead 8 minutes.\n3. Let rise 1 hour.\nFilling:\n4. Roll out, spread with the butter, sugar and cinnamon, roll up and cut in 12.\n5. Bake 20 minutes at 375 F.\nFrosting:\n6. Beat everything smooth and spread on the warm rolls.\n";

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
    b.text[..text.len()].copy_from_slice(text.as_bytes());
    b
}

fn cooking(text: &str) -> Box<Book> {
    let mut b = book(text);
    b.open(0, text.len());
    b
}

fn look_at(b: &mut Book, i: usize, text: &str) {
    b.look_buffer()[..text.len()].copy_from_slice(text.as_bytes());
    b.look(i, text.len());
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
    assert_eq!(hit(&b, row(1, 0)), None, "a note is not an ingredient");
    assert_eq!(hit(&b, row(2, 0)), Some(Target::Ingredient(0)));
    b.tap(Target::Ingredient(0), 0);
    assert_eq!(b.got, 1);
    b.tap(Target::Ingredient(0), 0);
    assert_eq!(b.got, 0);
    // The milk wraps: each of its rows ticks it.
    let milk: std::vec::Vec<_> = rows(b.recipe(), 0).enumerate().filter(|(_, r)| r.item == Some(4)).map(|(i, _)| i).collect();
    assert!(milk.len() > 1, "{milk:?}");
    assert!(milk.iter().filter(|&&i| i < ROWS).all(|&i| hit(&b, row(i, 0)) == Some(Target::Ingredient(4))));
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
    // The rows: title, Notes, add note, Ingredients, add, add a part, Steps,
    // add, add a part.
    b.tap(Target::Draft(edit::Target::Row(4)), 0);
    typed(&mut b, "2 cans beans");
    b.tap(Target::Draft(edit::Target::Done), 0);
    b.tap(Target::Draft(edit::Target::Row(8)), 0);
    typed(&mut b, "Simmer 20 min");
    b.tap(Target::Back, 0);
    // Now Steps, the simmering, then its add row.
    b.tap(Target::Draft(edit::Target::Row(9)), 0);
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
    // Stand-ins for photos.
    let photo = |(w, h): (u32, u32), tint: u32| -> std::vec::Vec<u16> {
        (0..w * h).map(|i| crate::rgb((i % w * 255 / w) as u8, (i / w * 255 / h) as u8, (tint * 50) as u8)).collect()
    };
    let tiles: std::vec::Vec<_> = (0..PAGE as u32).map(|t| photo(shelf::THUMB, t)).collect();
    let look = photo(LOOK_PICTURE, 2);
    let mut shot = |b: &Book, now: u32, name: &str| {
        // The third has none.
        let pictures = Pictures {
            tiles: core::array::from_fn(|t| tiles.get(t).filter(|_| t != 2).map(|p| p.as_slice())),
            look: Some(&look),
        };
        draw(&mut Canvas::new(&mut px, 1024, 600), b, &pictures, now, None);
        crate::snapshot::save(name, &px, 1024, 600);
        crate::focus::reach::all(name, |c| draw(c, b, &pictures, now, None));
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
    let mut b = tagged();
    b.tap(Target::Tag(Side::At(2)), 0);
    shot(&b, 0, "recipes-tags");
    look_at(&mut b, 0, PANCAKES);
    b.tap(Target::Tag(Side::At(0)), 0);
    shot(&b, 0, "recipes-look");
    look_at(&mut b, 0, ROLLS);
    shot(&b, 0, "recipes-parts-look");
    let mut b = cooking(ROLLS);
    shot(&b, 0, "recipes-parts");
    b.tap(Target::Dot(3), 0);
    shot(&b, 0, "recipes-parts-step");
    b.tap(Target::Edit, 0);
    b.tap(Target::Draft(edit::Target::Down), 0);
    shot(&b, 0, "recipes-parts-edit");
}

/// Five recipes, three with tags, one with pictures.
fn tagged() -> Box<Book> {
    let mut b = book(PANCAKES);
    b.add(b"Lasagna.txt");
    b.add(b"Green_salad_with_a_long_name_that_will_not_fit.txt");
    b.set_tags(0, b"Pancakes\nTags: Breakfast, quick\nIngredients\n- 2 eggs\n");
    b.set_tags(1, b"Chili\ntags: dinner , Spicy,\n");
    b.set_tags(3, b"Lasagna\nServes 6\nTags: dinner, pasta\nSteps\nBake 40 min\n");
    b.set_tags(4, b"Salad\nTags: Quick, dinner\n");
    b.set_pictures(3, 2);
    b
}

#[test]
fn tags_filter_the_list() {
    let mut b = tagged();
    let names: std::vec::Vec<&str> = (0..b.tag_count).map(|t| b.tag(t)).collect();
    assert_eq!(names, ["Breakfast", "dinner", "pasta", "quick", "Spicy"]);
    let shown = |b: &Book| b.shown().collect::<std::vec::Vec<_>>();
    assert_eq!(shown(&b), [0, 1, 2, 3, 4]);
    b.tap(Target::Tag(Side::At(2)), 0);
    assert_eq!(shown(&b), [1, 3, 4]);
    // The page shows the kept recipes: the second tile opens the lasagna.
    assert_eq!(b.tap(Target::Recipe(1), 0), Action::Load(3));
    assert_eq!(b.tag_shown(), Some("dinner"));
    assert_eq!(b.tap(Target::Change, 0), Action::Tags);
    b.tap(Target::Tag(Side::At(4)), 0);
    assert_eq!(shown(&b), [0, 4], "one tag at a time");
    b.tap(Target::Tag(Side::At(0)), 0);
    assert_eq!(shown(&b), [0, 1, 2, 3, 4]);
    assert_eq!(target(&b, 100, 112 + 2 * 52 + 20), Some(Target::Tag(Side::At(2))));
    assert_eq!(b.tap(Target::Tag(Side::At(6)), 0), Action::Tags);
    assert_eq!(b.tag_shown(), None, "a new one");
    // The tag line is not an ingredients row.
    let r = Recipe::parse("Lasagna\nServes 6\nTags: dinner\nIngredients\n- pasta\n");
    assert_eq!(rows(r, 0).count(), 2);
    assert_eq!(r.notes().count(), 2);
}

#[test]
fn editing_keeps_tags() {
    let text = "Lasagna\nTags: dinner, pasta\nServes 6\nIngredients\n- pasta\nSteps\nBake 40 min\n";
    let mut b = cooking(text);
    b.tap(Target::Edit, 0);
    assert_eq!(b.tap(Target::Draft(edit::Target::Save), 0), Action::Save);
    let saved = core::str::from_utf8(b.saved().1).unwrap();
    assert_eq!(Recipe::parse(saved).tags().collect::<std::vec::Vec<_>>(), ["dinner", "pasta"]);
}

#[test]
fn many_tags_page() {
    let mut b = book(PANCAKES);
    b.set_tags(0, b"x\nTags: alpha, bravo, charlie, delta, echo, foxtrot, golf, hotel, india, juliet, kilo, lima, mike\n");
    b.tap(Target::Tag(Side::Down), 0);
    assert_eq!(b.row, shelf::last_row(15));
    b.show_tagged("alpha");
    assert_eq!(b.row, 1, "its row is in view");
}

#[test]
fn pictures() {
    assert!(picture_of(b"Lasagna.txt", b"Lasagna.jpg"));
    assert!(picture_of(b"Lasagna.txt", b"lasagna_2.JPG"));
    assert!(picture_of(b"Lasagna.txt", b"Lasagna 12.jpeg"));
    assert!(!picture_of(b"Lasagna.txt", b"Lasagna_rolls.jpg"));
    assert!(!picture_of(b"Lasagna.txt", b"Lasagna.txt"));
    assert!(!picture_of(b"Pasta.txt", b"Pasta_.jpg"));
    let mut b = tagged();
    b.open(3, PANCAKES.len());
    assert_eq!(hit(&b, PICTURES), Some(Target::Pictures));
    assert_eq!(b.tap(Target::Pictures, 0), Action::Pictures);
    b.open(0, PANCAKES.len());
    assert_eq!(hit(&b, PICTURES), None);
}

#[test]
fn drags_and_swipes() {
    let mut b = book(PANCAKES);
    for i in 0..17 {
        let mut name = [0u8; 12];
        let n = format(&mut name, format_args!("R{i}.txt")).len();
        b.add(&name[..n]);
    }
    // 20 recipes: dragging up a row shows three more.
    let (x, y) = shelf::tile(4, COLUMNS).center();
    b.drag(x, y, 0, -150);
    assert_eq!(b.scroll, 3);
    b.drag(x, y, 0, -2000);
    assert_eq!(b.scroll, 15);
    b.drag_end(x, y, 0, -2000, 0);
    b.drag(x, y, 0, 150);
    assert_eq!(b.scroll, 12);
    b.drag_end(x, y, 0, 150, 0);
    // A swipe left over the step is Next; right is Back.
    let mut b = cooking(PANCAKES);
    let (x, y) = STEP.center();
    b.drag(x, y, -120, 10);
    b.drag_end(x, y, -120, 10, 0);
    assert_eq!(b.step, 1);
    b.drag(x, y, 120, 10);
    b.drag_end(x, y, 120, 10, 0);
    assert_eq!(b.step, 0);
    // Too short, or mostly down: nothing.
    b.drag_end(x, y, -40, 0, 0);
    b.drag_end(x, y, -100, 140, 0);
    assert_eq!(b.step, 0);
}


#[test]
fn drags_the_lines_being_written() {
    let mut b = cooking("Stew\nIngredients\n- a\n- b\n- c\n- d\n- e\n- f\n- g\n- h\nSteps\nCook\nServe\n");
    b.tap(Target::Edit, 0);
    let first = |b: &Book| b.draft.targets().find_map(|(t, _)| if let edit::Target::Row(i) = t { Some(i) } else { None });
    let (x, y) = (400, 300);
    assert_eq!(first(&b), Some(0));
    b.drag(x, y, 0, -104);
    assert_eq!(first(&b), Some(2));
    b.drag(x, y, 0, 0);
    assert_eq!(first(&b), Some(0));
    b.drag_end(x, y, 0, 0, 0);
    // Not from beside the list.
    b.drag(940, y, 0, -104);
    assert_eq!(first(&b), Some(0));
}

#[test]
fn looks_before_cooking() {
    let mut b = tagged();
    assert_eq!(hit(&b, shelf::tile(3, COLUMNS)), Some(Target::Recipe(3)));
    assert_eq!(b.on_tile(3), Some(3));
    assert_eq!(b.tap(Target::Recipe(3), 0), Action::Load(3));
    look_at(&mut b, 3, "Lasagna\nServes 6\nIngredients\n- pasta\nSteps\nBake 40 min\n");
    assert_eq!((b.looking(), b.on_tile(3), b.viewed()), (Some(3), None, b"Lasagna.txt".as_slice()));
    // Its picture opens them all.
    assert_eq!(hit(&b, LOOK), Some(Target::Pictures));
    // Swipes go to the recipes beside it, and stop at the ends.
    let (x, y) = LOOK.center();
    assert_eq!(b.drag_end(x, y, -120, 10, 0), Action::Load(4));
    assert_eq!(b.drag_end(x, y, 120, 10, 0), Action::Load(2));
    assert_eq!(b.drag_end(x, y, 40, 0, 0), Action::None);
    look_at(&mut b, 4, "Salad\n");
    assert_eq!(hit(&b, AFTER), None);
    assert_eq!(b.drag_end(x, y, -120, 10, 0), Action::None);
    // Only among those the filter keeps.
    b.tap(Target::Back, 0);
    assert!(b.listing());
    b.tap(Target::Tag(Side::At(2)), 0);
    look_at(&mut b, 3, "Lasagna\n");
    assert_eq!(b.tap(Target::Before, 0), Action::Load(1));
    // Cook it; Back is the list again.
    look_at(&mut b, 0, PANCAKES);
    assert_eq!(b.tap(Target::Cook, 0), Action::None);
    assert!(b.open && b.cooking() == b"Fluffy_pancakes.txt" && b.recipe().steps().count() == 4);
    b.tap(Target::Back, 0);
    assert!(b.listing());
}

#[test]
fn looking_keeps_what_is_cooking() {
    let mut b = cooking(PANCAKES);
    b.tap(Target::Dot(2), 0);
    b.tap(Target::StepTimer, 0);
    b.tap(Target::Back, 0);
    look_at(&mut b, 1, "Chili\nSteps\nSimmer\n");
    assert!(b.ticking() && b.recipe().title == "Fluffy pancakes");
    // Cooking the other stops the timers: asks first.
    b.tap(Target::Cook, 0);
    assert!(!b.open && b.ticking());
    // The one being cooked goes on where it was.
    look_at(&mut b, 0, PANCAKES);
    b.tap(Target::Cook, 0);
    assert!(b.open && b.ticking() && b.step == 2);
    b.tap(Target::Back, 0);
    look_at(&mut b, 1, "Chili\nSteps\nSimmer\n");
    b.tap(Target::Cook, 0);
    b.tap(Target::Cook, 0);
    assert!(b.open && !b.ticking() && b.recipe().title == "Chili");
}

#[test]
fn amounts_are_not_list_marks() {
    assert_eq!(unmarked("1.5 cups flour"), "1.5 cups flour");
    assert_eq!(unmarked("1.Mix"), "Mix");
    assert_eq!(unmarked("- 1.5 cups"), "1.5 cups");
}

#[test]
fn tags_go_in_and_out_of_the_file() {
    let change = |text: &str, tag: &str, on: bool| {
        let mut out = [0u8; 200];
        let n = with_tag(text, tag, on, &mut out).unwrap();
        std::string::String::from(core::str::from_utf8(&out[..n]).unwrap())
    };
    let old = "Lasagna\nServes 6\ntags: dinner,Pasta\n\nSteps\n1. Bake\n";
    assert_eq!(change(old, "quick", true), "Lasagna\nServes 6\nTags: dinner, Pasta, quick\n\nSteps\n1. Bake\n");
    assert_eq!(change(old, "pasta", false), "Lasagna\nServes 6\nTags: dinner\n\nSteps\n1. Bake\n");
    assert_eq!(change("\nToast\nSteps\nToast it", "quick", true), "\nToast\nTags: quick\nSteps\nToast it\n");
    assert_eq!(change("Toast\nTags: quick\nSteps\nToast it\n", "Quick", false), "Toast\nSteps\nToast it\n", "no empty line stays");
    assert_eq!(change("Toast\nSteps\nToast it\n", "quick", false), "Toast\nSteps\nToast it\n");
    assert_eq!(with_tag(old, "quick", true, &mut [0; 40]), None, "it does not fit");
}

#[test]
fn a_tag_is_shown_by_name() {
    let mut b = book("");
    b.clear();
    b.add(b"Pancakes.txt");
    b.add(b"Chili.txt");
    b.set_tags(1, b"Chili\nTags: Dinner\nSteps\nSimmer\n");
    assert!(b.is_tagged(1, "dinner") && !b.is_tagged(0, "dinner"));
    b.show_tagged("dinner");
    assert_eq!(b.shown().collect::<std::vec::Vec<_>>(), [1]);
    b.show_tagged("gone");
    assert_eq!(b.shown().count(), 2);
}

#[test]
fn a_dish_of_parts() {
    let mut b = cooking(ROLLS);
    let r = b.recipe();
    assert_eq!((r.notes().count(), r.ingredients().count(), r.steps().count()), (1, 13, 6), "names are no lines");
    let parts: std::vec::Vec<_> = (0..7).map(|s| r.step_part(s)).collect();
    assert_eq!(parts, [None, Some("Dough"), Some("Dough"), Some("Filling"), Some("Filling"), Some("Frosting"), None]);
    let shown = |b: &Book| rows(b.recipe(), b.part).filter(|l| l.first).filter_map(|l| l.item).collect::<std::vec::Vec<_>>();
    // It begins with all; a name cannot be ticked.
    assert_eq!((b.part, shown(&b).len(), b.tabs()), (0, 13, 4));
    let low = b.lower();
    assert_eq!((hit(&b, row(1, low)), hit(&b, row(2, low))), (None, Some(Target::Ingredient(0))));
    // The ingredients follow the step's part.
    b.tap(Target::Next, 0);
    assert_eq!((b.part, shown(&b)), (1, (0..6).collect()));
    b.tap(Target::Part(0), 0);
    b.tap(Target::Next, 0);
    assert_eq!((b.part, b.step), (0, 2), "same part: left as chosen");
    b.tap(Target::Done, 0);
    assert_eq!((b.part, shown(&b)), (2, std::vec![6, 7, 8]));
    // A tab goes to its steps, unless already there.
    b.tap(Target::Next, 0);
    let filling = hit(&b, tab(2, 4)).unwrap();
    assert_eq!(filling, Target::Part(2));
    b.tap(filling, 0);
    assert_eq!(b.step, 4);
    b.tap(Target::Part(3), 0);
    assert_eq!((b.step, shown(&b)), (5, (9..13).collect()));
    assert_eq!(hit(&b, row(0, low)), Some(Target::Ingredient(9)));
    // One without parts has no tabs, and the cards where they were.
    let plain = cooking(PANCAKES);
    assert_eq!((plain.tabs(), plain.cards(), plain.fit()), (0, (INGREDIENTS, STEP), ROWS));
    // More parts than tabs: the rest are among all.
    let mut many = String::from("Feast\nIngredients\n");
    (0..9).for_each(|i| many += &std::format!("P{i}:\n- salt\n"));
    many += "Steps\nP8:\nSalt it.\n";
    let b = cooking(&many);
    assert_eq!((b.tabs(), b.part), (MAX_TABS, 0));
    // A list line is never a name; nor is a note.
    let r = Recipe::parse("Tea\nFor two:\nIngredients\n- tea:\nSteps\n1. Do this:\nBrew.");
    assert_eq!((r.notes().count(), r.ingredients().count(), r.steps().count()), (1, 1, 2));
}

#[test]
fn writes_the_parts() {
    let mut b = cooking(ROLLS);
    b.tap(Target::Edit, 0);
    b.tap(Target::Draft(edit::Target::Save), 0);
    assert_eq!(std::str::from_utf8(b.saved().1).unwrap(), ROLLS, "kept as it was");
    // Rows: title, Notes, a note, add, Ingredients, Dough, its 6, add.
    b.tap(Target::Edit, 0);
    b.tap(Target::Draft(edit::Target::Row(12)), 0);
    typed(&mut b, "salt");
    b.tap(Target::Back, 0);
    // Then the filling: its name, 3, add; the frosting: its name, 4, add, part.
    b.tap(Target::Draft(edit::Target::Row(25)), 0);
    typed(&mut b, "Glaze");
    b.tap(Target::Back, 0);
    b.tap(Target::Draft(edit::Target::Save), 0);
    let text = std::str::from_utf8(b.saved().1).unwrap();
    assert!(text.contains("- 1/2 cup sugar\n- salt\nCinnamon filling:\n"), "{text}");
    assert!(text.contains("- 1/2 tsp vanilla\nGlaze:\n\nSteps\n"), "{text}");
}

#[test]
fn a_long_step_scrolls() {
    let long = ROLLS.replace("spread with the butter", &"spread it evenly over all of the dough, right up to the edges; ".repeat(6));
    let mut b = cooking(&long);
    assert_eq!(b.step_page().1, 0, "a short one does not");
    b.tap(Target::Dot(3), 0);
    let (page, last) = b.step_page();
    let lines: std::vec::Vec<_> = wrap(page.font, b.step_text(), page.width).collect();
    assert_eq!(last + page.lines, lines.len(), "to its last line");
    let find = |b: &Book, t| targets(b).find(|(u, _)| *u == t).map(|(_, r)| r);
    assert!(find(&b, Target::StepUp).is_none());
    let down = find(&b, Target::StepDown).unwrap();
    assert!(down.x > b.cards().1.x + PAD + page.width && down.bottom() <= DONE.y);
    while let Some(r) = find(&b, Target::StepDown) {
        assert_eq!(hit(&b, r), Some(Target::StepDown));
        b.tap(Target::StepDown, 0);
    }
    assert_eq!(b.line, last);
    let mut px = std::vec![0u16; 1024 * 600];
    draw(&mut Canvas::new(&mut px, 1024, 600), &b, &Pictures::default(), 0, None);
    crate::snapshot::save("recipes-parts-long", &px, 1024, 600);
    crate::focus::reach::all("recipes-parts-long", |c| draw(c, &b, &Pictures::default(), 0, None));
    // Dragging down goes back up; sideways to the next step, at its top.
    b.drag(600, 300, 0, 400);
    b.drag_end(600, 300, 0, 400, 0);
    assert_eq!((b.line, b.step, b.more), (0, 3, 0));
    b.tap(Target::StepDown, 0);
    b.drag(600, 300, -200, 0);
    b.drag_end(600, 300, -200, 0, 0);
    assert_eq!((b.line, b.step), (0, 4));
}
