/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Colours of 15 bits: red in bits 0 to 4, green in 5 to 9 and blue in 10 to 14. All
//! three are worked on at once.

/// Red and blue, which have room above them when green is left out.
const RED_BLUE: u16 = 0x7C1F;
const GREEN: u16 = 0x03E0;
/// The bits just above red and blue, and above green.
const ABOVE_RED_BLUE: u16 = 0x8020;
const ABOVE_GREEN: u16 = 0x0400;

/// Puts bits just above some channels into all the bits of these channels.
#[inline(always)]
fn channels(above: u16) -> u16 {
    above - (above >> 5)
}

/// Adds two colours. A channel stays at 31 if it would be larger.
#[inline(always)]
fn add(a: u16, b: u16) -> u16 {
    let red_blue = (a & RED_BLUE) + (b & RED_BLUE);
    let green = (a & GREEN) + (b & GREEN);
    let full = channels((red_blue & ABOVE_RED_BLUE) | (green & ABOVE_GREEN));
    (red_blue & RED_BLUE) | (green & GREEN) | full
}

/// Adds two colours and halves the sum. The sum is not limited first (Super Famicom
/// Development Wiki, "Rendering the Screen").
#[inline(always)]
fn add_half(a: u16, b: u16) -> u16 {
    // What both have, and half of what only one has. The lowest bits of channels are left
    // out, as they would go into the next channel.
    (a & b) + (((a ^ b) & 0x7BDE) >> 1)
}

/// Subtracts `b`. A channel stays at 0 if it would be smaller.
#[inline(always)]
fn subtract(a: u16, b: u16) -> u16 {
    let red_blue = ((a & RED_BLUE) | ABOVE_RED_BLUE) - (b & RED_BLUE);
    let green = ((a & GREEN) | ABOVE_GREEN) - (b & GREEN);
    let kept = channels((red_blue & ABOVE_RED_BLUE) | (green & ABOVE_GREEN));
    ((red_blue & RED_BLUE) | (green & GREEN)) & kept
}

/// `a` where the mask's bits are set, and `b` elsewhere.
#[inline(always)]
pub fn choose(mask: u16, a: u16, b: u16) -> u16 {
    (a & mask) | (b & !mask)
}

/// Colour math: adds `b` to `a` or subtracts it. Where the mask `half` is set, the result
/// is halved. There are no branches, so that a loop over this can be vectorized.
#[inline(always)]
pub fn blend<const SUBTRACT: bool>(a: u16, b: u16, half: u16) -> u16 {
    if SUBTRACT {
        // A result below 0 is 0, whether it is halved first or not.
        let full = subtract(a, b);
        choose(half, (full >> 1) & 0x3DEF, full)
    } else {
        choose(half, add_half(a, b), add(a, b))
    }
}

/// A pixel of a layer with direct colour: `bbgggrrr`, with the tile's palette bits `BGR`
/// above it. The result is `bbB00:gggG0:rrrR0` (SNESdev Wiki, "Tiles").
pub fn direct(pixel: u16) -> u16 {
    let red = ((pixel & 7) << 2) | ((pixel >> 7) & 2);
    let green = (((pixel >> 3) & 7) << 2) | ((pixel >> 8) & 2);
    let blue = (((pixel >> 6) & 3) << 3) | ((pixel >> 8) & 4);
    red | (green << 5) | (blue << 10)
}

/// Darkens colours by the brightness of INIDISP, `level`. 0 is black. Otherwise each
/// channel becomes `channel * (level + 1) / 16` (fullsnes, "SNES PPU Control"). The
/// console does this in its analog output. Rounding down to 5 bits is a choice of ours.
#[inline(never)]
pub fn darken(colours: &mut [u16], level: u8) {
    let factor = if level == 0 { 0 } else { u16::from(level) + 1 };
    if factor == 16 {
        return;
    }
    let (first, colours, last) = kameno_pie::split_mut(colours);
    kameno_pie::darken(colours, factor);
    for colour in first.iter_mut().chain(last) {
        let red = ((*colour & 31) * factor) >> 4;
        let green = (((*colour >> 5) & 31) * factor) >> 4;
        let blue = ((*colour >> 10) * factor) >> 4;
        *colour = red | (green << 5) | (blue << 10);
    }
}

