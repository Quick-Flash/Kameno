/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The on-screen game controls, drawn once and laid over (GBA) or beside
//! (the other systems) each game frame.

use frame_ui::{Canvas, Rect};
use log::info;
use platform::board::FrameBuffer;

use crate::games::controls::{Layout, Show};

/// Where an upright rectangle of the screen is stored (see `FrameBuffer`).
fn turned(r: Rect) -> Rect {
    Rect::new(1024 - r.right(), 600 - r.bottom(), r.w, r.h)
}

/// Clear upright `rect` of a stored-turned control strip that shows the
/// upright columns from `x_origin`, then draw the controls clipped to it.
/// Turned, the upright left strip holds the screen's right columns.
fn redraw_strip(surface: &mut [u16], x_origin: i32, rect: Rect, draw: impl FnOnce(&mut Canvas)) {
    let side = frame_ui::screens::gamepad::SIDE;
    let stored = turned(rect);
    let x = (stored.x - (1024 - x_origin - side)) as usize;
    let side = side as usize;
    for y in stored.y as usize..stored.bottom() as usize {
        let start = y * side + x;
        if let Some(row) = surface.get_mut(start..start + rect.w as usize) {
            row.fill(0);
        }
    }
    let start = stored.y as usize * side + x;
    let Some(surface) = surface.get_mut(start..) else { return };
    draw(&mut Canvas::with_clip_stride(surface, 1024, 600, side, rect).turned());
}

/// The game controls drawn once into their own buffer whenever they change,
/// kept as runs of visible pixels, and blended over each game frame at half
/// opacity. Black is transparent.
pub(super) struct ControlsOverlay {
    pub(super) state: Option<(Show, u16, Layout)>,
    /// (row, first column, start in `pixels`, length).
    spans: alloc::vec::Vec<(u16, u16, u32, u16)>,
    pixels: alloc::vec::Vec<u16>,
    /// The controls occupy only the two 190 px margins. Keep persistent
    /// cropped raster buffers there instead of allocating/scanning a full
    /// 1024x600 surface on every held-button transition.
    left: alloc::vec::Vec<u16>,
    right: alloc::vec::Vec<u16>,
    /// Whether the PPA blends like `composite_rgb565_span` (tested once).
    pub(super) hardware: Option<bool>,
    /// What `left`/`right` hold on the PPA path (spans are not kept there),
    /// and the row bands of each strip that cover the picture.
    strip_state: Option<(Show, u16)>,
    strip_bands: [[Option<(u32, u32)>; 4]; 2],
}

/// Development (`KAMENO_PPA_BENCH`): PPA blend cost by block shape, and a
/// CPU blend of the same pixels, to choose how controls are laid over games.
pub(super) fn ppa_blend_bench() {
    const W: u32 = 512;
    const H: u32 = 256;
    let Some(mut bg) = platform::gfx::Image::blank(W, H) else { return };
    let fg = alloc::vec![0x7befu16; (W * H) as usize];
    let target = bg.pixels_mut().as_mut_ptr();
    // Same 32768 pixels each: (width, height).
    for (w, h) in [(512u32, 64u32), (256, 128), (128, 256), (64, 256)] {
        let source = platform::gfx::Foreground { pixels: fg.as_ptr(), pic_w: W, x: 0, w, h };
        let start = platform::now_us();
        for _ in 0..4 {
            // SAFETY: `bg` is a whole aligned picture and `fg` covers the block.
            unsafe { platform::gfx::blend_half_keyed_raw(target, W, H, 0, 0, source) };
        }
        let us = platform::now_us().wrapping_sub(start) / 4;
        info!("ppa bench: blend {}x{} ({} px) {} us", w, h, w * h, us);
    }
    let start = platform::now_us();
    {
        let pixels = bg.pixels_mut();
        for row in 0..256usize {
            let base = row * W as usize;
            composite_rgb565_span(&mut pixels[base..base + 128], &fg[base..base + 128], false);
        }
    }
    info!("ppa bench: CPU blend 128x256 {} us", platform::now_us().wrapping_sub(start));
}

