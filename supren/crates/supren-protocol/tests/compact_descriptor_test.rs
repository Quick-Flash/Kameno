/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::entity::{
    GroupInfo, SettingDescriptor, calculate_offset, get_setting, set_setting, validate_constraints,
};

// Manually create a test struct with known layout
#[repr(C)]
struct TestSettings {
    pub master_volume: f32,     // offset 0, size 4
    pub profiles: [Profile; 3], // offset 4, size 3×12 = 36
}

#[repr(C)]
struct Profile {
    pub brightness: u8, // offset 0
    // Rust adds 3 bytes padding here automatically
    pub volume: f32, // offset 4
    pub enabled: bool, // offset 8
                     // Rust adds 3 bytes padding here automatically
}
// sizeof(Profile) = 12

#[test]
fn test_compact_descriptor_sizes() {
    // Verify compact descriptor sizes
    let descriptor_size = core::mem::size_of::<SettingDescriptor>();
    let group_size = core::mem::size_of::<GroupInfo>();

    #[cfg(target_pointer_width = "32")]
    {
        // On 32-bit systems (embedded targets) - &str is 8 bytes
        assert_eq!(
            descriptor_size, 28,
            "SettingDescriptor should be 28 bytes on 32-bit"
        );
        assert_eq!(group_size, 14, "GroupInfo should be 14 bytes on 32-bit");
    }

    #[cfg(target_pointer_width = "64")]
    {
        // On 64-bit systems - &str is 16 bytes
        assert_eq!(
            descriptor_size, 40,
            "SettingDescriptor should be 40 bytes on 64-bit"
        );
        assert_eq!(
            group_size, 24,
            "GroupInfo should be 24 bytes on 64-bit (16 + 2 + 2 + 1 + 1 + 2 padding)"
        );
    }

    println!("✓ Compact descriptor sizes correct:");
    println!("  SettingDescriptor: {} bytes", descriptor_size);
    println!("  GroupInfo: {} bytes", group_size);
}

#[test]
fn test_offset_calculation_non_instanced() {
    // Group table with root group (non-instanced)
    let groups = [GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    }];

    // Descriptor for master_volume (non-instanced)
    let descriptor = SettingDescriptor {
        name: "master_volume",
        group_id: 0,
        flags: 0b10000000, // F32 (type = 8)
        validator_id: 0,
        field_offset: 0, // Absolute offset
        constraints: [0; 16],
    };

    // Calculate offset
    let offset = calculate_offset(&descriptor, &groups, None);
    assert_eq!(offset, 0, "master_volume should be at offset 0");

    println!("✓ Non-instanced offset calculation works");
}

#[test]
fn test_offset_calculation_instanced() {
    // Group table with profile group (instanced)
    let groups = [
        GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: 0,
        },
        GroupInfo {
            name: "profile",
            base_offset: 4, // offset_of!(TestSettings, profiles)
            stride: 12,     // size_of::<Profile>()
            instance_count: 3,
            id: 1,
        },
    ];

    // Descriptor for brightness (instanced)
    let descriptor = SettingDescriptor {
        name: "brightness",
        group_id: 1,
        flags: 0b00000000, // U8 (type = 0)
        validator_id: 0,
        field_offset: 0, // Offset WITHIN Profile
        constraints: [0; 16],
    };

    // Calculate offsets for each instance
    let offset0 = calculate_offset(&descriptor, &groups, Some(0));
    let offset1 = calculate_offset(&descriptor, &groups, Some(1));
    let offset2 = calculate_offset(&descriptor, &groups, Some(2));

    assert_eq!(offset0, 4, "Profile[0].brightness at offset 4");
    assert_eq!(offset1, 16, "Profile[1].brightness at offset 16");
    assert_eq!(offset2, 28, "Profile[2].brightness at offset 28");

    println!("✓ Instanced offset calculation works");
    println!("  Profile[0].brightness = {}", offset0);
    println!("  Profile[1].brightness = {}", offset1);
    println!("  Profile[2].brightness = {}", offset2);
}

