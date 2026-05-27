/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::get_cached_global_settings;
use crate::driver::dfplayer::{DfPlayer, TimeSource};
use crate::tasks::storage::CACHE_UPDATE_COUNT;
use core::sync::atomic::Ordering;
use embassy_rp::Peri;
use embassy_rp::gpio::{Input, Pull};
use embassy_rp::interrupt::typelevel::Binding;
use embassy_rp::uart::{BufferedUart, Config as UartConfig, DataBits, Parity, StopBits};
use embassy_time::{Duration, Instant, Timer};
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

#[macro_export]
macro_rules! define_dfplayer_task {
    (
        uart = $uart:ty,
        irq = $irq:ty,
        uart_tx = $uart_tx:ty,
        uart_rx = $uart_rx:ty,
        busy_pin = $busy_pin:ty
    ) => {
        #[embassy_executor::task]
        pub async fn dfplayer_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            uart_peripheral: embassy_rp::Peri<'static, $uart>,
            uart_tx: embassy_rp::Peri<'static, $uart_tx>,
            uart_rx: embassy_rp::Peri<'static, $uart_rx>,
            busy_pin: embassy_rp::Peri<'static, $busy_pin>,
            _irq: $irq,
        ) {
            $crate::tasks::dfplayer::dfplayer_task_impl::<
                                        $uart,
                                        $irq,
                                        $uart_tx,
                                        $uart_rx,
                                        $busy_pin,
                                    >(handle, uart_peripheral, uart_tx, uart_rx, busy_pin, _irq)
                                    .await;
        }
    };
}

pub async fn dfplayer_task_impl<UART, IRQ, UartTx, UartRx, BusyPin>(
    handle: &'static TaskHandle,
    uart_peripheral: Peri<'static, UART>,
    uart_tx: Peri<'static, UartTx>,
    uart_rx: Peri<'static, UartRx>,
    busy_pin: Peri<'static, BusyPin>,
    _irq: IRQ,
) where
    UART: embassy_rp::uart::Instance,
    IRQ: Binding<
            <UART as embassy_rp::uart::Instance>::Interrupt,
            embassy_rp::uart::BufferedInterruptHandler<UART>,
        >,
    UartTx: embassy_rp::uart::TxPin<UART>,
    UartRx: embassy_rp::uart::RxPin<UART>,
    BusyPin: embassy_rp::gpio::Pin,
{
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
        _irq,
        tx_buf,
        rx_buf,
        uart_config,
    );

    // now we can create the DFPlayer Mini instance. See driver documentation for more information on the parameters.
    let feedback_enable = true;
    let timeout_ms = 1000;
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

    for _ in 0..10 {
        match dfplayer.set_volume(12).await {
            Ok(_) => break,
            Err(_) => Timer::after_millis(5).await,
        }
    }

    for _ in 0..10 {
        match dfplayer.play_from_folder(1, 1).await {
            Ok(_) => break,
            Err(_) => Timer::after_millis(5).await,
        }
    }

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
    let mut last_volume = get_cached_global_settings().volume;

    event_task!(handle = handle, {
        Timer::after_millis(500).await;

        let current_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
        if current_version != last_cache_version {
            last_cache_version = current_version;
            let new_volume = get_cached_global_settings().volume;
            if new_volume != last_volume {
                last_volume = new_volume;
                for _ in 0..3 {
                    match dfplayer.set_volume(new_volume).await {
                        Ok(_) => break,
                        Err(_) => Timer::after_millis(5).await,
                    }
                }
            }
        }
    });
}
