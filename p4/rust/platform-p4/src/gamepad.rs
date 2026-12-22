/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game controllers on the USB-A port (OTG high speed, as host). One device,
//! plugged in directly: no hubs. Bluetooth is a stub (PLAN.md Later).

use alloc::boxed::Box;
use alloc::vec;
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use embassy_usb_driver::host::{DeviceEvent, HostError, PipeError, UsbHostAllocator, UsbHostController, UsbPipe, pipe};
use embassy_usb_driver::{EndpointAddress, EndpointInfo, EndpointInterval, EndpointType, Speed};
use esp_hal::peripherals::USB_HS;
use esp_hal::usb::otg::Usb;
use esp_hal::usb::otg::embassy_usb_host::Driver;
use hid_gamepad::map::Pad;
use hid_gamepad::usb::{self, Endpoint, Interface, Kind};
use hid_gamepad::{GamepadLayout, GamepadState};
use log::{info, warn};

use crate::board::EspError;

/// What is plugged into the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    Empty,
    /// Not a controller, or one that could not be started.
    Unknown { vendor: u16, product: u16 },
    Pad(Pad, GamepadState),
}

static USB: Mutex<CriticalSectionRawMutex, Cell<Option<USB_HS<'static>>>> = Mutex::new(Cell::new(None));
static PORT: Mutex<CriticalSectionRawMutex, Cell<Port>> = Mutex::new(Cell::new(Port::Empty));
static CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub(crate) fn install(usb: USB_HS<'static>) {
    USB.lock(|u| u.set(Some(usb)));
}

/// What is plugged in now, and what is held on it.
pub fn port() -> Port {
    PORT.lock(Cell::get)
}

/// Wait for [`port`] to change (one waiter).
pub async fn changed() {
    CHANGED.wait().await;
}

fn publish(port: Port) {
    if PORT.lock(|p| p.replace(port)) != port {
        CHANGED.signal(());
    }
}

/// Run the USB port.
pub async fn run() {
    let Some(usb) = USB.lock(Cell::take) else { return };
    let mut host = Driver::new(Usb::new_hs(usb));
    let devices = host.allocator();
    let mut event = host.wait_for_device_event().await;
    loop {
        info!("usb host: {:?}", event);
        publish(Port::Empty);
        let DeviceEvent::Connected(speed) = event else {
            event = host.wait_for_device_event().await;
            continue;
        };
        event = match select(host.wait_for_device_event(), serve(&devices, speed)).await {
            Either::First(event) => event,
            Either::Second(error) => {
                warn!("usb host: device given up: {:?}", error);
                if let Port::Pad(Pad { vendor, product, .. }, _) = port() {
                    publish(Port::Unknown { vendor, product });
                }
                host.wait_for_device_event().await
            }
        };
    }
}

/// The only device's address.
const ADDRESS: u8 = 1;
/// Longest configuration and report descriptors read.
const DESCRIPTOR_MAX: usize = 1024;
const GET_DESCRIPTOR: u8 = 6;

/// A request's eight bytes.
fn setup(kind: u8, request: u8, value: u16, index: u16, length: usize) -> [u8; 8] {
    let ([v0, v1], [i0, i1], [l0, l1]) = (value.to_le_bytes(), index.to_le_bytes(), (length as u16).to_le_bytes());
    [kind, request, v0, v1, i0, i1, l0, l1]
}

fn control<'d, A: UsbHostAllocator<'d>>(devices: &A, address: u8, max_packet: u16) -> Result<A::Pipe<pipe::Control, pipe::InOut>, HostError> {
    let endpoint = EndpointInfo::new(EndpointAddress::from(0), EndpointType::Control, max_packet, EndpointInterval::NONE);
    devices.alloc_pipe(address, &endpoint, None)
}

fn interrupt<'d, A: UsbHostAllocator<'d>, D: pipe::Direction>(devices: &A, speed: Speed, e: Endpoint) -> Result<A::Pipe<pipe::Interrupt, D>, HostError> {
    let interval = EndpointInterval::from_b_interval(speed, EndpointType::Interrupt, e.interval);
    devices.alloc_pipe(ADDRESS, &EndpointInfo::new(EndpointAddress::from(e.address), EndpointType::Interrupt, e.max_packet, interval), None)
}

