/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::storage::{
    get_cached_app_cache, set_active_profile, update_and_store_active_profile,
    update_and_store_global_settings,
};
use supren_core::settings::{
    apply_global_settings_setting, apply_profiles_setting, dispatch_get, find_setting_descriptor,
    validate_setting,
};
use supren_protocol::{
    codec::{
        encode_entity_info, encode_error, encode_hello_resp, encode_set_resp, encode_value_resp,
    },
    messages::{MessageType, Request},
};

const DEVICE_ID: u32 = 0x53555052; // "SUPR"
const FW_VERSION: u32 = 0x00010000; // v1.0.0
const SCHEMA_HASH: u32 = 0x00000001;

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

        Request::GetSchema | Request::GetAllSettings | Request::GetAllTelemetry => {
            // Multi-frame responses not handled inline
            None
        }

        Request::Describe { id } => {
            let desc = find_setting_descriptor(id)?;
            let len = encode_entity_info(desc, response_buf);
            Some((MessageType::DescribeResp, len))
        }

        Request::Get { id } => {
            let cache = get_cached_app_cache();
            let value = dispatch_get(id, cache)?;
            let mut val_buf = [0u8; 64];
            let val_len = value.to_bytes(&mut val_buf);
            let len = encode_value_resp(id, &val_buf[..val_len], response_buf);
            Some((MessageType::GetResp, len))
        }

        Request::Read { id } => {
            let cache = get_cached_app_cache();
            let value = dispatch_get(id, cache)?;
            let mut val_buf = [0u8; 64];
            let val_len = value.to_bytes(&mut val_buf);
            let len = encode_value_resp(id, &val_buf[..val_len], response_buf);
            Some((MessageType::ReadResp, len))
        }

        Request::Set { id, value, len } => {
            let bytes = &value[..len];

            if validate_setting(id, bytes).is_err() {
                let err_len = encode_error(1, Some(id), response_buf);
                return Some((MessageType::Error, err_len));
            }

            let desc = find_setting_descriptor(id)?;
            let result = match desc.entity_group {
                0 => {
                    if desc.name == "active_profile" && !bytes.is_empty() {
                        // Profile switch: atomically saves old profile, loads new one
                        set_active_profile(bytes[0]).await
                    } else {
                        update_and_store_global_settings(|gs| {
                            apply_global_settings_setting(id, bytes, gs);
                        })
                        .await
                    }
                }
                1 => {
                    update_and_store_active_profile(|p| {
                        apply_profiles_setting(id, bytes, p);
                    })
                    .await
                }
                _ => return None,
            };

            let status: u8 = if result.is_ok() { 0 } else { 1 };
            let len = encode_set_resp(id, status, response_buf);
            Some((MessageType::SetResp, len))
        }

        Request::Subscribe { .. } | Request::Unsubscribe { .. } | Request::ListSubscriptions => {
            None
        }

        Request::SetMultiple { .. } => None,
    }
}
