/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_core::settings::{
    AppCache, GlobalSettings, PROFILE_GAMMA_SETTING_ID, PROFILE_NAME_SETTING_ID, Profile,
    all_setting_descriptors, apply_global_settings_setting, apply_profiles_setting, dispatch_get,
    dispatch_get_default, find_setting_descriptor, validate_setting,
};
use supren_protocol::storage::entity_key;
use supren_protocol::{EntityValue, ProtocolSettings};

// GlobalSettings: 7 original + 54 io_config leaves (5ui×2 + 2enc×2 + 8trim×2 + 4two×2 + 4three×4)
const GS_COUNT: usize = 61;
// Profile: name, counter, brightness, contrast, gamma, pixel_clock = 6
const PROFILE_COUNT: usize = 6;

#[test]
fn test_settings_validation() {
    let mut settings = GlobalSettings::default();
    settings.active_profile = 200;
    settings.target_fps = 250;
    settings.volume = 150;

    let validated = settings.validate();
    assert_eq!(validated.active_profile, 63);
    assert_eq!(validated.target_fps, 120);
    assert_eq!(validated.volume, 100);
}

#[test]
fn test_settings_validated_setters() {
    let mut settings = GlobalSettings::default();

    settings.set_volume(200);
    assert_eq!(settings.volume, 100);

    settings.set_volume(50);
    assert_eq!(settings.volume, 50);

    settings.set_target_fps(500);
    assert_eq!(settings.target_fps, 120);

    settings.set_target_fps(5);
    assert_eq!(settings.target_fps, 10);

    settings.set_active_profile(100);
    assert_eq!(settings.active_profile, 63);
}

#[test]
fn test_nested_pin_range_validation() {
    let mut gs = GlobalSettings::default();
    gs.io_config.ui.left.pin = 30; // out of range (max 29)
    let validated = gs.validate();
    assert_eq!(validated.io_config.ui.left.pin, 29);

    gs.io_config.encoder.a.pin = 255;
    let validated = gs.validate();
    assert_eq!(validated.io_config.encoder.a.pin, 29);
}

#[test]
fn test_nested_defaults() {
    let gs = GlobalSettings::default();
    // io_config is a real RadioIOConfig, usable directly
    assert_eq!(gs.io_config.ui.left.pin, 0);
    assert_eq!(gs.io_config.ui.up.pin, 1);
    assert_eq!(gs.io_config.encoder.a.pin, 5);
    assert_eq!(gs.io_config.encoder.b.pin, 6);
    assert_eq!(gs.io_config.trims.roll_up.pin, 7);
    assert_eq!(gs.io_config.switches.two_pos[0].pin.pin, 15);
    assert_eq!(gs.io_config.switches.three_pos[0].high.pin, 19);
    assert_eq!(gs.io_config.switches.three_pos[3].low.pin, 26);
}

#[test]
fn test_profile_name_text_helpers() {
    let mut profile = Profile::default();
    profile.set_name("Test Profile");
    assert_eq!(profile.name_str(), "Test Profile");

    profile.set_name("This is a very long profile name");
    assert_eq!(profile.name_str().len(), 16);

    profile.set_name("");
    assert_eq!(profile.name_str(), "");
}

#[test]
fn test_storage_key_profile() {
    assert_eq!(entity_key::<GlobalSettings>(None), 1);
    assert_eq!(entity_key::<Profile>(Some(0)), 2);
    assert_eq!(entity_key::<Profile>(Some(5)), 7);
    assert_eq!(entity_key::<Profile>(Some(63)), 65);
}

#[test]
fn test_descriptors() {
    let gs_descs = GlobalSettings::settings();
    assert_eq!(gs_descs.len(), GS_COUNT);
    assert_eq!(gs_descs[0].id, 1);
    assert_eq!(gs_descs[0].name, "version");

    // First io_config descriptor (id 8) should be io_config.ui.left.pin
    assert_eq!(gs_descs[7].name, "io_config.ui.left.pin");

    let p_descs = Profile::settings();
    assert_eq!(p_descs.len(), PROFILE_COUNT);
    assert_eq!(p_descs[0].id, (GS_COUNT as u16) + 1);
    assert_eq!(p_descs[0].name, "name");
}

