/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Supren-specific `AppDispatch` implementation and streaming helpers.
//!
//! `SuprenApp` is a zero-size-type adapter that connects the generic protocol
//! engine in `supren_protocol::session` to Supren's settings storage and
//! board-level dispatch.  The protocol engine handles all encoding and
//! validation; this module handles the actual reads/writes and any
//! Supren-specific constraints (e.g. Profile instance slots).

use supren_core::telemetry::SYSTEM_TELEMETRY;
use supren_no_panic::{no_panic, panic_unproven};
use supren_protocol::{
    SettingDescriptor,
    codec::{
        TASK_STAT_FRAME_MAX_SIZE, VALUE_CHUNK_MAX_SIZE, VALUE_RESP_MAX_SIZE, encode_get_all_done,
        encode_instance_context, encode_task_stat_frame, encode_value_chunk, encode_value_resp,
    },
    entity::{DataType, MAX_BYTES_LEN},
    frame::MAX_FRAME_SIZE,
    messages::ErrorCode,
    session::{AppDispatch, FrameTransport, PendingChunk, flush_value_chunk, send_frame},
};

use crate::board_settings::{
    SCHEMA_HASH, all_entity_group_names, all_setting_descriptors, dispatch_apply_setting,
    dispatch_get, dispatch_get_default, dispatch_set_instance, dispatch_set_multiple,
    entity_instance_count, load_instance_into_cache, reset_all_to_defaults,
};
use crate::tasks::storage::{
    StorageError, flash_queue_len, get_cached_app_cache, wait_for_flash_queue_empty,
};

const DEVICE_ID: u32 = 0x53555052; // "SUPR"
const FW_VERSION: u32 = 0x00010000; // v1.0.0

// ── SuprenApp ─────────────────────────────────────────────────────────────────

/// Zero-size adapter connecting the protocol engine to Supren's dispatch layer.
pub struct SuprenApp;

impl AppDispatch for SuprenApp {
    #[no_panic]
    fn hello_info(&self) -> (u32, u32, u32) {
        (DEVICE_ID, FW_VERSION, SCHEMA_HASH)
    }

    #[no_panic]
    fn descriptors(&self) -> &'static [SettingDescriptor] {
        all_setting_descriptors()
    }

    #[no_panic]
    fn group_names(&self) -> impl Iterator<Item = (&'static str, u8)> {
        all_entity_group_names()
    }

    #[no_panic]
    fn get(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
        dispatch_get(id, &get_cached_app_cache()).map(|v| v.to_bytes(buf))
    }

    #[no_panic]
    fn get_default(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
        dispatch_get_default(id).map(|v| v.to_bytes(buf))
    }

    #[panic_unproven(
        reason = "async state machine; awaits transport and storage outside this crate"
    )]
    async fn set(&mut self, id: u16, bytes: &[u8]) -> Result<(), ErrorCode> {
        dispatch_apply_setting(id, bytes)
            .await
            .map_err(storage_err_to_code)?;
        crate::boot_config::sync_boot_config_if_needed().await;
        Ok(())
    }

    #[panic_unproven(
        reason = "async state machine; awaits transport and storage outside this crate"
    )]
    async fn set_multiple(
        &mut self,
        items: [(u16, u8, [u8; 8]); 16],
        count: usize,
    ) -> (u8, u8, u16) {
        let (s, f, m) = dispatch_set_multiple(items, count).await;
        if s > 0 {
            crate::boot_config::sync_boot_config_if_needed().await;
        }
        (s, f, m)
    }

    #[no_panic]
    fn can_subscribe(&self, id: u16) -> bool {
        all_setting_descriptors()
            .iter()
            .find(|d| d.id == id)
            .is_some_and(|d| d.data_type() != DataType::Bytes)
    }

    #[panic_unproven(
        reason = "async state machine; awaits transport and storage outside this crate"
    )]
    async fn sync(&mut self) -> Result<u8, ErrorCode> {
        wait_for_flash_queue_empty()
            .await
            .map_err(storage_err_to_code)?;
        Ok(flash_queue_len() as u8)
    }

    #[panic_unproven(
        reason = "async state machine; awaits transport and storage outside this crate"
    )]
    async fn reset_all(&mut self) -> Result<(), ()> {
        reset_all_to_defaults().await.map_err(|_| ())
    }

    #[panic_unproven(
        reason = "async state machine; awaits transport and storage outside this crate"
    )]
    async fn set_instance(
        &mut self,
        instance_idx: u8,
        id: u16,
        entity_group: u8,
        bytes: &[u8],
    ) -> Result<(), ErrorCode> {
        dispatch_set_instance(entity_group, instance_idx, id, bytes)
            .await
            .map_err(storage_err_to_code)
    }
}

#[no_panic]
fn storage_err_to_code(e: StorageError) -> ErrorCode {
    match e {
        StorageError::InvalidProfileIndex => ErrorCode::OutOfRange,
        StorageError::QueueFull => ErrorCode::QueueFull,
        _ => ErrorCode::StorageFailed,
    }
}

// ── Supren-specific streaming ─────────────────────────────────────────────────

