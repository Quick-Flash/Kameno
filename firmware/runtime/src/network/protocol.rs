/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno protocol over USB-Serial-JTAG (the board's "USB" port) and TCP (Wi-Fi), using
//! the `kameno-protocol` crate.
//! Each link has its own COBS decoder; requests are handled identically on
//! both.
//!
//! Settings requests (schema, get/set, defaults, sync, reset) go through
//! `kameno_protocol::session`,
//! with [`P4App`] dispatching to the `extend_registry!` registry in
//! `board_settings`. Handled here: `GetAllInstances`,
//! telemetry, subscriptions (events every 50 ms tick), and the
//! SD file requests (list, delete, mkdir, rename, chunked upload), and
//! `StartGame` with a `/ROMS` file name. Requests for Supren's radio (calibration,
//! mass storage) answer
//! `Error(UnknownMessage)`.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_time::{Duration, Timer};
use log::{info, warn};
use platform::net::{TcpListener, TcpStream};
use kameno_protocol::SettingDescriptor;
use kameno_protocol::codec::{
    ERROR_MAX_SIZE, VALUE_CHUNK_MAX_SIZE, VALUE_RESP_MAX_SIZE, decode_request, encode_error, encode_file_entry,
    encode_file_list_done, encode_get_all_done, encode_instance_context, encode_reset_all_resp, encode_sync_resp,
    encode_value_chunk, encode_value_resp,
};
use kameno_protocol::entity::{DataType, MAX_BYTES_LEN};
use kameno_protocol::session::{
    AppDispatch, FrameTransport, MAX_SUBS, PendingChunk, Subs, flush_value_chunk, handle_single_request, send_frame,
    stream_all_settings, stream_schema,
};
use kameno_protocol::codec::{encode_file_status_resp, encode_list_subs_resp, encode_sub_resp};
use embassy_futures::select::{Either, select};

use crate::board_settings::{
    SCHEMA_HASH, all_entity_group_names, all_setting_descriptors, dispatch_apply_setting, dispatch_get,
    dispatch_get_default, dispatch_set_instance, dispatch_set_multiple, entity_instance_count,
    load_instance_into_cache, reset_all_to_defaults,
};
use crate::settings::storage::{StorageError, flash_queue_len, get_cached_app_cache, wait_for_flash_queue_empty};
use kameno_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, decode_frame, encode_frame};
use kameno_protocol::messages::{ErrorCode, MessageType, Request};

const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
const TELEMETRY_ID_CPU0_LOAD_X10: u16 = 0x8005;
const TELEMETRY_ID_CPU1_LOAD_X10: u16 = 0x8006;
/// P4 only: GBA frames emulated, and emulation time per frame (µs).
const TELEMETRY_ID_GBA_FRAMES: u16 = 0x8010;
const TELEMETRY_ID_GBA_US_AVG: u16 = 0x8011;
const TELEMETRY_ID_GBA_US_MAX: u16 = 0x8012;
/// PICO-8 frames run, and the average and worst time of one (us).
const TELEMETRY_ID_PICO8_FRAMES: u16 = 0x8013;
const TELEMETRY_ID_PICO8_US_AVG: u16 = 0x8014;
const TELEMETRY_ID_PICO8_US_MAX: u16 = 0x8015;

/// Device identity for `HelloResp`: "P4" + board 1 (CrowPanel 7").
const DEVICE_ID: u32 = 0x5034_0001;
/// The CI build number (`KAMENO_BUILD`, commits on main), which the
/// companion compares with the newest published build; 0 for local builds.
const FW_VERSION: u32 = build_number(option_env!("KAMENO_BUILD"));

const fn build_number(text: Option<&str>) -> u32 {
    let Some(text) = text else { return 0 };
    let bytes = text.as_bytes();
    let mut n = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        let d = bytes[i];
        assert!(d.is_ascii_digit(), "KAMENO_BUILD must be a number");
        n = n * 10 + (d - b'0') as u32;
        i += 1;
    }
    n
}

