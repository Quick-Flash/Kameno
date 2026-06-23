/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
use crate::bus::AnyWs2812;
use crate::driver::smart_led::LedColor;
use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use smart_leds::RGB8;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

pub static LED_COLOR: Signal<CriticalSectionRawMutex, LedColor> = Signal::new();
pub static LED_BRIGHTNESS: Signal<CriticalSectionRawMutex, u8> = Signal::new();

/// NeoPixel task. The PIO/DMA driver (including the runtime-selected data pin) is
/// constructed in the board's `init_and_spawn` and handed in already type-erased, so
/// this task is not generic over the pin set.
#[embassy_executor::task]
pub async fn neopixel_task(handle: &'static TaskHandle, mut ws2812: AnyWs2812) {
    let mut brightness: u8 = 25;
    let mut current_color = LedColor::Red;

    let mut data = [RGB8::default(); 1];
    ws2812.write(&data).await;

    event_task!(handle = handle, {
        match select(LED_COLOR.wait(), LED_BRIGHTNESS.wait()).await {
            Either::First(new_color) => {
                current_color = new_color;
                data[0] = current_color.to_rgb8(brightness);
                ws2812.write(&data).await;
            }
            Either::Second(new_brightness) => {
                brightness = new_brightness;
                data[0] = current_color.to_rgb8(brightness);
                ws2812.write(&data).await;
            }
        }
    });
}
