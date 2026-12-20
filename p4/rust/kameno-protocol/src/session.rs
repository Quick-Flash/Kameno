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

use crate::{
    codec::{
        ERROR_MAX_SIZE, EVENT_MAX_SIZE, HELLO_MAX_SIZE, VALUE_CHUNK_MAX_ITEMS,
        VALUE_CHUNK_MAX_SIZE, VALUE_RESP_MAX_SIZE, encode_entity_info, encode_error, encode_event,
        encode_get_all_done, encode_group_info, encode_hello_resp, encode_set_multiple_resp,
        encode_set_resp, encode_value_chunk, encode_value_resp,
    },
    entity::{DataType, MAX_BYTES_LEN, SettingDescriptor},
    frame::{Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, encode_frame},
    messages::{ErrorCode, HelloInfo, MessageType, PROTOCOL_VERSION, Request},
};
use kameno_no_panic::{no_panic, panic_unproven};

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

impl Default for Subs {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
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
    ///   current value and returns `Some(len)`, or `None` to skip.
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
    let mut payload_buf = [0u8; MAX_PAYLOAD_SIZE];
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
        if n == 0 {
            let mut error = [0u8; ERROR_MAX_SIZE];
            let n = encode_error(ErrorCode::BufferOverflow as u8, Some(desc.id), &mut error);
            send_frame(
                transport,
                MessageType::Error,
                seq,
                &error[..n],
                &mut out_buf,
            )
            .await?;
            return Err(());
        }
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

/// Scalar settings waiting to go out in one `ValueChunk` frame: up to
/// `VALUE_CHUNK_MAX_ITEMS` `(id, 8 value bytes, value length)` entries.
pub struct PendingChunk {
    items: [(u16, [u8; 8], usize); VALUE_CHUNK_MAX_ITEMS],
    len: usize,
}

impl PendingChunk {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            items: [(0, [0; 8], 0); VALUE_CHUNK_MAX_ITEMS],
            len: 0,
        }
    }

    #[no_panic]
    pub fn len(&self) -> usize {
        self.len
    }

    #[no_panic]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[no_panic]
    pub fn is_full(&self) -> bool {
        self.len >= VALUE_CHUNK_MAX_ITEMS
    }

    #[no_panic]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Adds a setting, keeping at most its first 8 bytes. A full chunk ignores it.
    #[no_panic]
    pub fn push(&mut self, id: u16, value: &[u8]) {
        let Some(item) = self.items.get_mut(self.len) else {
            return;
        };
        let value = value.get(..8).unwrap_or(value);
        item.0 = id;
        item.1 = [0; 8];
        if let Some(dest) = item.1.get_mut(..value.len()) {
            dest.copy_from_slice(value);
        }
        item.2 = value.len();
        self.len += 1;
    }

    #[no_panic]
    fn items(&self) -> &[(u16, [u8; 8], usize)] {
        self.items.get(..self.len).unwrap_or_default()
    }
}