/// Stream all entity group instances for offline profile browsing.
/// Loads non-active instances from flash without changing the live device state.
#[panic_unproven(reason = "async state machine; awaits transport and storage outside this crate")]
pub async fn send_all_instances<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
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
            send_frame(
                transport,
                supren_protocol::messages::MessageType::InstanceContext,
                seq,
                ctx.get(..ctx_len).unwrap_or_default(),
                &mut out_buf,
            )
            .await?;

            let mut temp_cache = base_cache;
            load_instance_into_cache(group, idx, &mut temp_cache).await;

            let mut chunk = PendingChunk::new();
            for desc in descriptors {
                if desc.entity_group != group {
                    continue;
                }
                if let Some(value) = dispatch_get(desc.id, &temp_cache) {
                    let mut val_bytes = [0u8; MAX_BYTES_LEN];
                    let val_len = value.to_bytes(&mut val_bytes);
                    let bytes = val_bytes.get(..val_len).unwrap_or_default();
                    if desc.data_type() == DataType::Bytes {
                        if !chunk.is_empty() {
                            flush_value_chunk(transport, &chunk, seq, &mut out_buf).await?;
                            chunk.clear();
                        }
                        let n = encode_value_resp(desc.id, bytes, &mut payload_buf);
                        send_frame(
                            transport,
                            supren_protocol::messages::MessageType::GetResp,
                            seq,
                            &payload_buf[..n],
                            &mut out_buf,
                        )
                        .await?;
                        continue;
                    }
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
        }
    }

    let done_n = encode_get_all_done(total_settings.min(u16::MAX as u32) as u16, &mut payload_buf);
    send_frame(
        transport,
        supren_protocol::messages::MessageType::GetAllDone,
        seq,
        &payload_buf[..done_n],
        &mut out_buf,
    )
    .await
}

/// Stream per-task CPU stats to the host.
/// Sends one `TaskStatFrame` per task then `GetAllDone`.
/// Reads from the last snapshot stored by the display task.
#[panic_unproven(reason = "async state machine; awaits transport and storage outside this crate")]
pub async fn send_task_stats<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
    let snapshot = crate::cpu_telem::LAST_CPU_SNAPSHOT.lock().await;

    let mut out_buf = [0u8; MAX_FRAME_SIZE];
    let mut payload_buf = [0u8; TASK_STAT_FRAME_MAX_SIZE];

    let Some(ref stats) = *snapshot else {
        let mut done_buf = [0u8; 4];
        let n = encode_get_all_done(0, &mut done_buf);
        return send_frame(
            transport,
            supren_protocol::messages::MessageType::GetAllDone,
            seq,
            &done_buf[..n],
            &mut out_buf,
        )
        .await;
    };

    let count = stats.task_stats.len() as u16;

    for (i, task) in stats.task_stats.iter().enumerate() {
        let n = encode_task_stat_frame(
            i as u8,
            task.core,
            (task.cpu_percent.clamp(0.0, 100.0) * 10.0) as u32,
            task.run_count,
            task.missed_deadlines,
            task.max_lateness_ticks,
            task.max_poll_ticks,
            task.name,
            &mut payload_buf,
        );
        send_frame(
            transport,
            supren_protocol::messages::MessageType::TaskStatFrame,
            seq,
            &payload_buf[..n],
            &mut out_buf,
        )
        .await?;
    }

    let mut done_buf = [0u8; 4];
    let n = encode_get_all_done(count, &mut done_buf);
    send_frame(
        transport,
        supren_protocol::messages::MessageType::GetAllDone,
        seq,
        &done_buf[..n],
        &mut out_buf,
    )
    .await
}

// Telemetry IDs live above the settings ID space.
const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
/// Core 0 total CPU load, u32 scaled ×10 (0–1000 = 0.0–100.0 %).
const TELEMETRY_ID_CPU0_LOAD_X10: u16 = 0x8005;
/// Core 1 total CPU load, u32 scaled ×10.
const TELEMETRY_ID_CPU1_LOAD_X10: u16 = 0x8006;
/// Core 0 scheduler-dispatch overhead, u32 scaled ×10 — a share of
/// core 0's non-task time spent finding/switching tasks rather than idle.
const TELEMETRY_ID_SCHEDULER0_OVERHEAD_X10: u16 = 0x8007;
/// Core 1 scheduler-dispatch overhead, u32 scaled ×10.
const TELEMETRY_ID_SCHEDULER1_OVERHEAD_X10: u16 = 0x8008;

#[panic_unproven(reason = "async state machine; awaits transport and storage outside this crate")]
pub async fn send_all_telemetry<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
    let uptime = SYSTEM_TELEMETRY.uptime_ms().to_le_bytes();
    let frame_count = SYSTEM_TELEMETRY.frame_count().to_le_bytes();
    let cpu0 = SYSTEM_TELEMETRY.cpu0_load_x10().to_le_bytes();
    let cpu1 = SYSTEM_TELEMETRY.cpu1_load_x10().to_le_bytes();
    let scheduler0 = SYSTEM_TELEMETRY.scheduler0_overhead_x10().to_le_bytes();
    let scheduler1 = SYSTEM_TELEMETRY.scheduler1_overhead_x10().to_le_bytes();

    let pairs: [(u16, &[u8]); 6] = [
        (TELEMETRY_ID_UPTIME_MS, &uptime),
        (TELEMETRY_ID_FRAME_COUNT, &frame_count),
        (TELEMETRY_ID_CPU0_LOAD_X10, &cpu0),
        (TELEMETRY_ID_CPU1_LOAD_X10, &cpu1),
        (TELEMETRY_ID_SCHEDULER0_OVERHEAD_X10, &scheduler0),
        (TELEMETRY_ID_SCHEDULER1_OVERHEAD_X10, &scheduler1),
    ];

    let mut payload_buf = [0u8; VALUE_CHUNK_MAX_SIZE];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    let n = encode_value_chunk(&pairs, &mut payload_buf);
    send_frame(
        transport,
        supren_protocol::messages::MessageType::ValueChunk,
        seq,
        &payload_buf[..n],
        &mut out_buf,
    )
    .await?;

    let done_n = encode_get_all_done(pairs.len() as u16, &mut payload_buf);
    send_frame(
        transport,
        supren_protocol::messages::MessageType::GetAllDone,
        seq,
        &payload_buf[..done_n],
        &mut out_buf,
    )
    .await
}