/// Read into all of `buf`, with a few tries: a device may still be starting.
async fn read<P: UsbPipe<pipe::Control, pipe::InOut>>(pipe: &mut P, setup: [u8; 8], buf: &mut [u8]) -> Result<(), HostError> {
    let mut tries = 0;
    loop {
        match pipe.control_in(&setup, buf).await {
            Ok(n) if n == buf.len() => return Ok(()),
            Ok(_) => return Err(HostError::InvalidDescriptor),
            Err(e) if tries == 5 || e == PipeError::Disconnected => return Err(e.into()),
            Err(_) => tries += 1,
        }
        Timer::after_millis(20).await;
    }
}

/// Set up the device just reset and publish its reports, until it fails.
async fn serve<'d, A: UsbHostAllocator<'d>>(devices: &A, speed: Speed) -> Result<(), HostError> {
    // The first eight bytes hold endpoint 0's packet size.
    let mut device = [0u8; 18];
    let mut ep0 = control(devices, 0, if speed == Speed::Low { 8 } else { 64 })?;
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x100, 0, 8), &mut device[..8]).await?;
    ep0.control_out(&setup(0, 5, u16::from(ADDRESS), 0, 0), &[]).await?;
    drop(ep0);
    Timer::after_millis(10).await;

    let mut ep0 = control(devices, ADDRESS, u16::from(device[7]))?;
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x100, 0, 18), &mut device).await?;
    let vendor = u16::from_le_bytes([device[8], device[9]]);
    let product = u16::from_le_bytes([device[10], device[11]]);
    info!("usb host: {:?} speed device {:04x}:{:04x}, class {:02x}", speed, vendor, product, device[4]);
    publish(Port::Unknown { vendor, product });

    let mut header = [0u8; 9];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x200, 0, 9), &mut header).await?;
    let mut config = vec![0u8; usize::from(u16::from_le_bytes([header[2], header[3]])).min(DESCRIPTOR_MAX)];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x200, 0, config.len()), &mut config).await?;
    ep0.control_out(&setup(0, 9, u16::from(header[5]), 0, 0), &[]).await?;

    for interface in usb::interfaces(&config, vendor, product) {
        let mut layout = None;
        if interface.kind == Kind::Hid {
            let number = u16::from(interface.number);
            let mut report = vec![0u8; usize::from(interface.report_descriptor).min(DESCRIPTOR_MAX)];
            read(&mut ep0, setup(0x81, GET_DESCRIPTOR, 0x2200, number, report.len()), &mut report).await?;
            match GamepadLayout::parse(&report) {
                Ok(l) => layout = Some(Box::new(l)),
                Err(e) => {
                    info!("usb host: interface {} is no controller: {:?}", number, e);
                    continue;
                }
            }
            // Report only changes; optional for the device.
            let _ = ep0.control_out(&setup(0x21, 0x0a, 0, number, 0), &[]).await;
        }
        drop(ep0);
        let pad = Pad { vendor, product, kind: interface.kind };
        info!("usb host: controller {:?}", pad);
        return play(devices, speed, interface, pad, layout.as_deref()).await;
    }
    info!("usb host: nothing here is a controller");
    core::future::pending().await
}

