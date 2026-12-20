/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A recipe as the app edits it, and as the frame reads it: the title on
//! the first line, notes, an `Ingredients` heading with one per line, a
//! `Steps` heading with one step per line. The same rules as the frame's
//! reader (`frame-ui`'s recipes screen).

/// The parts of a recipe, one line per entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipe {
    pub title: String,
    pub notes: Vec<String>,
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Notes,
    Ingredients,
    Steps,
}

fn heading(line: &str) -> Option<Section> {
    let word = line.trim().trim_start_matches('#').trim().trim_end_matches(':').trim().to_ascii_lowercase();
    match word.as_str() {
        "ingredients" => Some(Section::Ingredients),
        "steps" | "method" | "directions" | "instructions" | "preparation" => Some(Section::Steps),
        _ => None,
    }
}

/// A list line without its mark (`-`, `*`, `1.`, `2)`).
fn unmarked(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(['-', '*']) {
        return rest.trim_start();
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line[digits..].strip_prefix(['.', ')']) {
        Some(rest) if digits > 0 => rest.trim_start(),
        _ => line,
    }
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
            let line = unmarked(line);
            if line.is_empty() {
                continue;
            }
            match section {
                Section::Notes => r.notes.push(line.into()),
                Section::Ingredients => r.ingredients.push(line.into()),
                Section::Steps => r.steps.push(line.into()),
            }
        }
        r
    }

    /// From the editor's fields: one entry per line of each box.
    pub fn from_fields(title: &str, notes: &str, ingredients: &str, steps: &str) -> Self {
        Recipe {
            title: title.trim().to_string(),
            notes: lines(notes),
            ingredients: lines(ingredients).iter().map(|l| unmarked(l).to_string()).collect(),
            steps: lines(steps).iter().map(|l| unmarked(l).to_string()).collect(),
        }
    }

    /// As a file.
    pub fn text(&self) -> String {
        let mut out = format!("{}\n", self.title);
        for note in &self.notes {
            out += &format!("{note}\n");
        }
        if !self.ingredients.is_empty() {
            out += "\nIngredients\n";
            for i in &self.ingredients {
                out += &format!("- {i}\n");
            }
        }
        if !self.steps.is_empty() {
            out += "\nSteps\n";
            for (n, s) in self.steps.iter().enumerate() {
                out += &format!("{}. {s}\n", n + 1);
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
    fn from_the_editor() {
        let r = Recipe::from_fields(" Chili! ", "", "2 cans beans\n\n- 1 onion\n", "1. Brown the onion\nSimmer 20 min");
        assert_eq!(r.ingredients, ["2 cans beans", "1 onion"]);
        assert_eq!(r.steps, ["Brown the onion", "Simmer 20 min"]);
        assert_eq!(r.file_name(), "Chili.txt");
        assert_eq!(Recipe::parse("Toast\nToast the bread.\n").steps, ["Toast the bread."]);
    }
}
