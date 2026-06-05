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

use supren_core::settings::{Profile, apply_profiles_setting};
use supren_core::telemetry::SYSTEM_TELEMETRY;
use supren_protocol::{
    SettingDescriptor,
    codec::{VALUE_CHUNK_MAX_SIZE, encode_get_all_done, encode_value_chunk},
    entity::{DataType, MAX_BYTES_LEN},
    frame::MAX_FRAME_SIZE,
    messages::ErrorCode,
    session::{AppDispatch, FrameTransport, flush_value_chunk, send_frame},
};

use crate::boards::{
    SCHEMA_HASH, all_entity_group_names, all_setting_descriptors, dispatch_apply_setting,
    dispatch_get, dispatch_get_default, dispatch_set_multiple, entity_instance_count,
    load_instance_into_cache, reset_all_to_defaults,
};
use crate::tasks::storage::{
    StorageError, flash_queue_len, get_cached_app_cache, try_queue_flash_write,
    wait_for_flash_queue_empty,
};

const DEVICE_ID: u32 = 0x53555052; // "SUPR"
const FW_VERSION: u32 = 0x00010000; // v1.0.0

// ── SuprenApp ─────────────────────────────────────────────────────────────────

/// Zero-size adapter connecting the protocol engine to Supren's dispatch layer.
pub struct SuprenApp;

impl AppDispatch for SuprenApp {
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
        dispatch_get(id, get_cached_app_cache()).map(|v| v.to_bytes(buf))
    }

    fn get_default(&self, id: u16, buf: &mut [u8; MAX_BYTES_LEN]) -> Option<usize> {
        dispatch_get_default(id).map(|v| v.to_bytes(buf))
    }

    async fn set(&mut self, id: u16, bytes: &[u8]) -> Result<(), ErrorCode> {
        dispatch_apply_setting(id, bytes)
            .await
            .map_err(storage_err_to_code)?;
        crate::boot_config::sync_boot_config_if_needed().await;
        Ok(())
    }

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

    fn can_subscribe(&self, id: u16) -> bool {
        all_setting_descriptors()
            .iter()
            .find(|d| d.id == id)
            .is_some_and(|d| d.data_type() != DataType::Bytes)
    }

    async fn sync(&mut self) -> u8 {
        wait_for_flash_queue_empty().await;
        flash_queue_len() as u8
    }

    async fn reset_all(&mut self) -> Result<(), ()> {
        reset_all_to_defaults().await.map_err(|_| ())
    }

    async fn set_instance(
        &mut self,
        instance_idx: u8,
        id: u16,
        entity_group: u8,
        bytes: &[u8],
    ) -> Result<(), ErrorCode> {
        use supren_protocol::storage::{StorageEntity, entity_key};

        // Only Profile (entity_group 1) supports instanced writes in Supren.
        if entity_group != 1 || instance_idx as usize >= <Profile as StorageEntity>::INSTANCE_COUNT
        {
            return Err(ErrorCode::InvalidEntity);
        }

        let key = entity_key::<Profile>(Some(instance_idx as usize));
        let mut profile = crate::tasks::storage::load_value::<Profile>(key)
            .await
            .unwrap_or_default()
            .validate();
        apply_profiles_setting(id, bytes, &mut profile);

        try_queue_flash_write(key, &profile).map_err(storage_err_to_code)?;

        // If this is the active slot, also update the live cache.
        let active = get_cached_app_cache()._selection.profiles;
        if instance_idx == active
            && let Ok(()) = crate::boards::update_and_queue_profiles(|p| *p = profile).await
        {
        }

        Ok(())
    }
}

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
pub async fn send_all_instances<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
    use heapless::Vec as HVec;

    let descriptors = all_setting_descriptors();
    let base_cache = *get_cached_app_cache();

    let mut groups: HVec<u8, 8> = HVec::new();
    for desc in descriptors {
        if !groups.contains(&desc.entity_group) {
            let _ = groups.push(desc.entity_group);
        }
    }

    let total_settings: u32 = groups
        .iter()
        .map(|&g| {
            let n = descriptors.iter().filter(|d| d.entity_group == g).count() as u32;
            n.saturating_mul(entity_instance_count(g) as u32)
        })
        .fold(0u32, u32::saturating_add);

    let mut payload_buf = [0u8; 4];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    for &group in &groups {
        for idx in 0..entity_instance_count(group) {
            let ctx = [group, idx as u8];
            send_frame(
                transport,
                supren_protocol::messages::MessageType::InstanceContext,
                seq,
                &ctx,
                &mut out_buf,
            )
            .await?;

            let mut temp_cache = base_cache;
            load_instance_into_cache(group, idx, &mut temp_cache).await;

            let mut chunk: HVec<(u16, HVec<u8, 8>), 16> = HVec::new();
            for desc in descriptors {
                if desc.entity_group != group {
                    continue;
                }
                if let Some(value) = dispatch_get(desc.id, &temp_cache) {
                    let mut val_bytes = [0u8; 8];
                    let val_len = value.to_bytes(&mut val_bytes);
                    let mut hv: HVec<u8, 8> = HVec::new();
                    let _ = hv.extend_from_slice(&val_bytes[..val_len.min(8)]);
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

// Telemetry IDs live above the settings ID space.
const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
const TELEMETRY_ID_CRASH_COUNT: u16 = 0x8003;
const TELEMETRY_ID_CRASH_INFO: u16 = 0x8004;

pub async fn send_all_telemetry<T: FrameTransport>(transport: &mut T, seq: u8) -> Result<(), ()> {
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
