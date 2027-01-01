//! MIPI DSI video-mode (DPI) driver.

use core::{
    marker::PhantomData,
    pin::Pin,
    sync::atomic,
    task::{Context, Poll},
};

use esp_sync::NonReentrantMutex;

use crate::{
    asynch::AtomicWaker,
    clock::CpuFrequencyLock,
    dma::aligned::InternalMemory,
    interrupt,
    mipi_dsi::{
        ConfigError,
        MipiDsi,
        vdma::{VdmaChannel, VdmaLinkItem, spin_until},
    },
    peripherals::{Interrupt, MIPI_DSI_BRIDGE, MIPI_DSI_HOST, VDMA},
    soc::clocks::{ClockTree, MipiDsiDpiClkConfig, MipiDsiInstance},
    system::Cpu,
    time::Duration,
};

/// Channel index used by the static VDMA block-done ISR.
///
/// Must be set before the channel is started. The ISR reads this value and cannot
/// capture runtime state. A single MIPI-DSI instance is the only VDMA user, so
/// this value is stable for the lifetime of `DsiDpi`.
static VDMA_ISR_CHANNEL: atomic::AtomicU8 = atomic::AtomicU8::new(0);

const MAX_FBS: usize = 3;
/// LLIs in the circular DMA ring. The ISR re-arms each one after the DMA consumes it. If it comes more
/// than a frame late, the DMA stops at one that is not armed, and the ISR lets it go on (Kameno:
/// before, the panel stayed white). With more LLIs that could not happen, but the DMA reads the next
/// one ahead when it is armed, so that each commit would be shown a frame later.
const NUM_LLIS: usize = 2;
const DMA_BURST_LEN: u32 = 256;
const FIFO_EMPTY_THRESHOLD: u32 = 1024 - DMA_BURST_LEN;

// ── Static link-list storage ──────────────────────────────────────────────────

/// LLIs for whole frames, and for the lines of [`DsiDpi::commit_lines_at`].
struct Lists {
    frames: [VdmaLinkItem; NUM_LLIS],
    lines: [VdmaLinkItem; RING_LINES],
}

static SCAN: NonReentrantMutex<Scan> = NonReentrantMutex::new(Scan {
    lists: InternalMemory::new(Lists {
        frames: [const { VdmaLinkItem::zeroed() }; NUM_LLIS],
        lines: [const { VdmaLinkItem::zeroed() }; RING_LINES],
    }),
    mode: Mode::Frames,
    pending: None,
    fb_size: 0,
    shown: 0,
    slots: 0,
    half: 0,
});

// ── Lines from internal RAM ───────────────────────────────────────────────────

// Kameno: a picture of 240 lines fills the 600 of the panel without 600 lines in PSRAM. Each of its
// lines is copied to internal RAM once for each refresh, and the DMA reads it there 2 or 3 times.
// This leaves 60 % of the refresh's reads out of PSRAM, and as much of the drawing.
//
// The lines go through 8 slots, and the ring of 20 LLIs shows each slot as often as its line: 0 0 0
// 1 1 2 2 2 3 3. An interrupt after each half of the ring fills the 4 slots that it leaves.

/// Bytes of a line: 1024 RGB565 pixels.
const LINE: usize = 2048;
/// Lines of the picture, and of the panel.
const PICTURE_LINES: usize = 240;
const PANEL_LINES: usize = 600;
const RING_LINES: usize = 20;
const HALF: usize = RING_LINES / 2;
/// Lines of the picture in half a ring.
const HALF_SLOTS: usize = HALF * PICTURE_LINES / PANEL_LINES;
/// Halves of the ring in a frame.
const HALVES: u8 = (PANEL_LINES / HALF) as u8;
/// Bytes of internal RAM that [`DsiDpi::commit_lines_at`] needs.
pub const LINE_MEMORY: usize = 2 * HALF_SLOTS * LINE;
/// The block of the last line, in 4 bits as the bridge counts.
const LAST_BLOCK: u8 = (PANEL_LINES % 16) as u8;
/// Lines of the ring that wait for the interrupt: the last one of a frame until the bridge knows that
/// the frame ends there, and one of the next frame before the bridge would take it for the end. The
/// bridge never goes on after a frame whose end it missed.
const END_GATE: usize = RING_LINES - 1;
const START_GATE: usize = LAST_BLOCK as usize - 1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Each block is a frame.
    Frames,
    /// The last whole frame is being sent, then come lines.
    ToLines,
    /// Each block is a line.
    Lines,
    /// The last lines are being sent, then come whole frames.
    ToFrames,
}

/// A commit that waits for its frame.
#[derive(Clone, Copy)]
struct Pending {
    count: u32,
    source: u32,
    /// The internal RAM for its lines, or 0 for a whole frame.
    slots: u32,
}

/// What the DMA sends. Changed by the commits and by the interrupt.
struct Scan {
    lists: InternalMemory<Lists>,
    mode: Mode,
    pending: Option<Pending>,
    fb_size: usize,
    /// The picture whose lines are shown, and its slots.
    shown: u32,
    slots: u32,
    /// The half of the ring that is being sent, counted from the start of the frame.
    half: u8,
}

