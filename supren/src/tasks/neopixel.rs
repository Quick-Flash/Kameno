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

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn neopixel_task(
    handle: &'static TaskHandle,
    ws2812: AnyWs2812,
) -> impl Future<Output = ()> + Send {
    neopixel_task_impl(handle, ws2812)
}

async fn neopixel_task_impl(handle: &'static TaskHandle, mut ws2812: AnyWs2812) {
    let mut brightness: u8 = 25;
    let mut current_color = LedColor::Red;

    let mut data = [RGB8::default(); 1];
    ws2812.write(&data).await;
    // SAFETY: task wrapper return type proves complete future is Send. Keep
    // first PIO write serialized with other boot-pinned PIO0 initialization.
    unsafe { embassy_executor::raw::release_boot_pin().await };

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
