/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game controllers on the USB-A port (OTG high speed, as host), for two
//! players: one plugged in directly, or several through a hub. Bluetooth is
//! a stub (ROADMAP.md).

use alloc::vec;
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_futures::join::join_array;
use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::{CriticalSectionRawMutex, NoopRawMutex};
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use embassy_usb_driver::host::{DeviceEvent, HostError, PipeError, SplitInfo, SplitSpeed, UsbHostAllocator, UsbHostController, UsbPipe, pipe};
use embassy_usb_driver::{EndpointAddress, EndpointInfo, EndpointInterval, EndpointType, Speed};
use esp_hal::peripherals::USB_HS;
use esp_hal::usb::otg::Usb;
use esp_hal::usb::otg::embassy_usb_host::Driver;
use hid_gamepad::map::Pad;
use hid_gamepad::usb::{self, Endpoint, Interface, Kind};
use hid_gamepad::{GamepadLayout, GamepadState};
use log::{info, warn};

use crate::board::EspError;
use crate::cable;
use crate::usb_hs;

/// What is plugged into the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    Empty,
    /// Not a controller, or one that could not be started.
    Unknown { vendor: u16, product: u16 },
    Pad(Pad, GamepadState),
}

pub const PLAYERS: usize = 2;
pub type Pads = [Option<(Pad, GamepadState)>; PLAYERS];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Plugged {
    pads: Pads,
    /// The player who pressed something last.
    last: usize,
    unknown: Option<(u16, u16)>,
}

static USB: Mutex<CriticalSectionRawMutex, Cell<Option<USB_HS<'static>>>> = Mutex::new(Cell::new(None));
static PLUGGED: Mutex<CriticalSectionRawMutex, Cell<Plugged>> =
    Mutex::new(Cell::new(Plugged { pads: [None; PLAYERS], last: 0, unknown: None }));
static CHANGED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub(crate) fn install(usb: USB_HS<'static>) {
    USB.lock(|u| u.set(Some(usb)));
}

/// Each player's controller, and what is held on it.
pub fn pads() -> Pads {
    PLUGGED.lock(Cell::get).pads
}

/// The controller used last, or what else is plugged in.
pub fn port() -> Port {
    let Plugged { pads, last, unknown } = PLUGGED.lock(Cell::get);
    let used = pads.get(last).copied().flatten().or(pads.into_iter().flatten().next());
    match (used, unknown) {
        (Some((pad, state)), _) => Port::Pad(pad, state),
        (None, Some((vendor, product))) => Port::Unknown { vendor, product },
        (None, None) => Port::Empty,
    }
}

/// Wait for [`pads`] or [`port`] to change (one waiter).
pub async fn changed() {
    CHANGED.wait().await;
}

fn update<R>(change: impl FnOnce(&mut Plugged) -> R) -> R {
    let (result, changed) = PLUGGED.lock(|cell| {
        let before = cell.get();
        let mut now = before;
        let result = change(&mut now);
        cell.set(now);
        (result, now != before)
    });
    if changed {
        CHANGED.signal(());
    }
    result
}

/// A player's place, free again when dropped.
struct Player(usize);

impl Player {
    /// The first free one.
    fn take(pad: Pad) -> Option<Self> {
        update(|p| {
            let place = p.pads.iter().position(Option::is_none)?;
            *p.pads.get_mut(place)? = Some((pad, GamepadState::default()));
            Some(Self(place))
        })
    }

    fn publish(&self, pad: Pad, state: GamepadState) {
        update(|p| {
            let Some(place) = p.pads.get_mut(self.0) else { return };
            // A resting stick's jitter is no use.
            let used = |s: GamepadState| (s.buttons, s.directions());
            if place.is_some_and(|(_, before)| used(before) != used(state)) {
                p.last = self.0;
            }
            *place = Some((pad, state));
        });
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        update(|p| {
            if let Some(place) = p.pads.get_mut(self.0) {
                *place = None;
            }
        });
    }
}

/// Run the USB port. Large: box it.
pub async fn run() -> ! {
    let Some(mut usb) = USB.lock(Cell::take) else { core::future::pending().await };
    let mut buffers = cable::Buffers::new();
    let mut hs_buffers = usb_hs::Buffers::new();
    loop {
        serve_port(usb.reborrow()).await;
        if cable::wanted() {
            cable::device(usb.reborrow(), &mut buffers).await;
        } else {
            usb_hs::device(usb.reborrow(), &mut hs_buffers).await;
        }
    }
}