/// Tells the bridge which blocks end a frame. It starts a frame only after the last one ended.
///
/// The bridge counts the blocks of a frame in 4 bits and compares them with `count` at the end of
/// each. 0 is never reached. `None`: each block is a frame.
#[inline(always)]
fn frame_ends_at(count: Option<u8>) {
    let bridge = MIPI_DSI_BRIDGE::regs();
    bridge
        .dma_flow_ctrl()
        .modify(|_, w| unsafe { w.dma_flow_multiblk_num().bits(count.unwrap_or(1)) });
    bridge
        .dma_frame_interval()
        .modify(|_, w| w.dma_multiblk_en().bit(count.is_some()));
}

impl Scan {
    /// A commit whose frame comes after `done` frames.
    #[inline(always)]
    fn take_pending(&mut self, done: u32) -> Option<Pending> {
        self.pending
            .take_if(|pending| done.wrapping_sub(pending.count).cast_signed() >= 0)
    }

    /// After a block. `done`: it was complete, `stopped`: the DMA waits for an LLI to be armed.
    #[inline(always)]
    fn block_done(&mut self, channel_id: usize, done: bool, stopped: bool) {
        match self.mode {
            Mode::Frames => {
                let pending = if done {
                    let count = FRAMES_DONE.fetch_add(1, atomic::Ordering::Release).wrapping_add(1);
                    self.take_pending(count)
                } else {
                    None
                };
                if let Some(pending) = pending {
                    if pending.slots == 0 {
                        self.show_frame(pending.source);
                    } else if stopped {
                        // `start_lines` needs the DMA to send a frame now.
                        self.pending = Some(pending);
                        self.rearm_frames();
                    } else {
                        self.start_lines(pending);
                    }
                } else {
                    self.rearm_frames();
                }
            }
            Mode::ToLines => {
                if done {
                    FRAMES_DONE.fetch_add(1, atomic::Ordering::Release);
                    frame_ends_at(Some(0));
                    self.mode = Mode::Lines;
                    // The DMA waits at the first line for this.
                    let mut lists = self.lists.get_mut();
                    for lli in lists.frames.iter() {
                        lli.arm(false);
                    }
                    lists.writeback();
                }
            }
            Mode::Lines | Mode::ToFrames => {
                // The position counts, not the interrupts: a late one stands for two halves, or comes
                // for a half that was already seen here.
                let mut halves = 0;
                while self.is_half_sent(channel_id, done, stopped, halves == 0) {
                    self.half_done();
                    halves += 1;
                    if self.mode == Mode::Frames || halves == 2 {
                        break;
                    }
                }
                if halves == 2 {
                    LATE.fetch_add(1, atomic::Ordering::Relaxed);
                }
            }
        }
    }

    #[inline(always)]
    fn rearm_frames(&mut self) {
        let mut lists = self.lists.get_mut();
        for lli in lists.frames.iter() {
            lli.rearm();
        }
        lists.writeback();
    }

    /// Whole frames from `source`, for a DMA that does not run.
    fn set_up_frames(&mut self, source: u32) {
        self.mode = Mode::Frames;
        self.pending = None;
        let fb_size = self.fb_size;
        let mut lists = self.lists.get_mut();
        for i in 0..NUM_LLIS {
            let next = &raw const lists.frames[(i + 1) % NUM_LLIS];
            lists.frames[i].configure(source, fb_size, next);
        }
        // Flush the LLI descriptors from CPU cache → SRAM so the DMA sees them.
        lists.writeback();
    }

    /// Shows `source` from the next frame that the DMA loads.
    #[inline(always)]
    fn show_frame(&mut self, source: u32) {
        let mut lists = self.lists.get_mut();
        for lli in lists.frames.iter() {
            lli.set_source(source);
            lli.rearm();
        }
        lists.writeback();
    }

    /// Lets lines follow the frame that is being sent.
    fn start_lines(&mut self, pending: Pending) {
        self.shown = pending.source;
        self.slots = pending.slots;
        self.half = 0;
        self.mode = Mode::ToLines;
        let slots = self.slots;
        let mut lists = self.lists.get_mut();
        for i in 0..RING_LINES {
            let slot = i * PICTURE_LINES / PANEL_LINES;
            let next = &raw const lists.lines[(i + 1) % RING_LINES];
            lists.lines[i].configure(slots + (slot * LINE) as u32, LINE, next);
            lists.lines[i].arm(i % HALF == HALF - 1);
        }
        // The DMA has loaded all of the LLI that it uses, and its next one becomes the first line.
        let second = &raw const lists.lines[1];
        for lli in lists.frames.iter() {
            lli.configure(slots, LINE, second);
            lli.disarm();
        }
        lists.writeback();
        super::vdma::copy(self.shown, slots, LINE_MEMORY as u32);
    }

