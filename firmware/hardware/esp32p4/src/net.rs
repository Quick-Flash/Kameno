/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TCP over the C6's Wi-Fi: smoltcp, with a DHCP client on a station, or a
//! fixed address and a small DHCP server on the frame's own access point.
//!
//! The whole stack sits behind one critical section, so tasks on either
//! core can use sockets while the Wi-Fi pump (`wifi::Wifi::next_event`)
//! moves frames between it and the C6. Socket calls signal [`WAKE`] so the
//! pump polls the stack again.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::future::poll_fn;
use core::sync::atomic::{AtomicU32, Ordering};
use core::task::Poll;

use critical_section::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{ChecksumCapabilities, Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{Socket, dhcpv4, dns, icmp, tcp, udp};
use smoltcp::time::Instant;
use smoltcp::wire::{
    DhcpMessageType, DhcpPacket, DhcpRepr, DnsQueryType, EthernetAddress, HardwareAddress, Icmpv4Packet, Icmpv4Repr, IpAddress, IpCidr, IpEndpoint, Ipv4Address, Ipv4Cidr,
};

/// Socket-level failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetError(pub i32);

/// `ENOSYS`: no network yet.
const NOT_SUPPORTED: NetError = NetError(88);
/// `ECONNRESET`.
const RESET: NetError = NetError(104);

const MTU: usize = 1514;
/// Receive window: room for a Wi-Fi round trip of uploads.
const RX_BUFFER: usize = 128 * 1024;
const TX_BUFFER: usize = 16 * 1024;
/// Listening sockets kept per port, so a second client can connect while
/// the first is being served.
const BACKLOG: usize = 2;
/// Closed sockets kept: one per listener, which serve a client at a time.
const SPARES: usize = 2;
/// TCP sockets there is room for from the start: lists that grew during a
/// game would split the heap too.
const MOST_TCP: usize = 10;
/// Likewise for frames waiting to be read or sent: two full windows.
const MOST_FRAMES: usize = 2 * RX_BUFFER / 1024;

/// Wakes the Wi-Fi pump: a socket has something to send or more room.
pub(crate) static WAKE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

struct Net {
    iface: Interface,
    sockets: SocketSet<'static>,
    /// DHCP client (station) or server (access point).
    dhcp: Dhcp,
    /// Asks the name server the DHCP lease named.
    dns: SocketHandle,
    watch: Watch,
    rx: VecDeque<Vec<u8>>,
    tx: VecDeque<Vec<u8>>,
    /// Sockets dropped by their owner, removed once closed.
    closing: Vec<SocketHandle>,
    /// Closed sockets with a server's buffers, for the next [`listen`]. New
    /// buffers for a client during a game would lie in the middle of the
    /// heap, and the next game's ROM needs up to 16 MiB in one piece.
    spare: Vec<SocketHandle>,
}

enum Dhcp {
    Client(SocketHandle),
    Server(Server),
}

/// How often the router is pinged, and how many answers in a row may be
/// missing.
const PING_EVERY: smoltcp::time::Duration = smoltcp::time::Duration::from_secs(20);
const PINGS_MISSED: u32 = 3;
/// How often after [`check_router`].
const PING_SOON: smoltcp::time::Duration = smoltcp::time::Duration::from_millis(500);
const PING_IDENT: u16 = 0x4b61;

/// Pings the router. The C6 can stop delivering what it is given to send
/// while it still receives and reports a good connection; only a missing
/// answer shows it.
struct Watch {
    socket: SocketHandle,
    router: Option<Ipv4Address>,
    next: Instant,
    /// Pings sent since the last answer; `None` until the first one, for
    /// routers that never answer.
    unanswered: Option<u32>,
    /// Until the next answer, ping every `PING_SOON`.
    hurry: bool,
}

impl Watch {
    fn new(sockets: &mut SocketSet<'static>) -> Self {
        let buffer = || icmp::PacketBuffer::new(vec![icmp::PacketMetadata::EMPTY; 2], vec![0; 64]);
        let mut socket = icmp::Socket::new(buffer(), buffer());
        let _ = socket.bind(icmp::Endpoint::Ident(PING_IDENT));
        Self { socket: sockets.add(socket), router: None, next: Instant::ZERO, unanswered: None, hurry: false }
    }

    fn start(&mut self, router: Option<Ipv4Address>) {
        self.router = router;
        self.unanswered = None;
        self.hurry = false;
        self.next = now();
    }

    /// Send a ping if one is due and take answers; true if the router went
    /// quiet.
    fn poll(&mut self, sockets: &mut SocketSet<'static>) -> bool {
        let Some(router) = self.router else { return false };
        let socket = sockets.get_mut::<icmp::Socket>(self.socket);
        while socket.recv().is_ok() {
            self.unanswered = Some(0);
            if core::mem::take(&mut self.hurry) {
                self.next = now() + PING_EVERY;
            }
        }
        if now() < self.next {
            return false;
        }
        self.next = now() + if self.hurry { PING_SOON } else { PING_EVERY };
        if self.unanswered.is_some_and(|n| n >= PINGS_MISSED) {
            self.router = None;
            return true;
        }
        let ping = Icmpv4Repr::EchoRequest { ident: PING_IDENT, seq_no: 0, data: &[] };
        if let Ok(buffer) = socket.send(ping.buffer_len(), router.into()) {
            ping.emit(&mut Icmpv4Packet::new_unchecked(buffer), &ChecksumCapabilities::default());
        }
        // Also if there was no room: the pings before wait for the router's
        // address, which it does not answer either.
        self.unanswered = self.unanswered.map(|n| n + 1);
        false
    }
}

static NET: Mutex<RefCell<Option<Net>>> = Mutex::new(RefCell::new(None));

fn now() -> Instant {
    Instant::from_micros(crate::now_us() as i64)
}

fn with<R>(f: impl FnOnce(&mut Net) -> R) -> Option<R> {
    critical_section::with(|cs| NET.borrow(cs).borrow_mut().as_mut().map(f))
}

/// Frame queues as a smoltcp device.
struct Queues<'a> {
    rx: &'a mut VecDeque<Vec<u8>>,
    tx: &'a mut VecDeque<Vec<u8>>,
}