/// Be the host, until it is time to be another frame's device.
async fn serve_port(usb: USB_HS<'_>) {
    let mut host = Driver::new(Usb::new_hs(usb));
    if !cable::wanted() {
        limit_to_full_speed().await;
    }
    let devices = host.allocator();
    let mut event = None;
    loop {
        let now = match event.take() {
            Some(event) => event,
            None => match select(host.wait_for_device_event(), turn_over()).await {
                Either::First(event) => event,
                Either::Second(()) => return,
            },
        };
        info!("usb host: {:?}", now);
        update(|p| p.unknown = None);
        let DeviceEvent::Connected(speed) = now else { continue };
        match select(host.wait_for_device_event(), root(&devices, speed)).await {
            Either::First(next) => event = Some(next),
            Either::Second(error) => warn!("usb host: device given up: {:?}", error),
        }
    }
}

/// Until a link is wanted, or for a brief idle turn before checking for a
/// PC host on the high-speed USB-A CDC-ACM device interface.
async fn turn_over() {
    if cable::wanted() {
        Timer::after(cable::turn()).await;
    } else {
        Timer::after_millis(1500).await;
    }
}

/// Have the port, and so a hub on it, run at 12 Mbit/s. Controllers run at
/// that; behind a hub at 480 Mbit/s they need split transactions, which the
/// host driver doesn't have. Not while looking for another frame, which is
/// polled eight times as often at 480 Mbit/s.
async fn limit_to_full_speed() {
    let register = |offset: usize| (USB_HS::PTR as usize + offset) as *mut u32;
    let (gusbcfg, gintsts, hcfg) = (register(0x0c), register(0x14), register(0x400));
    // SAFETY: the controller is clocked (`Driver::new`) and unused until the
    // first `wait_for_device_event`, which keeps these bits.
    unsafe {
        // Host mode, for the host registers to work.
        gusbcfg.write_volatile(gusbcfg.read_volatile() | 1 << 29);
        while gintsts.read_volatile() & 1 == 0 {
            Timer::after_millis(1).await;
        }
        // FSLSS: full and low speed only.
        hcfg.write_volatile(hcfg.read_volatile() | 1 << 2);
    }
}

/// How to reach a device.
#[derive(Clone, Copy)]
struct Device {
    address: u8,
    speed: Speed,
    /// For a low-speed device behind a hub.
    split: Option<SplitInfo>,
}

/// The address of the device in the port; a hub's own get the ones after it.
const ADDRESS: u8 = 1;
/// Longest configuration and report descriptors read.
const DESCRIPTOR_MAX: usize = 1024;
const GET_DESCRIPTOR: u8 = 6;

/// A request's eight bytes.
fn setup(kind: u8, request: u8, value: u16, index: u16, length: usize) -> [u8; 8] {
    let ([v0, v1], [i0, i1], [l0, l1]) = (value.to_le_bytes(), index.to_le_bytes(), (length as u16).to_le_bytes());
    [kind, request, v0, v1, i0, i1, l0, l1]
}

type Control<'d, A> = <A as UsbHostAllocator<'d>>::Pipe<pipe::Control, pipe::InOut>;

fn control<'d, A: UsbHostAllocator<'d>>(devices: &A, device: Device, max_packet: u16) -> Result<Control<'d, A>, HostError> {
    let endpoint = EndpointInfo::new(EndpointAddress::from(0), EndpointType::Control, max_packet, EndpointInterval::NONE);
    devices.alloc_pipe(device.address, &endpoint, device.split)
}

fn interrupt<'d, A: UsbHostAllocator<'d>, D: pipe::Direction>(devices: &A, device: Device, e: Endpoint) -> Result<A::Pipe<pipe::Interrupt, D>, HostError> {
    let interval = EndpointInterval::from_b_interval(device.speed, EndpointType::Interrupt, e.interval);
    let endpoint = EndpointInfo::new(EndpointAddress::from(e.address), EndpointType::Interrupt, e.max_packet, interval);
    devices.alloc_pipe(device.address, &endpoint, device.split)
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

/// Give the device just reset, still at address 0, its address.
async fn set_address<'d, A: UsbHostAllocator<'d>>(devices: &A, device: Device) -> Result<Control<'d, A>, HostError> {
    // The first eight bytes hold endpoint 0's packet size.
    let mut start = [0u8; 8];
    let mut ep0 = control(devices, Device { address: 0, ..device }, if device.speed == Speed::Low { 8 } else { 64 })?;
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x100, 0, 8), &mut start).await?;
    ep0.control_out(&setup(0, 5, u16::from(device.address), 0, 0), &[]).await?;
    drop(ep0);
    Timer::after_millis(10).await;
    control(devices, device, u16::from(start[7]))
}

