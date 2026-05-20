/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::{Protocol, ProtocolSettings, SettingDescriptor};
use supren_protocol::protocol_type::ProtocolType;

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct ConstrainedSettings {
    #[protocol(min = 0, max = 100)]
    pub volume: u8,

    #[protocol(min = 10, max = 240)]
    pub fps: u16,

    #[protocol(min = 1000, max = 5000)]
    pub rate: u32,

    pub enabled: bool, // No min/max for bool
}

static mut CONSTRAINED_SETTINGS_MOCK: ConstrainedSettings = ConstrainedSettings {
    volume: 50,
    fps: 60,
    rate: 3000,
    enabled: true,
};

impl ProtocolType for ConstrainedSettings {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(CONSTRAINED_SETTINGS_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(CONSTRAINED_SETTINGS_MOCK));
            Ok(())
        }
    }
}

#[test]
fn test_min_max_constraints() {
    let settings = ConstrainedSettings::settings();

    // Check volume has u8 constraints
    if let SettingDescriptor::U8 { info, min, max, .. } = &settings[0] {
        assert_eq!(info.name, "volume");
        assert_eq!(min, &Some(0));
        assert_eq!(max, &Some(100));
    } else {
        panic!("Expected U8 descriptor");
    }

    // Check fps has u16 constraints
    if let SettingDescriptor::U16 { info, min, max, .. } = &settings[1] {
        assert_eq!(info.name, "fps");
        assert_eq!(min, &Some(10));
        assert_eq!(max, &Some(240));
    } else {
        panic!("Expected U16 descriptor");
    }

    // Check rate has u32 constraints
    if let SettingDescriptor::U32 { info, min, max, .. } = &settings[2] {
        assert_eq!(info.name, "rate");
        assert_eq!(min, &Some(1000));
        assert_eq!(max, &Some(5000));
    } else {
        panic!("Expected U32 descriptor");
    }

    // Bool has no min/max
    if let SettingDescriptor::Bool { info, .. } = &settings[3] {
        assert_eq!(info.name, "enabled");
    } else {
        panic!("Expected Bool descriptor");
    }
}

#[test]
fn test_no_constraints() {
    #[derive(Protocol)]
    #[protocol(kind = "setting")]
    struct UnconstrainedSettings {
        pub value: u32, // No min/max specified
    }
    
    static mut UNCONSTRAINED_MOCK: UnconstrainedSettings = UnconstrainedSettings { value: 0 };
    
    impl ProtocolType for UnconstrainedSettings {
        fn protocol_ref() -> &'static Self {
            unsafe { &*core::ptr::addr_of!(UNCONSTRAINED_MOCK) }
        }
        
        fn protocol_update<F>(f: F) -> Result<(), ()>
        where
            F: FnOnce(&mut Self),
        {
            unsafe {
                f(&mut *core::ptr::addr_of_mut!(UNCONSTRAINED_MOCK));
                Ok(())
            }
        }
    }

    let settings = UnconstrainedSettings::settings();

    if let SettingDescriptor::U32 { min, max, .. } = &settings[0] {
        assert_eq!(min, &None);
        assert_eq!(max, &None);
    } else {
        panic!("Expected U32 descriptor");
    }
}
