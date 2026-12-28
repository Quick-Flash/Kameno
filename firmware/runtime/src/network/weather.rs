/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The weather for the photos, from Open-Meteo (open-meteo.com: free, no
//! account, and plain HTTP, as the frame has no TLS). The place chosen in
//! Settings is all that is sent; without one, or switched off, nothing is.

use alloc::boxed::Box;
use core::cell::{Cell, RefCell};
use core::fmt::Write;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer, with_timeout};
use frame_ui::screens::place::PLACE_MAX;
use frame_ui::weather::{Weather, forecast, place};
use log::{info, warn};
use platform::net::{NetError, TcpStream};

use crate::storage::card::Summary;

/// Seconds between forecasts, and after a failure.
const AGAIN: u32 = 15 * 60;
const RETRY: u32 = 60;
/// Older weather is not shown.
const STALE: u32 = 2 * 60 * 60;
/// Longest answer read; the rest of a longer one is not needed.
const ANSWER_MAX: usize = 8 * 1024;

/// The last weather, and when it came (seconds since boot).
static LAST: Mutex<CriticalSectionRawMutex, Cell<Option<(Weather, u32)>>> = Mutex::new(Cell::new(None));
/// The place found, or what is wrong, for Settings.
pub static STATUS: Mutex<CriticalSectionRawMutex, RefCell<Summary>> = Mutex::new(RefCell::new(Summary::new()));

fn uptime() -> u32 {
    (platform::now_us() / 1_000_000) as u32
}

fn set_status(args: core::fmt::Arguments<'_>) {
    STATUS.lock(|s| s.borrow_mut().set(args));
    // Settings may be showing it.
    crate::settings::storage::CACHE_UPDATE_COUNT.fetch_add(1, core::sync::atomic::Ordering::Release);
}

fn on() -> bool {
    crate::settings::storage::read_cached(|c| c.weather_switch_settings.weather_on_photos == 1)
}

/// The weather to show over the photos, if it is on and there is
/// a place and news of it.
pub fn on_photos() -> Option<Weather> {
    if !on() {
        return None;
    }
    let (weather, at) = LAST.lock(|l| l.get())?;
    (uptime().wrapping_sub(at) < STALE).then_some(weather)
}

enum Failed {
    Net(NetError),
    /// The answer was not the one asked for.
    Answer,
    NotFound,
}

/// Text in a byte buffer; what does not fit is an error.
struct Request<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl Write for Request<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        self.buf.get_mut(self.len..end).ok_or(core::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// Percent-encoded.
struct Encoded<'a>(&'a [u8]);

impl core::fmt::Display for Encoded<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for &b in self.0 {
            if b.is_ascii_alphanumeric() { f.write_char(char::from(b))? } else { write!(f, "%{b:02X}")? }
        }
        Ok(())
    }
}

/// `GET http://host/path`; the body of a 200 answer. `buf` holds the
/// request, then the answer.
async fn get<'a>(host: &str, path: core::fmt::Arguments<'_>, buf: &'a mut [u8]) -> Result<&'a str, Failed> {
    let mut request = Request { buf, len: 0 };
    // HTTP/1.0: the answer comes in one piece and ends with the connection.
    write!(request, "GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n").map_err(|_| Failed::Answer)?;
    let mut stream = TcpStream::connect(host, 80).await.map_err(Failed::Net)?;
    let mut len = request.len;
    let exchange = async {
        stream.write_all(buf.get(..len).unwrap_or(&[])).await?;
        len = 0;
        while let Some(room) = buf.get_mut(len..).filter(|r| !r.is_empty()) {
            match stream.read(room).await? {
                0 => break,
                n => len += n,
            }
        }
        Ok(())
    };
    with_timeout(Duration::from_secs(15), exchange).await.map_err(|_| Failed::Answer)?.map_err(Failed::Net)?;
    let answer = buf.get(..len).unwrap_or(&[]);
    // Cut in the middle of a character, keep what came before.
    let answer = core::str::from_utf8(answer).unwrap_or_else(|e| core::str::from_utf8(answer.get(..e.valid_up_to()).unwrap_or(&[])).unwrap_or(""));
    let (head, body) = answer.split_once("\r\n\r\n").ok_or(Failed::Answer)?;
    if head.split(' ').nth(1) == Some("200") { Ok(body) } else { Err(Failed::Answer) }
}