#[test]
fn test_constraint_validation() {
    // Create descriptor with constraints
    let mut constraints = [0u8; 16];
    constraints[0..4].copy_from_slice(&0.0f32.to_le_bytes());
    constraints[4..8].copy_from_slice(&100.0f32.to_le_bytes());

    let descriptor = SettingDescriptor {
        name: "volume",
        group_id: 0,
        flags: 0b10001100, // F32, has_min, has_max
        validator_id: 0,
        field_offset: 0,
        constraints,
    };

    // Test valid values
    assert!(validate_constraints(&descriptor, 50.0f32).is_ok());
    assert!(validate_constraints(&descriptor, 0.0f32).is_ok());
    assert!(validate_constraints(&descriptor, 100.0f32).is_ok());

    // Test invalid values
    assert!(validate_constraints(&descriptor, -1.0f32).is_err());
    assert!(validate_constraints(&descriptor, 101.0f32).is_err());

    println!("✓ Constraint validation works");
}

#[test]
fn test_get_set_operations() {
    // Create test struct
    let mut settings = TestSettings {
        master_volume: 50.0,
        profiles: [
            Profile {
                brightness: 100,
                volume: 75.0,
                enabled: true,
            },
            Profile {
                brightness: 150,
                volume: 50.0,
                enabled: false,
            },
            Profile {
                brightness: 200,
                volume: 25.0,
                enabled: true,
            },
        ],
    };

    // Group table
    let groups = [
        GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: 0,
        },
        GroupInfo {
            name: "profile",
            base_offset: 4,
            stride: 12,
            instance_count: 3,
            id: 1,
        },
    ];

    // Descriptor for master_volume
    let master_desc = SettingDescriptor {
        name: "master_volume",
        group_id: 0,
        flags: 0b10000000, // F32
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };

    // Descriptor for brightness
    let brightness_desc = SettingDescriptor {
        name: "brightness",
        group_id: 1,
        flags: 0b00000000, // U8
        validator_id: 0,
        field_offset: 0,
        constraints: [0; 16],
    };

    // Get master_volume
    let master_vol = unsafe {
        get_setting::<f32>(
            &settings as *const _ as *const u8,
            &master_desc,
            &groups,
            None,
        )
    };
    assert_eq!(master_vol, 50.0);

    // Get brightness from each profile
    for i in 0..3 {
        let brightness = unsafe {
            get_setting::<u8>(
                &settings as *const _ as *const u8,
                &brightness_desc,
                &groups,
                Some(i),
            )
        };
        assert_eq!(brightness, settings.profiles[i as usize].brightness);
        println!("✓ Profile[{}].brightness = {}", i, brightness);
    }

    // Set master_volume
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &master_desc,
            &groups,
            validators,
            None,
            75.0f32,
        )
        .unwrap();
    }
    assert_eq!(settings.master_volume, 75.0);

    // Set brightness on profile 1
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            &brightness_desc,
            &groups,
            validators,
            Some(1),
            180u8,
        )
        .unwrap();
    }
    assert_eq!(settings.profiles[1].brightness, 180);

    println!("✓ Get/set operations work correctly");
}

#[test]
fn test_memory_savings() {
    use core::mem::size_of;

    // Old enum descriptor (approximate)
    const OLD_DESCRIPTOR_SIZE: usize = 82;

    // New compact descriptor
    let compact_size = size_of::<SettingDescriptor>();

    // For 8 profiles × 50 settings
    let old_total = OLD_DESCRIPTOR_SIZE * 8 * 50;
    let new_total = compact_size * 50  // Descriptors
                  + size_of::<GroupInfo>() * 3  // Groups
                  + 200; // Generic functions + validators

    let savings_percent = ((old_total - new_total) as f32 / old_total as f32) * 100.0;

    println!("Memory comparison (8 profiles × 50 settings):");
    println!("  Old system: {} bytes", old_total);
    println!("  New system: {} bytes", new_total);
    println!("  Savings: {:.1}%", savings_percent);

    assert!(savings_percent > 90.0, "Should save >90% memory");
}
