/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(u8)]
#[protocol(kind = "setting")]
pub enum Active {
    High = 0,
    Low = 1,
}

impl Active {
    #[inline]
    pub fn is_active(self, bit: bool) -> bool {
        matches!((self, bit), (Active::High, true) | (Active::Low, false))
    }
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct InputConfig {
    pub pin: u8,
    pub active: Active,
}

// Simple flat structs - no macro needed for these
#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct UIButtonsConfig {
    pub left: InputConfig,
    pub up: InputConfig,
    pub right: InputConfig,
    pub down: InputConfig,
    pub center: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct TrimButtonsConfig {
    pub roll_up: InputConfig,
    pub roll_down: InputConfig,
    pub pitch_up: InputConfig,
    pub pitch_down: InputConfig,
    pub yaw_up: InputConfig,
    pub yaw_down: InputConfig,
    pub throttle_up: InputConfig,
    pub throttle_down: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct TwoPosSwitchConfig {
    pub pin: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct ThreePosSwitchConfig {
    pub high: InputConfig,
    pub low: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct EncoderConfig {
    pub a: InputConfig,
    pub b: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct SwitchesConfig {
    pub two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT],
}

#[derive(
    Copy,
    Clone,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
pub struct RadioIOConfig {
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
    pub trims: TrimButtonsConfig,
    pub switches: SwitchesConfig,
}

impl Default for RadioIOConfig {
    fn default() -> Self {
        Self {
            ui: UIButtonsConfig {
                left: InputConfig {
                    pin: 0,
                    active: Active::Low,
                },
                up: InputConfig {
                    pin: 1,
                    active: Active::Low,
                },
                right: InputConfig {
                    pin: 2,
                    active: Active::Low,
                },
                down: InputConfig {
                    pin: 3,
                    active: Active::Low,
                },
                center: InputConfig {
                    pin: 4,
                    active: Active::Low,
                },
            },
            encoder: EncoderConfig {
                a: InputConfig {
                    pin: 5,
                    active: Active::Low,
                },
                b: InputConfig {
                    pin: 6,
                    active: Active::Low,
                },
            },
            trims: TrimButtonsConfig {
                roll_up: InputConfig {
                    pin: 7,
                    active: Active::Low,
                },
                roll_down: InputConfig {
                    pin: 8,
                    active: Active::Low,
                },
                pitch_up: InputConfig {
                    pin: 9,
                    active: Active::Low,
                },
                pitch_down: InputConfig {
                    pin: 10,
                    active: Active::Low,
                },
                yaw_up: InputConfig {
                    pin: 11,
                    active: Active::Low,
                },
                yaw_down: InputConfig {
                    pin: 12,
                    active: Active::Low,
                },
                throttle_up: InputConfig {
                    pin: 13,
                    active: Active::Low,
                },
                throttle_down: InputConfig {
                    pin: 14,
                    active: Active::Low,
                },
            },
            switches: SwitchesConfig {
                two_pos: [
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: 15,
                            active: Active::Low,
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: 16,
                            active: Active::Low,
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: 17,
                            active: Active::Low,
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: 18,
                            active: Active::Low,
                        },
                    },
                ],
                three_pos: [
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: 19,
                            active: Active::Low,
                        },
                        low: InputConfig {
                            pin: 20,
                            active: Active::Low,
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: 21,
                            active: Active::Low,
                        },
                        low: InputConfig {
                            pin: 22,
                            active: Active::Low,
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: 23,
                            active: Active::Low,
                        },
                        low: InputConfig {
                            pin: 24,
                            active: Active::Low,
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: 25,
                            active: Active::Low,
                        },
                        low: InputConfig {
                            pin: 26,
                            active: Active::Low,
                        },
                    },
                ],
            },
        }
    }
}