/// Serve the device in the port, until it fails.
async fn root<'d, A: UsbHostAllocator<'d>>(devices: &A, speed: Speed) -> Result<(), HostError> {
    let device = Device { address: ADDRESS, speed, split: None };
    let mut ep0 = set_address(devices, device).await?;
    let mut descriptor = [0u8; 18];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x100, 0, 18), &mut descriptor).await?;
    if descriptor[4] == CLASS_HUB { hub(devices, ep0).await } else { serve(devices, device, ep0).await }
}

const CLASS_HUB: u8 = 9;
/// Most ports of a hub that are used.
const HUB_PORTS: usize = 7;
/// Port features and, by the same number, their bits in its status.
const CONNECTION: u16 = 0;
const RESET: u16 = 4;
const POWER: u16 = 8;
const LOW_SPEED: u16 = 9;
const CONNECTION_CHANGED: u16 = 16;
const RESET_CHANGED: u16 = 20;

/// The hub's endpoint 0, for its ports in turn.
type Hub<'d, A> = embassy_sync::mutex::Mutex<NoopRawMutex, Control<'d, A>>;

/// Serve what is plugged into a hub, until the hub fails.
async fn hub<'d, A: UsbHostAllocator<'d>>(devices: &A, mut ep0: Control<'d, A>) -> Result<(), HostError> {
    let mut config = [0u8; 9];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x200, 0, 9), &mut config).await?;
    ep0.control_out(&setup(0, 9, u16::from(config[5]), 0, 0), &[]).await?;
    let mut descriptor = [0u8; 7];
    read(&mut ep0, setup(0xa0, GET_DESCRIPTOR, 0x2900, 0, 7), &mut descriptor).await?;
    let ports = usize::from(descriptor[2]);
    info!("usb host: hub with {} ports", ports);
    for port in 1..=ports.min(HUB_PORTS) {
        ep0.control_out(&setup(0x23, 3, POWER, port as u16, 0), &[]).await?;
    }
    // Power is good after this many 2 ms.
    Timer::after_millis(u64::from(descriptor[5]) * 2).await;
    let hub = Hub::<A>::new(ep0);
    join_array::<_, HUB_PORTS>(core::array::from_fn(|i| {
        let hub = &hub;
        async move {
            if i < ports {
                hub_port::<A>(devices, hub, i as u8 + 1).await;
            }
        }
    }))
    .await;
    Ok(())
}

/// Serve what is plugged into one port of a hub, one device after another.
async fn hub_port<'d, A: UsbHostAllocator<'d>>(devices: &A, hub: &Hub<'d, A>, port: u8) {
    loop {
        Timer::after_millis(200).await;
        if !port_status::<A>(&mut *hub.lock().await, port).await.is_ok_and(|s| s & 1 << CONNECTION != 0) {
            continue;
        }
        let _ = port_clear::<A>(&mut *hub.lock().await, port, CONNECTION_CHANGED).await;
        match select(unplugged::<A>(hub, port), attached::<A>(devices, hub, port)).await {
            Either::First(()) => info!("usb host: hub port {} unplugged", port),
            Either::Second(result) => {
                warn!("usb host: hub port {}: {:?}; trying again", port, result);
                Timer::after_secs(2).await;
            }
        }
        update(|p| p.unknown = None);
    }
}

async fn port_status<'d, A: UsbHostAllocator<'d>>(ep0: &mut Control<'d, A>, port: u8) -> Result<u32, HostError> {
    let mut status = [0u8; 4];
    read(ep0, setup(0xa3, 0, 0, u16::from(port), 4), &mut status).await?;
    Ok(u32::from_le_bytes(status))
}

async fn port_clear<'d, A: UsbHostAllocator<'d>>(ep0: &mut Control<'d, A>, port: u8, feature: u16) -> Result<(), HostError> {
    Ok(ep0.control_out(&setup(0x23, 1, feature, u16::from(port), 0), &[]).await?)
}

async fn unplugged<'d, A: UsbHostAllocator<'d>>(hub: &Hub<'d, A>, port: u8) {
    loop {
        Timer::after_millis(200).await;
        let status = port_status::<A>(&mut *hub.lock().await, port).await;
        // Changed: out and in again since the last look.
        if status.is_ok_and(|s| s & 1 << CONNECTION == 0 || s & 1 << CONNECTION_CHANGED != 0) {
            return;
        }
    }
}

