// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.


use alloc::{boxed::Box, vec, vec::Vec};

use crate::arm7tdmi::memory::{Addr, BusIO};
use kameno_pie::{CLEAR, Line};

macro_rules! index2d {
    ($x:expr, $y:expr, $w:expr) => {
        $w * $y + $x
    };
    ($t:ty, $x:expr, $y:expr, $w:expr) => {
        ($w as $t) * ($y as $t) + ($x as $t)
    };
}

mod render;

/// Per-stage renderer cost (`--features render-profile`): cycles on the
/// host, instructions on RISC-V.
#[cfg(all(feature = "render-profile", target_has_atomic = "64"))]
pub static STAGE_CYCLES: [core::sync::atomic::AtomicU64; 2] = [const { core::sync::atomic::AtomicU64::new(0) }; 2];
#[cfg(all(feature = "render-profile", not(target_has_atomic = "64")))]
pub static STAGE_CYCLES: [core::sync::atomic::AtomicU32; 2] = [const { core::sync::atomic::AtomicU32::new(0) }; 2];

macro_rules! stage {
    ($index:expr, $call:expr) => {{
        #[cfg(feature = "render-profile")]
        let start = stage_counter();
        let result = $call;
        #[cfg(feature = "render-profile")]
        STAGE_CYCLES[$index].fetch_add(stage_counter().wrapping_sub(start) as _, core::sync::atomic::Ordering::Relaxed);
        result
    }};
}

/// The `render-profile` counter: time stamp cycles on the host, retired
/// instructions (`minstret`) on RISC-V.
#[cfg(feature = "render-profile")]
#[inline(always)]
fn stage_counter() -> u64 {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: reads the time stamp counter.
    return unsafe { core::arch::x86_64::_rdtsc() };
    #[cfg(target_arch = "riscv32")]
    {
        let n: u32;
        // SAFETY: reads a counter CSR; no side effects.
        unsafe { core::arch::asm!("csrr {0}, minstret", out(reg) n) };
        return u64::from(n);
    }
}

use render::{Point, text::Covered};
use sfx::Work;

mod rgb15;
mod sfx;
mod window;

pub use rgb15::Rgb15;
pub use window::*;

pub mod regs;
pub use regs::*;

#[allow(unused)]
pub mod consts {
    pub const VRAM_ADDR: u32 = 0x0600_0000;
    pub(super) const PAGE_PALRAM: usize = 5;
    pub(super) const PAGE_VRAM: usize = 6;
    pub(super) const PAGE_OAM: usize = 7;
    pub const VIDEO_RAM_SIZE: usize = 128 * 1024;
    pub const PALETTE_RAM_SIZE: usize = 1024;
    pub const OAM_SIZE: usize = 1024;

    pub const DISPLAY_WIDTH: usize = 240;
    pub const DISPLAY_HEIGHT: usize = 160;
    pub const VBLANK_LINES: usize = 68;

    pub(super) const CYCLES_PIXEL: usize = 4;
    pub(crate) const CYCLES_HDRAW: usize = 960 + 46;
    pub(super) const CYCLES_HBLANK: usize = 272 - 46;
    pub(super) const CYCLES_SCANLINE: usize = 1232;
    pub(super) const CYCLES_VDRAW: usize = 197120;
    pub(super) const CYCLES_VBLANK: usize = 83776;

    pub const CYCLES_FULL_REFRESH: usize = 280896;

    pub const TILE_SIZE: u32 = 0x20;

    pub(super) const VRAM_OBJ_TILES_START_TEXT: u32 = 0x1_0000;
    pub(super) const VRAM_OBJ_TILES_START_BITMAP: u32 = 0x1_4000;
}
pub use self::consts::*;

#[derive(Debug, Copy, Clone)]
pub enum PixelFormat {
    BPP4 = 0,
    BPP8 = 1,
}

#[derive(Debug, Default, Copy, Clone)]
pub struct AffineMatrix {
    pub pa: i32,
    pub pb: i32,
    pub pc: i32,
    pub pd: i32,
}

#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub struct BgAffine {
    pub pa: i16, // dx
    pub pb: i16, // dmx
    pub pc: i16, // dy
    pub pd: i16, // dmy
    pub x: i32,
    pub y: i32,
    pub internal_x: i32,
    pub internal_y: i32,
}

/// The front-most object pixel at a column, in one word to store at once:
/// its color, priority (from bit 16) and whether it is see-through (bit 24).
#[derive(Copy, Clone, Default)]
pub(super) struct ObjPixel(u32);

impl ObjPixel {
    #[inline(always)]
    pub(super) const fn new(color: u16, priority: u8, alpha: bool) -> Self {
        Self(color as u32 | (priority as u32 & 3) << 16 | (alpha as u32) << 24)
    }

    /// This pixel in another color.
    #[inline(always)]
    pub(super) const fn colored(self, color: u16) -> Self {
        Self(self.0 & !0xffff | color as u32)
    }

    #[inline(always)]
    pub(super) const fn color(self) -> u16 {
        self.0 as u16
    }

    #[inline(always)]
    pub(super) const fn priority(self) -> u8 {
        (self.0 >> 16) as u8 & 3
    }

    #[inline(always)]
    pub(super) const fn alpha(self) -> bool {
        self.0 >> 24 != 0
    }
}

