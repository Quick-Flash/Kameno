/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The PICO-8 machine: 64 KB of memory laid out as PICO-8's, the drawing
//! primitives that work on it, buttons, and the random number generator.
//!
//! Draw state lives in memory where PICO-8 keeps it (palettes at 0x5f00,
//! clip at 0x5f20, camera at 0x5f28, ...), so carts that poke it work.

use alloc::boxed::Box;

use crate::audio::Audio;
use crate::cart::{Cart, ROM_SIZE};
use crate::fix::Fix;

pub const WIDTH: usize = 128;
pub const SCREEN: usize = 0x6000;
pub(crate) const DRAW_PALETTE: usize = 0x5f00;
/// Any of these bits of a color there make it transparent for sprites:
/// `palt` sets 0x10, but some carts write others (`dank_tomb` 0x80).
pub(crate) const TRANSPARENT: u8 = 0xf0;
const SCREEN_PALETTE: usize = 0x5f10;
pub(crate) const CLIP: usize = 0x5f20;
pub(crate) const PEN: usize = 0x5f25;
const CURSOR_X: usize = 0x5f26;
const CURSOR_Y: usize = 0x5f27;
pub(crate) const CAMERA: usize = 0x5f28;
pub(crate) const FILL_PATTERN: usize = 0x5f31;
const TLINE: usize = 0x5f38;
/// The two colors of each for fill patterns on sprites.
const SECOND_PALETTE: usize = 0x5f60;
/// Halves, mirrors or turns the picture as it is shown.
const SCREEN_MODE: usize = 0x5f2c;
/// Bit 0: a fill pattern in a color's high bits; bit 1: inverted shapes.
const COLOR_BITS: usize = 0x5f34;
const FLAGS: usize = 0x5f36;
/// 1: there is no last line to go on from. Its end is at [`LINE_END`].
const NO_LINE: usize = 0x5f35;
const LINE_END: usize = 0x5f3c;
/// What `sget`, `mget` and `pget` give outside, with bit 4 of [`FLAGS`].
const OUTSIDE: usize = 0x5f59;
const REPEAT: usize = 0x5f5c;
/// Pages of the sprite sheet, the screen and the map; the map's width.
const PAGES: usize = 0x5f54;
/// Which bits of a color are written (low half) and read (high half).
const PLANES: usize = 0x5f5e;
/// Writing any of these needs [`Machine::poke`]: see [`Registers`].
pub(crate) const REGISTERS: core::ops::Range<usize> = COLOR_BITS..PLANES + 1;
pub(crate) const CART_DATA: usize = 0x5e00;
pub(crate) const SPRITE_FLAGS: usize = 0x3000;

/// The font: 16 glyphs per row in 8×8 cells, one bit per pixel, most
/// significant bit leftmost.
pub(crate) static FONT: &[u8; 1360] = include_bytes!("../data/font.bin");

/// PICO-8's 16 colors and its 16 secondary colors, as RGB888.
pub const PALETTE: [u32; 32] = [
    0x000000, 0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8, 0xff004d, 0xffa300, 0xffec27, 0x00e436, 0x29adff,
    0x83769c, 0xff77a8, 0xffccaa, 0x291814, 0x111d35, 0x422136, 0x125359, 0x742f29, 0x49333b, 0xa28879, 0xf3ef7d, 0xbe1250, 0xff6c24,
    0xa8e72e, 0x00b543, 0x065ab5, 0x754665, 0xff6e59, 0xff9d81,
];

/// Frames (at 30 a second) before a held button repeats in `btnp`, then
/// frames between.
const REPEAT_DELAY: u8 = 15;
const REPEAT_RATE: u8 = 4;

pub struct Machine {
    pub mem: Box<[u8; 0x10000]>,
    rom: Box<[u8]>,
    /// Held buttons per player (bit per button), now and repeat state.
    buttons: [u8; 8],
    held_frames: [[u16; 8]; 8],
    pressed: [u8; 8],
    pub(crate) rng: [u32; 2],
    /// Frames since the cart started, and the update rate.
    pub frames: u32,
    pub fps: u32,
    /// Set by `cartdata`: the cart's 64 numbers are to be saved.
    pub cart_data_id: Option<alloc::string::String>,
    pub audio: Audio,
    registers: Registers,
    /// 1 while [`REGISTERS`] hold their defaults, which translated code
    /// counts on.
    pub(crate) plain: u32,
    /// The color of the shape being drawn asks for everything but it.
    invert: bool,
    /// Where the spans of such a shape go, for each row of the screen.
    outline: Option<Box<[(i32, i32); WIDTH]>>,
}

/// What [`REGISTERS`] say, ready for use.
#[derive(Clone, Copy)]
struct Registers {
    sheet: usize,
    screen: usize,
    map: usize,
    map_width: usize,
    map_height: usize,
    /// Bits of a pixel that stay, and of the color that are written.
    keep: u8,
    take: u8,
}

/// What drawing a shape reads of the machine's memory.
struct Brush {
    camera: (i32, i32),
    clip: (i32, i32, i32, i32),
    /// Fill pattern: set bits take the second color, or none if `holes`.
    pattern: u16,
    holes: bool,
    colors: [u8; 2],
}

impl Machine {
    pub fn new(cart: &Cart) -> Self {
        let mut mem: Box<[u8; 0x10000]> = Box::new([0; 0x10000]);
        mem[..ROM_SIZE].copy_from_slice(&cart.rom);
        let mut machine = Machine {
            mem,
            rom: cart.rom.clone(),
            buttons: [0; 8],
            held_frames: [[0; 8]; 8],
            pressed: [0; 8],
            rng: [0x2a6f_1b4d, 0x9e37_79b9],
            frames: 0,
            fps: 30,
            cart_data_id: None,
            audio: Audio::default(),
            registers: Registers { sheet: 0, screen: 0, map: 0, map_width: 0, map_height: 0, keep: 0, take: 0 },
            plain: 0,
            invert: false,
            outline: None,
        };
        machine.reset_draw_state();
        machine
    }