#[test]
fn test_dispatch_get_volume() {
    let cache = AppCache::default();
    assert!(dispatch_get(1, &cache).is_some());
    // ID 5 = volume (u8 = 25)
    let val = dispatch_get(5, &cache).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 25);
    } else {
        panic!("expected U8");
    }
}

#[test]
fn test_dispatch_get_nested_pin() {
    let cache = AppCache::default();
    // ID 8 = io_config.ui.left.pin (u8 = 0)
    let val = dispatch_get(8, &cache).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 0);
    } else {
        panic!("expected U8 for nested pin");
    }
}

#[test]
fn test_validate_setting() {
    assert!(validate_setting(5, &[100u8]).is_ok());
    assert!(validate_setting(5, &[101u8]).is_err());
    // version (id=1, readonly)
    assert!(validate_setting(1, &[0u8, 0u8]).is_err());
    // io_config.ui.left.pin (id=8), max=29
    assert!(validate_setting(8, &[29u8]).is_ok());
    assert!(validate_setting(8, &[30u8]).is_err());
}

#[test]
fn test_find_descriptor() {
    let desc = find_setting_descriptor(1).unwrap();
    assert_eq!(desc.name, "version");
    assert_eq!(desc.entity_group, 0);

    assert!(find_setting_descriptor(9999).is_none());
}

#[test]
fn test_all_descriptors_count() {
    assert_eq!(all_setting_descriptors().len(), GS_COUNT + PROFILE_COUNT);
}

#[test]
fn test_partial_eq_generated() {
    let a = Profile::default();
    let b = Profile::default();
    assert_eq!(a, b);

    let mut c = Profile::default();
    c.brightness = 0;
    assert_ne!(a, c);
}

#[test]
fn test_global_settings_partial_eq_nested() {
    let a = GlobalSettings::default();
    let b = GlobalSettings::default();
    assert_eq!(a, b);

    let mut c = GlobalSettings::default();
    c.io_config.ui.left.pin = 10;
    assert_ne!(a, c);
}

#[test]
fn test_array_step_increment() {
    let gs = GlobalSettings::default();
    // two_pos[0..3].pin.pin: start=15, step=1
    assert_eq!(gs.io_config.switches.two_pos[0].pin.pin, 15);
    assert_eq!(gs.io_config.switches.two_pos[1].pin.pin, 16);
    assert_eq!(gs.io_config.switches.two_pos[2].pin.pin, 17);
    assert_eq!(gs.io_config.switches.two_pos[3].pin.pin, 18);
    // three_pos[0..3].high.pin: start=(15+4)=19, step=2
    assert_eq!(gs.io_config.switches.three_pos[0].high.pin, 19);
    assert_eq!(gs.io_config.switches.three_pos[1].high.pin, 21);
    assert_eq!(gs.io_config.switches.three_pos[2].high.pin, 23);
    assert_eq!(gs.io_config.switches.three_pos[3].high.pin, 25);
    // three_pos[0..3].low.pin: start=(15+4+1)=20, step=2
    assert_eq!(gs.io_config.switches.three_pos[0].low.pin, 20);
    assert_eq!(gs.io_config.switches.three_pos[1].low.pin, 22);
    assert_eq!(gs.io_config.switches.three_pos[3].low.pin, 26);
}

