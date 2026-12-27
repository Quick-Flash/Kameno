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
        r.steps = by_sentence(&r.steps);
    }
    r
}

/// `steps`, whose lines end where the paper does, split at their sentences
/// instead.
fn by_sentence(steps: &[String]) -> Vec<String> {
    let own = |lines: &[String]| match lines {
        [name, rest @ ..] if part(name).is_some() => [std::slice::from_ref(name), &sentences(rest)].concat(),
        lines => sentences(lines),
    };
    steps.chunk_by(|_, next| part(next).is_none()).flat_map(own).collect()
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

/// A word read off a photo that may be another.
#[derive(Clone, Debug, Default)]
pub struct Doubt {
    pub read: String,
    /// How likely it is that by its looks, from 0 to 1.
    pub chance: f32,
    /// What else it may be, the likeliest first, and how likely.
    pub others: Vec<(f32, String)>,
}

/// Where the marks of [`Doubt`]s begin: characters no text has.
const MARKS: u32 = 0xf_0000;

/// What follows the word of the `n`th [`Doubt`] in the lines read off photos.
pub fn mark(n: usize) -> char {
    char::from_u32(MARKS + n as u32).unwrap_or(' ')
}

/// Whether `c` is a [`mark`].
pub fn marks(c: char) -> bool {
    u32::from(c) >= MARKS
}

/// The number of the [`mark`] that `text` begins with.
pub fn marked(text: &str) -> Option<usize> {
    text.chars().next().filter(|c| marks(*c)).map(|c| (u32::from(c) - MARKS) as usize)
}

/// A line of a recipe with words that may be misread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsure {
    pub line: String,
    pub words: Vec<Choice>,
}

/// A word of a line, where it begins, and what else it may be.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Choice {
    pub at: usize,
    pub word: String,
    pub others: Vec<String>,
}

/// The most to choose from for a word.
const MOST_OTHERS: usize = 4;

impl Unsure {
    /// `line` without its marks, which are those of `doubts`.
    fn new(line: &str, doubts: &[Doubt]) -> Self {
        let mut out = Unsure { line: String::new(), words: Vec::new() };
        for c in line.chars() {
            if !marks(c) {
                out.line.push(c);
                continue;
            }
            let none = Doubt::default();
            let doubt = doubts.get((u32::from(c) - MARKS) as usize).unwrap_or(&none);
            // A second mark on a mixed number must not overlap the first edit.
            let previous = out.words.last().map_or(0, |choice| choice.at + choice.word.len());
            let line = &out.line[previous..];
            // As it was read, or put right since.
            let same = line.len().checked_sub(doubt.read.len()).filter(|at| line.get(*at..).is_some_and(|w| !w.is_empty() && w.eq_ignore_ascii_case(&doubt.read)));
            let at = same.unwrap_or_else(|| line.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric()).last().map_or(line.len(), |(at, _)| at));
            // A guess for one digit must never replace a whole fraction or decimal.
            let amount = line.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '/' | '.')).len();
            let at = at.min(amount);
            let word = line[at..].to_string();
            if !word.is_empty() {
                let partial = amount < line.len() && word != doubt.read;
                let others = if partial { Vec::new() } else { others(&word, doubt) };
                out.words.push(Choice { at: previous + at, others, word });
            }
        }
        out
    }

    /// Put `other` in the place of word `n`, which is settled then.
    pub fn choose(&mut self, n: usize, other: &str) {
        let Choice { at, word, .. } = self.words.remove(n);
        self.line.replace_range(at..at + word.len(), other);
        for later in &mut self.words[n..] {
            later.at = later.at + other.len() - word.len();
        }
    }
}

