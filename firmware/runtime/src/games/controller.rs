/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game controllers: what is held goes to the running game through the
//! controller's button map, and to the screens (`ui::nav`). Menu (or
//! Select+Start) on either opens the game's menu and returns to the game.

use core::cell::Cell;
use core::sync::atomic::{AtomicBool, AtomicU16, Ordering};

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use hid_gamepad::map::{self, ButtonMap, MENU, MapTable, Pad, SELECT, START, StickTable, Sticks};
use log::{info, warn};
use platform::gamepad::{self, PadEvent};

use crate::settings::storage;

/// Set by the controller to switch screens; the renderer consumes it.
pub static MODE_REQUEST: AtomicBool = AtomicBool::new(false);

/// Set while something is held; the game screen consumes it.
pub static USED: AtomicBool = AtomicBool::new(false);

/// What the second player holds, one bit per control as in `gba::BUTTONS`.
pub static SECOND: AtomicU16 = AtomicU16::new(0);

/// What is held on either controller, one bit per control (`map`).
pub static CONTROLS: AtomicU16 = AtomicU16::new(0);
/// What went down since the screens last took it.
pub static PRESSED: AtomicU16 = AtomicU16::new(0);

/// Something is held on the controller.
pub fn held() -> bool {
    CONTROLS.load(Ordering::Relaxed) != 0
}

/// The [`MapTable`] in flash, beside `storage::WIFI_KEY`.
const MAPS_KEY: u16 = 0xF1F3;
/// The [`StickTable`] beside it.
const STICKS_KEY: u16 = 0xF1F4;
const _: () = assert!(map::SIZE <= storage::WIFI_MAX);
static MAPS: Mutex<CriticalSectionRawMutex, Cell<MapTable>> = Mutex::new(Cell::new(MapTable::new()));
static STICKS: Mutex<CriticalSectionRawMutex, Cell<StickTable>> = Mutex::new(Cell::new(StickTable::new()));

pub fn map(pad: Pad) -> ButtonMap {
    MAPS.lock(Cell::get).get(pad)
}

/// Use `map` for this model from now on.
pub async fn save_map(pad: Pad, map: ButtonMap) {
    let mut table = MAPS.lock(Cell::get);
    table.set(pad, map);
    MAPS.lock(|m| m.set(table));
    if storage::store_blob(MAPS_KEY, table.as_bytes()).await.is_err() {
        warn!("controller: map not saved");
    }
}

/// Pass what is held to the games.
pub fn sticks(pad: Pad) -> Sticks {
    STICKS.lock(Cell::get).get(pad)
}

/// Use `sticks` for this model; [`save_sticks`] keeps it.
pub fn set_sticks(pad: Pad, sticks: Sticks) {
    let mut table = STICKS.lock(Cell::get);
    table.set(pad, sticks);
    STICKS.lock(|s| s.set(table));
}

pub async fn save_sticks() {
    let table = STICKS.lock(Cell::get);
    if storage::store_blob(STICKS_KEY, table.as_bytes()).await.is_err() {
        warn!("controller: sticks not saved");
    }
}

pub async fn run() {
    let mut saved = [0u8; storage::WIFI_MAX];
    if let Some(n) = storage::load_blob(MAPS_KEY, &mut saved).await {
        MAPS.lock(|m| m.set(MapTable::from_bytes(saved.get(..n).unwrap_or(&[]))));
    }
    if let Some(n) = storage::load_blob(STICKS_KEY, &mut saved).await {
        STICKS.lock(|s| s.set(StickTable::from_bytes(saved.get(..n).unwrap_or(&[]))));
    }
    let mut was_menu = false;
    loop {
        gamepad::changed().await;
        // Unplugged: nothing is held.
        let held = gamepad::pads().map(|pad| pad.map_or(0, |(pad, state)| state.controls(&map(pad))));
        let [first, second] = held.map(|held| held & !(1 << MENU));
        crate::games::gameboy::JOYPAD.store(!(first as u8), Ordering::Relaxed);
        crate::games::nes::BUTTONS.store(nes_buttons(first) | nes_buttons(second) >> 8, Ordering::Relaxed);
        crate::games::gba::BUTTONS.store(first, Ordering::Relaxed);
        for ((buttons, pad), held) in crate::games::snes::BUTTONS.iter().zip(gamepad::pads()).zip([first, second]) {
            let [x, y] = pad.map_or([false; 2], |(pad, state)| pad.x_and_y().map(|n| state.button(n)));
            buttons.store(held | u16::from(x) << map::X | u16::from(y) << map::Y, Ordering::Relaxed);
        }
        SECOND.store(second, Ordering::Relaxed);
        #[cfg(feature = "ps1")]
        ps1_pad(gamepad::pads()[0]);
        let any = held.iter().fold(0, |any, held| any | held);
        let before = CONTROLS.swap(any, Ordering::Relaxed);
        PRESSED.fetch_or(any & !before, Ordering::Relaxed);
        if any != 0 {
            USED.store(true, Ordering::Relaxed);
        }
        const LEAVE: u16 = 1 << SELECT | 1 << START;
        let menu = held.iter().any(|held| held & 1 << MENU != 0 || held & LEAVE == LEAVE);
        if menu && !was_menu {
            MODE_REQUEST.store(true, Ordering::Release);
        }
        was_menu = menu;
    }
}