    /// Whether the DMA has sent all of [`Self::half`]. `first`: none was counted since the interrupt.
    #[inline(always)]
    fn is_half_sent(&self, channel_id: usize, done: bool, stopped: bool, first: bool) -> bool {
        const HALF_BYTES: u32 = (HALF_SLOTS * LINE) as u32;
        let at = VdmaChannel::source_address_of(channel_id).wrapping_sub(self.slots);
        if at > LINE_MEMORY as u32 {
            // At a whole frame: the one after the lines, or the one before them.
            return self.mode == Mode::ToFrames;
        }
        let half = u32::from(self.half % 2);
        if at % HALF_BYTES != 0 {
            return at / HALF_BYTES != half;
        }
        // Between two halves.
        let sent = at == (half + 1) * HALF_BYTES || (half == 1 && at == 0);
        // It stops at the last line of a frame, or at a half that was not filled since it was sent.
        // Then it also sent the one after that.
        let stopped = stopped && self.half != HALVES - 1;
        if sent { stopped || (done && first) } else { stopped && first }
    }

    /// The DMA has sent half a ring of lines: fills it with those after the next half.
    #[inline(always)]
    fn half_done(&mut self) {
        let half = self.half;
        self.half = (half + 1) % HALVES;
        if half == HALVES - 2 {
            frame_ends_at(Some(LAST_BLOCK));
            self.next_picture();
            self.arm_line(END_GATE);
        } else if half == HALVES - 1 {
            FRAMES_DONE.fetch_add(1, atomic::Ordering::Release);
            if self.mode == Mode::ToFrames {
                frame_ends_at(None);
                self.mode = Mode::Frames;
                return;
            }
            frame_ends_at(Some(0));
            self.arm_line(START_GATE);
        }
        if self.mode == Mode::ToFrames {
            return;
        }
        // The half after the next one goes where this one was.
        let fill = (half + 2) % HALVES;
        let ring_half = usize::from(half % 2);
        let gate = if fill == 0 {
            START_GATE
        } else if fill == HALVES - 1 {
            END_GATE
        } else {
            RING_LINES
        };
        let mut lists = self.lists.get_mut();
        for (i, lli) in lists.lines.iter().enumerate().skip(ring_half * HALF).take(HALF) {
            if i != gate {
                lli.arm(i % HALF == HALF - 1);
            }
        }
        lists.writeback();
        let bytes = (HALF_SLOTS * LINE) as u32;
        super::vdma::copy(self.shown + u32::from(fill) * bytes, self.slots + ring_half as u32 * bytes, bytes);
    }

    #[inline(always)]
    fn arm_line(&mut self, line: usize) {
        let mut lists = self.lists.get_mut();
        lists.lines[line].arm(line % HALF == HALF - 1);
        lists.writeback();
    }

    /// The last half of a frame begins: chooses what the next frame shows.
    #[inline(always)]
    fn next_picture(&mut self) {
        let next = FRAMES_DONE.load(atomic::Ordering::Relaxed).wrapping_add(1);
        let Some(Pending { source, slots, .. }) = self.take_pending(next) else {
            return;
        };
        if slots != 0 {
            self.shown = source;
            return;
        }
        self.mode = Mode::ToFrames;
        let fb_size = self.fb_size;
        let mut lists = self.lists.get_mut();
        let [first, second] = lists.frames.each_ref().map(|lli| &raw const *lli);
        lists.lines[0].configure(source, fb_size, second);
        lists.frames[1].configure(source, fb_size, first);
        lists.frames[0].configure(source, fb_size, second);
        // The interrupt arms it, with the picture to show by then.
        lists.frames[0].disarm();
        lists.writeback();
    }
}

// ── Public types ──────────────────────────────────────────────────────────────

// DPI pixel clock source is represented by the generated `MipiDsiDpiClkSclk`
// enum from the clock tree. Re-export it so callers don't need to reach into
// `soc::clocks` directly.
pub use crate::soc::clocks::MipiDsiDpiClkSclk as DpiClockSource;

/// Input/output pixel color format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ColorFormat {
    /// RGB 888, 24 bpp.
    Rgb888,
    /// RGB 565, 16 bpp.
    Rgb565,
}

impl ColorFormat {
    pub(crate) fn bits_per_pixel(self) -> u32 {
        match self {
            Self::Rgb888 => 24,
            Self::Rgb565 => 16,
        }
    }

    fn raw_type(self) -> u8 {
        match self {
            Self::Rgb888 => 0,
            Self::Rgb565 => 2,
        }
    }

    fn dpi_type(self) -> u8 {
        match self {
            Self::Rgb888 => 0,
            Self::Rgb565 => 2,
        }
    }

    /// `dpi_color_coding` register value (DSI host).
    fn host_color_coding(self) -> u8 {
        match self {
            Self::Rgb888 => 5, // 24-bit
            Self::Rgb565 => 0, // 16-bit config 1
        }
    }
}

/// Video frame timing (pixel/line counts).
#[derive(Clone, Copy, Debug)]
pub struct FrameTiming {
    /// Active pixels per line.
    pub h_active: u32,
    /// Horizontal sync pulse width (pixels).
    pub hsw: u32,
    /// Horizontal back porch (pixels).
    pub hbp: u32,
    /// Horizontal front porch (pixels).
    pub hfp: u32,
    /// Active lines per frame.
    pub v_active: u32,
    /// Vertical sync pulse width (lines).
    pub vsw: u32,
    /// Vertical back porch (lines).
    pub vbp: u32,
    /// Vertical front porch (lines).
    pub vfp: u32,
}

