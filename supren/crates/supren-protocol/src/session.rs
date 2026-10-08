/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Generic protocol session utilities.
//!
//! This module is transport-agnostic — it depends only on `FrameTransport`,
//! a single-method trait that any byte stream (USB CDC ACM, UART, BLE, …) can
//! implement.  All protocol logic (schema streaming, setting dumps, subscription
//! management) lives here so that porting to a new MCU requires only an impl of
//! `FrameTransport` plus application-specific dispatch.

use heapless::Vec as HVec;

use crate::{
    codec::{
        ENTITY_INFO_MAX_SIZE, ERROR_MAX_SIZE, EVENT_MAX_SIZE, VALUE_CHUNK_MAX_SIZE,
        encode_entity_info, encode_error, encode_event, encode_get_all_done, encode_group_info,
        encode_hello_resp, encode_set_multiple_resp, encode_set_resp, encode_value_chunk,
        encode_value_resp,
    },
    entity::{DataType, MAX_BYTES_LEN, SettingDescriptor},
    frame::{Frame, MAX_FRAME_SIZE, encode_frame},
    messages::{ErrorCode, MessageType, Request},
};
use supren_no_panic::{no_panic, panic_unproven};

// ── Transport abstraction ─────────────────────────────────────────────────────

/// Any byte-stream transport that can send raw bytes.
///
/// Implement this for your hardware transport (USB CDC ACM, UART, etc.).
/// The `send_frame` helper is then available for free.
#[allow(async_fn_in_trait)]
pub trait FrameTransport {
    async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()>;
}

/// Encode and transmit a single COBS-framed protocol message.
///
/// `out_buf` must be at least `MAX_FRAME_SIZE` bytes; callers typically keep one
/// on the stack and reuse it across calls to avoid repeated stack allocation.
#[panic_unproven(reason = "async state machine; awaits transport or storage outside this crate")]
pub async fn send_frame<T: FrameTransport>(
    transport: &mut T,
    msg_type: MessageType,
    seq: u8,
    payload: &[u8],
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let n = encode_frame(Frame::new(msg_type as u8, seq, payload), out_buf).map_err(|_| ())?;
    transport.write_bytes(&out_buf[..n]).await
}

// ── Subscription management ───────────────────────────────────────────────────

/// Maximum number of concurrent subscriptions.
pub const MAX_SUBS: usize = 16;

/// One active subscription slot.
#[derive(Copy, Clone)]
pub struct Sub {
    pub id: u16,
    pub rate_hz: u16,
    last_value: [u8; 8],
    last_len: usize,
    /// Timestamp of the last sent event, in milliseconds (wall-clock monotonic).
    last_event_ms: u64,
    pending_initial: bool,
}

/// Active subscription set.
pub struct Subs {
    entries: [Option<Sub>; MAX_SUBS],
}