#[test]
fn test_apply_global_settings_setting() {
    let mut gs = GlobalSettings::default();

    // ID 5 = volume (u8, default=25, max=100)
    assert!(apply_global_settings_setting(5, &[50u8], &mut gs));
    assert_eq!(gs.volume, 50);

    // ID 8 = io_config.ui.left.pin (u8, default=0, max=29)
    assert!(apply_global_settings_setting(8, &[20u8], &mut gs));
    assert_eq!(gs.io_config.ui.left.pin, 20);

    // Readonly field (id=1=version) must fail
    assert!(!apply_global_settings_setting(1, &[2u8, 0u8], &mut gs));

    // Out-of-range (volume max=100) must fail
    assert!(!apply_global_settings_setting(5, &[101u8], &mut gs));

    // Wrong group (Profile id=64) must fail
    assert!(!apply_global_settings_setting(64, &[200u8], &mut gs));
}

#[test]
fn test_apply_profiles_setting() {
    let mut profile = Profile::default();

    // ID 64 = brightness (u8, default=128, range 0..=255)
    assert!(apply_profiles_setting(64, &[200u8], &mut profile));
    assert_eq!(profile.brightness, 200);

    // Wrong group (GlobalSettings id=5) must fail
    assert!(!apply_profiles_setting(5, &[50u8], &mut profile));
}

#[test]
fn test_dispatch_get_array_elem() {
    let cache = AppCache::default();

    // ID 40 = io_config.switches.two_pos[1].pin.pin (default=16)
    let val = dispatch_get(40, &cache).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 16);
    } else {
        panic!("expected U8");
    }

    // ID 46 = io_config.switches.three_pos[0].high.pin (default=19)
    let val = dispatch_get(46, &cache).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 19);
    } else {
        panic!("expected U8");
    }
}

#[test]
fn test_dispatch_get_default() {
    // ID 5 = volume, default=25
    let val = dispatch_get_default(5).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 25);
    } else {
        panic!("expected U8");
    }

    // ID 40 = two_pos[1].pin.pin, default=16
    let val = dispatch_get_default(40).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 16);
    } else {
        panic!("expected U8");
    }
}

#[test]
fn test_dispatch_get_enum() {
    let cache = AppCache::default();

    // ID 9 = io_config.ui.left.active (Enum, Active::Low=1)
    let val = dispatch_get(9, &cache).unwrap();
    if let EntityValue::Enum(v) = val {
        assert_eq!(v, 1);
    } else {
        panic!("expected Enum");
    }
}

#[test]
fn test_apply_bytes_trailing_cleared() {
    let mut profile = Profile::default();
    profile.name = [b'X'; 16];
    assert!(apply_profiles_setting(
        PROFILE_NAME_SETTING_ID,
        b"Hi",
        &mut profile
    ));
    assert_eq!(&profile.name[..2], b"Hi");
    assert_eq!(&profile.name[2..], &[0u8; 14]);
}

#[test]
fn test_validate_f32_nan_rejected() {
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &f32::NAN.to_le_bytes()).is_err());
}

#[test]
fn test_validate_f32_inf_rejected() {
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &f32::INFINITY.to_le_bytes()).is_err());
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &f32::NEG_INFINITY.to_le_bytes()).is_err());
}

#[test]
fn test_validate_f32_range() {
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &2.2f32.to_le_bytes()).is_ok());
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &0.5f32.to_le_bytes()).is_ok());
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &5.0f32.to_le_bytes()).is_ok());
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &0.4f32.to_le_bytes()).is_err());
    assert!(validate_setting(PROFILE_GAMMA_SETTING_ID, &5.1f32.to_le_bytes()).is_err());
}

#[test]
fn test_validate_setting_array() {
    // ID 40 = two_pos[1].pin.pin, max=29
    assert!(validate_setting(40, &[29u8]).is_ok());
    assert!(validate_setting(40, &[30u8]).is_err());

    // ID 39 = two_pos[0].pin.active (Enum: Active::High=0, Active::Low=1)
    assert!(validate_setting(39, &[0u8]).is_ok());
    assert!(validate_setting(39, &[1u8]).is_ok());
    assert!(validate_setting(39, &[2u8]).is_err());
}