/// Where line `y`'s pixels go: its frame buffer row, or the single row
/// buffer when drawing a line at a time.
pub(super) fn output_row<'a>(
    frame: &'a mut [u16],
    row: &'a mut Line,
    row_only: bool,
    y: usize,
) -> &'a mut [u16] {
    if row_only {
        kameno_pie::flat_mut(row)
    } else {
        frame.get_mut(y * DISPLAY_WIDTH..(y + 1) * DISPLAY_WIDTH).unwrap_or_default()
    }
}

/// Palette RAM as 512 little-endian 15-bit colors: backgrounds, then
/// objects. Kept as halfwords, since drawing reads whole colors.
#[derive(Clone)]
pub struct Palette {
    colors: Box<[u16; 512]>,
    /// The background colors as the vector loops look them up: in words, less
    /// the unused top bit, [`CLEAR`] for pixel value 0. For 4-bit pixels (in
    /// banks of 16), then for 8-bit ones.
    looked_up: Box<[[u32; 256]; 2]>,
}

impl Palette {
    fn new() -> Self {
        let mut palette = Self { colors: Box::new([0; 512]), looked_up: Box::new([[0; 256]; 2]) };
        palette.clear();
        palette
    }

    /// Color `index` (0..512), without the unused top bit.
    #[inline(always)]
    pub fn color(&self, index: usize) -> u16 {
        self.colors[index & 511] & 0x7fff
    }

    /// The objects' colors, as they are in palette RAM.
    #[inline(always)]
    fn objects(&self) -> &[u16; 256] {
        let [_, objects] = self.colors.as_chunks::<256>().0 else { return &[0; 256] };
        objects
    }

    fn read_8(&self, addr: u32) -> u8 {
        (self.colors[(addr as usize >> 1) & 511] >> ((addr & 1) * 8)) as u8
    }

    // Not inlined into the memory bus, whose code is in scarce internal RAM.
    #[inline(never)]
    fn write_16(&mut self, addr: u32, value: u16) {
        let index = (addr as usize >> 1) & 511;
        self.colors[index] = value;
        let [banks, whole] = &mut *self.looked_up;
        if let (Some(bank), Some(whole)) = (banks.get_mut(index), whole.get_mut(index)) {
            let color = u32::from(value & 0x7fff);
            *bank = if index % 16 == 0 { u32::from(CLEAR) } else { color };
            *whole = if index == 0 { u32::from(CLEAR) } else { color };
        }
    }

    fn copy_from(&mut self, from: &Self) {
        *self.colors = *from.colors;
        *self.looked_up = *from.looked_up;
    }

    pub(crate) fn clear(&mut self) {
        for index in 0..512 {
            self.write_16(index * 2, 0);
        }
    }
}

/// PPU registers that shape a scanline. The renderer receives a copy at
/// each visible line, so it can run apart from the CPU.
#[derive(Clone, Copy, PartialEq)]
pub struct LineRegisters {
    pub vcount: u32,
    pub dispcnt: DisplayControl,
    pub bgcnt: [BgControl; 4],
    pub bg_vofs: [u16; 4],
    pub bg_hofs: [u16; 4],
    pub bg_aff: [BgAffine; 2],
    pub win0: Window,
    pub win1: Window,
    pub winout_flags: WindowFlags,
    pub winobj_flags: WindowFlags,
    pub mosaic: RegMosaic,
    pub bldcnt: BlendControl,
    pub bldalpha: BlendAlpha,
    pub bldy: u16,
}

impl LineRegisters {
    /// Write the I/O register at `offset`, BG0CNT (0x008) to BLDY (0x054).
    #[inline(always)]
    pub(crate) fn write(&mut self, offset: u32, value: u16) {
        match offset {
            0x008..=0x00e => self.bgcnt[(offset as usize - 8) / 2].write(value),
            0x010..=0x01e => {
                let bg = (offset as usize - 0x10) / 4;
                let scroll = if offset & 2 == 0 {
                    &mut self.bg_hofs
                } else {
                    &mut self.bg_vofs
                };
                scroll[bg] = value & 0x01ff;
            }
            0x020..=0x03e => {
                let bg = &mut self.bg_aff[(offset as usize - 0x20) / 16];
                match offset & 0xf {
                    0 => bg.pa = value as i16,
                    2 => bg.pb = value as i16,
                    4 => bg.pc = value as i16,
                    6 => bg.pd = value as i16,
                    reg => {
                        let (reference, internal) = if reg < 12 {
                            (&mut bg.x, &mut bg.internal_x)
                        } else {
                            (&mut bg.y, &mut bg.internal_y)
                        };
                        let combined = if reg & 2 == 0 {
                            (*reference & !0xffff) | i32::from(value)
                        } else {
                            let high = (i32::from(value & 0x0fff) << 20) >> 4;
                            (*reference & 0xffff) | high
                        };
                        (*reference, *internal) = (combined, combined);
                    }
                }
            }
            0x040 | 0x042 => {
                let window = if offset == 0x040 {
                    &mut self.win0
                } else {
                    &mut self.win1
                };
                [window.right, window.left] = value.to_le_bytes();
            }
            0x044 | 0x046 => {
                let window = if offset == 0x044 {
                    &mut self.win0
                } else {
                    &mut self.win1
                };
                [window.bottom, window.top] = value.to_le_bytes();
            }
            0x048 => {
                self.win0.flags = WindowFlags::from_bits_truncate(value & 0xff);
                self.win1.flags = WindowFlags::from_bits_truncate(value >> 8);
            }
            0x04a => {
                self.winout_flags = WindowFlags::from_bits_truncate(value & 0xff);
                self.winobj_flags = WindowFlags::from_bits_truncate(value >> 8);
            }
            0x04c => self.mosaic.0 = value,
            0x050 => self.bldcnt.write(value),
            0x052 => self.bldalpha.write(value),
            0x054 => self.bldy = (value & 31).min(16),
            _ => {}
        }
    }

