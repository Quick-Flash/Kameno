/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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

// ============================================================================
// Compact Descriptor System (Optimized for Memory)
// ============================================================================

/// Custom validator function signature
/// Takes base pointer, calculated offset, and value bytes
/// Returns Ok(()) if valid, Err with message if invalid
pub type ValidatorFn = fn(*const u8, u16, &[u8]) -> Result<(), &'static str>;

/// Group metadata - stores instance information
/// Groups can be instanced (arrays) or non-instanced (regular fields)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GroupInfo {
    /// Group name (for discovery)
    pub name: &'static str,
    
    /// Base offset where this group/array starts in parent struct
    /// For instanced: offset_of!(Parent, array_field)
    /// For non-instanced: 0 (field_offset is absolute)
    pub base_offset: u16,
    
    /// Stride between instances (size_of::<Element>())
    /// For instanced arrays: size of each array element
    /// For non-instanced: 0
    pub stride: u16,
    
    /// Number of instances (0 = not instanced, 1-255 = instance count)
    pub instance_count: u8,
    
    /// Group ID
    pub id: u8,
}

impl GroupInfo {
    /// Check if this group is instanced (has multiple copies)
    #[inline]
    pub const fn is_instanced(&self) -> bool {
        self.instance_count > 0
    }
}

/// Compact setting descriptor - optimized for minimal memory usage
/// Size: 28 bytes (vs 82 bytes for enum-based descriptor)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct CompactSettingDescriptor {
    /// Field name (for discovery/debugging)
    pub name: &'static str,
    
    /// Group ID (index into group table)
    pub group_id: u8,
    
    /// Packed flags: [type:4, has_max:1, has_min:1, readonly:1, reserved:1]
    pub flags: u8,
    
    /// Validator ID (0 = none, 1-255 = index in validator table)
    pub validator_id: u8,
    
    /// Offset of field within struct/instance
    /// For instanced: offset WITHIN instance struct
    /// For non-instanced: absolute offset in parent struct
    pub field_offset: u8,
    
    /// Min/max constraints (type-specific interpretation)
    /// Layout depends on type:
    /// - u8:  [min:1, max:1, unused:14]
    /// - u16: [min:2, max:2, unused:12]
    /// - u32: [min:4, max:4, unused:8]
    /// - u64: [min:8, max:8, unused:0]
    /// - f32: [min:4, max:4, unused:8]
    /// - f64: [min:8, max:8, unused:0]
    pub constraints: [u8; 16],
}

impl CompactSettingDescriptor {
    /// Extract data type from flags
    #[inline]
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
            _ => DataType::U8, // Fallback
        }
    }
    
    /// Check if this field has a minimum constraint
    #[inline]
    pub const fn has_min(&self) -> bool {
        (self.flags & 0b00000100) != 0
    }
    
    /// Check if this field has a maximum constraint
    #[inline]
    pub const fn has_max(&self) -> bool {
        (self.flags & 0b00001000) != 0
    }
    
    /// Check if this field is readonly
    #[inline]
    pub const fn is_readonly(&self) -> bool {
        (self.flags & 0b00000010) != 0
    }
    
    /// Check if this field has a custom validator
    #[inline]
    pub const fn has_validator(&self) -> bool {
        self.validator_id != 0
    }
    
    /// Get minimum constraint value for a specific type
    #[inline]
    pub fn get_min<T: Copy>(&self) -> T {
        unsafe {
            core::ptr::read(self.constraints.as_ptr() as *const T)
        }
    }
    
    /// Get maximum constraint value for a specific type
    #[inline]
    pub fn get_max<T: Copy>(&self) -> T {
        unsafe {
            let offset = core::mem::size_of::<T>();
            core::ptr::read(self.constraints.as_ptr().add(offset) as *const T)
        }
    }
    
    /// Get byte array length (for Bytes type)
    /// Length is stored in first 2 bytes of constraints array
    #[inline]
    pub fn get_bytes_length(&self) -> u16 {
        u16::from_le_bytes([self.constraints[0], self.constraints[1]])
    }
}

/// Calculate final offset for a field, handling instanced groups
#[inline]
pub fn calculate_offset(
    descriptor: &CompactSettingDescriptor,
    group_table: &[GroupInfo],
    instance: Option<u8>,
) -> u16 {
    let group = &group_table[descriptor.group_id as usize];
    
    if group.is_instanced() {
        // Instanced: base + (instance × stride) + field_offset
        let instance_id = instance.unwrap_or(0);
        if instance_id >= group.instance_count {
            panic!("instance out of bounds");
        }
        group.base_offset + (instance_id as u16 * group.stride) + descriptor.field_offset as u16
    } else {
        // Non-instanced: field_offset is absolute
        descriptor.field_offset as u16
    }
}