/// DPI video-mode configuration.
#[derive(Clone, Copy, Debug)]
pub struct DpiConfig {
    /// DSI virtual channel (0–3).
    pub virtual_channel: u8,
    /// Desired pixel clock in MHz.
    pub pixel_clock_mhz: f32,
    /// Pixel clock source (XTAL, PLL_F240M, or PLL_F160M).
    pub dpi_clk_src: DpiClockSource,
    /// Input pixel format (from frame buffer).
    pub in_color_format: ColorFormat,
    /// Output pixel format (sent over DSI lanes).
    pub out_color_format: ColorFormat,
    /// Frame timing parameters.
    pub timing: FrameTiming,
}

/// The DMA did not start reading the committed frame buffer in time.
///
/// Returned by [`DsiDpi::wait_for_commit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct CommitTimeout;

impl core::fmt::Display for CommitTimeout {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "The DMA did not start reading the committed frame buffer in time"
        )
    }
}

impl core::error::Error for CommitTimeout {}

// ── VDMA block-done ISR ───────────────────────────────────────────────────────

/// Fired by the DW-GDMA at the end of every frame block transfer.
///
/// Re-arms the LLI that the DMA just consumed (sets `LLI_VALID = 1` and
/// flushes the cache line to SRAM) so the DMA can use it again when the ring
/// comes back around.  This keeps the channel running indefinitely without
/// software ever needing to restart it.
#[crate::ram]
#[crate::handler]
fn vdma_block_done_isr() {
    let channel_id = VDMA_ISR_CHANNEL.load(atomic::Ordering::Relaxed) as usize;
    let ch = VDMA::regs().ch(channel_id);
    let status = ch.intstatus0().read();
    let stopped = status.ch1_shadowreg_or_lli_invalid_err_intstat().bit_is_set();
    let is_done = status.ch1_block_tfr_done_intstat().bit_is_set();
    // Kameno: only what was seen, or one that comes now would be lost.
    ch.intclear0().write(|w| unsafe { w.bits(status.bits()) });

    SCAN.with(|scan| scan.block_done(channel_id, is_done, stopped));

    if stopped {
        VdmaChannel::resume_at(channel_id);
    }
    WAKER.wake();
}

/// Frame blocks that the VDMA completed, counted by `vdma_block_done_isr`.
static FRAMES_DONE: atomic::AtomicU32 = atomic::AtomicU32::new(0);

/// Kameno: how often the interrupt came too late for lines.
static LATE: atomic::AtomicU32 = atomic::AtomicU32::new(0);

/// Kameno: times since the start that the interrupt came late for lines of
/// [`DsiDpi::commit_lines_at`].
pub fn late_lines() -> u32 {
    LATE.load(atomic::Ordering::Relaxed)
}

/// Kameno: whether the DMA reads the internal RAM of [`DsiDpi::commit_lines_at`], or will soon.
pub fn uses_line_memory() -> bool {
    SCAN.with(|scan| scan.mode != Mode::Frames || scan.pending.is_some_and(|pending| pending.slots != 0))
}

/// Kameno: frame blocks that the DMA has sent to the panel since the start.
pub fn frames_done() -> u32 {
    FRAMES_DONE.load(atomic::Ordering::Acquire)
}

// ── Async waker ───────────────────────────────────────────────────────────────

/// Woken at the end of each frame block and at vsync. One waker covers both
/// waits, because both take `&mut DsiDpi`.
static WAKER: AtomicWaker = AtomicWaker::new();

#[crate::handler]
fn dsi_bridge_isr() {
    let bridge = MIPI_DSI_BRIDGE::regs();
    let st = bridge.int_st().read();
    if st.vsync().bit_is_set() {
        bridge.int_ena().modify(|_, w| w.vsync().clear_bit());
        WAKER.wake();
    }
}

// ── DsiDpi ────────────────────────────────────────────────────────────────────

/// Video-mode (DPI) streaming handle.
///
/// Consumes the [`MipiDsi`] bus and drives the DSI host in video mode,
/// continuously streaming frame buffers via VDMA.
pub struct DsiDpi<'d> {
    /// `None` after [`Self::stop`] returned it.
    bus: Option<MipiDsi<'d>>,
    channel: VdmaChannel,
    // VDMA streams the frame buffers from PSRAM, also while the CPU waits for an interrupt.
    _cpu_frequency_lock: CpuFrequencyLock,
    fb_ptrs: [*mut u8; MAX_FBS],
    fb_size: usize,
    num_fbs: usize,
    current_fb: usize,
    /// [`FRAMES_DONE`] at the last [`Self::commit`].
    commit_frame: u32,
    _phantom: PhantomData<&'d mut [u8]>,
}

impl Drop for DsiDpi<'_> {
    fn drop(&mut self) {
        if self.bus.is_some() {
            self.shutdown();
        }
        // The bus is dropped next, which calls dphy_power_down() and releases PHY clocks.
    }
}