/// Math with the fixed colour, which has the same result for all pixels of a colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedMath {
    /// The fixed colour.
    pub colour: u16,
    /// It is subtracted, and not added.
    pub subtract: bool,
    /// The result is halved.
    pub halve: bool,
}

impl FixedMath {
    #[inline(always)]
    fn apply(self, colour: u16) -> u16 {
        let half = if self.halve { !0 } else { 0 };
        if self.subtract { blend::<true>(colour, self.colour, half) } else { blend::<false>(colour, self.colour, half) }
    }
}

/// CGRAM with the brightness, without math and with it. Each is made again only when
/// something changed. It remembers what it was made from, so it cannot be old.
#[derive(Clone, Debug)]
pub struct Palette {
    colours: [u16; 256],
    level: u8,
    /// Whether CGRAM may have changed since `colours` was copied.
    dirty: bool,
    /// Which colours changed since then if it is not dirty, and how many: skies often change one in each line.
    changed: ([u8; 8], usize),
    dark: [u16; 256],
    /// What `with_math` was made with.
    math: Option<FixedMath>,
    /// What was asked for last, and by how many lines in a row.
    asked: (FixedMath, u32),
    /// Both, with those that had math second.
    with_math: [[u16; 256]; 2],
    /// `colours` twice, and `with_math`, for looking up many at once.
    plain_table: [u32; 512],
    table: [u32; 512],
}

impl Palette {
    /// For colours that are all black.
    pub const fn new() -> Self {
        Palette {
            colours: [0; 256],
            level: 0,
            dirty: true,
            changed: ([0; 8], 0),
            dark: [0; 256],
            math: None,
            asked: (FixedMath { colour: 0, subtract: false, halve: false }, 0),
            with_math: [[0; 256]; 2],
            plain_table: [0; 512],
            table: [0; 512],
        }
    }

    /// Marks CGRAM changed, so the next lookup refreshes `dark` and `with_math`.
    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Marks one colour of CGRAM changed.
    #[inline]
    pub fn mark_changed(&mut self, at: u8) {
        match self.changed.0.get_mut(self.changed.1) {
            Some(next) => {
                *next = at;
                self.changed.1 += 1;
            }
            None => self.dirty = true,
        }
    }

    /// Makes one colour again, in all that is kept.
    fn refresh_one(&mut self, at: u8, colours: &[u16; 256], level: u8) {
        let at = usize::from(at);
        let colour = colours[at];
        self.colours[at] = colour;
        self.plain_table[at] = colour.into();
        self.plain_table[at + 256] = colour.into();
        let mut made = [colour, self.math.map_or(colour, |math| math.apply(colour))];
        darken(&mut made, level);
        self.dark[at] = made[0];
        for (half, &colour) in made.iter().enumerate() {
            self.with_math[half][at] = colour;
            self.table[half * 256 + at] = colour.into();
        }
    }

    /// Whether a line should have this math for each pixel, and not for each colour: skies often have another
    /// fixed colour in each line, and the table for one takes longer than a few lines.
    pub fn changes_often(&mut self, math: FixedMath) -> bool {
        const FEW: u32 = 4;
        self.asked = if self.asked.0 == math { (math, self.asked.1.saturating_add(1)) } else { (math, 0) };
        self.asked.1 < FEW && (self.dirty || self.math != Some(math))
    }

    /// Refreshes the cached darkened palette when CGRAM or brightness changed.
    #[inline]
    fn refresh(&mut self, colours: &[u16; 256], level: u8, check_contents: bool) {
        if self.level != level || self.dirty || (check_contents && self.colours != *colours) {
            self.level = level;
            self.dirty = false;
            self.changed.1 = 0;
            self.colours = *colours;
            self.dark = *colours;
            darken(&mut self.dark, level);
            self.math = None;
            for (entry, &colour) in self.plain_table.iter_mut().zip(colours.iter().chain(colours)) {
                *entry = colour.into();
            }
            for (entry, &colour) in self.table.iter_mut().zip(&self.dark) {
                *entry = colour.into();
            }
        }
        let (changed, count) = self.changed;
        for &at in changed.iter().take(count) {
            self.refresh_one(at, colours, level);
        }
        self.changed.1 = 0;
    }

