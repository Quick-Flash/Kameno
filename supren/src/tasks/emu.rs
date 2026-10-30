/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the playing emulator's machine (`supren_games::gameboy::runner` or
//! `supren_games::nes::runner`) on its own task, so emulation overlaps
//! drawing and runs on either core. One game session is live at a time, so
//! at most one runner has a machine.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Instant, Timer};
use supren_games::{gameboy, nes};
use task_runtime::task_handle::TaskHandle;

static WAKE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

fn wake() {
    WAKE.signal(());
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn emu_task(handle: &'static TaskHandle) -> impl Future<Output = ()> + Send {
    emu_task_impl(handle)
}

async fn emu_task_impl(handle: &'static TaskHandle) {
    gameboy::runner::set_waker(wake);
    nes::runner::set_waker(wake);
    #[cfg(feature = "gb-diagnostics")]
    {
        use supren_games::gameboy::diag::{Samples, set_profile_buffer};
        static SAMPLES: static_cell::StaticCell<Samples> = static_cell::StaticCell::new();
        set_profile_buffer(SAMPLES.init(Samples::EMPTY));
    }
    loop {
        let now = Instant::now().as_micros();
        let next = match (gameboy::runner::step(now), nes::runner::step(now)) {
            (Some(gb), Some(nes)) => Some(gb.min(nes)),
            (gb, nes) => gb.or(nes),
        };
        match next {
            Some(at) => Timer::at(Instant::from_micros(at)).await,
            None => WAKE.wait().await,
        }
        handle.update_stats();
    }
}
