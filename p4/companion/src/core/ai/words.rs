/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Text as the words the models know, and back.

use std::collections::HashMap;

/// The byte that stands for `c` in the models' lists of words: printable
/// ones are themselves, the others follow after 255.
fn byte(c: char) -> Option<u8> {
    let shown = |b: u8| matches!(b, 33..=126 | 161..=172 | 174..=255);
    match u32::from(c) {
        c @ 0..=255 => Some(c as u8).filter(|b| shown(*b)),
        c => (0..=255u8).filter(|b| !shown(*b)).nth(c as usize - 256),
    }
}

/// The words a model knows.
pub struct Words {
    list: Vec<String>,
    ids: HashMap<String, u32>,
    /// Which two pieces join, the first ones first.
    joins: HashMap<String, usize>,
    letters: [char; 256],
}

impl Words {
    pub fn new(words: Vec<String>, merges: Vec<String>) -> Self {
        let mut letters = ['\0'; 256];
        for c in (33..=512).filter_map(char::from_u32) {
            if let Some(b) = byte(c) {
                letters[usize::from(b)] = c;
            }
        }
        Words { ids: words.iter().cloned().zip(0..).collect(), list: words, joins: merges.into_iter().zip(0..).collect(), letters }
    }

    pub fn count(&self) -> u32 {
        self.list.len() as u32
    }

    /// What word `id` is in a text; it may end within a character.
    pub fn bytes(&self, id: u32) -> Vec<u8> {
        self.list.get(id as usize).map_or(Vec::new(), |w| w.chars().filter_map(byte).collect())
    }

    /// `text` as words.
    pub fn write(&self, text: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for part in parts(text) {
            let mut pieces: Vec<String> = part.bytes().map(|b| self.letters[usize::from(b)].to_string()).collect();
            loop {
                let join = |i: usize| self.joins.get(&format!("{} {}", pieces[i], pieces[i + 1])).map(|rank| (*rank, i));
                let Some((_, i)) = (0..pieces.len().saturating_sub(1)).filter_map(join).min() else { break };
                let second = pieces.remove(i + 1);
                pieces[i] += &second;
            }
            out.extend(pieces.iter().filter_map(|p| self.ids.get(p)));
        }
        out
    }
}

/// `text` cut where no word goes across: letters with the space before
/// them, single digits, signs, line ends and spaces.
fn parts(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let run = |from: usize, is: &dyn Fn(char) -> bool| from + rest[from..].chars().take_while(|c| is(*c)).map(char::len_utf8).sum::<usize>();
        let letter = |c: char| c.is_alphabetic();
        let sign = |c: char| !c.is_whitespace() && !c.is_alphabetic() && !c.is_numeric();
        let after = |c: char| if c == ' ' { 1 } else { 0 };
        let next = first.len_utf8();
        let joined = !letter(first) && !first.is_numeric() && !matches!(first, '\r' | '\n') && rest[next..].starts_with(letter);
        let end = if first == '\'' && ending(&rest[1..]) > 0 {
            1 + ending(&rest[1..])
        } else if letter(first) || joined {
            run(next, &letter)
        } else if first.is_numeric() {
            next
        } else if rest[after(first)..].starts_with(sign) {
            run(run(after(first), &sign), &|c| matches!(c, '\r' | '\n'))
        } else {
            let spaces = run(0, &char::is_whitespace);
            match rest[..spaces].rfind(['\r', '\n']) {
                Some(line) => line + 1,
                // The last space belongs to what follows.
                None if spaces < rest.len() && spaces > next => rest[..spaces].char_indices().next_back().map_or(spaces, |(i, _)| i),
                None => spaces,
            }
        };
        let (part, more) = rest.split_at(end);
        out.push(part);
        rest = more;
    }
    out
}

/// The length of an ending like that of "it's" at the start of `text`.
fn ending(text: &str) -> usize {
    ["ll", "re", "ve", "s", "t", "m", "d"].iter().find(|e| text.get(..e.len()).is_some_and(|t| t.eq_ignore_ascii_case(e))).map_or(0, |e| e.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts() {
        assert_eq!(parts("It's 12 cups,\n\n  don't (stir)!\n"), ["It", "'s", " ", "1", "2", " cups", ",\n\n", " ", " don", "'t", " (", "stir", ")!\n"]);
    }

    #[test]
    fn joins() {
        let list = |t: &str| t.split(',').map(String::from).collect::<Vec<_>>();
        let w = Words::new(list("a,b,Ġ,ab,Ġab,Ċ"), list("a b,Ġ ab"));
        assert_eq!(w.write("ab ab\nba"), [3, 4, 5, 1, 0]);
        assert_eq!(w.bytes(4), b" ab");
    }
}
