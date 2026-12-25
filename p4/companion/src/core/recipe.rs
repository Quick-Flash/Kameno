/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A recipe as the app edits it, and as the frame reads it: the title on
//! the first line, notes, an `Ingredients` heading with one per line, a
//! `Steps` heading with one step per line. A dish made of parts names each
//! above its ingredients and its steps, on a line ending in a colon and
//! without a list mark (`Dough:`, `Frosting:`). The same rules as the frame's
//! reader (`frame-ui`'s recipes screen).

use super::sort::plain;

/// What a recipe holds, one line per entry. Among the ingredients and the
/// steps, a [`part`] is the name of what follows, with its colon.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipe {
    pub title: String,
    /// From its `Tags: a, b` note: the frame's list filters by them.
    pub tags: Vec<String>,
    pub notes: Vec<String>,
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Notes,
    Ingredients,
    Steps,
}

pub(super) fn heading(line: &str) -> Option<Section> {
    let word = line.trim().trim_start_matches('#').trim().trim_end_matches(':').trim().to_ascii_lowercase();
    match word.as_str() {
        "ingredients" => Some(Section::Ingredients),
        "steps" | "method" | "directions" | "instructions" | "preparation" => Some(Section::Steps),
        _ => None,
    }
}

/// A list line without its mark (`-`, `*`, `1.`, `2)`).
pub(super) fn unmarked(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(['-', '*']) {
        return rest.trim_start();
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line[digits..].strip_prefix(['.', ')']) {
        // Not the 1 of "1.5 cups".
        Some(rest) if digits > 0 && !rest.starts_with(|c: char| c.is_ascii_digit()) => rest.trim_start(),
        _ => line,
    }
}

/// Longest name of a part (bytes).
const PART_MAX: usize = 48;

/// The name of the part of the dish a line begins (`Dough:`); a list line
/// begins none.
pub fn part(line: &str) -> Option<&str> {
    let line = line.trim();
    let name = line.strip_suffix(':')?.trim_end();
    (!name.is_empty() && name.len() <= PART_MAX && unmarked(line) == line && heading(line).is_none()).then_some(name)
}

/// A line of the ingredients or steps: a part's name, or without its mark.
pub(super) fn entry(line: &str) -> String {
    if let Some(name) = part(line) {
        return format!("{name}:");
    }
    let line = unmarked(line);
    // "1. Mix these:" is a step, also without its number.
    part(line).unwrap_or(line).to_string()
}

/// `a, b,c` as its tags.
fn split_tags(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect()
}

/// Non-empty lines of `text`, trimmed.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

impl Recipe {
    pub fn parse(text: &str) -> Self {
        let mut lines = text.lines().map(str::trim).skip_while(|l| l.is_empty());
        let title = lines.next().unwrap_or("").trim_start_matches('#').trim().to_string();
        let body: Vec<&str> = lines.collect();
        let any_heading = body.iter().any(|l| heading(l).is_some());
        let mut r = Recipe { title, ..Recipe::default() };
        let mut section = if any_heading { Section::Notes } else { Section::Steps };
        for line in body {
            if let Some(s) = heading(line) {
                section = s;
                continue;
            }
            let whole = line;
            let line = unmarked(line);
            if line.is_empty() {
                continue;
            }
            // The first `Tags:` note (a file without headings has no notes).
            let tags = line.get(..5).filter(|h| h.eq_ignore_ascii_case("tags:")).and_then(|_| line.get(5..));
            if let Some(tags) = tags.filter(|_| r.tags.is_empty() && (section == Section::Notes || !any_heading)) {
                r.tags = split_tags(tags);
                continue;
            }
            match section {
                Section::Notes => r.notes.push(line.into()),
                Section::Ingredients => r.ingredients.push(entry(whole)),
                Section::Steps => r.steps.push(entry(whole)),
            }
        }
        r
    }

    /// From the editor's fields: tags separated by commas, one entry per
    /// line of each other box, in the characters the frame shows.
    pub fn from_fields(title: &str, tags: &str, notes: &str, ingredients: &str, steps: &str) -> Self {
        let [title, tags, notes, ingredients, steps] = [title, tags, notes, ingredients, steps].map(plain);
        Recipe {
            title: title.trim().to_string(),
            tags: split_tags(&tags),
            notes: lines(&notes),
            ingredients: lines(&ingredients).iter().map(|l| entry(l)).collect(),
            steps: lines(&steps).iter().map(|l| entry(l)).collect(),
        }
    }

    /// As a file.
    pub fn text(&self) -> String {
        let mut out = format!("{}\n", self.title);
        if !self.tags.is_empty() {
            out += &format!("Tags: {}\n", self.tags.join(", "));
        }
        for note in &self.notes {
            out += &format!("{note}\n");
        }
        if !self.ingredients.is_empty() {
            out += "\nIngredients\n";
            for i in &self.ingredients {
                out += &if part(i).is_some() { format!("{i}\n") } else { format!("- {i}\n") };
            }
        }
        if !self.steps.is_empty() {
            out += "\nSteps\n";
            for (n, s) in numbered(&self.steps) {
                out += &n.map_or(format!("{s}\n"), |n| format!("{n}. {s}\n"));
            }
        }
        out
    }

    /// The file name for its title (as the frame names one it writes):
    /// letters, digits and dashes, `_` for spaces, `.txt`.
    pub fn file_name(&self) -> String {
        let mut stem = String::new();
        for c in self.title.chars() {
            match c {
                ' ' if !stem.is_empty() && !stem.ends_with('_') => stem.push('_'),
                c if c.is_ascii_alphanumeric() || c == '-' => stem.push(c),
                _ => {}
            }
        }
        let stem = stem.trim_end_matches('_');
        let stem: String = stem.chars().take(56).collect();
        format!("{}.txt", if stem.is_empty() { "Recipe" } else { &stem })
    }
}

/// Each line with its number, from 1; a part's name has none.
pub fn numbered(lines: &[String]) -> impl Iterator<Item = (Option<usize>, &String)> {
    lines.iter().scan(0, |n, line| {
        let item = part(line).is_none();
        *n += usize::from(item);
        Some((item.then_some(*n), line))
    })
}

/// The file's name without its extension.
fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// Whether `picture` is a picture of the recipe in `file`, as the frame
/// decides: the recipe's name, or it with a number after `_`, ` ` or `-`,
/// as a JPEG (case ignored).
pub fn picture_of(file: &str, picture: &str) -> bool {
    let Some((name, ext)) = picture.rsplit_once('.') else { return false };
    let base = stem(file);
    let jpeg = ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg");
    if !jpeg || name.len() < base.len() || !name.is_char_boundary(base.len()) || !name[..base.len()].eq_ignore_ascii_case(base) {
        return false;
    }
    let rest = &name[base.len()..];
    rest.is_empty()
        || rest.strip_prefix(['_', ' ', '-']).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A name for another picture of the recipe in `file`, not one in `taken`
/// (case ignored): `<name>.jpg`, then `<name>_2.jpg`, ...
pub fn picture_name(file: &str, taken: &[String]) -> String {
    let base = stem(file);
    (1..)
        .map(|k| if k == 1 { format!("{base}.jpg") } else { format!("{base}_{k}.jpg") })
        .find(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n)))
        .unwrap_or_default()
}