/// Blend a test pattern on the PPA and compare with the CPU blend.
pub(super) fn hardware_blend_matches() -> bool {
    const W: u32 = 64;
    const H: u32 = 8;
    let Some(mut bg) = platform::gfx::Image::blank(W, H) else { return false };
    let mut fg = alloc::vec![0u16; (W * H) as usize];
    let mut expected = alloc::vec![0u16; (W * H) as usize];
    {
        let pixels = bg.pixels_mut();
        for (i, (b, f)) in pixels.iter_mut().zip(fg.iter_mut()).enumerate() {
            let hash = (i as u32).wrapping_mul(2_654_435_761);
            *b = (hash >> 16) as u16;
            *f = if i % 3 == 0 { 0 } else { (hash >> 3) as u16 | 1 };
        }
        for ((e, &b), &f) in expected.iter_mut().zip(pixels.iter()).zip(fg.iter()) {
            *e = if f == 0 { b } else { ((f >> 1) & 0x7bef) + ((b >> 1) & 0x7bef) };
        }
    }
    let target = bg.pixels_mut().as_mut_ptr();
    let source = platform::gfx::Foreground { pixels: fg.as_ptr(), pic_w: W, x: 0, w: W, h: H };
    // SAFETY: `bg` is a whole aligned picture and `fg` matches the block.
    if !unsafe { platform::gfx::blend_half_keyed_raw(target, W, H, 0, 0, source) } {
        return false;
    }
    let near = |a: u16, b: u16, shift: u16, mask: u16, slack: i32| {
        (i32::from((a >> shift) & mask) - i32::from((b >> shift) & mask)).abs() <= slack
    };
    let matches = bg
        .pixels_mut()
        .iter()
        .zip(&expected)
        .all(|(&got, &want)| near(got, want, 11, 31, 1) && near(got, want, 5, 63, 2) && near(got, want, 0, 31, 1));
    if !matches {
        let got = bg.pixels_mut();
        info!(
            "gba display: PPA blend test differs: got {:04x} {:04x} {:04x}, want {:04x} {:04x} {:04x}",
            got[0], got[1], got[2], expected[0], expected[1], expected[2]
        );
    }
    matches
}

impl Default for ControlsOverlay {
    fn default() -> Self {
        let side_pixels = (frame_ui::screens::gamepad::SIDE * Self::HEIGHT) as usize;
        Self {
            state: None,
            spans: alloc::vec::Vec::new(),
            pixels: alloc::vec::Vec::new(),
            left: alloc::vec![0; side_pixels],
            right: alloc::vec![0; side_pixels],
            hardware: None,
            strip_state: None,
            strip_bands: [[None; 4]; 2],
        }
    }
}

impl ControlsOverlay {
    const WIDTH: i32 = 1024;
    pub(super) const HEIGHT: i32 = 600;

