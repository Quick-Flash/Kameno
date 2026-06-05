/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::{
    SCHEMA_HASH, dispatch_apply_setting, dispatch_get, dispatch_get_default, dispatch_set_multiple,
    find_setting_descriptor,
};
use crate::tasks::storage::{StorageError, get_cached_app_cache};
use supren_core::settings::apply_profiles_setting;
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
        | Request::GetAllInstances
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

            match dispatch_apply_setting(id, bytes).await {
                Ok(()) => {
                    crate::boot_config::sync_boot_config_if_needed().await;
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

        Request::SetInstance {
            instance_idx,
            id,
            value,
            len,
        } => {
            use supren_core::settings::Profile;
            use supren_protocol::storage::{StorageEntity, entity_key};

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

            // Only entity_group 1 (Profile) is instanced; reject anything else.
            if desc.entity_group != 1
                || instance_idx as usize >= <Profile as StorageEntity>::INSTANCE_COUNT
            {
                let err_len = encode_error(ErrorCode::InvalidEntity as u8, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            }

            let key = entity_key::<Profile>(Some(instance_idx as usize));
            let mut profile = crate::tasks::storage::load_value::<Profile>(key)
                .await
                .unwrap_or_default()
                .validate();
            apply_profiles_setting(id, bytes, &mut profile);

            match crate::tasks::storage::try_queue_flash_write(key, &profile) {
                Ok(()) => {
                    // If this is the active slot, also update the live cache.
                    let active = crate::tasks::storage::get_cached_app_cache()
                        ._selection
                        .profiles;
                    if instance_idx == active
                        && let Ok(()) =
                            crate::boards::update_and_queue_profiles(|p| *p = profile).await
                    {
                    }
                    let resp_len = encode_set_resp(id, response_buf);
                    Some((MessageType::SetResp, resp_len))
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
            match dispatch_apply_setting(id, bytes).await {
                Ok(()) => {
                    crate::boot_config::sync_boot_config_if_needed().await;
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
            let (success_count, failed_count, failed_mask) =
                dispatch_set_multiple(items, count as usize).await;
            if success_count > 0 {
                crate::boot_config::sync_boot_config_if_needed().await;
            }
            let len =
                encode_set_multiple_resp(success_count, failed_count, failed_mask, response_buf);
            Some((MessageType::SetMultipleResp, len))
        }
    }
}
