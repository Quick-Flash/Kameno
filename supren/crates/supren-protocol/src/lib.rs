#![no_std]

pub mod codec;
pub mod entity;
pub mod frame;
pub mod messages;

pub use supren_protocol_derive::Protocol;

pub use entity::{
    CommandDescriptor, DataType, EntityFlags, EntityInfo, EntityKind, EntityValue, EnumVariant,
    ProtocolCommands, ProtocolEnum, ProtocolSettings, ProtocolTelemetry, SettingDescriptor,
    TelemetryDescriptor,
};
pub use frame::{Frame, decode_frame, encode_frame};
pub use messages::{MessageType, Request, Response};
