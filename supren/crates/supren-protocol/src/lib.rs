/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

pub mod codec;
pub mod entity;
pub mod frame;
pub mod messages;
pub mod profile_access;
pub mod protocol_type;

pub use supren_protocol_derive::Protocol;

pub use entity::{
    SettingDescriptor, DataType, GroupInfo, ValidatorFn,
    ProtocolSettings, ProtocolEnum, EnumVariant,
};
pub use frame::{Frame, decode_frame, encode_frame};
pub use messages::{MessageType, Request, Response};