    /// Palettes, clip, pen, cursor, camera and fill pattern to defaults.
    pub fn reset_draw_state(&mut self) {
        self.mem[DRAW_PALETTE..DRAW_PALETTE + 0x80].fill(0);
        for palette in 0..3 {
            self.reset_palette(palette);
        }
        self.clip(None);
        self.mem[PEN] = 6;
        self.mem[PAGES..PAGES + 4].copy_from_slice(&[0, 0x60, 0x20, 0x80]);
        self.mem[PLANES] = 0xff;
        self.read_registers();
    }

    fn read_registers(&mut self) {
        let page = |i: usize, last: usize| (usize::from(self.mem[PAGES + i]) << 8).min(last);
        let map = match self.mem[PAGES + 2] {
            // The lower half's pages come round again.
            page @ 0x30..0x80 => 0x1000 | usize::from(page & 15) << 8,
            _ => page(2, 0xff00),
        };
        let map_width = match self.mem[PAGES + 3] {
            0 => 256,
            width => usize::from(width),
        };
        let cells = if map < 0x8000 { 0x2000 } else { 0x10000 - map };
        let planes = self.mem[PLANES];
        self.registers = Registers {
            sheet: page(0, 0xe000),
            screen: page(1, 0xe000),
            map,
            map_width,
            map_height: (cells / map_width).min(256),
            keep: !planes & 15,
            take: planes & planes >> 4 & 15,
        };
        self.plain = u32::from(
            self.mem[PAGES..PAGES + 4] == [0, 0x60, 0x20, 0x80] && planes == 0xff && self.mem[COLOR_BITS] == 0 && self.mem[FLAGS] & 0x10 == 0,
        );
    }

    /// Take over what stays in `memory` when a cart loads another: all but
    /// the cartridge's data and how things are drawn.
    pub(crate) fn inherit(&mut self, memory: &[u8; 0x10000]) {
        for kept in [ROM_SIZE..DRAW_PALETTE, SCREEN..0x10000] {
            self.mem[kept.clone()].copy_from_slice(&memory[kept]);
        }
    }

    /// Something was written to `len` bytes from `to`.
    fn written(&mut self, to: usize, len: usize) {
        if to < REGISTERS.end && REGISTERS.start < to.saturating_add(len) {
            self.read_registers();
        }
    }

    // ---- Memory ------------------------------------------------------------

    pub fn peek(&self, address: u32) -> u8 {
        self.mem.get(address as usize).copied().unwrap_or(0)
    }

    pub fn peek2(&self, address: u32) -> u16 {
        u16::from(self.peek(address)) | u16::from(self.peek(address.wrapping_add(1))) << 8
    }

    pub fn peek4(&self, address: u32) -> u32 {
        u32::from(self.peek2(address)) | u32::from(self.peek2(address.wrapping_add(2))) << 16
    }

    pub fn poke(&mut self, address: u32, value: u8) {
        if let Some(byte) = self.mem.get_mut(address as usize) {
            *byte = value;
        }
        self.written(address as usize, 1);
    }

    pub fn poke2(&mut self, address: u32, value: u16) {
        self.poke(address, value as u8);
        self.poke(address.wrapping_add(1), (value >> 8) as u8);
    }

    pub fn poke4(&mut self, address: u32, value: u32) {
        self.poke2(address, value as u16);
        self.poke2(address.wrapping_add(2), (value >> 16) as u16);
    }

    pub fn memcpy(&mut self, to: u32, from: u32, len: u32) {
        let (to, from, len) = (to as usize, from as usize, len as usize);
        if from.max(to).saturating_add(len) <= self.mem.len() {
            self.mem.copy_within(from..from + len, to);
            self.written(to, len);
        }
    }

    pub fn memset(&mut self, to: u32, value: u8, len: u32) {
        let (to, len) = (to as usize, len as usize);
        if let Some(range) = self.mem.get_mut(to..to.saturating_add(len)) {
            range.fill(value);
            self.written(to, len);
        }
    }

    /// Copy cartridge data back into memory (`reload`).
    pub fn reload(&mut self, to: u32, from: u32, len: u32) {
        let (to, from, len) = (to as usize, from as usize, len as usize);
        if let (Some(dst), Some(src)) = (self.mem.get_mut(to..to.saturating_add(len)), self.rom.get(from..from.saturating_add(len))) {
            dst.copy_from_slice(src);
            self.written(to, len);
        }
    }

    pub fn cart_data(&self, index: usize) -> Fix {
        Fix(self.peek4((CART_DATA + index * 4) as u32) as i32)
    }

    pub fn set_cart_data(&mut self, index: usize, value: Fix) {
        self.poke4((CART_DATA + index * 4) as u32, value.0 as u32);
    }

    /// The 256 bytes of saved numbers, to store and restore.
    pub fn cart_data_bytes(&mut self) -> &mut [u8] {
        &mut self.mem[CART_DATA..CART_DATA + 256]
    }

    // ---- Input -------------------------------------------------------------

    /// Set this frame's held buttons for `player` (bits: left, right, up,
    /// down, O, X) and update the `btnp` state.
    pub fn set_buttons(&mut self, player: usize, held: u8) {
        let Some(slot) = self.buttons.get_mut(player) else { return };
        *slot = held;
        // Counted at 30 frames a second.
        let frames = |register: usize, default: u8| match self.mem[REPEAT + register] {
            0 => u16::from(default),
            delay => u16::from(delay),
        } * (self.fps / 30).max(1) as u16;
        let (delay, rate) = (frames(0, REPEAT_DELAY), frames(1, REPEAT_RATE));
        let repeats = self.mem[REPEAT] != 255;
        let mut pressed = 0;
        for (bit, frames) in self.held_frames[player].iter_mut().enumerate() {
            if held >> bit & 1 == 0 {
                *frames = 0;
                continue;
            }
            if *frames == 0 || (repeats && *frames == delay) {
                pressed |= 1 << bit;
            }
            // Past the delay, `rate` frames before it comes again.
            *frames = if *frames >= delay { delay.saturating_sub(rate - 1).max(1) } else { *frames + 1 };
        }
        self.pressed[player] = pressed;
    }

