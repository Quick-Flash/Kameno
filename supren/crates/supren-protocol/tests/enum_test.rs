/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::{Protocol, ProtocolEnum};

#[derive(Protocol)]
#[repr(u8)]
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
    Pulse = 3,
}

#[derive(Protocol)]
#[repr(u8)]
enum RadioMode {
    Disabled = 0,
    Receive = 1,
    Transmit = 2,
    #[protocol(hidden)] // This variant won't appear in protocol
    Debug = 255,
}

#[test]
fn test_enum_variants() {
    let variants = OutputMode::variants();

    assert_eq!(variants.len(), 4);

    assert_eq!(variants[0].value, 0);
    assert_eq!(variants[0].name, "Off");

    assert_eq!(variants[1].value, 1);
    assert_eq!(variants[1].name, "Dim");

    assert_eq!(variants[2].value, 2);
    assert_eq!(variants[2].name, "Bright");

    assert_eq!(variants[3].value, 3);
    assert_eq!(variants[3].name, "Pulse");
}

#[test]
fn test_enum_with_hidden() {
    let variants = RadioMode::variants();

    // Only 3 variants exposed (Debug is hidden)
    assert_eq!(variants.len(), 3);

    assert_eq!(variants[0].value, 0);
    assert_eq!(variants[0].name, "Disabled");

    assert_eq!(variants[1].value, 1);
    assert_eq!(variants[1].name, "Receive");

    assert_eq!(variants[2].value, 2);
    assert_eq!(variants[2].name, "Transmit");

    // Debug variant is not in the list
    for variant in variants {
        assert_ne!(variant.name, "Debug");
    }
}

#[test]
fn test_const_variants() {
    // Access via const
    let variants = &OutputMode::PROTOCOL_VARIANTS;
    assert_eq!(variants.len(), 4);
    assert_eq!(variants[0].name, "Off");
}