    pub(super) fn rebuild(&mut self, show: Show, held: u16, layout: Layout) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.left.fill(0);
        self.right.fill(0);
        crate::games::controls::draw(
            &mut Canvas::with_clip_stride(
                &mut self.left,
                Self::WIDTH,
                Self::HEIGHT,
                side as usize,
                Rect::new(0, 0, side, Self::HEIGHT),
            )
            .turned(),
            show,
            held,
            layout,
        );
        crate::games::controls::draw(
            &mut Canvas::with_clip_stride(
                &mut self.right,
                Self::WIDTH,
                Self::HEIGHT,
                side as usize,
                Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT),
            )
            .turned(),
            show,
            held,
            layout,
        );
        self.spans.clear();
        self.pixels.clear();
        // Spans in stored columns: turned, `left` is the screen's right.
        Self::append_spans(&mut self.spans, &mut self.pixels, &self.left, Self::WIDTH - side);
        Self::append_spans(&mut self.spans, &mut self.pixels, &self.right, 0);
        self.state = Some((show, held, layout));
    }

    fn append_spans(
        spans: &mut alloc::vec::Vec<(u16, u16, u32, u16)>,
        pixels: &mut alloc::vec::Vec<u16>,
        surface: &[u16],
        x_origin: i32,
    ) {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        for (row, line) in surface.chunks_exact(side).enumerate() {
            let mut x = 0;
            while x < line.len() {
                let Some(start) = line[x..]
                    .iter()
                    .position(|&p| p != 0)
                    .map(|offset| x + offset)
                else {
                    break;
                };
                let end = line[start..]
                    .iter()
                    .position(|&p| p == 0)
                    .map_or(line.len(), |offset| start + offset);
                let screen_x = x_origin as usize + start;
                // Keep each RGB565 source run at the same 32-bit alignment
                // parity as its framebuffer destination. The packed blend
                // path can then process pairs after at most one scalar pixel.
                if (pixels.len() ^ screen_x) & 1 != 0 {
                    pixels.push(0);
                }
                spans.push((
                    row as u16,
                    screen_x as u16,
                    pixels.len() as u32,
                    (end - start) as u16,
                ));
                pixels.extend_from_slice(&line[start..end]);
                x = end;
            }
        }
    }

    /// Widgets and the buttons they show, for redrawing only what a press
    /// changed (see `GameMargins`, plus the GBA shoulder buttons).
    pub(super) const WIDGETS: [(u16, Rect); 7] = {
        use frame_ui::screens::gamepad::{A, B, DOWN, L, LEFT, R, RIGHT, SELECT, START, UP};
        [
            ((UP | DOWN | LEFT | RIGHT) as u16, Rect::new(0, 276, 190, 192)),
            (A as u16, Rect::new(928, 290, 96, 100)),
            (B as u16, Rect::new(840, 360, 96, 96)),
            (SELECT as u16, Rect::new(20, 528, 150, 50)),
            (START as u16, Rect::new(854, 528, 150, 50)),
            (L, Rect::new(60, 146, 68, 68)),
            (R, Rect::new(896, 146, 68, 68)),
        ]
    };

    /// Bring `left`/`right` up to date for the PPA path: everything when
    /// the controls are shown or hidden, else only the pressed or released
    /// widgets. Returns whether anything was drawn.
    pub(super) fn update_strips(&mut self, show: Show, held: u16, picture_x: u32, picture_end: u32) -> bool {
        let side = frame_ui::screens::gamepad::SIDE;
        match self.strip_state {
            Some((was, old)) if was == show => {
                let changed = old ^ held;
                if changed == 0 || show != Show::Controls {
                    self.strip_state = Some((show, held));
                    return false;
                }
                for (mask, rect) in Self::WIDGETS {
                    if changed & mask != 0 {
                        let (surface, origin) =
                            if rect.x < side { (&mut self.left, 0) } else { (&mut self.right, Self::WIDTH - side) };
                        Self::redraw_rect(surface, origin, rect, show, held);
                    }
                }
            }
            _ => {
                self.left.fill(0);
                self.right.fill(0);
                Self::redraw_rect(&mut self.left, 0, Rect::new(0, 0, side, Self::HEIGHT), show, held);
                Self::redraw_rect(&mut self.right, Self::WIDTH - side, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT), show, held);
                // The strips' stored columns over the (stored) picture.
                let right_x = (Self::WIDTH - side) as u32;
                let (start, end) = (Self::WIDTH as u32 - picture_end, Self::WIDTH as u32 - picture_x);
                self.strip_bands = [
                    Self::strip_bands(&self.left, 0..end.saturating_sub(right_x) as usize),
                    Self::strip_bands(&self.right, start as usize..side as usize),
                ];
            }
        }
        self.strip_state = Some((show, held));
        true
    }

    /// Clear `rect` (upright) of a strip and draw the controls clipped to it.
    fn redraw_rect(surface: &mut [u16], x_origin: i32, rect: Rect, show: Show, held: u16) {
        redraw_strip(surface, x_origin, rect, |c| crate::games::controls::draw(c, show, held, Layout::Gba));
    }

    /// Row bands of a strip with control pixels in `columns`, merging gaps
    /// under 24 rows (at most four; the last absorbs any more).
    fn strip_bands(strip: &[u16], columns: core::ops::Range<usize>) -> [Option<(u32, u32)>; 4] {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let mut bands: [Option<(u32, u32)>; 4] = [None; 4];
        let mut count = 0;
        for (row, line) in strip.chunks_exact(side).enumerate() {
            if !line.get(columns.clone()).is_some_and(|cols| cols.iter().any(|&p| p != 0)) {
                continue;
            }
            let row = row as u32;
            match bands[..count].last_mut() {
                Some(Some((first, rows))) if row < *first + *rows + 24 || count == 4 => {
                    *rows = row + 1 - *first;
                }
                _ => {
                    bands[count] = Some((row, 1));
                    count += 1;
                }
            }
        }
        bands
    }

    /// The controls over the black margins (columns outside the picture),
    /// at half brightness, straight from the strips, in upright `rows`.
    pub(super) fn write_margins(&self, fb: &mut FrameBuffer<'_>, picture_x: usize, picture_end: usize, rows: core::ops::Range<usize>) {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let right_x = Self::WIDTH as usize - side;
        // As stored (turned): the stored left margin comes from the upright
        // right strip.
        let (width, height) = (Self::WIDTH as usize, Self::HEIGHT as usize);
        let (picture_x, picture_end) = (width - picture_end, width - picture_x);
        let rows = height.saturating_sub(rows.end)..height.saturating_sub(rows.start);
        let (target, stride) = fb.pixels_mut();
        for row in rows {
            let (Some(out), Some(src)) = (target.get_mut(row * stride..row * stride + picture_x), self.right.get(row * side..row * side + picture_x)) else {
                break;
            };
            for (d, &p) in out.iter_mut().zip(src) {
                *d = (p >> 1) & 0x7bef;
            }
            let width = Self::WIDTH as usize - picture_end;
            let from = row * side + (picture_end - right_x);
            let (Some(out), Some(src)) = (target.get_mut(row * stride + picture_end..row * stride + picture_end + width), self.left.get(from..from + width)) else {
                break;
            };
            for (d, &p) in out.iter_mut().zip(src) {
                *d = (p >> 1) & 0x7bef;
            }
        }
    }

    /// The PPA blends for the controls over the picture: the strips' row
    /// bands (with the controls hidden that is just the menu buttons).
    pub(super) fn blends(&self, picture_x: u32, picture_width: u32) -> ([platform::board::Blend; 8], usize) {
        let side = frame_ui::screens::gamepad::SIDE as u32;
        let right_x = Self::WIDTH as u32 - side;
        // Stored (turned) coordinates, as `Blend` takes them: the stored
        // left side comes from the upright right strip.
        let start = Self::WIDTH as u32 - picture_x - picture_width;
        let end = Self::WIDTH as u32 - picture_x;
        let mut list = [platform::board::Blend::EMPTY; 8];
        let mut count = 0;
        for (fg, bands, x, fg_x, w) in [
            (&self.right, &self.strip_bands[1], start, start, side.saturating_sub(start)),
            (&self.left, &self.strip_bands[0], right_x, 0, end.saturating_sub(right_x)),
        ] {
            if w == 0 {
                continue;
            }
            for &(y, h) in bands.iter().flatten() {
                if let Some(slot) = list.get_mut(count) {
                    *slot = platform::board::Blend { fg: fg.as_ptr(), fg_pic_w: side, x, fg_x, w, y, h };
                    count += 1;
                }
            }
        }
        (list, count)
    }

    pub(super) fn draw_over(
        &mut self,
        fb: &mut FrameBuffer<'_>,
        show: Show,
        held: u16,
        picture_x: usize,
        picture_width: usize,
    ) {
        if self.state != Some((show, held, Layout::Gba)) {
            self.rebuild(show, held, Layout::Gba);
        }
        // The spans are in stored (turned) columns.
        let picture_x = Self::WIDTH as usize - picture_x - picture_width;
        let (target, stride) = fb.pixels_mut();
        for &(row, x, start, len) in &self.spans {
            let x = usize::from(x);
            let mut offset = 0;
            let end = x + usize::from(len);
            while offset < usize::from(len) {
                let screen_x = x + offset;
                let over_picture = (picture_x..picture_x + picture_width).contains(&screen_x);
                let segment_end = if over_picture {
                    end.min(picture_x + picture_width)
                } else if screen_x < picture_x {
                    end.min(picture_x)
                } else {
                    end
                };
                let segment_len = segment_end - screen_x;
                let to = usize::from(row) * stride + screen_x;
                let source_start = start as usize + offset;
                let (Some(out), Some(source)) = (
                    target.get_mut(to..to + segment_len),
                    self.pixels.get(source_start..source_start + segment_len),
                ) else {
                    break;
                };
                composite_rgb565_span(out, source, !over_picture);
                offset += segment_len;
            }
        }
    }
}