    /// The colours with this brightness, assuming [`Palette::mark_dirty`] was called on every
    /// CGRAM change.
    #[inline]
    pub fn get_tracked(&mut self, colours: &[u16; 256], level: u8) -> &[u16; 256] {
        self.refresh(colours, level, false);
        &self.dark
    }

    /// The colours with this brightness, and then the same colours with math, assuming
    /// [`Palette::mark_dirty`] was called on every CGRAM change.
    #[inline]
    pub fn get_with_math_tracked(
        &mut self,
        colours: &[u16; 256],
        level: u8,
        math: FixedMath,
    ) -> &[u16; 512] {
        self.refresh(colours, level, false);
        self.finish_with_math(colours, level, math)
    }

    /// The colours of CGRAM twice, as they were when anything else was last asked for.
    pub fn plain_table(&self) -> &[u32; 512] {
        &self.plain_table
    }

    /// What [`Palette::get_tracked`] or [`Palette::get_with_math_tracked`] last gave.
    pub fn table(&self) -> &[u32; 512] {
        &self.table
    }

    /// The colours with this brightness.
    #[cfg(test)]
    pub fn get(&mut self, colours: &[u16; 256], level: u8) -> &[u16; 256] {
        self.refresh(colours, level, true);
        &self.dark
    }

    /// The colours with this brightness, and then the same colours with math.
    #[cfg(test)]
    pub fn get_with_math(
        &mut self,
        colours: &[u16; 256],
        level: u8,
        math: FixedMath,
    ) -> &[u16; 512] {
        self.refresh(colours, level, true);
        self.finish_with_math(colours, level, math)
    }

