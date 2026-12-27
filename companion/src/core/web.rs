/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A recipe from its web page. Recipe sites describe their recipes for
//! search engines (schema.org's `Recipe`, as JSON-LD in the page): that is
//! taken when there, else the page's text between its headings.

use std::time::Duration;

use serde_json::Value;

use super::recipe::{Recipe, Section, heading};
use super::sort::{first_named, names_part, part_line, part_lines, plain, sort};

/// Largest page and picture read.
const PAGE_MAX: u64 = 12 * 1024 * 1024;
const PICTURE_MAX: u64 = 24 * 1024 * 1024;

/// The link in `text`, when it holds little else (a phone's browser shares
/// a page as its title and link).
pub fn link(text: &str) -> Option<&str> {
    let link = text.split_whitespace().find(|w| w.starts_with("https://") || w.starts_with("http://"))?;
    (text.len() - link.len() < 300 && text.lines().count() < 4).then_some(link)
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    agent
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (compatible; RecipeImport/1.0)")
        .header("Accept", "text/html,image/jpeg,image/png,image/webp,*/*;q=0.5")
        .call()
        .and_then(|r| r.into_body().with_config().limit(limit).read_to_vec())
        .map_err(|e| match e {
            ureq::Error::StatusCode(401 | 402 | 403 | 429 | 503) => {
                "This site does not let apps read it. Copy the recipe's text from the page and paste that instead.".into()
            }
            ureq::Error::StatusCode(404 | 410) => "There is no such page.".into(),
            e => format!("Could not open the page: {e}"),
        })
}

/// The recipe at `url`, and its picture's bytes when it has one.
pub fn recipe(url: &str) -> Result<(Recipe, Option<Vec<u8>>), String> {
    let page = String::from_utf8_lossy(&get(url, PAGE_MAX)?).into_owned();
    let (mut recipe, picture) = read(&page).ok_or("No recipe found on this page. Copy its text from the page and paste that instead.")?;
    if let Some(site) = url.split('/').nth(2) {
        recipe.notes.push(format!("From {}", site.trim_start_matches("www.")));
    }
    // The recipe is worth having without its picture.
    let picture = picture.filter(|p| p.starts_with("http")).and_then(|p| get(&p, PICTURE_MAX).ok());
    Ok((recipe, picture))
}

/// The recipe in `page` and its picture's address.
fn read(page: &str) -> Option<(Recipe, Option<String>)> {
    let described = scripts(page).find_map(|json| {
        // Line breaks inside strings are common, and not JSON.
        let json: String = json.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let value: Value = serde_json::from_str(json.trim().trim_end_matches(';')).ok()?;
        let found = find(&value)?;
        let mut recipe = from_schema(found);
        recipe.ingredients = in_parts(recipe.ingredients, page);
        recipe.steps = part_lines(&recipe.steps);
        (!recipe.ingredients.is_empty() || !recipe.steps.is_empty()).then(|| (recipe, address(&found["image"])))
    });
    described.or_else(|| Some((from_text(page)?, meta(page, "og:image"))))
}

/// `text` in lower case, byte for byte in the same places.
fn lower(text: &str) -> String {
    text.to_ascii_lowercase()
}

/// What the page's `ld+json` scripts hold.
fn scripts(page: &str) -> impl Iterator<Item = &str> {
    let small = lower(page);
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let tag = at + small[at..].find("<script")?;
            let from = tag + small[tag..].find('>')? + 1;
            let to = from + small[from..].find("</script")?;
            at = to;
            if small[tag..from].contains("ld+json") {
                return Some(&page[from..to]);
            }
        }
    })
}

/// The object of type `Recipe`, at any depth.
fn find(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(all) => all.iter().find_map(find),
        Value::Object(all) => {
            let is = |t: &Value| t.as_str().is_some_and(|t| t.rsplit('/').next() == Some("Recipe"));
            let kind = &value["@type"];
            if is(kind) || kind.as_array().is_some_and(|k| k.iter().any(is)) {
                return Some(value);
            }
            all.values().find_map(find)
        }
        _ => None,
    }
}