/// Reset and serve the device in a hub's port, until it fails.
async fn attached<'d, A: UsbHostAllocator<'d>>(devices: &A, hub: &Hub<'d, A>, port: u8) -> Result<(), HostError> {
    // Contacts settle.
    Timer::after_millis(100).await;
    let (device, ep0) = {
        // Only one device at a time may be at address 0.
        let mut hub = hub.lock().await;
        hub.control_out(&setup(0x23, 3, RESET, u16::from(port), 0), &[]).await?;
        let mut tries = 0;
        let status = loop {
            Timer::after_millis(20).await;
            let status = port_status::<A>(&mut hub, port).await?;
            if status & 1 << RESET_CHANGED != 0 {
                break status;
            }
            tries += 1;
            if tries == 25 {
                return Err(HostError::RequestFailed);
            }
        };
        port_clear::<A>(&mut hub, port, RESET_CHANGED).await?;
        Timer::after_millis(20).await;
        let low = status & 1 << LOW_SPEED != 0;
        let device = Device {
            address: ADDRESS + port,
            speed: if low { Speed::Low } else { Speed::Full },
            split: low.then(|| SplitInfo::new(ADDRESS, port, SplitSpeed::Low)),
        };
        (device, set_address(devices, device).await?)
    };
    serve(devices, device, ep0).await
}

/// Set up a device and publish its reports, until it fails.
async fn serve<'d, A: UsbHostAllocator<'d>>(devices: &A, device: Device, mut ep0: Control<'d, A>) -> Result<(), HostError> {
    let mut descriptor = [0u8; 18];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x100, 0, 18), &mut descriptor).await?;
    let vendor = u16::from_le_bytes([descriptor[8], descriptor[9]]);
    let product = u16::from_le_bytes([descriptor[10], descriptor[11]]);
    info!("usb host: {:?} speed device {:04x}:{:04x}, class {:02x}", device.speed, vendor, product, descriptor[4]);

    let mut header = [0u8; 9];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x200, 0, 9), &mut header).await?;
    let mut config = vec![0u8; usize::from(u16::from_le_bytes([header[2], header[3]])).min(DESCRIPTOR_MAX)];
    read(&mut ep0, setup(0x80, GET_DESCRIPTOR, 0x200, 0, config.len()), &mut config).await?;
    ep0.control_out(&setup(0, 9, u16::from(header[5]), 0, 0), &[]).await?;

    if let Some((input, output)) = usb::link_cable(&config) {
        drop((ep0, config));
        let input = interrupt::<A, pipe::In>(devices, device, input)?;
        return cable::host(input, interrupt::<A, pipe::Out>(devices, device, output)?).await;
    }

    let mut found = None;
    for interface in usb::interfaces(&config, vendor, product) {
        let mut layout = None;
        if interface.kind == Kind::Hid {
            let number = u16::from(interface.number);
            let mut report = vec![0u8; usize::from(interface.report_descriptor).min(DESCRIPTOR_MAX)];
            read(&mut ep0, setup(0x81, GET_DESCRIPTOR, 0x2200, number, report.len()), &mut report).await?;
            match GamepadLayout::parse(&report) {
                Ok(l) => layout = Some(l),
                Err(e) => {
                    info!("usb host: interface {} is no controller: {:?}", number, e);
                    continue;
                }
            }
            // Report only changes; optional for the device.
            let _ = ep0.control_out(&setup(0x21, 0x0a, 0, number, 0), &[]).await;
        }
        found = Some((interface, layout));
        break;
    }
    drop((ep0, config));
    let Some((interface, layout)) = found else {
        info!("usb host: nothing here is a controller");
        update(|p| p.unknown = Some((vendor, product)));
        return core::future::pending().await;
    };
    let pad = Pad { vendor, product, kind: interface.kind };
    let result = play(devices, device, interface, pad, layout.as_ref()).await;
    update(|p| p.unknown = Some((vendor, product)));
    result
}

/// Start the controller and publish what is held.
async fn play<'d, A: UsbHostAllocator<'d>>(devices: &A, device: Device, interface: Interface, pad: Pad, layout: Option<&GamepadLayout>) -> Result<(), HostError> {
    let Some(player) = Player::take(pad) else {
        info!("usb host: {:?} left out: {} controllers already", pad, PLAYERS);
        return core::future::pending().await;
    };
    info!("usb host: player {}: {:?}", player.0 + 1, pad);
    let mut input = interrupt::<A, pipe::In>(devices, device, interface.input)?;
    let mut output = match interface.output {
        Some(e) => Some(interrupt::<A, pipe::Out>(devices, device, e)?),
        None => None,
    };
    let mut report = [0u8; 64];
    let mut state = GamepadState::default();
    let mut errors = 0;
    loop {
        if let Some(output) = &mut output {
            start(pad.kind, &mut input, output, &mut report).await?;
        }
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
            player.publish(pad, state);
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
        warn!("gamepad: Bluetooth not implemented yet (ROADMAP.md)");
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
