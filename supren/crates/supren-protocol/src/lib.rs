/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
// The session API reports failure as `Err(())`: the transport already knows why.
#![allow(clippy::result_unit_err)]

// For testing, we need alloc
#[cfg(test)]
extern crate alloc;

pub mod body;
pub mod codec;
pub mod entity;
pub mod file_ops;
pub mod frame;
pub mod messages;
pub mod session;
pub mod storage;

pub use supren_settings_macros::Protocol;

pub use entity::{
    DataType, EntityKind, EntityValue, EnumVariant, FLAG_HAS_MAX, FLAG_HAS_MIN, FLAG_READONLY,
    GroupInfo, ProtocolEnum, ProtocolSettings, SettingDescriptor, ValidatorFn,
};
pub use frame::{Frame, decode_frame, encode_frame};
pub use messages::{MessageType, Request, Response};
