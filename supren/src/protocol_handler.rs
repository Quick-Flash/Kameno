/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Timer;
use heapless::Vec;
use supren_protocol::{
    codec::{decode_request, encode_entity_info, encode_hello_resp, encode_set_resp, encode_value_resp},
    entity::EntityDescriptor,
    frame::{encode_frame, Frame, MAX_FRAME_SIZE},
    messages::{MessageType, Request},
};

use crate::storage::{get_cached_global_settings, update_and_store_global_settings};
use crate::telemetry::telemetry_entities;

const DEVICE_ID: u32 = 0x53555052; // "SUPR" in ASCII
const FW_VERSION: u32 = 0x00010000; // v1.0.0
const SCHEMA_HASH: u32 = 0x12345678; // TODO: Calculate from entity descriptors

/// Get all protocol entities (settings + telemetry)
fn all_entities() -> &'static [EntityDescriptor] {
    // TODO: Concatenate settings entities + telemetry entities
    // For now just return telemetry
    telemetry_entities()
}

/// Find entity by ID
fn find_entity(id: u16) -> Option<&'static EntityDescriptor> {
    all_entities().iter().find(|e| e.id == id)
}

/// Handle a protocol request and generate response
pub fn handle_request(request: Request, response_buf: &mut [u8]) -> Option<(MessageType, usize)> {
    match request {
        Request::Hello => {
            let len = encode_hello_resp(DEVICE_ID, FW_VERSION, SCHEMA_HASH, response_buf);
            Some((MessageType::HelloResp, len))
        }
        
        Request::GetSchema => {
            // Schema is sent as multiple frames, so we can't handle it here
            // This needs special handling in the USB task
            None
        }
        
        Request::Describe { id } => {
            let entity = find_entity(id)?;
            let len = encode_entity_info(entity, response_buf);
            Some((MessageType::DescribeResp, len))
        }
        
        Request::Get { id } => {
            let entity = find_entity(id)?;
            
            // Call getter if available
            if let Some(getter) = entity.getter {
                let value = getter();
                let mut value_buf = [0u8; 64];
                let value_len = value.to_bytes(&mut value_buf);
                
                let len = encode_value_resp(id, &value_buf[..value_len], response_buf);
                Some((MessageType::GetResp, len))
            } else {
                None
            }
        }
        
        Request::Set { id, value, len } => {
            let entity = find_entity(id)?;
            
            // Check if writable
            if !entity.flags.is_writable() {
                return None;
            }
            
            // Call setter if available
            if let Some(setter) = entity.setter {
                let result = setter(&value[..len]);
                let status = if result.is_ok() { 0 } else { 1 };
                let len = encode_set_resp(status, response_buf);
                Some((MessageType::SetResp, len))
            } else {
                None
            }
        }
        
        Request::Read { id } => {
            // Same as Get for now
            let entity = find_entity(id)?;
            
            if let Some(getter) = entity.getter {
                let value = getter();
                let mut value_buf = [0u8; 64];
                let value_len = value.to_bytes(&mut value_buf);
                
                let len = encode_value_resp(id, &value_buf[..value_len], response_buf);
                Some((MessageType::ReadResp, len))
            } else {
                None
            }
        }
        
        _ => None, // TODO: Implement subscribe/unsubscribe
    }
}

/// Encode and send a response frame
pub fn encode_response(
    msg_type: MessageType,
    seq: u8,
    payload: &[u8],
    output: &mut [u8],
) -> Result<usize, ()> {
    let frame = Frame::new(msg_type as u8, seq, payload);
    encode_frame(frame, output).map_err(|_| ())
}

/// Send schema entities (called multiple times)
pub fn encode_schema_entity(entity: &EntityDescriptor, seq: u8, output: &mut [u8]) -> Result<usize, ()> {
    let mut payload = [0u8; 128];
    let payload_len = encode_entity_info(entity, &mut payload);
    encode_response(MessageType::EntityInfo, seq, &payload[..payload_len], output)
}

/// Send schema done
pub fn encode_schema_done(seq: u8, output: &mut [u8]) -> Result<usize, ()> {
    encode_response(MessageType::SchemaDone, seq, &[], output)
}