fn storage_err_to_code(e: StorageError) -> ErrorCode {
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

/// TCP port the protocol listens on.
pub const TCP_PORT: u16 = 5155;

use platform::usb::cdc_init;

/// Where replies go.
enum Out<'a> {
    Usb,
    UsbHs,
    Tcp(&'a mut TcpStream),
}

impl Out<'_> {
    async fn write_all(&mut self, bytes: &[u8]) {
        match self {
            Out::Usb => platform::usb::write_all(bytes).await,
            Out::UsbHs => platform::usb_hs::write_all(bytes).await,
            Out::Tcp(stream) => {
                // A failed send means the client went away; its reader
                // notices and drops the connection.
                let _ = stream.write_all(bytes).await;
            }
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

async fn send_task_stats(link: &mut Out<'_>, seq: u8) {
    use kameno_protocol::codec::{TASK_STAT_FRAME_MAX_SIZE, encode_task_stat_frame};

    let snapshot = crate::diagnostics::task_stats::snapshot();
    let mut payload = [0; TASK_STAT_FRAME_MAX_SIZE];
    let mut count = 0;
    for (index, task) in snapshot.iter().enumerate().filter_map(|(index, task)| Some((index, task.as_ref()?))) {
        // P4 tasks do not register deadlines. The wire format uses zero for
        // untracked deadline counters, and tick values are in microseconds.
        let n = encode_task_stat_frame(
            index as u8, task.core, task.cpu_x10, task.run_count, 0, 0, task.max_poll_us,
            task.name, &mut payload,
        );
        send(link, MessageType::TaskStatFrame, seq, &payload[..n]).await;
        count += 1;
    }
    let n = encode_get_all_done(count, &mut payload);
    send(link, MessageType::GetAllDone, seq, &payload[..n]).await;
}

async fn send_telemetry(link: &mut Out<'_>, seq: u8) {
    let uptime = ((platform::now_us() / 1000) as u32).to_le_bytes();
    let frames = platform::board::presented_frames().to_le_bytes();
    let cpu0 = CPU_LOAD_X10[0].load(Ordering::Relaxed).to_le_bytes();
    let cpu1 = CPU_LOAD_X10[1].load(Ordering::Relaxed).to_le_bytes();
    let gba_frames = crate::games::gba::FRAMES.load(Ordering::Relaxed).to_le_bytes();
    let gba_avg = crate::games::gba::EMULATION_US_AVG.load(Ordering::Relaxed).to_le_bytes();
    let gba_max = crate::games::gba::EMULATION_US_MAX.load(Ordering::Relaxed).to_le_bytes();
    let pico8_frames = crate::games::pico8::FRAMES.load(Ordering::Relaxed).to_le_bytes();
    let pico8_avg = crate::games::pico8::FRAME_US_AVG.load(Ordering::Relaxed).to_le_bytes();
    let pico8_max = crate::games::pico8::FRAME_US_MAX.load(Ordering::Relaxed).to_le_bytes();
    let pairs: [(u16, &[u8]); 10] = [
        (TELEMETRY_ID_UPTIME_MS, &uptime),
        (TELEMETRY_ID_FRAME_COUNT, &frames),
        (TELEMETRY_ID_CPU0_LOAD_X10, &cpu0),
        (TELEMETRY_ID_CPU1_LOAD_X10, &cpu1),
        (TELEMETRY_ID_GBA_FRAMES, &gba_frames),
        (TELEMETRY_ID_GBA_US_AVG, &gba_avg),
        (TELEMETRY_ID_GBA_US_MAX, &gba_max),
        (TELEMETRY_ID_PICO8_FRAMES, &pico8_frames),
        (TELEMETRY_ID_PICO8_US_AVG, &pico8_avg),
        (TELEMETRY_ID_PICO8_US_MAX, &pico8_max),
    ];
    let mut payload = [0u8; VALUE_CHUNK_MAX_SIZE];
    let n = encode_value_chunk(&pairs, &mut payload);
    send(link, MessageType::ValueChunk, seq, payload.get(..n).unwrap_or(&[])).await;
    let n = encode_get_all_done(pairs.len() as u16, &mut payload);
    send(link, MessageType::GetAllDone, seq, payload.get(..n).unwrap_or(&[])).await;
}

/// An upload arriving in `FileUploadReq` chunks. It holds the SD owner, so
/// [`UPLOAD_IDLE`] without a chunk abandons it.
struct PendingUpload {
    file: crate::storage::files::Upload,
    name: [u8; crate::storage::files::UPLOAD_NAME_MAX],
    name_len: usize,
    total: u32,
    next: u32,
    last_chunk_us: u64,
}

const UPLOAD_IDLE: Duration = Duration::from_secs(5);

/// A file name the SD side accepts: letters, digits, `.-_ `, a supported
/// extension, and no leading dot or space.
fn upload_name(name: &[u8]) -> Option<(&str, crate::storage::files::Kind)> {
    let safe = name.iter().all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b' '));
    let leading = name.first().is_some_and(|&b| b == b'.' || b == b' ');
    if !safe || leading || name.len() > crate::storage::files::UPLOAD_NAME_MAX {
        return None;
    }
    Some((core::str::from_utf8(name).ok()?, crate::storage::files::Kind::of(name)?))
}

async fn receive_upload(state: &mut Option<PendingUpload>, payload: &[u8]) -> Result<(), ErrorCode> {
    use kameno_protocol::body::{FileUploadBody, decode_body};
    let body: FileUploadBody = decode_body(payload).ok_or(ErrorCode::OutOfRange)?;
    if body.offset == 0 {
        if let Some(old) = state.take() {
            old.file.abort().await;
        }
        let (name, kind) = upload_name(body.name).ok_or(ErrorCode::FileNotFound)?;
        if body.total == 0 || body.total as usize > crate::network::upload::size_limit(Some(kind)) {
            return Err(ErrorCode::OutOfRange);
        }
        let file = crate::storage::files::upload(crate::storage::files::Folder::TOP, name).await.ok_or(ErrorCode::FileBusy)?;
        let mut stored = [0; crate::storage::files::UPLOAD_NAME_MAX];
        stored.get_mut(..body.name.len()).ok_or(ErrorCode::PathTooLong)?.copy_from_slice(body.name);
        info!("protocol: receiving {} ({} bytes)", name, body.total);
        *state = Some(PendingUpload {
            file,
            name: stored,
            name_len: body.name.len(),
            total: body.total,
            next: 0,
            last_chunk_us: 0,
        });
    }
    let Some(pending) = state.as_mut() else { return Err(ErrorCode::OffsetMismatch) };
    let end = body.offset.checked_add(body.data.len() as u32);
    let same_file = pending.name.get(..pending.name_len) == Some(body.name) && pending.total == body.total;
    if !same_file || body.offset != pending.next || end.is_none_or(|end| end > pending.total) {
        if let Some(old) = state.take() {
            old.file.abort().await;
        }
        return Err(ErrorCode::OffsetMismatch);
    }
    pending.file.write(body.data).await;
    pending.next += body.data.len() as u32;
    pending.last_chunk_us = platform::now_us();
    if pending.next < pending.total {
        return Ok(());
    }
    let Some(done) = state.take() else { return Ok(()) };
    if done.file.finish().await { Ok(()) } else { Err(ErrorCode::StorageFailed) }
}

/// The rest of a USB upload that was opened with no data: the file's bytes
/// as they are. Frames of 256 bytes would take an hour for a CD image.
async fn receive_bare(high_speed: bool, state: &mut Option<PendingUpload>) -> Result<(), ErrorCode> {
    let Some(mut pending) = state.take() else { return Err(ErrorCode::OffsetMismatch) };
    while pending.next < pending.total {
        let spare = pending.file.spare();
        let want = spare.len().min((pending.total - pending.next) as usize);
        let dst = spare.get_mut(..want).unwrap_or(&mut []);
        let read = async {
            if high_speed {
                platform::usb_hs::read_bulk(dst).await
            } else {
                platform::usb::read_bulk(dst).await
            }
        };
        let Ok(n) = embassy_time::with_timeout(UPLOAD_IDLE, read).await else {
            warn!("protocol: upload abandoned after {} of {} bytes", pending.next, pending.total);
            pending.file.abort().await;
            return Err(ErrorCode::OffsetMismatch);
        };
        pending.file.commit(n).await;
        pending.next += n as u32;
    }
    if pending.file.finish().await { Ok(()) } else { Err(ErrorCode::StorageFailed) }
}

/// Start the `/ROMS` file whose long name is `name`, or show the photo or
/// video at that path in `/PHOTOS`.
async fn start_rom(name: &[u8]) -> Result<(), ()> {
    if matches!(crate::storage::files::Kind::of(name), Some(crate::storage::files::Kind::Photo | crate::storage::files::Kind::Video)) {
        return if crate::media::photo::show(core::str::from_utf8(name).map_err(|_| ())?).await { Ok(()) } else { Err(()) };
    }
    let mut request = crate::storage::files::ListRequest { path: [0; kameno_protocol::file_ops::FILE_PATH_MAX_LEN], path_len: 4, start_index: 0 };
    request.path.get_mut(..4).ok_or(())?.copy_from_slice(b"ROMS");
    loop {
        let reply = crate::storage::files::list(crate::storage::files::ListRequest { ..request }).await.filter(|reply| reply.ok).ok_or(())?;
        let found = reply.entries.iter().take(reply.count).find(|entry| entry.name.get(..usize::from(entry.name_len)) == Some(name));
        if let Some(entry) = found {
            return if crate::storage::files::start_rom(entry).await { Ok(()) } else { Err(()) };
        }
        if !reply.has_more {
            return Err(());
        }
        request.start_index = reply.next_start_index;
    }
}

/// Abandon an upload whose sender went quiet, releasing the SD card.
async fn expire_upload(state: &mut Option<PendingUpload>) {
    let idle = state
        .as_ref()
        .is_some_and(|p| platform::now_us().wrapping_sub(p.last_chunk_us) > UPLOAD_IDLE.as_micros());
    if idle && let Some(old) = state.take() {
        warn!("protocol: upload abandoned after {} of {} bytes", old.next, old.total);
        old.file.abort().await;
    }
}

async fn handle(link: &mut Out<'_>, session: &mut Session, msg_type: u8, seq: u8, payload: &[u8]) {
    if msg_type == MessageType::FileUploadReq as u8 {
        let result = receive_upload(&mut session.upload, payload).await;
        let opened = result.is_ok();
        file_status(link, MessageType::FileUploadResp, seq, result).await;
        // The host waits for that answer before it sends bare bytes.
        if opened && matches!(link, Out::Usb | Out::UsbHs) && session.upload.as_ref().is_some_and(|p| p.next == 0) {
            let result = receive_bare(matches!(link, Out::UsbHs), &mut session.upload).await;
            file_status(link, MessageType::FileUploadResp, seq, result).await;
        }
        return;
    }
    if msg_type == MessageType::FileReadReq as u8 {
        send_file_read(link, seq, payload).await;
        return;
    }
    let subs = &mut session.subs;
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
        Some(Request::GetTaskStats) => send_task_stats(link, seq).await,
        Some(Request::Subscribe { id, rate_hz }) => {
            let status = if !app.can_subscribe(id) {
                if app.descriptors().iter().any(|d| d.id == id) { ErrorCode::NotSubscribable as u8 } else { ErrorCode::InvalidEntity as u8 }
            } else if subs.add(id, rate_hz) {
                0
            } else {
                1
            };
            let n = encode_sub_resp(id, status, &mut buf);
            send(link, MessageType::SubResp, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Some(Request::Unsubscribe { id }) => subs.remove(id),
        Some(Request::ListSubscriptions) => {
            let mut pairs = [(0u16, 0u16); MAX_SUBS];
            let mut count = 0;
            for (dst, sub) in pairs.iter_mut().zip(subs.entries_mut().iter().flatten()) {
                *dst = (sub.id, sub.rate_hz);
                count += 1;
            }
            let mut out = [0u8; MAX_FRAME_SIZE];
            let n = encode_list_subs_resp(pairs.get(..count).unwrap_or(&[]), &mut out);
            send(link, MessageType::ListSubsResp, seq, out.get(..n).unwrap_or(&[])).await;
        }
        Some(Request::FileDelete { path, path_len }) => {
            let r = crate::storage::files::op(crate::storage::files::FileOp::Delete(crate::storage::files::Path { bytes: path, len: path_len })).await;
            file_status(link, MessageType::FileDeleteResp, seq, r).await;
        }
        Some(Request::FileMkdir { path, path_len }) => {
            let r = crate::storage::files::op(crate::storage::files::FileOp::Mkdir(crate::storage::files::Path { bytes: path, len: path_len })).await;
            file_status(link, MessageType::FileMkdirResp, seq, r).await;
        }
        Some(Request::FileRename { old_path, old_path_len, new_path, new_path_len }) => {
            let from = crate::storage::files::Path { bytes: old_path, len: old_path_len };
            let to = crate::storage::files::Path { bytes: new_path, len: new_path_len };
            let r = crate::storage::files::op(crate::storage::files::FileOp::Rename(from, to)).await;
            file_status(link, MessageType::FileRenameResp, seq, r).await;
        }
        Some(Request::StartGame { arg, arg_len, .. }) => {
            // The frame's games are ROM files: `arg` names one in /ROMS.
            let status = match start_rom(arg.get(..arg_len).unwrap_or(&[])).await {
                Ok(()) => 0,
                Err(()) => 1,
            };
            let n = encode_file_status_resp(status, &mut buf);
            send(link, MessageType::StartGameResp, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Some(Request::FileList { path, path_len, start_index }) => {
            let reply = crate::storage::files::list(crate::storage::files::ListRequest { path, path_len, start_index }).await;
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
/// cache; the live selection is untouched.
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

/// Answer a file change: a status of 0, or an `Error` frame.
async fn file_status(link: &mut Out<'_>, msg_type: MessageType, seq: u8, result: Result<(), ErrorCode>) {
    let mut buf = [0u8; ERROR_MAX_SIZE];
    match result {
        Ok(()) => {
            let n = encode_file_status_resp(0, &mut buf);
            send(link, msg_type, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Err(code) => {
            let n = encode_error(code as u8, None, &mut buf);
            send(link, MessageType::Error, seq, buf.get(..n).unwrap_or(&[])).await;
        }
    }
}

async fn send_file_read(link: &mut Out<'_>, seq: u8, payload: &[u8]) {
    use kameno_protocol::body::{FileReadBody, FileReadRespBody, decode_body, encode_body};
    use kameno_protocol::file_ops::FILE_PATH_MAX_LEN;
    let reply = match decode_body::<FileReadBody>(payload) {
        Some(body) if body.path.len() <= FILE_PATH_MAX_LEN => {
            let mut path = crate::storage::files::Path { bytes: [0; FILE_PATH_MAX_LEN], len: body.path.len() };
            path.bytes.get_mut(..body.path.len()).unwrap_or(&mut []).copy_from_slice(body.path);
            crate::storage::files::read(path, body.offset).await.map(|reply| (reply, body.offset, usize::from(body.len)))
        }
        Some(_) => Err(ErrorCode::PathTooLong),
        None => Err(ErrorCode::OutOfRange),
    };
    match reply {
        Ok((reply, offset, len)) => {
            let data = reply.data.get(..reply.len.min(len)).unwrap_or(&[]);
            let mut buf = [0u8; MAX_FRAME_SIZE];
            let n = encode_body(&FileReadRespBody { total: reply.total, offset, data }, &mut buf).unwrap_or(0);
            send(link, MessageType::FileReadResp, seq, buf.get(..n).unwrap_or(&[])).await;
        }
        Err(code) => file_status(link, MessageType::FileReadResp, seq, Err(code)).await,
    }
}

/// Per-link protocol state.
struct Session {
    subs: Subs,
    upload: Option<PendingUpload>,
}

impl Session {
    fn new() -> Self {
        Self { subs: Subs::new(), upload: None }
    }

    /// Periodic work between requests.
    async fn tick(&mut self, link: &mut Out<'_>) {
        expire_upload(&mut self.upload).await;
        send_events(link, &mut self.subs).await;
    }

    /// Drop link state when the client goes away.
    async fn close(&mut self) {
        if let Some(old) = self.upload.take() {
            old.file.abort().await;
        }
    }
}

/// Send due subscription events (values that changed or whose rate is up).
async fn send_events(link: &mut Out<'_>, subs: &mut Subs) {
    if subs.count() == 0 {
        return;
    }
    let app = P4App;
    let now_ms = platform::now_us() / 1000;
    let _ = subs.send_events(link, now_ms, |id, buf| app.get_compact(id, buf)).await;
}

/// How often subscriptions are checked.
const EVENT_TICK: Duration = Duration::from_millis(50);

/// Feed `bytes` through the decoder, answering every complete request.
async fn feed(decoder: &mut CobsDecoder, out: &mut Out<'_>, session: &mut Session, bytes: &[u8]) {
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
            handle(out, session, msg_type, seq, payload.get(..len).unwrap_or(&[])).await;
        }
    }
}

/// Bring up the USB device and serve it forever.
pub async fn run_usb() {
    if cdc_init() != 0 {
        warn!("protocol: USB device init failed");
        return;
    }
    let mut decoder = CobsDecoder::new();
    let mut session = Session::new();
    let mut buf = [0u8; 256];
    loop {
        match select(platform::usb::read(&mut buf), Timer::after(EVENT_TICK)).await {
            Either::First(n) => feed(&mut decoder, &mut Out::Usb, &mut session, buf.get(..n).unwrap_or(&[])).await,
            Either::Second(()) => session.tick(&mut Out::Usb).await,
        }
    }
}

/// Serve the protocol over the high-speed USB-A CDC-ACM device port.
pub async fn run_usb_hs() {
    let mut decoder = CobsDecoder::new();
    let mut session = Session::new();
    let mut buf = [0u8; 512];
    loop {
        match select(platform::usb_hs::read(&mut buf), Timer::after(EVENT_TICK)).await {
            Either::First(n) => feed(&mut decoder, &mut Out::UsbHs, &mut session, buf.get(..n).unwrap_or(&[])).await,
            Either::Second(()) => session.tick(&mut Out::UsbHs).await,
        }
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
        let mut session = Session::new();
        let mut buf = [0u8; 512];
        loop {
            match select(stream.read(&mut buf), Timer::after(EVENT_TICK)).await {
                Either::First(Ok(0) | Err(_)) => break,
                Either::First(Ok(n)) => {
                    let mut out = Out::Tcp(&mut stream);
                    feed(&mut decoder, &mut out, &mut session, buf.get(..n).unwrap_or(&[])).await;
                }
                Either::Second(()) => session.tick(&mut Out::Tcp(&mut stream)).await,
            }
        }
        session.close().await;
        info!("protocol: TCP client disconnected");
    }
}
