/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A recipe's ingredients or steps while they are edited: rows under the
//! names of the dish's parts. [`Draft::lines`] are those of a
//! [`Recipe`](super::recipe::Recipe).

use super::recipe::part;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u32,
    /// Names the part of the dish that the rows after it belong to.
    pub part: bool,
    /// An ingredient's amount ("1 1/2 cups"), apart from its name.
    pub amount: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    rows: Vec<Row>,
    last: u32,
}

impl Draft {
    /// From a recipe's lines, `amounts` apart. There is always a row to fill.
    pub fn new(lines: &[String], amounts: bool) -> Self {
        let mut draft = Draft::default();
        for line in lines {
            let (amount, text) = match part(line) {
                Some(name) => ("", name),
                None if amounts => split_amount(line),
                None => ("", line.as_str()),
            };
            let row = draft.row(part(line).is_some(), amount, text);
            draft.rows.push(row);
        }
        if draft.rows.is_empty() {
            draft.add(None);
        }
        draft
    }

    fn row(&mut self, part: bool, amount: &str, text: &str) -> Row {
        self.last += 1;
        Row { id: self.last, part, amount: amount.into(), text: text.into() }
    }

    /// As a recipe's lines, without the empty rows.
    pub fn lines(&self) -> Vec<String> {
        let line = |row: &Row| {
            let text = row.text.trim();
            if row.part {
                return if text.is_empty() { String::new() } else { format!("{text}:") };
            }
            let line = format!("{} {text}", row.amount.trim());
            let line = line.trim();
            // "Mix these:" would name a part.
            part(line).unwrap_or(line).to_string()
        };
        self.rows.iter().map(line).filter(|l| !l.is_empty()).collect()
    }

    pub fn get(&self, id: u32) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.id == id)
    }

    /// How many ingredients or steps are filled in.
    pub fn count(&self) -> usize {
        self.rows.iter().filter(|r| !r.part && !(r.text.trim().is_empty() && r.amount.is_empty())).count()
    }

    /// Row `id`'s number among the steps, from 1.
    pub fn number(&self, id: u32) -> usize {
        self.rows.iter().take_while(|r| r.id != id).filter(|r| !r.part).count() + 1
    }

    /// The parts, by the row that names them; `None` for what comes before.
    pub fn parts(&self) -> Vec<Option<u32>> {
        let first = self.rows.first().is_none_or(|r| !r.part).then_some(None);
        first.into_iter().chain(self.rows.iter().filter(|r| r.part).map(|r| Some(r.id))).collect()
    }

    /// Where the rows of a part begin and end.
    fn range(&self, part: Option<u32>) -> std::ops::Range<usize> {
        let from = part.and_then(|id| self.rows.iter().position(|r| r.id == id)).map_or(0, |i| i + 1);
        let len = self.rows[from..].iter().take_while(|r| !r.part).count();
        from..from + len
    }

    /// The rows of a part, without its name.
    pub fn items(&self, part: Option<u32>) -> Vec<u32> {
        self.rows[self.range(part)].iter().map(|r| r.id).collect()
    }

    /// The names of the parts.
    pub fn names(&self) -> Vec<String> {
        self.rows.iter().filter(|r| r.part && !r.text.trim().is_empty()).map(|r| r.text.trim().to_string()).collect()
    }

    /// An empty row at the end of a part.
    pub fn add(&mut self, part: Option<u32>) -> u32 {
        let row = self.row(false, "", "");
        let id = row.id;
        self.rows.insert(self.range(part).end, row);
        id
    }

    /// Take the amount out of row `id`'s words, if it has none yet.
    pub fn part_amount(&mut self, id: u32) {
        if let Some(row) = self.get_mut(id).filter(|r| r.amount.is_empty()) {
            let (amount, text) = split_amount(&row.text);
            (row.amount, row.text) = (amount.into(), text.into());
        }
    }

    /// A row for `line` after row `id`, both with their amounts apart if
    /// `amounts`: one may type "2 cups flour".
    pub fn add_after(&mut self, id: u32, line: &str, amounts: bool) -> u32 {
        if amounts {
            self.part_amount(id);
        }
        let (amount, text) = if amounts { split_amount(line) } else { ("", line) };
        let row = self.row(false, amount, text);
        let new = row.id;
        let at = self.rows.iter().position(|r| r.id == id).map_or(self.rows.len(), |i| i + 1);
        self.rows.insert(at, row);
        new
    }

    /// Another part at the end, with an empty row, which is returned.
    pub fn add_part(&mut self, name: &str) -> u32 {
        // The row there to be filled is not one before the parts.
        if self.count() == 0 {
            self.rows.retain(|r| r.part);
        }
        let row = self.row(true, "", name.trim().trim_end_matches(':'));
        let id = row.id;
        self.rows.push(row);
        self.add(Some(id))
    }

    /// Take a row out. Without its name, a part's rows join the part before.
    pub fn remove(&mut self, id: u32) {
        self.rows.retain(|r| r.id != id);
        if self.rows.is_empty() {
            self.add(None);
        }
    }

    /// Whether row `id` can go one place up (or down).
    pub fn can_move(&self, id: u32, up: bool) -> bool {
        self.beside(id, up).is_some()
    }

    fn beside(&self, id: u32, up: bool) -> Option<(usize, usize)> {
        let at = self.rows.iter().position(|r| r.id == id)?;
        let to = if up { at.checked_sub(1)? } else { at + 1 };
        // Not above the first part's name.
        (to < self.rows.len() && !(to == 0 && self.rows[0].part)).then_some((at, to))
    }

    /// Move row `id` one place, into the next part at the end of its own.
    pub fn shift(&mut self, id: u32, up: bool) {
        if let Some((at, to)) = self.beside(id, up) {
            self.rows.swap(at, to);
        }
    }

    /// A name that the recipe's file cannot hold as a part's ("Steps").
    pub fn bad_name(&self) -> Option<String> {
        self.names().into_iter().find(|name| part(&format!("{name}:")).is_none())
    }

    /// Call the part named `old` `new`.
    pub fn rename(&mut self, old: &str, new: &str) {
        for row in self.rows.iter_mut().filter(|r| r.part && !old.is_empty() && r.text == old) {
            row.text = new.into();
        }
    }
}