struct Rx(Vec<u8>);
struct Tx<'a>(&'a mut VecDeque<Vec<u8>>);

impl RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}

impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut frame = vec![0; len];
        let r = f(&mut frame);
        self.0.push_back(frame);
        r
    }
}

impl Device for Queues<'_> {
    type RxToken<'a>
        = Rx
    where
        Self: 'a;
    type TxToken<'a>
        = Tx<'a>
    where
        Self: 'a;

    fn receive(&mut self, _: Instant) -> Option<(Rx, Tx<'_>)> {
        let frame = self.rx.pop_front()?;
        Some((Rx(frame), Tx(self.tx)))
    }

    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        Some(Tx(self.tx))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ethernet;
        caps.max_transmission_unit = MTU;
        caps
    }
}

/// Start the stack on the station's MAC address and ask for a lease.
pub(crate) fn start(mac: [u8; 6]) {
    let mut rx = VecDeque::with_capacity(MOST_FRAMES);
    let mut tx = VecDeque::with_capacity(MOST_FRAMES);
    let config = Config::new(HardwareAddress::Ethernet(EthernetAddress(mac)));
    let iface = Interface::new(config, &mut Queues { rx: &mut rx, tx: &mut tx }, now());
    let mut sockets = SocketSet::new(Vec::with_capacity(MOST_TCP + 7));
    let dhcp = Dhcp::Client(sockets.add(dhcpv4::Socket::new()));
    let dns = sockets.add(dns::Socket::new(&[], vec![None]));
    let watch = Watch::new(&mut sockets);
    let net = Net { iface, sockets, dhcp, dns, watch, rx, tx, closing: Vec::with_capacity(MOST_TCP), spare: Vec::with_capacity(SPARES) };
    critical_section::with(|cs| *NET.borrow(cs).borrow_mut() = Some(net));
}