impl Subs {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_SUBS],
        }
    }

    /// Subscribe `id` at `rate_hz`.  Re-arming an existing sub resets rate and
    /// schedules an immediate initial event.  Returns `false` if the table is full.
    #[no_panic]
    pub fn add(&mut self, id: u16, rate_hz: u16) -> bool {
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
                last_event_ms: 0,
                pending_initial: true,
            });
            true
        } else {
            false
        }
    }

    #[no_panic]
    pub fn remove(&mut self, id: u16) {
        if let Some(slot) = self
            .entries
            .iter_mut()
            .find(|s| s.is_some_and(|e| e.id == id))
        {
            *slot = None;
        }
    }

    #[no_panic]
    pub fn count(&self) -> usize {
        self.entries.iter().filter(|s| s.is_some()).count()
    }

    #[no_panic]
    pub fn entries_mut(&mut self) -> &mut [Option<Sub>; MAX_SUBS] {
        &mut self.entries
    }

    /// Check all subscriptions for value changes or elapsed rate intervals and
    /// send `Event` frames for any that are due.
    ///
    /// * `now_ms`  — current monotonic time in milliseconds (from any source).
    /// * `get`     — called as `get(id, buf)`: fills `buf[0..8]` with the
    ///               current value and returns `Some(len)`, or `None` to skip.
    #[panic_unproven(
        reason = "async state machine; awaits transport or storage outside this crate"
    )]
    pub async fn send_events<T: FrameTransport>(
        &mut self,
        transport: &mut T,
        now_ms: u64,
        mut get: impl FnMut(u16, &mut [u8; 8]) -> Option<usize>,
    ) -> Result<(), ()> {
        if self.count() == 0 {
            return Ok(());
        }
        let mut payload_buf = [0u8; EVENT_MAX_SIZE];
        let mut out_buf = [0u8; MAX_FRAME_SIZE];

        for slot in self.entries.iter_mut() {
            let Some(sub) = slot else { continue };

            if sub.rate_hz > 0 {
                let min_interval_ms = 1000u64 / sub.rate_hz as u64;
                if now_ms.saturating_sub(sub.last_event_ms) < min_interval_ms {
                    continue;
                }
            }

            let mut new_bytes = [0u8; 8];
            let Some(new_len) = get(sub.id, &mut new_bytes) else {
                continue;
            };
            let new_len = new_len.min(8);

            let changed =
                new_len != sub.last_len || new_bytes[..new_len] != sub.last_value[..sub.last_len];
            if sub.pending_initial || changed {
                sub.last_value = new_bytes;
                sub.last_len = new_len;
                sub.last_event_ms = now_ms;
                sub.pending_initial = false;
                let n = encode_event(sub.id, &new_bytes[..new_len], &mut payload_buf);
                send_frame(
                    transport,
                    MessageType::Event,
                    0,
                    &payload_buf[..n],
                    &mut out_buf,
                )
                .await?;
            }
        }
        Ok(())
    }
}

// ── Schema streaming ──────────────────────────────────────────────────────────

