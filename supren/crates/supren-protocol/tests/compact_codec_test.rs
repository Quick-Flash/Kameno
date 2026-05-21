/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for codec integration with compact descriptors
//! This tests encoding/decoding protocol messages using compact descriptors

use supren_protocol::entity::{set_setting, get_setting, SettingDescriptor, GroupInfo, DataType};

// Test struct
#[repr(C)]
struct TestSettings {
    pub volume: f32,
    pub brightness: u8,
    _pad: [u8; 3],
}

#[test]
fn test_encode_f32_value() {
    let value = 75.5f32;
    let bytes = value.to_le_bytes();
    
    // Verify encoding
    assert_eq!(bytes.len(), 4);
    
    // Decode and verify
    let decoded = f32::from_le_bytes(bytes);
    assert_eq!(decoded, 75.5);
    
    println!("✅ F32 encoding/decoding works");
}

#[test]
fn test_encode_u8_value() {
    let value = 200u8;
    let bytes = [value];
    
    // Decode and verify
    let decoded = bytes[0];
    assert_eq!(decoded, 200);
    
    println!("✅ U8 encoding/decoding works");
}

#[test]
fn test_encode_u32_value() {
    let value = 48000u32;
    let bytes = value.to_le_bytes();
    
    // Verify encoding
    assert_eq!(bytes.len(), 4);
    
    // Decode and verify
    let decoded = u32::from_le_bytes(bytes);
    assert_eq!(decoded, 48000);
    
    println!("✅ U32 encoding/decoding works");
}

#[test]
fn test_set_from_bytes_f32() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        _pad: [0; 3],
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10000000,  // F32
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Simulate receiving bytes from protocol
    let value_bytes = 85.5f32.to_le_bytes();
    let value = f32::from_le_bytes(value_bytes);
    
    // Set using compact descriptor
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            value,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.volume, 85.5);
    
    println!("✅ Set from bytes (F32) works");
}

#[test]
fn test_get_to_bytes_f32() {
    let settings = TestSettings {
        volume: 92.3,
        brightness: 0,
        _pad: [0; 3],
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10000000,  // F32
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    // Get using compact descriptor
    let value: f32 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            None,
        )
    };
    
    // Encode to bytes for transmission
    let bytes = value.to_le_bytes();
    
    // Verify bytes encode correctly
    let decoded = f32::from_le_bytes(bytes);
    assert_eq!(decoded, 92.3);
    
    println!("✅ Get to bytes (F32) works");
}

#[test]
fn test_set_from_bytes_u8() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        _pad: [0; 3],
    };
    
    let descriptor = SettingDescriptor {
        name: "brightness",
        group_id: 0,
        flags: 0b00000000,  // U8
        validator_id: 0,
        field_offset: 4,
        constraints: [0; 16],
    };
    
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Simulate receiving byte from protocol
    let value = 180u8;
    
    // Set using compact descriptor
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            value,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.brightness, 180);
    
    println!("✅ Set from bytes (U8) works");
}

#[test]
fn test_type_based_decoding() {
    // Simulate decoding based on descriptor type
    let test_cases = vec![
        (DataType::U8, vec![42u8], 42u8 as u64),
        (DataType::U16, 1000u16.to_le_bytes().to_vec(), 1000u64),
        (DataType::U32, 50000u32.to_le_bytes().to_vec(), 50000u64),
    ];
    
    for (data_type, bytes, expected) in test_cases {
        let decoded = match data_type {
            DataType::U8 => bytes[0] as u64,
            DataType::U16 => u16::from_le_bytes([bytes[0], bytes[1]]) as u64,
            DataType::U32 => u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64,
            _ => 0,
        };
        
        assert_eq!(decoded, expected);
    }
    
    println!("✅ Type-based decoding works");
}

#[test]
fn test_instanced_codec() {
    #[repr(C)]
    struct InstancedSettings {
        pub master: f32,
        pub profiles: [Profile; 2],
    }
    
    #[repr(C)]
    struct Profile {
        pub volume: f32,
        pub enabled: bool,
        _pad: [u8; 3],
    }
    
    let mut settings = InstancedSettings {
        master: 100.0,
        profiles: [
            Profile { volume: 50.0, enabled: true, _pad: [0; 3] },
            Profile { volume: 60.0, enabled: false, _pad: [0; 3] },
        ],
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 1,
        flags: 0b10000000,  // F32
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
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
            instance_count: 2,
            id: 1,
        },
    ];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Simulate protocol: SET profiles[1].volume = 75.0
    let value_bytes = 75.0f32.to_le_bytes();
    let value = f32::from_le_bytes(value_bytes);
    
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            Some(1),  // Instance 1
            value,
        ).expect("set should succeed");
    }
    
    // Verify
    assert_eq!(settings.profiles[0].volume, 50.0, "Instance 0 unchanged");
    assert_eq!(settings.profiles[1].volume, 75.0, "Instance 1 updated");
    
    // Simulate protocol: GET profiles[0].volume
    let read_value: f32 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            Some(0),
        )
    };
    
    let response_bytes = read_value.to_le_bytes();
    let decoded = f32::from_le_bytes(response_bytes);
    assert_eq!(decoded, 50.0);
    
    println!("✅ Instanced codec works");
}