/// The first controller as a PS1 pad.
#[cfg(feature = "ps1")]
fn ps1_pad(pad: Option<(Pad, hid_gamepad::GamepadState)>) {
    use crate::games::ps1::{PAD, STICKS};
    use hid_gamepad::usb::Kind;
    let Some((pad, state)) = pad else {
        PAD.store(0, Ordering::Relaxed);
        STICKS.store(0, Ordering::Relaxed);
        return;
    };
    // The console sees sticks once one has moved; from then on only the D-pad
    // presses directions.
    let tuning = sticks(pad);
    let axes = tuning.tune(state.axes);
    let moved = axes.iter().any(|axis| axis.unsigned_abs() > 16_000);
    let analog = tuning.on && (moved || STICKS.load(Ordering::Relaxed) != 0);
    let positions = if analog { u32::from_le_bytes(axes.map(|axis| ((axis >> 8) + 128) as u8)) } else { 0 };
    STICKS.store(positions, Ordering::Relaxed);
    let buttons = if analog { hid_gamepad::GamepadState { axes: [0; 4], ..state } } else { state };
    // L2 and R2 are buttons 7 and 8 on the pads known; the sticks' own differ.
    let [l3, r3] = if matches!(pad.kind, Kind::SwitchPro | Kind::Xbox360 | Kind::XboxOne) { [13, 14] } else { [11, 12] };
    let [x, y] = pad.x_and_y();
    let extra = [(x, map::X), (y, map::Y), (7, 12), (8, 13), (l3, 14), (r3, 15)];
    let held = extra.iter().fold(buttons.controls(&map(pad)) & !(1 << MENU), |held, &(button, bit)| held | u16::from(state.button(button)) << bit);
    PAD.store(u32::from(held), Ordering::Relaxed);
}

/// The controls held, as the NES has them for its first player.
fn nes_buttons(held: u16) -> u16 {
    let [a, b, select, start, right, left, up, down] = core::array::from_fn(|control| held & 1 << control != 0);
    crate::games::nes::buttons_from(a, b, select, start, up, down, left, right)
}

/// Pair a Bluetooth controller (retrying until one connects), then keep
/// pairing after disconnects. Runs after the Wi-Fi/C6 link is up.
pub async fn bluetooth() {
    if let Err(e) = gamepad::init().await {
        warn!("controller: Bluetooth init failed: {:?}", e);
        return;
    }
    // Let phones find the frame (frame-beacon); re-advertised every 15 s,
    // since connecting a gamepad stops advertising.
    let beacon = async {
        let mut mfg = [0u8; 2 + frame_beacon::LEN];
        loop {
            let b = crate::network::wifi::BEACON.lock(|b| b.get());
            let (id, data) = mfg.split_at_mut(2);
            id.copy_from_slice(&frame_beacon::COMPANY_ID.to_le_bytes());
            data.copy_from_slice(&b.encode());
            // Until the BLE host has synced this fails; try again soon.
            let wait = match gamepad::beacon(c"Kameno", &mfg) {
                Ok(()) => 15,
                Err(_) => 1,
            };
            Timer::after(Duration::from_secs(wait)).await;
        }
    };
    let pairing = async {
        loop {
            info!("controller: put a BLE gamepad in pairing mode; scanning");
            if gamepad::pair(10).is_err() {
                Timer::after(Duration::from_secs(5)).await;
                continue;
            }
            loop {
                match gamepad::next_event().await {
                    PadEvent::Connected { gamepad } => {
                        info!(
                            "controller: connected ({})",
                            if gamepad { "gamepad" } else { "not a gamepad" }
                        );
                    }
                    PadEvent::Disconnected => {
                        info!("controller: disconnected");
                        break;
                    }
                    PadEvent::NothingFound => {
                        Timer::after(Duration::from_secs(3)).await;
                        break;
                    }
                }
            }
        }
    };
    embassy_futures::join::join(pairing, beacon).await;
}
