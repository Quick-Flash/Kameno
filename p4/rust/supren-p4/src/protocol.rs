/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Supren protocol over USB CDC-ACM (the OTG port) and TCP (Wi-Fi), using
//! the same `supren-protocol` crate as the RP2350 firmware and `supren-gui`.
//! Each link has its own COBS decoder; requests are handled identically on
//! both. TCP uses lwIP directly from Rust (`platform_idf::net`).
//!
//! Settings requests (schema, get/set, defaults, sync, reset) go through
//! `supren_protocol::session`, the same engine the RP2350 firmware uses,
//! with [`P4App`] dispatching to the `extend_registry!` registry in
//! `board_settings`. Handled here: `GetAllInstances` (as the RP2350's
//! `send_all_instances`), telemetry (RP2350 IDs) and `FileList` (SD
//! directories). Subscriptions, task stats, file transfer and RP2350-only
//! requests (calibration, mass storage, games) answer
//! `Error(UnknownMessage)`.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::pipe::Pipe;
use embassy_time::{Duration, Timer};
use log::{info, warn};
use platform_idf::net::{TcpListener, TcpStream};
use supren_protocol::SettingDescriptor;
use supren_protocol::codec::{
    ERROR_MAX_SIZE, VALUE_CHUNK_MAX_SIZE, VALUE_RESP_MAX_SIZE, decode_request, encode_error, encode_file_entry,
    encode_file_list_done, encode_get_all_done, encode_instance_context, encode_reset_all_resp, encode_sync_resp,
    encode_value_chunk, encode_value_resp,
};
use supren_protocol::entity::{DataType, MAX_BYTES_LEN};
use supren_protocol::session::{
    AppDispatch, FrameTransport, PendingChunk, flush_value_chunk, handle_single_request, send_frame,
    stream_all_settings, stream_schema,
};

use crate::board_settings::{
    SCHEMA_HASH, all_entity_group_names, all_setting_descriptors, dispatch_apply_setting, dispatch_get,
    dispatch_get_default, dispatch_set_instance, dispatch_set_multiple, entity_instance_count,
    load_instance_into_cache, reset_all_to_defaults,
};
use crate::tasks::storage::{StorageError, flash_queue_len, get_cached_app_cache, wait_for_flash_queue_empty};
use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, decode_frame, encode_frame};
use supren_protocol::messages::{ErrorCode, MessageType, Request};

const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
const TELEMETRY_ID_CPU0_LOAD_X10: u16 = 0x8005;
const TELEMETRY_ID_CPU1_LOAD_X10: u16 = 0x8006;

/// Device identity for `HelloResp`: "P4" + board 1 (CrowPanel 7").
const DEVICE_ID: u32 = 0x5034_0001;
const FW_VERSION: u32 = 0x0001_0000;

fn storage_err_to_code(e: StorageError) -> ErrorCode {
    // Same mapping as the RP2350 firmware's protocol_handler.
    match e {
        StorageError::QueueFull => ErrorCode::QueueFull,
        _ => ErrorCode::StorageFailed,
    }
}

/// The P4's settings dispatch for the shared protocol engine.
pub struct P4App;

impl AppDispatch for P4App {
    fn hello_info(&self) -> (u32, u32, u32) {
        (DEVICE_ID, FW_VERSION, SCHEMA_HASH)
    }

    fn descriptors(&self) -> &'static [SettingDescriptor] {
        all_setting_descriptors()
    }

    fn group_names(&self) -> impl Iterator<Item = (&'static str, u8)> {
        all_entity_group_names()
    }

    fn get(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
        dispatch_get(id, &get_cached_app_cache()).map(|v| v.to_bytes(buf))
    }

    fn get_default(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
        dispatch_get_default(id).map(|v| v.to_bytes(buf))
    }

    async fn set(&mut self, id: u16, bytes: &[u8]) -> Result<(), ErrorCode> {
        dispatch_apply_setting(id, bytes).await.map_err(storage_err_to_code)
    }

    async fn set_multiple(&mut self, items: [(u16, u8, [u8; 8]); 16], count: usize) -> (u8, u8, u16) {
        dispatch_set_multiple(items, count).await
    }

    async fn set_instance(&mut self, instance_idx: u8, id: u16, entity_group: u8, bytes: &[u8]) -> Result<(), ErrorCode> {
        dispatch_set_instance(entity_group, instance_idx, id, bytes).await.map_err(storage_err_to_code)
    }

    async fn sync(&mut self) -> Result<u8, ErrorCode> {
        wait_for_flash_queue_empty().await.map_err(storage_err_to_code)?;
        Ok(flash_queue_len() as u8)
    }

    async fn reset_all(&mut self) -> Result<(), ()> {
        reset_all_to_defaults().await.map_err(|_| ())
    }
}

