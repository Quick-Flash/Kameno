/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Integration tests for protocol_defaults macro.

// Import constraint macros - they're only used inside #[protocol_defaults]
#[allow(unused_imports)]
use supren_settings::*;

use supren_settings_macros::protocol_defaults;

const VERSION: u16 = 1;

// The macros are parsed by the proc macro, not expanded in this context
protocol_defaults! {
    struct TestSettings {
        version: readOnly!(type = u16, value = VERSION),
        volume: constraint!(type = u8, default = 25, min = 0, max = 100),
        brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
    }
}

#[test]
fn test_protocol_defaults_generates_struct() {
    let settings = TestSettings::const_default();
    assert_eq!(settings.version, 1);
    assert_eq!(settings.volume, 25);
    assert_eq!(settings.brightness, 128);
}

#[test]
fn test_struct_has_correct_types() {
    let settings = TestSettings::const_default();

    // These would fail to compile if types were wrong
    let _v: u16 = settings.version;
    let _vol: u8 = settings.volume;
    let _b: u8 = settings.brightness;
}