    /// Copy `from` a word at a time. A plain assignment calls `memcpy` or
    /// `memmove`, which are byte loops in the ESP32-P4's ROM, and this runs
    /// for every line twice (recording and drawing). Volatile accesses keep
    /// the loop from being turned back into that call.
    ///
    /// Returns a fingerprint of the registers: always different if one word
    /// differs, and otherwise all but certainly (one chance in 2^32).
    #[inline(always)]
    fn copy_from(&mut self, from: &Self) -> u32 {
        const WORDS: usize = core::mem::size_of::<LineRegisters>() / 4;
        // Its fields' sizes add up to 152: no padding, every byte is
        // initialized. 4-aligned for `bg_aff`.
        const _: () = assert!(
            core::mem::size_of::<LineRegisters>() == 152 && core::mem::align_of::<LineRegisters>() >= 4
        );
        let to = (self as *mut Self).cast::<u32>();
        let from = (from as *const Self).cast::<u32>();
        let mut print = 0u32;
        for word in 0..WORDS {
            // SAFETY: both point to a whole, 4-aligned `LineRegisters`
            // without padding (see the assertion), distinct since `self` is
            // borrowed mutably; the words written are valid registers.
            let value = unsafe { from.add(word).read_volatile() };
            unsafe { to.add(word).write_volatile(value) };
            print = (print ^ value).wrapping_mul(0x9e37_79b1);
        }
        print
    }
}

/// Video memory and the scanline renderer.
pub struct Renderer {
    pub regs: LineRegisters,
    pub palette_ram: Palette,
    pub vram: Box<[u8]>,
    pub oam: Box<[u8]>,
    /// The line's object pixels, where `obj_shown` has any.
    obj_buffer: Box<[ObjPixel; DISPLAY_WIDTH]>,
    obj_shown: Covered,
    /// Where the objects of each priority are, those behind others included.
    obj_priorities: [Covered; 4],
    /// The pixels in the object window.
    obj_window: Covered,
    pub(super) frame_buffer: Box<[u16]>,
    /// The current line, when drawing a line at a time into a caller's
    /// buffer (`row_only`), so the full frame buffer is not touched.
    pub(super) row: Box<Line>,
    /// Lines that [`compose_scanline`](Self::compose_scanline) works on.
    work: Box<Work>,
    pub(super) row_only: bool,
    pub(super) bg_line: Box<[[Rgb15; DISPLAY_WIDTH]; 4]>,
    /// A semi-transparent object may show on this line.
    pub(super) alpha_objects: bool,
    /// Per line, the objects that cover it, when OAM is fixed for the frame.
    pub(super) obj_line_masks: Option<Box<[u128; DISPLAY_HEIGHT]>>,
}

/// Where visible scanlines are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    /// At each line's end of HDraw, from live video memory.
    Inline,
    /// Recorded per line and drawn later by a [`FrameRenderer`], which may
    /// run on another core. Video memory reaches it at the end of the frame.
    Deferred,
    /// Not drawn; emulation is unchanged.
    Skip,
}

/// Display timing, status and registers; owns the [`Renderer`].
pub struct Gpu {
    event: VideoEvent,
    pub(crate) mode: RenderMode,
    pub dispstat: DisplayStatus,
    pub regs: LineRegisters,
    pub renderer: Renderer,
    /// Deferred mode: this frame's line registers and palette snapshots.
    recording: FrameLines,
    /// VRAM pages (1 KiB) and OAM written since the last hand-off.
    vram_dirty: u128,
    oam_dirty: bool,
    /// Visible lines drawn or recorded so far; tags palette writes.
    lines_seen: u32,
    /// The renderer's palette must be copied whole at the next hand-off.
    palette_unsynced: bool,
    /// Something the picture depends on (video memory, line registers)
    /// changed since the last hand-off. Writes of the value already there
    /// count as no change.
    picture_changed: bool,
    /// Fingerprint of each line's registers in the previous frame.
    last_lines: Box<[u32]>,
    /// Per renderer slot: what the slot missed while the other one took
    /// frames.
    owed: [Owed; 2],
}

/// What a renderer slot missed while frames went to the other one.
struct Owed {
    vram: u128,
    oam: bool,
    palette: bool,
    /// Palette writes of the frames handed to the other slot. They are
    /// older than any frame this slot gets next, so they apply before its
    /// line 0.
    palette_writes: Vec<(u32, u16, u16)>,
}

impl Owed {
    /// A renderer that has never had a frame needs everything.
    fn everything() -> Self {
        Owed { vram: u128::MAX, oam: true, palette: true, palette_writes: Vec::new() }
    }
}