impl FrameTransport for Out<'_> {
    async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()> {
        self.write_all(data).await;
        Ok(())
    }
}

/// Latest per-core load, ×10 (`load_monitor` updates it once a second).
pub static CPU_LOAD_X10: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

type RxPipe = Pipe<CriticalSectionRawMutex, 2048>;
static USB_RX: RxPipe = Pipe::new();

/// TCP port the protocol listens on.
pub const TCP_PORT: u16 = 5155;

unsafe extern "C" {
    fn supren_usb_cdc_init() -> i32;
    fn supren_usb_cdc_write(data: *const u8, len: u32) -> i32;
}

/// Where replies go.
enum Out<'a> {
    Usb,
    Tcp(&'a mut TcpStream),
}

impl Out<'_> {
    async fn write_all(&mut self, mut bytes: &[u8]) {
        match self {
            Out::Usb => {
                while !bytes.is_empty() {
                    // SAFETY: pointer and length describe `bytes`.
                    let n = unsafe { supren_usb_cdc_write(bytes.as_ptr(), bytes.len() as u32) };
                    if n > 0 {
                        bytes = bytes.get(n as usize..).unwrap_or(&[]);
                    } else {
                        Timer::after(Duration::from_millis(1)).await;
                    }
                }
            }
            Out::Tcp(stream) => {
                // A failed send means the client went away; its reader
                // notices and drops the connection.
                let _ = stream.write_all(bytes).await;
            }
        }
    }
}

/// Bytes from the USB host (TinyUSB task). Dropped if the pipe is full,
/// as a lossy serial link would; the host retries.
#[unsafe(no_mangle)]
extern "C" fn supren_usb_rx(data: *const u8, len: u32) {
    if data.is_null() {
        return;
    }
    // SAFETY: TinyUSB passes a valid buffer for the call's duration.
    let mut bytes = unsafe { core::slice::from_raw_parts(data, len as usize) };
    while !bytes.is_empty() {
        match USB_RX.try_write(bytes) {
            Ok(n) => bytes = bytes.get(n..).unwrap_or(&[]),
            Err(_) => return,
        }
    }
}

async fn send(out: &mut Out<'_>, msg: MessageType, seq: u8, payload: &[u8]) {
    let mut buf = [0u8; MAX_FRAME_SIZE];
    match encode_frame(Frame::new(msg as u8, seq, payload), &mut buf) {
        Ok(n) => out.write_all(buf.get(..n).unwrap_or(&[])).await,
        Err(e) => warn!("protocol: encode failed: {:?}", e),
    }
}

async fn send_telemetry(link: &mut Out<'_>, seq: u8) {
    let uptime = ((platform_idf::now_us() / 1000) as u32).to_le_bytes();
    let frames = platform_idf::board::presented_frames().to_le_bytes();
    let cpu0 = CPU_LOAD_X10[0].load(Ordering::Relaxed).to_le_bytes();
    let cpu1 = CPU_LOAD_X10[1].load(Ordering::Relaxed).to_le_bytes();
    let pairs: [(u16, &[u8]); 4] = [
        (TELEMETRY_ID_UPTIME_MS, &uptime),
        (TELEMETRY_ID_FRAME_COUNT, &frames),
        (TELEMETRY_ID_CPU0_LOAD_X10, &cpu0),
        (TELEMETRY_ID_CPU1_LOAD_X10, &cpu1),
    ];
    let mut payload = [0u8; VALUE_CHUNK_MAX_SIZE];
    let n = encode_value_chunk(&pairs, &mut payload);
    send(link, MessageType::ValueChunk, seq, payload.get(..n).unwrap_or(&[])).await;
    let n = encode_get_all_done(pairs.len() as u16, &mut payload);
    send(link, MessageType::GetAllDone, seq, payload.get(..n).unwrap_or(&[])).await;
}