/// Composite two RGB565 spans. The packed path preserves the renderer's
/// original per-channel floor-half operation while doing two pixels per
/// aligned load/store. `over_black` writes the exact 50%-over-black result.
fn composite_rgb565_span(out: &mut [u16], source: &[u16], over_black: bool) {
    const HALF_MASK: u32 = 0x7bef_7bef;
    let len = out.len().min(source.len());
    let mut i = 0;
    let target_ptr = out.as_mut_ptr();
    let source_ptr = source.as_ptr();
    let same_alignment = (target_ptr as usize ^ source_ptr as usize) & 3 == 0;

    if !cfg!(target_endian = "little") || !same_alignment {
        for (dst, &src) in out.iter_mut().zip(source).take(len) {
            *dst = if over_black {
                (src >> 1) & 0x7bef
            } else {
                ((src >> 1) & 0x7bef) + ((*dst >> 1) & 0x7bef)
            };
        }
        return;
    }

    if len > 0 && (target_ptr as usize & 3) != 0 {
        let src = source[0];
        out[0] = if over_black {
            (src >> 1) & 0x7bef
        } else {
            ((src >> 1) & 0x7bef) + ((out[0] >> 1) & 0x7bef)
        };
        i = 1;
    }

    while i + 1 < len {
        // Both spans have matching 32-bit alignment and i is aligned after
        // the optional scalar head, so these two-word accesses are aligned.
        let src = unsafe { source_ptr.add(i).cast::<u32>().read() };
        let value = if over_black {
            (src >> 1) & HALF_MASK
        } else {
            let dst = unsafe { target_ptr.add(i).cast::<u32>().read() };
            ((src >> 1) & HALF_MASK) + ((dst >> 1) & HALF_MASK)
        };
        unsafe { target_ptr.add(i).cast::<u32>().write(value) };
        i += 2;
    }

    if i < len {
        let src = source[i];
        out[i] = if over_black {
            (src >> 1) & 0x7bef
        } else {
            ((src >> 1) & 0x7bef) + ((out[i] >> 1) & 0x7bef)
        };
    }
}

