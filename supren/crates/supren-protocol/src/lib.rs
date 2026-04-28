/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

pub mod bulk;
pub mod codec;
pub mod entity;
pub mod frame;
pub mod messages;
pub mod profile_access;
pub mod protocol_type;
pub mod replicated;
pub mod storage_helpers;
pub mod validated_access;

pub use supren_protocol_derive::Protocol;

pub use entity::{
    CommandDescriptor, DataType, EntityFlags, EntityInfo, EntityKind, EntityValue, EnumVariant,
    ProtocolCommands, ProtocolEnum, ProtocolSettings, ProtocolTelemetry, SettingDescriptor,
    TelemetryDescriptor,
};
pub use frame::{Frame, decode_frame, encode_frame};
pub use messages::{MessageType, Request, Response};
