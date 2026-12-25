/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Any text as a recipe: pasted, taken from a web page or read off a
//! photo. Finds the title, the ingredients and the steps by their headings,
//! or without headings by how recipes are written: amounts first, then
//! sentences that begin with what to do.

use super::recipe::{Recipe, Section, entry, heading, part, unmarked};

/// The words a recipe is made of, for telling its parts apart and for
/// putting right what was misread off a photo.
const VERBS: &str = "add adjust allow arrange bake baste beat blanch blend boil bring broil brown brush chill chop coat combine cook cool cover cream crush cut dice dissolve drain drizzle drop dust fill flatten flip fold form freeze frost fry garnish glaze grate grease grill grind heat knead ladle layer let line make marinate mash melt microwave mince mix pack peel place poach pour preheat press puree put reduce refrigerate remove repeat rinse roast roll rub saute scoop scrape season separate serve set shake shape shred sift simmer skim slice soak spoon spread sprinkle squeeze steam stir store strain stuff sweeten taste thicken thin toast top toss transfer turn using warm wash whip whisk wrap";
const UNITS: &str = "cup cups teaspoon teaspoons tablespoon tablespoons tsp teasp tbsp tbs ounce ounces pound pounds lbs gram grams kilo liter liters litre pint pints quart quarts gallon stick sticks can cans package packages pkg packet envelope box jar jars bottle clove cloves pinch dash handful bunch head slice slices piece pieces sprig sprigs small medium large level heaping dozen";
const FOODS: &str = "allspice almond almonds anise apple apples apricot apricots asparagus avocado bacon baking banana bananas barley basil batter bay bean beans beef beer berries beet beets biscuit biscuits blueberries bouillon bran brandy bread breadcrumbs breast broccoli broth buns butter buttermilk butterscotch cabbage cake cakes candy caramel caraway cardamom carrot carrots cashews catsup cauliflower cayenne celery cereal cheddar cheese cherries cherry chicken chili chips chives chocolate chops cider cilantro cinnamon citron cloves cocoa coconut coffee condensed confectioners cookie cookies corn cornmeal cornstarch cottage crab cracker crackers cranberries cream crisco crumbs crust cucumber cumin currants curry custard dates dill dough dressing eggs evaporated extract fennel fillets filling fish flakes flour frosting fruit garlic gelatin ginger gingerbread glaze graham granulated gravy greens hamburger honey horseradish icing jello juice ketchup lamb lard leeks lemon lemons lettuce lime macaroni maple margarine marjoram marshmallows mayonnaise meat milk mint molasses mozzarella muffins mushrooms mustard noodles nutmeg nuts oatmeal oats oil oleo olive olives onion onions orange oranges oregano paprika parmesan parsley pasta pastry peaches peanut peanuts pears peas pecans pepper peppers pickles pineapple pork potato potatoes powder powdered powder pudding pumpkin raisins raspberries relish rhubarb rice rind rolls rosemary rubbed salad salmon salt sauce sausage scallions seasoning sesame shallots sherry shortening shrimp soda soup sour soy spaghetti spice spices spicy spinach sponge squash starch steak stew stock strawberries stuffing sugar syrup tapioca tarragon tartar thyme tomato tomatoes tuna turkey turmeric turnips vanilla veal vegetable vegetables vinegar walnuts water wheat whites wine worcestershire yeast yogurt yolk yolks zest zucchini";
const OTHERS: &str = "above almost along already also always amount any baked beater beaters best blended blender board boiler brown browned butcher buttered came candied canned care carefully center centre chilled chunks coarse coarsely come complete completely consistency constantly cooker crosswise crushed cubes dish drip drop drops during easy eight equal even every except extra five flour follow form fork freezer friends fridge full generous generously given gradually grams great halves have heated heavy hold hole holes immediately instead knife large larger leave length lengthwise less lift loaves long longer look looks mashed maybe mother moderately more most move much need needed next nice nine night once open order other others oven overlap part pastry pieces pink plain plastic press quick quickly rather remaining remember same save scant seal seam seven should shaken shallow sheet sheets shredded side simple slow small smaller soaked speed split spoonful spoonfuls spots spray standing start starts still stiffly stove strips such sure sweet take taking test thicker things thirds though thoroughly till times tins toasted took total touch tried trimmed tsps turned type unsalted unsweetened upside used usual vigorously warm week whipped whipping wide wire wish wooden work would wrapped year about according after again alternately angel another around aside away batch beaten beating before being below boiled boiling both bottom bowl bubbly cake chopped clean cold color container cooked cooled cooling crisp crumbly degrees diced done double down drained drops each edge edges electric enough evenly fine finely firm first floured fluffy foil food four fresh from golden grandma grated greased ground half hand hard heavy high hour hours inch inches ingredients inserted into just keep last layers lightly like liquid little loaf loose lukewarm makes melted method minced minutes mins mixed mixer mixing mixture moderate moist more mother only optional other oven over overnight pans paper part peeled plate preheated pure ready recipe rest rising room second seeds separated servings serves several sharp shells side sides sifted sifting simmering size skillet sliced slightly slowly smooth soft softened some spatula stand steps sticky stiff stirring sugared surface table temperature tender than that them then thick these they thin third this three through tightly time together toothpick towel tray tube twice uncovered unbaked under until very waxed well when while white whole will with without yellow your";

