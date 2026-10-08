/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;

pub const MAX_ENTITY_NAME_LEN: usize = 64;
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
    #[no_panic]
    pub const fn size(&self) -> Option<usize> {
        match self {
            DataType::U8 | DataType::I8 | DataType::Bool | DataType::Enum => Some(1),
            DataType::U16 | DataType::I16 => Some(2),
            DataType::U32 | DataType::I32 | DataType::F32 => Some(4),
            DataType::U64 | DataType::I64 | DataType::F64 => Some(8),
            DataType::Bytes => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumVariant {
    pub value: u8,
    pub name: &'static str,
}

/// Zero-copy value representation for protocol responses.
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
    #[no_panic]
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

    #[no_panic]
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

// ============================================================================
// Compact Setting Descriptor
// ============================================================================

/// flags byte layout: [data_type:4 | has_max:1 | has_min:1 | readonly:1 | utf8:1]
pub const FLAG_UTF8: u8 = 0b0000_0001;
pub const FLAG_READONLY: u8 = 0b0000_0010;
pub const FLAG_HAS_MIN: u8 = 0b0000_0100;
pub const FLAG_HAS_MAX: u8 = 0b0000_1000;

/// constraints layout depends on DataType:
///   u8/i8/Enum : [min:1, max:1, unused:14]
///   u16/i16    : [min:2, max:2, unused:12]
///   u32/i32/f32: [min:4, max:4, unused:8]
///   u64/i64/f64: [min:8, max:8, unused:0]
///   Bytes      : [len:2, unused:14]
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SettingDescriptor {
    /// Globally unique protocol ID for this setting.
    pub id: u16,

    /// Human-readable name; dot-qualified for nested fields (e.g. "io_config.ui.left.pin").
    pub name: &'static str,

    /// Index into the entity group table — identifies which root struct owns this field.
    pub entity_group: u8,

    /// Packed flags: [data_type:4 | has_max:1 | has_min:1 | readonly:1 | reserved:1]
    pub flags: u8,

    /// Byte offset of this field within its entity struct. u16 allows structs up to 65535 bytes.
    pub field_offset: u16,

    /// Packed min/max constraints; layout is type-dependent (see above).
    pub constraints: [u8; 16],

    /// Variant table for Enum fields; None for all other types.
    pub enum_variants: Option<&'static [EnumVariant]>,
}

impl SettingDescriptor {
    #[inline]
    #[no_panic]
    pub const fn data_type(&self) -> DataType {
        match (self.flags >> 4) & 0x0F {
            0 => DataType::U8,
            1 => DataType::U16,
            2 => DataType::U32,
            3 => DataType::U64,
            4 => DataType::I8,
            5 => DataType::I16,
            6 => DataType::I32,
            7 => DataType::I64,
            8 => DataType::F32,
            9 => DataType::F64,
            10 => DataType::Bool,
            11 => DataType::Enum,
            12 => DataType::Bytes,
            _ => DataType::U8,
        }
    }

    #[inline]
    #[no_panic]
    pub const fn is_utf8(&self) -> bool {
        (self.flags & FLAG_UTF8) != 0
    }

    #[inline]
    #[no_panic]
    pub const fn is_readonly(&self) -> bool {
        (self.flags & FLAG_READONLY) != 0
    }
    #[inline]
    #[no_panic]
    pub const fn has_min(&self) -> bool {
        (self.flags & FLAG_HAS_MIN) != 0
    }
    #[inline]
    #[no_panic]
    pub const fn has_max(&self) -> bool {
        (self.flags & FLAG_HAS_MAX) != 0
    }

    /// For Bytes fields: declared byte-array length stored in constraints[0..2].
    #[inline]
    #[no_panic]
    pub fn bytes_len(&self) -> u16 {
        u16::from_le_bytes([self.constraints[0], self.constraints[1]])
    }

    /// Validate raw bytes against this descriptor's constraints.
    /// Returns Err if the value violates readonly, range, or enum membership.
    #[no_panic]
    pub fn validate_bytes(&self, bytes: &[u8]) -> Result<(), &'static str> {
        if self.is_readonly() {
            return Err("read-only field");
        }

        match self.data_type() {
            DataType::U8 | DataType::Bool => {
                let v = *bytes.first().ok_or("too short")?;
                if self.has_min() && v < self.constraints[0] {
                    return Err("below minimum");
                }
                if self.has_max() && v > self.constraints[1] {
                    return Err("above maximum");
                }
            }
            DataType::I8 => {
                let v = *bytes.first().ok_or("too short")? as i8;
                if self.has_min() && v < self.constraints[0] as i8 {
                    return Err("below minimum");
                }
                if self.has_max() && v > self.constraints[1] as i8 {
                    return Err("above maximum");
                }
            }
            DataType::U16 => {
                if bytes.len() < 2 {
                    return Err("too short");
                }
                let v = u16::from_le_bytes([bytes[0], bytes[1]]);
                if self.has_min() {
                    let min = u16::from_le_bytes([self.constraints[0], self.constraints[1]]);
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = u16::from_le_bytes([self.constraints[2], self.constraints[3]]);
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::I16 => {
                if bytes.len() < 2 {
                    return Err("too short");
                }
                let v = i16::from_le_bytes([bytes[0], bytes[1]]);
                if self.has_min() {
                    let min = i16::from_le_bytes([self.constraints[0], self.constraints[1]]);
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = i16::from_le_bytes([self.constraints[2], self.constraints[3]]);
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::U32 => {
                if bytes.len() < 4 {
                    return Err("too short");
                }
                let v = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if self.has_min() {
                    let min = u32::from_le_bytes(self.constraints[..4].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = u32::from_le_bytes(self.constraints[4..8].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::I32 => {
                if bytes.len() < 4 {
                    return Err("too short");
                }
                let v = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if self.has_min() {
                    let min = i32::from_le_bytes(self.constraints[..4].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = i32::from_le_bytes(self.constraints[4..8].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::U64 => {
                if bytes.len() < 8 {
                    return Err("too short");
                }
                let v = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                if self.has_min() {
                    let min = u64::from_le_bytes(self.constraints[..8].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = u64::from_le_bytes(self.constraints[8..16].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::I64 => {
                if bytes.len() < 8 {
                    return Err("too short");
                }
                let v = i64::from_le_bytes(bytes[..8].try_into().unwrap());
                if self.has_min() {
                    let min = i64::from_le_bytes(self.constraints[..8].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = i64::from_le_bytes(self.constraints[8..16].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::F32 => {
                if bytes.len() < 4 {
                    return Err("too short");
                }
                let v = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if !v.is_finite() {
                    return Err("non-finite value");
                }
                if self.has_min() {
                    let min = f32::from_le_bytes(self.constraints[..4].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = f32::from_le_bytes(self.constraints[4..8].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::F64 => {
                if bytes.len() < 8 {
                    return Err("too short");
                }
                let v = f64::from_le_bytes(bytes[..8].try_into().unwrap());
                if !v.is_finite() {
                    return Err("non-finite value");
                }
                if self.has_min() {
                    let min = f64::from_le_bytes(self.constraints[..8].try_into().unwrap());
                    if v < min {
                        return Err("below minimum");
                    }
                }
                if self.has_max() {
                    let max = f64::from_le_bytes(self.constraints[8..16].try_into().unwrap());
                    if v > max {
                        return Err("above maximum");
                    }
                }
            }
            DataType::Enum => {
                let byte = *bytes.first().ok_or("too short")?;
                let variants = self.enum_variants.ok_or("enum has no variant table")?;
                if !variants.iter().any(|v| v.value == byte) {
                    return Err("invalid enum variant");
                }
            }
            DataType::Bytes => {
                let max_len = self.bytes_len() as usize;
                if bytes.len() > max_len {
                    return Err("bytes too long");
                }
                if self.is_utf8() && core::str::from_utf8(bytes).is_err() {
                    return Err("invalid UTF-8");
                }
            }
        }

        Ok(())
    }
}

// ============================================================================
// Group metadata (for schema discovery)
// ============================================================================

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GroupInfo {
    pub name: &'static str,
    pub base_offset: u16,
    pub stride: u16,
    pub instance_count: u8,
    pub id: u8,
}

impl GroupInfo {
    #[inline]
    #[no_panic]
    pub const fn is_instanced(&self) -> bool {
        self.instance_count > 0
    }
}

// ============================================================================
// ProtocolSettings trait
// ============================================================================

pub trait ProtocolSettings {
    const DESCRIPTOR_COUNT: usize;
    fn settings() -> &'static [SettingDescriptor];
    fn groups() -> &'static [GroupInfo];
    #[no_panic]
    fn validators() -> &'static [ValidatorFn] {
        &[]
    }
}

pub type ValidatorFn = fn(*const u8, u16, &[u8]) -> Result<(), &'static str>;

// ============================================================================
// ProtocolEnum trait (for #[repr(u8)] enums used as settings)
// ============================================================================

pub trait ProtocolEnum {
    const VARIANTS: &'static [EnumVariant];
}
