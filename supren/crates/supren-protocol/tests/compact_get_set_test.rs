/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Comprehensive tests for compact descriptor get/set operations

use supren_protocol::entity::{calculate_offset, get_setting, set_setting, SettingDescriptor, GroupInfo};

// Test struct with known layout
#[repr(C)]
struct TestSettings {
    pub volume: f32,        // offset 0, size 4
    pub brightness: u8,     // offset 4, size 1
                            // (Rust adds 3 bytes padding here automatically)
    pub sample_rate: u32,   // offset 8, size 4
}

#[test]
fn test_get_root_field_f32() {
    // Create test data
    let settings = TestSettings {
        volume: 75.5,
        brightness: 200,
        sample_rate: 48000,
    };
    
    // Create descriptor for volume
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10000000,  // F32 type
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Create group table (root only)
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];
    
    // Get value
    let value: f32 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            None,
        )
    };
    
    assert_eq!(value, 75.5);
    println!("✅ Get F32 root field works");
}

#[test]
fn test_set_root_field_f32() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        sample_rate: 0,
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10000000,  // F32 type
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
    
    // Set value
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            85.5f32,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.volume, 85.5);
    println!("✅ Set F32 root field works");
}

#[test]
fn test_get_root_field_u8() {
    let settings = TestSettings {
        volume: 0.0,
        brightness: 150,
        sample_rate: 0,
    };
    
    let descriptor = SettingDescriptor {
        name: "brightness",
        group_id: 0,
        flags: 0b00000000,  // U8 type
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
    
    let value: u8 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            None,
        )
    };
    
    assert_eq!(value, 150);
    println!("✅ Get U8 root field works");
}

#[test]
fn test_set_root_field_u32() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        sample_rate: 0,
    };
    
    let descriptor = SettingDescriptor {
        name: "sample_rate",
        group_id: 0,
        flags: 0b00100000,  // U32 type
        validator_id: 0,
        field_offset: 8,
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
    
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            96000u32,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.sample_rate, 96000);
    println!("✅ Set U32 root field works");
}

#[test]
fn test_set_with_constraints_valid() {
    let mut settings = TestSettings {
        volume: 0.0,
        brightness: 0,
        sample_rate: 0,
    };
    
    // Descriptor with min=0, max=100
    let mut descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100,  // F32 type + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=0.0, max=100.0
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
    
    // Set valid value
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            50.0f32,
        )
    };
    
    assert!(result.is_ok());
    assert_eq!(settings.volume, 50.0);
    println!("✅ Set with valid constraints works");
}

#[test]
fn test_set_with_constraints_below_min() {
    let mut settings = TestSettings {
        volume: 50.0,
        brightness: 0,
        sample_rate: 0,
    };
    
    let mut descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100,  // F32 type + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=0.0, max=100.0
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
    
    // Try to set below min
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            -10.0f32,
        )
    };
    
    assert!(result.is_err());
    assert_eq!(settings.volume, 50.0, "Value should not change");
    println!("✅ Set below min rejected correctly");
}

#[test]
fn test_set_with_constraints_above_max() {
    let mut settings = TestSettings {
        volume: 50.0,
        brightness: 0,
        sample_rate: 0,
    };
    
    let mut descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100,  // F32 type + has_min + has_max
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };
    
    // Encode min=0.0, max=100.0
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
    
    // Try to set above max
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            None,
            150.0f32,
        )
    };
    
    assert!(result.is_err());
    assert_eq!(settings.volume, 50.0, "Value should not change");
    println!("✅ Set above max rejected correctly");
}

// Test instanced array access
#[repr(C)]
struct InstancedSettings {
    pub master_volume: f32,    // offset 0
    pub profiles: [Profile; 4], // offset 4
}

#[repr(C)]
struct Profile {
    pub volume: f32,    // offset 0 within Profile
    pub enabled: bool,  // offset 4 within Profile
                        // (Rust adds 3 bytes padding here automatically)
}
// sizeof(Profile) = 8