    pub fn btn(&self, button: Option<i32>, player: i32) -> Option<bool> {
        let held = *self.buttons.get(usize::try_from(player).ok()?)?;
        Some(held >> button? & 1 != 0)
    }

    /// All buttons of players 0 and 1 as a bitfield.
    pub fn btn_bits(&self, pressed: bool) -> i32 {
        let source = if pressed { &self.pressed } else { &self.buttons };
        i32::from(source[0]) | i32::from(source[1]) << 8
    }

    pub fn btnp(&self, button: i32, player: i32) -> bool {
        let Some(pressed) = usize::try_from(player).ok().and_then(|p| self.pressed.get(p)) else { return false };
        (0..8).contains(&button) && pressed >> button & 1 != 0
    }

    // ---- Random numbers ----------------------------------------------------

    /// A random 32-bit raw value (xorshift on two words).
    pub fn random(&mut self) -> u32 {
        let [mut hi, mut lo] = self.rng;
        hi = hi.rotate_left(16).wrapping_add(lo);
        lo = lo.wrapping_add(hi);
        self.rng = [hi, lo];
        hi
    }

    /// A number in `[0, limit)`.
    pub fn rnd(&mut self, limit: Fix) -> Fix {
        let raw = self.random();
        if limit.0 <= 0 {
            return Fix::ZERO;
        }
        Fix((raw % limit.0 as u32) as i32)
    }

    pub fn srand(&mut self, seed: Fix) {
        let seed = seed.0 as u32;
        self.rng = [if seed == 0 { 0x6000_9755 } else { seed ^ 0xbead_29ba }, 0x9e37_79b9];
        for _ in 0..32 {
            self.random();
        }
    }

    // ---- Graphics ----------------------------------------------------------

    pub fn camera(&self) -> (i32, i32) {
        let x = i16::from_le_bytes([self.mem[CAMERA], self.mem[CAMERA + 1]]);
        let y = i16::from_le_bytes([self.mem[CAMERA + 2], self.mem[CAMERA + 3]]);
        (i32::from(x), i32::from(y))
    }

    pub fn set_camera(&mut self, x: i32, y: i32) {
        self.mem[CAMERA..CAMERA + 2].copy_from_slice(&(x as i16).to_le_bytes());
        self.mem[CAMERA + 2..CAMERA + 4].copy_from_slice(&(y as i16).to_le_bytes());
    }

    pub fn clip(&mut self, rect: Option<(i32, i32, i32, i32)>) {
        let (x0, y0, x1, y1) = match rect {
            Some((x, y, w, h)) => (x.clamp(0, 128), y.clamp(0, 128), (x + w).clamp(0, 128), (y + h).clamp(0, 128)),
            None => (0, 0, 128, 128),
        };
        self.mem[CLIP..CLIP + 4].copy_from_slice(&[x0 as u8, y0 as u8, x1 as u8, y1 as u8]);
    }

    fn clip_rect(&self) -> (i32, i32, i32, i32) {
        let c = &self.mem[CLIP..CLIP + 4];
        (i32::from(c[0]), i32::from(c[1]), i32::from(c[2]), i32::from(c[3]))
    }

    pub fn pen(&self) -> u8 {
        self.mem[PEN]
    }

    pub fn set_pen(&mut self, color: u8) {
        self.mem[PEN] = color;
    }

    pub fn cursor(&self) -> (i32, i32) {
        (i32::from(self.mem[CURSOR_X]), i32::from(self.mem[CURSOR_Y]))
    }

    pub fn set_cursor(&mut self, x: i32, y: i32) {
        self.mem[CURSOR_X] = x as u8;
        self.mem[CURSOR_Y] = y as u8;
    }

    /// `pal(c0, c1, p)`: p = 0 draw palette, 1 screen palette, 2 the colors
    /// of fill patterns.
    pub fn pal(&mut self, from: usize, to: u8, palette: i32) {
        match palette {
            1 => self.mem[SCREEN_PALETTE + (from & 15)] = to,
            2 => self.mem[SECOND_PALETTE + (from & 15)] = to,
            _ => {
                let slot = &mut self.mem[DRAW_PALETTE + (from & 15)];
                *slot = (*slot & TRANSPARENT) | (to & 15);
            }
        }
    }

    /// Palette `palette`, numbered as for [`pal`](Self::pal), and with the
    /// first also what is transparent, to defaults.
    pub fn reset_palette(&mut self, palette: i32) {
        const SECOND: [u8; 16] = [0x00, 0x01, 0x12, 0x13, 0x24, 0x15, 0xd6, 0x67, 0x48, 0x49, 0x9a, 0x3b, 0xdc, 0x5d, 0x8e, 0xef];
        let numbers: [u8; 16] = core::array::from_fn(|i| i as u8);
        match palette {
            1 => self.mem[SCREEN_PALETTE..SCREEN_PALETTE + 16].copy_from_slice(&numbers),
            2 => self.mem[SECOND_PALETTE..SECOND_PALETTE + 16].copy_from_slice(&SECOND),
            _ => {
                self.mem[DRAW_PALETTE..DRAW_PALETTE + 16].copy_from_slice(&numbers);
                self.mem[DRAW_PALETTE] |= 0x10;
            }
        }
    }

    pub fn pal_reset(&mut self) {
        for palette in 0..3 {
            self.reset_palette(palette);
        }
        self.mem[FILL_PATTERN..FILL_PATTERN + 3].fill(0);
    }

    pub fn palt(&mut self, color: usize, transparent: bool) {
        let slot = &mut self.mem[DRAW_PALETTE + (color & 15)];
        *slot = (*slot & 0x0f) | if transparent { 0x10 } else { 0 };
    }

    pub fn palt_reset(&mut self) {
        for i in 0..16 {
            self.palt(i, i == 0);
        }
    }

    pub fn fillp(&mut self, pattern: Fix) {
        let bits = (pattern.0 >> 16) as u16;
        self.mem[FILL_PATTERN..FILL_PATTERN + 2].copy_from_slice(&bits.to_le_bytes());
        self.set_fill_flags((pattern.0 >> 13) as u8 & 7);
    }

