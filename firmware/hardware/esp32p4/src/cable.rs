/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small datagrams to another frame over a cable between the USB-A ports.
//!
//! One frame has to be the USB device. Nobody chooses: while a link is
//! wanted and nothing is plugged in, `gamepad::run`, which owns the port,
//! takes turns between host and device for times of random length, until one
//! frame finds the other. Both ends of the interface then come here.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use embassy_futures::select::{Either3, select, select3};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embassy_usb::driver::{Endpoint, EndpointIn, EndpointOut};
use embassy_usb::{Builder, Config};
use embassy_usb_driver::host::{HostError, PipeError, UsbPipe, pipe};
use esp_hal::peripherals::USB_HS;
use esp_hal::usb::otg::Usb;
use esp_hal::usb::otg::embassy_usb_device::{Config as DriverConfig, Driver};
use log::info;

/// Longest datagram. The queues are in internal RAM: no longer than needed.
pub const DATAGRAM: usize = 49;
/// Longest USB packet; a datagram is one.
const PACKET: usize = 64;

struct Datagram {
    bytes: [u8; DATAGRAM],
    len: u8,
}

type Queue<const N: usize> = Channel<CriticalSectionRawMutex, Datagram, N>;
/// As many as the link has under way.
static OUT: Queue<4> = Channel::new();
static IN: Queue<2> = Channel::new();
static WANTED: AtomicBool = AtomicBool::new(false);
static UP: AtomicBool = AtomicBool::new(false);

/// Look for another frame on the port, or stop.
pub fn want(wanted: bool) {
    WANTED.store(wanted, Relaxed);
}

pub(crate) fn wanted() -> bool {
    WANTED.load(Relaxed)
}

/// Another frame is on the cable.
pub fn up() -> bool {
    UP.load(Relaxed)
}

/// Queue a datagram, once there is room; dropped if the cable is stuck.
pub async fn send(bytes: &[u8]) {
    let mut datagram = Datagram { bytes: [0; DATAGRAM], len: bytes.len() as u8 };
    if let Some(slot) = datagram.bytes.get_mut(..bytes.len()) {
        slot.copy_from_slice(bytes);
        let _ = with_timeout(STUCK, OUT.send(datagram)).await;
    }
}

/// The next datagram; returns its length. One that is longer than `buf` is
/// cut off.
pub async fn receive(buf: &mut [u8]) -> usize {
    let datagram = IN.receive().await;
    let len = usize::from(datagram.len).min(buf.len());
    buf[..len].copy_from_slice(&datagram.bytes[..len]);
    len
}

/// [`UP`] while this lives.
struct Connected;

impl Connected {
    fn new(role: &str) -> Self {
        info!("cable: another frame, this one is the {}", role);
        OUT.clear();
        IN.clear();
        UP.store(true, Relaxed);
        Self
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        info!("cable: gone");
        UP.store(false, Relaxed);
    }
}

/// Without room for it, the other frame has to wait with the next one.
async fn arrived(packet: [u8; PACKET], len: usize) {
    let mut bytes = [0; DATAGRAM];
    bytes.copy_from_slice(&packet[..DATAGRAM]);
    IN.send(Datagram { bytes, len: len.min(DATAGRAM) as u8 }).await;
}

async fn not_wanted() {
    while wanted() {
        Timer::after_millis(100).await;
    }
}

/// The other frame always takes datagrams. If one is stuck for this long, the
/// connection is broken, and has to be made again.
const STUCK: Duration = Duration::from_millis(300);

/// How long to stay in a role: never as long as the other frame twice.
pub(crate) fn turn() -> Duration {
    Duration::from_millis(700 + crate::now_us() / 7 % 900)
}

/// Whether to go on after a failed transfer: at 480 Mbit/s one misses its
/// slot of 125 us every few seconds, and whoever uses the cable sends lost
/// datagrams again.
fn passes(error: &PipeError, failed: &mut u8) -> bool {
    *failed += 1;
    matches!(error, PipeError::BadResponse) && *failed < 20
}

