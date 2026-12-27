/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A recipe's parts, borrowed from its text.
#[derive(Clone, Copy)]
pub struct Recipe<'a> {
    pub title: &'a str,
    text: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Notes,
    Ingredients,
    Steps,
}

fn heading(line: &str) -> Option<Section> {
    let word = line
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_end_matches(':')
        .trim();
    let is = |w: &str| word.eq_ignore_ascii_case(w);
    if is("ingredients") {
        Some(Section::Ingredients)
    } else if is("steps")
        || is("method")
        || is("directions")
        || is("instructions")
        || is("preparation")
    {
        Some(Section::Steps)
    } else {
        None
    }
}

/// A list line without its mark (`-`, `*`, `1.`, `2)`).
pub(super) fn unmarked(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(['-', '*']) {
        return rest.trim_start();
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line
        .get(digits..)
        .and_then(|rest| rest.strip_prefix(['.', ')']))
    {
        // Not the 1 of "1.5 cups".
        Some(rest) if digits > 0 && !rest.starts_with(|c: char| c.is_ascii_digit()) => rest.trim_start(),
        _ => line,
    }
}

/// The name of the part a line begins (`Dough:`); a list line begins none.
pub(super) fn part(line: &str) -> Option<&str> {
    let line = line.trim();
    let name = line.strip_suffix(':')?.trim_end();
    (!name.is_empty() && name.len() <= PART_MAX && unmarked(line) == line).then_some(name)
}

/// Whether a part of the steps is one of the ingredients: one name holds
/// the other ("Filling", "Cinnamon filling"; case ignored).
pub(super) fn same_part(a: &str, b: &str) -> bool {
    let (long, short) = if a.len() < b.len() { (b, a) } else { (a, b) };
    !short.is_empty() && long.as_bytes().windows(short.len()).any(|w| w.eq_ignore_ascii_case(short.as_bytes()))
}

/// The tags of a `Tags: a, b` note.
pub(super) fn tags_line(line: &str) -> Option<&str> {
    let line = line.trim();
    line.get(..5)
        .filter(|head| head.eq_ignore_ascii_case("tags:"))
        .and_then(|_| line.get(5..))
}

/// The recipe file `text` with the tag called `tag`, or without it, into
/// `out`; the rest stays as written. Returns its length, or `None` when it
/// does not fit.
pub fn with_tag(text: &str, tag: &str, on: bool, out: &mut [u8]) -> Option<usize> {
    use core::fmt::Write;
    let tags = |line| tags_line(line).into_iter().flat_map(|t| t.split(',')).map(str::trim).filter(|t| !t.is_empty());
    // Its first `Tags:` note, else a new one under the title.
    let old = text.lines().position(|l| tags_line(l).is_some());
    let title = text.lines().position(|l| !l.trim().is_empty())?;
    let size = out.len();
    let mut w = Text { buf: out, len: 0 };
    for (i, l) in text.lines().enumerate() {
        if Some(i) != old {
            let _ = writeln!(w, "{l}");
        }
        if Some(i) == old || old.is_none() && i == title {
            let kept = tags(if old.is_some() { l } else { "" }).filter(|t| !t.eq_ignore_ascii_case(tag));
            let mut start = "Tags: ";
            for t in kept.chain(on.then_some(tag)) {
                let _ = write!(w, "{start}{t}");
                start = ", ";
            }
            if start == ", " {
                let _ = writeln!(w);
            }
        }
    }
    // A full buffer: it was cut.
    (w.len < size).then_some(w.len)
}

/// Whether `picture` is one of the pictures of the recipe in file
/// `recipe`: its name, or its name with a number after `_`, ` ` or `-`,
/// as a JPEG (case ignored).
pub fn picture_of(recipe: &[u8], picture: &[u8]) -> bool {
    let stem = |n: &[u8]| -> (usize, usize) {
        let dot = n.iter().rposition(|&c| c == b'.').unwrap_or(n.len());
        (dot, n.len())
    };
    let (dot, _) = stem(recipe);
    let (pdot, plen) = stem(picture);
    let ext = &picture[pdot..plen];
    let jpeg = [b".jpg".as_slice(), b".jpeg"].iter().any(|e| ext.eq_ignore_ascii_case(e));
    let (Some(base), Some(name)) = (recipe.get(..dot), picture.get(..pdot)) else {
        return false;
    };
    if !jpeg || name.len() < base.len() || !name[..base.len()].eq_ignore_ascii_case(base) {
        return false;
    }
    match &name[base.len()..] {
        [] => true,
        [b'_' | b' ' | b'-', digits @ ..] => !digits.is_empty() && digits.iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

impl<'a> Recipe<'a> {
    pub fn parse(text: &'a str) -> Self {
        let title = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let body = text.trim_start();
        let body = body
            .get(body.find(title).map_or(0, |i| i + title.len())..)
            .unwrap_or("");
        Recipe {
            title: title.trim_start_matches('#').trim(),
            text: body,
        }
    }

    /// The lines of `section`, without marks or blank lines; true for the
    /// name of a part (never among the notes).
    pub(super) fn entries(self, want: Section) -> impl Iterator<Item = (bool, &'a str)> + Clone {
        let any_heading = self.text.lines().any(|l| heading(l).is_some());
        self.text
            .lines()
            .scan(Section::Notes, move |section, line| {
                if let Some(s) = heading(line) {
                    *section = s;
                    return Some(None);
                }
                // A file without headings is all steps (but its tags).
                let here = if any_heading {
                    *section
                } else if tags_line(line).is_some() {
                    Section::Notes
                } else {
                    Section::Steps
                };
                Some((here == want).then(|| match part(line) {
                    Some(name) if want != Section::Notes => (true, name),
                    _ => (false, unmarked(line)),
                }))
            })
            .flatten()
            .filter(|(_, l)| !l.is_empty())
    }

    /// The same without the names of the parts.
    pub(super) fn lines(self, want: Section) -> impl Iterator<Item = &'a str> + Clone {
        self.entries(want).filter(|(part, _)| !part).map(|(_, l)| l)
    }

    /// The names of the parts its ingredients are in.
    pub(super) fn parts(self) -> impl Iterator<Item = &'a str> + Clone {
        self.entries(Section::Ingredients).filter(|(part, _)| *part).map(|(_, l)| l)
    }

    /// The part step `step` belongs to.
    pub(super) fn step_part(self, step: usize) -> Option<&'a str> {
        let mut name = None;
        let mut steps = 0;
        for (part, line) in self.entries(Section::Steps) {
            if part {
                name = Some(line);
            } else if steps == step {
                return name;
            } else {
                steps += 1;
            }
        }
        None
    }

    pub fn notes(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Notes)
    }

    /// The tags of its `Tags:` note.
    pub fn tags(self) -> impl Iterator<Item = &'a str> + Clone {
        self.notes()
            .find_map(tags_line)
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }

    pub fn ingredients(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Ingredients)
    }

    pub fn steps(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Steps)
    }
}

/// The time a step names, in seconds: the number before "min", "hour",
/// "hr" or "sec" ("bake 20-25 minutes" gives 25 minutes).
pub fn duration(step: &str) -> Option<u32> {
    let bytes = step.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // Whole and tenths ("1.5 hours").
        let mut tenths = 0u32;
        while let Some(d) = bytes.get(i).filter(|d| d.is_ascii_digit()) {
            tenths = tenths
                .saturating_mul(10)
                .saturating_add(u32::from(d - b'0') * 10);
            i += 1;
        }
        if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
            tenths += u32::from(bytes[i + 1] - b'0');
            i += 2;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        let unit = step.get(i..)?.trim_start_matches([' ', '-']).as_bytes();
        let starts = |w: &[u8]| unit.len() >= w.len() && unit[..w.len()].eq_ignore_ascii_case(w);
        let scale = if starts(b"min") {
            60
        } else if starts(b"hour") || starts(b"hr") {
            3600
        } else if starts(b"sec") {
            1
        } else {
            continue;
        };
        return Some(tenths.saturating_mul(scale) / 10).filter(|&s| s > 0 && s <= 24 * 3600);
    }
    None
}
