/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::Peri;
use embassy_rp::usb::{Driver, InterruptHandler};
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::{Builder, Config};
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

use supren_protocol::{
    codec::{
        decode_request, encode_error, encode_list_subs_resp, encode_reset_all_resp,
        encode_sub_resp, encode_sync_resp,
    },
    frame::{CobsDecoder, MAX_FRAME_SIZE, decode_frame},
    messages::{ErrorCode, MessageType},
    session::{
        AppDispatch, FrameTransport, MAX_SUBS, Subs, handle_single_request, send_frame,
        stream_all_settings, stream_schema,
    },
};

use embassy_time::Instant;

use crate::protocol_handler::{SuprenApp, send_all_instances, send_all_telemetry, send_task_stats};

// ── CDC ACM transport wrapper ─────────────────────────────────────────────────

/// Newtype that implements `FrameTransport` for Embassy's `CdcAcmClass`.
///
/// Required because Rust's orphan rules prohibit implementing a foreign trait
/// directly for a foreign generic type with uncovered type parameters.
struct CdcTransport<'a, 'd, D: embassy_usb::driver::Driver<'d>>(&'a mut CdcAcmClass<'d, D>);

impl<'a, 'd, D: embassy_usb::driver::Driver<'d>> FrameTransport for CdcTransport<'a, 'd, D> {
    async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()> {
        for chunk in data.chunks(64) {
            self.0.write_packet(chunk).await.map_err(|_| ())?;
        }
        Ok(())
    }
}

// ── Task definition macro ─────────────────────────────────────────────────────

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
    // Delay USB initialization to avoid UI freeze on RP2350.
    // 100ms crashes, 101ms works — 200ms provides a safe margin.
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
    let serial_fut = run_protocol(handle, class);

    embassy_futures::join::join(usb_fut, serial_fut).await;
}

// ── Protocol loop ─────────────────────────────────────────────────────────────

async fn run_protocol<'d, D: embassy_usb::driver::Driver<'d>>(
    handle: &'static TaskHandle,
    mut class: CdcAcmClass<'d, D>,
) {
    let mut rx_buf = [0u8; 64];
    let mut decoder = CobsDecoder::new();

    event_task!(handle = handle, {
        class.wait_connection().await;
        decoder.clear();
        let _ = protocol_loop(&mut class, &mut rx_buf, &mut decoder, handle).await;
    });
}

async fn protocol_loop<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    rx_buf: &mut [u8; 64],
    decoder: &mut CobsDecoder,
    handle: &'static TaskHandle,
) -> Result<(), ()> {
    let mut app = SuprenApp;
    let mut subs = Subs::new();
    let mut last_write_seq: Option<u8> = None;

    loop {
        use embassy_futures::select::{Either, select};

        match select(
            class.read_packet(rx_buf),
            embassy_time::Timer::after_millis(50),
        )
        .await
        {
            Either::First(Ok(n)) => {
                for &byte in &rx_buf[..n] {
                    if decoder.feed(byte).is_some() {
                        let frame_buf = decoder.buffer_mut();
                        if let Ok(frame) = decode_frame(frame_buf) {
                            let seq = frame.seq;
                            let req = decode_request(frame.msg_type, frame.payload);
                            if let Some(req) = req {
                                dispatch_request(
                                    &mut CdcTransport(class),
                                    &mut app,
                                    req,
                                    seq,
                                    &mut subs,
                                    &mut last_write_seq,
                                )
                                .await?;
                            } else {
                                let mut err_buf = [0u8; 8];
                                let mut out_buf = [0u8; MAX_FRAME_SIZE];
                                let n = encode_error(
                                    ErrorCode::UnknownMessage as u8,
                                    None,
                                    &mut err_buf,
                                );
                                send_frame(
                                    &mut CdcTransport(class),
                                    MessageType::Error,
                                    seq,
                                    &err_buf[..n],
                                    &mut out_buf,
                                )
                                .await?;
                            }
                        }
                        decoder.clear();
                    }
                }
            }
            Either::First(Err(_)) => break,
            Either::Second(_) => {
                if class.line_coding().data_rate() == 1200 {
                    embassy_rp::rom_data::reset_to_usb_boot(0, 0);
                }

                let now_ms = Instant::now().as_millis();
                subs.send_events(&mut CdcTransport(class), now_ms, |id, buf| {
                    app.get_compact(id, buf)
                })
                .await?;

                #[cfg(feature = "defmt-over-usb")]
                while let Ok(defmt_bytes) = crate::defmt_transport::LOG_CHANNEL.try_receive() {
                    let mut out_buf = [0u8; MAX_FRAME_SIZE];
                    send_frame(
                        &mut CdcTransport(class),
                        MessageType::LogMessage,
                        0,
                        &defmt_bytes,
                        &mut out_buf,
                    )
                    .await?;
                }
            }
        }

        // The outer event_task body stays inside protocol_loop while USB is
        // connected. Report each completed poll here, including idle polls.
        handle.update_stats();
    }
    Ok(())
}

