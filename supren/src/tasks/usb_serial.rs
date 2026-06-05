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

use crate::boards::{
    all_entity_group_names, all_setting_descriptors, dispatch_get, find_setting_descriptor,
};
use supren_protocol::{
    DataType,
    codec::{
        ENTITY_INFO_MAX_SIZE, EVENT_MAX_SIZE, VALUE_CHUNK_MAX_SIZE, decode_request,
        encode_entity_info, encode_error, encode_event, encode_get_all_done, encode_group_info,
        encode_list_subs_resp, encode_reset_all_resp, encode_sub_resp, encode_sync_resp,
        encode_value_chunk, encode_value_resp,
    },
    frame::{CobsDecoder, MAX_FRAME_SIZE, decode_frame, encode_frame},
    messages::{ErrorCode, MessageType},
};

use embassy_time::Instant;

use crate::boards::reset_all_to_defaults;
use crate::protocol_handler::handle_request;
use crate::tasks::storage::{flash_queue_len, get_cached_app_cache, wait_for_flash_queue_empty};
use supren_core::telemetry::SYSTEM_TELEMETRY;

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

// ── Subscription tracking ─────────────────────────────────────────────────────

const MAX_SUBS: usize = 16;

#[derive(Copy, Clone)]
struct Sub {
    id: u16,
    rate_hz: u16,
    last_value: [u8; 8],
    last_len: usize,
    last_event_at: Instant,
    pending_initial: bool,
}

struct Subs {
    entries: [Option<Sub>; MAX_SUBS],
}

impl Subs {
    const fn new() -> Self {
        Self {
            entries: [None; MAX_SUBS],
        }
    }

    fn add(&mut self, id: u16, rate_hz: u16) -> bool {
        // Update rate_hz if already subscribed; re-arm initial event so host gets current value.
        if let Some(sub) = self.entries.iter_mut().flatten().find(|s| s.id == id) {
            sub.rate_hz = rate_hz;
            sub.pending_initial = true;
            return true;
        }

        if let Some(slot) = self.entries.iter_mut().find(|s| s.is_none()) {
            *slot = Some(Sub {
                id,
                rate_hz,
                last_value: [0u8; 8],
                last_len: 0,
                last_event_at: Instant::now(),
                pending_initial: true,
            });
            true
        } else {
            false
        }
    }

    fn remove(&mut self, id: u16) {
        if let Some(slot) = self
            .entries
            .iter_mut()
            .find(|s| s.is_some_and(|e| e.id == id))
        {
            *slot = None;
        }
    }

    fn count(&self) -> usize {
        self.entries.iter().filter(|s| s.is_some()).count()
    }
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
        // Clear stale bytes from previous connection before entering protocol loop.
        // The decoder is reused across cycles; without this, leftover bytes get fused
        // with the first frame of the new session, corrupting it.
        decoder.clear();

        let _ = protocol_loop(&mut class, &mut rx_buf, &mut decoder).await;
    });
}

async fn protocol_loop<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    rx_buf: &mut [u8; 64],
    decoder: &mut CobsDecoder,
) -> Result<(), ()> {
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
                            // frame is last used above; borrow of frame_buf ends here.
                            if let Some(req) = req {
                                dispatch_request(class, req, seq, &mut subs, &mut last_write_seq)
                                    .await?;
                            } else {
                                let mut err_buf = [0u8; 8];
                                let mut out_buf = [0u8; MAX_FRAME_SIZE];
                                let err_len = encode_error(
                                    ErrorCode::UnknownMessage as u8,
                                    None,
                                    &mut err_buf,
                                );
                                send_frame(
                                    class,
                                    MessageType::Error,
                                    seq,
                                    &err_buf[..err_len],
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
                check_and_send_events(class, &mut subs).await?;

                // Send any pending defmt logs
                #[cfg(feature = "defmt-over-usb")]
                while let Ok(defmt_bytes) = crate::defmt_transport::LOG_CHANNEL.try_receive() {
                    let mut out_buf = [0u8; MAX_FRAME_SIZE];
                    send_frame(
                        class,
                        MessageType::LogMessage,
                        0,
                        &defmt_bytes,
                        &mut out_buf,
                    )
                    .await?;
                }
            }
        }
    }
    Ok(())
}