impl<'d> DsiDpi<'d> {
    pub(crate) fn new(
        bus: MipiDsi<'d>,
        config: DpiConfig,
        framebuffers: &[&'d mut [u8]],
    ) -> Result<Self, ConfigError> {
        let cpu_frequency_lock = CpuFrequencyLock::new();
        let num_fbs = framebuffers.len();
        debug_assert!((1..=MAX_FBS).contains(&num_fbs));
        let fb_size = framebuffers[0].len();

        // ── DPI clock ──────────────────────────────────────────────────────
        // Compute the divider from the source frequency and the desired pixel
        // clock, then configure and enable through the clock tree so that the
        // upstream PLL reference count is maintained correctly.
        let (_dpi_clk_config, real_dpi_mhz) = ClockTree::with(|clocks| {
            // Obtain source frequency (div_num = 0 → no division applied yet).
            let src_hz = MipiDsiInstance::dpi_clk_config_frequency(MipiDsiDpiClkConfig::new(
                config.dpi_clk_src,
                0,
            ));
            let src_mhz = src_hz as f32 / 1_000_000.0;
            let div = ((src_mhz / config.pixel_clock_mhz) + 0.5) as u32;
            let div = div.max(1);
            let cfg = MipiDsiDpiClkConfig::new(config.dpi_clk_src, div - 1);
            MipiDsiInstance::MipiDsi.configure_dpi_clk(clocks, cfg);
            MipiDsiInstance::MipiDsi.request_dpi_clk(clocks);
            (cfg, src_mhz / div as f32)
        });

        let host = MIPI_DSI_HOST::regs();
        let bridge = MIPI_DSI_BRIDGE::regs();

        // ── Host: virtual channel & color coding ───────────────────────────
        host.dpi_vcid()
            .modify(|_, w| unsafe { w.dpi_vcid().bits(config.virtual_channel) });
        host.dpi_color_coding().modify(|_, w| unsafe {
            w.dpi_color_coding()
                .bits(config.out_color_format.host_color_coding())
        });

        // All DPI signals active-high (no inversion).
        host.dpi_cfg_pol().write(|w| unsafe { w.bits(0) });

        // Burst mode with sync pulses.  LP transitions are allowed only in
        // blanking intervals; lp_vact_en and frame_bta_ack_en are left clear:
        // - lp_vact_en: going LP during the active pixel burst corrupts video.
        // - frame_bta_ack_en: requesting a per-frame BTA stalls the host if the panel does not
        //   respond, freezing the video stream.
        host.vid_mode_cfg().modify(|_, w| unsafe {
            w.vid_mode_type().bits(2); // burst with sync pulses
            w.lp_vsa_en().set_bit();
            w.lp_vbp_en().set_bit();
            w.lp_vfp_en().set_bit();
            w.lp_hbp_en().set_bit();
            w.lp_hfp_en().set_bit();
            w.lp_cmd_en().set_bit()
        });

        let t = &config.timing;
        host.vid_pkt_size()
            .modify(|_, w| unsafe { w.vid_pkt_size().bits(t.h_active as u16) });
        host.vid_num_chunks()
            .modify(|_, w| unsafe { w.vid_num_chunks().bits(0) });
        host.vid_null_size()
            .modify(|_, w| unsafe { w.vid_null_size().bits(0) });

        // ── Host: horizontal timing (lane byte clock cycles) ───────────────
        let ratio = bus.lane_bit_rate_mbps / config.pixel_clock_mhz / 8.0;
        let htotal = t.hsw + t.hbp + t.h_active + t.hfp;

        let host_hsw = fround_u32(t.hsw as f32 * ratio);
        let host_hbp = fround_u32(t.hbp as f32 * ratio);
        let host_act = fround_u32(t.h_active as f32 * ratio);
        let host_hfp = fround_u32(t.hfp as f32 * ratio);
        let host_htotal = fround_u32(htotal as f32 * ratio);
        let comp = host_htotal as i32 - (host_hsw + host_hbp + host_act + host_hfp) as i32;
        let host_act = (host_act as i32 + comp).max(0) as u32;

        host.vid_hsa_time()
            .modify(|_, w| unsafe { w.vid_hsa_time().bits(host_hsw as u16) });
        host.vid_hbp_time()
            .modify(|_, w| unsafe { w.vid_hbp_time().bits(host_hbp as u16) });
        host.vid_hline_time().modify(|_, w| unsafe {
            w.vid_hline_time()
                .bits((host_hsw + host_hbp + host_act + host_hfp) as u16)
        });

        // ── Host: vertical timing ──────────────────────────────────────────
        host.vid_vsa_lines()
            .modify(|_, w| unsafe { w.vsa_lines().bits(t.vsw as u16) });
        host.vid_vbp_lines()
            .modify(|_, w| unsafe { w.vbp_lines().bits(t.vbp as u16) });
        host.vid_vactive_lines()
            .modify(|_, w| unsafe { w.v_active_lines().bits(t.v_active as u16) });
        host.vid_vfp_lines()
            .modify(|_, w| unsafe { w.vfp_lines().bits(t.vfp as u16) });

        // ── Bridge: timing (HFP compensated for actual DPI clock) ─────────
        let brg_hfp = {
            let c = fround_u32(real_dpi_mhz / config.pixel_clock_mhz * htotal as f32) as i32
                - htotal as i32;
            (t.hfp as i32 + c).max(0) as u32
        };
        bridge.dpi_h_cfg0().modify(|_, w| unsafe {
            w.htotal()
                .bits((t.hsw + t.hbp + t.h_active + brg_hfp) as u16);
            w.hdisp().bits(t.h_active as u16)
        });
        bridge.dpi_h_cfg1().modify(|_, w| unsafe {
            w.hsync().bits(t.hsw as u16);
            w.hbank().bits(t.hbp as u16)
        });
        bridge.dpi_v_cfg0().modify(|_, w| unsafe {
            w.vtotal().bits((t.vsw + t.vbp + t.v_active + t.vfp) as u16);
            w.vdisp().bits(t.v_active as u16)
        });
        bridge.dpi_v_cfg1().modify(|_, w| unsafe {
            w.vsync().bits(t.vsw as u16);
            w.vbank().bits(t.vbp as u16)
        });

        // ── Bridge: pixel format & DMA ─────────────────────────────────────
        let total_bits = t.h_active * t.v_active * config.in_color_format.bits_per_pixel();
        bridge.raw_num_cfg().modify(|_, w| unsafe {
            w.raw_num_total().bits(total_bits.div_ceil(64));
            w.unalign_64bit_en().bit(!total_bits.is_multiple_of(64));
            w.raw_num_total_set().set_bit()
        });
        bridge
            .dpi_misc_config()
            .modify(|_, w| unsafe { w.fifo_underrun_discard_vcnt().bits(t.h_active as u16) });
        bridge.pixel_type().modify(|_, w| unsafe {
            w.raw_type().bits(config.in_color_format.raw_type());
            w.dpi_type().bits(config.out_color_format.dpi_type());
            w.data_in_type().clear_bit()
        });
        bridge.dma_flow_ctrl().modify(|_, w| unsafe {
            w.dsi_dma_flow_controller().clear_bit();
            w.dma_flow_multiblk_num().bits(1)
        });
        bridge
            .dma_frame_interval()
            .modify(|_, w| w.dma_multiblk_en().clear_bit());
        bridge
            .dma_req_cfg()
            .modify(|_, w| unsafe { w.dma_burst_len().bits(DMA_BURST_LEN as u16) });
        bridge.raw_buf_almost_empty_thrd().modify(|_, w| unsafe {
            w.dsi_raw_buf_almost_empty_thrd()
                .bits(FIFO_EMPTY_THRESHOLD as u16)
        });

        bridge.en().modify(|_, w| w.dsi_en().set_bit());
        bridge
            .dpi_config_update()
            .write(|w| w.dpi_config_update().set_bit());

        interrupt::bind_handler(Interrupt::DSI_BRIDGE, dsi_bridge_isr);

        // Flush all frame buffers from CPU cache → PSRAM.
        for fb in framebuffers.iter() {
            unsafe {
                crate::soc::cache_writeback_addr(fb.as_ptr() as u32, fb_size as u32);
            }
        }

        // Build ring: LLI[i] → LLI[(i+1) % NUM_LLIS].
        let fb_ptrs = core::array::from_fn::<_, MAX_FBS, _>(|i| {
            if i < num_fbs {
                framebuffers[i].as_ptr().cast_mut()
            } else {
                core::ptr::null_mut::<u8>()
            }
        });

        let vdma_channel_id = bus.guard.vdma_channel_id;
        VDMA_ISR_CHANNEL.store(vdma_channel_id, atomic::Ordering::Relaxed);

        SCAN.with(|scan| {
            scan.fb_size = fb_size;
            scan.set_up_frames(fb_ptrs[0] as u32);
        });

        // ── VDMA block-done interrupt ──────────────────────────────────────
        // The ISR fires after every frame block and re-arms the consumed LLI.
        interrupt::bind_handler(Interrupt::DMA, vdma_block_done_isr);

        let mut channel = VdmaChannel::new(vdma_channel_id);
        SCAN.with(|scan| channel.start(&scan.lists.get_mut().frames[0]));

        // ── Enable video mode ──────────────────────────────────────────────
        host.mode_cfg()
            .modify(|_, w| w.cmd_video_mode().clear_bit());
        bridge.dpi_misc_config().modify(|_, w| w.dpi_en().set_bit());
        bridge
            .dpi_config_update()
            .write(|w| w.dpi_config_update().set_bit());

        Ok(Self {
            bus: Some(bus),
            channel,
            _cpu_frequency_lock: cpu_frequency_lock,
            fb_ptrs,
            fb_size,
            num_fbs,
            current_fb: 0,
            commit_frame: FRAMES_DONE.load(atomic::Ordering::Acquire),
            _phantom: PhantomData,
        })
    }

    /// Stops video output and returns the bus.
    ///
    /// Stops the DMA channel, disables the DPI and returns the host to command
    /// mode, so that the bus can start [`MipiDsi::dbi`] or [`MipiDsi::dpi`]
    /// again. The DMA channel normally stops within one millisecond. If it does
    /// not stop within 10 ms, it is aborted, which can take another 10 ms.
    ///
    /// Dropping a [`DsiDpi`] does the same, and then powers the bus down.
    pub fn stop(mut self) -> MipiDsi<'d> {
        self.shutdown();
        self.bus.take().unwrap()
    }

