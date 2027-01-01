/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! EK79007 1024x600 panel over MIPI-DSI (2 lanes, RGB565, burst video mode).
//!
//! Sequence and timing from `docs/hardware/waveshare7b.md` (Waveshare BSP 3.0.2
//! and `esp_lcd_ek79007` 2.0.2): reset pulse on GPIO33, lane select, vendor
//! registers and sleep-out as DCS commands, then DPI streaming from frame
//! buffers in PSRAM. esp-hal powers the D-PHY from LDO channel 3 itself.

use alloc::alloc::{Layout, alloc_zeroed};

use esp_hal::clock::ll::{MipiDsiPhyPllRefclkConfig, MipiDsiPhyPllRefclkSclk};
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::mipi_dsi::dpi::{ColorFormat, DpiClockSource, DpiConfig, DsiDpi, FrameTiming};
use esp_hal::mipi_dsi::{Config, DataLanes, MipiDsi};
use esp_hal::peripherals::{GPIO33, MIPI_DSI, VDMA_CH0};
use esp_hal::time::Duration;

pub const WIDTH: usize = 1024;
pub const HEIGHT: usize = 600;
/// Rows after each frame buffer: the JPEG engine writes a picture's rows in
/// whole blocks of 16.
const SPARE_ROWS: usize = HEIGHT.next_multiple_of(16) - HEIGHT;
const FB_BYTES: usize = WIDTH * HEIGHT * 2;
/// The DMA and the PPA write whole 128-byte cache lines; without this the PPA
/// refuses every picture and the CPU scales them. (esp-hal needs only 64.)
const FB_ALIGN: usize = 128;

/// Lane select (`EK79007_PAD_CONTROL`, 2 lanes), then vendor registers.
const INIT: [(u8, u8); 8] = [
    (0xB2, 0x10),
    (0x80, 0x8B),
    (0x81, 0x78),
    (0x82, 0x84),
    (0x83, 0x88),
    (0x84, 0xA8),
    (0x85, 0xE3),
    (0x86, 0x88),
];
const DCS_SLEEP_OUT: u8 = 0x11;
// No MADCTL: some panels ignore it (and every DCS command; reads return
// zeros), so all keep their default orientation, upside down in the case,
// and the picture is turned in software (`board::FrameBuffer`).

#[derive(Debug, Clone, Copy)]
pub enum DisplayError {
    Bus(esp_hal::mipi_dsi::ConfigError),
    Command(esp_hal::mipi_dsi::dbi::Error),
    NoMemory,
}

pub struct Display {
    dpi: DsiDpi<'static>,
}