/// Send `GroupInfo*` + `EntityInfo*` + `SchemaDone` to the host.
#[panic_unproven(reason = "async state machine; awaits transport or storage outside this crate")]
pub async fn stream_schema<T: FrameTransport>(
    transport: &mut T,
    group_names: impl Iterator<Item = (&'static str, u8)>,
    descriptors: &[SettingDescriptor],
    seq: u8,
) -> Result<(), ()> {
    let mut payload_buf = [0u8; ENTITY_INFO_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for (name, entity_group) in group_names {
        let n = encode_group_info(entity_group, name, &mut payload_buf);
        send_frame(
            transport,
            MessageType::GroupInfo,
            seq,
            &payload_buf[..n],
            &mut out_buf,
        )
        .await?;
    }
    for desc in descriptors {
        let n = encode_entity_info(desc, &mut payload_buf);
        send_frame(
            transport,
            MessageType::EntityInfo,
            seq,
            &payload_buf[..n],
            &mut out_buf,
        )
        .await?;
    }
    send_frame(transport, MessageType::SchemaDone, seq, &[], &mut out_buf).await
}

// ── Settings streaming ────────────────────────────────────────────────────────

/// Send `ValueChunk*` + `GetAllDone` for every setting in `descriptors`.
///
/// `get(id, buf)` — fills `buf[..MAX_BYTES_LEN]` with the current value and
/// returns `Some(len)`, or `None` to skip that setting.  Bytes-typed settings
/// are sent individually as `GetResp` frames (allowing full-length values);
/// all other types are batched into `ValueChunk` frames.
#[panic_unproven(reason = "async state machine; awaits transport or storage outside this crate")]
pub async fn stream_all_settings<T: FrameTransport>(
    transport: &mut T,
    descriptors: &[SettingDescriptor],
    mut get: impl FnMut(u16, &mut [u8; MAX_BYTES_LEN]) -> Option<usize>,
    seq: u8,
) -> Result<(), ()> {
    let total = descriptors.len() as u16;
    let mut chunk: HVec<(u16, HVec<u8, 8>), 16> = HVec::new();
    let mut payload_buf = [0u8; ENTITY_INFO_MAX_SIZE]; // large enough for encode_value_resp too
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for desc in descriptors {
        let mut val_buf = [0u8; MAX_BYTES_LEN];
        let Some(val_len) = get(desc.id, &mut val_buf) else {
            continue;
        };

        if desc.data_type() == DataType::Bytes {
            // Bytes values may exceed 8 bytes; send individually in full.
            if !chunk.is_empty() {
                flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                chunk.clear();
            }
            let n = encode_value_resp(desc.id, &val_buf[..val_len], &mut payload_buf);
            send_frame(
                transport,
                MessageType::GetResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        } else {
            let mut hv: HVec<u8, 8> = HVec::new();
            let _ = hv.extend_from_slice(&val_buf[..val_len.min(8)]);
            let _ = chunk.push((desc.id, hv));
            if chunk.is_full() {
                flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                chunk.clear();
            }
        }
    }

    if !chunk.is_empty() {
        flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
    }

    let done_n = encode_get_all_done(total, &mut payload_buf);
    send_frame(
        transport,
        MessageType::GetAllDone,
        seq,
        &payload_buf[..done_n],
        &mut out_buf,
    )
    .await
}

/// Encode and send a `ValueChunk` frame for the given buffered (id, value) pairs.
///
/// `out_buf` is caller-supplied to avoid repeated stack allocation in loops.
#[panic_unproven(reason = "async state machine; awaits transport or storage outside this crate")]
pub async fn flush_value_chunk<T: FrameTransport>(
    transport: &mut T,
    chunk: &HVec<(u16, HVec<u8, 8>), 16>,
    seq: u8,
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let pairs: HVec<(u16, &[u8]), 16> = chunk.iter().map(|(id, v)| (*id, v.as_slice())).collect();
    let mut payload_buf = [0u8; VALUE_CHUNK_MAX_SIZE];
    let n = encode_value_chunk(pairs.as_slice(), &mut payload_buf);
    send_frame(
        transport,
        MessageType::ValueChunk,
        seq,
        &payload_buf[..n],
        out_buf,
    )
    .await
}

// ── Application dispatch trait ────────────────────────────────────────────────

/// Application-side interface for the protocol engine.
///
/// Implement this for your firmware to provide the protocol engine with
/// device-specific data.  The engine handles all encoding, validation, and
/// routing; the impl provides values and applies writes.
#[allow(async_fn_in_trait)]
pub trait AppDispatch {
    /// `(device_id, fw_version, schema_hash)` for the `Hello` response.
    fn hello_info(&self) -> (u32, u32, u32);
    /// All setting descriptors (must be `'static` on embedded targets).
    fn descriptors(&self) -> &'static [SettingDescriptor];
    /// Iterator over `(name, entity_group)` pairs for the schema stream.
    fn group_names(&self) -> impl Iterator<Item = (&'static str, u8)>;
    /// Read the current value of setting `id` into `buf`; returns `Some(len)`.
    fn get(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize>;
    /// Read the factory-default value of `id` into `buf`; returns `Some(len)`.
    fn get_default(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize>;
    /// Write `bytes` to setting `id`.  Called after descriptor validation.
    async fn set(&mut self, id: u16, bytes: &[u8]) -> Result<(), ErrorCode>;
    /// Batch-write up to `count` items.  Returns `(success, failed, failed_mask)`.
    async fn set_multiple(
        &mut self,
        items: [(u16, u8, [u8; 8]); 16],
        count: usize,
    ) -> (u8, u8, u16);
    /// Write `bytes` to setting `id` in a specific entity instance.
    /// `entity_group` is provided so the impl can validate which groups support instances.
    /// Default: returns `InvalidEntity` (instance writes not supported).
    #[panic_unproven(
        reason = "async state machine; awaits transport or storage outside this crate"
    )]
    async fn set_instance(
        &mut self,
        instance_idx: u8,
        id: u16,
        entity_group: u8,
        bytes: &[u8],
    ) -> Result<(), ErrorCode> {
        let _ = (instance_idx, id, entity_group, bytes);
        Err(ErrorCode::InvalidEntity)
    }
    /// Whether `id` supports value-change subscriptions.
    /// Default: true for any known non-bytes setting.
    #[no_panic]
    fn can_subscribe(&self, id: u16) -> bool {
        self.descriptors()
            .iter()
            .find(|d| d.id == id)
            .is_some_and(|d| d.data_type() != DataType::Bytes)
    }
    /// Flush pending writes and return current queue depth.
    async fn sync(&mut self) -> Result<u8, ErrorCode>;
    /// Reset all settings to factory defaults.
    async fn reset_all(&mut self) -> Result<(), ()>;
    /// Like `get` but limited to 8 bytes — suitable for subscription event polling.
    /// Default: calls `get` with a full-size buffer and truncates.
    #[no_panic]
    fn get_compact(&self, id: u16, buf: &mut [u8; 8]) -> Option<usize> {
        let mut big = [0u8; MAX_BYTES_LEN];
        let len = self.get(id, &mut big)?;
        let n = len.min(8);
        buf[..n].copy_from_slice(&big[..n]);
        Some(n)
    }
}

// ── Write validation helpers ──────────────────────────────────────────────────

/// Find a descriptor and verify it is writable (exists + not read-only).
#[no_panic]
fn find_writable(
    descriptors: &'static [SettingDescriptor],
    id: u16,
) -> Result<&'static SettingDescriptor, ErrorCode> {
    let desc = descriptors
        .iter()
        .find(|d| d.id == id)
        .ok_or(ErrorCode::InvalidEntity)?;
    if desc.is_readonly() {
        return Err(ErrorCode::ReadOnly);
    }
    Ok(desc)
}

/// Find a descriptor, verify it is writable, and validate the provided bytes.
#[no_panic]
fn validate_write(
    descriptors: &'static [SettingDescriptor],
    id: u16,
    bytes: &[u8],
) -> Result<&'static SettingDescriptor, ErrorCode> {
    let desc = find_writable(descriptors, id)?;
    if desc.validate_bytes(bytes).is_err() {
        return Err(ErrorCode::OutOfRange);
    }
    Ok(desc)
}

// ── Single-request handler ────────────────────────────────────────────────────

/// Handle one request that produces a single response frame.
///
/// Covers: `Hello`, `Describe`, `Get`, `Read`, `Set`, `SetInstance`, `Reset`,
/// `SetMultiple`.  Multi-frame responses (`GetSchema`, `GetAllSettings`, etc.)
/// and session-management requests (`Subscribe`, `Sync`, `ResetAll`) are
/// handled by the caller before reaching this function.
// NOTE: tried `#[inline(never)]` here to separate this from
// dispatch_request's frame (same pattern that worked ~130 times elsewhere
// this session) — measured the opposite of the intended effect: extracting
// async handlers out of dispatch_request grew its reported frame rather
// than shrinking it (13888 -> 16640 bytes), unlike every synchronous
// game-logic function this technique was tried on. Left inlined
// deliberately; see docs/stack-budget.md's note on this.
#[panic_unproven(reason = "async state machine; awaits transport or storage outside this crate")]
pub async fn handle_single_request<T: FrameTransport, A: AppDispatch>(
    transport: &mut T,
    app: &mut A,
    request: Request,
    seq: u8,
) -> Result<(), ()> {
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    macro_rules! err {
        ($code:expr, $id:expr) => {{
            let mut eb = [0u8; ERROR_MAX_SIZE];
            let n = encode_error($code as u8, $id, &mut eb);
            return send_frame(transport, MessageType::Error, seq, &eb[..n], &mut out_buf).await;
        }};
    }

    match request {
        Request::Hello => {
            let (device_id, fw_version, schema_hash) = app.hello_info();
            let mut payload = [0u8; 12];
            let n = encode_hello_resp(device_id, fw_version, schema_hash, &mut payload);
            send_frame(
                transport,
                MessageType::HelloResp,
                seq,
                &payload[..n],
                &mut out_buf,
            )
            .await
        }

        Request::Describe { id } => {
            let Some(desc) = app.descriptors().iter().find(|d| d.id == id) else {
                err!(ErrorCode::InvalidEntity, Some(id));
            };
            let mut payload_buf = [0u8; ENTITY_INFO_MAX_SIZE];
            let n = encode_entity_info(desc, &mut payload_buf);
            send_frame(
                transport,
                MessageType::DescribeResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await
        }

        Request::Get { id } => {
            let mut val_buf = [0u8; MAX_BYTES_LEN];
            let Some(val_len) = app.get(id, &mut val_buf) else {
                err!(ErrorCode::InvalidEntity, Some(id));
            };
            let mut payload_buf = [0u8; 2 + MAX_BYTES_LEN];
            let n = encode_value_resp(id, &val_buf[..val_len], &mut payload_buf);
            send_frame(
                transport,
                MessageType::GetResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await
        }

        Request::Read { id } => {
            let mut val_buf = [0u8; MAX_BYTES_LEN];
            let Some(val_len) = app.get(id, &mut val_buf) else {
                err!(ErrorCode::InvalidEntity, Some(id));
            };
            let mut payload_buf = [0u8; 2 + MAX_BYTES_LEN];
            let n = encode_value_resp(id, &val_buf[..val_len], &mut payload_buf);
            send_frame(
                transport,
                MessageType::ReadResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await
        }

        Request::Set { id, value, len } => {
            let bytes = &value[..len];
            if let Err(code) = validate_write(app.descriptors(), id, bytes) {
                err!(code, Some(id));
            }
            match app.set(id, bytes).await {
                Ok(()) => {
                    let mut payload = [0u8; 4];
                    let n = encode_set_resp(id, &mut payload);
                    send_frame(
                        transport,
                        MessageType::SetResp,
                        seq,
                        &payload[..n],
                        &mut out_buf,
                    )
                    .await
                }
                Err(code) => err!(code, Some(id)),
            }
        }

        Request::SetInstance {
            instance_idx,
            id,
            value,
            len,
        } => {
            let bytes = &value[..len];
            let desc = match validate_write(app.descriptors(), id, bytes) {
                Ok(d) => d,
                Err(code) => err!(code, Some(id)),
            };
            match app
                .set_instance(instance_idx, id, desc.entity_group, bytes)
                .await
            {
                Ok(()) => {
                    let mut payload = [0u8; 4];
                    let n = encode_set_resp(id, &mut payload);
                    send_frame(
                        transport,
                        MessageType::SetResp,
                        seq,
                        &payload[..n],
                        &mut out_buf,
                    )
                    .await
                }
                Err(code) => err!(code, Some(id)),
            }
        }

        Request::Reset { id } => {
            if let Err(code) = find_writable(app.descriptors(), id) {
                err!(code, Some(id));
            }
            let mut val_buf = [0u8; MAX_BYTES_LEN];
            let Some(default_len) = app.get_default(id, &mut val_buf) else {
                err!(ErrorCode::InvalidEntity, Some(id));
            };
            match app.set(id, &val_buf[..default_len]).await {
                Ok(()) => {
                    let mut payload = [0u8; 4];
                    let n = encode_set_resp(id, &mut payload);
                    send_frame(
                        transport,
                        MessageType::ResetResp,
                        seq,
                        &payload[..n],
                        &mut out_buf,
                    )
                    .await
                }
                Err(code) => err!(code, Some(id)),
            }
        }

        Request::SetMultiple { count, items } => {
            let (success, failed, mask) = app.set_multiple(items, count as usize).await;
            let mut payload = [0u8; 8];
            let n = encode_set_multiple_resp(success, failed, mask, &mut payload);
            send_frame(
                transport,
                MessageType::SetMultipleResp,
                seq,
                &payload[..n],
                &mut out_buf,
            )
            .await
        }

        // Multi-frame and session-management requests are handled upstream.
        _ => Ok(()),
    }
}