/// Serve the other frame as its USB host, until it fails or the link is no
/// longer wanted.
pub(crate) async fn host(
    mut input: impl UsbPipe<pipe::Interrupt, pipe::In>,
    mut output: impl UsbPipe<pipe::Interrupt, pipe::Out>,
) -> Result<(), HostError> {
    let _connected = Connected::new("host");
    let read = async {
        let mut failed = 0;
        loop {
            let mut bytes = [0; PACKET];
            match input.request_in(&mut bytes).await {
                Ok(len) => {
                    failed = 0;
                    arrived(bytes, len).await;
                }
                Err(e) if !passes(&e, &mut failed) => return e,
                Err(_) => {}
            }
        }
    };
    let write = async {
        let mut failed = 0;
        loop {
            let datagram = OUT.receive().await;
            match with_timeout(STUCK, output.request_out(&datagram.bytes[..usize::from(datagram.len)], false)).await {
                Ok(Ok(())) => failed = 0,
                Ok(Err(e)) if !passes(&e, &mut failed) => return e,
                Ok(Err(_)) => {}
                Err(_) => {
                    info!("cable: stuck");
                    return PipeError::Timeout;
                }
            }
        }
    };
    match select3(read, write, not_wanted()).await {
        Either3::First(e) | Either3::Second(e) => Err(e.into()),
        Either3::Third(()) => Ok(()),
    }
}

/// What the device side lends the USB stack.
pub(crate) struct Buffers {
    packets: [u8; 256],
    config: [u8; 128],
    bos: [u8; 32],
    control: [u8; 64],
}

impl Buffers {
    pub(crate) const fn new() -> Self {
        Self { packets: [0; 256], config: [0; 128], bos: [0; 32], control: [0; 64] }
    }
}

/// Be a USB device for a [`turn`], or as long as a host keeps the bus alive
/// and the link is wanted.
pub(crate) async fn device(usb: USB_HS<'_>, buffers: &mut Buffers) {
    let driver = Driver::new(Usb::new_hs(usb), &mut buffers.packets, DriverConfig::default());
    // The test id of pid.codes: only frames look for it, by its interface.
    let mut config = Config::new(0x1209, 0x0001);
    config.self_powered = true;
    let mut builder = Builder::new(driver, config, &mut buffers.config, &mut buffers.bos, &mut [], &mut buffers.control);
    let (class, subclass, protocol) = hid_gamepad::usb::LINK_CABLE;
    let (mut input, mut output) = {
        let mut function = builder.function(class, subclass, protocol);
        let mut interface = function.interface();
        let mut setting = interface.alt_setting(class, subclass, protocol, None);
        (setting.endpoint_interrupt_in(None, PACKET as u16, 1), setting.endpoint_interrupt_out(None, PACKET as u16, 1))
    };
    let mut device = builder.build();
    let end = Instant::now() + turn();
    let bus = async {
        loop {
            device.run_until_suspend().await;
            // Silent: the host left, or never came.
            if up() {
                return;
            }
            device.wait_resume().await;
        }
    };
    let serve = async {
        output.wait_enabled().await;
        let _connected = Connected::new("device");
        let read = async {
            loop {
                let mut bytes = [0; PACKET];
                match output.read_transfer(&mut bytes).await {
                    Ok(len) => arrived(bytes, len).await,
                    Err(_) => return,
                }
            }
        };
        let write = async {
            loop {
                let datagram = OUT.receive().await;
                let written = with_timeout(STUCK, input.write_transfer(&datagram.bytes[..usize::from(datagram.len)], false)).await;
                if !matches!(written, Ok(Ok(()))) {
                    info!("cable: stuck");
                    return;
                }
            }
        };
        select(read, write).await;
    };
    let limit = async {
        Timer::at(end).await;
        while up() && wanted() {
            Timer::after_millis(100).await;
        }
    };
    select3(bus, serve, limit).await;
}
