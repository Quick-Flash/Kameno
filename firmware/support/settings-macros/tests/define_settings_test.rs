/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use kameno_protocol::{DataType, EntityValue, ProtocolSettings, storage::StorageEntity};
use kameno_settings_macros::define_settings;

// Minimal enum used in enum-field tests
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
enum TestMode {
    Off = 0,
    Low = 1,
    High = 2,
}

impl postcard::experimental::max_size::MaxSize for TestMode {
    const POSTCARD_MAX_SIZE: usize = 1;
}

impl kameno_protocol::ProtocolEnum for TestMode {
    const VARIANTS: &'static [kameno_protocol::EnumVariant] = &[
        kameno_protocol::EnumVariant {
            name: "Off",
            value: 0,
        },
        kameno_protocol::EnumVariant {
            name: "Low",
            value: 1,
        },
        kameno_protocol::EnumVariant {
            name: "High",
            value: 2,
        },
    ];
}

// The macro under test. One non-instanced struct, one instanced struct.
define_settings! {
    pub struct Widget {
        #[readonly]
        version: u16 = 42,
        count: u8 = 10 in 0..=100,
        rate: f32 = 1.0 in 0.1..=10.0,
        label: [u8; 8] = "hello",
        mode: TestMode = TestMode::Off,
    }

    pub struct Config {
        threshold: i16 = -5 in -128..=127,
        enabled: bool = false,
    }

    registry TestRegistry {
        widget: Widget,
        configs: Config[4],
    }
}

// ── struct defaults ───────────────────────────────────────────────────────────

#[test]
fn widget_const_default() {
    let w = Widget::const_default();
    assert_eq!(w.version, 42);
    assert_eq!(w.count, 10);
    assert!((w.rate - 1.0).abs() < f32::EPSILON);
    assert_eq!(w.mode, TestMode::Off);
    assert_eq!(&w.label[..5], b"hello");
    assert_eq!(&w.label[5..], &[0u8; 3]);
}

#[test]
fn widget_default_trait_matches_const_default() {
    let a = Widget::const_default();
    let b = Widget::default();
    assert_eq!(a.version, b.version);
    assert_eq!(a.count, b.count);
}

#[test]
fn config_const_default() {
    let c = Config::const_default();
    assert_eq!(c.threshold, -5);
    assert!(!c.enabled);
}

// ── validate() ───────────────────────────────────────────────────────────────

#[test]
fn validate_clamps_count_high() {
    let mut w = Widget::const_default();
    w.count = 200;
    assert_eq!(w.validate().count, 100);
}

#[test]
fn validate_clamps_count_ok() {
    let mut w = Widget::const_default();
    w.count = 50;
    assert_eq!(w.validate().count, 50);
}

#[test]
fn validate_clamps_rate() {
    let mut w = Widget::const_default();
    w.rate = 0.0;
    let v = w.validate();
    assert!(
        (v.rate - 0.1).abs() < 1e-5,
        "expected clamp to 0.1, got {}",
        v.rate
    );
    w.rate = 999.0;
    assert!((w.validate().rate - 10.0).abs() < 1e-5);
}

#[test]
fn validate_does_not_touch_readonly() {
    let mut w = Widget::const_default();
    w.version = 999;
    // readonly: no clamping applied — value preserved as-is
    assert_eq!(w.validate().version, 999);
}

#[test]
fn validate_clamps_threshold() {
    let mut c = Config::const_default();
    c.threshold = 200;
    assert_eq!(c.validate().threshold, 127);
    c.threshold = -200;
    assert_eq!(c.validate().threshold, -128);
}

// ── setters ───────────────────────────────────────────────────────────────────

#[test]
fn set_count_clamps() {
    let mut w = Widget::const_default();
    w.set_count(150);
    assert_eq!(w.count, 100);
    w.set_count(50);
    assert_eq!(w.count, 50);
}

#[test]
fn set_rate_clamps() {
    let mut w = Widget::const_default();
    w.set_rate(-1.0);
    assert!((w.rate - 0.1).abs() < 1e-5);
    w.set_rate(20.0);
    assert!((w.rate - 10.0).abs() < 1e-5);
}

// No set_version because version is #[readonly]
// Verified at compile time: the method simply doesn't exist.

#[test]
fn set_threshold_clamps() {
    let mut c = Config::const_default();
    c.set_threshold(200);
    assert_eq!(c.threshold, 127);
    c.set_threshold(-200);
    assert_eq!(c.threshold, -128);
}

// ── ProtocolSettings descriptors ─────────────────────────────────────────────

#[test]
fn widget_descriptor_count() {
    // version, count, rate, label, mode = 5 descriptors
    assert_eq!(Widget::DESCRIPTOR_COUNT, 5);
    assert_eq!(Widget::settings().len(), 5);
}