/// Start the controller and publish what is held.
async fn play<'d, A: UsbHostAllocator<'d>>(devices: &A, speed: Speed, interface: Interface, pad: Pad, layout: Option<&GamepadLayout>) -> Result<(), HostError> {
    let mut input = interrupt::<A, pipe::In>(devices, speed, interface.input)?;
    let mut output = match interface.output {
        Some(e) => Some(interrupt::<A, pipe::Out>(devices, speed, e)?),
        None => None,
    };
    let mut report = [0u8; 64];
    let mut state = GamepadState::default();
    let mut errors = 0;
    loop {
        if let Some(output) = &mut output {
            start(pad.kind, &mut input, output, &mut report).await?;
        }
        publish(Port::Pad(pad, state));
        loop {
            // A Switch pad reports all the time once started; others only
            // when something changes.
            let read = input.request_in(&mut report);
            let n = if pad.kind == Kind::SwitchPro {
                match with_timeout(Duration::from_secs(1), read).await {
                    Ok(n) => n,
                    Err(_) => {
                        warn!("usb host: controller went quiet; starting it again");
                        break;
                    }
                }
            } else {
                read.await
            };
            let n = match n {
                Ok(n) => n,
                Err(e) if errors == 20 || e == PipeError::Disconnected => return Err(e.into()),
                Err(_) => {
                    errors += 1;
                    Timer::after_millis(10).await;
                    continue;
                }
            };
            errors = 0;
            let report = report.get(..n).unwrap_or(&[]);
            match layout {
                Some(layout) => {
                    layout.decode(report, &mut state);
                }
                None => state = usb::decode(pad.kind, report).unwrap_or(state),
            }
            publish(Port::Pad(pad, state));
        }
    }
}

/// What a controller needs before it reports.
async fn start<I: UsbPipe<pipe::Interrupt, pipe::In>, O: UsbPipe<pipe::Interrupt, pipe::Out>>(kind: Kind, input: &mut I, output: &mut O, report: &mut [u8]) -> Result<(), HostError> {
    match kind {
        Kind::Hid => {}
        Kind::Xbox360 => send(output, &usb::XBOX_360_START).await?,
        Kind::XboxOne => send(output, &usb::XBOX_ONE_START).await?,
        Kind::SwitchPro => {
            for command in usb::SWITCH_HANDSHAKE {
                send(output, &[&command]).await?;
                if !answered(input, report, |r| r.starts_with(&[0x81, command[1]])).await {
                    info!("usb host: no answer to {:02x?}", command);
                }
            }
            for (count, command) in (0..).zip(usb::SWITCH_SETUP) {
                send(output, &[&usb::switch_command(count, command)]).await?;
                if !answered(input, report, |r| r.first() == Some(&0x21) && r.get(14) == Some(&command[0])).await {
                    info!("usb host: no answer to {:02x?}", command);
                }
            }
        }
    }
    Ok(())
}

async fn send<O: UsbPipe<pipe::Interrupt, pipe::Out>>(output: &mut O, packets: &[&[u8]]) -> Result<(), HostError> {
    for packet in packets {
        with_timeout(Duration::from_millis(200), output.request_out(packet, false)).await.map_err(|_| PipeError::Timeout)??;
    }
    Ok(())
}

/// Read reports until one is the `answer`, for a tenth of a second.
async fn answered<I: UsbPipe<pipe::Interrupt, pipe::In>>(input: &mut I, report: &mut [u8], answer: impl Fn(&[u8]) -> bool) -> bool {
    with_timeout(Duration::from_millis(100), async {
        loop {
            match input.request_in(report).await {
                Ok(n) if report.get(..n).is_some_and(&answer) => return,
                Ok(_) => {}
                Err(_) => Timer::after_millis(5).await,
            }
        }
    })
    .await
    .is_ok()
}

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

/// Bluetooth connection changes, for whoever drives pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    Connected { gamepad: bool },
    Disconnected,
    NothingFound,
}

/// Start the Bluetooth host.
pub async fn init() -> Result<(), EspError> {
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        warn!("gamepad: Bluetooth not implemented yet (PLAN.md Later)");
    }
    Err(NOT_SUPPORTED)
}

/// Scan for `seconds` and connect the first controller found.
pub fn pair(_seconds: u32) -> Result<(), EspError> {
    Err(NOT_SUPPORTED)
}

pub async fn next_event() -> PadEvent {
    core::future::pending().await
}

/// Advertise `name` and manufacturer data `mfg` until the next call.
pub fn beacon(_name: &core::ffi::CStr, _mfg: &[u8]) -> Result<(), EspError> {
    Err(NOT_SUPPORTED)
}