impl Default for PendingChunk {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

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
    let mut chunk = PendingChunk::new();
    let mut payload_buf = [0u8; VALUE_RESP_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for desc in descriptors {
        let mut val_buf = [0u8; MAX_BYTES_LEN];
        let Some(val_len) = get(desc.id, &mut val_buf) else {
            continue;
        };

        let Some(bytes) = value_bytes(&val_buf, val_len) else {
            let mut error = [0u8; ERROR_MAX_SIZE];
            let n = encode_error(ErrorCode::BufferOverflow as u8, Some(desc.id), &mut error);
            send_frame(
                transport,
                MessageType::Error,
                seq,
                &error[..n],
                &mut out_buf,
            )
            .await?;
            return Err(());
        };

        if desc.data_type() == DataType::Bytes {
            // Bytes values may exceed 8 bytes; send individually in full.
            if !chunk.is_empty() {
                flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                chunk.clear();
            }
            let n = encode_value_resp(desc.id, bytes, &mut payload_buf);
            send_frame(
                transport,
                MessageType::GetResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        } else {
            chunk.push(desc.id, bytes);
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
    chunk: &PendingChunk,
    seq: u8,
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let mut pairs: [(u16, &[u8]); VALUE_CHUNK_MAX_ITEMS] = [(0, &[]); VALUE_CHUNK_MAX_ITEMS];
    for (pair, (id, value, len)) in pairs.iter_mut().zip(chunk.items()) {
        *pair = (*id, value.get(..*len).unwrap_or_default());
    }
    let mut payload_buf = [0u8; VALUE_CHUNK_MAX_SIZE];
    let n = encode_value_chunk(
        pairs.get(..chunk.len()).unwrap_or_default(),
        &mut payload_buf,
    );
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

/// Application callbacks and public Requests can supply lengths independently of buffers.
/// Keep the slice's existing bounds check, returning an error instead of panicking.
#[inline]
#[no_panic]
fn value_bytes(value: &[u8; MAX_BYTES_LEN], len: usize) -> Option<&[u8]> {
    value.get(..len)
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
            let info = HelloInfo {
                protocol_version: PROTOCOL_VERSION,
                device_id,
                fw_version,
                schema_hash,
            };
            let mut payload = [0u8; HELLO_MAX_SIZE];
            let n = encode_hello_resp(&info, &mut payload);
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
            let mut payload_buf = [0u8; MAX_PAYLOAD_SIZE];
            let n = encode_entity_info(desc, &mut payload_buf);
            if n == 0 {
                err!(ErrorCode::BufferOverflow, Some(id));
            }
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
            let mut payload_buf = [0u8; VALUE_RESP_MAX_SIZE];
            let Some(bytes) = value_bytes(&val_buf, val_len) else {
                err!(ErrorCode::BufferOverflow, Some(id));
            };
            let n = encode_value_resp(id, bytes, &mut payload_buf);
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
            let mut payload_buf = [0u8; VALUE_RESP_MAX_SIZE];
            let Some(bytes) = value_bytes(&val_buf, val_len) else {
                err!(ErrorCode::BufferOverflow, Some(id));
            };
            let n = encode_value_resp(id, bytes, &mut payload_buf);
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
            let Some(bytes) = value_bytes(&value, len) else {
                err!(ErrorCode::OutOfRange, Some(id));
            };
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
            let Some(bytes) = value_bytes(&value, len) else {
                err!(ErrorCode::OutOfRange, Some(id));
            };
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
            let Some(bytes) = value_bytes(&val_buf, default_len) else {
                err!(ErrorCode::BufferOverflow, Some(id));
            };
            match app.set(id, bytes).await {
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

/// Request-to-response tests that run the real session engine against a mock device and
/// decode its frames the way Supren's desktop GUI does, so the firmware encoders and the shared
/// body types are checked against each other.
#[cfg(test)]
mod loopback {
    use super::*;
    use crate::body::{
        DoneBody, ErrorBody, IdBody, Items, SetItem, SetMultipleRespBody, ValueBody, decode_body,
        encode_body, push_item,
    };
    use crate::codec::decode_request;
    use crate::frame::decode_frame;
    use alloc::vec::Vec;
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};

    static DESCRIPTORS: [SettingDescriptor; 2] = [
        SettingDescriptor {
            id: 1,
            name: "small",
            entity_group: 0,
            flags: 0, // U8, writable
            field_offset: 0,
            constraints: [0; 16],
            enum_variants: None,
        },
        SettingDescriptor {
            id: 300,
            name: "wide",
            entity_group: 0,
            flags: 1 << 4, // U16, writable
            field_offset: 1,
            constraints: [0; 16],
            enum_variants: None,
        },
    ];

    struct Device {
        small: u8,
        wide: u16,
    }

    impl AppDispatch for Device {
        fn hello_info(&self) -> (u32, u32, u32) {
            (7, 8, 9)
        }
        fn descriptors(&self) -> &'static [SettingDescriptor] {
            &DESCRIPTORS
        }
        fn group_names(&self) -> impl Iterator<Item = (&'static str, u8)> {
            core::iter::empty()
        }
        fn get(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
            match id {
                1 => {
                    buf[0] = self.small;
                    Some(1)
                }
                300 => {
                    buf[..2].copy_from_slice(&self.wide.to_le_bytes());
                    Some(2)
                }
                777 => Some(usize::MAX),
                _ => None,
            }
        }
        fn get_default(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
            buf[0] = 0;
            match id {
                1 => Some(1),
                300 => Some(usize::MAX),
                _ => None,
            }
        }
        async fn set(&mut self, id: u16, bytes: &[u8]) -> Result<(), ErrorCode> {
            match (id, bytes) {
                (1, [v]) => self.small = *v,
                (300, [lo, hi]) => self.wide = u16::from_le_bytes([*lo, *hi]),
                _ => return Err(ErrorCode::OutOfRange),
            }
            Ok(())
        }
        async fn set_multiple(
            &mut self,
            items: [(u16, u8, [u8; 8]); 16],
            count: usize,
        ) -> (u8, u8, u16) {
            let (mut ok, mut failed, mut mask) = (0, 0, 0);
            for (n, (id, len, value)) in items.iter().take(count).enumerate() {
                if self.set(*id, &value[..*len as usize]).await.is_ok() {
                    ok += 1;
                } else {
                    failed += 1;
                    mask |= 1 << n;
                }
            }
            (ok, failed, mask)
        }
        async fn sync(&mut self) -> Result<u8, ErrorCode> {
            Ok(0)
        }
        async fn reset_all(&mut self) -> Result<(), ()> {
            Ok(())
        }
    }

    /// Every frame the engine wrote: `(msg_type, seq, payload)`.
    #[derive(Default)]
    struct Wire(Vec<(u8, u8, Vec<u8>)>);

    impl FrameTransport for Wire {
        async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()> {
            let mut copy = data.to_vec();
            let frame = decode_frame(&mut copy).map_err(|_| ())?;
            self.0
                .push((frame.msg_type, frame.seq, frame.payload.to_vec()));
            Ok(())
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = pin!(future);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
        }
    }

    /// Sends `payload` as a request of `kind` to `device` and returns the frames it answers with.
    fn ask(device: &mut Device, kind: MessageType, payload: &[u8]) -> Vec<(u8, u8, Vec<u8>)> {
        let request = decode_request(kind as u8, payload).expect("request decodes");
        let mut wire = Wire::default();
        block_on(handle_single_request(&mut wire, device, request, 5)).unwrap();
        wire.0
    }

    fn body<T: serde::Serialize>(value: &T) -> Vec<u8> {
        let mut buf = [0u8; 256];
        let n = encode_body(value, &mut buf).unwrap();
        buf[..n].to_vec()
    }

    #[test]
    fn get_returns_the_value_the_gui_asked_for() {
        let mut device = Device {
            small: 42,
            wide: 513,
        };
        let frames = ask(&mut device, MessageType::GetReq, &body(&IdBody { id: 300 }));
        assert_eq!(frames.len(), 1);
        let (kind, seq, payload) = &frames[0];
        assert_eq!((*kind, *seq), (MessageType::GetResp as u8, 5));
        let value: ValueBody = decode_body(payload).unwrap();
        assert_eq!((value.id, value.value), (300, &513u16.to_le_bytes()[..]));
    }

    #[test]
    fn set_writes_the_device_and_acknowledges_the_id() {
        let mut device = Device { small: 0, wide: 0 };
        let set = body(&ValueBody {
            id: 300,
            value: &[0x34, 0x12],
        });
        let frames = ask(&mut device, MessageType::SetReq, &set);
        assert_eq!(device.wide, 0x1234);
        assert_eq!(frames[0].0, MessageType::SetResp as u8);
        assert_eq!(
            decode_body::<IdBody>(&frames[0].2),
            Some(IdBody { id: 300 })
        );
    }

    #[test]
    fn errors_name_the_code_and_the_entity() {
        let mut device = Device { small: 0, wide: 0 };
        let frames = ask(
            &mut device,
            MessageType::GetReq,
            &body(&IdBody { id: 9999 }),
        );
        assert_eq!(frames[0].0, MessageType::Error as u8);
        assert_eq!(
            decode_body::<ErrorBody>(&frames[0].2),
            Some(ErrorBody {
                code: ErrorCode::InvalidEntity as u8,
                id: Some(9999)
            })
        );
        // A value the descriptor rejects.
        let rejected = body(&ValueBody {
            id: 300,
            value: &[1],
        });
        let frames = ask(&mut device, MessageType::SetReq, &rejected);
        assert_eq!(
            decode_body::<ErrorBody>(&frames[0].2).map(|e| e.code),
            Some(ErrorCode::OutOfRange as u8)
        );
    }

    #[test]
    fn set_multiple_reports_which_items_failed() {
        let mut device = Device { small: 0, wide: 0 };
        let mut payload = [0u8; 64];
        let mut len = 0;
        for item in [
            SetItem { id: 1, value: &[9] },
            SetItem {
                id: 300,
                value: &[1], // too short for a u16
            },
            SetItem {
                id: 300,
                value: &[2, 0],
            },
        ] {
            len = push_item(&item, &mut payload, len).unwrap();
        }
        let frames = ask(&mut device, MessageType::SetMultipleReq, &payload[..len]);
        assert_eq!(device.small, 9);
        assert_eq!(device.wide, 2);
        assert_eq!(
            decode_body::<SetMultipleRespBody>(&frames[0].2),
            Some(SetMultipleRespBody {
                success_count: 2,
                failed_count: 1,
                failed_mask: 0b10
            })
        );
    }

    #[test]
    fn streaming_all_settings_ends_with_the_count() {
        let device = Device {
            small: 3,
            wide: 700,
        };
        let mut wire = Wire::default();
        block_on(stream_all_settings(
            &mut wire,
            &DESCRIPTORS,
            |id, buf| device.get(id, buf),
            2,
        ))
        .unwrap();
        let mut values = Vec::new();
        for (kind, _, payload) in &wire.0 {
            if *kind == MessageType::ValueChunk as u8 {
                let mut list = Items::<ValueBody>::new(payload);
                values.extend((&mut list).map(|v| (v.id, v.value.to_vec())));
                assert!(!list.is_malformed());
            }
        }
        assert_eq!(
            values,
            [(1, alloc::vec![3]), (300, 700u16.to_le_bytes().to_vec())]
        );
        let (kind, _, payload) = wire.0.last().unwrap();
        assert_eq!(*kind, MessageType::GetAllDone as u8);
        assert_eq!(
            decode_body::<DoneBody>(payload),
            Some(DoneBody { total_count: 2 })
        );
    }

    #[test]
    fn streaming_bytes_preserves_full_value_and_scalar_order() {
        let descriptors = [
            DESCRIPTORS[0],
            SettingDescriptor {
                id: 2,
                name: "profile_name",
                entity_group: 0,
                flags: (DataType::Bytes as u8) << 4,
                field_offset: 0,
                constraints: [0; 16],
                enum_variants: None,
            },
            DESCRIPTORS[1],
        ];
        let name = [b'x'; MAX_BYTES_LEN];
        let mut wire = Wire::default();
        block_on(stream_all_settings(
            &mut wire,
            &descriptors,
            |id, buf| {
                if id == 2 {
                    buf.copy_from_slice(&name);
                    Some(name.len())
                } else {
                    buf[0] = 7;
                    Some(1)
                }
            },
            8,
        ))
        .unwrap();
        assert_eq!(
            wire.0
                .iter()
                .map(|(kind, seq, _)| (*kind, *seq))
                .collect::<Vec<_>>(),
            [
                (MessageType::ValueChunk as u8, 8),
                (MessageType::GetResp as u8, 8),
                (MessageType::ValueChunk as u8, 8),
                (MessageType::GetAllDone as u8, 8),
            ]
        );
        assert_eq!(
            decode_body::<ValueBody>(&wire.0[1].2),
            Some(ValueBody {
                id: 2,
                value: &name
            })
        );
    }

    #[test]
    fn invalid_application_lengths_return_errors_without_panicking() {
        let mut device = Device { small: 7, wide: 8 };
        for request in [
            Request::Get { id: 777 },
            Request::Read { id: 777 },
            Request::Reset { id: 300 },
        ] {
            let mut wire = Wire::default();
            block_on(handle_single_request(&mut wire, &mut device, request, 6)).unwrap();
            assert_eq!(wire.0.len(), 1);
            assert_eq!(wire.0[0].0, MessageType::Error as u8);
            assert_eq!(
                decode_body::<ErrorBody>(&wire.0[0].2).unwrap().code,
                ErrorCode::BufferOverflow as u8
            );
        }
        assert_eq!((device.small, device.wide), (7, 8));
    }

    #[test]
    fn manually_constructed_requests_reject_invalid_value_lengths() {
        let mut device = Device { small: 7, wide: 8 };
        for len in [MAX_BYTES_LEN + 1, usize::MAX] {
            for request in [
                Request::Set {
                    id: 1,
                    value: [0; MAX_BYTES_LEN],
                    len,
                },
                Request::SetInstance {
                    instance_idx: 0,
                    id: 1,
                    value: [0; MAX_BYTES_LEN],
                    len,
                },
            ] {
                let mut wire = Wire::default();
                block_on(handle_single_request(&mut wire, &mut device, request, 6)).unwrap();
                assert_eq!(
                    decode_body::<ErrorBody>(&wire.0[0].2),
                    Some(ErrorBody {
                        code: ErrorCode::OutOfRange as u8,
                        id: Some(1),
                    })
                );
            }
        }
        assert_eq!((device.small, device.wide), (7, 8));
    }

    #[test]
    fn stream_rejects_oversized_callback_length_before_sending_value() {
        for len in [MAX_BYTES_LEN + 1, usize::MAX] {
            let mut wire = Wire::default();
            assert!(
                block_on(stream_all_settings(
                    &mut wire,
                    &DESCRIPTORS,
                    |_, _| Some(len),
                    6
                ))
                .is_err()
            );
            assert_eq!(wire.0.len(), 1);
            assert_eq!(wire.0[0].0, MessageType::Error as u8);
            assert_eq!(
                decode_body::<ErrorBody>(&wire.0[0].2),
                Some(ErrorBody {
                    code: ErrorCode::BufferOverflow as u8,
                    id: Some(1),
                })
            );
        }
    }

    #[test]
    fn value_lengths_accept_empty_and_full_buffers() {
        let value = [7; MAX_BYTES_LEN];
        assert_eq!(value_bytes(&value, 0), Some(&[][..]));
        assert_eq!(value_bytes(&value, MAX_BYTES_LEN), Some(&value[..]));
        assert_eq!(value_bytes(&value, MAX_BYTES_LEN + 1), None);
    }

    #[test]
    fn hello_reports_the_protocol_version() {
        let mut device = Device { small: 0, wide: 0 };
        let frames = ask(&mut device, MessageType::HelloReq, &[]);
        let info = crate::codec::decode_hello_resp(&frames[0].2).unwrap();
        assert_eq!(info.protocol_version, crate::messages::PROTOCOL_VERSION);
        assert_eq!(
            (info.device_id, info.fw_version, info.schema_hash),
            (7, 8, 9)
        );
    }

    #[test]
    fn schema_and_describe_use_the_same_shared_body() {
        use crate::body::{EntityInfoBody, EnumVariantBody, GroupInfoBody};
        let mut wire = Wire::default();
        block_on(stream_schema(
            &mut wire,
            [("Settings", 0)].into_iter(),
            &DESCRIPTORS,
            19,
        ))
        .unwrap();
        assert!(wire.0.iter().all(|(_, seq, _)| *seq == 19));
        assert_eq!(wire.0[0].0, MessageType::GroupInfo as u8);
        assert_eq!(
            decode_body::<GroupInfoBody>(&wire.0[0].2),
            Some(GroupInfoBody {
                entity_group: 0,
                name: b"Settings",
            })
        );
        for ((kind, _, bytes), desc) in wire.0[1..3].iter().zip(&DESCRIPTORS) {
            assert_eq!(*kind, MessageType::EntityInfo as u8);
            let body: EntityInfoBody<Vec<EnumVariantBody>> = decode_body(bytes).unwrap();
            assert_eq!((body.id, body.name), (desc.id, desc.name.as_bytes()));
            assert!(body.variants.is_empty());
        }
        assert_eq!(wire.0[3].0, MessageType::SchemaDone as u8);
        let frames = ask(
            &mut Device { small: 0, wide: 0 },
            MessageType::DescribeReq,
            &body(&IdBody { id: 300 }),
        );
        assert_eq!(frames[0].0, MessageType::DescribeResp as u8);
        assert_eq!(frames[0].2, wire.0[2].2);
    }

    #[test]
    fn oversized_schema_reports_buffer_overflow_instead_of_sending_a_torn_body() {
        use crate::entity::EnumVariant;
        static VARIANTS: [EnumVariant; 32] = [EnumVariant {
            value: 0,
            name: "long enum variant display name",
        }; 32];
        let mut desc = DESCRIPTORS[0];
        desc.enum_variants = Some(&VARIANTS);
        let mut wire = Wire::default();
        assert!(block_on(stream_schema(&mut wire, core::iter::empty(), &[desc], 23)).is_err());
        assert_eq!(wire.0.len(), 1);
        assert_eq!((wire.0[0].0, wire.0[0].1), (MessageType::Error as u8, 23));
        assert_eq!(
            decode_body::<ErrorBody>(&wire.0[0].2),
            Some(ErrorBody {
                code: ErrorCode::BufferOverflow as u8,
                id: Some(desc.id),
            })
        );
    }

    #[test]
    fn request_sequences_can_be_reused_and_wrap_without_suppressing_writes() {
        let mut device = Device { small: 0, wide: 0 };
        for step in 0..600u16 {
            let seq = step as u8;
            let bytes = step.to_le_bytes();
            let payload = body(&ValueBody {
                id: 300,
                value: &bytes,
            });
            let request = decode_request(MessageType::SetReq as u8, &payload).unwrap();
            let mut wire = Wire::default();
            block_on(handle_single_request(&mut wire, &mut device, request, seq)).unwrap();
            assert_eq!(device.wide, step);
            assert_eq!(
                (wire.0[0].0, wire.0[0].1),
                (MessageType::SetResp as u8, seq)
            );
        }
    }
}
