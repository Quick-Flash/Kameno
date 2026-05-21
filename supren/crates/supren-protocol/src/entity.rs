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

// EntityFlags removed - was part of legacy descriptor system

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
    
    /// Stride between instances (`size_of::<Element>()`)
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

/// Setting descriptor - optimized for minimal memory usage
/// Size: 28 bytes (vs 82 bytes for legacy enum-based descriptor)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SettingDescriptor {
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

impl SettingDescriptor {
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
    descriptor: &SettingDescriptor,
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
    descriptor: &SettingDescriptor,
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
    descriptor: &SettingDescriptor,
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
    descriptor: &SettingDescriptor,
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

/// Trait for types that can expose settings
pub trait ProtocolSettings {
    /// Number of setting descriptors
    const DESCRIPTOR_COUNT: usize;
    
    /// Get setting descriptors
    fn settings() -> &'static [SettingDescriptor];
    
    /// Get group table (for instanced arrays and nested structs)
    fn groups() -> &'static [GroupInfo];
    
    /// Get validator function table
    /// Validators are indexed by validator_id (1-based, 0 = no validator)
    /// Returns empty slice if no validators defined
    fn validators() -> &'static [ValidatorFn] {
        &[]
    }
}

/// Trait for enums that can be used in the protocol
pub trait ProtocolEnum {
    fn variants() -> &'static [EnumVariant];
}