/// The texts of a string, a list of them, or an object's `text` or `name`.
fn texts(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.extend(strip(s).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from)),
        Value::Number(n) => out.push(n.to_string()),
        Value::Array(all) => all.iter().for_each(|v| texts(v, out)),
        Value::Object(o) => match (o.get("itemListElement"), o.get("text"), o.get("name")) {
            // A section: its name, then its steps.
            (Some(steps), _, name) => {
                let title = name.and_then(Value::as_str).map(strip).filter(|t| !t.trim().is_empty() && heading(t).is_none());
                out.extend(title.map(|t| part_line(&t)));
                texts(steps, out);
            }
            // "Make the dough", as a step's own heading.
            (_, Some(text), Some(Value::String(name))) if name.to_ascii_lowercase().starts_with("make the ") && !text.as_str().is_some_and(|t| t.starts_with(name.as_str())) => {
                out.push(part_line(&strip(name)));
                texts(text, out);
            }
            (_, Some(text), _) => texts(text, out),
            (_, _, Some(name)) => texts(name, out),
            _ => {}
        },
        _ => {}
    }
}

fn all(value: &Value) -> Vec<String> {
    let mut out = Vec::new();
    texts(value, &mut out);
    out
}

fn address(image: &Value) -> Option<String> {
    match image {
        Value::String(s) => Some(entities(s)),
        Value::Array(all) => all.iter().find_map(address),
        Value::Object(o) => o.get("url").or(o.get("contentUrl")).and_then(address),
        _ => None,
    }
}

/// `PT1H30M` as "1 h 30 min".
fn time(value: &Value) -> Option<String> {
    let text = value.as_str()?.strip_prefix('P')?;
    let (mut minutes, mut number, mut clock) = (0, 0, false);
    for c in text.chars() {
        match c {
            '0'..='9' => number = (number * 10 + c as u32 - '0' as u32).min(100_000),
            'T' => clock = true,
            _ => {
                minutes += number * match c { 'D' => 24 * 60, 'H' => 60, 'M' if clock => 1, _ => 0 };
                number = 0;
            }
        }
    }
    match (minutes / 60, minutes % 60) {
        (0, 0) => None,
        (0, m) => Some(format!("{m} min")),
        (h, 0) => Some(format!("{h} h")),
        (h, m) => Some(format!("{h} h {m} min")),
    }
}

/// `1.5 cups` as `1 1/2 cups`: some sites give their amounts in decimals
/// ("0.33333334326744 cup").
fn amount(line: &str) -> String {
    let line = line.replace("(, ", "(").replace(" ,", ",");
    let end = line.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(line.len());
    let Some((value, (whole, _))) = line[..end].parse::<f32>().ok().zip(line[..end].split_once('.')) else { return line };
    let parts = [(0.125, "1/8"), (0.25, "1/4"), (0.333, "1/3"), (0.375, "3/8"), (0.5, "1/2"), (0.625, "5/8"), (0.667, "2/3"), (0.75, "3/4"), (0.875, "7/8")];
    match parts.iter().find(|(part, _)| (value.fract() - part).abs() < 0.006) {
        Some((_, part)) if value < 1.0 => format!("{part}{}", &line[end..]),
        Some((_, part)) => format!("{whole} {part}{}", &line[end..]),
        None => line,
    }
}

fn from_schema(r: &Value) -> Recipe {
    let mut notes = Vec::new();
    // "4" and "4 servings" are both given: the longer says more.
    if let Some(serves) = all(&r["recipeYield"]).into_iter().max_by_key(String::len) {
        notes.push(if serves.chars().all(|c| c.is_ascii_digit()) { format!("Serves {serves}") } else { serves });
    }
    let times: Vec<String> = [("Prep", "prepTime"), ("Cook", "cookTime"), ("Total", "totalTime")]
        .iter()
        .filter_map(|(name, key)| Some(format!("{name} {}", time(&r[*key])?)))
        .collect();
    if !times.is_empty() {
        notes.push(times.join(", "));
    }
    let list = |key: &str| all(&r[key]);
    let mut ingredients = list("recipeIngredient");
    if ingredients.is_empty() {
        ingredients = list("ingredients");
    }
    let ingredients: Vec<String> = ingredients.iter().map(|i| amount(i)).collect();
    let tags = list("recipeCategory").join(",").to_lowercase();
    Recipe::from_fields(&list("name").join(" "), &tags, &notes.join("\n"), &ingredients.join("\n"), &list("recipeInstructions").join("\n"))
}