/// Change the MAC address and what gives out addresses. Listening sockets
/// stay; connections end.
fn change_role(mac: [u8; 6], ip: Option<[u8; 4]>) {
    LAST_READ.store(0, Ordering::Relaxed);
    with(|n| {
        match &n.dhcp {
            Dhcp::Client(h) => _ = n.sockets.remove(*h),
            Dhcp::Server(server) => {
                n.sockets.remove(server.socket);
                n.sockets.remove(server.names);
            }
        }
        for (_, socket) in n.sockets.iter_mut() {
            if let Socket::Tcp(s) = socket
                && s.is_active()
            {
                s.abort();
            }
        }
        n.rx.clear();
        n.tx.clear();
        n.watch.start(None);
        n.iface.set_hardware_addr(HardwareAddress::Ethernet(EthernetAddress(mac)));
        n.iface.routes_mut().remove_default_ipv4_route();
        n.iface.update_ip_addrs(|a| {
            a.clear();
            if let Some(ip) = ip {
                let _ = a.push(IpCidr::Ipv4(Ipv4Cidr::new(Ipv4Address::from(ip), 24)));
            }
        });
        n.dhcp = match ip {
            None => Dhcp::Client(n.sockets.add(dhcpv4::Socket::new())),
            Some(ip) => {
                let mut server = |port: u16| {
                    let buffer = || udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 4], vec![0; 2048]);
                    let mut socket = udp::Socket::new(buffer(), buffer());
                    let _ = socket.bind(port);
                    n.sockets.add(socket)
                };
                let (socket, names) = (server(DHCP_SERVER_PORT), server(DNS_PORT));
                Dhcp::Server(Server { socket, names, ip, leases: [None; LEASES], next: 0 })
            }
        };
    });
}

/// Be `ip`/24 on the access point's MAC address, handing out the rest of
/// the /24 to clients.
pub(crate) fn become_access_point(mac: [u8; 6], ip: [u8; 4]) {
    change_role(mac, Some(ip));
}

/// Ask for a lease on the station's MAC address.
pub(crate) fn become_station(mac: [u8; 6]) {
    change_role(mac, None);
}

/// When a connection last received something, in seconds after the start
/// (0: never in this role).
static LAST_READ: AtomicU32 = AtomicU32::new(0);

/// Whether a connection received something in the last `seconds`.
pub fn used_within(seconds: u32) -> bool {
    let last = LAST_READ.load(Ordering::Relaxed);
    last != 0 && ((crate::now_us() / 1_000_000) as u32).wrapping_sub(last) < seconds
}

/// Queue a frame the C6 received.
pub(crate) fn receive(frame: &[u8]) {
    with(|n| n.rx.push_back(frame.to_vec()));
}

/// Next frame for the C6 to send.
pub(crate) fn transmit() -> Option<Vec<u8>> {
    with(|n| n.tx.pop_front()).flatten()
}

/// What a poll found.
pub(crate) enum Lease {
    Got([u8; 4]),
    Lost,
    /// The router stopped answering: nothing we send arrives.
    Unheard,
}

/// Run the stack; returns a DHCP change, if any, and how long until the
/// stack wants polling again.
pub(crate) fn poll() -> (Option<Lease>, Option<embassy_time::Duration>) {
    with(|n| {
        let t = now();
        let mut dev = Queues { rx: &mut n.rx, tx: &mut n.tx };
        n.iface.poll(t, &mut dev, &mut n.sockets);
        let lease = match &mut n.dhcp {
            Dhcp::Client(h) => match client_poll(&mut n.iface, &mut n.sockets, *h, n.dns, &mut n.watch) {
                None if n.watch.poll(&mut n.sockets) => Some(Lease::Unheard),
                lease => lease,
            },
            Dhcp::Server(server) => {
                if server.serve(&mut n.sockets) {
                    // Send the reply now, not at the next timer.
                    n.iface.poll(now(), &mut Queues { rx: &mut n.rx, tx: &mut n.tx }, &mut n.sockets);
                }
                None
            }
        };
        let (closing, spare, sockets) = (&mut n.closing, &mut n.spare, &mut n.sockets);
        closing.retain(|&h| {
            let s = sockets.get::<tcp::Socket>(h);
            let closed = s.state() == tcp::State::Closed;
            if closed && s.recv_capacity() == RX_BUFFER && spare.len() < SPARES {
                spare.push(h);
            } else if closed {
                sockets.remove(h);
            }
            !closed
        });
        let delay = n.iface.poll_delay(now(), &n.sockets).map(|d| embassy_time::Duration::from_micros(d.total_micros()));
        (lease, delay)
    })
    .unwrap_or((None, None))
}