#[test]
fn test_constraint_validation_in_codec() {
    let mut settings = TestSettings {
        volume: 50.0,
        brightness: 100,
        _pad: [0; 3],
    };
    
    let mut descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100,  // F32 + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Set constraints: min=0.0, max=100.0
    let min_bytes = 0.0f32.to_le_bytes();
    let max_bytes = 100.0f32.to_le_bytes();
    descriptor.constraints[0..4].copy_from_slice(&min_bytes);
    descriptor.constraints[4..8].copy_from_slice(&max_bytes);
    
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Try to set invalid value (out of range)
    let invalid_bytes = 150.0f32.to_le_bytes();
    let invalid_value = f32::from_le_bytes(invalid_bytes);
    
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            invalid_value,
        )
    };
    
    // Should reject
    assert!(result.is_err());
    assert_eq!(settings.volume, 50.0, "Value should not change");
    
    // Try to set valid value
    let valid_bytes = 75.0f32.to_le_bytes();
    let valid_value = f32::from_le_bytes(valid_bytes);
    
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            valid_value,
        )
    };
    
    // Should accept
    assert!(result.is_ok());
    assert_eq!(settings.volume, 75.0);
    
    println!("✅ Constraint validation in codec works");
}

#[test]
fn test_protocol_message_simulation() {
    // Simulate a complete protocol exchange
    let mut settings = TestSettings {
        volume: 50.0,
        brightness: 100,
        _pad: [0; 3],
    };
    
    let descriptors = [
        SettingDescriptor {
            name: "volume",
            group_id: 0,
            flags: 0b10000000,  // F32
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
        SettingDescriptor {
            name: "brightness",
            group_id: 0,
            flags: 0b00000000,  // U8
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
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Message 1: SET volume = 80.0
    // Protocol would send: [descriptor_id: u16, value_bytes: [u8; 4]]
    let descriptor_id = 0u16;
    let value_bytes = 80.0f32.to_le_bytes();
    let value = f32::from_le_bytes(value_bytes);
    
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptors[descriptor_id as usize],
            &groups,
            validators,
            None,
            value,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.volume, 80.0);
    
    // Message 2: GET brightness
    // Protocol would send: [descriptor_id: u16]
    let descriptor_id = 1u16;
    let value: u8 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptors[descriptor_id as usize],
            &groups,
            None,
        )
    };
    
    // Protocol would respond with: [value_byte: u8]
    assert_eq!(value, 100);
    
    println!("✅ Protocol message simulation works");
}

#[test]
fn test_batch_operations() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        _pad: [0; 3],
    };
    
    let descriptors = [
        SettingDescriptor {
            name: "volume",
            group_id: 0,
            flags: 0b10000000,  // F32
            validator_id: 0,
            field_offset: 0,
            constraints: [0; 16],
        },
        SettingDescriptor {
            name: "brightness",
            group_id: 0,
            flags: 0b00000000,  // U8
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
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Batch SET operation
    let operations = vec![
        (0u16, 65.5f32.to_le_bytes().to_vec()),
        (1u16, vec![200u8]),
    ];
    
    for (desc_id, bytes) in operations {
        let desc = &descriptors[desc_id as usize];
        
        match desc.data_type() {
            DataType::F32 => {
                let value = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                unsafe {
                    set_setting(
                        &mut settings as *mut _ as *mut u8,
                        desc,
                        &groups,
                        validators,
                        None,
                        value,
                    ).expect("set should succeed");
                }
            }
            DataType::U8 => {
                let value = bytes[0];
                unsafe {
                    set_setting(
                        &mut settings as *mut _ as *mut u8,
                        desc,
                        &groups,
                        validators,
                        None,
                        value,
                    ).expect("set should succeed");
                }
            }
            _ => {}
        }
    }
    
    assert_eq!(settings.volume, 65.5);
    assert_eq!(settings.brightness, 200);
    
    println!("✅ Batch operations work");
}
