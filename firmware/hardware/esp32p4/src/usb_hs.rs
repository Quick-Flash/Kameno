/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! High-speed (480 Mbit/s) USB CDC-ACM device link on the USB-A OTG port,
//! for fast file uploads with `kameno-protocol` (same protocol as `usb.rs`).
//!
//! When no gamepad or link cable is attached, `gamepad::run` alternates
//! briefly into this device mode; if a PC host enumerates the port, it stays
//! active until the host disconnects or suspends.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use embassy_futures::select::{Either3, select, select3};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::pipe::Pipe;
use embassy_time::{Duration, Timer, with_timeout};
use embassy_usb::class::cdc_acm::device::{CdcAcmClass, Config as CdcConfig, State};
use embassy_usb::{Builder, Config};
use esp_hal::peripherals::USB_HS;
use esp_hal::usb::otg::Usb;
use esp_hal::usb::otg::embassy_usb_device::{Config as DriverConfig, Driver};
use log::info;

use crate::cable;

/// High-speed bulk endpoint packet size (USB 2.0 HS).
const PACKET: usize = 512;
/// How long to wait for a PC host to enumerate before returning to host mode.
const LISTEN_TURN: Duration = Duration::from_millis(1500);
/// Drop outbound replies if the host stops reading.
const WRITE_TIMEOUT: Duration = Duration::from_millis(200);

/// 32 KiB RX pipe in PSRAM (matches SD `CHUNK`), 2 KiB TX pipe in PSRAM.
#[unsafe(link_section = ".bss.psram")]
static RX: Pipe<CriticalSectionRawMutex, 32768> = Pipe::new();
#[unsafe(link_section = ".bss.psram")]
static TX: Pipe<CriticalSectionRawMutex, 2048> = Pipe::new();
static UP: AtomicBool = AtomicBool::new(false);

/// Whether a PC host is currently connected on the high-speed USB-A port.
pub fn up() -> bool {
    UP.load(Relaxed)
}

/// Wait for bytes from the high-speed USB host.
pub async fn read(buf: &mut [u8]) -> usize {
    if buf.is_empty() {
        return 0;
    }
    RX.read(buf).await
}

/// Stream bulk bytes from the high-speed USB host into `buf`.
pub async fn read_bulk(buf: &mut [u8]) -> usize {
    if buf.is_empty() {
        return 0;
    }
    RX.read(buf).await
}

/// Send reply bytes to the high-speed USB host.
pub async fn write_all(mut data: &[u8]) {
    if !UP.load(Relaxed) {
        return;
    }
    while !data.is_empty() {
        match with_timeout(WRITE_TIMEOUT, TX.write(data)).await {
            Ok(n) if n > 0 => data = data.get(n..).unwrap_or(&[]),
            _ => return,
        }
    }
}

/// Buffers lent to the USB-HS device stack (boxed inside `gamepad::run`).
pub(crate) struct Buffers {
    packets: [u8; 2048],
    config: [u8; 256],
    bos: [u8; 256],
    control: [u8; 64],
}

impl Buffers {
    pub(crate) const fn new() -> Self {
        Self {
            packets: [0; 2048],
            config: [0; 256],
            bos: [0; 256],
            control: [0; 64],
        }
    }
}

struct Connected;

impl Connected {
    fn new() -> Self {
        info!("usb-hs: host connected (high-speed CDC-ACM)");
        UP.store(true, Relaxed);
        Self
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        UP.store(false, Relaxed);
        info!("usb-hs: host disconnected");
    }
}

/// Run as a USB 2.0 High-Speed CDC-ACM device on the USB-A port. Returns
/// after [`LISTEN_TURN`] if no host enumerates, or once the host disconnects
/// or a link cable is requested.
pub(crate) async fn device(usb: USB_HS<'_>, buffers: &mut Buffers) {
    let driver = Driver::new(Usb::new_hs(usb), &mut buffers.packets, DriverConfig::default());
    let mut config = Config::new(0x1209, 0x0002);
    config.manufacturer = Some("Kameno");
    config.product = Some("Kameno HS");
    config.serial_number = Some("P4HS");
    config.self_powered = true;
    config.max_power = 0;
    // Interface Association Descriptor (required for CDC-ACM).
    config.device_class = 0xEF;
    config.device_sub_class = 0x02;
    config.device_protocol = 0x01;

    let mut state = State::new();
    let mut builder = Builder::new(
        driver,
        config,
        &mut buffers.config,
        &mut buffers.bos,
        &mut [],
        &mut buffers.control,
    );
    let cdc = CdcAcmClass::new(&mut builder, &mut state, CdcConfig::new());
    let mut device = builder.build();
    let (mut tx_ep, mut rx_ep) = cdc.split();

    let bus = async {
        loop {
            device.run_until_suspend().await;
            if UP.load(Relaxed) {
                return;
            }
            device.wait_resume().await;
        }
    };

    let serve = async {
        rx_ep.wait_connection().await;
        let _connected = Connected::new();
        let rx_loop = async {
            let mut pkt = [0u8; PACKET];
            loop {
                match rx_ep.read_packet(&mut pkt).await {
                    Ok(n) if n > 0 => {
                        let mut off = 0;
                        while off < n {
                            off += RX.write(&pkt[off..n]).await;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
        };
        let tx_loop = async {
            let mut pkt = [0u8; PACKET];
            loop {
                let n = TX.read(&mut pkt).await;
                if tx_ep.write_packet(&pkt[..n]).await.is_err() {
                    return;
                }
                if n == PACKET && tx_ep.write_packet(&[]).await.is_err() {
                    return;
                }
            }
        };
        select(rx_loop, tx_loop).await;
    };

    let limit = async {
        Timer::after(LISTEN_TURN).await;
        while UP.load(Relaxed) && !cable::wanted() {
            Timer::after_millis(100).await;
        }
    };

    match select3(bus, serve, limit).await {
        Either3::First(()) | Either3::Second(()) | Either3::Third(()) => {}
    }
}
