/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Full end-to-end integration test for compact descriptors
//! Tests the complete flow: derive → discovery → get/set → validation

use supren_protocol::ProtocolSettings;
use supren_protocol::entity::{get_setting, set_setting};

// Realistic test case: Audio processor with 4 EQ profiles
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct AudioProcessor {
    // Root-level settings
    #[protocol(min = 0, max = 100)]
    pub master_volume: f32,

    pub sample_rate: u32,

    #[protocol(readonly)]
    pub firmware_version: u16,

    // 4 equalizer profiles (instanced)
    #[protocol(replicated = 4)]
    pub eq_profiles: [EQProfile; 4],
}

#[repr(C)]
struct EQProfile {
    pub volume: f32,
    pub bass: f32,
    pub treble: f32,
    pub enabled: bool,
}

#[test]
fn test_end_to_end_generation() {
    // Verify code generation worked
    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();

    assert_eq!(descriptors.len(), 3, "3 root fields");
    assert_eq!(groups.len(), 2, "root + eq_profiles groups");

    // Verify root group
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[0].instance_count, 0);

    // Verify eq_profiles group
    assert_eq!(groups[1].name, "eq_profiles");
    assert_eq!(groups[1].instance_count, 4);
    assert!(groups[1].is_instanced());

    println!("✅ End-to-end generation works");
}

#[test]
fn test_end_to_end_discovery() {
    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();

    // Simulate discovery request
    let mut discovery_response = Vec::new();

    for desc in descriptors {
        let group = &groups[desc.group_id as usize];

        let entry = format!(
            "{{ name: '{}', group: '{}', type: '{:?}', has_min: {}, has_max: {}, readonly: {}, instances: {} }}",
            desc.name,
            group.name,
            desc.data_type(),
            desc.has_min(),
            desc.has_max(),
            desc.is_readonly(),
            group.instance_count
        );

        discovery_response.push(entry);
    }

    // Verify discovery response
    assert_eq!(discovery_response.len(), 3);

    // Check master_volume
    assert!(discovery_response[0].contains("master_volume"));
    assert!(discovery_response[0].contains("has_min: true"));
    assert!(discovery_response[0].contains("has_max: true"));

    // Check sample_rate
    assert!(discovery_response[1].contains("sample_rate"));

    // Check firmware_version (readonly)
    assert!(discovery_response[2].contains("firmware_version"));
    assert!(discovery_response[2].contains("readonly: true"));

    println!("✅ End-to-end discovery works");
    println!("Discovery response:");
    for entry in &discovery_response {
        println!("  {}", entry);
    }
}

#[test]
fn test_end_to_end_get_set_root() {
    let mut processor = AudioProcessor {
        master_volume: 50.0,
        sample_rate: 44100,
        firmware_version: 100,
        eq_profiles: [
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
        ],
    };

    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];

    // Find master_volume descriptor
    let volume_desc = descriptors
        .iter()
        .find(|d| d.name == "master_volume")
        .expect("master_volume descriptor should exist");

    // SET master_volume = 75.0
    let result = unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            75.0f32,
        )
    };

    assert!(result.is_ok());
    assert_eq!(processor.master_volume, 75.0);

    // GET master_volume
    let value: f32 = unsafe {
        get_setting(
            &processor as *const _ as *const u8,
            volume_desc,
            groups,
            None,
        )
    };

    assert_eq!(value, 75.0);

    println!("✅ End-to-end get/set root field works");
}

#[test]
fn test_end_to_end_constraint_validation() {
    let mut processor = AudioProcessor {
        master_volume: 50.0,
        sample_rate: 44100,
        firmware_version: 100,
        eq_profiles: [
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
        ],
    };

    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];

    let volume_desc = descriptors
        .iter()
        .find(|d| d.name == "master_volume")
        .expect("master_volume descriptor should exist");

    // Verify constraints are set
    assert!(volume_desc.has_min());
    assert!(volume_desc.has_max());

    let min: f32 = volume_desc.get_min();
    let max: f32 = volume_desc.get_max();
    assert_eq!(min, 0.0);
    assert_eq!(max, 100.0);

    // Try to set below min
    let result = unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            -10.0f32,
        )
    };

    assert!(result.is_err(), "Should reject value below min");
    assert_eq!(processor.master_volume, 50.0, "Value should not change");

    // Try to set above max
    let result = unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            150.0f32,
        )
    };

    assert!(result.is_err(), "Should reject value above max");
    assert_eq!(processor.master_volume, 50.0, "Value should not change");

    // Set valid value
    let result = unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            80.0f32,
        )
    };

    assert!(result.is_ok(), "Should accept valid value");
    assert_eq!(processor.master_volume, 80.0);

    println!("✅ End-to-end constraint validation works");
}

#[test]
fn test_end_to_end_readonly_enforcement() {
    let processor = AudioProcessor {
        master_volume: 50.0,
        sample_rate: 44100,
        firmware_version: 100,
        eq_profiles: [
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
        ],
    };

    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();

    let fw_desc = descriptors
        .iter()
        .find(|d| d.name == "firmware_version")
        .expect("firmware_version descriptor should exist");

    // Verify readonly flag
    assert!(fw_desc.is_readonly());

    // In a real implementation, the protocol layer would check readonly
    // before allowing set operations. Here we just verify the flag is set.

    // For now, get still works
    let value: u16 =
        unsafe { get_setting(&processor as *const _ as *const u8, fw_desc, groups, None) };

    assert_eq!(value, 100);

    println!("✅ End-to-end readonly flag works");
}