#[test]
fn test_get_instanced_field() {
    let settings = InstancedSettings {
        master_volume: 100.0,
        profiles: [
            Profile { volume: 10.0, enabled: true },
            Profile { volume: 20.0, enabled: false },
            Profile { volume: 30.0, enabled: true },
            Profile { volume: 40.0, enabled: false },
        ],
    };
    
    // Descriptor for profile.volume (shared across all instances)
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 1,  // profiles group
        flags: 0b10000000,  // F32 type
        validator_id: 0,
        field_offset: 0,  // Offset WITHIN Profile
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
            base_offset: 4,  // offset_of!(InstancedSettings, profiles)
            stride: 8,       // size_of::<Profile>()
            instance_count: 4,
            id: 1,
        },
    ];
    
    // Get instance 2 (30.0)
    let value: f32 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            Some(2),
        )
    };
    
    assert_eq!(value, 30.0);
    
    // Get instance 0 (10.0)
    let value: f32 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            &descriptor,
            &groups,
            Some(0),
        )
    };
    
    assert_eq!(value, 10.0);
    
    println!("✅ Get instanced field works");
}

#[test]
fn test_set_instanced_field() {
    let mut settings = InstancedSettings {
        master_volume: 100.0,
        profiles: [
            Profile { volume: 10.0, enabled: true },
            Profile { volume: 20.0, enabled: false },
            Profile { volume: 30.0, enabled: true },
            Profile { volume: 40.0, enabled: false },
        ],
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 1,
        flags: 0b10000000,  // F32 type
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
            instance_count: 4,
            id: 1,
        },
    ];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Set instance 1 to 99.5
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &descriptor,
            &groups,
            validators,
            Some(1),
            99.5f32,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.profiles[0].volume, 10.0, "Instance 0 unchanged");
    assert_eq!(settings.profiles[1].volume, 99.5, "Instance 1 changed");
    assert_eq!(settings.profiles[2].volume, 30.0, "Instance 2 unchanged");
    assert_eq!(settings.profiles[3].volume, 40.0, "Instance 3 unchanged");
    
    println!("✅ Set instanced field works");
}

#[test]
fn test_offset_calculation_instanced() {
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 1,
        flags: 0b10000000,
        validator_id: 0,
        field_offset: 0,  // Offset within Profile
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
            base_offset: 4,   // profiles array starts at offset 4
            stride: 8,        // each Profile is 8 bytes
            instance_count: 4,
            id: 1,
        },
    ];
    
    // Calculate offsets for each instance
    // Formula: base_offset + (instance × stride) + field_offset
    assert_eq!(calculate_offset(&descriptor, &groups, Some(0)), 4);   // 4 + 0×8 + 0
    assert_eq!(calculate_offset(&descriptor, &groups, Some(1)), 12);  // 4 + 1×8 + 0
    assert_eq!(calculate_offset(&descriptor, &groups, Some(2)), 20);  // 4 + 2×8 + 0
    assert_eq!(calculate_offset(&descriptor, &groups, Some(3)), 28);  // 4 + 3×8 + 0
    
    println!("✅ Offset calculation for instanced fields correct");
}

#[test]
fn test_all_instances_independent() {
    let mut settings = InstancedSettings {
        master_volume: 100.0,
        profiles: [
            Profile { volume: 0.0, enabled: false },
            Profile { volume: 0.0, enabled: false },
            Profile { volume: 0.0, enabled: false },
            Profile { volume: 0.0, enabled: false },
        ],
    };
    
    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 1,
        flags: 0b10000000,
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
            instance_count: 4,
            id: 1,
        },
    ];
    
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    // Set different values for each instance
    for i in 0..4 {
        let value = (i + 1) as f32 * 10.0;
        unsafe {
            set_setting(
                &mut settings as *mut _ as *mut u8,
                &descriptor,
                &groups,
                validators,
                Some(i),
                value,
            ).expect("set should succeed");
        }
    }
    
    // Verify all instances have correct values
    assert_eq!(settings.profiles[0].volume, 10.0);
    assert_eq!(settings.profiles[1].volume, 20.0);
    assert_eq!(settings.profiles[2].volume, 30.0);
    assert_eq!(settings.profiles[3].volume, 40.0);
    
    println!("✅ All instances are independent");
}
