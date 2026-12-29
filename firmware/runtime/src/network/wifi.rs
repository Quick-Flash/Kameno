/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wi-Fi: bring up the C6 link, scan, and join the saved network (set
//! from the app through `POST /wifi`, see `upload.rs`), else the one given
//! at build time through KAMENO_WIFI_SSID / KAMENO_WIFI_PASSWORD; without
//! one, or out of its reach, be an access point the phone joins. The frame
//! changes between the two without a restart, so a game goes on.

use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use frame_ui::screens::wifi::Link;
use log::{info, warn};
use platform::board::EspError;
use platform::wifi::{AccessPoint, LinkEvent, MAX_APS, Wifi};

use crate::storage::card::Summary;

pub static STATUS: embassy_sync::blocking_mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    core::cell::RefCell<Summary>,
> = embassy_sync::blocking_mutex::Mutex::new(core::cell::RefCell::new(Summary::new()));

/// The connection as the screens show it: what kind, the network it is
/// about, the address, and the reason the last join failed.
struct Shown {
    state: State,
    ssid: heapless::String<32>,
    address: heapless::String<15>,
    reason: u32,
}

#[derive(Clone, Copy)]
enum State {
    Starting,
    Joining,
    Connected,
    Own,
    Broken,
}

static SHOWN: Mutex<CriticalSectionRawMutex, RefCell<Shown>> = Mutex::new(RefCell::new(Shown {
    state: State::Starting,
    ssid: heapless::String::new(),
    address: heapless::String::new(),
    reason: 0,
}));

/// Counts changes of [`link`].
pub static CHANGED: AtomicU32 = AtomicU32::new(0);

/// The frame knows no network: its first start, most likely.
pub static NEW_FRAME: AtomicBool = AtomicBool::new(false);

/// The connection now.
pub fn link<R>(f: impl FnOnce(&Link<'_>) -> R) -> R {
    // Copied out of the lock: drawing takes milliseconds.
    let (state, ssid, address, reason) = SHOWN.lock(|s| {
        let s = s.borrow();
        (s.state, s.ssid.clone(), s.address.clone(), s.reason)
    });
    f(&match state {
        State::Starting => Link::Starting,
        State::Joining => Link::Joining(&ssid),
        State::Connected => Link::Connected { ssid: &ssid, address: &address },
        State::Own if ssid.is_empty() => Link::Own { missed: "", why: "" },
        State::Own => Link::Own { missed: &ssid, why: Joining::Failed(reason).describe().1 },
        State::Broken => Link::Broken,
    })
}

fn show(change: impl FnOnce(&mut Shown)) {
    SHOWN.lock(|s| change(&mut s.borrow_mut()));
    CHANGED.fetch_add(1, Relaxed);
}

fn set_status(args: core::fmt::Arguments<'_>) {
    STATUS.lock(|s| s.borrow_mut().set(args));
}

/// Access point the phone joins when no Wi-Fi network is configured; a
/// range home networks rarely use.
pub const AP_ADDRESS: &str = "192.168.4.1";
const AP_IP: [u8; 4] = [192, 168, 4, 1];

/// What the BLE beacon announces (see `frame-beacon`); the controller task
/// advertises it.
pub static BEACON: embassy_sync::blocking_mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    core::cell::Cell<frame_beacon::Beacon>,
> = embassy_sync::blocking_mutex::Mutex::new(core::cell::Cell::new(frame_beacon::Beacon {
    hotspot: false,
    ip: [0; 4],
    tcp_port: crate::network::protocol::TCP_PORT,
    http_port: 80,
}));

fn announce(hotspot: bool, ip: [u8; 4]) {
    BEACON.lock(|b| b.set(frame_beacon::Beacon { hotspot, ip, ..b.get() }));
}
pub const AP_SSID: &str = "Kameno";
pub const AP_PASSWORD: &str = "kameno-photos";

/// The network in a saved Wi-Fi item: name length, name, password length,
/// password. An empty name means none (the access point).
pub fn parse_network(item: &[u8]) -> Option<(&str, &str)> {
    let (&ssid_len, rest) = item.split_first()?;
    let (ssid, rest) = rest.split_at_checked(usize::from(ssid_len))?;
    let (&pass_len, rest) = rest.split_first()?;
    let pass = rest.get(..usize::from(pass_len))?;
    let ssid = core::str::from_utf8(ssid).ok().filter(|s| !s.is_empty())?;
    Some((ssid, core::str::from_utf8(pass).ok()?))
}

/// The saved Wi-Fi item for `ssid` and `password` (WPA2: 8-63 characters,
/// or none for an open network), or why not. An empty `ssid` forgets the
/// network.
pub fn network_item<'a>(ssid: &str, password: &str, out: &'a mut [u8; crate::settings::storage::WIFI_MAX]) -> Result<&'a [u8], &'static str> {
    if ssid.len() > 32 {
        return Err("The network name is over 32 bytes.");
    }
    if !ssid.is_empty() && !(password.is_empty() || (8..=63).contains(&password.len())) {
        return Err("A Wi-Fi password has 8 to 63 characters.");
    }
    let mut len = 0;
    for part in [ssid.as_bytes(), password.as_bytes()] {
        let slot = out.get_mut(len..len + 1 + part.len()).ok_or("too long")?;
        slot[0] = part.len() as u8;
        slot[1..].copy_from_slice(part);
        len += 1 + part.len();
    }
    Ok(&out[..len])
}

/// How long the frame may be without an address before it falls back to
/// its own access point.
const JOIN_TIMEOUT: Duration = Duration::from_secs(45);
/// How often the access point tries the saved network again, and for how
/// long (seconds) nobody must have used the frame for that: the C6 leaves
/// its channel to try.
const RETRY_EVERY: Duration = Duration::from_secs(60);
const QUIET_FOR: u32 = 5 * 60;
/// Tries for a network someone just entered, before saying why it failed.
const TRIES: u32 = 3;

/// A saved Wi-Fi item ([`network_item`]).
type Item = heapless::Vec<u8, { crate::settings::storage::WIFI_MAX }>;

/// Where the networks are saved, the latest first: at home, at work, at a
/// friend's.
const KEYS: [u16; 5] = [crate::settings::storage::WIFI_KEY, 0xF1F4, 0xF1F5, 0xF1F6, 0xF1F7];

async fn saved_networks() -> Vec<Item> {
    let mut networks = Vec::new();
    for key in KEYS {
        let mut item = [0u8; crate::settings::storage::WIFI_MAX];
        if let Some(len) = crate::settings::storage::load_blob(key, &mut item).await
            && let Some(item) = item.get(..len)
            && parse_network(item).is_some()
        {
            networks.push(Item::from_slice(item).unwrap_or_default());
        }
    }
    networks
}

/// Put `item` first; one without a name forgets them all.
fn put_first(networks: &mut Vec<Item>, item: &[u8]) {
    let Some((ssid, _)) = parse_network(item) else { return networks.clear() };
    networks.retain(|known| parse_network(known).is_some_and(|(known, _)| known != ssid));
    networks.insert(0, Item::from_slice(item).unwrap_or_default());
    networks.truncate(KEYS.len());
}

/// Save the network in `item`, or forget all.
pub async fn remember(item: &[u8]) -> crate::settings::storage::StorageResult<()> {
    let mut networks = saved_networks().await;
    put_first(&mut networks, item);
    for (i, key) in KEYS.into_iter().enumerate() {
        crate::settings::storage::store_blob(key, networks.get(i).map_or(&[0], |n| n.as_slice())).await?;
    }
    Ok(())
}

/// The network to try as the `turn`th: those in sight take turns, the
/// strongest first; with none in sight the latest, which may be hidden.
fn choose(networks: &[Item], turn: usize) -> Option<&Item> {
    AROUND.lock(|around| {
        let around = around.borrow();
        let known = |ssid: &str| networks.iter().find(|n| parse_network(n).is_some_and(|(name, _)| name == ssid));
        let count = around.iter().filter(|ap| known(ap.ssid()).is_some()).count();
        around.iter().filter_map(|ap| known(ap.ssid())).nth(turn % count.max(1))
    })
    .or(networks.first())
}

/// A network to join from now on, while the frame is an access point.
static NEW_NETWORK: Signal<CriticalSectionRawMutex, Item> = Signal::new();

/// Whether the frame is its own access point ("Kameno") now.
pub static ACCESS_POINT: AtomicBool = AtomicBool::new(false);

/// How joining the network someone entered goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Joining {
    No,
    Trying,
    Joined,
    /// ESP-IDF's reason for the last failure.
    Failed(u32),
}