fn listed(list: &str, word: &str) -> bool {
    list.split(' ').any(|w| w.eq_ignore_ascii_case(word))
}

/// Whether `word` is one of the words here, or its plural.
fn known(word: &str) -> bool {
    [UNITS, FOODS, VERBS, OTHERS].iter().any(|l| listed(l, word) || word.strip_suffix('s').is_some_and(|w| listed(l, w)))
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty())
}

/// `text` with the characters the frame's fonts have: `1½` as `1 1/2`, `é`
/// as `e`, `350°F` as `350 F`, one space for several. Others stay.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let fraction = match c {
            '½' => "1/2", '⅓' => "1/3", '⅔' => "2/3", '¼' => "1/4", '¾' => "3/4", '⅕' => "1/5", '⅙' => "1/6",
            '⅛' => "1/8", '⅜' => "3/8", '⅝' => "5/8", '⅞' => "7/8", _ => "",
        };
        if !fraction.is_empty() {
            if out.ends_with(|b: char| b.is_ascii_digit()) {
                out.push(' ');
            }
            out += fraction;
            continue;
        }
        match c {
            '°' | 'º' | '˚' => match chars.peek().copied() {
                Some('C' | 'F' | 'c' | 'f') if out.ends_with(' ') => {}
                Some('C' | 'F' | 'c' | 'f') => out.push(' '),
                Some(' ') if { let mut next = chars.clone(); next.next(); matches!(next.next(), Some('C' | 'F')) } => {}
                _ => out += " degrees",
            },
            '℃' => out += " C",
            '℉' => out += " F",
            '–' | '—' | '−' | '‐' | '‑' => out.push('-'),
            '‘' | '’' | '′' | '`' | '´' => out.push('\''),
            '“' | '”' | '″' | '„' => out.push('"'),
            '…' => out += "...",
            '×' => out.push('x'),
            '⁄' => out.push('/'),
            '•' | '·' | '●' | '▪' | '▢' | '☐' | '◦' | '‣' => out.push('-'),
            ' ' | '\t' | '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{ad}' | '\r' => {}
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => out.push('A'),
            'È' | 'É' | 'Ê' | 'Ë' => out.push('E'),
            'Ö' | 'Ø' | 'Ó' => out.push('O'),
            'Ü' | 'Ú' => out.push('U'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ß' => out += "ss",
            'œ' => out += "oe",
            'æ' => out += "ae",
            c => out.push(c),
        }
    }
    out
}

/// Whether `line` begins as an ingredient does: with an amount.
fn amount(line: &str) -> bool {
    let first = words(line).next().unwrap_or("");
    let digit = first.starts_with(|c: char| c.is_ascii_digit());
    digit || (listed(UNITS, first) || ["a", "an", "half", "one", "two", "three", "t", "c", "juice", "salt", "pepper"].iter().any(|w| first.eq_ignore_ascii_case(w))) && words(line).count() <= 8
}

