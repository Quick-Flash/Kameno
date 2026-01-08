/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::driver::smart_led::LedColor;
use embassy_rp::Peri;
use embassy_rp::peripherals::{DMA_CH1, PIN_21, PIO0};
use embassy_rp::pio::{Common, StateMachine};
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use smart_leds::RGB8;
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

pub static LED_COLOR: Signal<CriticalSectionRawMutex, LedColor> = Signal::new();
pub static LED_BRIGHTNESS: Signal<CriticalSectionRawMutex, u8> = Signal::new();

#[embassy_executor::task]
pub async fn neopixel_task(
    handle: &'static TaskHandle,
    neo: Peri<'static, PIN_21>,
    dma: Peri<'static, DMA_CH1>,
    mut common: Common<'static, PIO0>,
    sm0: StateMachine<'static, PIO0, 0>,
) {
    let mut brightness: u8 = 25;
    let mut current_color = LedColor::Red;

    let mut data = [RGB8::default(); 1];
    let program = PioWs2812Program::new(&mut common);
    let mut ws2812 = PioWs2812::new(&mut common, sm0, dma, neo, &program);
    ws2812.write(&data).await;

    // Check for color updates
    periodic_task!(handle = handle, looprate = 10, {
        if let Some(new_color) = LED_COLOR.try_take() {
            current_color = new_color;
            data[0] = current_color.to_rgb8(brightness);
            ws2812.write(&data).await;
        }

        // Check for brightness updates
        if let Some(new_brightness) = LED_BRIGHTNESS.try_take() {
            brightness = new_brightness;
            data[0] = current_color.to_rgb8(brightness);
            ws2812.write(&data).await;
        }
    });
}