async fn dispatch_request<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    request: supren_protocol::messages::Request,
    seq: u8,
    subs: &mut Subs,
    last_write_seq: &mut Option<u8>,
) -> Result<(), ()> {
    use supren_protocol::messages::Request;

    match request {
        Request::Subscribe { id, rate_hz } => {
            let status = match find_setting_descriptor(id) {
                None => ErrorCode::InvalidEntity as u8,
                Some(desc) if desc.data_type() == DataType::Bytes => {
                    ErrorCode::NotSubscribable as u8
                }
                Some(_) => {
                    if subs.add(id, rate_hz) {
                        0u8
                    } else {
                        1u8
                    }
                }
            };
            let mut payload_buf = [0u8; 8];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let payload_len = encode_sub_resp(id, status, &mut payload_buf);
            send_frame(
                class,
                MessageType::SubResp,
                seq,
                &payload_buf[..payload_len],
                &mut out_buf,
            )
            .await?;
        }

        Request::Unsubscribe { id } => {
            subs.remove(id);
            // Fire-and-forget: no response
        }

        Request::ListSubscriptions => {
            let mut pairs: heapless::Vec<(u16, u16), MAX_SUBS> = heapless::Vec::new();
            for sub in subs.entries.iter().flatten() {
                let _ = pairs.push((sub.id, sub.rate_hz));
            }
            let mut payload_buf = [0u8; 128];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let payload_len = encode_list_subs_resp(&pairs, &mut payload_buf);
            send_frame(
                class,
                MessageType::ListSubsResp,
                seq,
                &payload_buf[..payload_len],
                &mut out_buf,
            )
            .await?;
        }

        Request::GetSchema => send_schema(class, seq).await?,
        Request::GetAllSettings => send_all_settings(class, seq).await?,
        Request::GetAllTelemetry => send_all_telemetry(class, seq).await?,
        Request::GetAllInstances => send_all_instances(class, seq).await?,

        Request::Sync => {
            wait_for_flash_queue_empty().await;
            let mut payload_buf = [0u8; 4];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let payload_len = encode_sync_resp(flash_queue_len() as u8, &mut payload_buf);
            send_frame(
                class,
                MessageType::SyncResp,
                seq,
                &payload_buf[..payload_len],
                &mut out_buf,
            )
            .await?;
        }

        Request::ResetAll => {
            let mut payload_buf = [0u8; 4];
            let mut out_buf = [0u8; MAX_FRAME_SIZE];
            let status = match reset_all_to_defaults().await {
                Ok(()) => 0u8,
                Err(_) => 1u8,
            };
            let payload_len = encode_reset_all_resp(status, &mut payload_buf);
            send_frame(
                class,
                MessageType::ResetAllResp,
                seq,
                &payload_buf[..payload_len],
                &mut out_buf,
            )
            .await?;
        }

        other => {
            let is_write = matches!(
                other,
                Request::Set { .. } | Request::SetMultiple { .. } | Request::Reset { .. }
            );
            if is_write {
                if *last_write_seq == Some(seq) {
                    let mut err_buf = [0u8; 8];
                    let mut out_buf = [0u8; MAX_FRAME_SIZE];
                    let err_len =
                        encode_error(ErrorCode::DuplicateRequest as u8, None, &mut err_buf);
                    return send_frame(
                        class,
                        MessageType::Error,
                        seq,
                        &err_buf[..err_len],
                        &mut out_buf,
                    )
                    .await;
                }
                *last_write_seq = Some(seq);
            }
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

async fn check_and_send_events<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    subs: &mut Subs,
) -> Result<(), ()> {
    if subs.count() == 0 {
        return Ok(());
    }

    // Snapshot cache to a local copy. Holding a &'static AppCache across awaits creates
    // a data race window: a concurrent update_cache call on the other core can reuse the
    // buffer this reference points to. A stack copy is safe regardless of cache swaps.
    let cache = *get_cached_app_cache();
    let now = Instant::now();
    let mut payload_buf = [0u8; EVENT_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for slot in subs.entries.iter_mut() {
        let Some(sub) = slot else { continue };

        // Enforce rate_hz: skip if minimum interval hasn't elapsed since last event.
        // rate_hz = 0 means no rate limiting.
        if sub.rate_hz > 0 {
            let min_interval_ms = 1000u64 / sub.rate_hz as u64;
            if (now - sub.last_event_at).as_millis() < min_interval_ms {
                continue;
            }
        }

        let Some(val) = dispatch_get(sub.id, &cache) else {
            continue;
        };
        let mut new_bytes = [0u8; 8];
        let new_len = val.to_bytes(&mut new_bytes).min(8);

        let changed =
            new_len != sub.last_len || new_bytes[..new_len] != sub.last_value[..sub.last_len];
        if sub.pending_initial || changed {
            sub.last_value = new_bytes;
            sub.last_len = new_len;
            sub.last_event_at = now;
            sub.pending_initial = false;
            let payload_len = encode_event(sub.id, &new_bytes[..new_len], &mut payload_buf);
            send_frame(
                class,
                MessageType::Event,
                0,
                &payload_buf[..payload_len],
                &mut out_buf,
            )
            .await?;
        }
    }
    Ok(())
}

async fn send_schema<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    let mut payload_buf = [0u8; ENTITY_INFO_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    // Send group names first so the GUI can label groups without hardcoded mappings.
    for (name, entity_group) in all_entity_group_names() {
        let payload_len = encode_group_info(entity_group, name, &mut payload_buf);
        send_frame(
            class,
            MessageType::GroupInfo,
            seq,
            &payload_buf[..payload_len],
            &mut out_buf,
        )
        .await?;
    }

    for desc in all_setting_descriptors() {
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
    // Snapshot cache: same rationale as check_and_send_events — avoids holding a
    // &'static across send_frame awaits while the other core may reuse the buffer.
    let cache = *get_cached_app_cache();
    let total = descriptors.len() as u16;

    let mut chunk: heapless::Vec<(u16, heapless::Vec<u8, 8>), 16> = heapless::Vec::new();
    // Only needs to hold encode_value_resp (2+64) or encode_get_all_done (2) output.
    let mut payload_buf = [0u8; 68];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for desc in descriptors {
        if let Some(value) = dispatch_get(desc.id, &cache) {
            if desc.data_type() == DataType::Bytes {
                // Bytes fields exceed the 8-byte chunk slot; send individually as GetResp.
                if !chunk.is_empty() {
                    flush_chunk(class, seq, &chunk, &mut out_buf).await?;
                    chunk.clear();
                }
                let mut val_buf = [0u8; supren_protocol::entity::MAX_BYTES_LEN];
                let val_len = value.to_bytes(&mut val_buf);
                let resp_len = encode_value_resp(desc.id, &val_buf[..val_len], &mut payload_buf);
                send_frame(
                    class,
                    MessageType::GetResp,
                    seq,
                    &payload_buf[..resp_len],
                    &mut out_buf,
                )
                .await?;
            } else {
                let mut val_bytes = [0u8; 8];
                let val_len = value.to_bytes(&mut val_bytes);
                let mut hv: heapless::Vec<u8, 8> = heapless::Vec::new();
                let _ = hv.extend_from_slice(&val_bytes[..val_len]);
                let _ = chunk.push((desc.id, hv));

                if chunk.is_full() {
                    flush_chunk(class, seq, &chunk, &mut out_buf).await?;
                    chunk.clear();
                }
            }
        }
    }

    if !chunk.is_empty() {
        flush_chunk(class, seq, &chunk, &mut out_buf).await?;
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

/// Stream all instances of every entity group.
///
/// For each entity group (in order), iterates 0..entity_instance_count(group) instances.
/// Each instance is preceded by an InstanceContext(entity_group, instance_idx) frame,
/// followed by ValueChunk frames for that group's settings read from that instance's data.
///
/// Non-active instances are loaded from flash without touching the device's runtime state.
/// Bytes fields are truncated to 8 bytes (consistent with ValueChunk; GUI fetches full
/// values via GetReq if needed).
async fn send_all_instances<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    use crate::boards::{entity_instance_count, load_instance_into_cache};

    let descriptors = all_setting_descriptors();
    let base_cache = *get_cached_app_cache();

    // Collect unique entity groups in order, paired with their setting descriptors.
    let mut groups: heapless::Vec<u8, 8> = heapless::Vec::new();
    for desc in descriptors {
        if !groups.contains(&desc.entity_group) {
            let _ = groups.push(desc.entity_group);
        }
    }

    let total_instances: u16 = groups
        .iter()
        .map(|&g| entity_instance_count(g) as u16)
        .fold(0u16, u16::saturating_add);
    let total_settings: u32 = groups
        .iter()
        .map(|&g| {
            let n = descriptors.iter().filter(|d| d.entity_group == g).count() as u32;
            n.saturating_mul(entity_instance_count(g) as u32)
        })
        .fold(0u32, u32::saturating_add);

    let mut payload_buf = [0u8; 68];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    let _ = total_instances; // available for callers/logging if desired

    for &group in &groups {
        let instance_count = entity_instance_count(group);
        for idx in 0..instance_count {
            // InstanceContext: [entity_group: u8, instance_idx: u8]
            let ctx = [group, idx as u8];
            send_frame(class, MessageType::InstanceContext, seq, &ctx, &mut out_buf).await?;

            // Build a temporary cache with this instance loaded.
            let mut temp_cache = base_cache;
            load_instance_into_cache(group, idx, &mut temp_cache).await;

            // Flush ValueChunks for this group's settings read from the temp cache.
            let mut chunk: heapless::Vec<(u16, heapless::Vec<u8, 8>), 16> = heapless::Vec::new();
            for desc in descriptors {
                if desc.entity_group != group {
                    continue;
                }
                if let Some(value) = dispatch_get(desc.id, &temp_cache) {
                    let mut val_bytes = [0u8; 8];
                    let val_len = value.to_bytes(&mut val_bytes);
                    let mut hv: heapless::Vec<u8, 8> = heapless::Vec::new();
                    let _ = hv.extend_from_slice(&val_bytes[..val_len.min(8)]);
                    let _ = chunk.push((desc.id, hv));
                    if chunk.is_full() {
                        flush_chunk(class, seq, &chunk, &mut out_buf).await?;
                        chunk.clear();
                    }
                }
            }
            if !chunk.is_empty() {
                flush_chunk(class, seq, &chunk, &mut out_buf).await?;
            }
        }
    }

    let done_len =
        encode_get_all_done(total_settings.min(u16::MAX as u32) as u16, &mut payload_buf);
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
const TELEMETRY_ID_CRASH_COUNT: u16 = 0x8003;
const TELEMETRY_ID_CRASH_INFO: u16 = 0x8004;

async fn send_all_telemetry<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    seq: u8,
) -> Result<(), ()> {
    let uptime = SYSTEM_TELEMETRY.uptime_ms().to_le_bytes();
    let frame_count = SYSTEM_TELEMETRY.frame_count().to_le_bytes();
    let crash_count = SYSTEM_TELEMETRY.crash_count().to_le_bytes();
    let crash_info = SYSTEM_TELEMETRY.crash_info().to_le_bytes();

    let pairs: [(u16, &[u8]); 4] = [
        (TELEMETRY_ID_UPTIME_MS, &uptime),
        (TELEMETRY_ID_FRAME_COUNT, &frame_count),
        (TELEMETRY_ID_CRASH_COUNT, &crash_count),
        (TELEMETRY_ID_CRASH_INFO, &crash_info),
    ];

    let mut payload_buf = [0u8; VALUE_CHUNK_MAX_SIZE];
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
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let pairs: heapless::Vec<(u16, &[u8]), 16> =
        chunk.iter().map(|(id, v)| (*id, v.as_slice())).collect();
    let mut payload_buf = [0u8; VALUE_CHUNK_MAX_SIZE];
    let payload_len = encode_value_chunk(pairs.as_slice(), &mut payload_buf);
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