/// Missed palette writes kept per slot before falling back to a whole
/// palette copy (a slot that is never used would otherwise grow without
/// bound).
const OWED_PALETTE_WRITES_MAX: usize = 1024;

/// What a [`FrameRenderer`] needs for one frame besides video memory.
struct FrameLines {
    lines: Box<[LineRegisters; DISPLAY_HEIGHT]>,
    /// The `lines_seen` count at this frame's line 0.
    first_line: u32,
    /// Palette writes since the last hand-off, in order, as (count of
    /// visible lines before the write, index, color). A write applies from
    /// the line with that count onward, so raster palette effects survive
    /// without copying the whole palette per line.
    palette_writes: Vec<(u32, u16, u16)>,
    /// Writes already applied by the renderer.
    applied: usize,
}

impl FrameLines {
    fn new(regs: LineRegisters) -> Self {
        Self {
            // Built on the heap: the array is too large for small task stacks.
            lines: vec![regs; DISPLAY_HEIGHT].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()),
            first_line: 0,
            palette_writes: Vec::new(),
            applied: 0,
        }
    }
}

/// Draws whole frames from what a [`Gpu`] in [`RenderMode::Deferred`]
/// recorded, with its own copy of video memory.
pub struct FrameRenderer {
    renderer: Renderer,
    frame: FrameLines,
    /// Which of a GPU's two renderer slots this is: the GPU tracks what
    /// each slot has missed, so two renderers can take turns.
    slot: usize,
}

impl FrameRenderer {
    pub fn new() -> Self {
        let renderer = Renderer::new(Gpu::initial_registers());
        let frame = FrameLines::new(renderer.regs);
        Self { renderer, frame, slot: 0 }
    }

    /// A second renderer for the same GPU, to draw one frame while the
    /// first draws another.
    pub fn second() -> Self {
        Self { slot: 1, ..Self::new() }
    }

    /// Draw the frame handed over last; read it with [`frame`](Self::frame).
    pub fn render(&mut self) {
        self.renderer.row_only = false;
        self.render_lines(0..DISPLAY_HEIGHT);
    }

    /// Draw some lines of the frame handed over last, in order, so the work
    /// can be split up. Lines must be drawn from 0 upward.
    pub fn render_lines(&mut self, lines: core::ops::Range<usize>) {
        for line in lines {
            if line == 0 {
                self.renderer.update_obj_lines();
            }
            let Some(regs) = self.frame.lines.get(line) else { break };
            // Apply the palette writes made before this line was drawn.
            let at = self.frame.first_line.wrapping_add(line as u32);
            let pending = self.frame.palette_writes.get(self.frame.applied..).unwrap_or_default();
            let due = pending.iter().take_while(|&&(when, _, _)| when.wrapping_sub(at) as i32 <= 0).count();
            for &(_, index, color) in pending.iter().take(due) {
                self.renderer.palette_ram.write_16(u32::from(index) * 2, color);
            }
            self.frame.applied += due;
            self.renderer.regs.copy_from(regs);
            self.renderer.render_scanline();
        }
    }

    /// Draw one line like [`render_lines`](Self::render_lines) and return it
    /// (RGB555, red in the low bits) instead of keeping it.
    pub fn render_row(&mut self, line: usize) -> &Line {
        // One row buffer stays in the cache; the full frame buffer is skipped.
        self.renderer.row_only = true;
        self.render_lines(line..line + 1);
        &self.renderer.row
    }

    /// 240×160 pixels, RGB555 with red in the low bits.
    pub fn frame(&self) -> &[u16] {
        &self.renderer.frame_buffer
    }
}

impl Default for FrameRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
enum VideoEvent {
    HDraw,
    HBlank,
}

/// Effects of the next scanline transition, consumed by the machine bus.
#[derive(Clone, Copy, Debug)]
pub struct VideoTiming {
    pub next_cycles: usize,
    pub irq_mask: u16,
    pub hblank_dma: bool,
    pub vblank_dma: bool,
    pub frame_ready: bool,
}

impl Default for Gpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Gpu {
    fn initial_registers() -> LineRegisters {
        LineRegisters {
            vcount: 0,
            dispcnt: DisplayControl::from(0x80),
            bgcnt: Default::default(),
            bg_vofs: [0; 4],
            bg_hofs: [0; 4],
            bg_aff: [BgAffine::default(); 2],
            win0: Window::default(),
            win1: Window::default(),
            winout_flags: WindowFlags::from(0),
            winobj_flags: WindowFlags::from(0),
            mosaic: RegMosaic(0),
            bldcnt: BlendControl::default(),
            bldalpha: BlendAlpha::default(),
            bldy: 0,
        }
    }

    pub fn new() -> Self {
        let regs = Self::initial_registers();
        Gpu {
            event: VideoEvent::HDraw,
            mode: RenderMode::Inline,
            dispstat: Default::default(),
            regs,
            renderer: Renderer::new(regs),
            recording: FrameLines::new(regs),
            vram_dirty: u128::MAX,
            oam_dirty: true,
            lines_seen: 0,
            palette_unsynced: true,
            picture_changed: true,
            last_lines: alloc::vec![0; DISPLAY_HEIGHT].into_boxed_slice(),
            owed: [Owed::everything(), Owed::everything()],
        }
    }