/// What the parts of a dish are called, when no "For the" or colon says so.
const PARTS: &str = "base batter biscuits broth brine cake coating crumble crust custard dough dressing filling frosting garnish glaze gravy icing marinade meatballs pastry rub salad sauce streusel syrup topping toppings";

/// `line` without what introduces a part ("For the dough" is "Dough"), and
/// whether something did.
fn introduced(line: &str) -> (String, bool) {
    let name = line.trim().trim_end_matches([':', '*', ' ']);
    let intros = ["for the ", "to make the ", "to prepare the ", "to make ", "make the "];
    let rest = intros.iter().find_map(|i| name.get(..i.len()).filter(|s| s.eq_ignore_ascii_case(i)).map(|_| &name[i.len()..]));
    (capital(rest.unwrap_or(name)), rest.is_some())
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// `line` as the line that names a part, `Dough:`.
pub(super) fn part_line(line: &str) -> String {
    format!("{}:", introduced(line).0)
}

/// `line` as recipes on the web and on cards name a part, when it does:
/// "For the dough", "Cinnamon filling:", or "Filling" with an amount in the
/// line `next`.
pub(super) fn names_part(line: &str, next: &str) -> Option<String> {
    let short = words(line).count() <= 5 && !line.ends_with(['.', '!', ',']) && !line.contains(|c: char| c.is_ascii_digit());
    if heading(line).is_some() || unmarked(line) != line {
        return None;
    }
    let known = || line.starts_with(char::is_uppercase) && words(line).last().is_some_and(|w| listed(PARTS, w)) && amount(unmarked(next));
    (part(line).is_some() || short && (introduced(line).1 || known())).then(|| part_line(line))
}

/// A step that begins with its part ("To make the dough: Combine...") as
/// the part's line and the rest.
fn begins_part(line: &str) -> Option<(String, String)> {
    let line = unmarked(line);
    let (name, rest) = line.split_once(": ")?;
    let (_, named) = introduced(name);
    (named && words(name).count() <= 8).then(|| (part_line(name), capital(rest.trim_start())))
}

/// `lines` with every part of the dish named on its own line, `Dough:`.
pub(super) fn part_lines<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let line = line.as_ref();
        let next = lines.get(i + 1).map_or("", |l| l.as_ref());
        let (name, rest) = match (names_part(line, next), begins_part(line)) {
            (Some(name), _) => (Some(name), None),
            (None, Some((name, rest))) => (Some(name), Some(rest)),
            (None, None) => (None, Some(line.to_string())),
        };
        // Named twice, by its heading and its first step.
        out.extend(name.filter(|n| out.iter().rev().find(|l| part(l).is_some()) != Some(n)));
        out.extend(rest);
    }
    out
}

/// `ingredients` with a name for the first part too: recipes often name
/// only what goes with it ("For the frosting").
pub(super) fn first_named(mut ingredients: Vec<String>) -> Vec<String> {
    if ingredients.iter().skip(1).any(|i| part(i).is_some()) && part(&ingredients[0]).is_none() {
        ingredients.insert(0, "Main:".into());
    }
    ingredients
}

/// Whether `line` tells what to do.
fn doing(line: &str) -> bool {
    if part(line).is_some() {
        return false;
    }
    let line = unmarked(line);
    words(line).next().is_some_and(|w| listed(VERBS, w)) && words(line).count() > 1 || words(line).count() > 14
}