fn client_poll(iface: &mut Interface, sockets: &mut SocketSet<'static>, h: SocketHandle, dns: SocketHandle, watch: &mut Watch) -> Option<Lease> {
    match sockets.get_mut::<dhcpv4::Socket>(h).poll() {
        Some(dhcpv4::Event::Configured(c)) => {
            iface.update_ip_addrs(|a| {
                a.clear();
                let _ = a.push(IpCidr::Ipv4(c.address));
            });
            match c.router {
                Some(r) => {
                    let _ = iface.routes_mut().add_default_ipv4_route(r);
                }
                None => {
                    iface.routes_mut().remove_default_ipv4_route();
                }
            }
            watch.start(c.router);
            let address = c.address.address().octets();
            let server = c.dns_servers.first().map(|&s| IpAddress::Ipv4(s));
            sockets.get_mut::<dns::Socket>(dns).update_servers(server.as_slice());
            Some(Lease::Got(address))
        }
        Some(dhcpv4::Event::Deconfigured) => {
            iface.update_ip_addrs(|a| a.clear());
            iface.routes_mut().remove_default_ipv4_route();
            watch.start(None);
            Some(Lease::Lost)
        }
        None => None,
    }
}

/// The stack's IPv4 address, if it has one.
pub(crate) fn address() -> Option<[u8; 4]> {
    with(|n| n.iface.ipv4_addr().map(|a| a.octets())).flatten()
}

/// The station lost its access point: drop the address, ask again later.
pub(crate) fn link_down() {
    with(|n| {
        if let Dhcp::Client(h) = &n.dhcp {
            let h = *h;
            n.sockets.get_mut::<dhcpv4::Socket>(h).reset();
            n.iface.update_ip_addrs(|a| a.clear());
            n.watch.start(None);
        }
    });
}

/// A closed socket with a server's buffers.
fn server_socket(n: &mut Net) -> SocketHandle {
    let rx = tcp::SocketBuffer::new(vec![0; RX_BUFFER]);
    let tx = tcp::SocketBuffer::new(vec![0; TX_BUFFER]);
    n.sockets.add(tcp::Socket::new(rx, tx))
}

fn listen(n: &mut Net, port: u16) -> Result<SocketHandle, NetError> {
    // One that only waits out late packets will do.
    let waiting = n.closing.iter().position(|&h| {
        let s = n.sockets.get::<tcp::Socket>(h);
        s.state() == tcp::State::TimeWait && s.recv_capacity() == RX_BUFFER
    });
    let h = match (n.spare.pop(), waiting) {
        (Some(h), _) => h,
        (None, Some(at)) => n.closing.swap_remove(at),
        (None, None) => server_socket(n),
    };
    let s = n.sockets.get_mut::<tcp::Socket>(h);
    s.abort();
    s.listen(port).map_err(|_| NetError(22))?;
    Ok(h)
}

/// `ETIMEDOUT`.
const TIMED_OUT: NetError = NetError(110);

/// A port for a client, above the ones used here.
fn local_port() -> u16 {
    49_152 + (crate::now_us() % 16_000) as u16
}

