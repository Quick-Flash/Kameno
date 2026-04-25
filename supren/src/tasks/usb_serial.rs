/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::Peri;
use embassy_rp::rom_data;
use embassy_rp::usb::{Driver, InterruptHandler};
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::{Builder, Config};
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

#[macro_export]
macro_rules! define_usb_task {
    (
        usb = $usb:ty,
        irq = $irq:ty
    ) => {
        #[embassy_executor::task]
        pub async fn usb_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            usb: embassy_rp::Peri<'static, $usb>,
            _irq: $irq,
        ) {
            $crate::tasks::usb_serial::usb_task_impl::<$usb, $irq>(handle, usb, _irq).await;
        }
    };
}

pub async fn usb_task_impl<USB, IRQ>(
    handle: &'static TaskHandle,
    usb_peripheral: Peri<'static, USB>,
    _irq: IRQ,
) where
    USB: embassy_rp::usb::Instance,
    IRQ: embassy_rp::interrupt::typelevel::Binding<
            <USB as embassy_rp::usb::Instance>::Interrupt,
            InterruptHandler<USB>,
        >,
{
    // Delay USB initialization to avoid UI freeze on RP2350
    // Without this delay, the USB task causes the UI to freeze immediately on startup.
    // The exact cause is unclear - possibly USB peripheral needs time to stabilize,
    // or there's a race condition with interrupt setup. 100ms crashes, 101ms works,
    // suggesting a timing-dependent race condition. 200ms provides safety margin.
    embassy_time::Timer::after_millis(200).await;

    let driver = Driver::new(usb_peripheral, _irq);

    let mut config = Config::new(0x16c0, 0x27dd);
    config.manufacturer = Some("Supren");
    config.product = Some("Supren Radio Controller");
    config.serial_number = Some("12345678");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    config.device_class = 0xEF;
    config.device_sub_class = 0x02;
    config.device_protocol = 0x01;
    config.composite_with_iads = true;

    static CONFIG_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static CONTROL_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    static STATE: StaticCell<State> = StaticCell::new();

    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESC.init([0; 256]),
        BOS_DESC.init([0; 256]),
        &mut [],
        CONTROL_BUF.init([0; 64]),
    );

    let class = CdcAcmClass::new(&mut builder, STATE.init(State::new()), 64);
    let mut usb = builder.build();

    let usb_fut = usb.run();
    let serial_fut = handle_serial_commands(handle, class);

    embassy_futures::join::join(usb_fut, serial_fut).await;
}

async fn handle_serial_commands<'d, D: embassy_usb::driver::Driver<'d>>(
    handle: &'static TaskHandle,
    mut class: CdcAcmClass<'d, D>,
) {
    let mut buf = [0u8; 64];
    let mut cmd_buf = [0u8; 32];
    let mut cmd_len = 0;

    event_task!(handle = handle, {
        class.wait_connection().await;
        // USB: Connected

        let _ = serial_loop(&mut class, &mut buf, &mut cmd_buf, &mut cmd_len).await;

        // USB: Disconnected
    });
}

async fn serial_loop<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    buf: &mut [u8],
    cmd_buf: &mut [u8],
    cmd_len: &mut usize,
) -> Result<(), ()> {
    loop {
        let n = class.read_packet(buf).await.map_err(|_| ())?;

        for &byte in &buf[..n] {
            if byte == b'\n' || byte == b'\r' {
                if *cmd_len > 0 {
                    if let Ok(cmd) = core::str::from_utf8(&cmd_buf[..*cmd_len]) {
                        handle_command(class, cmd.trim()).await;
                    }
                    *cmd_len = 0;
                }
            } else if *cmd_len < cmd_buf.len() {
                cmd_buf[*cmd_len] = byte;
                *cmd_len += 1;
            } else {
                send_response(class, "Error: Command too long\r\n").await;
                *cmd_len = 0;
            }
        }
    }
}

async fn handle_command<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    cmd: &str,
) {
    match cmd {
        "BOOTLOADER" | "bootloader" | "RESET" | "reset" => {
            send_response(class, "Entering bootloader mode...\r\n").await;
            embassy_time::Timer::after_millis(100).await;
            rom_data::reset_to_usb_boot(0, 0);
        }
        "INFO" | "info" => {
            send_response(class, "Supren Radio Controller v0.1.0\r\n").await;
        }
        "HELP" | "help" => {
            send_response(class, "Commands:\r\n").await;
            send_response(class, "  BOOTLOADER - Enter USB bootloader mode\r\n").await;
            send_response(class, "  INFO       - Show device information\r\n").await;
            send_response(class, "  HELP       - Show this help\r\n").await;
        }
        "" => {
            // Ignore empty commands
        }
        _ => {
            send_response(class, "Unknown command. Type HELP for commands.\r\n").await;
        }
    }
}

async fn send_response<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    msg: &str,
) {
    let _ = class.write_packet(msg.as_bytes()).await;
}