    /// Bring `target` up to the frame that just ended: copy the video
    /// memory written since the last hand-off and swap in the recorded
    /// lines. Call at the end of each frame in [`RenderMode::Deferred`].
    pub fn hand_off(&mut self, target: &mut FrameRenderer) {
        self.picture_changed = false;
        let (slot, other) = (target.slot & 1, !target.slot & 1);
        let dirty = core::mem::take(&mut self.vram_dirty);
        self.owed[other].vram |= dirty;
        let mut pages = dirty | core::mem::take(&mut self.owed[slot].vram);
        while pages != 0 {
            let page = pages.trailing_zeros() as usize;
            pages &= pages - 1;
            let range = page * 1024..(page + 1) * 1024;
            if let (Some(to), Some(from)) = (target.renderer.vram.get_mut(range.clone()), self.renderer.vram.get(range)) {
                to.copy_from_slice(from);
            }
        }
        let oam = core::mem::take(&mut self.oam_dirty);
        self.owed[other].oam |= oam;
        if oam | core::mem::take(&mut self.owed[slot].oam) {
            target.renderer.oam.copy_from_slice(&self.renderer.oam);
        }
        let unsynced = core::mem::take(&mut self.palette_unsynced);
        let other_owed = &mut self.owed[other];
        other_owed.palette |= unsynced || other_owed.palette_writes.len() + self.recording.palette_writes.len() > OWED_PALETTE_WRITES_MAX;
        if other_owed.palette {
            other_owed.palette_writes.clear();
        } else {
            other_owed.palette_writes.extend_from_slice(&self.recording.palette_writes);
        }
        let owed = &mut self.owed[slot];
        if unsynced | core::mem::take(&mut owed.palette) {
            target.renderer.palette_ram.copy_from(&self.renderer.palette_ram);
            self.recording.palette_writes.clear();
            owed.palette_writes.clear();
        } else if !owed.palette_writes.is_empty() {
            // The writes this slot missed go first: they are older.
            owed.palette_writes.extend_from_slice(&self.recording.palette_writes);
            core::mem::swap(&mut owed.palette_writes, &mut self.recording.palette_writes);
            owed.palette_writes.clear();
        }
        core::mem::swap(&mut self.recording, &mut target.frame);
        target.frame.applied = 0;
        self.recording.palette_writes.clear();
    }

    pub(crate) fn set_mode(&mut self, mode: RenderMode) {
        if mode != self.mode {
            // A renderer starting now needs the whole palette once.
            self.palette_unsynced = true;
            self.picture_changed = true;
        }
        self.mode = mode;
    }

    /// Clear palette RAM (the BIOS's RAM reset).
    pub(crate) fn clear_palette(&mut self) {
        self.renderer.palette_ram.clear();
        self.palette_unsynced = true;
        self.picture_changed = true;
    }

    /// Clear video RAM and OAM (the BIOS's RAM reset).
    pub(crate) fn clear_vram_and_oam(&mut self, vram: bool, oam: bool) {
        if vram {
            self.renderer.vram.fill(0);
            self.vram_dirty = u128::MAX;
        }
        if oam {
            self.renderer.oam.fill(0);
            self.oam_dirty = true;
        }
        self.picture_changed |= vram || oam;
    }

    /// Whether the frame that just ended can look different from the one
    /// last handed off (see [`hand_off`](Self::hand_off)). If not, the
    /// picture already drawn for that one is this frame's too.
    pub fn picture_changed(&self) -> bool {
        self.picture_changed
    }

    /// Store a palette entry, logging it for a deferred renderer if it
    /// changes.
    fn write_palette(&mut self, addr: u32, value: u16) {
        if self.renderer.palette_ram.colors[(addr as usize >> 1) & 511] != value {
            self.picture_changed = true;
            self.log_palette(addr, value);
            self.renderer.palette_ram.write_16(addr & 0x3fe, value);
        }
    }

    /// Store a halfword of video RAM at `ofs`, marking its page if it
    /// changes.
    pub(crate) fn write_vram(&mut self, ofs: u32, value: u16) {
        if self.renderer.vram.read_16(ofs) != value {
            self.vram_dirty |= 1 << (ofs >> 10);
            self.picture_changed = true;
            self.renderer.vram.write_16(ofs, value);
        }
    }

    /// Store one unpacked byte of video RAM at `ofs`.
    pub(crate) fn unpack_byte(&mut self, ofs: u32, value: u8) {
        if let Some(byte) = self.renderer.vram.get_mut(ofs as usize)
            && *byte != value
        {
            *byte = value;
            self.vram_dirty |= 1 << (ofs >> 10);
            self.picture_changed = true;
        }
    }

    /// Repeat the `count` (not 0) bytes from `back` bytes before `ofs` at
    /// `ofs`, one after the other: they may overlap.
    pub(crate) fn unpack_run(&mut self, ofs: u32, back: u32, count: u32) {
        let (start, end) = ((ofs - back) as usize, (ofs + count) as usize);
        let Some(bytes) = self.renderer.vram.get_mut(start..end) else {
            return;
        };
        let mut changed = 0;
        for at in back as usize..bytes.len() {
            let byte = bytes[at - back as usize];
            changed |= bytes[at] ^ byte;
            bytes[at] = byte;
        }
        if changed != 0 {
            self.vram_dirty |= 1 << (ofs >> 10) | 1 << ((ofs + count - 1) >> 10);
            self.picture_changed = true;
        }
    }

