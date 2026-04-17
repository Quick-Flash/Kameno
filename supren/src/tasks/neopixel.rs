/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
use crate::driver::smart_led::LedColor;
use embassy_futures::select::{Either, select};
use embassy_rp::Peri;
use embassy_rp::pio::Pio;
use embassy_rp::pio_programs::ws2812::{PioWs2812, PioWs2812Program};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use smart_leds::RGB8;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

pub static LED_COLOR: Signal<CriticalSectionRawMutex, LedColor> = Signal::new();
pub static LED_BRIGHTNESS: Signal<CriticalSectionRawMutex, u8> = Signal::new();

#[macro_export]
macro_rules! define_neopixel_task {
    (
        pin = $pin:ty,
        dma = $dma:ty,
        pio = $pio:ty,
        sm = $sm:expr,
        irq = $irq:ty
    ) => {
        #[embassy_executor::task]
        pub async fn neopixel_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            neo: embassy_rp::Peri<'static, $pin>,
            dma: embassy_rp::Peri<'static, $dma>,
            pio: embassy_rp::Peri<'static, $pio>,
            irq: $crate::Irqs,
        ) {
            $crate::tasks::neopixel::neopixel_task_impl::<$pin, $dma, $pio, $sm>(
                handle, neo, dma, pio, irq,
            )
            .await;
        }
    };
}

pub async fn neopixel_task_impl<PIN, DMA, PIO, const SM: usize>(
    handle: &'static TaskHandle,
    neo: Peri<'static, PIN>,
    dma: Peri<'static, DMA>,
    pio: Peri<'static, PIO>,
    irq: crate::Irqs,
) where
    PIN: embassy_rp::pio::PioPin,
    DMA: embassy_rp::dma::ChannelInstance,
    PIO: embassy_rp::pio::Instance,
    crate::Irqs: embassy_rp::interrupt::typelevel::Binding<
            <PIO as embassy_rp::pio::Instance>::Interrupt,
            embassy_rp::pio::InterruptHandler<PIO>,
        >,
    crate::Irqs: embassy_rp::interrupt::typelevel::Binding<
            <DMA as embassy_rp::dma::ChannelInstance>::Interrupt,
            embassy_rp::dma::InterruptHandler<DMA>,
        >,
{
    let Pio {
        mut common, sm0, ..
    } = Pio::new(pio, irq);

    let mut brightness: u8 = 25;
    let mut current_color = LedColor::Red;

    let mut data = [RGB8::default(); 1];
    let program = PioWs2812Program::new(&mut common);
    let mut ws2812 = PioWs2812::new(&mut common, sm0, dma, irq, neo, &program);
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