/// `text` sorted into a recipe. `wrapped`: its lines end where the paper
/// does, so steps are split at their sentences instead.
pub fn sort(text: &str, wrapped: bool) -> Recipe {
    let text = plain(text);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| l.chars().any(char::is_alphanumeric)).collect();
    // The title may be called "Pie filling".
    let (title, rest) = lines.split_at(lines.len().min(1));
    let rest = part_lines(rest);
    let lines: Vec<&str> = title.iter().copied().chain(rest.iter().map(String::as_str)).collect();
    let has = |part: Section| lines.iter().skip(1).any(|l| heading(l) == Some(part));
    let mut r = if has(Section::Ingredients) || has(Section::Steps) {
        // Headed: only a part without its heading is still to be found.
        let mut r = Recipe::parse(&lines.join("\n"));
        if !has(Section::Ingredients) {
            let (above, found): (Vec<_>, Vec<_>) = std::mem::take(&mut r.notes).into_iter().partition(|l| !amount(l) && part(l).is_none());
            (r.notes, r.ingredients) = (above, found);
        } else if !has(Section::Steps) {
            let n = steps_from(&r.ingredients);
            r.steps = r.ingredients.split_off(n);
        }
        r
    } else {
        unheaded(&lines)
    };
    r.ingredients = first_named(r.ingredients);
    if wrapped {
        let own = |lines: &[String]| match lines {
            [name, rest @ ..] if part(name).is_some() => [std::slice::from_ref(name), &sentences(rest)].concat(),
            lines => sentences(lines),
        };
        r.steps = r.steps.chunk_by(|_, next| part(next).is_none()).flat_map(own).collect();
    }
    r
}

/// Where the steps begin: the first line that tells what to do with no
/// more list after it.
fn steps_from<S: AsRef<str>>(lines: &[S]) -> usize {
    let short = |l: &S| amount(l.as_ref()) && words(l.as_ref()).count() <= 6 && !l.as_ref().contains(',');
    let first = (0..lines.len())
        .find(|&i| doing(lines[i].as_ref()) && lines[i + 1..].iter().filter(|l| short(l)).count() < 2)
        .unwrap_or(lines.len());
    // With the name of the part they begin.
    first - usize::from(first > 0 && first < lines.len() && part(lines[first - 1].as_ref()).is_some())
}

fn unheaded(lines: &[&str]) -> Recipe {
    let Some((title, rest)) = lines.split_first() else { return Recipe::default() };
    let steps = steps_from(rest);
    let list = rest[..steps].iter().position(|l| amount(unmarked(l))).unwrap_or(steps);
    let list = list - usize::from(list > 0 && list < steps && part(rest[list - 1]).is_some());
    let own = |lines: &[&str]| lines.iter().map(|l| entry(l)).collect::<Vec<_>>();
    Recipe {
        title: title.trim_start_matches('#').trim().trim_end_matches(['.', ':']).to_string(),
        notes: own(&rest[..list]),
        ingredients: own(&rest[list..steps]),
        steps: own(&rest[steps..]),
        ..Recipe::default()
    }
}

/// Lines cut anywhere, as one sentence each.
fn sentences(lines: &[String]) -> Vec<String> {
    let mut text = String::new();
    for line in lines {
        // "shorten-" goes on in the next line.
        let cut = text.strip_suffix('-').is_some_and(|t| t.ends_with(char::is_alphabetic) && words(t).last().is_some_and(|w| !known(w)));
        if cut {
            text.pop();
        } else if !text.is_empty() {
            text.push(' ');
        }
        text += line;
    }
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in text.char_indices() {
        let next = &text[i + c.len_utf8()..];
        // Not after "min." or "350.": a word of the text, then a capital.
        let ends = matches!(c, '.' | '!' | ';')
            && next.starts_with(' ')
            && next.trim_start().starts_with(|c: char| c.is_uppercase())
            && words(&text[from..i]).last().is_some_and(|w| w.len() > 3 || w.starts_with(|c: char| c.is_ascii_digit()));
        if ends {
            out.push(text[from..=i].trim().to_string());
            from = i + 1;
        }
    }
    out.push(text[from..].trim().to_string());
    out.retain(|s| !s.is_empty());
    out
}