impl Display {
    /// Resets and initializes the panel and starts scanout from `N` frame
    /// buffers (1 to 3) allocated from the PSRAM heap.
    pub fn new<const N: usize>(
        dsi: MIPI_DSI<'static>,
        vdma: VDMA_CH0<'static>,
        reset: GPIO33<'static>,
    ) -> Result<Self, DisplayError> {
        let delay = Delay::new();
        let mut rst = Output::new(reset, Level::High, OutputConfig::default());
        rst.set_low();
        delay.delay_millis(10);
        rst.set_high();
        delay.delay_millis(20);
        // Keep the pin driven high for the life of the firmware.
        core::mem::forget(rst);

        let config = Config::default()
            .with_num_data_lanes(DataLanes::_2)
            .with_lane_bit_rate_mbps(1000.0)
            .with_phy_pll_refclk(MipiDsiPhyPllRefclkConfig::new(MipiDsiPhyPllRefclkSclk::Xtal, 0));
        let mut bus = MipiDsi::new(dsi, vdma, config).map_err(DisplayError::Bus)?;

        {
            let mut dbi = bus.dbi(0);
            for (cmd, value) in INIT {
                dbi.write_cmd(cmd, &[value]).map_err(DisplayError::Command)?;
            }
            dbi.write_cmd(DCS_SLEEP_OUT, &[]).map_err(DisplayError::Command)?;
        }
        delay.delay_millis(120);

        let mut buffers: [Option<&'static mut [u8]>; N] = [const { None }; N];
        for slot in buffers.iter_mut() {
            *slot = Some(alloc_frame_buffer().ok_or(DisplayError::NoMemory)?);
        }
        let mut refs: [&'static mut [u8]; N] = buffers.map(|b| b.unwrap_or_default());
        let dpi_config = DpiConfig {
            virtual_channel: 0,
            pixel_clock_mhz: 52.0,
            dpi_clk_src: DpiClockSource::PllF240m,
            in_color_format: ColorFormat::Rgb565,
            out_color_format: ColorFormat::Rgb565,
            timing: FrameTiming {
                h_active: WIDTH as u32,
                hsw: 10,
                hbp: 160,
                hfp: 160,
                v_active: HEIGHT as u32,
                vsw: 1,
                vbp: 23,
                // 12 in the BSP, which is 60.4 Hz: then games at 60 Hz show a frame twice every few seconds.
                // This is 52 MHz / (1354 * 640) = 60.007 Hz.
                vfp: 16,
            },
        };
        let refs: &mut [&'static mut [u8]] = &mut refs;
        let dpi = bus.dpi(dpi_config, refs).map_err(DisplayError::Bus)?;
        Ok(Self { dpi })
    }

    pub fn width(&self) -> u16 {
        WIDTH as u16
    }

    pub fn height(&self) -> u16 {
        HEIGHT as u16
    }

    /// The buffer that is not on screen, as RGB565 pixels, row-major.
    pub fn back_buffer(&mut self) -> &mut [u16] {
        let bytes = self.dpi.framebuffer_mut();
        // SAFETY: every frame buffer is FB_ALIGN-aligned (alloc_frame_buffer)
        // and FB_BYTES long, so it holds exactly FB_BYTES / 2 aligned u16s.
        unsafe { core::slice::from_raw_parts_mut(bytes.as_mut_ptr().cast::<u16>(), bytes.len() / 2) }
    }

    /// [`Self::back_buffer`] with the [`SPARE_ROWS`] after it, which are not
    /// shown.
    pub fn back_buffer_in_blocks(&mut self) -> &mut [u16] {
        let pixels = self.back_buffer();
        // SAFETY: `alloc_frame_buffer` put the spare rows after each buffer,
        // and nothing else uses them.
        unsafe { core::slice::from_raw_parts_mut(pixels.as_mut_ptr(), pixels.len() + SPARE_ROWS * WIDTH) }
    }

    /// Shows the back buffer from the next frame on.
    pub fn present(&mut self) {
        self.dpi.commit();
    }

    /// [`Self::present`] from the frame after `count` frames are sent, without waiting for that.
    pub fn present_at(&mut self, count: u32) {
        self.dpi.commit_at(count);
    }

    /// [`Self::present_at`] for a picture in the first [`crate::board::LINES`] rows, which the
    /// panel's DMA stretches to the whole height by way of `memory`.
    ///
    /// # Safety
    /// As for [`DsiDpi::commit_lines_at`].
    pub unsafe fn present_lines_at(&mut self, count: u32, memory: *mut u8) {
        // SAFETY: per the caller.
        unsafe { self.dpi.commit_lines_at(count, memory) };
    }

    /// Waits until the last `present` is on screen. `false` means scanout
    /// did not pick it up in time (the DMA is not running).
    pub fn wait_presented(&mut self, timeout_ms: u64) -> bool {
        self.dpi.wait_for_commit(Duration::from_millis(timeout_ms)).is_ok()
    }

    /// Async [`Self::wait_presented`]: returns once the scanout reads the last
    /// presented buffer (up to two frames). A scanout that stopped goes on.
    pub async fn wait_committed(&mut self) {
        const TIMEOUT: embassy_time::Duration = embassy_time::Duration::from_millis(200);
        if embassy_time::with_timeout(TIMEOUT, self.dpi.wait_for_commit_async()).await.is_err() {
            log::warn!("display: scanout stopped after {} frames, resuming", esp_hal::mipi_dsi::dpi::frames_done());
            self.dpi.resume();
        }
    }

    /// Waits until the scanout has done so many frames, but not much longer than that should take.
    pub async fn wait_frames(&mut self, count: u32) {
        const TIMEOUT: embassy_time::Duration = embassy_time::Duration::from_millis(100);
        let _ = embassy_time::with_timeout(TIMEOUT, self.dpi.wait_for_frames_async(count)).await;
    }

    /// Waits for the next vsync.
    pub async fn vsync(&mut self) {
        self.dpi.wait_for_vsync_async().await;
    }
}

fn alloc_frame_buffer() -> Option<&'static mut [u8]> {
    let layout = Layout::from_size_align(FB_BYTES + SPARE_ROWS * WIDTH * 2, FB_ALIGN).ok()?;
    // SAFETY: the layout has a non-zero size. The heap is in PSRAM
    // (heap::init), which esp-hal requires for frame buffers. The buffer is
    // never freed, so the 'static slice stays valid.
    let ptr = unsafe { alloc_zeroed(layout) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` points to FB_BYTES freshly allocated, zeroed bytes.
    Some(unsafe { core::slice::from_raw_parts_mut(ptr, FB_BYTES) })
}