/// The IPv4 address of `name`. One lookup at a time.
async fn resolve(name: &str) -> Result<Ipv4Address, NetError> {
    let (dns, query) = with(|n| {
        let query = n.sockets.get_mut::<dns::Socket>(n.dns).start_query(n.iface.context(), name, DnsQueryType::A);
        query.map(|q| (n.dns, q)).map_err(|_| NOT_SUPPORTED)
    })
    .ok_or(NOT_SUPPORTED)??;
    WAKE.signal(());
    // smoltcp gives up by itself after 10 s.
    poll_fn(|cx| {
        with(|n| {
            let socket = n.sockets.get_mut::<dns::Socket>(dns);
            match socket.get_query_result(query) {
                Ok(found) => Poll::Ready(found.iter().map(|IpAddress::Ipv4(ip)| *ip).next().ok_or(NOT_SUPPORTED)),
                Err(dns::GetQueryResultError::Pending) => {
                    socket.register_query_waker(query, cx.waker());
                    Poll::Pending
                }
                Err(dns::GetQueryResultError::Failed) => Poll::Ready(Err(TIMED_OUT)),
            }
        })
        .unwrap_or(Poll::Ready(Err(NOT_SUPPORTED)))
    })
    .await
}

const NTP_PORT: u16 = 123;
/// Seconds from 1900 (NTP) to 1970 (Unix).
const NTP_UNIX: i64 = 2_208_988_800;

/// The Unix time in seconds from the time server `host` (SNTP, RFC 4330).
/// Right to about a second: the network delay is not taken off.
pub async fn network_time(host: &str) -> Result<i64, NetError> {
    /// Removed when the wait ends or is dropped.
    struct Query(SocketHandle);
    impl Drop for Query {
        fn drop(&mut self) {
            with(|n| n.sockets.remove(self.0));
        }
    }
    let server = IpEndpoint::new(resolve(host).await?.into(), NTP_PORT);
    // Sent back in the reply, so an old or made-up one does not count.
    let stamp = crate::now_us().to_be_bytes();
    let mut request = [0u8; 48];
    request[0] = 0x23; // version 4, client
    request[40..].copy_from_slice(&stamp);
    let socket = with(|n| {
        let buffer = || udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 2], vec![0; 256]);
        let mut socket = udp::Socket::new(buffer(), buffer());
        socket.bind(local_port()).map_err(|_| NOT_SUPPORTED)?;
        socket.send_slice(&request, server).map_err(|_| NOT_SUPPORTED)?;
        Ok(Query(n.sockets.add(socket)))
    })
    .ok_or(NOT_SUPPORTED)??;
    WAKE.signal(());
    let reply = poll_fn(|cx| {
        with(|n| {
            let s = n.sockets.get_mut::<udp::Socket>(socket.0);
            let mut reply = [0u8; 48];
            while let Ok((len, from)) = s.recv_slice(&mut reply) {
                // A server's answer to this request, from a set clock.
                if len == reply.len() && from.endpoint == server && reply[0] & 7 == 4 && reply[1] != 0 && reply[24..32] == stamp {
                    return Poll::Ready(reply);
                }
            }
            s.register_recv_waker(cx.waker());
            Poll::Pending
        })
        .unwrap_or(Poll::Pending)
    });
    let reply = embassy_time::with_timeout(embassy_time::Duration::from_secs(5), reply).await.map_err(|_| TIMED_OUT)?;
    let seconds = u32::from_be_bytes([reply[40], reply[41], reply[42], reply[43]]);
    // The count wraps in 2036: small values belong to the next era.
    let era = if seconds < 1 << 31 { 1i64 << 32 } else { 0 };
    Ok(i64::from(seconds) + era - NTP_UNIX)
}

/// Find out soon whether the router still hears this frame; if not, the C6
/// is reset. For when something that should answer does not.
pub fn check_router() {
    with(|n| {
        if !core::mem::replace(&mut n.watch.hurry, true) {
            n.watch.unanswered = n.watch.unanswered.map(|_| 0);
            n.watch.next = now();
        }
    });
    WAKE.signal(());
}

/// A UDP socket for small datagrams. It lives as long as the stack.
pub struct UdpSocket(SocketHandle);