/// Validate a value against descriptor constraints
pub fn validate_constraints<T: Copy + PartialOrd>(
    descriptor: &CompactSettingDescriptor,
    value: T,
) -> Result<(), &'static str> {
    if descriptor.has_min() {
        let min = descriptor.get_min::<T>();
        if value < min {
            return Err("value below minimum");
        }
    }
    
    if descriptor.has_max() {
        let max = descriptor.get_max::<T>();
        if value > max {
            return Err("value above maximum");
        }
    }
    
    Ok(())
}

/// Get a setting value using compact descriptor
/// 
/// # Safety
/// - base_ptr must point to a valid struct instance
/// - offset must be valid within the struct
/// - T must match the actual field type
#[inline]
pub unsafe fn get_setting<T: Copy>(
    base_ptr: *const u8,
    descriptor: &CompactSettingDescriptor,
    group_table: &[GroupInfo],
    instance: Option<u8>,
) -> T {
    let offset = calculate_offset(descriptor, group_table, instance);
    unsafe {
        let field_ptr = base_ptr.add(offset as usize);
        *(field_ptr as *const T)
    }
}

/// Set a setting value using compact descriptor with validation
/// 
/// # Safety
/// - base_ptr must point to a valid struct instance
/// - offset must be valid within the struct
/// - T must match the actual field type
pub unsafe fn set_setting<T: Copy + PartialOrd>(
    base_ptr: *mut u8,
    descriptor: &CompactSettingDescriptor,
    group_table: &[GroupInfo],
    validator_table: &[ValidatorFn],
    instance: Option<u8>,
    value: T,
) -> Result<(), &'static str> {
    // Standard constraint validation
    validate_constraints(descriptor, value)?;
    
    // Custom validator if present
    if descriptor.has_validator() {
        let validator = validator_table[descriptor.validator_id as usize - 1];
        let offset = calculate_offset(descriptor, group_table, instance);
        let value_bytes = unsafe {
            core::slice::from_raw_parts(
                &value as *const T as *const u8,
                core::mem::size_of::<T>(),
            )
        };
        validator(base_ptr as *const u8, offset, value_bytes)?;
    }
    
    // Write value
    let offset = calculate_offset(descriptor, group_table, instance);
    unsafe {
        let field_ptr = base_ptr.add(offset as usize);
        *(field_ptr as *mut T) = value;
    }
    
    Ok(())
}

// ============================================================================
// Original Descriptor System (Legacy, will be deprecated)
// ============================================================================