pub static JOINING: Mutex<CriticalSectionRawMutex, Cell<Joining>> = Mutex::new(Cell::new(Joining::No));

fn set_joining(state: Joining) {
    JOINING.lock(|j| j.set(state));
}

impl Joining {
    /// For the setup page: a word, and what to tell the person.
    pub fn describe(self) -> (&'static str, &'static str) {
        match self {
            Self::No => ("idle", ""),
            Self::Trying => ("trying", "Joining..."),
            Self::Joined => ("joined", "Joined. The frame's own network ends now."),
            Self::Failed(reason) => ("failed", match reason {
                201 | 210..=212 => "The frame cannot see that network. It joins 2.4 GHz networks only.",
                2 | 15 | 202 | 204 => "The network refused the password.",
                _ => "The network did not let the frame in. Try again, closer to the router.",
            }),
        }
    }
}

/// The networks around, strongest first, from the last scan.
pub static AROUND: Mutex<CriticalSectionRawMutex, RefCell<heapless::Vec<AccessPoint, MAX_APS>>> =
    Mutex::new(RefCell::new(heapless::Vec::new()));

/// Join the network in `item` now (it is [`remember`]ed already). False if
/// the frame is on another network: it has to restart for that.
pub fn join(item: &[u8]) -> bool {
    if !ACCESS_POINT.load(Relaxed) {
        return false;
    }
    set_joining(Joining::Trying);
    NEW_NETWORK.signal(Item::from_slice(item).unwrap_or_default());
    true
}