/// Cached, opaque controls for the PICO/GB/NES margins. Held-button changes
/// rerasterize only the widget that changed; visibility changes rebuild both
/// margins. Back buffers receive only the changed widget rectangles.
pub(super) struct GameMargins {
    /// (what is shown, buttons held, which buttons there are).
    state: Option<(Show, u16, Layout)>,
    #[cfg(feature = "ps1")]
    overlap: [alloc::vec::Vec<(u16, u16, u16)>; 10],
    /// The panel stretches the picture (`Display::present_lines_at`), so the buttons are in its
    /// lines too. Then `pixels` has those of `overlap`.
    lines: bool,
    #[cfg(feature = "ps1")]
    pixels: [alloc::vec::Vec<u16>; 10],
    #[cfg(feature = "ps1")]
    pub(super) dirty: bool,
    #[cfg(feature = "ps1")]
    bands: [(u32, u32); 2],
    left: alloc::vec::Vec<u16>,
    right: alloc::vec::Vec<u16>,
}

impl Default for GameMargins {
    fn default() -> Self {
        let side_pixels = (frame_ui::screens::gamepad::SIDE * Self::HEIGHT) as usize;
        Self {
            state: None,
            #[cfg(feature = "ps1")]
            overlap: Default::default(),
            lines: false,
            #[cfg(feature = "ps1")]
            pixels: Default::default(),
            #[cfg(feature = "ps1")]
            dirty: true,
            #[cfg(feature = "ps1")]
            bands: [(0, 0); 2],
            left: alloc::vec![0; side_pixels],
            right: alloc::vec![0; side_pixels],
        }
    }
}