/// Whether `a` and `b` say the same: "tsp" and "Teaspoon".
pub fn same(a: &str, b: &str) -> bool {
    let short = |word: &str| {
        let small = word.to_ascii_lowercase();
        let units = [("cup", "c"), ("teaspoon", "tsp"), ("tablespoon", "tbsp"), ("ounce", "oz"), ("pound", "lb")];
        units.iter().find(|(long, _)| small.strip_suffix('s').unwrap_or(&small) == *long).map_or(small.clone(), |(_, short)| short.to_string())
    };
    // On recipe cards t and T can mean teaspoon and tablespoon.
    !matches!((a, b), ("t", "T") | ("T", "t")) && short(a) == short(b)
}

/// What `word` may be instead: for a word that recipes use only others such,
/// and what was read if it was put right.
fn others(word: &str, doubt: &Doubt) -> Vec<String> {
    let usual = |w: &str| known(w) || listed(SHORT, w) || w.contains(|c: char| c.is_ascii_digit());
    let mut out: Vec<String> = Vec::new();
    let mut offer = |other: String, most: usize| {
        let other = if word.starts_with(char::is_uppercase) && other != "t" { capital(&other) } else { other };
        if !other.is_empty() && out.len() < most && !out.iter().map(String::as_str).chain([word]).any(|w| same(w, &other)) {
            out.push(other);
        }
    };
    for other in doubt.others.iter().map(|(_, o)| mended(o)).filter(|o| usual(o) || !usual(word)) {
        offer(other, MOST_OTHERS);
    }
    offer(doubt.read.clone(), MOST_OTHERS + 1);
    out
}

/// What a line of a recipe is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Title,
    Note,
    Part,
    Ingredient,
    Step,
    Junk,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Title, Kind::Note, Kind::Part, Kind::Ingredient, Kind::Step, Kind::Junk];

    /// As the sorting model calls it.
    pub fn name(self) -> &'static str {
        ["TITLE", "NOTE", "PART", "INGREDIENT", "STEP", "JUNK"][self as usize]
    }
}

/// Whether `text` is an amount and nothing else: "1 1/2 c", "3".
pub fn only_amount(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit()) && words(text).all(|w| w.starts_with(|c: char| c.is_ascii_digit()) || listed(UNITS, w) || w.len() < 3)
}

/// Whether `line` begins with a day, as what browsers print above a page.
fn dated(line: &str) -> bool {
    let day = line.trim().split([' ', ',']).next().unwrap_or("");
    day.split('/').filter(|n| (1..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())).count() == 3
}

/// Units as cards have them.
const SHORT: &str = "c t g ml oz lb kg";

/// Whether `word` is a measure.
pub fn unit(word: &str) -> bool {
    listed(UNITS, word) || listed(SHORT, word)
}

fn food(word: &str) -> bool {
    listed(FOODS, word) || listed(FOODS, &format!("{word}s")) || word.strip_suffix('s').is_some_and(|w| listed(FOODS, w))
}

/// Whether `name` says no more of a column than what it is for.
pub fn column(name: &str) -> bool {
    words(name).all(|w| listed("amount quantity qty measure unit item what ingredient ingredients direction directions instruction instructions step steps method column left right", w))
}

/// `line` with the "J" after an amount as the "T" it is written like.
pub fn spoons(line: &str) -> String {
    let mut amount = false;
    let word = |w: &str| {
        let spoon = amount && matches!(w.trim_end_matches(|c| c == ' ' || c == '.' || marks(c)), "J");
        amount = w.starts_with(|c: char| c.is_ascii_digit());
        if spoon { w.replacen('J', "T", 1) } else { w.into() }
    };
    line.split_inclusive(' ').map(word).collect()
}