/// `picture`'s name once its recipe `old` is renamed to `new` (its number
/// kept).
pub fn renamed_picture(old: &str, new: &str, picture: &str) -> String {
    format!("{}{}", stem(new), picture.get(stem(old).len()..).unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANCAKES: &str = "# Fluffy pancakes\r\nServes 4.\r\n\r\nIngredients:\r\n- 2 cups flour\r\n- 2 eggs\r\n\r\nSteps\r\n1. Whisk.\r\n2) Rest 10 minutes.\r\n";

    #[test]
    fn reads_and_writes() {
        let r = Recipe::parse(PANCAKES);
        assert_eq!(r.title, "Fluffy pancakes");
        assert_eq!(r.notes, ["Serves 4."]);
        assert_eq!(r.ingredients, ["2 cups flour", "2 eggs"]);
        assert_eq!(r.steps, ["Whisk.", "Rest 10 minutes."]);
        let text = r.text();
        assert_eq!(text, "Fluffy pancakes\nServes 4.\n\nIngredients\n- 2 cups flour\n- 2 eggs\n\nSteps\n1. Whisk.\n2. Rest 10 minutes.\n");
        assert_eq!(Recipe::parse(&text), r);
        assert_eq!(r.file_name(), "Fluffy_pancakes.txt");
    }

    #[test]
    fn parts() {
        let rolls = "Rolls\nFor two:\n\nIngredients\nDough:\n- 2 cups flour\nFrosting:\n- 4 oz cream cheese\n\nSteps\n1. Heat the oven.\nDough:\n2. Knead.\nFrosting:\n3. Beat.\n";
        let r = Recipe::parse(rolls);
        assert_eq!(r.notes, ["For two:"]);
        assert_eq!(r.ingredients, ["Dough:", "2 cups flour", "Frosting:", "4 oz cream cheese"]);
        assert_eq!(r.text(), rolls);
        assert_eq!(Recipe::from_fields("Rolls", "", "For two:", &r.ingredients.join("\n"), &r.steps.join("\n")), r);
        // A list line is no name, however it ends, and stays none.
        let r = Recipe::parse("Tea\nSteps\n1. Do this:\n2. Brew.\n");
        assert_eq!(r.steps, ["Do this", "Brew."]);
    }

    #[test]
    fn pictures() {
        assert!(picture_of("Lasagna.txt", "lasagna_2.JPG"));
        assert!(picture_of("Lasagna.txt", "Lasagna.jpeg"));
        assert!(!picture_of("Lasagna.txt", "Lasagna_rolls.jpg"));
        assert!(!picture_of("Pasta.txt", "Pasta_.jpg"));
        let taken = vec!["Lasagna.jpg".to_string(), "lasagna_2.jpg".to_string()];
        assert_eq!(picture_name("Lasagna.txt", &taken), "Lasagna_3.jpg");
        assert_eq!(picture_name("Chili.txt", &taken), "Chili.jpg");
        assert_eq!(renamed_picture("Lasagna.txt", "Veggie_lasagna.txt", "lasagna_2.jpg"), "Veggie_lasagna_2.jpg");
    }

    #[test]
    fn from_the_editor() {
        let r = Recipe::from_fields(" Chili! ", "dinner,, spicy ", "", "2 cans beans\n\n- 1 onion\n", "1. Brown the onion\nSimmer 20 min");
        assert_eq!(r.tags, ["dinner", "spicy"]);
        assert!(r.text().starts_with("Chili!\nTags: dinner, spicy\n"));
        assert_eq!(Recipe::parse(&r.text()), r);
        assert_eq!(r.ingredients, ["2 cans beans", "1 onion"]);
        assert_eq!(r.steps, ["Brown the onion", "Simmer 20 min"]);
        assert_eq!(r.file_name(), "Chili.txt");
        assert_eq!(Recipe::parse("Dough\nIngredients\n1.5 cups flour\n2.water").ingredients, ["1.5 cups flour", "water"]);
        assert_eq!(Recipe::parse("Toast\nToast the bread.\n").steps, ["Toast the bread."]);
        let toast = Recipe::parse("Toast\ntags: quick\nToast the bread.\n");
        assert_eq!((toast.tags, toast.steps), (vec!["quick".to_string()], vec!["Toast the bread.".to_string()]));
    }
}