// ── Request dispatch ──────────────────────────────────────────────────────────

async fn dispatch_request<T: FrameTransport, A: AppDispatch>(
    transport: &mut T,
    app: &mut A,
    request: supren_protocol::messages::Request,
    seq: u8,
    subs: &mut Subs,
    last_write_seq: &mut Option<u8>,
) -> Result<(), ()> {
    use supren_protocol::messages::Request;

    match request {
        // ── Subscriptions ────────────────────────────────────────────────────
        Request::Subscribe { id, rate_hz } => {
            let status = if !app.can_subscribe(id) {
                if app.descriptors().iter().any(|d| d.id == id) {
                    ErrorCode::NotSubscribable as u8
                } else {
                    ErrorCode::InvalidEntity as u8
                }
            } else if subs.add(id, rate_hz) {
                0u8
            } else {
                1u8
            };
            let mut payload_buf = [0u8; 8];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let n = encode_sub_resp(id, status, &mut payload_buf);
            send_frame(
                transport,
                MessageType::SubResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        Request::Unsubscribe { id } => {
            subs.remove(id);
        }

        Request::ListSubscriptions => {
            let mut pairs: heapless::Vec<(u16, u16), MAX_SUBS> = heapless::Vec::new();
            for sub in subs.entries_mut().iter().flatten() {
                let _ = pairs.push((sub.id, sub.rate_hz));
            }
            let mut payload_buf = [0u8; 128];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let n = encode_list_subs_resp(&pairs, &mut payload_buf);
            send_frame(
                transport,
                MessageType::ListSubsResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        // ── Multi-frame responses ─────────────────────────────────────────────
        Request::GetSchema => {
            stream_schema(transport, app.group_names(), app.descriptors(), seq).await?
        }
        Request::GetAllSettings => {
            stream_all_settings(
                transport,
                app.descriptors(),
                |id, buf| app.get(id, buf),
                seq,
            )
            .await?
        }
        Request::GetAllTelemetry => send_all_telemetry(transport, seq).await?,
        Request::GetAllInstances => send_all_instances(transport, seq).await?,
        Request::GetTaskStats => send_task_stats(transport, seq).await?,

        // ── Storage-level operations ──────────────────────────────────────────
        Request::Sync => {
            let queue_len = app.sync().await;
            let mut payload_buf = [0u8; 4];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let n = encode_sync_resp(queue_len, &mut payload_buf);
            send_frame(
                transport,
                MessageType::SyncResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        Request::ResetAll => {
            let mut payload_buf = [0u8; 4];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let status = if app.reset_all().await.is_ok() {
                0u8
            } else {
                1u8
            };
            let n = encode_reset_all_resp(status, &mut payload_buf);
            send_frame(
                transport,
                MessageType::ResetAllResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        // ── Single request/response (generic) ────────────────────────────────
        other => {
            let is_write = matches!(
                other,
                Request::Set { .. } | Request::SetMultiple { .. } | Request::Reset { .. }
            );
            if is_write {
                if *last_write_seq == Some(seq) {
                    let mut err_buf = [0u8; 8];
                    let mut out_buf = [0u8; MAX_FRAME_SIZE];
                    let n = encode_error(ErrorCode::DuplicateRequest as u8, None, &mut err_buf);
                    return send_frame(
                        transport,
                        MessageType::Error,
                        seq,
                        &err_buf[..n],
                        &mut out_buf,
                    )
                    .await;
                }
                *last_write_seq = Some(seq);
            }
            handle_single_request(transport, app, other, seq).await?;
        }
    }

    Ok(())
}