/// `ingredients` with the names of the dish's parts ("Dough:"), which are
/// only on the page: it lists the same ingredients with a heading above
/// each part's.
fn in_parts(ingredients: Vec<String>, page: &str) -> Vec<String> {
    // How amounts are written differs.
    let letters = |l: &str| l.chars().filter(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
    let text = strip(page);
    let lines: Vec<(&str, String)> = text.lines().map(|l| (l.trim(), letters(l))).filter(|(_, l)| !l.is_empty()).collect();
    let wanted: Vec<String> = ingredients.iter().map(|i| letters(i)).collect();
    // The lines from `at` that hold `w`: its note can be on the next.
    let holds = |at: usize, w: &str| {
        let mut read = String::new();
        (at..lines.len().min(at + 4)).find(|&i| {
            let more = read.is_empty() || w.starts_with(&read);
            read += &lines[i].1;
            more && !w.is_empty() && read.contains(w)
        })
    };
    // Where each ingredient is, when the list begins at line `from`.
    let places = |from: usize| {
        let mut at = from;
        wanted.iter().map(|w| {
            let (first, last) = (at..lines.len().min(at + 4)).find_map(|i| Some((i, holds(i, w)?)))?;
            at = last + 1;
            Some((first, last))
        }).collect::<Option<Vec<(usize, usize)>>>()
    };
    let begins = |i: &usize| wanted.first().is_some_and(|w| holds(*i, w).is_some());
    let Some(places) = (0..lines.len()).filter(begins).find_map(places) else { return ingredients };
    let name = |line: usize| {
        let (text, _) = lines[line];
        let names = heading(text).is_none() && text.split_whitespace().count() <= 6 && !text.contains(|c: char| c.is_ascii_digit());
        names.then(|| part_line(text))
    };
    let parts: Vec<Option<String>> = (0..places.len())
        .map(|i| if i == 0 { places[0].0.checked_sub(1).and_then(|l| names_part(lines[l].0, lines[l + 1].0)) } else { (places[i - 1].1 + 1..places[i].0).rev().find_map(name) })
        .collect();
    if parts.iter().skip(1).all(Option::is_none) {
        // What is above the only list is no part of the dish.
        return ingredients;
    }
    first_named(parts.into_iter().zip(ingredients).flat_map(|(part, i)| part.into_iter().chain([i])).collect())
}

/// The page's `property` for sharing it (`og:title`).
fn meta(page: &str, property: &str) -> Option<String> {
    let at = page.find(&format!("\"{property}\""))?;
    let from = page[..at].rfind('<')?;
    let tag = &page[from..at + page[at..].find('>')?];
    let content = tag.split_once("content=\"")?.1;
    Some(entities(content.split('"').next()?))
}

/// The recipe in the page's text: its ingredients' and steps' headings, and
/// what follows them.
fn from_text(page: &str) -> Option<Recipe> {
    let text = strip(page);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // The last such heading with steps after it: a menu can name it before.
    let steps = (0..lines.len()).rev().find(|&i| heading(lines[i]) == Some(Section::Steps) && i + 1 < lines.len())?;
    let from = lines[..steps].iter().rposition(|l| heading(l) == Some(Section::Ingredients))?;
    let over = |l: &&str| {
        let l = lower(l);
        ["notes", "nutrition", "comment", "reviews", "related", "you may also", "did you make", "leave a", "share", "print", "video", "more recipes", "tags", "copyright"].iter().any(|w| l.starts_with(w))
    };
    let end = lines[steps..].iter().position(over).map_or(lines.len(), |n| steps + n).min(steps + 60);
    let title = meta(page, "og:title").unwrap_or_else(|| {
        let small = lower(page);
        let title = small.find("<title").and_then(|t| Some((t + small[t..].find('>')? + 1, t + small[t..].find("</title")?)));
        title.map(|(a, b)| strip(&page[a..b])).unwrap_or_default()
    });
    Some(sort(&format!("{}\n{}", title.trim(), lines[from..end].join("\n")), false))
}

/// HTML as text: a line for each block, no tags.
fn strip(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 4);
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        out += &rest[..open].replace(['\n', '\r'], " ");
        rest = &rest[open..];
        let name: String = rest[1..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '!')).collect::<String>().to_ascii_lowercase();
        if name.is_empty() {
            // "<" on its own.
            out.push('<');
            rest = &rest[1..];
            continue;
        }
        if name == "script" || name == "style" {
            let Some(end) = lower(rest).find(&format!("</{name}")) else { return entities(&out) };
            rest = &rest[end..];
        }
        let Some(close) = rest.find('>') else { return entities(&out) };
        rest = &rest[close + 1..];
        if matches!(name.trim_start_matches('/').trim_end_matches('/'), "p" | "br" | "li" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "ul" | "ol" | "section" | "title") {
            out.push('\n');
        }
    }
    // Plain text with its own line breaks.
    out += &if out.is_empty() { rest.to_string() } else { rest.replace(['\n', '\r'], " ") };
    entities(&out)
}