/// `2 1/2 cups flour` as its amount and the rest. Both and a space between
/// are the line again.
pub fn split_amount(line: &str) -> (&str, &str) {
    let mut end = 0;
    let mut numbers = 0;
    for word in line.split(' ') {
        let number = word.starts_with(|c: char| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_digit() || "/.-".contains(c));
        let digits = word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        // "350g".
        let joined = numbers == 0 && digits.len() < word.len() && is_unit(digits);
        if number && numbers < 2 {
            numbers += 1;
        } else if !joined && !(numbers > 0 && is_unit(word)) {
            break;
        }
        end += word.len() + 1;
        if !number {
            break;
        }
    }
    let amount = &line[..end.saturating_sub(1).min(line.len())];
    (amount, line.get(end..).unwrap_or(""))
}

/// An amount as its number and unit: `1 1/2 cups`, `350g`.
pub fn split_unit(amount: &str) -> (&str, &str) {
    let at = amount.find(|c: char| c.is_alphabetic()).unwrap_or(amount.len());
    (amount[..at].trim(), amount[at..].trim())
}

/// The units to choose from, one of it and several.
pub const UNITS: [(&str, &str); 14] = [
    ("tsp", "tsp"), ("tbsp", "tbsp"), ("cup", "cups"), ("oz", "oz"), ("lb", "lb"), ("g", "g"), ("kg", "kg"),
    ("ml", "ml"), ("l", "l"), ("pinch", "pinches"), ("clove", "cloves"), ("can", "cans"), ("stick", "sticks"), ("slice", "slices"),
];

