/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::tasks::storage::{
    StorageError, get_cached_app_cache, set_active_profile, update_and_queue_active_profile,
    update_and_queue_global_settings,
};
use supren_core::settings::{
    GLOBAL_SETTINGS_ACTIVE_PROFILE_SETTING_ID, GLOBAL_SETTINGS_ENTITY_GROUP, PROFILE_ENTITY_GROUP,
    SCHEMA_HASH, apply_global_settings_setting, apply_profiles_setting, dispatch_get,
    dispatch_get_default, find_setting_descriptor,
};
use supren_protocol::{
    codec::{
        encode_entity_info, encode_error, encode_hello_resp, encode_set_multiple_resp,
        encode_set_resp, encode_value_resp,
    },
    messages::{ErrorCode, MessageType, Request},
};

const DEVICE_ID: u32 = 0x53555052; // "SUPR"
const FW_VERSION: u32 = 0x00010000; // v1.0.0

/// Handle a decoded protocol request. Returns (message_type, payload_len) on success.
/// Multi-frame responses (GetSchema, GetAllSettings) return None — the caller must handle them.
pub async fn handle_request(
    request: Request,
    response_buf: &mut [u8],
) -> Option<(MessageType, usize)> {
    match request {
        Request::Hello => {
            let len = encode_hello_resp(DEVICE_ID, FW_VERSION, SCHEMA_HASH, response_buf);
            Some((MessageType::HelloResp, len))
        }

        Request::GetSchema
        | Request::GetAllSettings
        | Request::GetAllTelemetry
        | Request::Sync
        | Request::ResetAll => {
            // Handled directly by the USB task, not inline
            None
        }

        Request::Describe { id } => {
            let Some(desc) = find_setting_descriptor(id) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };
            let len = encode_entity_info(desc, response_buf);
            Some((MessageType::DescribeResp, len))
        }

        Request::Get { id } => {
            let cache = get_cached_app_cache();
            let Some(value) = dispatch_get(id, cache) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };
            let mut val_buf = [0u8; supren_protocol::entity::MAX_BYTES_LEN];
            let val_len = value.to_bytes(&mut val_buf);
            let len = encode_value_resp(id, &val_buf[..val_len], response_buf);
            Some((MessageType::GetResp, len))
        }

        Request::Read { id } => {
            let cache = get_cached_app_cache();
            let Some(value) = dispatch_get(id, cache) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };
            let mut val_buf = [0u8; supren_protocol::entity::MAX_BYTES_LEN];
            let val_len = value.to_bytes(&mut val_buf);
            let len = encode_value_resp(id, &val_buf[..val_len], response_buf);
            Some((MessageType::ReadResp, len))
        }

        Request::Set { id, value, len } => {
            let bytes = &value[..len];

            let Some(desc) = find_setting_descriptor(id) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };

            if desc.is_readonly() {
                let err_len = encode_error(ErrorCode::ReadOnly as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            }

            if desc.validate_bytes(bytes).is_err() {
                let err_len = encode_error(ErrorCode::OutOfRange as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            }

            let result = if desc.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP {
                if id == GLOBAL_SETTINGS_ACTIVE_PROFILE_SETTING_ID && !bytes.is_empty() {
                    set_active_profile(bytes[0]).await
                } else {
                    update_and_queue_global_settings(|gs| {
                        apply_global_settings_setting(id, bytes, gs);
                    })
                    .await
                }
            } else if desc.entity_group == PROFILE_ENTITY_GROUP {
                update_and_queue_active_profile(|p| {
                    apply_profiles_setting(id, bytes, p);
                })
                .await
            } else {
                return None;
            };

            match result {
                Ok(()) => {
                    let len = encode_set_resp(id, response_buf);
                    Some((MessageType::SetResp, len))
                }
                Err(StorageError::InvalidProfileIndex) => {
                    let err_len = encode_error(ErrorCode::OutOfRange as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
                Err(StorageError::QueueFull) => {
                    let err_len = encode_error(ErrorCode::QueueFull as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
                Err(_) => {
                    let err_len =
                        encode_error(ErrorCode::StorageFailed as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
            }
        }

        Request::Reset { id } => {
            let Some(desc) = find_setting_descriptor(id) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };
            if desc.is_readonly() {
                let err_len = encode_error(ErrorCode::ReadOnly as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            }
            let Some(default_val) = dispatch_get_default(id) else {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            };
            let mut val_buf = [0u8; supren_protocol::entity::MAX_BYTES_LEN];
            let val_len = default_val.to_bytes(&mut val_buf);
            let bytes = &val_buf[..val_len];
            let result = if desc.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP {
                update_and_queue_global_settings(|gs| {
                    apply_global_settings_setting(id, bytes, gs);
                })
                .await
            } else if desc.entity_group == PROFILE_ENTITY_GROUP {
                update_and_queue_active_profile(|p| {
                    apply_profiles_setting(id, bytes, p);
                })
                .await
            } else {
                return None;
            };
            match result {
                Ok(()) => {
                    let len = encode_set_resp(id, response_buf);
                    Some((MessageType::ResetResp, len))
                }
                Err(StorageError::InvalidProfileIndex) => {
                    let err_len = encode_error(ErrorCode::OutOfRange as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
                Err(StorageError::QueueFull) => {
                    let err_len = encode_error(ErrorCode::QueueFull as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
                Err(_) => {
                    let err_len =
                        encode_error(ErrorCode::StorageFailed as u8, Some(id), response_buf);
                    Some((MessageType::Error, err_len))
                }
            }
        }

        Request::Subscribe { .. } | Request::Unsubscribe { .. } | Request::ListSubscriptions => {
            None
        }

        Request::SetMultiple { count, items } => {
            let count = count as usize;
            let mut active = [false; 16];
            let mut failed_mask: u16 = 0;
            let mut failed_count: u8 = 0;
            let mut success_count: u8 = 0;

            // Pass 1: validate each item
            for i in 0..count {
                let (id, len, value) = items[i];
                let bytes = &value[..len as usize];
                let ok =
                    find_setting_descriptor(id).is_some_and(|d| d.validate_bytes(bytes).is_ok());
                if ok {
                    active[i] = true;
                } else {
                    failed_mask |= 1u16 << i;
                    failed_count += 1;
                }
            }

            // Pass 2: active_profile switch must be async, handle before the batch closes
            for i in 0..count {
                if !active[i] {
                    continue;
                }
                let (id, len, value) = items[i];
                let Some(desc) = find_setting_descriptor(id) else {
                    continue;
                };
                if desc.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP
                    && id == GLOBAL_SETTINGS_ACTIVE_PROFILE_SETTING_ID
                    && len > 0
                {
                    active[i] = false;
                    if set_active_profile(value[0]).await.is_ok() {
                        success_count += 1;
                    } else {
                        failed_mask |= 1u16 << i;
                        failed_count += 1;
                    }
                }
            }

            // Pass 3: batch remaining GlobalSettings changes
            let has_gs = (0..count).any(|i| {
                active[i]
                    && find_setting_descriptor(items[i].0)
                        .is_some_and(|d| d.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP)
            });
            if has_gs {
                let gs_ok = update_and_queue_global_settings(|gs| {
                    for i in 0..count {
                        if !active[i] {
                            continue;
                        }
                        let (id, len, value) = items[i];
                        if find_setting_descriptor(id)
                            .is_some_and(|d| d.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP)
                        {
                            apply_global_settings_setting(id, &value[..len as usize], gs);
                        }
                    }
                })
                .await
                .is_ok();
                for (i, act) in active[..count].iter_mut().enumerate() {
                    if !*act {
                        continue;
                    }
                    let (id, _, _) = items[i];
                    if find_setting_descriptor(id)
                        .is_some_and(|d| d.entity_group == GLOBAL_SETTINGS_ENTITY_GROUP)
                    {
                        *act = false;
                        if gs_ok {
                            success_count += 1;
                        } else {
                            failed_mask |= 1u16 << i;
                            failed_count += 1;
                        }
                    }
                }
            }

            // Pass 4: batch Profile changes
            if (0..count).any(|i| active[i]) {
                let prof_ok = update_and_queue_active_profile(|p| {
                    for i in 0..count {
                        if !active[i] {
                            continue;
                        }
                        let (id, len, value) = items[i];
                        apply_profiles_setting(id, &value[..len as usize], p);
                    }
                })
                .await
                .is_ok();
                for (i, &flag) in active[..count].iter().enumerate() {
                    if flag {
                        if prof_ok {
                            success_count += 1;
                        } else {
                            failed_mask |= 1u16 << i;
                            failed_count += 1;
                        }
                    }
                }
            }

            let len =
                encode_set_multiple_resp(success_count, failed_count, failed_mask, response_buf);
            Some((MessageType::SetMultipleResp, len))
        }
    }
}