/// Where the place is, as the `latitude=..&longitude=..` of a request.
struct Spot {
    query: [u8; 56],
    len: usize,
}

async fn find(name: &[u8], buf: &mut [u8]) -> Result<Spot, Failed> {
    let body = get("geocoding-api.open-meteo.com", format_args!("/v1/search?name={}&count=1", Encoded(name)), buf).await?;
    let found = place(body).ok_or(Failed::NotFound)?;
    set_status(format_args!("{}{}{}", found.name, if found.region.is_empty() { "" } else { ", " }, found.region));
    let mut spot = Spot { query: [0; 56], len: 0 };
    let mut query = Request { buf: &mut spot.query, len: 0 };
    write!(query, "latitude={}&longitude={}", found.latitude, found.longitude).map_err(|_| Failed::Answer)?;
    spot.len = query.len;
    Ok(spot)
}

async fn ask(spot: &Spot, buf: &mut [u8]) -> Result<Weather, Failed> {
    let spot = core::str::from_utf8(spot.query.get(..spot.len).unwrap_or(&[])).unwrap_or("");
    let path = format_args!(
        "/v1/forecast?{spot}&current=temperature_2m,weather_code,is_day&hourly=weather_code&forecast_hours=12&daily=temperature_2m_max,temperature_2m_min&temperature_unit=fahrenheit&timezone=auto&forecast_days=1&models=best_match,ncep_nbm_conus"
    );
    forecast(get("api.open-meteo.com", path, buf).await?).ok_or(Failed::Answer)
}

/// Keep the weather of the chosen place. Start once there is a network.
#[embassy_executor::task]
pub async fn keep() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    // Boxed: this task's future is internal RAM.
    Box::pin(update()).await;
}

async fn update() {
    // SAFETY: zeros are bytes.
    let mut buf = unsafe { Box::<[u8; ANSWER_MAX]>::new_zeroed().assume_init() };
    let mut name: Option<[u8; PLACE_MAX]> = None;
    let mut spot: Option<Spot> = None;
    let mut due = Some(0);
    let mut failed = false;
    loop {
        let wanted = crate::settings::storage::read_cached(|c| c.weather_settings.weather_place);
        let text = wanted.split(|&b| b == 0).next().unwrap_or(&[]);
        if name != Some(wanted) {
            name = Some(wanted);
            spot = None;
            LAST.lock(|l| l.set(None));
            due = (!text.is_empty()).then_some(0);
            failed = false;
            if text.is_empty() {
                set_status(format_args!("No place yet"));
            } else {
                set_status(format_args!("Looking it up..."));
            }
        }
        if on() && due.is_some_and(|at| uptime() >= at) {
            let result = async {
                let spot = match &spot {
                    Some(s) => s,
                    None => spot.insert(find(text, buf.as_mut_slice()).await?),
                };
                ask(spot, buf.as_mut_slice()).await
            }
            .await;
            due = match result {
                Ok(weather) => {
                    info!("weather: {} F, {:?}, {} / {}, coming {:?}", weather.now, weather.sky(), weather.high, weather.low, weather.soon());
                    LAST.lock(|l| l.set(Some((weather, uptime()))));
                    failed = false;
                    Some(uptime() + AGAIN)
                }
                Err(Failed::NotFound) => {
                    set_status(format_args!("Place not found"));
                    None
                }
                Err(e) => {
                    if !failed {
                        match e {
                            Failed::Net(e) => warn!("weather: no connection ({:?}); trying again each minute", e),
                            _ => warn!("weather: no usable answer; trying again each minute"),
                        }
                    }
                    if spot.is_none() {
                        set_status(format_args!("No answer yet"));
                    }
                    failed = true;
                    Some(uptime() + RETRY)
                }
            };
        }
        // Soon enough to notice another place.
        Timer::after(Duration::from_secs(2)).await;
    }
}
