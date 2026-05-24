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

use supren_core::settings::{all_setting_descriptors, dispatch_get};
use supren_protocol::{
    codec::{decode_request, encode_entity_info, encode_get_all_done, encode_value_chunk},
    frame::{CobsDecoder, MAX_FRAME_SIZE, decode_frame, encode_frame},
    messages::MessageType,
};

use crate::protocol_handler::handle_request;
use crate::storage::get_cached_app_cache;
use crate::telemetry::SYSTEM_TELEMETRY;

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
    let serial_fut = run_protocol(handle, class);

    embassy_futures::join::join(usb_fut, serial_fut).await;
}

async fn run_protocol<'d, D: embassy_usb::driver::Driver<'d>>(
    handle: &'static TaskHandle,
    mut class: CdcAcmClass<'d, D>,
) {
    let mut rx_buf = [0u8; 64];
    let mut decoder = CobsDecoder::new();

    event_task!(handle = handle, {
        class.wait_connection().await;

        let _ = protocol_loop(&mut class, &mut rx_buf, &mut decoder).await;
    });
}

async fn protocol_loop<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    rx_buf: &mut [u8; 64],
    decoder: &mut CobsDecoder,
) -> Result<(), ()> {
    loop {
        let n = class.read_packet(rx_buf).await.map_err(|_| ())?;

        for &byte in &rx_buf[..n] {
            if let Some(_frame_len) = decoder.feed(byte) {
                let frame_buf = decoder.buffer_mut();
                if let Ok(frame) = decode_frame(frame_buf) {
                    let msg_type = frame.msg_type;
                    let seq = frame.seq;
                    let payload = frame.payload;

                    if let Some(request) = decode_request(msg_type, payload) {
                        dispatch_request(class, request, seq).await?;
                    }
                }
                decoder.clear();
            }
        }
    }
}

async fn dispatch_request<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    request: supren_protocol::messages::Request,
    seq: u8,
) -> Result<(), ()> {
    use supren_protocol::messages::Request;

    match request {
        Request::GetSchema => {
            send_schema(class, seq).await?;
        }
        Request::GetAllSettings => {
            send_all_settings(class, seq).await?;
        }
        Request::GetAllTelemetry => {
            send_all_telemetry(class, seq).await?;
        }
        other => {
            let mut response_buf = [0u8; 128];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            if let Some((msg_type, payload_len)) = handle_request(other, &mut response_buf).await {
                send_frame(
                    class,
                    msg_type,
                    seq,
                    &response_buf[..payload_len],
                    &mut out_buf,
                )
                .await?;
            }
        }
    }

    Ok(())
}

async fn send_schema<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    let descriptors = all_setting_descriptors();
    let mut payload_buf = [0u8; 128];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for desc in descriptors {
        let payload_len = encode_entity_info(desc, &mut payload_buf);
        send_frame(
            class,
            MessageType::EntityInfo,
            seq,
            &payload_buf[..payload_len],
            &mut out_buf,
        )
        .await?;
    }

    // Schema done — 0 bytes payload
    send_frame(class, MessageType::SchemaDone, seq, &[], &mut out_buf).await
}

async fn send_all_settings<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    let descriptors = all_setting_descriptors();
    let cache = get_cached_app_cache();
    let total = descriptors.len() as u16;

    let mut chunk: heapless::Vec<(u16, heapless::Vec<u8, 8>), 16> = heapless::Vec::new();
    let mut payload_buf = [0u8; 256];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for desc in descriptors {
        if let Some(value) = dispatch_get(desc.id, cache) {
            let mut val_bytes = [0u8; 8];
            let val_len = value.to_bytes(&mut val_bytes).min(8);
            let mut hv: heapless::Vec<u8, 8> = heapless::Vec::new();
            let _ = hv.extend_from_slice(&val_bytes[..val_len]);
            let _ = chunk.push((desc.id, hv));

            if chunk.is_full() {
                flush_chunk(class, seq, &chunk, &mut payload_buf, &mut out_buf).await?;
                chunk.clear();
            }
        }
    }

    if !chunk.is_empty() {
        flush_chunk(class, seq, &chunk, &mut payload_buf, &mut out_buf).await?;
    }

    // GetAllDone
    let done_len = encode_get_all_done(total, &mut payload_buf);
    send_frame(
        class,
        MessageType::GetAllDone,
        seq,
        &payload_buf[..done_len],
        &mut out_buf,
    )
    .await
}

// Telemetry IDs live above the settings ID space (settings use 1..=N).
const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;

async fn send_all_telemetry<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    let uptime = SYSTEM_TELEMETRY.uptime_ms().to_le_bytes();
    let frame_count = SYSTEM_TELEMETRY.frame_count().to_le_bytes();

    let pairs: [(u16, &[u8]); 2] = [
        (TELEMETRY_ID_UPTIME_MS, &uptime),
        (TELEMETRY_ID_FRAME_COUNT, &frame_count),
    ];

    let mut payload_buf = [0u8; 64];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    let payload_len = encode_value_chunk(&pairs, &mut payload_buf);
    send_frame(
        class,
        MessageType::ValueChunk,
        seq,
        &payload_buf[..payload_len],
        &mut out_buf,
    )
    .await?;

    let done_len = encode_get_all_done(pairs.len() as u16, &mut payload_buf);
    send_frame(
        class,
        MessageType::GetAllDone,
        seq,
        &payload_buf[..done_len],
        &mut out_buf,
    )
    .await
}

async fn flush_chunk<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
    chunk: &heapless::Vec<(u16, heapless::Vec<u8, 8>), 16>,
    payload_buf: &mut [u8],
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let pairs: heapless::Vec<(u16, &[u8]), 16> =
        chunk.iter().map(|(id, v)| (*id, v.as_slice())).collect();
    let payload_len = encode_value_chunk(pairs.as_slice(), payload_buf);
    send_frame(
        class,
        MessageType::ValueChunk,
        seq,
        &payload_buf[..payload_len],
        out_buf,
    )
    .await
}

async fn send_frame<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    msg_type: MessageType,
    seq: u8,
    payload: &[u8],
    out_buf: &mut [u8],
) -> Result<(), ()> {
    use supren_protocol::frame::Frame;
    let frame = Frame::new(msg_type as u8, seq, payload);
    let encoded_len = encode_frame(frame, out_buf).map_err(|_| ())?;
    send_bytes(class, &out_buf[..encoded_len]).await
}

async fn send_bytes<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    data: &[u8],
) -> Result<(), ()> {
    // CDC ACM max packet size is 64; split larger payloads
    for chunk in data.chunks(64) {
        class.write_packet(chunk).await.map_err(|_| ())?;
    }
    Ok(())
}