pub fn spawn(spawner: Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "wifi", wifi_task().unwrap());
}

#[embassy_executor::task]
async fn wifi_task() {
    // SAFETY: the future holds only Send driver handles and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    alloc::boxed::Box::pin(wifi_task_body()).await;
}

async fn wifi_task_body() {
    set_status(format_args!("Wi-Fi: starting C6 link..."));
    let start = platform::now_us();
    let mut wifi = match Wifi::init().await {
        Ok(w) => w,
        Err(e) => {
            warn!("Wi-Fi init failed: {:?}", e);
            set_status(format_args!("Wi-Fi: C6 link failed ({})", e.0));
            show(|s| s.state = State::Broken);
            return;
        }
    };
    info!("Wi-Fi: C6 link up in {} ms", platform::now_us().wrapping_sub(start) / 1000);

    // SAFETY: awaited directly inside an Embassy task.
    let spawner = unsafe { embassy_executor::Spawner::for_current_executor() }.await;
    let mut networks = saved_networks().await;
    if let Some((ssid, pass)) = option_env!("KAMENO_WIFI_SSID").zip(option_env!("KAMENO_WIFI_PASSWORD"))
        && networks.is_empty()
        && let Ok(item) = network_item(ssid, pass, &mut [0; crate::settings::storage::WIFI_MAX])
    {
        put_first(&mut networks, item);
    }
    crate::diagnostics::task_stats::spawn(spawner, "controller_task", controller_task().unwrap());
    if let Err(e) = scan(&mut wifi).await {
        warn!("Wi-Fi scan failed: {:?}", e);
    }
    let mut started = Started::default();
    let mut network = choose(&networks, 0).cloned();
    let mut joined = false;
    loop {
        if let Some((ssid, pass)) = network.as_deref().and_then(parse_network) {
            station(&mut wifi, spawner, &mut started, ssid, pass, joined).await;
        }
        joined = false;
        match access_point(&mut wifi, spawner, &mut started, &mut networks).await {
            Ok(item) => {
                network = Some(item);
                joined = true;
            }
            Err(e) => {
                warn!("Wi-Fi: access point failed: {:?}", e);
                show(|s| s.state = State::Broken);
                set_status(format_args!("Wi-Fi: access point failed ({})", e.0));
                Timer::after(Duration::from_secs(5)).await;
            }
        }
    }
}