/// Setting descriptor - mutable configuration values
#[derive(Clone)]
pub enum SettingDescriptor {
    U8 {
        info: EntityInfo,
        min: Option<u8>,
        max: Option<u8>,
        default: u8,
        getter: fn(Option<u16>) -> u8,
        setter: fn(Option<u16>, u8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U16 {
        info: EntityInfo,
        min: Option<u16>,
        max: Option<u16>,
        default: u16,
        getter: fn(Option<u16>) -> u16,
        setter: fn(Option<u16>, u16) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U32 {
        info: EntityInfo,
        min: Option<u32>,
        max: Option<u32>,
        default: u32,
        getter: fn(Option<u16>) -> u32,
        setter: fn(Option<u16>, u32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    U64 {
        info: EntityInfo,
        min: Option<u64>,
        max: Option<u64>,
        default: u64,
        getter: fn(Option<u16>) -> u64,
        setter: fn(Option<u16>, u64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I8 {
        info: EntityInfo,
        min: Option<i8>,
        max: Option<i8>,
        default: i8,
        getter: fn(Option<u16>) -> i8,
        setter: fn(Option<u16>, i8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I16 {
        info: EntityInfo,
        min: Option<i16>,
        max: Option<i16>,
        default: i16,
        getter: fn(Option<u16>) -> i16,
        setter: fn(Option<u16>, i16) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I32 {
        info: EntityInfo,
        min: Option<i32>,
        max: Option<i32>,
        default: i32,
        getter: fn(Option<u16>) -> i32,
        setter: fn(Option<u16>, i32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    I64 {
        info: EntityInfo,
        min: Option<i64>,
        max: Option<i64>,
        default: i64,
        getter: fn(Option<u16>) -> i64,
        setter: fn(Option<u16>, i64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    F32 {
        info: EntityInfo,
        min: Option<f32>,
        max: Option<f32>,
        default: f32,
        getter: fn(Option<u16>) -> f32,
        setter: fn(Option<u16>, f32) -> Result<(), ()>,
        instance: Option<u16>,
    },
    F64 {
        info: EntityInfo,
        min: Option<f64>,
        max: Option<f64>,
        default: f64,
        getter: fn(Option<u16>) -> f64,
        setter: fn(Option<u16>, f64) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Bool {
        info: EntityInfo,
        default: bool,
        getter: fn(Option<u16>) -> bool,
        setter: fn(Option<u16>, bool) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Enum {
        info: EntityInfo,
        variants: &'static [EnumVariant],
        default: u8,
        getter: fn(Option<u16>) -> u8,
        setter: fn(Option<u16>, u8) -> Result<(), ()>,
        instance: Option<u16>,
    },
    Bytes {
        info: EntityInfo,
        max_len: usize,
        getter: fn(Option<u16>) -> &'static [u8],
        setter: fn(Option<u16>, &[u8]) -> Result<(), ()>,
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

    /// Validate and set a value from bytes
    ///
    /// This validates the value against min/max constraints BEFORE calling the setter.
    /// Use this in protocol handlers to ensure incoming values are valid.
    pub fn validate_and_set(&self, instance: Option<u16>, bytes: &[u8]) -> Result<(), ()> {
        match self {
            Self::U8 {
                min, max, setter, ..
            } => {
                let value = bytes.first().copied().ok_or(())?;

                // Validate against constraints
                if let Some(min) = min {
                    if value < *min {
                        return Err(()); // Below minimum
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(()); // Above maximum
                    }
                }

                // Call setter with validated value
                setter(instance, value)
            }
            Self::U16 {
                min, max, setter, ..
            } => {
                let value =
                    u16::from_le_bytes(bytes.get(..2).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::U32 {
                min, max, setter, ..
            } => {
                let value =
                    u32::from_le_bytes(bytes.get(..4).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::U64 {
                min, max, setter, ..
            } => {
                let value =
                    u64::from_le_bytes(bytes.get(..8).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::I8 {
                min, max, setter, ..
            } => {
                let value = bytes.first().copied().ok_or(())? as i8;

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::I16 {
                min, max, setter, ..
            } => {
                let value =
                    i16::from_le_bytes(bytes.get(..2).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::I32 {
                min, max, setter, ..
            } => {
                let value =
                    i32::from_le_bytes(bytes.get(..4).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::I64 {
                min, max, setter, ..
            } => {
                let value =
                    i64::from_le_bytes(bytes.get(..8).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::F32 {
                min, max, setter, ..
            } => {
                let value =
                    f32::from_le_bytes(bytes.get(..4).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::F64 {
                min, max, setter, ..
            } => {
                let value =
                    f64::from_le_bytes(bytes.get(..8).ok_or(())?.try_into().map_err(|_| ())?);

                if let Some(min) = min {
                    if value < *min {
                        return Err(());
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(());
                    }
                }

                setter(instance, value)
            }
            Self::Bool { setter, .. } => {
                let value = bytes.first().copied().ok_or(())? != 0;
                setter(instance, value)
            }
            Self::Enum {
                variants, setter, ..
            } => {
                let value = bytes.first().copied().ok_or(())?;

                // Validate enum variant is in range
                if value >= variants.len() as u8 {
                    return Err(()); // Invalid variant
                }

                setter(instance, value)
            }
            Self::Bytes {
                max_len, setter, ..
            } => {
                // Validate length
                if bytes.len() > *max_len {
                    return Err(()); // Too long
                }

                setter(instance, bytes)
            }
        }
    }

    /// Get a value by calling the getter
    ///
    /// Use this in protocol handlers to read current value.
    pub fn get_value(&self, instance: Option<u16>) -> EntityValue {
        match self {
            Self::U8 { getter, .. } => EntityValue::U8(getter(instance)),
            Self::U16 { getter, .. } => EntityValue::U16(getter(instance)),
            Self::U32 { getter, .. } => EntityValue::U32(getter(instance)),
            Self::U64 { getter, .. } => EntityValue::U64(getter(instance)),
            Self::I8 { getter, .. } => EntityValue::I8(getter(instance)),
            Self::I16 { getter, .. } => EntityValue::I16(getter(instance)),
            Self::I32 { getter, .. } => EntityValue::I32(getter(instance)),
            Self::I64 { getter, .. } => EntityValue::I64(getter(instance)),
            Self::F32 { getter, .. } => EntityValue::F32(getter(instance)),
            Self::F64 { getter, .. } => EntityValue::F64(getter(instance)),
            Self::Bool { getter, .. } => EntityValue::Bool(getter(instance)),
            Self::Enum { getter, .. } => EntityValue::Enum(getter(instance)),
            Self::Bytes { getter, .. } => EntityValue::Bytes(getter(instance)),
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
    Bytes {
        info: EntityInfo,
        max_len: usize,
        getter: fn() -> &'static [u8],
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
            Self::Bytes { info, .. } => info,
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
    /// Number of setting descriptors (including nested expansion)
    const DESCRIPTOR_COUNT: usize;
    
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
    
    /// Get compact descriptors (optimized memory layout)
    /// Default returns empty slice for types using legacy descriptors
    fn compact_settings() -> &'static [CompactSettingDescriptor] {
        &[]
    }
    
    /// Get group table for compact descriptors
    /// Default returns empty slice for types using legacy descriptors
    fn compact_groups() -> &'static [GroupInfo] {
        &[]
    }
}

/// Trait for types that can expose telemetry
pub trait ProtocolTelemetry {
    /// Number of telemetry descriptors (including nested expansion)
    const DESCRIPTOR_COUNT: usize;
    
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
    /// Number of command descriptors (including nested expansion)
    const DESCRIPTOR_COUNT: usize;
    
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