    /// `flags`: 4 leaves the pattern's set bits out, 2 has it on sprites
    /// too, 1 has [`SECOND_PALETTE`] for shapes too. In memory the other way
    /// round.
    fn set_fill_flags(&mut self, flags: u8) {
        self.mem[FILL_PATTERN + 2] = flags >> 2 | flags & 2 | flags << 2 & 4;
    }

    fn outside(&self, which: usize) -> u8 {
        if self.mem[FLAGS] & 0x10 != 0 { self.mem[OUTSIDE + which] } else { 0 }
    }

    /// Read a screen pixel.
    pub fn pget(&self, x: i32, y: i32) -> u8 {
        let (cx, cy) = self.camera();
        let (x, y) = (x - cx, y - cy);
        if !(0..128).contains(&x) || !(0..128).contains(&y) {
            return self.outside(2);
        }
        let byte = self.mem[self.registers.screen + y as usize * 64 + x as usize / 2];
        if x & 1 == 0 { byte & 15 } else { byte >> 4 }
    }

    /// Write a screen pixel in screen coordinates, inside the clip.
    #[inline]
    pub(crate) fn plot(&mut self, x: i32, y: i32, color: u8) {
        let (x0, y0, x1, y1) = self.clip_rect();
        if x < x0 || y < y0 || x >= x1 || y >= y1 {
            return;
        }
        self.put(self.registers.screen + y as usize * 64, x as usize, color);
    }

    /// Pixel `x` of the screen's row at `row`, which it must be inside of.
    #[inline(always)]
    fn put(&mut self, row: usize, x: usize, color: u8) {
        let Registers { keep, take, .. } = self.registers;
        let byte = &mut self.mem[row + x / 2];
        *byte = if x & 1 == 0 { *byte & (0xf0 | keep) | color & take } else { *byte & (0x0f | keep << 4) | (color & take) << 4 };
    }

    /// How shapes of `color` are drawn at the moment.
    fn brush(&self, color: u8) -> Brush {
        let mapped = |color: u8| self.mem[DRAW_PALETTE + usize::from(color & 15)] & 15;
        let flags = self.mem[FILL_PATTERN + 2];
        let mut colors = [mapped(color), mapped(color >> 4)];
        if flags & 4 != 0 {
            let both = self.mem[SECOND_PALETTE + usize::from(colors[0])];
            colors = [both & 15, both >> 4];
        }
        Brush {
            camera: self.camera(),
            clip: self.clip_rect(),
            pattern: self.fill_pattern(),
            holes: flags & 1 != 0,
            colors,
        }
    }

    fn fill_pattern(&self) -> u16 {
        u16::from_le_bytes([self.mem[FILL_PATTERN], self.mem[FILL_PATTERN + 1]])
    }

    /// Address of the screen drawn on.
    pub(crate) fn screen(&self) -> usize {
        self.registers.screen
    }

    /// Whether the fill pattern is on sprites too.
    fn sprites_filled(&self) -> bool {
        self.mem[FILL_PATTERN + 2] & 2 != 0 && self.fill_pattern() != 0
    }

    /// The color for `color` (palette applied) of a sprite with a fill
    /// pattern at `(x, y)` of the screen.
    fn filled_sprite_color(&self, x: i32, y: i32, color: u8) -> Option<u8> {
        let both = self.mem[SECOND_PALETTE + usize::from(color & 15)];
        if self.fill_pattern() >> (15 - ((y & 3) * 4 + (x & 3))) & 1 == 0 {
            Some(both & 15)
        } else if self.mem[FILL_PATTERN + 2] & 1 != 0 {
            None
        } else {
            Some(both >> 4)
        }
    }

    /// Draw a filled shape with `draw`, or everything but it if its color
    /// asks for that.
    fn fill_shape(&mut self, color: u8, draw: impl FnOnce(&mut Self)) {
        if !core::mem::take(&mut self.invert) {
            return draw(self);
        }
        self.outline = Some(Box::new([(i32::MAX, i32::MIN); WIDTH]));
        draw(self);
        let Some(rows) = self.outline.take() else { return };
        let (cx, cy) = self.camera();
        for (y, (left, right)) in (cy..).zip(*rows) {
            if left > right {
                self.rectfill(cx, y, cx + 127, y, color);
                continue;
            }
            if left > cx {
                self.rectfill(cx, y, left - 1, y, color);
            }
            if right < cx + 127 {
                self.rectfill(right + 1, y, cx + 127, y, color);
            }
        }
    }

    /// A shape's pixel in world coordinates.
    #[inline(always)]
    fn shape_pixel(&mut self, brush: &Brush, x: i32, y: i32) {
        let (x, y) = (x - brush.camera.0, y - brush.camera.1);
        let (x0, y0, x1, y1) = brush.clip;
        if x < x0 || y < y0 || x >= x1 || y >= y1 {
            return;
        }
        let mut color = brush.colors[0];
        if brush.pattern != 0 && brush.pattern >> (15 - ((y & 3) * 4 + (x & 3))) & 1 != 0 {
            if brush.holes {
                return;
            }
            color = brush.colors[1];
        }
        self.put(self.registers.screen + y as usize * 64, x as usize, color);
    }

    /// The color argument of a shape call, or the pen; sets the pen, and
    /// the fill pattern in the color's high bits if those are in use.
    pub fn shape_color(&mut self, color: Option<Fix>) -> u8 {
        self.invert = false;
        if let Some(Fix(color)) = color {
            self.mem[PEN] = (color >> 16) as u8;
            let bits = self.mem[COLOR_BITS];
            if color & 0x1000_0000 != 0 && bits != 0 {
                if bits & 1 != 0 {
                    self.mem[FILL_PATTERN..FILL_PATTERN + 2].copy_from_slice(&(color as u16).to_le_bytes());
                    self.mem[FILL_PATTERN + 2] = (color >> 24) as u8 & 7;
                }
                self.invert = bits & 2 != 0 && color & 0x0800_0000 != 0;
            }
        }
        self.mem[PEN]
    }