impl UdpSocket {
    pub fn bind(port: u16) -> Result<Self, NetError> {
        with(|n| {
            let buffer = || udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 8], vec![0; 512]);
            let mut socket = udp::Socket::new(buffer(), buffer());
            socket.bind(port).map_err(|_| NetError(22))?;
            Ok(Self(n.sockets.add(socket)))
        })
        .ok_or(NOT_SUPPORTED)?
    }

    /// Queue a datagram; dropped if there is no room, as the network may.
    pub fn send(&self, bytes: &[u8], to: [u8; 4], port: u16) {
        with(|n| {
            let _ = n.sockets.get_mut::<udp::Socket>(self.0).send_slice(bytes, IpEndpoint::new(Ipv4Address::from(to).into(), port));
        });
        WAKE.signal(());
    }

    /// The next datagram that fits `buf`: its length and sender.
    pub async fn receive(&self, buf: &mut [u8]) -> (usize, [u8; 4]) {
        poll_fn(|cx| {
            with(|n| {
                let s = n.sockets.get_mut::<udp::Socket>(self.0);
                while s.can_recv() {
                    if let Ok((len, from)) = s.recv_slice(buf) {
                        let IpAddress::Ipv4(address) = from.endpoint.addr;
                        return Poll::Ready((len, address.octets()));
                    }
                }
                s.register_recv_waker(cx.waker());
                Poll::Pending
            })
            .unwrap_or(Poll::Pending)
        })
        .await
    }
}

/// A listening TCP socket.
pub struct TcpListener {
    port: u16,
    handles: RefCell<[SocketHandle; BACKLOG]>,
}

impl TcpListener {
    /// Listen on `port` on all interfaces.
    pub fn bind(port: u16) -> Result<Self, NetError> {
        let handles = with(|n| -> Result<_, NetError> { Ok([listen(n, port)?, listen(n, port)?]) }).ok_or(NOT_SUPPORTED)??;
        // For the first client.
        with(|n| {
            let h = server_socket(n);
            n.spare.push(h);
        });
        WAKE.signal(());
        Ok(Self { port, handles: RefCell::new(handles) })
    }

    /// Wait for the next client.
    pub async fn accept(&self) -> TcpStream {
        poll_fn(|cx| {
            let taken = with(|n| {
                let mut handles = self.handles.borrow_mut();
                for h in handles.iter_mut() {
                    let s = n.sockets.get_mut::<tcp::Socket>(*h);
                    if s.is_active() && s.state() != tcp::State::SynReceived {
                        let fresh = listen(n, self.port).ok()?;
                        return Some(core::mem::replace(h, fresh));
                    }
                    s.register_recv_waker(cx.waker());
                }
                None
            })
            .flatten();
            match taken {
                Some(handle) => {
                    WAKE.signal(());
                    Poll::Ready(TcpStream { handle })
                }
                None => Poll::Pending,
            }
        })
        .await
    }
}

/// A connected TCP socket.
pub struct TcpStream {
    handle: SocketHandle,
}

impl TcpStream {
    /// Connect to `host`, for a short exchange (small buffers).
    pub async fn connect(host: &str, port: u16) -> Result<Self, NetError> {
        let server = IpEndpoint::new(resolve(host).await?.into(), port);
        let handle = with(|n| {
            let mut s = tcp::Socket::new(tcp::SocketBuffer::new(vec![0; 8 * 1024]), tcp::SocketBuffer::new(vec![0; 1024]));
            // Also ends a close the server never answers.
            s.set_timeout(Some(smoltcp::time::Duration::from_secs(10)));
            s.connect(n.iface.context(), server, local_port()).map_err(|_| NOT_SUPPORTED)?;
            Ok(n.sockets.add(s))
        })
        .ok_or(NOT_SUPPORTED)??;
        // Closed when dropped, connected or not.
        let mut stream = Self { handle };
        WAKE.signal(());
        poll_fn(|cx| {
            let r = stream.socket(|s| {
                if s.may_send() {
                    Poll::Ready(Ok(()))
                } else if !s.is_active() {
                    Poll::Ready(Err(TIMED_OUT))
                } else {
                    s.register_send_waker(cx.waker());
                    Poll::Pending
                }
            });
            r.unwrap_or_else(|e| Poll::Ready(Err(e)))
        })
        .await?;
        Ok(stream)
    }

