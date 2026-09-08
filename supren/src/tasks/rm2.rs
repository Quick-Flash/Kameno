/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RM2 Bluetooth controller task.
//!
//! Runs on core 0 and keeps CYW43439 gSPI/HCI transport alive.

use bt_hci::cmd::SyncCmd;
use bt_hci::cmd::le::{LeSetAdvData, LeSetAdvEnable, LeSetAdvParams};
use bt_hci::controller::Controller;
use bt_hci::controller::ExternalController;
use bt_hci::param::{AddrKind, AdvChannelMap, AdvFilterPolicy, AdvKind, BdAddr, Duration};
use cyw43_pio::{PioSpi, RM2_CLOCK_DIVIDER};
use embassy_rp::Peri;
use embassy_rp::dma;
use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{DMA_CH4, PIN_7, PIN_19, PIO2};
use embassy_rp::pio::Pio;
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

use crate::Irqs;

static CYW43_STATE: StaticCell<cyw43::State> = StaticCell::new();

#[embassy_executor::task]
async fn cyw43_runner(
    runner: cyw43::Runner<'static, cyw43::SpiBus<Output<'static>, PioSpi<'static, PIO2, 0>>>,
) -> ! {
    // CYW43 runner future is not Send. Keep task boot-pinned.
    runner.run().await
}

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
    // CYW43 Bluetooth future is not Send. Keep task boot-pinned.

    let (Some(pio), Some(dio), Some(clk), Some(dma), Some(power), Some(cs)) =
        (pio, dio, clk, dma, power, cs)
    else {
        loop {
            handle.update_stats();
            embassy_time::Timer::after_millis(1_000).await;
        }
    };

    for _ in 0..2 {
        embassy_time::Timer::after_millis(1_000).await;
    }
    let mut pio = Pio::new(pio, Irqs);
    let mut spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        RM2_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        dio,
        clk,
        dma::Channel::new(dma, Irqs),
    );
    let mut power = power;

    // Power-cycle WL_REG_ON — same reset `cyw43::SpiBus::init()` does
    // internally — so the chip (if present) is ready to answer the probe
    // below.
    power.set_low();
    embassy_time::Timer::after_millis(20).await;
    power.set_high();
    embassy_time::Timer::after_millis(250).await;

    // Bounded presence probe, replicating the exact register read
    // `cyw43::SpiBus::init()` does first (REG_BUS_TEST_RO always answers
    // 0xFEEDBEAD on real hardware) — but *our* copy is bounded, unlike
    // theirs. `cyw43::SpiBus::init()`'s own version of this read is a bare
    // `while ... != FEEDBEAD {}` with no timeout at all; on real hardware it
    // resolves in one iteration, but with no RM2 module wired up nothing
    // ever answers and it spins forever. The `with_timeout(5s, ...)` around
    // `cyw43::new_with_bluetooth` below is meant to rescue exactly that
    // case, but cancelling a live SPI/DMA transfer mid-flight isn't safe
    // here and reliably wedges the whole board instead of falling back.
    // Probing first, bounded, means we never hand control to cyw43's
    // unbounded loop at all when the chip isn't there.
    const FUNC_BUS: u32 = 0;
    const REG_BUS_TEST_RO: u32 = 0x14;
    const FEEDBEAD: u32 = 0xFEEDBEAD;
    fn swap16(x: u32) -> u32 {
        x.rotate_left(16)
    }
    fn cmd_word(write: bool, incr: bool, func: u32, addr: u32, len: u32) -> u32 {
        (write as u32) << 31
            | (incr as u32) << 30
            | (func & 0b11) << 28
            | (addr & 0x1FFFF) << 11
            | (len & 0x7FF)
    }
    const READ: bool = false;
    const INC_ADDR: bool = true;
    let probe_cmd = swap16(cmd_word(READ, INC_ADDR, FUNC_BUS, REG_BUS_TEST_RO, 4));
    let mut chip_present = false;
    for _ in 0..10 {
        let mut buf = [0u32; 1];
        let _ = spi.cmd_read(probe_cmd, &mut buf).await;
        if swap16(buf[0]) == FEEDBEAD {
            chip_present = true;
            break;
        }
        embassy_time::Timer::after_millis(20).await;
    }
    if !chip_present {
        defmt::warn!("RM2 not detected (no response on gSPI), skipping Bluetooth init");
        loop {
            handle.update_stats();
            // SUPREN TEMP DIAGNOSTIC: dumps every task's last-recorded core
            // (same dynamic `TaskHandle.core()` field the GUI's telemetry
            // panel reads — see `core_index_for` in task-runtime's
            // trace.rs) alongside its run_count. Unlike a snapshot of the
            // idle-wake table (confounded by whichever core happens to be
            // running *this* diagnostic loop itself at that instant), this
            // just reads state written by whichever core last actually ran
            // each task — clean signal for "has anything ever landed on
            // core1". Logged from here since this loop is confirmed to
            // keep running reliably every second. Remove once the
            // core1-never-gets-work investigation is done.
            for h in task_runtime::linker::all_task_handles() {
                defmt::info!(
                    "task {} core={} run_count={}",
                    h.name,
                    h.core(),
                    h.stats.snapshot().run_count
                );
            }
            // SUPREN TEMP DIAGNOSTIC: raw executor_id claimed by each
            // SCHEDULER_ACCUMS slot — compare against idle_table's known
            // addresses to check whether this separate self-registering
            // table agrees on which address is core0 vs core1. Remove once
            // the core1-never-labeled investigation is done.
            for (i, id) in task_runtime::trace::diag_scheduler_accum_ids()
                .into_iter()
                .enumerate()
            {
                defmt::info!("scheduler_accum[{}] id={:x}", i, id);
            }
            embassy_time::Timer::after_millis(1_000).await;
        }
    }

    let state = CYW43_STATE.init(cyw43::State::new());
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
            Err(_) => loop {
                handle.update_stats();
                embassy_time::Timer::after_millis(1_000).await;
            },
        };

    spawner.spawn(cyw43_runner(runner).expect("CYW43 runner task slot unavailable"));
    let controller = ExternalController::<_, 2>::new(bt);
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
    };
    let reader = async {
        event_task!(handle = handle, {
            let _ = controller.read(&mut hci_rx).await;
        });
    };
    embassy_futures::select::select(command, reader).await;
}
