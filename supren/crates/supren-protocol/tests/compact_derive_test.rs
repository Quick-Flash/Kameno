/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Simple test struct with compact descriptors
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct SimpleSettings {
    pub volume: f32,
    pub brightness: u8,
}

#[test]
fn test_simple_compact_generation() {
    use supren_protocol::ProtocolSettings;
    
    // Verify compact descriptors are generated
    let descriptors = SimpleSettings::settings();
    assert_eq!(descriptors.len(), 2, "Should have 2 descriptors");
    
    // Verify groups
    let groups = SimpleSettings::groups();
    assert_eq!(groups.len(), 1, "Should have 1 group (root)");
    assert_eq!(groups[0].name, "", "Root group name should be empty");
    assert_eq!(groups[0].instance_count, 0, "Root group not instanced");
    
    // Verify volume descriptor
    let volume_desc = &descriptors[0];
    assert_eq!(volume_desc.name, "volume");
    assert_eq!(volume_desc.group_id, 0);
    assert_eq!(volume_desc.data_type(), supren_protocol::entity::DataType::F32);
    assert_eq!(volume_desc.field_offset, 0, "volume at offset 0");
    
    // Verify brightness descriptor
    let brightness_desc = &descriptors[1];
    assert_eq!(brightness_desc.name, "brightness");
    assert_eq!(brightness_desc.group_id, 0);
    assert_eq!(brightness_desc.data_type(), supren_protocol::entity::DataType::U8);
    assert_eq!(brightness_desc.field_offset, 4, "brightness at offset 4 (after f32)");
    
    println!("✅ Simple compact generation works!");
}

#[test]
fn test_compact_with_constraints() {
    use supren_protocol::ProtocolSettings;
    
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct ConstrainedSettings {
        #[protocol(min = 0, max = 100)]
        pub volume: f32,
        
        #[protocol(readonly)]
        pub version: u16,
    }
    
    let descriptors = ConstrainedSettings::settings();
    
    // Check volume constraints
    let volume_desc = &descriptors[0];
    assert!(volume_desc.has_min(), "volume should have min");
    assert!(volume_desc.has_max(), "volume should have max");
    
    let min: f32 = volume_desc.get_min();
    let max: f32 = volume_desc.get_max();
    assert_eq!(min, 0.0);
    assert_eq!(max, 100.0);
    
    // Check readonly flag
    let version_desc = &descriptors[1];
    assert!(version_desc.is_readonly(), "version should be readonly");
    
    println!("✅ Constraints encoded correctly!");
}

// Test struct with nested non-instanced group
#[repr(C)]
struct DisplayConfig {
    pub brightness: u8,
    pub contrast: u8,
}

#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct SettingsWithNested {
    pub master_volume: f32,
    pub display: DisplayConfig,
}

#[test]
fn test_nested_struct_generation() {
    use supren_protocol::ProtocolSettings;
    
    // Verify groups are generated
    let groups = SettingsWithNested::groups();
    assert_eq!(groups.len(), 2, "Should have 2 groups (root + display)");
    
    // Verify root group
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[0].id, 0);
    assert_eq!(groups[0].instance_count, 0);
    
    // Verify display group
    assert_eq!(groups[1].name, "display");
    assert_eq!(groups[1].id, 1);
    assert_eq!(groups[1].instance_count, 0, "Not instanced");
    assert_eq!(groups[1].base_offset, 4, "display starts after f32");
    assert_eq!(groups[1].stride, 0, "Non-instanced has no stride");
    
    // Verify master_volume is in root group
    let descriptors = SettingsWithNested::settings();
    assert_eq!(descriptors.len(), 1, "Only master_volume for now (nested fields TODO)");
    assert_eq!(descriptors[0].name, "master_volume");
    assert_eq!(descriptors[0].group_id, 0);
    
    println!("✅ Nested struct group generation works!");
}

// Test struct with instanced group (array)
#[repr(C)]
struct Profile {
    pub volume: f32,
    pub enabled: bool,
}

#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct SettingsWithInstances {
    pub master_volume: f32,
    
    #[protocol(replicated = 4)]
    pub profiles: [Profile; 4],
}

#[test]
fn test_instanced_group_generation() {
    use supren_protocol::ProtocolSettings;
    
    // Verify groups are generated
    let groups = SettingsWithInstances::groups();
    assert_eq!(groups.len(), 2, "Should have 2 groups (root + profiles)");
    
    // Verify root group
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[0].id, 0);
    assert_eq!(groups[0].instance_count, 0);
    
    // Verify profiles group (instanced)
    assert_eq!(groups[1].name, "profiles");
    assert_eq!(groups[1].id, 1);
    assert_eq!(groups[1].instance_count, 4, "4 instances");
    assert_eq!(groups[1].base_offset, 4, "profiles starts after f32");
    
    // Verify stride matches Profile size
    // Profile = f32(4) + bool(1) + padding(3) = 8 bytes
    assert_eq!(groups[1].stride, 8, "Profile size with padding");
    assert!(groups[1].is_instanced(), "Should be instanced");
    
    // Verify master_volume is in root group
    let descriptors = SettingsWithInstances::settings();
    assert_eq!(descriptors.len(), 1, "Only master_volume for now (array fields TODO)");
    assert_eq!(descriptors[0].name, "master_volume");
    assert_eq!(descriptors[0].group_id, 0);
    
    println!("✅ Instanced array group generation works!");
}