    pub fn cls(&mut self, color: u8) {
        let color = color & 15;
        let screen = self.registers.screen;
        self.mem[screen..screen + 0x2000].fill(color | color << 4);
        self.set_cursor(0, 0);
        self.clip(None);
    }

    pub fn pset(&mut self, x: i32, y: i32, color: u8) {
        let brush = self.brush(color);
        self.shape_pixel(&brush, x, y);
    }

    /// A filled rectangle that may be inverted ([`shape_color`](Self::shape_color)).
    pub fn filled_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8) {
        self.fill_shape(color, |this| this.rectfill(x0, y0, x1, y1, color));
    }

    pub fn rectfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        if let Some(rows) = &mut self.outline {
            let top = i32::from(i16::from_le_bytes([self.mem[CAMERA + 2], self.mem[CAMERA + 3]]));
            for y in (y0 - top).max(0)..=(y1 - top).min(127) {
                let row = &mut rows[y as usize];
                *row = (row.0.min(x0), row.1.max(x1));
            }
            return;
        }
        // Clip once.
        let (cx, cy) = self.camera();
        let (clip_x0, clip_y0, clip_x1, clip_y1) = self.clip_rect();
        let left = (x0 - cx).max(clip_x0);
        let right = (x1 - cx + 1).min(clip_x1);
        let top = (y0 - cy).max(clip_y0);
        let bottom = (y1 - cy + 1).min(clip_y1);
        if left >= right || top >= bottom {
            return;
        }
        if self.fill_pattern() == 0 && self.mem[FILL_PATTERN + 2] & 4 == 0 {
            let color = self.mem[DRAW_PALETTE + usize::from(color & 15)] & 15;
            for y in top..bottom {
                self.fill_span(y, left, right, color);
            }
            return;
        }
        let brush = self.brush(color);
        for y in top..bottom {
            if brush.pattern == 0 {
                self.fill_span(y, left, right, brush.colors[0]);
            } else {
                self.fill_pattern_span(&brush, y, left, right);
            }
        }
    }

    /// Draw row `y` from `left` to `right` (on the screen) with the brush's
    /// fill pattern.
    fn fill_pattern_span(&mut self, brush: &Brush, y: i32, left: i32, right: i32) {
        let row = brush.pattern >> (12 - (y & 3) * 4) & 15;
        // For each two pixels of the pattern: the bits to keep, and to add.
        let pair = |bits: u16| {
            let half = |second: bool| match second {
                true if brush.holes => (15, 0),
                true => (0, brush.colors[1]),
                false => (0, brush.colors[0]),
            };
            let ((keep, add), (keep_right, add_right)) = (half(bits & 2 != 0), half(bits & 1 != 0));
            (keep | keep_right << 4, add | add_right << 4)
        };
        let pairs = [pair(row >> 2), pair(row & 3)];
        let line = self.registers.screen + y as usize * 64;
        let Registers { keep: planes, take, .. } = self.registers;
        let (planes, take) = (planes | planes << 4, take | take << 4);
        for column in left / 2..(right + 1) / 2 {
            let (mut keep, mut add) = pairs[column as usize & 1];
            // The pixels outside at either end.
            for (outside, bits) in [(column * 2 < left, 0x0f), (column * 2 + 1 >= right, 0xf0)] {
                if outside {
                    keep |= bits;
                    add &= !bits;
                }
            }
            let byte = &mut self.mem[line + column as usize];
            *byte = *byte & (keep | planes) | add & take;
        }
    }

    /// Fill screen row `y` from `left` to `right` (exclusive), both already
    /// inside the screen and clip.
    fn fill_span(&mut self, y: i32, left: i32, right: i32, color: u8) {
        let row = self.registers.screen + y as usize * 64;
        let (mut x, right) = (left as usize, right as usize);
        if self.registers.keep != 0 {
            for x in x..right {
                self.put(row, x, color);
            }
            return;
        }
        let color = color & self.registers.take;
        if x & 1 == 1 && x < right {
            let byte = &mut self.mem[row + x / 2];
            *byte = (*byte & 0x0f) | color << 4;
            x += 1;
        }
        let whole = (right - x) / 2;
        self.mem[row + x / 2..row + x / 2 + whole].fill(color | color << 4);
        x += whole * 2;
        if x < right {
            let byte = &mut self.mem[row + x / 2];
            *byte = (*byte & 0xf0) | color;
        }
    }

    pub fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        self.rectfill(x0, y0, x1, y0, color);
        self.rectfill(x0, y1, x1, y1, color);
        if y1 - y0 > 1 {
            self.rectfill(x0, y0 + 1, x0, y1 - 1, color);
            self.rectfill(x1, y0 + 1, x1, y1 - 1, color);
        }
    }

    /// A rectangle of `w` by `h` with corners of radius `r`.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u8, fill: bool) {
        if fill {
            self.fill_shape(color, |this| this.draw_rrect(x, y, w, h, r, color, true));
        } else {
            self.draw_rrect(x, y, w, h, r, color, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_rrect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u8, fill: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.clamp(0, w.min(h) / 2);
        // How far a row starts inside the rectangle: the circle's edge.
        let inset = |row: i32| {
            let dy = r - row.min(h - 1 - row);
            if dy <= 0 {
                return 0;
            }
            let mut half = 0;
            while (half + 1) * (half + 1) + dy * dy < r * r + r {
                half += 1;
            }
            r - half
        };
        let right = x + w - 1;
        for row in 0..h {
            let (py, start) = (y + row, inset(row));
            // An outline row reaches to where the row outside it starts.
            let outer = if row < h - 1 - row { row - 1 } else { row + 1 };
            let end = inset(outer.clamp(0, h - 1)).max(start + 1);
            if fill || row == 0 || row == h - 1 || 2 * end >= w {
                self.rectfill(x + start, py, right - start, py, color);
            } else {
                self.rectfill(x + start, py, x + end - 1, py, color);
                self.rectfill(right - end + 1, py, right - start, py, color);
            }
        }
    }

    /// A line textured from the map: `(mx, my)` in tiles at its start,
    /// moved by `step` each pixel.
    pub fn tline(&mut self, (x0, y0, x1, y1): (i32, i32, i32, i32), (mx, my): (Fix, Fix), step: (Fix, Fix), layers: u8) {
        let (cx, cy) = self.camera();
        let (x0, y0, x1, y1) = (x0 - cx, y0 - cy, x1 - cx, y1 - cy);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = dx.abs().max(dy.abs());
        // Only the pixels whose longer axis is inside the clip.
        let (clip_x0, clip_y0, clip_x1, clip_y1) = self.clip_rect();
        let (from, forward, low, high) =
            if dx.abs() >= dy.abs() { (x0, dx >= 0, clip_x0, clip_x1) } else { (y0, dy >= 0, clip_y0, clip_y1) };
        let (first, last) = if forward { (low - from, high - 1 - from) } else { (from - (high - 1), from - low) };
        // Tiles wrap every so many (0: 256) and start at an offset.
        let [wrap_x, wrap_y, offset_x, offset_y] = core::array::from_fn(|i| self.mem[TLINE + i]);
        let (wrap_x, wrap_y) = (i32::from(wrap_x.wrapping_sub(1)), i32::from(wrap_y.wrapping_sub(1)));
        for i in first.max(0)..=last.min(length) {
            let along = |start: i32, delta: i32| {
                start + (2 * delta * i + length).div_euclid((2 * length).max(1))
            };
            let (u, v) = (mx.0.wrapping_add(step.0.0.wrapping_mul(i)), my.0.wrapping_add(step.1.0.wrapping_mul(i)));
            let tile = self.mget((u >> 16 & wrap_x) + i32::from(offset_x), (v >> 16 & wrap_y) + i32::from(offset_y));
            if self.skips_tile(tile, layers) {
                continue;
            }
            let (tx, ty) = (i32::from(tile & 15) * 8, i32::from(tile >> 4) * 8);
            let color = self.sget(tx + (u >> 13 & 7), ty + (v >> 13 & 7));
            self.sprite_pixel(along(x0, dx), along(y0, dy), color);
        }
    }

    /// The next `line(x, y)` starts a line and draws nothing (`line()`).
    pub fn forget_line(&mut self) {
        self.mem[NO_LINE] = 1;
    }

    pub fn line_end(&self) -> Option<(i32, i32)> {
        let [a, b, c, d] = self.mem[LINE_END..].first_chunk().copied()?;
        (self.mem[NO_LINE] & 1 == 0).then(|| (i32::from(i16::from_le_bytes([a, b])), i32::from(i16::from_le_bytes([c, d]))))
    }

    pub fn set_line_end(&mut self, (x, y): (i32, i32)) {
        self.mem[NO_LINE] = 0;
        self.mem[LINE_END..LINE_END + 2].copy_from_slice(&(x as i16).to_le_bytes());
        self.mem[LINE_END + 2..LINE_END + 4].copy_from_slice(&(y as i16).to_le_bytes());
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8) {
        if x0 == x1 || y0 == y1 {
            return self.rectfill(x0, y0, x1, y1, color);
        }
        let brush = self.brush(color);
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
        let (mut x, mut y, mut error) = (x0, y0, dx + dy);
        for _ in 0..=dx.max(-dy).min(1024) {
            self.shape_pixel(&brush, x, y);
            if x == x1 && y == y1 {
                break;
            }
            let doubled = 2 * error;
            if doubled >= dy {
                error += dy;
                x += sx;
            }
            if doubled <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    pub fn circ(&mut self, cx: i32, cy: i32, r: i32, color: u8, fill: bool) {
        if fill {
            self.fill_shape(color, |this| this.draw_circ(cx, cy, r, color, true));
        } else {
            self.draw_circ(cx, cy, r, color, false);
        }
    }

    fn draw_circ(&mut self, cx: i32, cy: i32, r: i32, color: u8, fill: bool) {
        if r < 0 {
            return;
        }
        let brush = self.brush(color);
        let (mut x, mut y, mut error) = (r, 0, 1 - r);
        while x >= y {
            if fill {
                self.rectfill(cx - x, cy + y, cx + x, cy + y, color);
                self.rectfill(cx - x, cy - y, cx + x, cy - y, color);
                self.rectfill(cx - y, cy + x, cx + y, cy + x, color);
                self.rectfill(cx - y, cy - x, cx + y, cy - x, color);
            } else {
                for (px, py) in [(x, y), (y, x), (-y, x), (-x, y), (-x, -y), (-y, -x), (y, -x), (x, -y)] {
                    self.shape_pixel(&brush, cx + px, cy + py);
                }
            }
            y += 1;
            if error < 0 {
                error += 2 * y + 1;
            } else {
                x -= 1;
                error += 2 * (y - x) + 1;
            }
        }
    }

    pub fn oval(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8, fill: bool) {
        if fill {
            self.fill_shape(color, |this| this.draw_oval(x0, y0, x1, y1, color, true));
        } else {
            self.draw_oval(x0, y0, x1, y1, color, false);
        }
    }

    fn draw_oval(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u8, fill: bool) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
        let (rx, ry) = ((x1 - x0) as f32 / 2.0 + 0.5, (y1 - y0) as f32 / 2.0 + 0.5);
        let brush = self.brush(color);
        for y in y0..=y1 {
            let dy = (y as f32 - cy) / ry;
            let span = 1.0 - dy * dy;
            if span < 0.0 {
                continue;
            }
            let half = rx * sqrt_f32(span);
            let (left, right) = ((cx - half + 0.5) as i32, (cx + half - 0.5) as i32);
            if fill {
                if left <= right {
                    self.rectfill(left, y, right, y, color);
                }
            } else {
                self.shape_pixel(&brush, left, y);
                self.shape_pixel(&brush, right, y);
            }
        }
    }

    pub fn sget(&self, x: i32, y: i32) -> u8 {
        if !(0..128).contains(&x) || !(0..128).contains(&y) {
            return self.outside(0);
        }
        self.sheet_pixel(x, y)
    }

    /// As [`sget`](Self::sget), inside the sheet.
    #[inline]
    fn sheet_pixel(&self, x: i32, y: i32) -> u8 {
        let byte = self.mem[self.registers.sheet + y as usize * 64 + x as usize / 2];
        if x & 1 == 0 { byte & 15 } else { byte >> 4 }
    }

    pub fn sset(&mut self, x: i32, y: i32, color: u8) {
        if !(0..128).contains(&x) || !(0..128).contains(&y) {
            return;
        }
        let byte = &mut self.mem[self.registers.sheet + y as usize * 64 + x as usize / 2];
        *byte = if x & 1 == 0 { (*byte & 0xf0) | (color & 15) } else { (*byte & 0x0f) | (color & 15) << 4 };
    }

    pub fn fget(&self, sprite: i32) -> u8 {
        self.mem[SPRITE_FLAGS + (sprite as usize & 255)]
    }

    pub fn fset(&mut self, sprite: i32, flag: Option<i32>, value: bool) {
        let slot = &mut self.mem[SPRITE_FLAGS + (sprite as usize & 255)];
        match flag {
            Some(bit) => {
                let mask = 1u8 << (bit & 7);
                *slot = if value { *slot | mask } else { *slot & !mask };
            }
            None => *slot = if value { 0xff } else { 0 },
        }
    }

    /// Map cell address: by default rows 0-31 at 0x2000, and rows 32-63
    /// share the sprite sheet's lower half.
    fn map_address(&self, x: i32, y: i32) -> Option<usize> {
        let Registers { map, map_width, map_height, .. } = self.registers;
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        if x >= map_width || y >= map_height {
            return None;
        }
        let at = map + y * map_width + x;
        Some(if map < 0x8000 && at >= 0x3000 { at - 0x2000 } else { at })
    }

    /// Width and height of the map in tiles.
    pub fn map_size(&self) -> (i32, i32) {
        (self.registers.map_width as i32, self.registers.map_height as i32)
    }

    pub fn mget(&self, x: i32, y: i32) -> u8 {
        self.map_address(x, y).map_or_else(|| self.outside(1), |a| self.mem[a])
    }

    /// Whether `map` and `tline` draw nothing for `tile`.
    fn skips_tile(&self, tile: u8, layers: u8) -> bool {
        (tile == 0 && self.mem[FLAGS] & 8 == 0) || (layers != 0 && self.fget(i32::from(tile)) & layers != layers)
    }

    pub fn mset(&mut self, x: i32, y: i32, value: u8) {
        if let Some(a) = self.map_address(x, y) {
            self.mem[a] = value;
        }
    }

    /// A sprite-sheet pixel drawn with the draw palette and transparency.
    #[inline]
    fn sprite_pixel(&mut self, x: i32, y: i32, color: u8) {
        let mapped = self.mem[DRAW_PALETTE + usize::from(color & 15)];
        if mapped & TRANSPARENT == 0 {
            if self.sprites_filled() {
                if let Some(color) = self.filled_sprite_color(x, y, mapped) {
                    self.plot(x, y, color);
                }
            } else {
                self.plot(x, y, mapped & 15);
            }
        }
    }

    pub fn spr(&mut self, sprite: i32, x: i32, y: i32, w: Fix, h: Fix, (flip_x, flip_y): (bool, bool)) {
        let (cx, cy) = self.camera();
        let (sx, sy) = ((sprite & 15) * 8, (sprite >> 4 & 15) * 8);
        let width = (w.mul(Fix::from_int(8))).floor().clamp(0, 128);
        let height = (h.mul(Fix::from_int(8))).floor().clamp(0, 128);
        // Clip the sprite's rectangle once; pixels inside need no checks.
        let (dx, dy) = (x - cx, y - cy);
        let (clip_x0, clip_y0, clip_x1, clip_y1) = self.clip_rect();
        let columns = (clip_x0 - dx).max(0)..(clip_x1 - dx).min(width);
        let rows = (clip_y0 - dy).max(0)..(clip_y1 - dy).min(height);
        if columns.is_empty() || rows.is_empty() {
            return;
        }
        if self.sprites_filled() {
            for row in rows {
                let y = if flip_y { sy + height - 1 - row } else { sy + row };
                for column in columns.clone() {
                    let x = if flip_x { sx + width - 1 - column } else { sx + column };
                    let color = self.sget(x, y);
                    self.sprite_pixel(dx + column, dy + row, color);
                }
            }
            return;
        }
        let palette: [u8; 16] = core::array::from_fn(|i| self.mem[DRAW_PALETTE + i]);
        let Registers { sheet, screen, .. } = self.registers;
        for row in rows {
            let source_y = if flip_y { sy + height - 1 - row } else { sy + row };
            if !(0..128).contains(&source_y) {
                continue;
            }
            let source_row = sheet + source_y as usize * 64;
            let out_row = screen + (dy + row) as usize * 64;
            // One tile wide: its row is one word.
            if width == 8 {
                let at = source_row + sx as usize / 2;
                let word = u32::from_le_bytes(core::array::from_fn(|i| self.mem[at + i]));
                if word == 0 && palette[0] & TRANSPARENT != 0 {
                    continue;
                }
                for column in columns.clone() {
                    let from = if flip_x { 7 - column } else { column };
                    let mapped = palette[(word >> (from * 4) & 15) as usize];
                    if mapped & TRANSPARENT == 0 {
                        self.put(out_row, (dx + column) as usize, mapped);
                    }
                }
                continue;
            }
            for column in columns.clone() {
                let source_x = if flip_x { sx + width - 1 - column } else { sx + column };
                if !(0..128).contains(&source_x) {
                    continue;
                }
                let byte = self.mem[source_row + source_x as usize / 2];
                let color = if source_x & 1 == 0 { byte & 15 } else { byte >> 4 };
                let mapped = palette[usize::from(color)];
                if mapped & TRANSPARENT != 0 {
                    continue;
                }
                self.put(out_row, (dx + column) as usize, mapped);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sspr(&mut self, sx: i32, sy: i32, sw: i32, sh: i32, dx: i32, dy: i32, dw: i32, dh: i32, flip_x: bool, flip_y: bool) {
        if dw <= 0 || dh <= 0 {
            return;
        }
        // Clip once.
        let (cx, cy) = self.camera();
        let (dx, dy) = (dx - cx, dy - cy);
        let (clip_x0, clip_y0, clip_x1, clip_y1) = self.clip_rect();
        let columns = (clip_x0 - dx).max(0)..(clip_x1 - dx).min(dw.min(512));
        let rows = (clip_y0 - dy).max(0)..(clip_y1 - dy).min(dh.min(512));
        if columns.is_empty() || rows.is_empty() {
            return;
        }
        let palette: [u8; 16] = core::array::from_fn(|i| self.mem[DRAW_PALETTE + i]);
        // The source column moves by `whole`, and one more each time `rest`
        // adds up to `dw`.
        let length = sw.wrapping_abs();
        let (whole, rest) = (length / dw, length % dw);
        let first = columns.start * length;
        let forward = (sw >= 0) != flip_x;
        let from = if flip_x { sx + sw - 1 } else { sx };
        let (filled, screen) = (self.sprites_filled(), self.registers.screen);
        for row in rows {
            let v = row * sh / dh;
            let source_y = if flip_y { sy + sh - 1 - v } else { sy + v };
            let (mut u, mut part) = (first / dw, first % dw);
            for column in columns.clone() {
                let color = self.sget(if forward { from + u } else { from - u }, source_y);
                let mapped = palette[usize::from(color)];
                if mapped & TRANSPARENT == 0 {
                    if filled {
                        self.sprite_pixel(dx + column, dy + row, color);
                    } else {
                        self.put(screen + (dy + row) as usize * 64, (dx + column) as usize, mapped);
                    }
                }
                u += whole;
                part += rest;
                if part >= dw {
                    part -= dw;
                    u += 1;
                }
            }
        }
    }

    /// `map(cx, cy, sx, sy, w, h, layers)`: draw tiles whose flags include
    /// all of `layers`; tile 0 is never drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn map(&mut self, cell_x: i32, cell_y: i32, sx: i32, sy: i32, w: i32, h: i32, layers: u8) {
        // Only the tiles that touch the clip.
        let (cx, cy) = self.camera();
        let (clip_x0, clip_y0, clip_x1, clip_y1) = self.clip_rect();
        let within = |start: i32, low: i32, high: i32, count: i32| {
            ((low - start) >> 3).max(0)..((high - start + 7) >> 3).min(count)
        };
        for ty in within(sy - cy, clip_y0, clip_y1, h) {
            for tx in within(sx - cx, clip_x0, clip_x1, w) {
                let tile = self.mget(cell_x + tx, cell_y + ty);
                if self.skips_tile(tile, layers) {
                    continue;
                }
                self.spr(i32::from(tile), sx + tx * 8, sy + ty * 8, Fix::ONE, Fix::ONE, (false, false));
            }
        }
    }

    /// The sixteen screen colors as RGB565, through the screen palette.
    pub fn colors_rgb565(&self) -> [u16; 16] {
        core::array::from_fn(|i| {
            let entry = self.mem[SCREEN_PALETTE + i];
            let rgb = PALETTE[usize::from(entry & 15) + if entry & 0x80 != 0 { 16 } else { 0 }];
            ((rgb >> 8 & 0xf800) | (rgb >> 5 & 0x07e0) | (rgb >> 3 & 0x001f)) as u16
        })
    }

    /// The picture as shown: 128 rows of 64 bytes, two pixels each (low
    /// nibble left).
    pub fn copy_screen(&self, out: &mut [u8]) {
        let screen = &self.mem[SCREEN..SCREEN + 0x2000];
        let mode = self.mem[SCREEN_MODE];
        // Where the picture's pixel comes from.
        let from: fn(usize, usize) -> (usize, usize) = match mode {
            1 => |x, y| (x / 2, y),
            2 => |x, y| (x, y / 2),
            3 => |x, y| (x / 2, y / 2),
            5 => |x, y| (x.min(127 - x), y),
            6 => |x, y| (x, y.min(127 - y)),
            7 => |x, y| (x.min(127 - x), y.min(127 - y)),
            129 => |x, y| (127 - x, y),
            130 => |x, y| (x, 127 - y),
            131 | 134 => |x, y| (127 - x, 127 - y),
            133 => |x, y| (y, 127 - x),
            135 => |x, y| (127 - y, x),
            _ => return out.copy_from_slice(screen),
        };
        for (i, out) in out.iter_mut().enumerate() {
            let pixel = |x: usize| {
                let (x, y) = from(x, i / 64);
                screen[y * 64 + x / 2] >> (x % 2 * 4) & 15
            };
            *out = pixel(i % 64 * 2) | pixel(i % 64 * 2 + 1) << 4;
        }
    }

    /// The picture as RGB888 (for host tools).
    pub fn screen_rgb888(&self) -> impl Iterator<Item = [u8; 3]> + '_ {
        let mut screen = [0; 0x2000];
        self.copy_screen(&mut screen);
        screen.into_iter().flat_map(move |byte| {
            [byte & 15, byte >> 4].map(|c| {
                let entry = self.mem[SCREEN_PALETTE + usize::from(c)];
                let rgb = PALETTE[usize::from(entry & 15) + if entry & 0x80 != 0 { 16 } else { 0 }];
                [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]
            })
        })
    }
}

/// Square root for f32 without std (Newton's method from a bit-level guess).
pub fn sqrt_f32(value: f32) -> f32 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut guess = f32::from_bits((value.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..3 {
        guess = 0.5 * (guess + value / guess);
    }
    guess
}

impl Machine {
    /// Mix the next `out.len()` samples of sound.
    pub fn render_audio(&mut self, out: &mut [i16]) {
        self.audio.render(&self.mem[..], out);
    }
}
