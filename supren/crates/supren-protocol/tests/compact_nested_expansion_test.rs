/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Test nested struct field expansion
//! This tests recursive descriptor generation for fields inside nested structs

use supren_protocol::ProtocolSettings;
use supren_protocol::entity::{get_setting, set_setting};

// Nested struct that will be embedded
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct DisplayConfig {
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
    
    pub contrast: u8,
    
    #[protocol(readonly)]
    pub model_id: u16,
}

// Parent struct containing nested struct
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct Settings {
    #[protocol(min = 0, max = 100)]
    pub master_volume: f32,
    
    pub sample_rate: u32,
    
    // Nested struct
    pub display: DisplayConfig,
}

#[test]
fn test_nested_struct_both_have_descriptors() {
    // Both structs should have their own compact descriptors
    let display_descriptors = DisplayConfig::settings();
    let settings_descriptors = Settings::settings();
    
    // DisplayConfig should have 3 fields
    assert_eq!(display_descriptors.len(), 3, "DisplayConfig has 3 fields");
    
    // Settings should have 2 root fields (volume, sample_rate)
    // Note: display itself is NOT a field, it's a nested struct
    assert_eq!(settings_descriptors.len(), 2, "Settings has 2 root fields");
    
    println!("✅ Both structs generate their own descriptors");
}

#[test]
fn test_nested_struct_has_group() {
    let groups = Settings::groups();
    
    // Should have root + display groups
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[1].name, "display");
    
    // Display group should have correct offset
    let display_offset = memoffset::offset_of!(Settings, display);
    assert_eq!(groups[1].base_offset as usize, display_offset);
    
    println!("✅ Nested struct creates group with correct offset");
}

#[test]
fn test_access_nested_fields_directly() {
    let mut settings = Settings {
        master_volume: 50.0,
        sample_rate: 48000,
        display: DisplayConfig {
            brightness: 100,
            contrast: 80,
            model_id: 42,
        },
    };
    
    // Access nested fields directly (zero overhead)
    assert_eq!(settings.display.brightness, 100);
    assert_eq!(settings.display.contrast, 80);
    
    // Modify directly
    settings.display.brightness = 150;
    assert_eq!(settings.display.brightness, 150);
    
    println!("✅ Direct nested field access works (zero overhead)");
}

#[test]
fn test_access_nested_via_compact_descriptors() {
    let mut settings = Settings {
        master_volume: 50.0,
        sample_rate: 48000,
        display: DisplayConfig {
            brightness: 100,
            contrast: 80,
            model_id: 42,
        },
    };
    
    // Get DisplayConfig's descriptors
    let display_descriptors = DisplayConfig::settings();
    let display_groups = DisplayConfig::groups();
    
    // Find brightness descriptor
    let brightness_desc = display_descriptors.iter()
        .find(|d| d.name == "brightness")
        .expect("brightness descriptor exists");
    
    // Access via compact descriptor on the NESTED struct
    let value: u8 = unsafe {
        get_setting(
            &settings.display as *const _ as *const u8,
            brightness_desc,
            display_groups,
            None,
        )
    };
    
    assert_eq!(value, 100);
    
    // Set via compact descriptor
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    unsafe {
        set_setting(
            &mut settings.display as *mut _ as *mut u8,
            brightness_desc,
            display_groups,
            validators,
            None,
            200u8,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.display.brightness, 200);
    
    println!("✅ Nested fields accessible via compact descriptors");
}

#[test]
fn test_nested_field_constraints() {
    let display_descriptors = DisplayConfig::settings();
    
    let brightness_desc = display_descriptors.iter()
        .find(|d| d.name == "brightness")
        .unwrap();
    
    // Verify constraints are present
    assert!(brightness_desc.has_min());
    assert!(brightness_desc.has_max());
    
    let min: u8 = brightness_desc.get_min();
    let max: u8 = brightness_desc.get_max();
    
    assert_eq!(min, 0);
    assert_eq!(max, 255);
    
    println!("✅ Nested field constraints work");
}

#[test]
fn test_protocol_access_nested_with_offset() {
    let settings = Settings {
        master_volume: 50.0,
        sample_rate: 48000,
        display: DisplayConfig {
            brightness: 100,
            contrast: 80,
            model_id: 42,
        },
    };
    
    // To access nested field from protocol, we need:
    // 1. Settings group table (to find display offset)
    // 2. DisplayConfig descriptors (for field within display)
    
    let settings_groups = Settings::groups();
    let display_descriptors = DisplayConfig::settings();
    
    // Find display group in Settings
    let display_group = settings_groups.iter()
        .find(|g| g.name == "display")
        .expect("display group exists");
    
    // Get display base offset
    let display_offset = display_group.base_offset;
    
    // Find brightness descriptor in DisplayConfig
    let brightness_desc = display_descriptors.iter()
        .find(|d| d.name == "brightness")
        .unwrap();
    
    // Calculate absolute offset:
    // settings_base + display_offset + brightness_field_offset
    let absolute_offset = display_offset as usize + brightness_desc.field_offset as usize;
    
    // Access via absolute offset
    let value: u8 = unsafe {
        let base_ptr = &settings as *const _ as *const u8;
        let field_ptr = base_ptr.add(absolute_offset);
        *field_ptr
    };
    
    assert_eq!(value, 100);
    
    println!("✅ Protocol can access nested fields with offset calculation");
}

#[test]
fn test_deeply_nested_structs() {
    // Level 3 nesting
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct Color {
        pub red: u8,
        pub green: u8,
        pub blue: u8,
    }
    
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct Theme {
        pub background: Color,
        pub foreground: Color,
    }
    
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct AppSettings {
        pub volume: f32,
        pub theme: Theme,
    }
    
    // Each level generates its own descriptors
    let color_descs = Color::settings();
    let theme_descs = Theme::settings();
    let app_descs = AppSettings::settings();
    
    assert_eq!(color_descs.len(), 3, "Color has 3 fields");
    assert_eq!(theme_descs.len(), 0, "Theme has 0 primitive fields (2 nested)");
    assert_eq!(app_descs.len(), 1, "AppSettings has 1 primitive field");
    
    // Groups are created for nesting
    let theme_groups = Theme::groups();
    let app_groups = AppSettings::groups();
    
    assert_eq!(theme_groups.len(), 3, "root + background + foreground");
    assert_eq!(app_groups.len(), 2, "root + theme");
    
    println!("✅ Deeply nested structs work");
}

#[test]
fn test_nested_struct_discovery() {
    // For protocol discovery, we need to combine:
    // 1. Parent's groups (to find nested struct offsets)
    // 2. Each nested struct's descriptors
    
    let display_descriptors = DisplayConfig::settings();
    
    // Build complete discovery including nested fields
    let mut all_fields = Vec::new();
    
    // Add root fields
    for desc in Settings::settings() {
        all_fields.push(format!("{}", desc.name));
    }
    
    // Add nested fields with group prefix
    for desc in display_descriptors {
        let group_name = "display";
        all_fields.push(format!("{}.{}", group_name, desc.name));
    }
    
    // Verify complete field list
    assert!(all_fields.contains(&"master_volume".to_string()));
    assert!(all_fields.contains(&"sample_rate".to_string()));
    assert!(all_fields.contains(&"display.brightness".to_string()));
    assert!(all_fields.contains(&"display.contrast".to_string()));
    assert!(all_fields.contains(&"display.model_id".to_string()));
    
    println!("✅ Nested struct discovery works");
    println!("All fields: {:?}", all_fields);
}
