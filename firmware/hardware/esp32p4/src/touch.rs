/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GT911 touch controller over I2C, polled (INT is not wired to a GPIO).
//!
//! RESET_TP is GPIO23, active low, not shared with the LCD reset (GPIO33).
//! With INT floating the I2C address after reset is 0x5D or 0x14, so both
//! are probed.

use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::peripherals::{GPIO7, GPIO8, GPIO23, I2C0};
use esp_hal::time::Rate;

pub const MAX_TOUCH_POINTS: usize = 5;

const PANEL_W: u16 = 1024;
const PANEL_H: u16 = 600;
const ADDRS: [u8; 2] = [0x5D, 0x14];
const REG_PRODUCT_ID: u16 = 0x8140;
const REG_STATUS: u16 = 0x814E;
/// First point record: track id, x, y, size (LE), reserved; 8 bytes each.
const REG_POINTS: u16 = 0x814F;
const POINT_LEN: usize = 8;

/// One touch contact, in panel pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPoint {
    pub x: u16,
    pub y: u16,
    pub strength: u16,
    pub id: u16,
}

#[derive(Debug)]
pub enum TouchError {
    I2c(esp_hal::i2c::master::Error),
    /// Neither 0x5D nor 0x14 answered.
    NoDevice,
    /// A device answered but the product ID is not "911".
    BadId,
    /// `board::with_i2c` has no bus (pins not installed, or already taken).
    NoBus,
}

impl From<esp_hal::i2c::master::Error> for TouchError {
    fn from(e: esp_hal::i2c::master::Error) -> Self {
        Self::I2c(e)
    }
}

/// I2C0 on SDA GPIO7, SCL GPIO8 at 400 kHz. `board::with_i2c` owns the bus
/// and shares it with the audio codec (ES8311) later.
pub fn i2c_bus(i2c0: I2C0<'static>, sda: GPIO7<'static>, scl: GPIO8<'static>) -> I2c<'static, Blocking> {
    let config = Config::default().with_frequency(Rate::from_khz(400));
    // Only fails on an invalid config; this one is constant and valid.
    I2c::new(i2c0, config)
        .expect("i2c config")
        .with_sda(sda)
        .with_scl(scl)
}

pub struct Touch {
    addr: u8,
}

/// Before anything else runs ([`crate::battery::stay_asleep`]): whether the
/// screen was touched since [`forget`]. Also when the chip does not answer:
/// a frame that cannot be woken is worse than one awake.
pub fn tapped() -> bool {
    // SAFETY: at the start of the boot, before `board` takes them.
    let mut bus = unsafe { i2c_bus(I2C0::steal(), GPIO7::steal(), GPIO8::steal()) };
    for _ in 0..3 {
        for addr in ADDRS {
            let mut status = [0u8];
            if bus.write_read(addr, &REG_STATUS.to_be_bytes(), &mut status).is_ok() {
                return status[0] & 0x80 != 0;
            }
        }
    }
    true
}

/// Drop the last touch, so that [`tapped`] sees only a new one.
pub fn forget() -> Option<()> {
    let [a, b] = REG_STATUS.to_be_bytes();
    crate::board::with_i2c(|i2c| ADDRS.iter().any(|&addr| i2c.write(addr, &[a, b, 0]).is_ok())).map(drop)
}

impl Touch {
    pub fn new(rst: GPIO23<'static>) -> Result<Self, TouchError> {
        let delay = Delay::new();
        let mut rst = Output::new(rst, Level::Low, OutputConfig::default());
        delay.delay_millis(10);
        rst.set_high();
        delay.delay_millis(60);
        // Keep the pin driven high after the reset; leaking is fine, it lives forever.
        core::mem::forget(rst);

        let mut this = Self { addr: ADDRS[0] };
        let mut found = false;
        for addr in ADDRS {
            let mut id = [0u8; 4];
            if this.read_reg(addr, REG_PRODUCT_ID, &mut id).is_ok() {
                this.addr = addr;
                found = true;
                if id.get(..3) != Some(b"911") {
                    return Err(TouchError::BadId);
                }
                log::info!(
                    "GT911 id {} at {:#x}",
                    core::str::from_utf8(&id).unwrap_or("?"),
                    addr
                );
                break;
            }
        }
        if found { Ok(this) } else { Err(TouchError::NoDevice) }
    }

    fn read_reg(&mut self, addr: u8, reg: u16, buf: &mut [u8]) -> Result<(), TouchError> {
        crate::board::with_i2c(|i2c| i2c.write_read(addr, &reg.to_be_bytes(), buf))
            .ok_or(TouchError::NoBus)??;
        Ok(())
    }

    /// Reads current touches into `points`; returns the count. Returns 0 when
    /// no new data is ready.
    pub fn read(&mut self, points: &mut [TouchPoint; MAX_TOUCH_POINTS]) -> Result<usize, TouchError> {
        let addr = self.addr;
        let mut status = [0u8; 1];
        self.read_reg(addr, REG_STATUS, &mut status)?;
        let [status] = status;
        if status & 0x80 == 0 {
            return Ok(0);
        }
        let count = usize::from(status & 0x0F).min(MAX_TOUCH_POINTS);
        let mut raw = [0u8; MAX_TOUCH_POINTS * POINT_LEN];
        if let Some(buf) = raw.get_mut(..count * POINT_LEN) {
            if !buf.is_empty() {
                self.read_reg(addr, REG_POINTS, buf)?;
            }
        }
        let [a, b] = REG_STATUS.to_be_bytes();
        crate::board::with_i2c(|i2c| i2c.write(addr, &[a, b, 0])).ok_or(TouchError::NoBus)??;

        let mut n = 0;
        for (chunk, out) in raw.chunks_exact(POINT_LEN).take(count).zip(points.iter_mut()) {
            if let [id, xl, xh, yl, yh, sl, sh, _] = *chunk {
                let x = u16::from_le_bytes([xl, xh]).min(PANEL_W - 1);
                let y = u16::from_le_bytes([yl, yh]).min(PANEL_H - 1);
                // Raw coordinates: the BSP mirrors x and y, but the picture
                // is turned 180 degrees for the case (`FrameBuffer`), which
                // undoes that.
                *out = TouchPoint {
                    x,
                    y,
                    strength: u16::from_le_bytes([sl, sh]),
                    id: u16::from(id),
                };
                n += 1;
            }
        }
        Ok(n)
    }
}