#[test]
fn widget_descriptor_ids_start_at_1() {
    let descs = Widget::settings();
    assert_eq!(descs[0].id, 1); // version
    assert_eq!(descs[1].id, 2); // count
    assert_eq!(descs[2].id, 3); // rate
    assert_eq!(descs[3].id, 4); // label
    assert_eq!(descs[4].id, 5); // mode
}

#[test]
fn widget_descriptor_names() {
    let descs = Widget::settings();
    assert_eq!(descs[0].name, "version");
    assert_eq!(descs[1].name, "count");
    assert_eq!(descs[2].name, "rate");
    assert_eq!(descs[3].name, "label");
    assert_eq!(descs[4].name, "mode");
}

#[test]
fn widget_descriptor_entity_group_0() {
    for d in Widget::settings() {
        assert_eq!(d.entity_group, 0);
    }
}

#[test]
fn config_descriptor_ids_follow_widget() {
    let descs = Config::settings();
    // Config starts right after Widget's 5 fields → ID 6
    assert_eq!(descs[0].id, 6); // threshold
    assert_eq!(descs[1].id, 7); // enabled
}

#[test]
fn config_descriptor_entity_group_1() {
    for d in Config::settings() {
        assert_eq!(d.entity_group, 1);
    }
}

#[test]
fn version_descriptor_is_readonly() {
    let d = &Widget::settings()[0];
    assert!(d.is_readonly(), "version must be readonly");
}

#[test]
fn count_descriptor_has_min_max() {
    let d = &Widget::settings()[1];
    assert!(!d.is_readonly());
    assert!(d.has_min());
    assert!(d.has_max());
}

#[test]
fn label_descriptor_datatype_is_bytes() {
    let d = &Widget::settings()[3];
    assert_eq!(d.data_type(), DataType::Bytes);
    assert_eq!(d.bytes_len(), 8);
}

#[test]
fn mode_descriptor_datatype_is_enum() {
    let d = &Widget::settings()[4];
    assert_eq!(d.data_type(), DataType::Enum);
    assert!(d.enum_variants.is_some());
    let variants = d.enum_variants.unwrap();
    assert_eq!(variants.len(), 3);
    assert_eq!(variants[0].name, "Off");
}

// ── StorageEntity keys ────────────────────────────────────────────────────────

#[test]
fn widget_storage_key_1() {
    use kameno_protocol::storage::entity_key;
    assert_eq!(Widget::STORAGE_KEY, 1);
    const { assert!(!Widget::IS_INSTANCED) };
    assert_eq!(entity_key::<Widget>(None), 1);
}

#[test]
fn config_storage_key_instanced() {
    use kameno_protocol::storage::entity_key;
    assert_eq!(Config::STORAGE_KEY, 2);
    const { assert!(Config::IS_INSTANCED) };
    assert_eq!(Config::INSTANCE_COUNT, 4);
    assert_eq!(entity_key::<Config>(Some(0)), 2);
    assert_eq!(entity_key::<Config>(Some(3)), 5);
}

// ── AppCache ──────────────────────────────────────────────────────────────────

#[test]
fn app_cache_fields_exist() {
    let cache = AppCache::const_default();
    // Non-instanced → field name is `widget`
    assert_eq!(cache.widget.version, 42);
    // Instanced → field name is `active_configs`
    assert_eq!(cache.active_configs.threshold, -5);
}

// ── dispatch_get ──────────────────────────────────────────────────────────────

#[test]
fn dispatch_get_version() {
    let cache = AppCache::const_default();
    let val = dispatch_get(1, &cache).expect("id 1 must exist");
    assert!(matches!(val, EntityValue::U16(42)));
}

#[test]
fn dispatch_get_count() {
    let mut cache = AppCache::const_default();
    cache.widget.count = 77;
    let val = dispatch_get(2, &cache).expect("id 2 must exist");
    assert!(matches!(val, EntityValue::U8(77)));
}

#[test]
fn dispatch_get_rate() {
    let cache = AppCache::const_default();
    let val = dispatch_get(3, &cache).expect("id 3 must exist");
    if let EntityValue::F32(v) = val {
        assert!((v - 1.0).abs() < f32::EPSILON);
    } else {
        panic!("expected F32, got {:?}", val);
    }
}

#[test]
fn dispatch_get_label_bytes() {
    let cache = AppCache::const_default();
    let val = dispatch_get(4, &cache).expect("id 4 must exist");
    if let EntityValue::Bytes(b) = val {
        assert_eq!(b.len(), 8);
        assert_eq!(&b[..5], b"hello");
    } else {
        panic!("expected Bytes, got {:?}", val);
    }
}

