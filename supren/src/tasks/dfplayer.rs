/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::Irqs;
use dfplayer_async::{DfPlayer, TimeSource};
use embassy_rp::Peri;
use embassy_rp::gpio::{Input, Pull};
use embassy_rp::peripherals::{PIN_0, PIN_1, PIN_8, UART0};
use embassy_rp::uart::{BufferedUart, Config as UartConfig, DataBits, Parity, StopBits};
use embassy_time::{Delay, Duration, Instant, Timer};
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

#[embassy_executor::task]
pub async fn dfplayer_task(
    handle: &'static TaskHandle,
    uart_peripheral: Peri<'static, UART0>,
    uart_tx: Peri<'static, PIN_0>,
    uart_rx: Peri<'static, PIN_1>,
    busy_pin: Peri<'static, PIN_8>,
) {
    let mut _busy = Input::new(busy_pin, Pull::None);

    // We need a UART port to communicate with the DFPlayer Mini, defaults should be fine. But these valuesHere do work:
    let mut uart_config = UartConfig::default();
    uart_config.baudrate = 9600;
    uart_config.data_bits = DataBits::DataBits8;
    uart_config.stop_bits = StopBits::STOP1;
    uart_config.parity = Parity::ParityNone;

    static TX_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    let tx_buf = &mut TX_BUF.init([0; 64])[..];
    static RX_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    let rx_buf = &mut RX_BUF.init([0; 64])[..];
    let mut uart = BufferedUart::new(
        uart_peripheral,
        uart_tx,
        uart_rx,
        Irqs,
        tx_buf,
        rx_buf,
        uart_config,
    );

    // now we can create the DFPlayer Mini instance. See driver documentation for more information on the parameters.
    let feedback_enable = true;
    let timeout_ms = 1000;
    let delay = Delay;
    let reset_duration_override = None;

    struct MyTimeSource;
    impl TimeSource for MyTimeSource {
        type Instant = Instant;

        fn now(&self) -> Self::Instant {
            Instant::now()
        }

        fn is_elapsed(&self, since: Self::Instant, timeout_ms: u64) -> bool {
            Instant::now().duration_since(since) >= Duration::from_millis(timeout_ms)
        }
    }

    // Create the DFPlayer Mini instance, handing in the UART instance and the TimeSource implementation as well as the other parameters.
    let mut dfplayer = match DfPlayer::new(
        &mut uart,
        feedback_enable,
        timeout_ms,
        MyTimeSource,
        delay,
        reset_duration_override,
    )
    .await
    {
        Ok(dfplayer) => dfplayer,
        Err(_) => {
            defmt::warn!("Error initializing or no DFPlayer Mini");
            return;
        }
    };

    // Wait for the DFPlayer Mini to initialize
    Timer::after(Duration::from_millis(500)).await;
    dfplayer.set_volume(25).await.expect("its ok");

    for _ in 0..10 {
        match dfplayer.play(1).await {
            Ok(_) => break,
            Err(_) => Timer::after_millis(5).await,
        }
    }

    // TODO!!!
    // Check for audio updates
    event_task!(handle = handle, {});
}