    /// Fill `bytes` bytes of VRAM from offset `start` (below the mirrored
    /// top, 0x18000) with `value`'s little-endian bytes repeated, as that
    /// many writes of it would.
    pub(crate) fn fill_vram(&mut self, start: u32, bytes: u32, value: u32) {
        // The byte for each offset modulo 4: offset `start` gets the first.
        let pattern = value.rotate_left(8 * (start & 3)).to_le_bytes();
        let (start, end) = (start as usize, (start + bytes) as usize);
        let mut at = start;
        while at < end {
            let page_end = (((at >> 10) + 1) << 10).min(end);
            if let Some(run) = self.renderer.vram.get_mut(at..page_end) {
                // Whole aligned words word by word (pages start aligned).
                let word = u32::from_ne_bytes(pattern);
                // SAFETY: any four bytes are a `u32`.
                let changed = if at % 4 == 0
                    && let ([], words, []) = unsafe { run.align_to_mut::<u32>() }
                {
                    let changed = words.iter().any(|&w| w != word);
                    if changed {
                        words.fill(word);
                    }
                    changed
                } else {
                    let changed = run.iter().enumerate().any(|(i, &byte)| byte != pattern[(at + i) % 4]);
                    if changed {
                        for (i, byte) in run.iter_mut().enumerate() {
                            *byte = pattern[(at + i) % 4];
                        }
                    }
                    changed
                };
                if changed {
                    self.vram_dirty |= 1 << (at >> 10);
                    self.picture_changed = true;
                }
            }
            at = page_end;
        }
    }

    /// Record a palette write for a deferred renderer.
    fn log_palette(&mut self, addr: u32, value: u16) {
        if self.mode == RenderMode::Deferred {
            let index = ((addr >> 1) & 511) as u16;
            self.recording.palette_writes.push((self.lines_seen, index, value));
        }
    }

    /// The registers for this line, recorded or drawn per the mode.
    fn draw_line(&mut self) {
        match self.mode {
            RenderMode::Inline => {
                self.renderer.regs = self.regs;
                self.renderer.render_scanline();
            }
            RenderMode::Deferred => {
                let line = self.regs.vcount as usize;
                if line == 0 {
                    self.recording.first_line = self.lines_seen;
                }
                if let (Some(slot), Some(last)) = (self.recording.lines.get_mut(line), self.last_lines.get_mut(line)) {
                    let print = slot.copy_from(&self.regs);
                    self.picture_changed |= core::mem::replace(last, print) != print;
                }
                self.lines_seen = self.lines_seen.wrapping_add(1);
            }
            RenderMode::Skip => {}
        }
    }

    #[inline]
    pub fn write_dispcnt(&mut self, value: u16) {
        self.regs.dispcnt.write(value);
    }

    /// Start of object tiles in VRAM: bitmap modes keep the low 80 KiB.
    fn obj_tiles_start(&self) -> u32 {
        if self.regs.dispcnt.mode >= 3 { VRAM_OBJ_TILES_START_BITMAP } else { VRAM_OBJ_TILES_START_TEXT }
    }

    pub fn skip_bios(&mut self) {
        for affine in &mut self.regs.bg_aff {
            affine.pa = 0x100;
            affine.pb = 0;
            affine.pc = 0;
            affine.pd = 0x100;
        }
    }

    pub fn get_frame_buffer(&self) -> &[u16] {
        &self.renderer.frame_buffer
    }

    pub fn initial_event_cycles(&self) -> usize {
        CYCLES_HDRAW
    }

    /// Whether the end of this HBlank (the next line's start) can wait:
    /// it raises no interrupt, starts no DMA and ends no frame, so only a
    /// read of DISPSTAT or VCOUNT can see when it happens.
    pub(crate) fn line_end_quiet(&self) -> bool {
        let next = self.regs.vcount as usize + 1;
        matches!(self.event, VideoEvent::HBlank)
            && next != DISPLAY_HEIGHT
            && next < DISPLAY_HEIGHT + VBLANK_LINES
            && !(self.dispstat.vcount_irq_enable && next == self.dispstat.vcount_setting)
    }

    pub fn advance(&mut self) -> VideoTiming {
        let mut effects = VideoTiming {
            next_cycles: 0,
            irq_mask: 0,
            hblank_dma: false,
            vblank_dma: false,
            frame_ready: false,
        };
        match self.event {
            VideoEvent::HDraw => {
                if (self.regs.vcount as usize) < DISPLAY_HEIGHT {
                    self.draw_line();
                    for bg in &mut self.regs.bg_aff {
                        bg.internal_x += i32::from(bg.pb);
                        bg.internal_y += i32::from(bg.pd);
                    }
                    effects.hblank_dma = true;
                }
                self.dispstat.hblank_flag = true;
                if self.dispstat.hblank_irq_enable {
                    effects.irq_mask |= 1 << 1;
                }
                self.event = VideoEvent::HBlank;
                effects.next_cycles = CYCLES_HBLANK;
            }
            VideoEvent::HBlank => {
                let line = (self.regs.vcount as usize + 1) % (DISPLAY_HEIGHT + VBLANK_LINES);
                self.regs.vcount = line as u32;
                self.dispstat.hblank_flag = false;
                self.dispstat.vcount_flag = line == self.dispstat.vcount_setting;
                if self.dispstat.vcount_flag && self.dispstat.vcount_irq_enable {
                    effects.irq_mask |= 1 << 2;
                }
                if line == DISPLAY_HEIGHT {
                    self.dispstat.vblank_flag = true;
                    for bg in &mut self.regs.bg_aff {
                        (bg.internal_x, bg.internal_y) = (bg.x, bg.y);
                    }
                    if self.dispstat.vblank_irq_enable {
                        effects.irq_mask |= 1;
                    }
                    effects.vblank_dma = true;
                    effects.frame_ready = true;
                } else if line == DISPLAY_HEIGHT + VBLANK_LINES - 1 {
                    self.dispstat.vblank_flag = false;
                }
                self.event = VideoEvent::HDraw;
                effects.next_cycles = CYCLES_HDRAW;
            }
        }
        effects
    }
}

