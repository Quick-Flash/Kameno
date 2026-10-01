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
use embassy_rp::gpio::{Level, Output};
use embassy_rp::peripherals::{DMA_CH4, PIN_7, PIN_19, PIO2};
use embassy_rp::pio::Pio;
use static_cell::ConstStaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

use crate::Irqs;

// Local cyw43 patch retains only one Wi-Fi RX/TX slot: this task discards
// the network device and uses Bluetooth's independent four-slot queues.
// State is !Send; retain core-0-only ownership rather than implementing Send.
// Const initialization avoids copying 11 KiB through task's poll stack.
static mut CYW43_STATE: ConstStaticCell<cyw43::State> = ConstStaticCell::new(cyw43::State::new());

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

    // TEMP HARDWARE DEBUG (revert to `false` once RM2 is confirmed
    // detected again): bypasses PioSpi/cyw43 entirely and bit-bangs CLK and
    // DIO as plain GPIO outputs, one at a time, so a hand-held multimeter
    // (plain DC volts, no scope/Hz mode needed) can confirm the RP2350 pin
    // + wire actually reaches the module's pad at all — independent of
    // whether the PIO gSPI program or the module itself is at fault.
    // Probe AT THE MODULE'S PIN, not the RP2350 header, to test the whole
    // path including the wire/connector.
    const RM2_PIN_DIAG: bool = false;
    if RM2_PIN_DIAG {
        let mut clk_out = Output::new(clk, Level::Low);
        let mut dio_out = Output::new(dio, Level::Low);
        let mut cs = cs;
        let mut power = power;
        power.set_high();

        async fn hold(handle: &'static TaskHandle) {
            for _ in 0..5 {
                handle.update_stats();
                embassy_time::Timer::after_millis(1_000).await;
            }
        }

        loop {
            defmt::info!("RM2 pin diag: CLK -> high");
            clk_out.set_high();
            hold(handle).await;
            defmt::info!("RM2 pin diag: CLK -> low");
            clk_out.set_low();
            hold(handle).await;

            defmt::info!("RM2 pin diag: DIO -> high");
            dio_out.set_high();
            hold(handle).await;
            defmt::info!("RM2 pin diag: DIO -> low");
            dio_out.set_low();
            hold(handle).await;

            defmt::info!("RM2 pin diag: CS -> high");
            cs.set_high();
            hold(handle).await;
            defmt::info!("RM2 pin diag: CS -> low");
            cs.set_low();
            hold(handle).await;
        }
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
    // TEMP HARDWARE DEBUG (revert once RM2 is confirmed detected again): logs
    // the raw gSPI response every attempt instead of discarding it, and
    // stretches the probe window to ~2 minutes at a human-sized 500ms
    // interval so a hand-held multimeter (frequency mode on CLK/DIO, or just
    // steady DC) has time to actually land on a pin. All-0s back usually
    // means DIO stuck low / CS never asserting; all-1s (0xFFFFFFFF) usually
    // means DIO floating/pulled high with nothing driving it.
    for attempt in 0..240u32 {
        let mut buf = [0u32; 1];
        let _ = spi.cmd_read(probe_cmd, &mut buf).await;
        let raw = swap16(buf[0]);
        defmt::info!("RM2 probe attempt {}: raw=0x{:08x}", attempt, raw);
        if raw == FEEDBEAD {
            chip_present = true;
            break;
        }
        embassy_time::Timer::after_millis(500).await;
    }
    if !chip_present {
        defmt::warn!("RM2 not detected (no response on gSPI), skipping Bluetooth init");
        loop {
            handle.update_stats();
            embassy_time::Timer::after_millis(1_000).await;
        }
    }

    // SAFETY: only this boot-pinned task accesses cell. ConstStaticCell::take
    // enforces one acquisition; Bluetooth state and runner stay on core 0.
    let state = unsafe { (&*core::ptr::addr_of!(CYW43_STATE)).take() };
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
