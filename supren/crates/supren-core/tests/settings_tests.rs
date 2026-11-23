/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_core::settings::{
    _SelectionState, AppCache, GLOBAL_SETTINGS_VOLUME_SETTING_ID, GlobalSettings,
    PROFILE_NAME_SETTING_ID, Profile, all_setting_descriptors, apply_global_settings_setting,
    apply_profiles_setting, dispatch_get, dispatch_get_default, find_setting_descriptor,
    validate_setting,
};
use supren_protocol::storage::entity_key;
use supren_protocol::{EntityValue, ProtocolSettings};

// GlobalSettings: version, target_fps, volume, backlight, startup_time_ms,
//                 animation_time_ms, overclock_preset, stick_mode, theme = 9 fields
// active_profile/profiles index now lives in _SelectionState (auto-generated).
const GS_COUNT: usize = 9;
// Profile: name, four trim offsets, 16 channel sources = 21 fields
const PROFILE_COUNT: usize = 21;
// _SelectionState: profiles = 1 field
const SELECTION_COUNT: usize = 1;

// Profile IDs start immediately after GlobalSettings
// GS_COUNT+1=name, GS_COUNT+2..=GS_COUNT+5=trim offsets (roll first)
const VOLUME: u16 = GLOBAL_SETTINGS_VOLUME_SETTING_ID;
const TRIM_ROLL: u16 = PROFILE_NAME_SETTING_ID + 1;

#[test]
fn test_settings_validation() {
    let mut settings = GlobalSettings::default();
    settings.target_fps = 250;
    settings.volume = 150;

    let validated = settings.validate();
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

    // target_fps's valid range is 60..=120 — below-range clamps to the floor.
    settings.set_target_fps(5);
    assert_eq!(settings.target_fps, 60);
}

#[test]
fn test_selection_state_validation() {
    // _SelectionState.profiles validated: should clamp to 0..255 (no constraint enforced here)
    let sel = _SelectionState::const_default();
    assert_eq!(sel.profiles, 0);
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
    assert_eq!(gs_descs[2].name, "volume");

    let p_descs = Profile::settings();
    assert_eq!(p_descs.len(), PROFILE_COUNT);
    assert_eq!(p_descs[0].id, (GS_COUNT as u16) + 1);
    assert_eq!(p_descs[0].name, "name");

    let sel_descs = _SelectionState::settings();
    assert_eq!(sel_descs.len(), SELECTION_COUNT);
    assert_eq!(sel_descs[0].name, "profiles");
}

#[test]
fn test_dispatch_get_volume() {
    let cache = AppCache::default();
    assert!(dispatch_get(1, &cache).is_some());
    let val = dispatch_get(VOLUME, &cache).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 25);
    } else {
        panic!("expected U8");
    }
}

#[test]
fn test_validate_setting() {
    // volume (0..=100)
    assert!(validate_setting(VOLUME, &[100u8]).is_ok());
    assert!(validate_setting(VOLUME, &[101u8]).is_err());
    // version (id=1, readonly)
    assert!(validate_setting(1, &[0u8, 0u8]).is_err());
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
    assert_eq!(
        all_setting_descriptors().len(),
        GS_COUNT + PROFILE_COUNT + SELECTION_COUNT
    );
}

#[test]
fn test_partial_eq_generated() {
    let a = Profile::default();
    let b = Profile::default();
    assert_eq!(a, b);

    let mut c = Profile::default();
    c.trim_offsets.roll = 1;
    assert_ne!(a, c);
}

#[test]
fn test_global_settings_partial_eq() {
    let a = GlobalSettings::default();
    let b = GlobalSettings::default();
    assert_eq!(a, b);

    let mut c = GlobalSettings::default();
    c.volume = 99;
    assert_ne!(a, c);
}

#[test]
fn test_apply_global_settings_setting() {
    let mut gs = GlobalSettings::default();

    // volume (u8, default=25, max=100)
    assert!(apply_global_settings_setting(VOLUME, &[50u8], &mut gs));
    assert_eq!(gs.volume, 50);

    // Readonly field (id=1=version) must fail
    assert!(!apply_global_settings_setting(1, &[2u8, 0u8], &mut gs));

    // Out-of-range (volume max=100) must fail
    assert!(!apply_global_settings_setting(VOLUME, &[101u8], &mut gs));

    // Wrong group (Profile trim roll) must fail
    assert!(!apply_global_settings_setting(
        TRIM_ROLL,
        &[10u8, 0u8],
        &mut gs
    ));
}

#[test]
fn test_apply_profiles_setting() {
    let mut profile = Profile::default();

    // trim roll (i16, default=0, range -100..=100)
    assert!(apply_profiles_setting(
        TRIM_ROLL,
        &42i16.to_le_bytes(),
        &mut profile
    ));
    assert_eq!(profile.trim_offsets.roll, 42);

    // Wrong group (GlobalSettings volume) must fail
    assert!(!apply_profiles_setting(VOLUME, &[50u8], &mut profile));
}

#[test]
fn test_dispatch_get_default() {
    // volume, default=25
    let val = dispatch_get_default(VOLUME).unwrap();
    if let EntityValue::U8(v) = val {
        assert_eq!(v, 25);
    } else {
        panic!("expected U8");
    }

    // trim roll, default=0
    let val = dispatch_get_default(TRIM_ROLL).unwrap();
    if let EntityValue::I16(v) = val {
        assert_eq!(v, 0);
    } else {
        panic!("expected I16");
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
fn every_setting_descriptor_fits_protocol_frame() {
    use supren_protocol::{codec::encode_entity_info, frame::MAX_PAYLOAD_SIZE};

    let mut payload = [0; MAX_PAYLOAD_SIZE];
    for descriptor in supren_core::settings::all_setting_descriptors() {
        assert_ne!(
            encode_entity_info(descriptor, &mut payload),
            0,
            "setting {} exceeds schema frame capacity",
            descriptor.id,
        );
    }
}