/// `line` as the ingredients that stand in it side by side, "1 c nuts 2 t
/// salt", if it is no more than those.
pub fn apart(line: &str) -> Vec<String> {
    let item = unmarked(line);
    let digit = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    if item != line.trim() && digit(line.trim()) || doing(line) && words(line).next().is_some_and(|w| listed(VERBS, w)) {
        return vec![line.into()];
    }
    let mut cuts = Vec::new();
    // Whether the part so far is more than an amount.
    let mut full = false;
    let parts: Vec<(usize, &str)> = item.split(' ').scan(0, |at, w| { let from = *at; *at += w.len() + 1; Some((from, w)) }).collect();
    for (i, (at, part)) in parts.iter().enumerate() {
        let before = i.checked_sub(1).map_or("", |i| parts[i].1);
        let goes_on = digit(before) || before.ends_with([',', '-', '+', '&', '(', ':', '/']) || ["or", "to", "and", "plus", "with", "of", "x", "about"].contains(&before);
        let what = parts[i..].iter().map(|(_, w)| w.trim_matches(|c: char| !c.is_alphanumeric())).find(|w| !digit(w)).unwrap_or("");
        if digit(part) && !goes_on && (unit(what) || food(what)) {
            if full || i == 0 {
                cuts.push(*at);
            }
            full = false;
        } else {
            full |= words(part).any(|w| !digit(w) && !unit(w));
        }
    }
    // Two are enough if it begins with one.
    if cuts.len() < if cuts.first() == Some(&0) { 2 } else { 3 } {
        return vec![line.into()];
    }
    let ends = cuts.iter().skip(usize::from(cuts[0] == 0)).copied().chain([item.len()]);
    std::iter::once(0).chain(cuts.iter().skip(usize::from(cuts[0] == 0)).copied()).zip(ends).map(|(a, b)| item[a..b].trim().to_string()).collect()
}

/// What `line` is by how it is written, whatever the model says.
pub fn certain(line: &str) -> Option<Kind> {
    let small = line.to_ascii_lowercase();
    let bare = small.trim_matches(|c: char| !c.is_alphanumeric());
    let junk = heading(line).is_some()
        || ["notes", "note", "nutrition", "advertisement", "tips", "print", "share", "save"].contains(&bare)
        || ["http:", "https:", "www."].iter().any(|w| small.contains(w))
        || dated(line)
        || !line.contains(|c: char| c.is_alphabetic());
    // An amount, then a measure or a food: "6 large eggs", "c flour". Not
    // "1. 2 minutes later".
    let item = unmarked(line);
    let numbered = item != line.trim() && line.trim().starts_with(|c: char| c.is_ascii_digit());
    let mut rest = words(item).skip_while(|w| w.starts_with(|c: char| c.is_ascii_digit())).take(3);
    let counted = item.starts_with(|c: char| c.is_ascii_digit()) && rest.any(|w| unit(w) || food(w));
    // "Pinch salt", "Grated peel of 1 lemon", "Salt and pepper".
    let little = words(item).next().is_some_and(|w| listed("pinch dash handful sprig juice rind peel zest grated salt", w)) && words(item).skip(1).any(food) && words(item).count() <= 8 && !item.ends_with('.');
    let short = words(item).next().is_some_and(|w| listed(SHORT, w)) && words(item).nth(1).is_some_and(|w| listed(FOODS, w));
    // Not the dot of "1 tsp. soda".
    let mut ends = item.split(". ").collect::<Vec<_>>();
    ends.pop();
    let sentence = ends.iter().any(|part| words(part).last().is_none_or(|w| !listed(UNITS, w) && !listed(SHORT, w)));
    // "6 twists of black pepper", "Salt to taste".
    let first: Vec<&str> = words(item).skip_while(|w| w.starts_with(|c: char| c.is_ascii_digit())).take(5).collect();
    let time = first.first().is_some_and(|w| ["min", "mins", "minute", "minutes", "hr", "hrs", "hour", "hours", "degree", "degrees"].contains(&w.to_ascii_lowercase().as_str()));
    let listed_so = item.starts_with(|c: char| c.is_ascii_digit()) && !time && first.iter().any(|w| food(w)) && !item.ends_with('.');
    let wanted = ["to taste", "as needed", "as required", "as desired", "optional"].iter().any(|w| small.trim_end_matches(['.', ')']).ends_with(w)) && words(item).any(food) && words(item).next().is_some_and(|w| !listed(VERBS, w) || food(w));
    let measured = (counted && !time || short || little || listed_so || wanted) && !numbered && words(item).count() <= 14 && !sentence;
    if junk { Some(Kind::Junk) } else { measured.then_some(Kind::Ingredient) }
}