/// More words for units, as recipes and cards ("1 c flour, 2 T oil") have
/// them.
const WORDS: &str = "c t teaspoon teaspoons tablespoon tablespoons ounce ounces pound pounds lbs gram grams kilogram kilograms milliliter milliliters liter liters litre litres pint pints quart quarts package packages pkg jar jars bottle bottles dash dashes handful handfuls bunch bunches head heads piece pieces sprig sprigs";

fn is_unit(word: &str) -> bool {
    let word = word.trim_end_matches('.');
    let known = UNITS.iter().flat_map(|(one, more)| [*one, *more]).chain(WORDS.split(' ')).any(|u| u.eq_ignore_ascii_case(word));
    known && !word.is_empty()
}

/// `number` and a unit as an amount, the unit in its form for that many.
pub fn amount(number: &str, unit: &str) -> String {
    let number = number.trim();
    let several = whole(number).is_none_or(|(n, fraction)| n > 1 || n == 1 && !fraction.is_empty());
    let unit = UNITS.iter().find(|(one, more)| unit == *one || unit == *more).map_or(unit, |(one, more)| if several { more } else { one });
    format!("{number} {unit}").trim().to_string()
}

/// `1 1/2` as 1 and `1/2`; `None` for another kind of number ("2-3").
pub fn whole(number: &str) -> Option<(u32, &str)> {
    let number = number.trim();
    let (n, fraction) = match number.split_once(' ') {
        Some((n, fraction)) => (n, fraction),
        None if number.contains('/') => ("", number),
        None => (number, ""),
    };
    Some((if n.is_empty() { 0 } else { n.parse().ok()? }, fraction))
}

/// `number` with one more or less, or ten from 20 up.
pub fn step(number: &str, up: bool) -> String {
    let Some((n, fraction)) = whole(number) else { return number.into() };
    let n = if up { n.saturating_add(if n >= 20 { 10 } else { 1 }) } else { n.saturating_sub(if n > 20 { 10 } else { 1 }) };
    join(n, fraction)
}

/// `number` with `fraction` for its own, or without when it has that one.
pub fn with_fraction(number: &str, fraction: &str) -> String {
    let (n, old) = whole(number).unwrap_or((0, ""));
    join(n, if old == fraction { "" } else { fraction })
}

fn join(n: u32, fraction: &str) -> String {
    match (n, fraction) {
        (0, fraction) => fraction.into(),
        (n, "") => n.to_string(),
        (n, fraction) => format!("{n} {fraction}"),
    }
}