async fn handle(link: &mut Out<'_>, msg_type: u8, seq: u8, payload: &[u8]) {
    let mut app = P4App;
    let mut buf = [0u8; 64];
    match decode_request(msg_type, payload) {
        Some(Request::GetSchema) => {
            let _ = stream_schema(link, app.group_names(), app.descriptors(), seq).await;
        }
        Some(Request::GetAllSettings) => {
            let descriptors = app.descriptors();
            let _ = stream_all_settings(link, descriptors, |id, b| app.get(id, b), seq).await;
        }
        Some(Request::Sync) => {
            let queue = app.sync().await.unwrap_or(u8::MAX);
            let n = encode_sync_resp(queue, &mut buf);
            send(link, MessageType::SyncResp, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Some(Request::ResetAll) => {
            let status = u8::from(app.reset_all().await.is_err());
            let n = encode_reset_all_resp(status, &mut buf);
            send(link, MessageType::ResetAllResp, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Some(
            request @ (Request::Hello
            | Request::Describe { .. }
            | Request::Get { .. }
            | Request::Read { .. }
            | Request::Set { .. }
            | Request::SetInstance { .. }
            | Request::Reset { .. }
            | Request::SetMultiple { .. }),
        ) => {
            if matches!(request, Request::Hello) {
                info!("protocol: host connected (Hello)");
            }
            let _ = handle_single_request(link, &mut app, request, seq).await;
        }
        Some(Request::GetAllInstances) => {
            let _ = send_all_instances(link, seq).await;
        }
        Some(Request::GetAllTelemetry) => send_telemetry(link, seq).await,
        Some(Request::FileList { path, path_len, start_index }) => {
            let reply = crate::files::list(crate::files::ListRequest { path, path_len, start_index }).await;
            match reply {
                Some(reply) if reply.ok => {
                    let mut buf = [0u8; MAX_FRAME_SIZE];
                    for (i, e) in reply.entries.iter().take(reply.count).enumerate() {
                        let name = core::str::from_utf8(e.name.get(..usize::from(e.name_len)).unwrap_or(&[])).unwrap_or("?");
                        let n = encode_file_entry(start_index + i as u16, e.is_dir, e.size, name, &mut buf);
                        send(link, MessageType::FileEntry, seq, buf.get(..n).unwrap_or(&[])).await;
                    }
                    let n = encode_file_list_done(reply.count as u16, reply.has_more, reply.next_start_index, &mut buf);
                    send(link, MessageType::FileListDone, seq, buf.get(..n).unwrap_or(&[])).await;
                }
                _ => {
                    // No card, no such directory, or the SD owner is busy.
                    let mut buf = [0u8; ERROR_MAX_SIZE];
                    let n = encode_error(ErrorCode::FileNotFound as u8, None, &mut buf);
                    send(link, MessageType::Error, seq, buf.get(..n).unwrap_or(&[])).await;
                }
            }
        }
        _ => {
            let mut buf = [0u8; ERROR_MAX_SIZE];
            let n = encode_error(ErrorCode::UnknownMessage as u8, None, &mut buf);
            send(link, MessageType::Error, seq, buf.get(..n).unwrap_or(&[])).await;
        }
    }
}

/// Every instance of every entity group (profiles), for the GUI's offline
/// profile view. Non-active instances are read from flash into a copy of the
/// cache; the live selection is untouched. Same stream as the RP2350's
/// `protocol_handler::send_all_instances`.
async fn send_all_instances<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
    let descriptors = all_setting_descriptors();
    let base_cache = get_cached_app_cache();

    // The distinct entity groups, in first-seen order (at most 8).
    let mut group_ids = [0u8; 8];
    let mut group_count = 0;
    for desc in descriptors {
        let known = group_ids.get(..group_count).unwrap_or_default();
        if !known.contains(&desc.entity_group)
            && let Some(slot) = group_ids.get_mut(group_count)
        {
            *slot = desc.entity_group;
            group_count += 1;
        }
    }
    let groups = group_ids.get(..group_count).unwrap_or_default();

    let total_settings: u32 = groups
        .iter()
        .map(|&g| {
            let n = descriptors.iter().filter(|d| d.entity_group == g).count() as u32;
            n.saturating_mul(entity_instance_count(g) as u32)
        })
        .fold(0u32, u32::saturating_add);

    let mut payload_buf = [0u8; VALUE_RESP_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for &group in groups {
        for idx in 0..entity_instance_count(group) {
            let mut ctx = [0u8; 4];
            let ctx_len = encode_instance_context(group, idx as u8, &mut ctx);
            send_frame(transport, MessageType::InstanceContext, seq, ctx.get(..ctx_len).unwrap_or_default(), &mut out_buf)
                .await?;

            let mut temp_cache = base_cache;
            load_instance_into_cache(group, idx, &mut temp_cache).await;

            let mut chunk = PendingChunk::new();
            for desc in descriptors.iter().filter(|d| d.entity_group == group) {
                let Some(value) = dispatch_get(desc.id, &temp_cache) else {
                    continue;
                };
                let mut val_bytes = [0u8; MAX_BYTES_LEN];
                let val_len = value.to_bytes(&mut val_bytes);
                let bytes = val_bytes.get(..val_len).unwrap_or_default();
                if desc.data_type() == DataType::Bytes {
                    if !chunk.is_empty() {
                        flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                        chunk.clear();
                    }
                    let n = encode_value_resp(desc.id, bytes, &mut payload_buf);
                    send_frame(transport, MessageType::GetResp, seq, payload_buf.get(..n).unwrap_or_default(), &mut out_buf)
                        .await?;
                    continue;
                }
                chunk.push(desc.id, bytes);
                if chunk.is_full() {
                    flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                    chunk.clear();
                }
            }
            if !chunk.is_empty() {
                flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
            }
        }
    }

    let done_n = encode_get_all_done(total_settings.min(u32::from(u16::MAX)) as u16, &mut payload_buf);
    send_frame(transport, MessageType::GetAllDone, seq, payload_buf.get(..done_n).unwrap_or_default(), &mut out_buf).await
}

/// Feed `bytes` through the decoder, answering every complete request.
async fn feed(decoder: &mut CobsDecoder, out: &mut Out<'_>, bytes: &[u8]) {
    for &byte in bytes {
        if decoder.feed(byte).is_none() {
            continue;
        }
        let frame = decode_frame(decoder.buffer_mut()).map(|f| {
            let mut payload = [0u8; MAX_FRAME_SIZE];
            let len = f.payload.len().min(payload.len());
            if let (Some(d), Some(s)) = (payload.get_mut(..len), f.payload.get(..len)) {
                d.copy_from_slice(s);
            }
            (f.msg_type, f.seq, payload, len)
        });
        decoder.clear();
        if let Ok((msg_type, seq, payload, len)) = frame {
            handle(out, msg_type, seq, payload.get(..len).unwrap_or(&[])).await;
        }
    }
}

/// Bring up the USB device and serve it forever.
pub async fn run_usb() {
    // SAFETY: plain driver call.
    if unsafe { supren_usb_cdc_init() } != 0 {
        warn!("protocol: USB device init failed");
        return;
    }
    let mut decoder = CobsDecoder::new();
    let mut buf = [0u8; 256];
    loop {
        let n = USB_RX.read(&mut buf).await;
        feed(&mut decoder, &mut Out::Usb, buf.get(..n).unwrap_or(&[])).await;
    }
}

/// Listen on TCP (the network must be up) and serve one client at a time.
pub async fn run_tcp() {
    let listener = match TcpListener::bind(TCP_PORT) {
        Ok(l) => l,
        Err(e) => {
            warn!("protocol: TCP listen failed: {:?}", e);
            return;
        }
    };
    info!("protocol: listening on TCP port {}", TCP_PORT);
    loop {
        let mut stream = listener.accept().await;
        info!("protocol: TCP client connected");
        let mut decoder = CobsDecoder::new();
        let mut buf = [0u8; 512];
        loop {
            match stream.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let mut out = Out::Tcp(&mut stream);
                    feed(&mut decoder, &mut out, buf.get(..n).unwrap_or(&[])).await;
                }
            }
        }
        info!("protocol: TCP client disconnected");
    }
}
