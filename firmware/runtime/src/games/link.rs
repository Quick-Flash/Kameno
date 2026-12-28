/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The link cable to another frame's Game Boy or GBA: a USB cable between
//! them, or the Wi-Fi network both are on. The game's side is
//! `kameno_gb::link`, or `kameno_gba`'s link port and [`Gba`]; `kameno_link`
//! finds the other frame and keeps the messages in order.

use core::future::poll_fn;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::{Acquire, Relaxed, Release}};
use core::task::Poll;

use embassy_futures::select::{Either4, select4};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use frame_ui::screens::options::Link as Shown;
use kameno_gba::{GameBoyAdvance, LinkMessage, RunResult, Words};
use kameno_link::{DATAGRAM, PAYLOAD, Pairing, To};
use log::{info, warn};
use platform::cable;
use platform::net::UdpSocket;

const PORT: u16 = 5156;
/// How long both games wait for a partner on the Wi-Fi: the C6 may need a
/// reset, and joining again takes about 20 s.
const WIFI_PATIENCE_US: u64 = 45_000_000;
/// Over a cable, a silent partner is gone.
const CABLE_PATIENCE_US: u64 = 2_000_000;
/// After this long without the partner, see whether the fault is here, and
/// how often.
const DOUBT_US: u64 = 1_000_000;

/// Which games pair up: `Pairing`'s kind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Port {
    GameBoy = 1,
    Gba = 2,
}

/// The Game Boy's link port.
pub static GB: kameno_gb::link::Link = kameno_gb::link::Link::new(wake);
/// Messages from and to the GBA. Two on their way out: what comes after says
/// a later time. In: the partner stops a frame, 16 messages, ahead.
static GBA_OUT: Channel<CriticalSectionRawMutex, LinkMessage, 2> = Channel::new();
static GBA_IN: Channel<CriticalSectionRawMutex, LinkMessage, 24> = Channel::new();
/// The GBA's connection: how many there were, times 4, plus [`PARENT`] or
/// [`CHILD`], or 0 without a partner.
static GBA_LINK: AtomicU32 = AtomicU32::new(0);
const PARENT: u32 = 1;
const CHILD: u32 = 2;
/// The menu's "Link cable".
static WANTED: AtomicBool = AtomicBool::new(false);
/// The game has something to send, or [`WANTED`] changed.
static WAKE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

fn wake() {
    WAKE.signal(());
}

pub fn set_wanted(wanted: bool) {
    WANTED.store(wanted, Relaxed);
    wake();
}

const _: () = assert!(DATAGRAM <= cable::DATAGRAM);

/// For the menu.
pub fn shown() -> Shown {
    if !WANTED.load(Relaxed) {
        Shown::Off
    } else if GB.connected() || gba_connected() {
        Shown::Linked
    } else if platform::wifi::ip().is_none() || crate::network::wifi::ACCESS_POINT.load(Relaxed) {
        Shown::NoNetwork
    } else {
        Shown::Looking
    }
}

pub fn gba_connected() -> bool {
    GBA_LINK.load(Relaxed) & 3 != 0
}

/// The running game's port, if it is wanted.
fn wanted() -> Option<Port> {
    if !WANTED.load(Relaxed) {
        None
    } else if crate::games::gameboy::RUNNING.load(Relaxed) {
        Some(Port::GameBoy)
    } else {
        crate::games::gba::RUNNING.load(Relaxed).then_some(Port::Gba)
    }
}

/// `leads`: which side this is; `None` without a partner.
fn set_connected(port: Port, leads: Option<bool>) {
    match port {
        Port::GameBoy => GB.set_connected(leads),
        Port::Gba => {
            GBA_IN.clear();
            GBA_OUT.clear();
            let role = leads.map_or(0, |leads| if leads { PARENT } else { CHILD });
            GBA_LINK.store((GBA_LINK.load(Relaxed) & !3).wrapping_add(4) | role, Release);
        }
    }
}

pub async fn run() -> ! {
    // Once Wi-Fi is up.
    let socket = loop {
        match UdpSocket::bind(PORT) {
            Ok(socket) => break socket,
            Err(_) => Timer::after_secs(1).await,
        }
    };
    loop {
        let Some(port) = wanted() else {
            Timer::after_millis(200).await;
            continue;
        };
        cable::want(true);
        serve(&socket, port).await;
        cable::want(false);
        set_connected(port, None);
    }
}