/// The timer that the frame gives a step, in words: the first number before
/// "min", "hour", "hr" or "sec", as `duration` in its recipes screen
/// (`frame-ui`) finds it.
pub fn timer(step: &str) -> Option<String> {
    let mut rest = step;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        rest = &rest[at..];
        let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let n = digits(rest);
        let mut tenths = rest[..n].parse::<u32>().unwrap_or(u32::MAX).saturating_mul(10);
        rest = &rest[n..];
        if let Some(more) = rest.strip_prefix('.').filter(|r| digits(r) > 0) {
            tenths = tenths.saturating_add(u32::from(more.as_bytes()[0] - b'0'));
            rest = &more[digits(more)..];
        }
        let unit = rest.trim_start_matches([' ', '-']);
        let starts = |w: &str| unit.get(..w.len()).is_some_and(|u| u.eq_ignore_ascii_case(w));
        let scale = if starts("min") { 60 } else if starts("hour") || starts("hr") { 3600 } else if starts("sec") { 1 } else { continue };
        let seconds = tenths.saturating_mul(scale) / 10;
        if seconds == 0 || seconds > 24 * 3600 {
            return None;
        }
        let units = [(seconds / 3600, "h"), (seconds / 60 % 60, "min"), (seconds % 60, "s")];
        return Some(units.iter().filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}")).collect::<Vec<_>>().join(" "));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn keeps_every_line_as_it_was() {
        let all = lines(&["Salt to taste", "Dough:", "2 1/2 cups flour", "350g butter", "1 (14 oz) can milk", "2-3 eggs", "1 cup", "Frosting:", "4 oz. cream cheese", "3"]);
        for amounts in [true, false] {
            assert_eq!(Draft::new(&all, amounts).lines(), all);
        }
        assert_eq!(Draft::new(&[], true).lines(), lines(&[]));
    }

    #[test]
    fn tells_amounts_from_names() {
        let split = [
            ("2 1/2 cups flour", ("2 1/2 cups", "flour")), ("4 large eggs", ("4", "large eggs")), ("350g butter", ("350g", "butter")),
            ("salt", ("", "salt")), ("2-3 cloves garlic", ("2-3 cloves", "garlic")), ("7up", ("", "7up")), ("", ("", "")),
        ];
        for (line, both) in split {
            assert_eq!(split_amount(line), both, "{line}");
        }
        assert_eq!((split_unit("1 1/2 cups"), split_unit("350g"), split_unit("3")), (("1 1/2", "cups"), ("350", "g"), ("3", "")));
    }

    #[test]
    fn changes_amounts() {
        assert_eq!([amount("1", "cups"), amount("1/2", "cup"), amount("1 1/2", "cup"), amount("2-3", "clove"), amount("2", ""), amount("", "pinches")], ["1 cup", "1/2 cup", "1 1/2 cups", "2-3 cloves", "2", "pinch"]);
        assert_eq!([step("", true), step("1/2", true), step("1", false), step("350", true), step("20", false), step("2-3", true)], ["1", "1 1/2", "", "360", "19", "2-3"]);
        assert_eq!([with_fraction("1", "1/2"), with_fraction("1 1/2", "1/2"), with_fraction("1 1/2", "3/4"), with_fraction("", "1/4")], ["1 1/2", "1", "1 3/4", "1/4"]);
    }

    #[test]
    fn rows_move_between_parts() {
        let mut d = Draft::new(&lines(&["Dough:", "a", "Icing:", "b"]), false);
        let parts = d.parts();
        assert_eq!(parts.len(), 2);
        let a = d.items(parts[0])[0];
        assert!(!d.can_move(a, true));
        d.shift(a, false);
        assert_eq!(d.lines(), lines(&["Dough:", "Icing:", "a", "b"]));
        assert_eq!((d.number(a), d.count()), (1, 2));
        let new = d.add(parts[0]);
        d.get_mut(new).unwrap().text = "Mix these:".into();
        assert_eq!(d.lines(), lines(&["Dough:", "Mix these", "Icing:", "a", "b"]));
        d.remove(parts[1].unwrap());
        d.rename("Dough", "Base");
        assert_eq!(d.lines(), lines(&["Base:", "Mix these", "a", "b"]));
    }

    #[test]
    fn a_first_part_takes_the_place_of_the_empty_row() {
        let mut d = Draft::new(&[], true);
        let row = d.add_part("Dough:");
        assert_eq!((d.parts().len(), d.items(d.parts()[0])), (1, vec![row]));
        d.add_part("Steps");
        assert_eq!(d.bad_name(), Some("Steps".into()));
    }

    #[test]
    fn a_typed_amount_goes_to_its_place() {
        let mut d = Draft::new(&[], true);
        let first = d.items(None)[0];
        d.get_mut(first).unwrap().text = "2 cups flour".into();
        let next = d.add_after(first, "1/2 tsp salt", true);
        let row = |d: &Draft, id| d.get(id).map(|r| (r.amount.clone(), r.text.clone())).unwrap();
        assert_eq!(row(&d, first), ("2 cups".into(), "flour".into()));
        assert_eq!(row(&d, next), ("1/2 tsp".into(), "salt".into()));
        assert_eq!(d.lines(), lines(&["2 cups flour", "1/2 tsp salt"]));
    }

    #[test]
    fn finds_the_frames_timers() {
        let timers = [("Bake 20-25 minutes", Some("25 min")), ("Heat to 350 F, 1.5 hours", Some("1 h 30 min")), ("Beat 45 sec", Some("45 s")), ("Add 2 eggs", None), ("Rest 0 min", None)];
        for (step, words) in timers {
            assert_eq!(timer(step).as_deref(), words, "{step}");
        }
    }
}
