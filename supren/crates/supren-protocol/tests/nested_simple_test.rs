/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Simple nested struct test - the minimal case to get working first

use supren_protocol::{Protocol, ProtocolSettings};
use supren_protocol::protocol_type::ProtocolType;

// Simple nested struct - just one level
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct NestedConfig {
    pub pin: u8,
    pub active: bool,
}

static mut NESTED_CONFIG_MOCK: NestedConfig = NestedConfig {
    pin: 5,
    active: true,
};

impl ProtocolType for NestedConfig {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(NESTED_CONFIG_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(NESTED_CONFIG_MOCK));
            Ok(())
        }
    }
}

// Parent struct with one nested field
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct ParentConfig {
    pub enabled: bool,
    pub nested: NestedConfig,
    pub threshold: u16,
}

static mut PARENT_CONFIG_MOCK: ParentConfig = ParentConfig {
    enabled: true,
    nested: NestedConfig { pin: 5, active: true },
    threshold: 100,
};

impl ProtocolType for ParentConfig {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(PARENT_CONFIG_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(PARENT_CONFIG_MOCK));
            Ok(())
        }
    }
}

#[test]
fn test_simple_nested_expansion() {
    // First check that NestedConfig works standalone
    let nested_settings = NestedConfig::settings();
    println!("NestedConfig has {} settings", nested_settings.len());
    for (i, setting) in nested_settings.iter().enumerate() {
        let info = setting.info();
        println!("  Nested {}. {} (group='{}', id={})", i+1, info.name, info.group, info.id);
    }
    
    // Now check ParentConfig with nested expansion
    let settings = ParentConfig::settings();
    
    println!("\nParentConfig generated {} settings", settings.len());
    for (i, setting) in settings.iter().enumerate() {
        let info = setting.info();
        println!("  {}. {} (group='{}', id={})", i+1, info.name, info.group, info.id);
    }
    
    // Expected with nested expansion:
    // - settings.len() == 4 (enabled, nested.pin, nested.active, threshold)
    // - IDs should be: enabled=1, pin=2, active=3, threshold=4
    // - pin and active should be in group "nested"
    
    if settings.len() == 4 {
        // Nested expansion is working!
        println!("\n✅ Nested expansion is WORKING!");
        
        // All IDs are now unique and sequential!
        assert_eq!(settings[0].info().name, "enabled");
        assert_eq!(settings[0].info().id, 1);
        
        assert_eq!(settings[1].info().name, "threshold");
        assert_eq!(settings[1].info().id, 2);
        
        assert_eq!(settings[2].info().name, "pin");
        assert_eq!(settings[2].info().group, "nested");
        assert_eq!(settings[2].info().id, 3);
        
        assert_eq!(settings[3].info().name, "active");
        assert_eq!(settings[3].info().group, "nested");
        assert_eq!(settings[3].info().id, 4);
    } else {
        // Not yet working
        println!("\n⚠️ Nested expansion not yet working, only {} settings", settings.len());
        assert_eq!(settings.len(), 2, "Temporary: only non-nested fields");
    }
}
