/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RM2 Bluetooth controller task.
//!
//! Runs on core 0 and keeps CYW43439 gSPI/HCI transport alive.

#[cfg(feature = "board-controller-wiring")]
use bt_hci::cmd::SyncCmd;
#[cfg(feature = "board-controller-wiring")]
use bt_hci::cmd::info::ReadLocalVersionInformation;
#[cfg(feature = "board-controller-wiring")]
use bt_hci::cmd::le::{LeSetAdvData, LeSetAdvEnable, LeSetAdvParams};
#[cfg(feature = "board-controller-wiring")]
use bt_hci::controller::Controller;
#[cfg(feature = "board-controller-wiring")]
use bt_hci::controller::ExternalController;
#[cfg(feature = "board-controller-wiring")]
use bt_hci::param::{AddrKind, AdvChannelMap, AdvFilterPolicy, AdvKind, BdAddr, Duration};
#[cfg(feature = "board-controller-wiring")]
use cyw43_pio::{PioSpi, RM2_CLOCK_DIVIDER};
use embassy_rp::Peri;
#[cfg(feature = "board-controller-wiring")]
use embassy_rp::dma;
use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{DMA_CH4, PIN_7, PIN_19, PIO2};
#[cfg(feature = "board-controller-wiring")]
use embassy_rp::pio::Pio;
#[cfg(feature = "board-controller-wiring")]
use static_cell::StaticCell;
use task_runtime::{event_task, periodic_task, task_handle::TaskHandle};

#[cfg(feature = "board-controller-wiring")]
use crate::Irqs;

#[cfg(feature = "board-controller-wiring")]
static CYW43_STATE: StaticCell<cyw43::State> = StaticCell::new();

#[cfg(feature = "board-controller-wiring")]
#[embassy_executor::task]
async fn cyw43_runner(
    runner: cyw43::Runner<'static, cyw43::SpiBus<Output<'static>, PioSpi<'static, PIO2, 0>>>,
) -> ! {
    runner.run().await
}

#[cfg(feature = "board-controller-wiring")]
#[embassy_executor::task]
pub async fn rm2_bluetooth_task(
    handle: &'static TaskHandle,
    spawner: embassy_executor::Spawner,
    pio: Option<Peri<'static, PIO2>>,
    dio: Option<Peri<'static, PIN_7>>,
    clk: Option<Peri<'static, PIN_19>>,
    dma: Option<Peri<'static, DMA_CH4>>,
    power: Option<Output<'static>>,
    cs: Option<Output<'static>>,
) {
    defmt::info!("RM2 Bluetooth task started");
    let (Some(pio), Some(dio), Some(clk), Some(dma), Some(power), Some(cs)) =
        (pio, dio, clk, dma, power, cs)
    else {
        loop {
            handle.update_stats();
            embassy_time::Timer::after_millis(1_000).await;
        }
    };

    for _ in 0..2 {
        defmt::info!("RM2 Bluetooth waiting before init");
        embassy_time::Timer::after_millis(1_000).await;
    }
    defmt::info!("RM2 Bluetooth initializing PIO transport");
    let mut pio = Pio::new(pio, Irqs);
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        RM2_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        dio,
        clk,
        dma::Channel::new(dma, Irqs),
    );
    let state = CYW43_STATE.init(cyw43::State::new());
    defmt::info!("RM2 Bluetooth loading firmware");
    let init = cyw43::new_with_bluetooth(
        state,
        power,
        spi,
        cyw43::aligned_bytes!("../../firmware/43439A0.bin"),
        cyw43::aligned_bytes!("../../firmware/43439A0_btfw.bin"),
        cyw43::aligned_bytes!("../../firmware/nvram_murata_1yn.bin"),
    );
    let (_net, bt, _control, runner) =
        match embassy_time::with_timeout(embassy_time::Duration::from_secs(5), init).await {
            Ok(result) => result,
            Err(_) => {
                defmt::warn!("RM2 Bluetooth init timed out; check WL_ON, CS, DAT, CLK, and GND");
                loop {
                    handle.update_stats();
                    embassy_time::Timer::after_millis(1_000).await;
                }
            }
        };

    defmt::info!("RM2 Bluetooth firmware loaded");
    spawner.spawn(cyw43_runner(runner).expect("CYW43 runner task slot unavailable"));
    let controller = ExternalController::<_, 2>::new(bt);
    defmt::info!("RM2 CYW43439 Bluetooth HCI started");
    let mut hci_rx = [0u8; 260];
    let command = async {
        let mut advertising_data_bytes = [0u8; 31];
        advertising_data_bytes[..17].copy_from_slice(&[
            2, 1, 6, 13, 9, b'S', b'u', b'p', b'r', b'e', b'n', b'-', b'R', b'a', b'd', b'i', b'o',
        ]);
        let advertising_data = LeSetAdvData::new(17, advertising_data_bytes);
        let _ = advertising_data.exec(&controller).await;

        let params = LeSetAdvParams::new(
            Duration::from_millis(100),
            Duration::from_millis(100),
            AdvKind::AdvInd,
            AddrKind::PUBLIC,
            AddrKind::PUBLIC,
            BdAddr([0; 6]),
            AdvChannelMap::ALL,
            AdvFilterPolicy::Unfiltered,
        );
        let _ = params.exec(&controller).await;
        let _ = LeSetAdvEnable::new(true).exec(&controller).await;
        defmt::info!("BLE advertising as Supren-Radio");

        periodic_task!(handle = handle, interval_us = 1_000_000, {
            defmt::info!("Bluetooth HCI query...");
            match ReadLocalVersionInformation::new().exec(&controller).await {
                Ok(version) => {
                    let company = version.company_identifier;
                    let hci_subversion = version.hci_subversion;
                    let lmp_subversion = version.lmp_subversion;
                    defmt::info!(
                        "Bluetooth HCI alive: company={} hci_subversion={} lmp_subversion={}",
                        company,
                        hci_subversion,
                        lmp_subversion
                    );
                }
                Err(error) => defmt::warn!("Bluetooth HCI command failed: {:?}", error),
            }
        });
    };
    let reader = async {
        event_task!(handle = handle, {
            let _ = controller.read(&mut hci_rx).await;
        });
    };
    embassy_futures::select::select(command, reader).await;
}

#[cfg(not(feature = "board-controller-wiring"))]
#[embassy_executor::task]
pub async fn rm2_bluetooth_task(
    handle: &'static TaskHandle,
    _spawner: embassy_executor::Spawner,
    _pio: Option<Peri<'static, PIO2>>,
    _dio: Option<Peri<'static, PIN_7>>,
    _clk: Option<Peri<'static, PIN_19>>,
    _dma: Option<Peri<'static, DMA_CH4>>,
    _power: Option<Output<'static>>,
    _cs: Option<Output<'static>>,
) {
    loop {
        handle.update_stats();
        embassy_time::Timer::after_millis(1_000).await;
    }
}