impl Renderer {
    fn new(regs: LineRegisters) -> Self {
        Renderer {
            regs,
            palette_ram: Palette::new(),
            vram: vec![0; VIDEO_RAM_SIZE].into_boxed_slice(),
            oam: vec![0; OAM_SIZE].into_boxed_slice(),
            obj_buffer: Box::new([ObjPixel::default(); DISPLAY_WIDTH]),
            obj_shown: Covered::new(),
            obj_priorities: [Covered::new(); 4],
            obj_window: Covered::new(),
            frame_buffer: vec![0; DISPLAY_WIDTH * DISPLAY_HEIGHT].into_boxed_slice(),
            row: Box::new(kameno_pie::ZERO),
            work: Box::new(Work::new()),
            row_only: false,
            bg_line: Box::new([[Rgb15::TRANSPARENT; DISPLAY_WIDTH]; 4]),
            alpha_objects: false,
            obj_line_masks: None,
        }
    }

    /// Start of object tiles in VRAM: bitmap modes keep the low 80 KiB.
    fn obj_tiles_start(&self) -> u32 {
        if self.regs.dispcnt.mode >= 3 { VRAM_OBJ_TILES_START_BITMAP } else { VRAM_OBJ_TILES_START_TEXT }
    }

    /// helper method that reads the palette index from a base address and x + y
    pub fn read_pixel_index(&mut self, addr: u32, x: u32, y: u32, format: PixelFormat) -> usize {
        match format {
            PixelFormat::BPP4 => self.read_pixel_index_bpp4(addr, x, y),
            PixelFormat::BPP8 => self.read_pixel_index_bpp8(addr, x, y),
        }
    }

    #[inline]
    pub fn read_pixel_index_bpp4(&mut self, addr: u32, x: u32, y: u32) -> usize {
        let ofs = addr + index2d!(u32, x / 2, y, 4);
        let ofs = ofs as usize;
        let byte = self.vram.read_8(ofs as u32);
        if x & 1 != 0 {
            (byte >> 4) as usize
        } else {
            (byte & 0xf) as usize
        }
    }

    #[inline]
    pub fn read_pixel_index_bpp8(&mut self, addr: u32, x: u32, y: u32) -> usize {
        let ofs = addr;
        self.vram.read_8(ofs + index2d!(u32, x, y, 8)) as usize
    }

    #[inline(always)]
    pub fn get_palette_color(&mut self, index: u32, palette_bank: u32, offset: u32) -> Rgb15 {
        if index == 0 || (palette_bank != 0 && index.is_multiple_of(16)) {
            return Rgb15::TRANSPARENT;
        }
        Rgb15(self.palette_ram.color(((offset + 2 * index + 0x20 * palette_bank) >> 1) as usize))
    }

    pub fn get_ref_point(&self, bg: usize) -> Point {
        assert!(bg == 2 || bg == 3);
        (
            self.regs.bg_aff[bg - 2].internal_x,
            self.regs.bg_aff[bg - 2].internal_y,
        )
    }

    fn render_scanline(&mut self) {
        if self.regs.dispcnt.force_blank {
            output_row(&mut self.frame_buffer, &mut self.row, self.row_only, self.regs.vcount as usize).fill(Rgb15::WHITE.0);
            return;
        }

        if self.regs.dispcnt.enable_obj {
            stage!(0, self.render_objs());
        }
        let affine = &self.regs.bg_aff[0];
        if self.regs.dispcnt.mode == 3
            && self.regs.dispcnt.enable_bg[2]
            && !self.regs.dispcnt.enable_obj
            && !self.regs.dispcnt.is_using_windows()
            && self.regs.bldcnt.mode == BlendMode::BldNone
            && affine.pa == 0x100
            && affine.pc == 0
            && affine.internal_x == 0
            && (0..DISPLAY_HEIGHT as i32).contains(&(affine.internal_y >> 8))
        {
            let source = (affine.internal_y as usize >> 8) * DISPLAY_WIDTH * 2;
            let row = &self.vram[source..source + DISPLAY_WIDTH * 2];
            for (pixel, bytes) in output_row(&mut self.frame_buffer, &mut self.row, self.row_only, self.regs.vcount as usize)
                .iter_mut()
                .zip(row.as_chunks::<2>().0)
            {
                *pixel = u16::from_le_bytes(*bytes) & 0x7fff;
            }
            return;
        }
        match self.regs.dispcnt.mode {
            0..=5 if !self.horizontal_mosaic() => stage!(1, self.compose_scanline()),
            0..=5 => stage!(1, self.layer_scanline()),
            _ => self.finalize_scanline(1, 0),
        }
        // self.mosaic_sfx();
    }

}