/// Look for a partner and carry messages until the link is turned off or
/// the game ends.
async fn serve(socket: &UdpSocket, port: Port) {
    let address = platform::wifi::ip().map_or(0, u32::from_be_bytes);
    let mut pairing = Pairing::<[u8; 4]>::new(port as u8, address.rotate_left(16) ^ platform::now_us() as u32);
    let mut datagram = [0; DATAGRAM];
    let mut connected = false;
    let mut doubted = 0;
    while wanted() == Some(port) {
        let now = platform::now_us();
        if let Some((address, silence)) = pairing.silence(now) {
            let wifi = address != [0; 4];
            pairing.set_patience(if wifi { WIFI_PATIENCE_US } else { CABLE_PATIENCE_US });
            if wifi && silence > DOUBT_US && now - doubted > DOUBT_US {
                doubted = now;
                platform::net::check_router();
            }
        }
        while let Some((to, len)) = pairing.poll(now, |payload| fill(port, payload), &mut datagram) {
            let bytes = datagram.get(..len).unwrap_or(&[]);
            send(socket, to, bytes).await;
        }
        if pairing.connected() != connected {
            connected = pairing.connected();
            info!("link: {}", if connected { "linked" } else { "the other frame is gone" });
            set_connected(port, connected.then(|| pairing.leads()));
        }
        let due = pairing.due_at().map_or(now, |due| due.min(now + 200_000));
        let mut from_cable = [0; DATAGRAM];
        let timer = Timer::at(Instant::from_micros(due));
        let received = match select4(socket.receive(&mut datagram), cable::receive(&mut from_cable), WAKE.wait(), timer).await {
            Either4::First((len, from)) => Some((from, datagram.get(..len))),
            Either4::Second(len) => Some(([0; 4], from_cable.get(..len))),
            Either4::Third(()) | Either4::Fourth(()) => None,
        };
        if let Some((from, Some(bytes))) = received {
            let payload = pairing.receive(platform::now_us(), from, bytes).unwrap_or(&[]);
            // The first payload may be what connects.
            if pairing.connected() && !connected {
                connected = true;
                info!("link: linked");
                set_connected(port, Some(pairing.leads()));
            }
            match port {
                Port::GameBoy => payload.as_chunks().0.iter().for_each(|message| GB.receive(*message)),
                Port::Gba => {
                    for message in payload.as_chunks().0 {
                        if GBA_IN.try_send(*message).is_err() {
                            warn!("link: a GBA message lost");
                        }
                    }
                }
            }
        }
    }
    // More than once: one may be lost.
    for _ in 0..3 {
        if let Some((to, len)) = pairing.farewell(&mut datagram) {
            send(socket, to, datagram.get(..len).unwrap_or(&[])).await;
        }
    }
}

async fn send(socket: &UdpSocket, to: To<[u8; 4]>, bytes: &[u8]) {
    // The cable is faster. The partner is the same one either way.
    if cable::up() {
        cable::send(bytes).await;
        return;
    }
    let to = match to {
        // Met over the cable, which is gone.
        To::Everyone | To::Partner([0, 0, 0, 0]) => [255; 4],
        To::Partner(address) => address,
    };
    socket.send(bytes, to, PORT);
}

/// Write the port's next messages; returns their length.
fn fill(port: Port, payload: &mut [u8; PAYLOAD]) -> usize {
    match port {
        Port::GameBoy => fill_with(payload, || GB.take_outgoing()),
        Port::Gba => fill_with(payload, || GBA_OUT.try_receive().ok()),
    }
}

fn fill_with<const N: usize>(payload: &mut [u8; PAYLOAD], mut next: impl FnMut() -> Option<[u8; N]>) -> usize {
    let mut len = 0;
    for slot in payload.as_chunks_mut().0 {
        let Some(message) = next() else { break };
        *slot = message;
        len += N;
    }
    len
}

/// The running GBA's side.
pub struct Gba {
    link: u32,
}

impl Gba {
    /// Cycles between two looks at the messages: a 16th of a frame.
    const SLICE: u32 = 17_556;

    pub fn new() -> Self {
        Self { link: 0 }
    }

    /// Whether there is a partner; tells the machine of a change.
    pub fn connected<R: AsRef<[u32]>, I: Words<{ kameno_gba::IWRAM_WORDS }>>(&mut self, machine: &mut GameBoyAdvance<R, I>) -> bool {
        let link = GBA_LINK.load(Acquire);
        if link != self.link {
            self.link = link;
            // Perhaps another partner than the one before.
            machine.connect_link(None);
            machine.connect_link(match link & 3 {
                0 => None,
                role => Some(role == PARENT),
            });
        }
        link & 3 != 0
    }

    /// Run to the end of a frame. False if the partner keeps the machine
    /// waiting: call again.
    pub async fn run_frame<R: AsRef<[u32]>, I: Words<{ kameno_gba::IWRAM_WORDS }>>(&mut self, machine: &mut GameBoyAdvance<R, I>) -> bool {
        loop {
            while let Ok(message) = GBA_IN.try_receive() {
                self.connected(machine);
                machine.receive_link_message(message);
            }
            self.connected(machine);
            let result = machine.run(Self::SLICE);
            let mut sent = false;
            while !GBA_OUT.is_full()
                && let Some(message) = machine.take_link_message()
            {
                let _ = GBA_OUT.try_send(message);
                sent = true;
            }
            if sent {
                wake();
            }
            match result {
                RunResult::FrameReady => return true,
                RunResult::Link if !sent => {
                    let full = GBA_OUT.is_full();
                    let moved = poll_fn(|cx| {
                        let ready = GBA_IN.poll_ready_to_receive(cx).is_ready()
                            || full && GBA_OUT.poll_ready_to_send(cx).is_ready();
                        if ready { Poll::Ready(()) } else { Poll::Pending }
                    });
                    if with_timeout(Duration::from_millis(20), moved).await.is_err() {
                        return false;
                    }
                }
                _ => embassy_futures::yield_now().await,
            }
        }
    }
}