/// `&amp;` and the like as the characters they stand for (twice over, as
/// some sites write them).
fn entities(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..2 {
        if !out.contains('&') {
            break;
        }
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find('&') {
            next += &rest[..at];
            rest = &rest[at..];
            let known = rest.get(1..).and_then(|r| r.find(';')).filter(|&n| n <= 8).and_then(|n| Some((n, entity(&rest[1..=n])?)));
            match known {
                Some((n, c)) => {
                    next.push(c);
                    rest = &rest[n + 2..];
                }
                None => {
                    next.push('&');
                    rest = &rest[1..];
                }
            }
        }
        next += rest;
        out = next;
    }
    plain(&out)
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?);
    }
    Some(match name {
        "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
        "deg" => '°', "frac12" => '½', "frac14" => '¼', "frac34" => '¾', "frasl" => '/', "times" => '×',
        "ndash" | "mdash" => '-', "lsquo" | "rsquo" => '\'', "ldquo" | "rdquo" => '"', "bull" | "middot" => '•', "hellip" => '…',
        "eacute" => 'é', "egrave" => 'è', "ecirc" => 'ê', "agrave" => 'à', "ccedil" => 'ç', "ntilde" => 'ñ',
        "auml" => 'ä', "ouml" => 'ö', "uuml" => 'ü', "szlig" => 'ß',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(link("Best pancakes https://example.com/p?x=1\n"), Some("https://example.com/p?x=1"));
        assert_eq!(link("Pancakes\n2 eggs\nmilk\nMix.\nSee https://example.com"), None);
        assert_eq!(link("2 eggs"), None);
    }

    #[test]
    fn described() {
        let page = r#"<html><script>var x = "<b>";</script><SCRIPT type="application/ld+json">{"@graph":[{"@type":"WebPage"},{"@type":["Recipe","Thing"],
            "name":"Mom&#39;s Cr&ecirc;pes","image":[{"@type":"ImageObject","url":"https://x.com/a.jpg?a=1&amp;b=2"}],"recipeYield":["4","4 servings"],"prepTime":"PT10M","totalTime":"P0DT1H30M",
            "recipeCategory":["Breakfast"],"recipeIngredient":["1½ cups  flour","2 eggs, <a href='x'>beaten</a>"],
            "recipeInstructions":[{"@type":"HowToSection","name":"Batter","itemListElement":[{"@type":"HowToStep","text":"Mix
 well."},{"@type":"HowToStep","name":"Rest","text":"Rest 10 min."}]},{"@type":"HowToStep","text":"Bake at 350&deg;F."}]}]}</script>"#;
        let (r, picture) = read(page).unwrap();
        assert_eq!((r.title.as_str(), r.tags.as_slice()), ("Mom's Crepes", ["breakfast".to_string()].as_slice()));
        assert_eq!(r.notes, ["4 servings", "Prep 10 min, Total 1 h 30 min"]);
        assert_eq!(r.ingredients, ["1 1/2 cups flour", "2 eggs, beaten"]);
        assert_eq!(r.steps, ["Batter:", "Mix well.", "Rest 10 min.", "Bake at 350 F."]);
        assert_eq!(picture.as_deref(), Some("https://x.com/a.jpg?a=1&b=2"));
        let one = r#"<script type=application/ld+json>{"@type":"Recipe","name":"Toast","recipeIngredient":"bread","recipeInstructions":"<p>Toast it.</p><p>Eat.</p>"}</script>"#;
        assert_eq!(read(one).unwrap().0.steps, ["Toast it.", "Eat."]);
    }

    #[test]
    fn parts() {
        let page = r#"<script type="application/ld+json">{"@type":"Recipe","name":"Rolls","recipeIngredient":["0.5 cup milk","4 cups flour","1 cup brown sugar","4 ounces cream cheese"],
            "recipeInstructions":[{"@type":"HowToStep","name":"Make the dough","text":"Knead."},{"@type":"HowToStep","text":"To make the icing: beat it."}]}</script>
            <p>You need flour.</p><h3>Ingredients</h3><h4>For the Dough:</h4><ul><li><span>&frac12;</span> <span>cup</span> milk</li><li>4 cups flour</li></ul><p>Filling</p><ul><li>1 cup brown sugar</li></ul><h4>Icing</h4><ul><li>4 ounces (113 g) cream cheese</li></ul>"#;
        let r = read(page).unwrap().0;
        assert_eq!(r.steps, ["Dough:", "Knead.", "Icing:", "Beat it."]);
        // "(113 g)" is only on the page: left alone rather than guessed.
        assert_eq!(r.ingredients.len(), 4);
        let r = read(&page.replace(" (113 g)", "")).unwrap().0;
        assert_eq!(r.ingredients, ["Dough:", "1/2 cup milk", "4 cups flour", "Filling:", "1 cup brown sugar", "Icing:", "4 ounces cream cheese"]);
        // Above the list, a switch is no part.
        let r = read(&page.replace("For the Dough:", "MetricUS").replace(" (113 g)", "")).unwrap().0;
        assert_eq!(r.ingredients[0], "Main:");
        // A first part without a name; a note in its own box.
        let r = read(&page.replace("<h4>For the Dough:</h4>", "").replace(" (113 g)", "").replace("cream cheese</li>", "cream <div>cheese</div></li>")).unwrap().0;
        assert_eq!((r.ingredients.len(), r.ingredients[0].as_str()), (7, "Main:"));
        let one = page.replace("<p>Filling</p>", "").replace("<h4>Icing</h4>", "");
        assert_eq!(read(&one).unwrap().0.ingredients.len(), 4);
    }

    /// Pages saved by hand, to see what is made of them:
    /// `PAGES=dir cargo test pages -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn pages() {
        for file in std::fs::read_dir(std::env::var("PAGES").unwrap()).unwrap() {
            let path = file.unwrap().path();
            println!("=== {}", path.display());
            match read(&String::from_utf8_lossy(&std::fs::read(path).unwrap())) {
                Some((r, _)) => println!("{}", r.text()),
                None => println!("no recipe"),
            }
        }
    }

    #[test]
    fn amounts() {
        for (from, to) in [("1.5 cups milk", "1 1/2 cups milk"), ("0.33333334326744 cup oil", "1/3 cup oil"), ("1.2 kg beef", "1.2 kg beef"), ("2 onions (, diced)", "2 onions (diced)"), ("salt", "salt")] {
            assert_eq!(amount(from), to);
        }
    }

    #[test]
    fn undescribed() {
        let page = "<title>Ann's soup</title><style>p{}</style><nav><a>Ingredients</a></nav><h2>Ingredients</h2><ul><li>2 leeks<li>1 l water</ul><h2>Directions:</h2><ol><li>Boil <b>20</b> minutes.</li></ol><h3>Comments (3)</h3><p>Nice!</p>";
        let (r, _) = read(page).unwrap();
        assert_eq!((r.title.as_str(), r.ingredients.len(), r.steps), ("Ann's soup", 2, vec!["Boil 20 minutes.".to_string()]));
        assert!(read("<p>Hello</p>").is_none());
        assert!(read("").is_none());
    }
}