    fn shutdown(&mut self) {
        self.channel.stop();
        interrupt::disable(Cpu::current(), Interrupt::DMA);

        let bridge = MIPI_DSI_BRIDGE::regs();
        bridge
            .dpi_misc_config()
            .modify(|_, w| w.dpi_en().clear_bit());
        bridge
            .dpi_config_update()
            .write(|w| w.dpi_config_update().set_bit());
        bridge.en().modify(|_, w| w.dsi_en().clear_bit());
        // The bridge keeps the position in the stopped frame. The reset returns it
        // to the state after `MipiDsi::new`.
        bridge.en().modify(|_, w| w.dsi_brig_rst().set_bit());
        bridge.en().modify(|_, w| w.dsi_brig_rst().clear_bit());
        MIPI_DSI_HOST::regs()
            .mode_cfg()
            .modify(|_, w| w.cmd_video_mode().set_bit());
        ClockTree::with(|clocks| MipiDsiInstance::MipiDsi.release_dpi_clk(clocks));
    }

    /// Returns a mutable slice to the back (not-currently-displayed) frame buffer.
    ///
    /// Right after [`Self::commit`] the DMA can still be reading this buffer
    /// for the rest of the frame on screen. Call [`Self::wait_for_commit`]
    /// first to draw into it without tearing.
    ///
    /// With a single frame buffer this is the same buffer the DMA may be
    /// reading — the caller is responsible for synchronization in that case.
    pub fn framebuffer_mut(&mut self) -> &mut [u8] {
        let back = (self.current_fb + 1) % self.num_fbs;
        unsafe { core::slice::from_raw_parts_mut(self.fb_ptrs[back], self.fb_size) }
    }