impl BusIO for Gpu {
    fn read_8(&mut self, addr: Addr) -> u8 {
        let page = (addr >> 24) as usize;
        match page {
            PAGE_PALRAM => self.renderer.palette_ram.read_8(addr & 0x3ff),
            PAGE_VRAM => {
                // complicated
                let mut ofs = addr & ((VIDEO_RAM_SIZE as u32) - 1);
                if ofs >= 0x18000 {
                    ofs -= 0x8000;
                }
                self.renderer.vram.read_8(ofs)
            }
            PAGE_OAM => self.renderer.oam.read_8(addr & 0x3ff),
            _ => unreachable!(),
        }
    }

    fn read_16(&mut self, addr: Addr) -> u16 {
        if (addr >> 24) as usize != PAGE_VRAM {
            return self.default_read_16(addr);
        }
        let mut ofs = addr & ((VIDEO_RAM_SIZE as u32) - 1);
        if ofs >= 0x18000 {
            ofs -= 0x8000;
        }
        self.renderer.vram.read_16(ofs)
    }

    fn write_16(&mut self, addr: Addr, value: u16) {
        let page = (addr >> 24) as usize;
        match page {
            PAGE_PALRAM => self.write_palette(addr, value),
            PAGE_VRAM => {
                let mut ofs = addr & ((VIDEO_RAM_SIZE as u32) - 1);
                if ofs >= 0x18000 {
                    ofs -= 0x8000;
                }
                self.write_vram(ofs, value);
            }
            PAGE_OAM => {
                if self.renderer.oam.read_16(addr & 0x3fe) != value {
                    self.oam_dirty = true;
                    self.picture_changed = true;
                    self.renderer.oam.write_16(addr & 0x3fe, value)
                }
            }
            _ => unreachable!(),
        }
    }

    fn write_8(&mut self, addr: Addr, value: u8) {
        fn expand_value(value: u8) -> u16 {
            (value as u16) * 0x101
        }

        let page = (addr >> 24) as usize;
        match page {
            PAGE_PALRAM => self.write_palette(addr, expand_value(value)),
            PAGE_VRAM => {
                let mut ofs = addr & ((VIDEO_RAM_SIZE as u32) - 1);
                if ofs >= 0x18000 {
                    ofs -= 0x8000;
                }
                if ofs < self.obj_tiles_start() {
                    self.write_vram(ofs & !1, expand_value(value));
                }
            }
            PAGE_OAM => { /* OAM can't be written with 8bit store */ }
            _ => unreachable!(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette write in a frame handed to one renderer reaches the other
    /// renderer with its next frame.
    #[test]
    fn two_renderers_each_get_every_palette_write() {
        let mut gpu = Gpu::new();
        gpu.set_mode(RenderMode::Deferred);
        let (mut a, mut b) = (FrameRenderer::new(), FrameRenderer::second());
        gpu.hand_off(&mut a);
        gpu.hand_off(&mut b);
        gpu.write_16(0x0500_0002, 0x1234);
        gpu.hand_off(&mut a);
        a.render_lines(0..1);
        gpu.write_16(0x0500_0004, 0x0567);
        gpu.hand_off(&mut a);
        a.render_lines(0..1);
        gpu.hand_off(&mut b);
        b.render_lines(0..1);
        for renderer in [&a, &b] {
            assert_eq!(renderer.renderer.palette_ram.color(1), 0x1234);
            assert_eq!(renderer.renderer.palette_ram.color(2), 0x0567);
        }
    }

    /// A fill leaves VRAM as the same halfword writes would, from any
    /// halfword start and across page boundaries.
    #[test]
    fn fill_vram_matches_halfword_writes() {
        for (start, bytes) in [(0, 0x800), (2, 0x7fc), (0x3fe, 6), (0x402, 2)] {
            let (mut filled, mut written) = (Gpu::new(), Gpu::new());
            filled.fill_vram(start, bytes, 0x5678_1234);
            for at in (start..start + bytes).step_by(2) {
                let half = if (at - start) % 4 == 0 { 0x1234 } else { 0x5678 };
                written.write_vram(at, half);
            }
            assert!(filled.renderer.vram == written.renderer.vram, "start {start:#x} bytes {bytes:#x}");
            assert_eq!(filled.vram_dirty, written.vram_dirty, "start {start:#x} bytes {bytes:#x}");
        }
    }

    /// Only a run that changes something marks its pages.
    #[test]
    fn unpacked_run_marks_changed_pages() {
        let mut video = Gpu::new();
        video.unpack_byte(0x3fc, 7);
        video.vram_dirty = 0;
        video.unpack_run(0x3fd, 1, 6);
        assert_eq!(video.renderer.vram[0x3fb..0x404], [0, 7, 7, 7, 7, 7, 7, 7, 0]);
        assert_eq!(video.vram_dirty, 3);
        video.vram_dirty = 0;
        video.unpack_run(0x3fd, 1, 6);
        assert_eq!(video.vram_dirty, 0);
    }
}