/// A line read off a photo, with what is commonly misread put right:
/// amounts at its start, and kitchen words a letter or two off.
pub fn mend(line: &str) -> String {
    let line = plain(line.trim());
    let rest = |mark: &str| line.strip_prefix(mark).filter(|r| r.starts_with(|c: char| c == ' ' || c.is_ascii_digit()));
    let line = match line.strip_prefix('/') {
        // "/2 cup" lost its 1, "/cup" has it as a stroke.
        Some(r) if r.starts_with(['2', '3', '4', '8']) => format!("1/{r}"),
        Some(r) => format!("1 {}", r.trim_start()),
        None => match rest("l").or(rest("I")).filter(|r| words(r).next().is_some_and(|w| listed(UNITS, w) || w.len() < 3)) {
            Some(r) => format!("1{r}"),
            None => line,
        },
    };
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    while from < line.len() {
        let rest = &line[from..];
        let alike = |c: char| if rest.starts_with(|f: char| f.is_ascii_alphabetic()) { c.is_ascii_alphabetic() } else { c.is_ascii_digit() };
        let end = rest.find(|c| !alike(c)).unwrap_or(rest.len());
        if end == 0 {
            out.extend(rest.chars().next());
            from += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let word = &rest[..end];
        let measure = !out.is_empty() && out.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '/' | '-'));
        out += &match word.parse::<u32>() {
            // "350" and its degree sign.
            Ok(n) if (2000..=5500).contains(&n) && n % 10 == 0 && !rest[end..].trim_start().starts_with(['g', 'm']) => format!("{} degrees", n / 10),
            Ok(_) => word.into(),
            Err(_) if measure && word == "e" => "c".into(),
            Err(_) if measure && word.len() == 3 && distance(word, "cup") == 1 => "cup".into(),
            Err(_) if measure && word.len() == 3 && distance(word, "tsp") == 1 => "tsp".into(),
            Err(_) => mended(word),
        };
        from += end;
    }
    out
}

fn mended(word: &str) -> String {
    let small = word.to_ascii_lowercase();
    if word.len() < 4 || known(&small) {
        return word.into();
    }
    // Two strokes read as other letters.
    let strokes = [("iv", "w"), ("vv", "w"), ("rn", "m")].iter().map(|(a, b)| small.replacen(a, b, 1)).find(|w| *w != small && known(w));
    let near = |d: usize| {
        // What goes in is likelier than what is done with it, and a name
        // likelier than a verb with a capital.
        let lists = if word.starts_with(|c: char| c.is_ascii_uppercase()) { &[FOODS, UNITS][..] } else { &[FOODS, UNITS, VERBS, OTHERS] };
        lists.iter().find_map(|list| {
            let mut found = list.split(' ').filter(|w| w.len() > 3 && distance(w, &small) == d);
            let best = found.next()?;
            // Two that fit as well: leave it to the cook.
            Some(found.all(|w| w == best).then(|| best.to_string()))
        })
    };
    let best = match strokes {
        Some(best) => best,
        None => match near(1).or_else(|| if word.len() < 7 { None } else { near(2) }).flatten() {
            Some(best) => best,
            None => return word.into(),
        },
    };
    if word.chars().all(|c| c.is_ascii_uppercase()) {
        best.to_ascii_uppercase()
    } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
        best[..1].to_ascii_uppercase() + &best[1..]
    } else {
        best
    }
}

