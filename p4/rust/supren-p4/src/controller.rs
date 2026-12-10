/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! External controller: pairs a BLE gamepad and maps it onto the emulator
//! joypad. Home (or Select+Start) switches screens, like a tap.

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_time::{Duration, Timer};
use hid_gamepad::ButtonMap;
use log::{info, warn};
use platform_idf::gamepad::{self, PadEvent};

/// Set by the controller to switch screens; the renderer consumes it.
pub static MODE_REQUEST: AtomicBool = AtomicBool::new(false);

/// Pair (retrying until a pad connects), then keep pairing after
/// disconnects. Runs after the Wi-Fi/C6 link is up.
pub async fn run() {
    if let Err(e) = gamepad::init().await {
        warn!("controller: Bluetooth init failed: {:?}", e);
        return;
    }
    let poller = async {
        let map = ButtonMap::DINPUT_8BITDO;
        let mut was_home = false;
        loop {
            if let Some(state) = gamepad::state() {
                let b = state.logical(&map);
                let bits = [b.a, b.b, b.back, b.start, b.right, b.left, b.up, b.down];
                let pressed = bits
                    .iter()
                    .enumerate()
                    .fold(0u8, |acc, (i, &d)| acc | (u8::from(d) << i));
                crate::gameboy::JOYPAD.store(!pressed, Ordering::Relaxed);
                crate::nes::BUTTONS.store(
                    crate::nes::buttons_from(
                        b.a, b.b, b.back, b.start, b.up, b.down, b.left, b.right,
                    ),
                    Ordering::Relaxed,
                );
                let gba_pressed = [
                    b.a, b.b, b.back, b.start, b.right, b.left, b.up, b.down, b.r, b.l,
                ]
                .iter()
                .enumerate()
                .fold(0u16, |acc, (i, &down)| acc | (u16::from(down) << i));
                crate::gba::BUTTONS.store(gba_pressed, Ordering::Relaxed);
                let home = b.center || (b.back && b.start);
                if home && !was_home {
                    MODE_REQUEST.store(true, Ordering::Release);
                }
                was_home = home;
            }
            Timer::after(Duration::from_millis(4)).await;
        }
    };
    // Let phones find the frame (frame-beacon); re-advertised every 15 s,
    // since connecting a gamepad stops advertising.
    let beacon = async {
        let mut mfg = [0u8; 2 + frame_beacon::LEN];
        loop {
            let b = crate::wifi_probe::BEACON.lock(|b| b.get());
            let (id, data) = mfg.split_at_mut(2);
            id.copy_from_slice(&frame_beacon::COMPANY_ID.to_le_bytes());
            data.copy_from_slice(&b.encode());
            // Until the BLE host has synced this fails; try again soon.
            let wait = match gamepad::beacon(c"Supren", &mfg) {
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
    embassy_futures::join::join3(poller, pairing, beacon).await;
}