    fn socket<R>(&mut self, f: impl FnOnce(&mut tcp::Socket<'static>) -> R) -> Result<R, NetError> {
        let h = self.handle;
        with(|n| f(n.sockets.get_mut::<tcp::Socket>(h))).ok_or(RESET)
    }

    /// Read some bytes; `Ok(0)` means the peer closed.
    pub async fn read(&mut self, buf: &mut [u8]) -> Result<usize, NetError> {
        let r = poll_fn(|cx| {
            let r = self.socket(|s| {
                if s.can_recv() {
                    Poll::Ready(s.recv_slice(buf).map_err(|_| RESET))
                } else if !s.may_recv() {
                    Poll::Ready(Ok(0))
                } else {
                    s.register_recv_waker(cx.waker());
                    Poll::Pending
                }
            });
            match r {
                Ok(p) => p,
                Err(e) => Poll::Ready(Err(e)),
            }
        })
        .await;
        if matches!(r, Ok(n) if n > 0) {
            LAST_READ.store((crate::now_us() / 1_000_000) as u32, Ordering::Relaxed);
        }
        // The window opened: let the pump send an update.
        WAKE.signal(());
        r
    }

    /// Queue what fits right now; returns bytes accepted (0 if full).
    pub fn try_write(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        let r = self.socket(|s| if s.may_send() { s.send_slice(bytes).map_err(|_| RESET) } else { Err(RESET) })?;
        WAKE.signal(());
        r
    }

    /// Send all of `bytes`.
    pub async fn write_all(&mut self, mut bytes: &[u8]) -> Result<(), NetError> {
        while !bytes.is_empty() {
            let n = poll_fn(|cx| {
                let r = self.socket(|s| {
                    if !s.may_send() {
                        Poll::Ready(Err(RESET))
                    } else if s.can_send() {
                        Poll::Ready(s.send_slice(bytes).map_err(|_| RESET))
                    } else {
                        s.register_send_waker(cx.waker());
                        Poll::Pending
                    }
                });
                match r {
                    Ok(p) => p,
                    Err(e) => Poll::Ready(Err(e)),
                }
            })
            .await?;
            WAKE.signal(());
            bytes = bytes.get(n..).unwrap_or(&[]);
        }
        Ok(())
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        let h = self.handle;
        with(|n| {
            n.sockets.get_mut::<tcp::Socket>(h).close();
            n.closing.push(h);
        });
        WAKE.signal(());
    }
}

impl Drop for TcpListener {
    fn drop(&mut self) {
        let handles = *self.handles.borrow();
        with(|n| {
            for h in handles {
                n.sockets.remove(h);
            }
        });
    }
}

const DNS_PORT: u16 = 53;
const DHCP_SERVER_PORT: u16 = 67;
const DHCP_CLIENT_PORT: u16 = 68;
/// Clients remembered; past this the oldest address is handed out again.
const LEASES: usize = 8;
const LEASE_SECS: u32 = 2 * 60 * 60;

/// Turn the DNS query in `buf[..len]` into its answer, `ip` for any name
/// (none for a question other than an address); returns the answer's length.
fn name_reply(buf: &mut [u8], len: usize, ip: [u8; 4]) -> Option<usize> {
    const HEAD: usize = 12;
    let query = buf.get(..len)?;
    // A query with one question.
    if len < HEAD || query[2] & 0xf8 != 0 || query[4..6] != [0, 1] {
        return None;
    }
    let mut end = HEAD;
    while *query.get(end)? != 0 {
        end += 1 + usize::from(query[end]);
    }
    end += 5;
    let address = *query.get(end - 4..end)? == [0, 1, 0, 1];
    buf[2] = 0x84 | buf[2] & 1;
    buf[3] = 0;
    buf[6..HEAD].copy_from_slice(&[0, u8::from(address), 0, 0, 0, 0]);
    if !address {
        return Some(end);
    }
    // The question's name, an address, for 1 s, 4 bytes.
    let answer = [0xc0, HEAD as u8, 0, 1, 0, 1, 0, 0, 0, 1, 0, 4, ip[0], ip[1], ip[2], ip[3]];
    buf.get_mut(end..end + answer.len())?.copy_from_slice(&answer);
    Some(end + answer.len())
}

/// DHCP server for the access point: client `i` gets `.(2 + i)`.
struct Server {
    socket: SocketHandle,
    /// Answers every name with the frame's address, so a phone that joins
    /// opens the setup page by itself.
    names: SocketHandle,
    ip: [u8; 4],
    leases: [Option<EthernetAddress>; LEASES],
    next: usize,
}

impl Server {
    fn address(&mut self, mac: EthernetAddress) -> Ipv4Address {
        let i = match self.leases.iter().position(|l| *l == Some(mac)) {
            Some(i) => i,
            None => {
                let i = self.next;
                self.leases[i] = Some(mac);
                self.next = (i + 1) % LEASES;
                i
            }
        };
        let [a, b, c, _] = self.ip;
        Ipv4Address::new(a, b, c, 2 + i as u8)
    }