/// How sure the model is to be that a line can go.
const JUNK: f32 = 0.6;

/// `item` with the "o" or "e" after its amount as the "c" it is written like.
fn cups(item: &str) -> String {
    let at = item.find(|c: char| !(c.is_ascii_digit() || matches!(c, ' ' | '/') || marks(c))).unwrap_or(0);
    match item[at..].strip_prefix(['o', 'e']) {
        Some(rest) if at > 0 && rest.starts_with(|c| c == ' ' || marks(c)) => format!("{}c{rest}", &item[..at]),
        _ => item.into(),
    }
}

/// `line` with its doubtful words that are a letter or two off a kitchen word
/// put right. They stay in doubt.
fn mend(line: &str) -> String {
    let fix = |part: &str| {
        let Some((end, mark)) = part.char_indices().next_back().filter(|(_, c)| marks(*c)) else { return part.to_string() };
        let part = &part[..end];
        let at = part.rfind(|c: char| !c.is_ascii_alphabetic()).map_or(0, |i| i + part[i..].chars().next().map_or(1, char::len_utf8));
        format!("{}{}{mark}", &part[..at], mended(&part[at..]))
    };
    line.split_inclusive(marks).map(fix).collect()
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

/// The recipe of `lines`, with how likely each is each of [`Kind::ALL`] (empty
/// for one that is [`certain`]), and which of its lines have a [`mark`] of
/// `doubts`.
pub fn assemble(lines: &[String], likely: &[Vec<f32>], doubts: &[Doubt]) -> (Recipe, Vec<Unsure>) {
    let clean = |text: &str| text.replace(marks, "");
    let chance = |i: usize, kind: Kind| likely[i].get(kind as usize).copied().unwrap_or(0.0);
    let named = |text: &str| unmarked(text).trim_end_matches(['.', ':']).to_string();
    // Not the number and name of a book's page, if there is another.
    // Rather a dish than whose paper it is on.
    let dish = |line: &str| words(line).count() <= 8 && words(line).any(|w| food(w) && !unit(w));
    let titled = |i: usize| chance(i, Kind::Title) * if lines[i].starts_with(|c: char| c.is_ascii_digit()) { 0.3 } else { 1.0 } * if dish(&lines[i]) { 3.0 } else { 1.0 };
    let title = (0..lines.len()).filter(|&i| certain(&clean(&lines[i])).is_none()).reduce(|a, b| if titled(b) > titled(a) { b } else { a });
    let mut r = Recipe { title: title.map_or(String::new(), |i| named(&lines[i])), ..Recipe::default() };
    // The name of the part the next line begins, and whether the steps are
    // numbered on the paper.
    let (mut naming, mut numbered) = (None::<String>, false);
    let mut last = Kind::Junk;
    for (i, line) in lines.iter().enumerate() {
        let text = unmarked(line);
        // Named after the dish: its heading on another page.
        if Some(i) == title || clean(&named(line)).eq_ignore_ascii_case(&clean(&r.title)) {
            continue;
        }
        let kind = certain(&clean(line)).unwrap_or_else(|| {
            let long = text.contains(|c: char| c.is_ascii_digit()) || words(text).count() > 6 || text.starts_with(char::is_lowercase) && !introduced(text).1;
            if chance(i, Kind::Title) > 0.5 {
                return Kind::Note;
            }
            let kinds = Kind::ALL.into_iter().filter(|k| *k != Kind::Title && !(long && *k == Kind::Part));
            let kind = kinds.clone().reduce(|a, b| if chance(i, b) > chance(i, a) { b } else { a }).unwrap_or(Kind::Junk);
            // Goes on with a step that has not ended.
            let step = r.steps.last().filter(|b| last == Kind::Step && !b.ends_with(['.', '!', ')']));
            if step.is_some() && text == line.trim() && text.starts_with(char::is_lowercase) {
                return Kind::Step;
            }
            // "Glaze - sugar - vanilla -", "water."
            let item = r.ingredients.last().filter(|b| last == Kind::Ingredient && b.trim_end_matches(marks).ends_with([',', '-', '&', '+']));
            if item.is_some() && text == line.trim() && text.starts_with(char::is_lowercase) {
                return Kind::Ingredient;
            }
            if kind == Kind::Ingredient && doing(&clean(text)) && words(text).count() > 14 {
                return Kind::Step;
            }
            if kind != Kind::Junk {
                return kind;
            }
            // A line lost is worse than one too many: "Salt - vanilla" and
            // "Glaze - sugar - 1t vanilla - water" are kept, and what the
            // model is not sure of.
            let (foods, all) = (words(text).filter(|w| listed(FOODS, w)).count(), words(text).count());
            if foods > 1 && foods * 2 >= all || foods > 2 && all <= 14 && text.contains(|c: char| c.is_ascii_digit()) {
                return Kind::Ingredient;
            }
            let other = kinds.filter(|k| *k != Kind::Junk).reduce(|a, b| if chance(i, b) > chance(i, a) { b } else { a });
            if chance(i, Kind::Junk) < JUNK { other.unwrap_or(kind) } else { kind }
        });
        let small = text.starts_with(char::is_lowercase) && text == line.trim();
        let goes_on = last == kind && naming.is_none();
        match kind {
            Kind::Title | Kind::Junk => continue,
            Kind::Note => r.notes.push(text.into()),
            // Two in a row: the first names nothing.
            Kind::Part => r.notes.extend(naming.replace(part_line(&clean(text))).map(|n| n.trim_end_matches(':').to_string())),
            Kind::Ingredient => {
                let open = |b: &str| b.matches('(').count() > b.matches(')').count() || small && !amount(text) && b.trim_end_matches(marks).ends_with([',', '-', '&', '+']);
                match r.ingredients.last_mut().filter(|b| goes_on && open(b)) {
                    Some(before) => *before = format!("{before} {text}"),
                    None => {
                        r.ingredients.extend(naming.take());
                        r.ingredients.push(mend(&cups(&entry(text))));
                    }
                }
            }
            Kind::Step => {
                numbered |= text != line.trim();
                let open = |b: &str| text == line.trim() && (small || !b.ends_with(['.', '!', ')']));
                match r.steps.last_mut().filter(|b| goes_on && numbered && open(b)) {
                    Some(before) => *before = format!("{before} {}", mend(text)),
                    None => {
                        r.steps.extend(naming.take());
                        r.steps.push(mend(&entry(text)));
                    }
                }
            }
        }
        last = kind;
    }
    r.notes.extend(naming.map(|n| n.trim_end_matches(':').to_string()));
    r.ingredients = first_named(r.ingredients);
    if !numbered {
        // "sift together", beside the list, ends where "Add the milk" begins.
        for i in 1..r.steps.len() {
            let begins = r.steps[i].starts_with(char::is_uppercase) && doing(&clean(&r.steps[i]));
            if begins && r.steps[i - 1].trim_end_matches(marks).ends_with(char::is_alphanumeric) {
                r.steps[i - 1].push('.');
            }
        }
        r.steps = by_sentence(&r.steps);
    }
    r.steps = part_lines(&r.steps);
    let mut unsure = Vec::new();
    for text in std::iter::once(&mut r.title).chain(&mut r.notes).chain(&mut r.ingredients).chain(&mut r.steps) {
        if text.contains(marks) {
            let new = Unsure::new(text, doubts);
            *text = new.line.clone();
            unsure.push(new);
        }
    }
    (r, unsure)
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
    fn certainly() {
        for item in ["Pinch salt", "Salt and ground white pepper", "Grated peel of 1 small lime", "6 twists of ground black pepper", "3 cucumbers", "Salt to taste", "WATER (COLD), AS REQUIRED", "1 egg"] {
            assert_eq!(certain(item), Some(Kind::Ingredient), "{item}");
        }
        for other in ["Season to taste", "45 minutes in butter", "350 degrees oven for cake", "Pumpkin Pie", "cream", "2. Add milk", "Grated carrots go in last."] {
            assert_eq!(certain(other), None, "{other}");
        }
    }

    #[test]
    fn side_by_side() {
        assert_eq!(apart("John's cookies 1 egg 1/2 c. sugar 1 1/2 T. butter 1 c. rolled oats"), ["John's cookies", "1 egg", "1/2 c. sugar", "1 1/2 T. butter", "1 c. rolled oats"]);
        assert_eq!(spoons("6 J. butter 2 J milk by J. Smith"), "6 T. butter 2 T milk by J. Smith");
        assert_eq!(apart("1/2 t salt 1 c nuts"), ["1/2 t salt", "1 c nuts"]);
        for one in ["1 TB + 2 tsp sugar", "2 14 1/2 oz. cans of tomatoes", "1 package (8 oz) cream cheese", "1 can 14 oz milk", "1 package frozen strawberries with 1/2 cup sugar", "6 large eggs, 3 at a time", "- 1 c butter, 2 T melted", "Add 1 c sugar 2 eggs 1 c flour", "2. 1 c milk 2 eggs", "Bake 45 mins in 350 degrees oven"] {
            assert_eq!(apart(one), [one]);
        }
    }

    #[test]
    fn choices() {
        let doubt = |read: &str, others: &[&str]| Doubt { read: read.into(), chance: 0.5, others: others.iter().map(|o| (0.1, o.to_string())).collect() };
        let doubts = [doubt("1 1/2", &["1", "1/2"]), doubt("Gloze", &["glaze", "Bloze"]), doubt("sifting", &["slifting", "softing", "sifted"]), doubt("Wittman", &["Wittmann"])];
        let line = format!("1 1/2{} c Glaze{} (after sifting{}) Wittman{}", mark(0), mark(1), mark(2), mark(3));
        let mut u = Unsure::new(&line, &doubts);
        assert_eq!(u.line, "1 1/2 c Glaze (after sifting) Wittman");
        let said: Vec<_> = u.words.iter().map(|w| (w.at, w.word.as_str(), w.others.join(" "))).collect();
        assert_eq!(said, [(0, "1 1/2", "1 1/2".into()), (8, "Glaze", "Gloze".into()), (21, "sifting", "sifted".into()), (30, "Wittman", "Wittmann".into())]);
        u.choose(0, "1");
        u.choose(1, "sifted");
        u.choose(1, "Wittmann");
        assert_eq!((u.line.as_str(), u.words.len()), ("1 c Glaze (after sifted) Wittmann", 1));
        assert!(same("Tsp", "teaspoons") && same("cup", "c") && !same("tsp", "tbsp"));
        for (read, alternative) in [("T", "t"), ("t", "T")] {
            assert!(!same(read, alternative));
            let card = Unsure::new(&format!("1 {read}{} salt", mark(0)), &[doubt(read, &[alternative])]);
            assert_eq!(card.words[0].others, [alternative]);
        }
        for amount in ["1/2", "2.5", "350"] {
            let card = Unsure::new(&format!("Add {amount}{} g", mark(0)), &[doubt(&amount[2..], &["4"])]);
            assert_eq!(card.words[0].word, amount);
            assert!(card.words[0].others.is_empty());
        }
        let mut mixed = Unsure::new(&format!("1{} 1/2{} c", mark(0), mark(1)), &[doubt("1", &["2"]), doubt("1 1/2", &["3"])]);
        mixed.choose(0, "2");
        assert_eq!(mixed.words[0].word, "1/2");
        assert!(mixed.words[0].others.is_empty());
        // A mark without a word before it, or one not known.
        assert_eq!(Unsure::new(&format!("{}a{}", mark(9), mark(9)), &doubts).words.len(), 1);
    }

    /// `lines` of a kind each, `?` after the doubtful words.
    fn told(lines: &[(&str, Kind)]) -> (Recipe, Vec<String>) {
        let read: Vec<String> = lines.iter().map(|(t, _)| t.replace('?', &mark(0).to_string())).collect();
        let likely: Vec<Vec<f32>> = lines.iter().map(|(_, kind)| Kind::ALL.iter().map(|k| if k == kind { 0.9 } else { 0.02 }).collect()).collect();
        let (r, unsure) = assemble(&read, &likely, &[]);
        (r, unsure.into_iter().map(|u| u.line).collect())
    }

    #[test]
    fn front_and_back() {
        use Kind::*;
        let (r, doubts) = told(&[
            ("12/24/26, 9:14 AM Best Rolls - The Whisk", Title), ("Best Rolls", Title), ("Yield 12 rolls", Note), ("INGREDIENTS", Part), ("For the dough", Part),
            ("- 2 1/4? tsp yeast", Ingredient), ("- 4 cups flour (plus more", Step), ("for dusting)", Ingredient),
            ("https://thewhisk.example Page 1 of 2", Note), ("BEST ROLLS", Title), ("For the icing", Part), ("1 T butter", Step), ("1/2 \" lard", Part), ("6 large eggs, 3 at a time", Step), ("1? o? milk", Ingredient),
            ("Glaze - sugar - 1t vanilla -", Junk), ("water.", Junk), ("INSTRUCTIONS", Part), ("1. Dissolve the yeast. Add the", Step), ("flour.", Step), ("2. Bake?.", Step), ("3", Step),
        ]);
        assert_eq!((r.title.as_str(), r.notes), ("Best Rolls", vec!["Yield 12 rolls".to_string()]));
        assert_eq!(r.ingredients, ["Dough:", "2 1/4 tsp yeast", "4 cups flour (plus more for dusting)", "Icing:", "1 T butter", "1/2 \" lard", "6 large eggs, 3 at a time", "1 c milk", "Glaze - sugar - 1t vanilla - water."]);
        assert_eq!(r.steps, ["Dissolve the yeast. Add the flour.", "Bake."]);
        assert_eq!(doubts, ["2 1/4 tsp yeast", "1 c milk", "Bake."]);
        // A card: steps end with their sentences, not their lines.
        let (r, doubts) = told(&[("Orange Cake.", Title), ("2 eggs", Ingredient), ("1 level tsp. Soda", Step), ("Salt. - Vanilla", Junk), ("Bake in tin, grease well", Step), ("and flour? the pans. Let cool", Junk), ("on a rack", Step), ("Gloze? the kake?, gift? nuts? over", Step)]);
        assert_eq!(r.steps, ["Bake in tin, grease well and flour the pans.", "Let cool on a rack.", "Glaze the cake, sift nuts over"]);
        assert_eq!(r.ingredients, ["2 eggs", "1 level tsp. Soda", "Salt. - Vanilla"]);
        // Not whose paper it is on, nor what to do with the flour.
        let title = |lines: &[(&str, f32)]| assemble(&lines.iter().map(|l| l.0.to_string()).collect::<Vec<_>>(), &lines.iter().map(|l| vec![l.1, 0.0, 0.0, 0.0, 1.0 - l.1, 0.0]).collect::<Vec<_>>(), &[]).0.title;
        assert_eq!(title(&[("United States Senate", 0.4), ("Marble Cake", 0.3), ("Mix butter, sugar and flour in the order given and bake them", 0.2)]), "Marble Cake");
        assert_eq!(title(&[("Best Ever", 0.4), ("Mix butter, sugar and flour in the order given and bake them", 0.2)]), "Best Ever");
        // Not sure enough to leave it out.
        let unsure = assemble(&["Pie".into(), "Freezes well".into()], &[vec![0.9], vec![0.0, 0.3, 0.0, 0.0, 0.2, 0.5]], &[]);
        assert_eq!(unsure.0.notes, ["Freezes well"]);
        assert_eq!((r.title.as_str(), doubts), ("Orange Cake", vec![r.steps[0].clone(), r.steps[2].clone()]));
    }
}
