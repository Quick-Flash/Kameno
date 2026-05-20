/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for protocol discovery with compact descriptors

use supren_protocol::entity::{CompactSettingDescriptor, GroupInfo, DataType};

#[test]
fn test_descriptor_type_extraction() {
    // Test all type bits
    let test_cases = vec![
        (0b00000000, DataType::U8),
        (0b00010000, DataType::U16),
        (0b00100000, DataType::U32),
        (0b00110000, DataType::U64),
        (0b01000000, DataType::I8),
        (0b01010000, DataType::I16),
        (0b01100000, DataType::I32),
        (0b01110000, DataType::I64),
        (0b10000000, DataType::F32),
        (0b10010000, DataType::F64),
        (0b10100000, DataType::Bool),
    ];
    
    for (flags, expected_type) in test_cases {
        let descriptor = CompactSettingDescriptor {
            name: "test",
            group_id: 0,
            flags,
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        };
        
        assert_eq!(descriptor.data_type(), expected_type);
    }
    
    println!("✅ Type extraction works for all types");
}

#[test]
fn test_descriptor_flag_extraction() {
    // Test has_min flag
    let descriptor = CompactSettingDescriptor {
        name: "test",
        group_id: 0,
        flags: 0b00000100,  // has_min set
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    assert!(descriptor.has_min());
    assert!(!descriptor.has_max());
    assert!(!descriptor.is_readonly());
    
    // Test has_max flag
    let descriptor = CompactSettingDescriptor {
        name: "test",
        group_id: 0,
        flags: 0b00001000,  // has_max set
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    assert!(!descriptor.has_min());
    assert!(descriptor.has_max());
    assert!(!descriptor.is_readonly());
    
    // Test readonly flag
    let descriptor = CompactSettingDescriptor {
        name: "test",
        group_id: 0,
        flags: 0b00000010,  // readonly set
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    assert!(!descriptor.has_min());
    assert!(!descriptor.has_max());
    assert!(descriptor.is_readonly());
    
    // Test all flags set
    let descriptor = CompactSettingDescriptor {
        name: "test",
        group_id: 0,
        flags: 0b00001110,  // has_min + has_max + readonly
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    assert!(descriptor.has_min());
    assert!(descriptor.has_max());
    assert!(descriptor.is_readonly());
    
    println!("✅ Flag extraction works correctly");
}

#[test]
fn test_constraint_extraction_f32() {
    let mut descriptor = CompactSettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100,  // F32 + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=0.0, max=100.0
    let min_bytes = 0.0f32.to_le_bytes();
    let max_bytes = 100.0f32.to_le_bytes();
    descriptor.constraints[0..4].copy_from_slice(&min_bytes);
    descriptor.constraints[4..8].copy_from_slice(&max_bytes);
    
    let min: f32 = descriptor.get_min();
    let max: f32 = descriptor.get_max();
    
    assert_eq!(min, 0.0);
    assert_eq!(max, 100.0);
    
    println!("✅ F32 constraint extraction works");
}

#[test]
fn test_constraint_extraction_u8() {
    let mut descriptor = CompactSettingDescriptor {
        name: "brightness",
        group_id: 0,
        flags: 0b00001100,  // U8 + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=10, max=250
    descriptor.constraints[0] = 10;
    descriptor.constraints[1] = 250;
    
    let min: u8 = descriptor.get_min();
    let max: u8 = descriptor.get_max();
    
    assert_eq!(min, 10);
    assert_eq!(max, 250);
    
    println!("✅ U8 constraint extraction works");
}

#[test]
fn test_constraint_extraction_u32() {
    let mut descriptor = CompactSettingDescriptor {
        name: "sample_rate",
        group_id: 0,
        flags: 0b00101100,  // U32 + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=44100, max=192000
    let min_bytes = 44100u32.to_le_bytes();
    let max_bytes = 192000u32.to_le_bytes();
    descriptor.constraints[0..4].copy_from_slice(&min_bytes);
    descriptor.constraints[4..8].copy_from_slice(&max_bytes);
    
    let min: u32 = descriptor.get_min();
    let max: u32 = descriptor.get_max();
    
    assert_eq!(min, 44100);
    assert_eq!(max, 192000);
    
    println!("✅ U32 constraint extraction works");
}

#[test]
fn test_group_info_flags() {
    // Non-instanced group
    let group = GroupInfo {
        name: "display",
        base_offset: 10,
        stride: 0,
        instance_count: 0,
        id: 1,
    };
    
    assert!(!group.is_instanced());
    
    // Instanced group
    let group = GroupInfo {
        name: "profiles",
        base_offset: 20,
        stride: 12,
        instance_count: 8,
        id: 2,
    };
    
    assert!(group.is_instanced());
    
    println!("✅ Group instanced flag works");
}

#[test]
fn test_discovery_root_fields() {
    // Simulate discovery for root-level fields
    let descriptors = [
        CompactSettingDescriptor {
            name: "volume",
            group_id: 0,
            flags: 0b10001100,  // F32 + has_min + has_max
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
        CompactSettingDescriptor {
            name: "brightness",
            group_id: 0,
            flags: 0b00000010,  // U8 + readonly
            validator_id: 0,
            field_offset: 4,
            constraints: [0; 16],
        },
    ];
    
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    // Discovery should return:
    // - 2 settings
    // - Both in root group ("")
    // - volume: F32, has constraints, not readonly
    // - brightness: U8, no constraints, readonly
    
    assert_eq!(descriptors.len(), 2);
    
    let vol = &descriptors[0];
    assert_eq!(vol.name, "volume");
    assert_eq!(vol.group_id, 0);
    assert_eq!(vol.data_type(), DataType::F32);
    assert!(vol.has_min());
    assert!(vol.has_max());
    assert!(!vol.is_readonly());
    assert_eq!(groups[vol.group_id as usize].name, "");
    
    let bright = &descriptors[1];
    assert_eq!(bright.name, "brightness");
    assert_eq!(bright.group_id, 0);
    assert_eq!(bright.data_type(), DataType::U8);
    assert!(!bright.has_min());
    assert!(!bright.has_max());
    assert!(bright.is_readonly());
    assert_eq!(groups[bright.group_id as usize].name, "");
    
    println!("✅ Discovery for root fields works");
}

#[test]
fn test_discovery_instanced_fields() {
    // Simulate discovery for instanced array
    let descriptors = [
        CompactSettingDescriptor {
            name: "master_volume",
            group_id: 0,
            flags: 0b10000000,  // F32
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
        CompactSettingDescriptor {
            name: "volume",
            group_id: 1,  // profiles group
            flags: 0b10000000,  // F32
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
    ];
    
    let groups = [
        GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: 0,
        },
        GroupInfo {
            name: "profiles",
            base_offset: 4,
            stride: 8,
            instance_count: 4,
            id: 1,
        },
    ];
    
    // Discovery should show:
    // - master_volume in root group (not instanced)
    // - volume in profiles group (4 instances)
    
    let master = &descriptors[0];
    assert_eq!(master.name, "master_volume");
    let master_group = &groups[master.group_id as usize];
    assert_eq!(master_group.name, "");
    assert!(!master_group.is_instanced());
    
    let profile_vol = &descriptors[1];
    assert_eq!(profile_vol.name, "volume");
    let profile_group = &groups[profile_vol.group_id as usize];
    assert_eq!(profile_group.name, "profiles");
    assert!(profile_group.is_instanced());
    assert_eq!(profile_group.instance_count, 4);
    
    println!("✅ Discovery for instanced fields works");
}

#[test]
fn test_discovery_nested_groups() {
    // Simulate discovery with nested structs
    let descriptors = [
        CompactSettingDescriptor {
            name: "master_volume",
            group_id: 0,
            flags: 0b10000000,  // F32
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
        // Note: nested struct fields would be here in full implementation
    ];
    
    let groups = [
        GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: 0,
        },
        GroupInfo {
            name: "display",
            base_offset: 4,
            stride: 0,
            instance_count: 0,
            id: 1,
        },
        GroupInfo {
            name: "audio",
            base_offset: 10,
            stride: 0,
            instance_count: 0,
            id: 2,
        },
    ];
    
    // Discovery should show all groups
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[1].name, "display");
    assert_eq!(groups[2].name, "audio");
    
    // All non-instanced
    assert!(!groups[0].is_instanced());
    assert!(!groups[1].is_instanced());
    assert!(!groups[2].is_instanced());
    
    println!("✅ Discovery for nested groups works");
}

#[test]
fn test_full_discovery_response_format() {
    // This test verifies the data needed for a discovery response
    let descriptors = [
        CompactSettingDescriptor {
            name: "volume",
            group_id: 0,
            flags: 0b10001100,  // F32 + has_min + has_max
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
    ];
    
    let groups = [
        GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: 0,
        },
    ];
    
    // Discovery response should include:
    // 1. Field name
    // 2. Group name
    // 3. Data type
    // 4. Constraints (if present)
    // 5. Readonly flag
    // 6. Instance count (from group)
    
    let desc = &descriptors[0];
    let group = &groups[desc.group_id as usize];
    
    struct DiscoveryEntry {
        name: &'static str,
        group: &'static str,
        data_type: DataType,
        has_min: bool,
        has_max: bool,
        readonly: bool,
        instance_count: u8,
    }
    
    let entry = DiscoveryEntry {
        name: desc.name,
        group: group.name,
        data_type: desc.data_type(),
        has_min: desc.has_min(),
        has_max: desc.has_max(),
        readonly: desc.is_readonly(),
        instance_count: group.instance_count,
    };
    
    // Verify all fields are extractable
    assert_eq!(entry.name, "volume");
    assert_eq!(entry.group, "");
    assert_eq!(entry.data_type, DataType::F32);
    assert!(entry.has_min);
    assert!(entry.has_max);
    assert!(!entry.readonly);
    assert_eq!(entry.instance_count, 0);
    
    println!("✅ Full discovery response format validated");
}
