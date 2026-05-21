/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Comprehensive test demonstrating memory savings with compact descriptors

use supren_protocol::ProtocolSettings;

// Realistic settings structure
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct AudioSettings {
    // Root-level settings
    pub master_volume: f32,
    pub sample_rate: u32,
    pub buffer_size: u16,
    
    // 8 equalizer bands (instanced)
    #[protocol(replicated = 8)]
    pub eq_bands: [EqualizerBand; 8],
}

#[repr(C)]
struct EqualizerBand {
    pub frequency: f32,
    pub gain: f32,
    pub enabled: bool,
}

#[test]
fn test_compact_memory_savings() {
    // Get compact descriptors
    let descriptors = AudioSettings::settings();
    let groups = AudioSettings::groups();
    
    // Calculate memory usage
    let descriptor_size = core::mem::size_of_val(descriptors);
    let group_size = core::mem::size_of_val(groups);
    let total_compact = descriptor_size + group_size;
    
    println!("\n=== Compact Descriptor Memory Usage ===");
    println!("Descriptors: {} bytes ({} × {})", 
        descriptor_size, 
        descriptors.len(),
        core::mem::size_of::<supren_protocol::entity::SettingDescriptor>()
    );
    println!("Groups: {} bytes ({} × {})", 
        group_size,
        groups.len(),
        core::mem::size_of::<supren_protocol::entity::GroupInfo>()
    );
    println!("Total: {} bytes", total_compact);
    
    // Compare with legacy system (82 bytes per descriptor × count)
    // Without compact: each EQ band field would be replicated 8 times
    // With compact: shared metadata, only group info differs
    let fields_per_band = 3; // frequency, gain, enabled
    let root_fields = 3; // master_volume, sample_rate, buffer_size
    
    // Legacy: would need (root_fields + bands × fields_per_band) descriptors
    let legacy_descriptor_count = root_fields + (8 * fields_per_band);
    let legacy_size = legacy_descriptor_count * 82; // 82 bytes per SettingDescriptor
    
    println!("\n=== Legacy Descriptor Comparison ===");
    println!("Legacy descriptors: {} × 82 bytes = {} bytes", 
        legacy_descriptor_count, legacy_size);
    
    let savings = legacy_size - total_compact;
    let savings_pct = (savings as f32 / legacy_size as f32) * 100.0;
    
    println!("\n=== Memory Savings ===");
    println!("Saved: {} bytes ({:.1}% reduction)", savings, savings_pct);
    
    // Verify substantial savings
    assert!(savings_pct > 90.0, "Should save over 90% memory");
    
    println!("\n✅ Compact descriptors achieve {:.1}% memory reduction!", savings_pct);
}

#[test]
fn test_group_structure() {
    let groups = AudioSettings::groups();
    
    // Should have root + eq_bands groups
    assert_eq!(groups.len(), 2);
    
    // Root group
    assert_eq!(groups[0].name, "");
    assert_eq!(groups[0].instance_count, 0);
    
    // EQ bands group (instanced)
    assert_eq!(groups[1].name, "eq_bands");
    assert_eq!(groups[1].instance_count, 8);
    assert!(groups[1].is_instanced());
    
    // Verify stride
    let expected_stride = core::mem::size_of::<EqualizerBand>();
    assert_eq!(groups[1].stride as usize, expected_stride);
    
    println!("✅ Group structure correct: root + 8 instanced eq_bands");
}

#[test]
fn test_descriptor_count() {
    let descriptors = AudioSettings::settings();
    
    // Should only have root-level field descriptors
    // (nested field descriptors TODO in future phases)
    assert_eq!(descriptors.len(), 3, "3 root fields");
    
    // Verify root fields
    assert_eq!(descriptors[0].name, "master_volume");
    assert_eq!(descriptors[1].name, "sample_rate");
    assert_eq!(descriptors[2].name, "buffer_size");
    
    // All in root group
    for desc in descriptors {
        assert_eq!(desc.group_id, 0);
    }
    
    println!("✅ Descriptor count and structure correct");
}