    /// Answer waiting requests; true if any reply was queued.
    fn serve(&mut self, sockets: &mut SocketSet<'static>) -> bool {
        let mut buf = [0u8; 600];
        let mut sent = false;
        let names = sockets.get_mut::<udp::Socket>(self.names);
        while let Ok((len, from)) = names.recv_slice(&mut buf) {
            if let Some(len) = name_reply(&mut buf, len, self.ip) {
                sent |= names.send_slice(&buf[..len], from.endpoint).is_ok();
            }
        }
        loop {
            let socket = sockets.get_mut::<udp::Socket>(self.socket);
            let Ok((len, _)) = socket.recv_slice(&mut buf) else { break };
            let Ok(packet) = DhcpPacket::new_checked(&buf[..len]) else { continue };
            let Ok(request) = DhcpRepr::parse(&packet) else { continue };
            let mac = request.client_hardware_address;
            let offer = self.address(mac);
            let server = Ipv4Address::from(self.ip);
            let message_type = match request.message_type {
                DhcpMessageType::Discover => DhcpMessageType::Offer,
                DhcpMessageType::Request => {
                    let asked = request.requested_ip.unwrap_or(request.client_ip);
                    let for_us = request.server_identifier.is_none_or(|s| s == server);
                    if !for_us {
                        continue;
                    }
                    if asked == offer { DhcpMessageType::Ack } else { DhcpMessageType::Nak }
                }
                _ => continue,
            };
            let nak = message_type == DhcpMessageType::Nak;
            let reply = DhcpRepr {
                message_type,
                transaction_id: request.transaction_id,
                secs: 0,
                client_hardware_address: mac,
                client_ip: Ipv4Address::UNSPECIFIED,
                your_ip: if nak { Ipv4Address::UNSPECIFIED } else { offer },
                server_ip: server,
                router: (!nak).then_some(server),
                subnet_mask: (!nak).then_some(Ipv4Address::new(255, 255, 255, 0)),
                relay_agent_ip: Ipv4Address::UNSPECIFIED,
                broadcast: true,
                requested_ip: None,
                client_identifier: None,
                server_identifier: Some(server),
                parameter_request_list: None,
                dns_servers: (!nak).then(|| [server].into_iter().collect()),
                max_size: None,
                lease_duration: (!nak).then_some(LEASE_SECS),
                renew_duration: None,
                rebind_duration: None,
                additional_options: &[],
            };
            let mut out = [0u8; 600];
            let Some(out) = out.get_mut(..reply.buffer_len()) else { continue };
            if reply.emit(&mut DhcpPacket::new_unchecked(&mut *out)).is_err() {
                continue;
            }
            let to = IpEndpoint::new(Ipv4Address::BROADCAST.into(), DHCP_CLIENT_PORT);
            let socket = sockets.get_mut::<udp::Socket>(self.socket);
            if socket.send_slice(out, to).is_ok() {
                if !nak {
                    log::info!("net: DHCP {:?} {} to {}", message_type, offer, mac);
                }
                sent = true;
            }
        }
        sent
    }
}