/// Which of the tasks that use the network run.
#[derive(Default)]
struct Started {
    servers: bool,
    clients: bool,
}

impl Started {
    fn servers(&mut self, spawner: Spawner) {
        if !core::mem::replace(&mut self.servers, true) {
            crate::start_tcp_protocol(spawner);
            crate::diagnostics::task_stats::spawn(spawner, "upload", upload_task().unwrap());
        }
    }

    fn clients(&mut self, spawner: Spawner) {
        if !core::mem::replace(&mut self.clients, true) {
            crate::diagnostics::task_stats::spawn(spawner, "clock", crate::clock::keep_set().unwrap());
            crate::diagnostics::task_stats::spawn(spawner, "weather", crate::network::weather::keep().unwrap());
        }
    }
}

/// Be on the network, until it has been gone for [`JOIN_TIMEOUT`].
async fn station(wifi: &mut Wifi, spawner: Spawner, started: &mut Started, ssid: &str, pass: &str, joined: bool) {
    info!("Wi-Fi: joining {}", ssid);
    set_status(format_args!("Wi-Fi: joining \"{}\"...", ssid));
    show(|s| {
        s.state = State::Joining;
        s.ssid.clear();
        let _ = s.ssid.push_str(ssid);
    });
    if !joined {
        let _ = wifi.connect(ssid, pass);
    }
    let mut give_up = Some(Instant::now() + JOIN_TIMEOUT);
    loop {
        radio_update(wifi).await;
        let tick = Instant::now() + Duration::from_secs(1);
        match wifi.next_event(give_up.map_or(tick, |end| end.min(tick))).await {
            Some(LinkEvent::GotIp(ip)) => {
                info!("Wi-Fi: connected to {} as {}.{}.{}.{}", ssid, ip[0], ip[1], ip[2], ip[3]);
                give_up = None;
                announce(false, ip);
                set_status(format_args!("Wi-Fi: {} {}.{}.{}.{}", ssid, ip[0], ip[1], ip[2], ip[3]));
                show(|s| {
                    s.state = State::Connected;
                    s.address.clear();
                    let _ = write!(s.address, "{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
                });
                started.servers(spawner);
                started.clients(spawner);
            }
            Some(LinkEvent::Disconnected { reason }) => {
                warn!("Wi-Fi: disconnected ({}), retrying", reason);
                announce(false, [0; 4]);
                show(|s| (s.state, s.reason) = (State::Joining, reason));
                give_up.get_or_insert(Instant::now() + JOIN_TIMEOUT);
                Timer::after(Duration::from_secs(3)).await;
                let _ = wifi.connect(ssid, pass);
            }
            Some(LinkEvent::Connected) => {}
            None if give_up.is_none_or(|end| Instant::now() < end) => {}
            None => {
                // Wrong password, or the network is out of reach.
                warn!("Wi-Fi: no address from {} in {} s; access point meanwhile", ssid, JOIN_TIMEOUT.as_secs());
                return;
            }
        }
    }
}

/// Be an access point the phone joins, until the frame joined one of
/// `networks`, which the phone may add to; returns that one.
async fn access_point(wifi: &mut Wifi, spawner: Spawner, started: &mut Started, networks: &mut Vec<Item>) -> Result<Item, EspError> {
    wifi.start_access_point(AP_SSID, AP_PASSWORD, AP_ADDRESS).await?;
    info!("Wi-Fi: access point {} (password {}), setup page http://{}", AP_SSID, AP_PASSWORD, AP_ADDRESS);
    set_status(format_args!("Join Wi-Fi \"{}\" ({}) and open http://{}", AP_SSID, AP_PASSWORD, AP_ADDRESS));
    set_joining(Joining::No);
    show(|s| s.state = State::Own);
    NEW_FRAME.store(networks.is_empty(), Relaxed);
    started.servers(spawner);
    announce(true, AP_IP);
    ACCESS_POINT.store(true, Relaxed);

    // Tries left for a network someone entered and waits for.
    let mut tries = 0;
    // The network being tried.
    let mut trying: Option<Item> = None;
    let mut turn = 0;
    let mut next_try = Instant::now() + RETRY_EVERY;
    let joined = loop {
        if let Some(item) = NEW_NETWORK.try_take() {
            put_first(networks, &item);
            (tries, trying) = (TRIES, None);
            if let Some((ssid, _)) = parse_network(&item) {
                show(|s| {
                    s.state = State::Joining;
                    s.ssid.clear();
                    let _ = s.ssid.push_str(ssid);
                });
            }
        }
        if trying.is_none() {
            if tries > 0 {
                trying = networks.first().cloned();
            } else if !networks.is_empty() && Instant::now() >= next_try && !platform::net::used_within(QUIET_FOR) {
                let _ = scan(wifi).await;
                trying = choose(networks, turn).cloned();
                turn += 1;
            }
            if let Some((ssid, pass)) = trying.as_deref().and_then(parse_network) {
                info!("Wi-Fi: trying {}", ssid);
                let _ = wifi.connect(ssid, pass);
            }
        }
        radio_update(wifi).await;
        match wifi.next_event(Instant::now() + Duration::from_millis(250)).await {
            Some(LinkEvent::Connected) => {
                if let Some(item) = trying.take() {
                    break item;
                }
            }
            Some(LinkEvent::Disconnected { reason }) if trying.is_some() => {
                trying = None;
                next_try = Instant::now() + RETRY_EVERY;
                info!("Wi-Fi: not joined ({})", reason);
                if tries > 0 {
                    tries -= 1;
                    if tries == 0 {
                        set_joining(Joining::Failed(reason));
                        show(|s| (s.state, s.reason) = (State::Own, reason));
                    }
                }
            }
            _ => {}
        }
    };
    set_joining(Joining::Joined);
    // Let the page that asked hear it.
    let end = Instant::now() + Duration::from_secs(if tries > 0 { 4 } else { 0 });
    while Instant::now() < end {
        let _ = wifi.next_event(end).await;
    }
    ACCESS_POINT.store(false, Relaxed);
    wifi.become_station().await?;
    Ok(joined)
}

/// Install radio firmware that was sent to the frame.
async fn radio_update(wifi: &mut Wifi) {
    if let Some(image) = crate::update::take_radio().await {
        // Let the reply to the upload leave first.
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            let _ = wifi.next_event(end).await;
        }
        set_status(format_args!("Updating the Wi-Fi radio: about a minute..."));
        wifi.update_radio(&image).await;
    }
}

/// Look for the networks around ([`AROUND`]).
async fn scan(wifi: &mut Wifi) -> Result<(), EspError> {
    let mut found = [AccessPoint::EMPTY; MAX_APS];
    let n = wifi.scan(&mut found).await?;
    let found = found.get_mut(..n).unwrap_or(&mut []);
    found.sort_unstable_by_key(|ap| core::cmp::Reverse(ap.rssi));
    info!("Wi-Fi: {} networks", n);
    AROUND.lock(|around| {
        let mut around = around.borrow_mut();
        around.clear();
        for ap in found.iter() {
            info!("Wi-Fi:   {:>4} dBm ch {:>2} {}", ap.rssi, ap.channel, ap.ssid());
            // A house may have several of one name.
            if !ap.ssid().is_empty() && around.iter().all(|known| known.ssid() != ap.ssid()) {
                let _ = around.push(*ap);
            }
        }
    });
    Ok(())
}

#[embassy_executor::task]
async fn controller_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::games::controller::bluetooth().await;
}

#[embassy_executor::task]
async fn upload_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    // Large, and seldom in use: not in internal RAM.
    alloc::boxed::Box::pin(crate::network::upload::run()).await;
}