    /// Flips the back buffer to the display.
    ///
    /// Flushes the rendered back buffer from CPU cache to PSRAM, then updates
    /// the source address in every LLI so the DMA switches to the new pixels
    /// on its next block boundary.
    ///
    /// `LLI_VALID` re-arming is handled entirely by the `vdma_block_done_isr`
    /// interrupt handler, which fires after every frame block and keeps the
    /// DMA channel running indefinitely without software restarts.
    pub fn commit(&mut self) {
        self.commit_at(frames_done());
    }

    /// Kameno: [`Self::commit`] once [`frames_done`] is `count`, from the
    /// interrupt, so that the frame on screen does not depend on when this
    /// task runs. At once if it is that already.
    pub fn commit_at(&mut self, count: u32) {
        self.commit_from(count, self.fb_size, 0);
    }

    /// Kameno: [`Self::commit_at`] for a picture in the first 240 lines of the back buffer, which
    /// the DMA stretches to the 600 of the panel. It goes through `memory` ([`LINE_MEMORY`] bytes of
    /// internal RAM), so that the refresh reads less PSRAM. Only for 1024 x 600 RGB565.
    ///
    /// # Safety
    /// `memory` is internal RAM aligned to 128 bytes, and nothing else uses it until another commit,
    /// with [`Self::commit_at`], and then until [`uses_line_memory`] is `false`.
    pub unsafe fn commit_lines_at(&mut self, count: u32, memory: *mut u8) {
        debug_assert!(self.fb_size == PANEL_LINES * LINE);
        // What the CPU wrote there before must not land on the lines later.
        unsafe { crate::soc::cache_writeback_addr(memory as u32, LINE_MEMORY as u32) };
        self.commit_from(count, PICTURE_LINES * LINE, memory as u32);
    }

    fn commit_from(&mut self, count: u32, len: usize, slots: u32) {
        let back = (self.current_fb + 1) % self.num_fbs;

        // Flush back buffer: CPU cache → PSRAM.
        unsafe {
            crate::soc::cache_writeback_addr(self.fb_ptrs[back] as u32, len as u32);
        }

        let source = self.fb_ptrs[back] as u32;
        SCAN.with(|scan| {
            let now = FRAMES_DONE.load(atomic::Ordering::Acquire);
            if slots == 0 && scan.mode == Mode::Frames && count.wrapping_sub(now).cast_signed() <= 0 {
                // The DMA latches sar_lo at the start of each block, so an in-progress block is
                // unaffected; the new pixels appear on the next block boundary.
                scan.pending = None;
                let mut lists = scan.lists.get_mut();
                for lli in lists.frames.iter() {
                    lli.set_source(source);
                }
                lists.writeback();
                self.commit_frame = now;
            } else {
                scan.pending = Some(Pending { count, source, slots });
                self.commit_frame = if count.wrapping_sub(now).cast_signed() > 0 { count } else { now };
            }
        });

        self.current_fb = back;
    }