impl GameMargins {
    const WIDTH: i32 = 1024;
    pub(super) const HEIGHT: i32 = 600;

    fn widgets(layout: Layout) -> &'static [(u16, Rect)] {
        use frame_ui::screens::gamepad::{A, B, DIAMOND_AREA, L2, R2, X, Y};
        const SNES: [(u16, Rect); 6] = {
            let [dpad, _, _, select, start, l, r] = ControlsOverlay::WIDGETS;
            // Six, with the four buttons as one.
            [dpad, ((A | B) as u16 | X | Y, DIAMOND_AREA), select, start, l, r]
        };
        const PS1: [(u16, Rect); 8] = {
            let [dpad, diamond, select, start, _, _] = SNES;
            [
                dpad, diamond, select, start,
                (L2, Rect::new(14, 144, 72, 74)),
                (frame_ui::screens::gamepad::L, Rect::new(102, 144, 72, 74)),
                (frame_ui::screens::gamepad::R, Rect::new(850, 144, 72, 74)),
                (R2, Rect::new(938, 144, 72, 74)),
            ]
        };
        match layout {
            Layout::Snes => &SNES,
            Layout::Ps1 => &PS1,
            _ => &ControlsOverlay::WIDGETS,
        }
    }

    pub(super) fn update(&mut self, show: Show, held: u16, layout: Layout, lines: bool) {
        #[cfg(feature = "ps1")]
        let previous = self.state.filter(|_| self.lines == lines);
        self.lines = lines;
        #[cfg(feature = "ps1")]
        if previous != Some((show, held, layout)) {
            self.dirty = true;
        }
        match self.state {
            Some((was, old_held, had)) if was == show && had == layout => {
                if show == Show::Controls {
                    for &(mask, rect) in Self::widgets(layout) {
                        if (old_held ^ held) & mask != 0 {
                            self.redraw_rect(rect, show, held, layout);
                        }
                    }
                }
            }
            // The menu comes or goes during play: redrawing both margins
            // held up the game for three frames.
            Some((was, _, had)) if Self::only_menu(was, show) && had == layout => {
                for rect in frame_ui::screens::gamepad::MENU {
                    self.redraw_rect(rect, show, held, layout);
                }
            }
            _ => self.redraw_all(show, held, layout),
        }
        #[cfg(feature = "ps1")]
        if layout == Layout::Ps1 && show != Show::Nothing {
            let changed = match previous {
                Some((was, old, Layout::Ps1)) if was == show => old ^ held,
                _ => {
                    for spans in &mut self.overlap {
                        spans.clear();
                    }
                    u16::MAX
                }
            };
            let menu = frame_ui::screens::gamepad::MENU.map(|rect| (0, rect));
            for (index, (mask, rect)) in Self::widgets(layout).iter().copied().chain(menu).enumerate() {
                if mask == 0 && changed != u16::MAX || mask != 0 && (show != Show::Controls || mask & changed == 0) {
                    continue;
                }
                let side = frame_ui::screens::gamepad::SIDE;
                let (strip, origin) = if rect.x < side {
                    (&self.left, Self::WIDTH - side)
                } else {
                    (&self.right, 0)
                };
                let spans = &mut self.overlap[index];
                spans.clear();
                let rect = turned(rect);
                let end = rect.right().min(912);
                if lines {
                    let pixels = &mut self.pixels[index];
                    pixels.clear();
                    for row in Self::line_rows(rect) {
                        let mut start = None;
                        for x in rect.x.max(112)..=end {
                            let pixel = if x < end { Self::line_pixel(strip, row, (x - origin) as usize) } else { 0 };
                            if pixel != 0 {
                                start.get_or_insert(x);
                                pixels.push(pixel);
                            } else if let Some(start) = start.take() {
                                spans.push((row as u16, start as u16, (x - start) as u16));
                            }
                        }
                    }
                    continue;
                }
                for row in rect.y..rect.bottom() {
                    let mut x = rect.x.max(112);
                    while x < end {
                        if strip[(row * side + x - origin) as usize] == 0 {
                            x += 1;
                            continue;
                        }
                        let start = x;
                        while x < end && strip[(row * side + x - origin) as usize] != 0 {
                            x += 1;
                        }
                        spans.push((row as u16, start as u16, (x - start) as u16));
                    }
                }
            }
        }
        #[cfg(feature = "ps1")]
        if layout == Layout::Ps1 && show != Show::Nothing && previous != Some((show, held, layout)) {
            self.bands = [(600, 0); 2];
            for &(row, x, _) in self.overlap.iter().flatten() {
                let (first, end) = &mut self.bands[usize::from(x >= 190)];
                *first = (*first).min(u32::from(row));
                *end = (*end).max(u32::from(row) + 1);
            }
        }
        self.state = Some((show, held, layout));
    }

    #[cfg(feature = "ps1")]
    pub(super) fn ps1_blends(&self) -> [platform::board::Blend; 2] {
        let side = frame_ui::screens::gamepad::SIDE as u32;
        let width = side - 112;
        let mut blocks = [platform::board::Blend::EMPTY; 2];
        let [right, left] = &mut blocks;
        for (block, strip, x, fg_x) in [
            (right, &self.right, 112, 112),
            (left, &self.left, 1024 - side, 0),
        ] {
            let (first, end) = self.bands[usize::from(x != 112)];
            *block = platform::board::Blend {
                fg: strip.as_ptr(), fg_pic_w: side, fg_x, x, y: first, w: width, h: end.saturating_sub(first),
            };
        }
        blocks
    }

    #[cfg(feature = "ps1")]
    pub(super) fn draw_ps1_overlap(&self, fb: &mut FrameBuffer<'_>) {
        let (target, stride) = fb.pixels_mut();
        let side = frame_ui::screens::gamepad::SIDE as usize;
        if self.lines {
            for (spans, pixels) in self.overlap.iter().zip(&self.pixels) {
                let mut pixels = pixels.as_slice();
                for &(row, x, len) in spans {
                    let to = usize::from(row) * stride + usize::from(x);
                    let (Some(out), Some((src, rest))) =
                        (target.get_mut(to..to + usize::from(len)), pixels.split_at_checked(usize::from(len)))
                    else {
                        break;
                    };
                    out.copy_from_slice(src);
                    pixels = rest;
                }
            }
            return;
        }
        for &(row, x, len) in self.overlap.iter().flatten() {
            let (row, x, len) = (row as usize, x as usize, len as usize);
            let (strip, origin) = if x < side { (&self.right, 0) } else { (&self.left, 1024 - side) };
            let from = row * side + x - origin;
            let to = row * stride + x;
            if let (Some(out), Some(src)) = (target.get_mut(to..to + len), strip.get(from..from + len)) {
                out.copy_from_slice(src);
            }
        }
    }

    fn redraw_all(&mut self, show: Show, held: u16, layout: Layout) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.left.fill(0);
        self.right.fill(0);
        Self::redraw_surface(&mut self.left, 0, Rect::new(0, 0, side, Self::HEIGHT), show, held, layout);
        Self::redraw_surface(&mut self.right, Self::WIDTH - side, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT), show, held, layout);
    }

    fn redraw_rect(&mut self, rect: Rect, show: Show, held: u16, layout: Layout) {
        let side = frame_ui::screens::gamepad::SIDE;
        if rect.x < side {
            Self::redraw_surface(&mut self.left, 0, rect, show, held, layout);
        } else {
            Self::redraw_surface(&mut self.right, Self::WIDTH - side, rect, show, held, layout);
        }
    }

    fn redraw_surface(surface: &mut [u16], x_origin: i32, rect: Rect, show: Show, held: u16, layout: Layout) {
        redraw_strip(surface, x_origin, rect, |c| crate::games::controls::draw(c, show, held, layout));
    }

    pub(super) fn copy_all(&self, fb: &mut FrameBuffer<'_>) {
        let side = frame_ui::screens::gamepad::SIDE;
        self.copy_rect(fb, Rect::new(0, 0, side, Self::HEIGHT));
        self.copy_rect(fb, Rect::new(Self::WIDTH - side, 0, side, Self::HEIGHT));
    }

    /// Whether only the menu differs between `was` and `show`.
    pub(super) fn only_menu(was: Show, show: Show) -> bool {
        was != Show::Controls && show != Show::Controls
    }

    pub(super) fn copy_menu(&self, fb: &mut FrameBuffer<'_>) {
        for rect in frame_ui::screens::gamepad::MENU {
            self.copy_rect(fb, rect);
        }
    }

    pub(super) fn copy_changed(&self, fb: &mut FrameBuffer<'_>, changed: u16) {
        let layout = self.state.map_or(Layout::Two, |(_, _, layout)| layout);
        for &(mask, rect) in Self::widgets(layout) {
            if changed & mask != 0 {
                self.copy_rect(fb, rect);
            }
        }
    }

    /// The lines of the picture that the panel stretches over the stored rows of `rect`.
    fn line_rows(rect: Rect) -> core::ops::Range<usize> {
        rect.y as usize * 2 / 5..(rect.bottom() as usize * 2).div_ceil(5)
    }

    /// A pixel of a line: the mean of those in the 2 or 3 rows of `strip` that it stands for. Black
    /// is left out, as the picture shows through it.
    fn line_pixel(strip: &[u16], line: usize, x: usize) -> u16 {
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let rows = (line * 5).div_ceil(2)..((line + 1) * 5).div_ceil(2);
        let all = rows.len();
        let (mut red, mut green, mut blue, mut n) = (0, 0, 0, 0);
        for pixel in rows.filter_map(|row| strip.get(row * side + x)).filter(|&&pixel| pixel != 0) {
            red += pixel >> 11;
            green += pixel >> 5 & 63;
            blue += pixel & 31;
            n += 1;
        }
        if usize::from(n) * 2 < all { 0 } else { (red / n) << 11 | (green / n) << 5 | blue / n }
    }

    fn copy_rect(&self, fb: &mut FrameBuffer<'_>, rect: Rect) {
        let (target, stride) = fb.pixels_mut();
        let side = frame_ui::screens::gamepad::SIDE as usize;
        let x_origin = if rect.x < side as i32 {
            0
        } else {
            Self::WIDTH - side as i32
        };
        let source_surface = if x_origin == 0 {
            &self.left
        } else {
            &self.right
        };
        // Both stored turned: the same stored rectangle in each.
        let stored = turned(rect);
        let source_x = (stored.x - (Self::WIDTH - x_origin - side as i32)) as usize;
        if self.lines {
            for row in Self::line_rows(stored) {
                let start = row * stride + stored.x as usize;
                let Some(out) = target.get_mut(start..start + rect.w as usize) else { break };
                for (x, out) in out.iter_mut().enumerate() {
                    *out = Self::line_pixel(source_surface, row, source_x + x);
                }
            }
            return;
        }
        for row in stored.y as usize..stored.bottom() as usize {
            let source = row * side + source_x;
            let destination = row * stride + stored.x as usize;
            let width = rect.w as usize;
            let (Some(out), Some(src)) = (target.get_mut(destination..destination + width), source_surface.get(source..source + width)) else {
                break;
            };
            out.copy_from_slice(src);
        }
    }
}