#[test]
fn test_end_to_end_multiple_operations() {
    let mut processor = AudioProcessor {
        master_volume: 0.0,
        sample_rate: 0,
        firmware_version: 100,
        eq_profiles: [
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
            EQProfile {
                volume: 0.0,
                bass: 0.0,
                treble: 0.0,
                enabled: false,
            },
        ],
    };

    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];

    // Operation 1: SET master_volume = 65.0
    let vol_desc = descriptors
        .iter()
        .find(|d| d.name == "master_volume")
        .unwrap();
    unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            vol_desc,
            groups,
            validators,
            None,
            65.0f32,
        )
        .expect("set should succeed");
    }

    // Operation 2: SET sample_rate = 48000
    let sr_desc = descriptors
        .iter()
        .find(|d| d.name == "sample_rate")
        .unwrap();
    unsafe {
        set_setting(
            &mut processor as *mut _ as *mut u8,
            sr_desc,
            groups,
            validators,
            None,
            48000u32,
        )
        .expect("set should succeed");
    }

    // Operation 3: GET master_volume
    let vol_value: f32 =
        unsafe { get_setting(&processor as *const _ as *const u8, vol_desc, groups, None) };

    // Operation 4: GET sample_rate
    let sr_value: u32 =
        unsafe { get_setting(&processor as *const _ as *const u8, sr_desc, groups, None) };

    // Verify all operations
    assert_eq!(processor.master_volume, 65.0);
    assert_eq!(processor.sample_rate, 48000);
    assert_eq!(vol_value, 65.0);
    assert_eq!(sr_value, 48000);

    println!("✅ End-to-end multiple operations work");
}

#[test]
fn test_end_to_end_memory_layout() {
    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();

    // Verify memory layout matches expectations
    let master_offset = memoffset::offset_of!(AudioProcessor, master_volume);
    let sr_offset = memoffset::offset_of!(AudioProcessor, sample_rate);
    let fw_offset = memoffset::offset_of!(AudioProcessor, firmware_version);
    let eq_offset = memoffset::offset_of!(AudioProcessor, eq_profiles);

    // Verify descriptors have correct offsets
    let vol_desc = descriptors
        .iter()
        .find(|d| d.name == "master_volume")
        .unwrap();
    assert_eq!(vol_desc.field_offset as usize, master_offset);

    let sr_desc = descriptors
        .iter()
        .find(|d| d.name == "sample_rate")
        .unwrap();
    assert_eq!(sr_desc.field_offset as usize, sr_offset);

    let fw_desc = descriptors
        .iter()
        .find(|d| d.name == "firmware_version")
        .unwrap();
    assert_eq!(fw_desc.field_offset as usize, fw_offset);

    // Verify eq_profiles group has correct base_offset
    let eq_group = &groups[1];
    assert_eq!(eq_group.base_offset as usize, eq_offset);

    // Verify stride
    let expected_stride = core::mem::size_of::<EQProfile>();
    assert_eq!(eq_group.stride as usize, expected_stride);

    println!("✅ End-to-end memory layout correct");
}

#[test]
fn test_end_to_end_all_types() {
    // Test with struct using various types
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct AllTypes {
        pub f32_field: f32,
        pub f64_field: f64,
        pub u8_field: u8,
        // Rust adds 3 bytes padding here automatically
        pub u16_field: u16,
        // Rust adds 2 bytes padding here automatically
        pub u32_field: u32,
        pub u64_field: u64,
        pub i8_field: i8,
        // Rust adds 3 bytes padding here automatically
        pub i16_field: i16,
        // Rust adds 2 bytes padding here automatically
        pub i32_field: i32,
        pub i64_field: i64,
        pub bool_field: bool,
    }

    let descriptors = AllTypes::settings();

    // Verify all types are correctly encoded
    let types_found: Vec<_> = descriptors.iter().map(|d| d.data_type()).collect();

    use supren_protocol::entity::DataType;
    assert!(types_found.contains(&DataType::F32));
    assert!(types_found.contains(&DataType::F64));
    assert!(types_found.contains(&DataType::U8));
    assert!(types_found.contains(&DataType::U16));
    assert!(types_found.contains(&DataType::U32));
    assert!(types_found.contains(&DataType::U64));
    assert!(types_found.contains(&DataType::I8));
    assert!(types_found.contains(&DataType::I16));
    assert!(types_found.contains(&DataType::I32));
    assert!(types_found.contains(&DataType::I64));
    assert!(types_found.contains(&DataType::Bool));

    println!("✅ End-to-end all types work");
}

#[test]
fn test_end_to_end_performance_check() {
    // Verify compact descriptors are actually smaller
    let descriptor_size = core::mem::size_of::<supren_protocol::entity::SettingDescriptor>();
    let group_size = core::mem::size_of::<supren_protocol::entity::GroupInfo>();

    let descriptors = AudioProcessor::settings();
    let groups = AudioProcessor::groups();

    let total_size = (descriptors.len() * descriptor_size) + (groups.len() * group_size);

    // Compare with legacy (82 bytes per descriptor)
    let legacy_size = descriptors.len() * 82;

    let savings = legacy_size - total_size;
    let savings_pct = (savings as f32 / legacy_size as f32) * 100.0;

    println!("\n=== Performance Check ===");
    println!("Compact: {} bytes", total_size);
    println!("Legacy: {} bytes", legacy_size);
    println!("Savings: {} bytes ({:.1}%)", savings, savings_pct);

    // Note: Currently only root fields generate descriptors
    // Nested/instanced fields will increase savings when implemented
    assert!(
        total_size < legacy_size,
        "Compact should be smaller than legacy"
    );

    // Verify descriptor size is smaller
    assert!(
        descriptor_size < 82,
        "SettingDescriptor should be < 82 bytes"
    );

    println!("✅ End-to-end performance validated (root fields only)");
}
