/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the Game Boy session's machine (`supren_games::gameboy::runner`) on
//! its own task, so emulation overlaps drawing and runs on either core.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Instant, Timer};
use supren_games::gameboy::runner;
use task_runtime::task_handle::TaskHandle;

static WAKE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

fn wake() {
    WAKE.signal(());
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn gb_emu_task(handle: &'static TaskHandle) -> impl Future<Output = ()> + Send {
    gb_emu_task_impl(handle)
}

async fn gb_emu_task_impl(handle: &'static TaskHandle) {
    runner::set_waker(wake);
    #[cfg(feature = "gb-diagnostics")]
    {
        use supren_games::gameboy::diag::{Samples, set_profile_buffer};
        static SAMPLES: static_cell::StaticCell<Samples> = static_cell::StaticCell::new();
        set_profile_buffer(SAMPLES.init(Samples::EMPTY));
    }
    loop {
        match runner::step(Instant::now().as_micros()) {
            Some(at) => Timer::at(Instant::from_micros(at)).await,
            None => WAKE.wait().await,
        }
        handle.update_stats();
    }
}