    /// Returns `true` when the DMA reads the frame buffer of the last
    /// [`Self::commit`].
    ///
    /// The DMA reads inside that buffer, or two frame blocks completed after
    /// the commit: the first can still read the previous buffer, but the
    /// second loads its link-list item after the commit. The frame count alone
    /// would always wait for the second block. The address check ends the wait
    /// up to one frame earlier.
    fn commit_reached(&self) -> bool {
        if self.num_fbs < 2 {
            return true;
        }
        // Kameno: the last copy of the lines before is done well before the frame ends.
        let (is_pending, mode) = SCAN.with(|scan| (scan.pending.is_some(), scan.mode));
        match mode {
            Mode::Lines | Mode::ToFrames => return !is_pending,
            Mode::ToLines => return false,
            Mode::Frames => {}
        }
        let front = self.fb_ptrs[self.current_fb] as u32;
        // The address one past the previous buffer can equal the start of this
        // one, so only an address inside it shows that a block reads it.
        let reading_front = front + 1..front + self.fb_size as u32;
        reading_front.contains(&self.channel.source_address())
            || FRAMES_DONE
                .load(atomic::Ordering::Acquire)
                .wrapping_sub(self.commit_frame)
                .cast_signed()
                >= 2
    }

    /// Blocks until the DMA reads the frame buffer of the last
    /// [`Self::commit`], so that it no longer reads the previous one.
    ///
    /// Takes up to two frames: the frame on screen at the commit finishes from
    /// the previous buffer, and the next one can still start from it if the
    /// commit landed just as the DMA loaded its link-list item. Returns
    /// immediately with a single frame buffer.
    ///
    /// # Errors
    ///
    /// Returns [`CommitTimeout`] if the DMA did not start on the committed
    /// buffer within `timeout`. It can then still read the buffer that
    /// [`Self::framebuffer_mut`] returns, and drawing into it can tear the
    /// image on screen. The commit itself stays in place.
    pub fn wait_for_commit(&mut self, timeout: Duration) -> Result<(), CommitTimeout> {
        if spin_until(timeout, || self.commit_reached()) {
            Ok(())
        } else {
            Err(CommitTimeout)
        }
    }

    /// Waits until the DMA reads the frame buffer of the last
    /// [`Self::commit`], so that it no longer reads the previous one.
    ///
    /// This is the async version of [`Self::wait_for_commit`], without a
    /// timeout. The VDMA interrupt at the end of each frame wakes the task,
    /// and the wait takes up to two frames. If the DMA stops, the future does
    /// not complete, so combine it with a timer to bound the wait.
    pub async fn wait_for_commit_async(&mut self) {
        core::future::poll_fn(|cx| {
            if self.commit_reached() {
                return Poll::Ready(());
            }
            WAKER.register(cx.waker());
            if self.commit_reached() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await
    }

    /// Kameno: waits until [`frames_done`] is at least `count`. As in [`Self::wait_for_commit_async`], bound the wait.
    pub async fn wait_for_frames_async(&mut self, count: u32) {
        let is_reached = || frames_done().wrapping_sub(count).cast_signed() >= 0;
        core::future::poll_fn(|cx| {
            if is_reached() {
                return Poll::Ready(());
            }
            WAKER.register(cx.waker());
            if is_reached() { Poll::Ready(()) } else { Poll::Pending }
        })
        .await
    }

    /// Kameno: arms the LLIs of whole frames and tells the DMA to go on, if it stopped at one that was
    /// not.
    pub fn resume(&mut self) {
        SCAN.with(|scan| {
            if scan.mode == Mode::Frames {
                scan.rearm_frames();
            }
        });
        self.channel.resume();
    }

    /// Blocks until the DSI bridge signals the start of the next vertical blank.
    ///
    /// Use this to pace rendering to the display refresh rate. Any vsync event
    /// that is already pending (i.e. fired while the CPU was busy rendering)
    /// returns immediately.
    pub fn wait_for_vsync(&mut self) {
        let bridge = MIPI_DSI_BRIDGE::regs();
        while !bridge.int_raw().read().vsync().bit_is_set() {}
        bridge.int_clr().write(|w| w.vsync().clear_bit_by_one());
    }

    /// Async: yield until the next vsync event.
    pub fn wait_for_vsync_async(&mut self) -> impl Future<Output = ()> {
        VsyncFuture { _dpi: self }
    }
}

#[must_use = "futures do nothing unless you `.await` or poll them"]
struct VsyncFuture<'a, 'b> {
    _dpi: &'a mut DsiDpi<'b>,
}

impl Future for VsyncFuture<'_, '_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let bridge = MIPI_DSI_BRIDGE::regs();
        if bridge.int_raw().read().vsync().bit_is_set() {
            bridge.int_clr().write(|w| w.vsync().clear_bit_by_one());
            Poll::Ready(())
        } else {
            WAKER.register(cx.waker());
            bridge.int_ena().modify(|_, w| w.vsync().set_bit());
            Poll::Pending
        }
    }
}

impl Drop for VsyncFuture<'_, '_> {
    fn drop(&mut self) {
        let bridge = MIPI_DSI_BRIDGE::regs();
        bridge.int_ena().modify(|_, w| w.vsync().clear_bit());
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

#[inline]
fn fround_u32(x: f32) -> u32 {
    (x + 0.5) as u32
}
