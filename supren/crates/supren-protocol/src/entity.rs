/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use heapless::Vec;

pub const MAX_ENTITY_NAME_LEN: usize = 64;
pub const MAX_GROUP_LEN: usize = 128;
pub const MAX_ENUM_VARIANTS: usize = 32;
pub const MAX_BYTES_LEN: usize = 64;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Setting = 0,
    Telemetry = 1,
    Input = 2,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    U8 = 0,
    U16 = 1,
    U32 = 2,
    U64 = 3,
    I8 = 4,
    I16 = 5,
    I32 = 6,
    I64 = 7,
    F32 = 8,
    F64 = 9,
    Bool = 10,
    Enum = 11,
    Bytes = 12,
}

impl DataType {
    pub const fn size(&self) -> Option<usize> {
        match self {
            DataType::U8 | DataType::I8 | DataType::Bool => Some(1),
            DataType::U16 | DataType::I16 => Some(2),
            DataType::U32 | DataType::I32 | DataType::F32 => Some(4),
            DataType::U64 | DataType::I64 | DataType::F64 => Some(8),
            DataType::Enum => Some(1),
            DataType::Bytes => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EntityFlags(u8);

impl EntityFlags {
    pub const READABLE: EntityFlags = EntityFlags(1 << 0);
    pub const WRITABLE: EntityFlags = EntityFlags(1 << 1);
    pub const SUBSCRIBABLE: EntityFlags = EntityFlags(1 << 2);

    pub const fn new() -> Self {
        Self(0)
    }

    pub const fn with_readable(mut self) -> Self {
        self.0 |= Self::READABLE.0;
        self
    }

    pub const fn with_writable(mut self) -> Self {
        self.0 |= Self::WRITABLE.0;
        self
    }

    pub const fn with_subscribable(mut self) -> Self {
        self.0 |= Self::SUBSCRIBABLE.0;
        self
    }

    pub const fn is_readable(&self) -> bool {
        self.0 & Self::READABLE.0 != 0
    }

    pub const fn is_writable(&self) -> bool {
        self.0 & Self::WRITABLE.0 != 0
    }

    pub const fn is_subscribable(&self) -> bool {
        self.0 & Self::SUBSCRIBABLE.0 != 0
    }

    pub const fn bits(&self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumVariant {
    pub value: u8,
    pub name: &'static str,
}

/// EntityValue - zero-copy value representation for telemetry
/// For settings, this can involve copies, but for telemetry it must be zero-cost
#[derive(Debug, Clone)]
pub enum EntityValue<'a> {
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Enum(u8),
    Bytes(&'a [u8]),
}

impl<'a> EntityValue<'a> {
    /// Serialize to bytes (little-endian)
    pub fn to_bytes(&self, buf: &mut [u8]) -> usize {
        match self {
            EntityValue::U8(v) => {
                buf[0] = *v;
                1
            }
            EntityValue::U16(v) => {
                buf[..2].copy_from_slice(&v.to_le_bytes());
                2
            }
            EntityValue::U32(v) => {
                buf[..4].copy_from_slice(&v.to_le_bytes());
                4
            }
            EntityValue::U64(v) => {
                buf[..8].copy_from_slice(&v.to_le_bytes());
                8
            }
            EntityValue::I8(v) => {
                buf[0] = *v as u8;
                1
            }
            EntityValue::I16(v) => {
                buf[..2].copy_from_slice(&v.to_le_bytes());
                2
            }
            EntityValue::I32(v) => {
                buf[..4].copy_from_slice(&v.to_le_bytes());
                4
            }
            EntityValue::I64(v) => {
                buf[..8].copy_from_slice(&v.to_le_bytes());
                8
            }
            EntityValue::F32(v) => {
                buf[..4].copy_from_slice(&v.to_le_bytes());
                4
            }
            EntityValue::F64(v) => {
                buf[..8].copy_from_slice(&v.to_le_bytes());
                8
            }
            EntityValue::Bool(v) => {
                buf[0] = if *v { 1 } else { 0 };
                1
            }
            EntityValue::Enum(v) => {
                buf[0] = *v;
                1
            }
            EntityValue::Bytes(b) => {
                let len = b.len().min(buf.len());
                buf[..len].copy_from_slice(&b[..len]);
                len
            }
        }
    }

    /// Deserialize from bytes (little-endian)
    pub fn from_bytes(datatype: DataType, bytes: &'a [u8]) -> Option<Self> {
        match datatype {
            DataType::U8 => Some(EntityValue::U8(bytes.first().copied()?)),
            DataType::U16 => Some(EntityValue::U16(u16::from_le_bytes(
                bytes.get(..2)?.try_into().ok()?,
            ))),
            DataType::U32 => Some(EntityValue::U32(u32::from_le_bytes(
                bytes.get(..4)?.try_into().ok()?,
            ))),
            DataType::U64 => Some(EntityValue::U64(u64::from_le_bytes(
                bytes.get(..8)?.try_into().ok()?,
            ))),
            DataType::I8 => Some(EntityValue::I8(bytes.first().copied()? as i8)),
            DataType::I16 => Some(EntityValue::I16(i16::from_le_bytes(
                bytes.get(..2)?.try_into().ok()?,
            ))),
            DataType::I32 => Some(EntityValue::I32(i32::from_le_bytes(
                bytes.get(..4)?.try_into().ok()?,
            ))),
            DataType::I64 => Some(EntityValue::I64(i64::from_le_bytes(
                bytes.get(..8)?.try_into().ok()?,
            ))),
            DataType::F32 => Some(EntityValue::F32(f32::from_le_bytes(
                bytes.get(..4)?.try_into().ok()?,
            ))),
            DataType::F64 => Some(EntityValue::F64(f64::from_le_bytes(
                bytes.get(..8)?.try_into().ok()?,
            ))),
            DataType::Bool => Some(EntityValue::Bool(bytes.first().copied()? != 0)),
            DataType::Enum => Some(EntityValue::Enum(bytes.first().copied()?)),
            DataType::Bytes => Some(EntityValue::Bytes(bytes)),
        }
    }
}

/// Common fields for all entity types
#[derive(Debug, Clone, Copy)]
pub struct EntityInfo {
    pub id: u16,
    pub name: &'static str,
    pub group: &'static str,
}

/// Setting descriptor - mutable configuration values
#[derive(Clone)]
pub enum SettingDescriptor {
    U8 {
        info: EntityInfo,
        min: Option<u8>,
        max: Option<u8>,
        default: u8,
        getter: fn() -> u8,
        setter: fn(u8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U16 {
        info: EntityInfo,
        min: Option<u16>,
        max: Option<u16>,
        default: u16,
        getter: fn() -> u16,
        setter: fn(u16) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U32 {
        info: EntityInfo,
        min: Option<u32>,
        max: Option<u32>,
        default: u32,
        getter: fn() -> u32,
        setter: fn(u32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U64 {
        info: EntityInfo,
        min: Option<u64>,
        max: Option<u64>,
        default: u64,
        getter: fn() -> u64,
        setter: fn(u64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I8 {
        info: EntityInfo,
        min: Option<i8>,
        max: Option<i8>,
        default: i8,
        getter: fn() -> i8,
        setter: fn(i8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I16 {
        info: EntityInfo,
        min: Option<i16>,
        max: Option<i16>,
        default: i16,
        getter: fn() -> i16,
        setter: fn(i16) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I32 {
        info: EntityInfo,
        min: Option<i32>,
        max: Option<i32>,
        default: i32,
        getter: fn() -> i32,
        setter: fn(i32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I64 {
        info: EntityInfo,
        min: Option<i64>,
        max: Option<i64>,
        default: i64,
        getter: fn() -> i64,
        setter: fn(i64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    F32 {
        info: EntityInfo,
        min: Option<f32>,
        max: Option<f32>,
        default: f32,
        getter: fn() -> f32,
        setter: fn(f32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    F64 {
        info: EntityInfo,
        min: Option<f64>,
        max: Option<f64>,
        default: f64,
        getter: fn() -> f64,
        setter: fn(f64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Bool {
        info: EntityInfo,
        default: bool,
        getter: fn() -> bool,
        setter: fn(bool) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Enum {
        info: EntityInfo,
        variants: &'static [EnumVariant],
        default: u8,
        getter: fn() -> u8,
        setter: fn(u8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Bytes {
        info: EntityInfo,
        max_len: usize,
        getter: fn() -> &'static [u8],
        setter: fn(&[u8]) -> Result<(), ()>,
        instance: Option<u16>,
    },
}

impl SettingDescriptor {
    /// Get the common entity info for this setting
    pub const fn info(&self) -> &EntityInfo {
        match self {
            Self::U8 { info, .. } => info,
            Self::U16 { info, .. } => info,
            Self::U32 { info, .. } => info,
            Self::U64 { info, .. } => info,
            Self::I8 { info, .. } => info,
            Self::I16 { info, .. } => info,
            Self::I32 { info, .. } => info,
            Self::I64 { info, .. } => info,
            Self::F32 { info, .. } => info,
            Self::F64 { info, .. } => info,
            Self::Bool { info, .. } => info,
            Self::Enum { info, .. } => info,
            Self::Bytes { info, .. } => info,
        }
    }
}

/// Telemetry descriptor - read-only streaming data
#[derive(Clone, Copy)]
pub enum TelemetryDescriptor {
    U8 {
        info: EntityInfo,
        getter: fn() -> u8,
    },
    U16 {
        info: EntityInfo,
        getter: fn() -> u16,
    },
    U32 {
        info: EntityInfo,
        getter: fn() -> u32,
    },
    U64 {
        info: EntityInfo,
        getter: fn() -> u64,
    },
    I8 {
        info: EntityInfo,
        getter: fn() -> i8,
    },
    I16 {
        info: EntityInfo,
        getter: fn() -> i16,
    },
    I32 {
        info: EntityInfo,
        getter: fn() -> i32,
    },
    I64 {
        info: EntityInfo,
        getter: fn() -> i64,
    },
    F32 {
        info: EntityInfo,
        getter: fn() -> f32,
    },
    F64 {
        info: EntityInfo,
        getter: fn() -> f64,
    },
    Bool {
        info: EntityInfo,
        getter: fn() -> bool,
    },
}

impl TelemetryDescriptor {
    /// Get the common entity info for this telemetry
    pub const fn info(&self) -> &EntityInfo {
        match self {
            Self::U8 { info, .. } => info,
            Self::U16 { info, .. } => info,
            Self::U32 { info, .. } => info,
            Self::U64 { info, .. } => info,
            Self::I8 { info, .. } => info,
            Self::I16 { info, .. } => info,
            Self::I32 { info, .. } => info,
            Self::I64 { info, .. } => info,
            Self::F32 { info, .. } => info,
            Self::F64 { info, .. } => info,
            Self::Bool { info, .. } => info,
        }
    }
}

/// Command descriptor - write-only actions
#[derive(Clone, Copy)]
pub enum CommandDescriptor {
    NoArgs {
        info: EntityInfo,
        execute: fn() -> Result<(), ()>,
    },
    U8Args {
        info: EntityInfo,
        execute: fn(u8) -> Result<(), ()>,
    },
    U16Args {
        info: EntityInfo,
        execute: fn(u16) -> Result<(), ()>,
    },
    U32Args {
        info: EntityInfo,
        execute: fn(u32) -> Result<(), ()>,
    },
    BytesArgs {
        info: EntityInfo,
        max_len: usize,
        execute: fn(&[u8]) -> Result<(), ()>,
    },
}

impl CommandDescriptor {
    /// Get the common entity info for this command
    pub const fn info(&self) -> &EntityInfo {
        match self {
            Self::NoArgs { info, .. } => info,
            Self::U8Args { info, .. } => info,
            Self::U16Args { info, .. } => info,
            Self::U32Args { info, .. } => info,
            Self::BytesArgs { info, .. } => info,
        }
    }
}

/// Trait for types that can expose settings
pub trait ProtocolSettings {
    fn settings() -> &'static [SettingDescriptor];

    /// Get all settings in a specific group (empty string for root)
    fn settings_in_group(group: &str) -> impl Iterator<Item = &'static SettingDescriptor> {
        Self::settings()
            .iter()
            .filter(move |s| s.info().group == group)
    }

    /// Get all settings matching a group prefix (for nested groups)
    fn settings_with_prefix(prefix: &str) -> impl Iterator<Item = &'static SettingDescriptor> {
        Self::settings().iter().filter(move |s| {
            if prefix.is_empty() {
                true
            } else {
                s.info().group.starts_with(prefix)
            }
        })
    }

    /// Get a specific setting by ID
    fn setting_by_id(id: u16) -> Option<&'static SettingDescriptor> {
        Self::settings().iter().find(|s| s.info().id == id)
    }
}

/// Trait for types that can expose telemetry
pub trait ProtocolTelemetry {
    fn telemetry() -> &'static [TelemetryDescriptor];

    /// Get all telemetry in a specific group
    fn telemetry_in_group(group: &str) -> impl Iterator<Item = &'static TelemetryDescriptor> {
        Self::telemetry()
            .iter()
            .filter(move |t| t.info().group == group)
    }

    /// Get a specific telemetry by ID
    fn telemetry_by_id(id: u16) -> Option<&'static TelemetryDescriptor> {
        Self::telemetry().iter().find(|t| t.info().id == id)
    }
}

/// Trait for types that can expose commands
pub trait ProtocolCommands {
    fn commands() -> &'static [CommandDescriptor];

    /// Get a specific command by ID
    fn command_by_id(id: u16) -> Option<&'static CommandDescriptor> {
        Self::commands().iter().find(|c| c.info().id == id)
    }
}

/// Trait for enums that can be used in the protocol
pub trait ProtocolEnum {
    fn variants() -> &'static [EnumVariant];
}