#[test]
fn dispatch_get_mode_enum() {
    let cache = AppCache::const_default();
    let val = dispatch_get(5, &cache).expect("id 5 must exist");
    assert!(matches!(val, EntityValue::Enum(0)));
}

#[test]
fn dispatch_get_config_threshold() {
    let cache = AppCache::const_default();
    let val = dispatch_get(6, &cache).expect("id 6 must exist");
    // -5i16 as le bytes → [0xfb, 0xff]
    assert!(matches!(val, EntityValue::I16(-5)));
}

#[test]
fn dispatch_get_unknown_id_returns_none() {
    let cache = AppCache::const_default();
    assert!(dispatch_get(999, &cache).is_none());
}

// ── validate_setting ─────────────────────────────────────────────────────────

#[test]
fn validate_setting_readonly_rejects() {
    // id 1 = version (readonly)
    assert!(validate_setting(1, &[0u8, 0u8]).is_err());
}

#[test]
fn validate_setting_count_in_range() {
    assert!(validate_setting(2, &[50u8]).is_ok());
}

#[test]
fn validate_setting_count_out_of_range() {
    assert!(validate_setting(2, &[200u8]).is_err());
}

#[test]
fn validate_setting_unknown_id() {
    assert!(validate_setting(999, &[0u8]).is_err());
}

// ── apply_widget_setting ──────────────────────────────────────────────────────

#[test]
fn apply_widget_setting_count() {
    let mut w = Widget::const_default();
    // id 2 = count (u8)
    let changed = apply_widget_setting(2, &[99u8], &mut w);
    assert!(changed);
    assert_eq!(w.count, 99);
}

#[test]
fn apply_widget_setting_wrong_group_returns_false() {
    let mut w = Widget::const_default();
    // id 6 = threshold (Config, group 1) — should not apply to Widget
    let changed = apply_widget_setting(6, &[0u8, 0u8], &mut w);
    assert!(!changed);
}

#[test]
fn apply_configs_setting_threshold() {
    let mut c = Config::const_default();
    // id 6 = threshold (i16), le bytes for 100i16
    let changed = apply_configs_setting(6, &100i16.to_le_bytes(), &mut c);
    assert!(changed);
    assert_eq!(c.threshold, 100);
}

// ── find_setting_descriptor ───────────────────────────────────────────────────

#[test]
fn find_descriptor_by_id() {
    let d = find_setting_descriptor(3).expect("id 3 must exist");
    assert_eq!(d.name, "rate");
}

#[test]
fn find_descriptor_unknown_id_none() {
    assert!(find_setting_descriptor(0).is_none());
    assert!(find_setting_descriptor(999).is_none());
}

// ── all_setting_descriptors ───────────────────────────────────────────────────

#[test]
fn all_descriptors_count() {
    // Widget: 5 fields + Config: 2 fields + the `configs` instance group = 8
    assert_eq!(all_setting_descriptors().len(), 8);
}

#[test]
fn all_descriptors_ordered_by_id() {
    let descs = all_setting_descriptors();
    for w in descs.windows(2) {
        assert!(w[0].id < w[1].id, "descriptors must be ordered by id");
    }
}

// ── upgrading stored values ───────────────────────────────────────────────────

/// Encodes `value` the way storage saves it.
fn stored(value: &impl serde::Serialize) -> Vec<u8> {
    let mut buf = [0u8; 64];
    postcard::to_slice(value, &mut buf).unwrap().to_vec()
}

/// `Widget` as saved before `mode` was appended (postcard encodes a struct
/// as its fields back to back, the same as this tuple).
fn widget_saved_without_mode() -> Vec<u8> {
    stored(&(42u16, 77u8, 2.5f32, *b"saved\0\0\0"))
}

#[test]
fn stored_widget_round_trips() {
    let mut w = Widget::const_default();
    w.count = 77;
    w.mode = TestMode::High;
    assert_eq!(Widget::decode_stored(&stored(&w)), Some(w));
}

#[test]
fn stored_widget_missing_appended_field_keeps_old_values() {
    let w = Widget::decode_stored(&widget_saved_without_mode()).expect("upgrades");
    assert_eq!(w.count, 77);
    assert!((w.rate - 2.5).abs() < f32::EPSILON);
    assert_eq!(&w.label[..5], b"saved");
    assert_eq!(w.mode, Widget::const_default().mode);
}

#[test]
fn stored_widget_cut_inside_a_field_is_rejected() {
    let bytes = widget_saved_without_mode();
    // Drop the last byte of `label`: the value ends mid-field.
    assert_eq!(Widget::decode_stored(&bytes[..bytes.len() - 1]), None);
}

#[test]
fn stored_widget_with_extra_bytes_is_rejected() {
    let mut bytes = stored(&Widget::const_default());
    bytes.push(0);
    assert_eq!(Widget::decode_stored(&bytes), None);
}