    fn finish_with_math(
        &mut self,
        colours: &[u16; 256],
        level: u8,
        math: FixedMath,
    ) -> &[u16; 512] {
        if self.math != Some(math) {
            self.math = Some(math);
            let [plain, mixed] = &mut self.with_math;
            *plain = self.dark;
            for (mixed, &colour) in mixed.iter_mut().zip(colours) {
                *mixed = math.apply(colour);
            }
            darken(mixed, level);
            for (entry, &colour) in self.table[256..].iter_mut().zip(&*mixed) {
                *entry = colour.into();
            }
        }
        self.with_math.as_flattened().try_into().expect("512 colours")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_colour_that_changed_is_as_if_all_were_made_again() {
        let mut colours: [u16; 256] = core::array::from_fn(|at| (at as u16).wrapping_mul(0x2D3B) & 0x7FFF);
        let math = [
            FixedMath { colour: 0x1084, subtract: true, halve: true },
            FixedMath { colour: 0x0C63, subtract: false, halve: false },
        ];
        let mut kept = Palette::new();
        for step in 0..60usize {
            let (level, math) = (if step < 40 { 15 } else { 9 }, math[usize::from(step % 20 > 12)]);
            for count in 0..step % 11 {
                let at = (step * 37 + count * 5) as u8;
                colours[usize::from(at)] = (step * 991 + count) as u16 & 0x7FFF;
                kept.mark_changed(at);
            }
            let mut new = Palette::new();
            if step % 3 == 0 {
                assert_eq!(kept.get_tracked(&colours, level), new.get_tracked(&colours, level));
                assert_eq!(kept.table()[..256], new.table()[..256]);
            }
            assert_eq!(kept.get_with_math_tracked(&colours, level, math), new.get_with_math_tracked(&colours, level, math));
            assert_eq!((kept.table(), kept.plain_table()), (new.table(), new.plain_table()));
        }
    }

    fn split(colour: u16) -> [u16; 3] {
        [colour & 31, (colour >> 5) & 31, (colour >> 10) & 31]
    }

    fn join([red, green, blue]: [u16; 3]) -> u16 {
        red | (green << 5) | (blue << 10)
    }

    /// Calls `check` with pairs of colours that have each pair of values in each channel,
    /// next to others.
    fn pairs(check: impl Fn(u16, u16)) {
        for a in 0..32 {
            for b in 0..32 {
                for (x, y) in [(0, 0), (31, 31), (0, 31), (31, 0), (17, 22)] {
                    check(join([a, x, y]), join([b, y, x]));
                    check(join([x, a, y]), join([y, b, x]));
                    check(join([x, y, a]), join([y, x, b]));
                }
            }
        }
    }

    #[test]
    fn math_is_done_for_each_channel_on_its_own() {
        pairs(|a, b| {
            let each = |math: fn(u16, u16) -> u16| {
                let (a, b) = (split(a), split(b));
                join([0, 1, 2].map(|i| math(a[i], b[i])))
            };
            assert_eq!(blend::<false>(a, b, 0), each(|a, b| (a + b).min(31)));
            assert_eq!(blend::<false>(a, b, !0), each(|a, b| (a + b) / 2));
            assert_eq!(blend::<true>(a, b, 0), each(u16::saturating_sub));
            assert_eq!(blend::<true>(a, b, !0), each(|a, b| a.saturating_sub(b) / 2));
        });
    }

    #[test]
    fn brightness_multiplies_each_channel_by_sixteenths() {
        for level in 0..16 {
            for channel in 0..32 {
                let mut colours = [join([channel, 31 - channel, channel])];
                darken(&mut colours, level);
                let factor = if level == 0 { 0 } else { u16::from(level) + 1 };
                let [x, y] = [channel, 31 - channel].map(|value| value * factor / 16);
                assert_eq!(colours[0], join([x, y, x]));
            }
        }
    }

    #[test]
    fn the_palette_follows_cgram_and_the_brightness() {
        let mut palette = Palette::new();
        let mut colours = [0x7FFF; 256];
        assert_eq!(palette.get(&colours, 15)[200], 0x7FFF);
        assert_eq!(palette.get(&colours, 7)[200], join([15; 3]));
        colours[200] = join([8; 3]);
        assert_eq!(palette.get(&colours, 7)[200], join([4; 3]));
        assert_eq!(palette.get(&colours, 7)[199], join([15; 3]));
    }

    #[test]
    fn the_palette_with_math_follows_all_that_it_is_made_from() {
        let mut palette = Palette::new();
        let mut colours = [join([20, 10, 31]); 256];
        let add = FixedMath { colour: join([15, 1, 1]), subtract: false, halve: false };
        let mixed = palette.get_with_math(&colours, 15, add);
        assert_eq!([mixed[3], mixed[256 + 3]], [colours[3], join([31, 11, 31])]);
        let mixed = palette.get_with_math(&colours, 15, FixedMath { halve: true, ..add });
        assert_eq!([mixed[3], mixed[256 + 3]], [colours[3], join([17, 5, 16])]);
        let subtract = FixedMath { subtract: true, ..add };
        let mixed = palette.get_with_math(&colours, 15, subtract);
        assert_eq!([mixed[3], mixed[256 + 3]], [colours[3], join([5, 9, 30])]);
        let mixed = palette.get_with_math(&colours, 7, subtract);
        assert_eq!([mixed[3], mixed[256 + 3]], [join([10, 5, 15]), join([2, 4, 15])]);
        colours[3] = join([16; 3]);
        // Also when the colours without math are used in between.
        assert_eq!(palette.get(&colours, 7)[3], join([8; 3]));
        let mixed = palette.get_with_math(&colours, 7, subtract);
        assert_eq!([mixed[3], mixed[256 + 3]], [join([8; 3]), join([0, 7, 7])]);
        let other = FixedMath { colour: 0, ..subtract };
        assert_eq!(palette.get_with_math(&colours, 7, other)[256 + 3], join([8; 3]));
    }

    #[test]
    fn direct_colour_has_the_palette_bits_below_those_of_the_pixel() {
        assert_eq!(direct(0b000_1111_1111), join([0b11100, 0b11100, 0b11000]));
        assert_eq!(direct(0b001_0000_0000), join([0b00010, 0, 0]));
        assert_eq!(direct(0b010_0000_0000), join([0, 0b00010, 0]));
        assert_eq!(direct(0b100_0000_0000), join([0, 0, 0b00100]));
        assert_eq!(direct(0b101_1001_0110), join([0b11010, 0b01000, 0b10100]));
    }
}