/// Letters to change, add or drop to make `a` of `b`.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.bytes().enumerate() {
            let changed = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters() {
        assert_eq!(plain("1½ cups crème fraîche – “thick”"), "1 1/2 cups creme fraiche - \"thick\"");
        assert_eq!(plain("Bake at 350°F, or 180 °C, or 350° for 20\u{a0}min"), "Bake at 350 F, or 180 C, or 350 degrees for 20 min");
        assert_eq!(plain("½ lb"), "1/2 lb");
    }

    #[test]
    fn pasted() {
        let r = sort("Pancakes\nServes 4\n\n2 cups flour\n2 eggs\npinch of salt\nmilk\n\nWhisk it all.\n2 minutes on each side.\n", false);
        assert_eq!((r.title.as_str(), r.notes, r.ingredients.len()), ("Pancakes", vec!["Serves 4".to_string()], 4));
        assert_eq!(r.steps, ["Whisk it all.", "2 minutes on each side."]);
        let r = sort("Toast\nIngredients\n• 2 slices bread\nMethod:\n1. Toast the bread.", false);
        assert_eq!((r.ingredients, r.steps), (vec!["2 slices bread".to_string()], vec!["Toast the bread.".to_string()]));
        let r = sort("Toast\nIngredients\n2 slices bread\nbutter\nToast the bread.\nButter it.", false);
        assert_eq!((r.ingredients.len(), r.steps.len()), (2, 2));
        let r = sort("Toast\nFrom Ann\n2 slices bread\nDirections\nToast the bread.", false);
        assert_eq!((r.notes.len(), r.ingredients.len(), r.steps.len()), (1, 1, 1));
        assert_eq!(sort("", false), Recipe::default());
    }

    #[test]
    fn parts() {
        let rolls = "Cinnamon Rolls\nIngredients\nFor the Dough\n1 cup milk\n4 cups flour\nCinnamon Filling\n1 cup brown sugar\nbutter\nCream cheese frosting:\n4 oz cream cheese\n\nDirections\n1. To make the dough: combine it all.\n2. Let rise 1 hour.\nFrosting:\n3. Beat.";
        let r = sort(rolls, false);
        assert_eq!(r.ingredients, ["Dough:", "1 cup milk", "4 cups flour", "Cinnamon Filling:", "1 cup brown sugar", "butter", "Cream cheese frosting:", "4 oz cream cheese"]);
        assert_eq!(r.steps, ["Dough:", "Combine it all.", "Let rise 1 hour.", "Frosting:", "Beat."]);
        // Without headings, and off a photo.
        let bare = "Cinnamon Rolls\nDough\n1 cup milk\n4 cups flour\nFilling\n1 cup brown sugar\n2 tbsp butter\nFor the dough:\nMix it all and knead\nfor 8 minutes. Let it rise.\nFor the filling:\nSpread the butter.";
        for wrapped in [false, true] {
            let r = sort(bare, wrapped);
            assert_eq!(r.ingredients, ["Dough:", "1 cup milk", "4 cups flour", "Filling:", "1 cup brown sugar", "2 tbsp butter"]);
            assert_eq!((r.steps[0].as_str(), r.steps.iter().filter(|s| part(s).is_some()).count()), ("Dough:", 2), "{:?}", r.steps);
        }
        // Ingredients that sound like parts.
        let r = sort("Sundae\nIngredients\n1 scoop ice cream\nChocolate sauce\nWhipped topping\nSteps\nServe.", false);
        assert_eq!(r.ingredients.len(), 3);
        assert!(!r.ingredients.iter().any(|i| part(i).is_some()));
    }

    #[test]
    fn card() {
        let r = sort(
            "Orange Cake.\n1 cup white Sugar\n2 Eggs.\nJuice of one small orange\nGrind orange + 1 cup raisins\n2 cups pastry flour\n1 level tsp soda\nBake in angel food cake tin, grease well\nand lightly flour tin 400 for 40 min",
            true,
        );
        assert_eq!((r.title.as_str(), r.ingredients.len(), r.steps.len()), ("Orange Cake", 6, 1));
        let r = sort("Gingerbread\n2 eggs\n1 c flour\nAdd eggs to molasses and shorten-\ning. Add dry ingredients. Bake 20 min. or so.\nMix in 1 cup, then\n1 cup, mix well", true);
        assert_eq!(r.steps.len(), 3, "{:?}", r.steps);
        assert_eq!(r.steps[0], "Add eggs to molasses and shortening.");
    }

    #[test]
    fn misread() {
        assert_eq!(mend("/cup white Sugar"), "1 cup white Sugar");
        assert_eq!(mend("/2 cup sour cream"), "1/2 cup sour cream");
        assert_eq!(mend("l tsp vanmlla"), "1 tsp vanilla");
        assert_eq!(mend("I level tsp Sada"), "1 level tsp Soda");
        assert_eq!(mend("Gloze - pugar"), "Glaze - sugar");
        assert_eq!(mend("I like Egge."), "I like Eggs.");
        assert_eq!(mend("2 lup ivhite sugar"), "2 cup white sugar");
        assert_eq!(mend("2/3 e milk"), "2/3 c milk");
        assert_eq!(mend("B. Tate, shake 3500 oven"), "B. Tate, shake 350 degrees oven");
        assert_eq!(mend("GINGERBREAD (Shirley G)"), "GINGERBREAD (Shirley G)");
    }
}
