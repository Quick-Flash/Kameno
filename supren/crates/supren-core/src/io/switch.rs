/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::radio_io::InputHelper;
use crate::io::{ThreePosSwitchConfig, TwoPosSwitchConfig};
use crate::{ThreePosSwitchPosition, TwoPosSwitchPosition};
use supren_no_panic::no_panic;

pub struct TwoPositionSwitch;

impl TwoPositionSwitch {
    #[inline]
    #[no_panic]
    pub fn decode(io: u32, cfg: &TwoPosSwitchConfig) -> TwoPosSwitchPosition {
        if InputHelper::apply_active(io, &cfg.pin) {
            TwoPosSwitchPosition::High
        } else {
            TwoPosSwitchPosition::Low
        }
    }
}

pub struct ThreePositionSwitch;

impl ThreePositionSwitch {
    #[inline]
    #[no_panic]
    pub fn decode(io: u32, cfg: &ThreePosSwitchConfig) -> ThreePosSwitchPosition {
        let active_high = InputHelper::apply_active(io, &cfg.high);
        let active_low = InputHelper::apply_active(io, &cfg.low);

        match (active_high, active_low) {
            (true, false) => ThreePosSwitchPosition::High,
            (false, true) => ThreePosSwitchPosition::Low,
            _ => ThreePosSwitchPosition::Middle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{Active, InputConfig};

    #[test]
    fn two_pos_switch_high() {
        let mut io = 0;
        io |= 1 << 5;
        let config = TwoPosSwitchConfig {
            pin: InputConfig {
                pin: 5,
                active: Active::High,
            },
        };
        let state = TwoPositionSwitch::decode(io, &config);
        assert_eq!(state, TwoPosSwitchPosition::High);
    }

    #[test]
    fn two_pos_switch_low() {
        let mut io = 0;
        io |= 1 << 4;
        let config = TwoPosSwitchConfig {
            pin: InputConfig {
                pin: 5,
                active: Active::High,
            },
        };
        let state = TwoPositionSwitch::decode(io, &config);
        assert_eq!(state, TwoPosSwitchPosition::Low);
    }

    #[test]
    fn two_pos_switch_active_low() {
        let mut io = 0;
        io |= 1 << 5;
        let config = TwoPosSwitchConfig {
            pin: InputConfig {
                pin: 5,
                active: Active::Low,
            },
        };
        let state = TwoPositionSwitch::decode(io, &config);
        assert_eq!(state, TwoPosSwitchPosition::Low);
    }

    #[test]
    fn three_pos_switch_high() {
        let mut io = 0;
        io |= 1 << 5;
        let config = ThreePosSwitchConfig {
            high: InputConfig {
                pin: 5,
                active: Active::High,
            },
            low: InputConfig {
                pin: 6,
                active: Active::High,
            },
        };
        let state = ThreePositionSwitch::decode(io, &config);
        assert_eq!(state, ThreePosSwitchPosition::High);
    }

    #[test]
    fn three_pos_switch_low() {
        let mut io = 0;
        io |= 1 << 6;
        let config = ThreePosSwitchConfig {
            high: InputConfig {
                pin: 5,
                active: Active::High,
            },
            low: InputConfig {
                pin: 6,
                active: Active::High,
            },
        };
        let state = ThreePositionSwitch::decode(io, &config);
        assert_eq!(state, ThreePosSwitchPosition::Low);
    }

    #[test]
    fn three_pos_switch_active_low() {
        let mut io = 0;
        io |= 1 << 5;
        let config = ThreePosSwitchConfig {
            high: InputConfig {
                pin: 5,
                active: Active::Low,
            },
            low: InputConfig {
                pin: 6,
                active: Active::Low,
            },
        };
        let state = ThreePositionSwitch::decode(io, &config);
        assert_eq!(state, ThreePosSwitchPosition::Low);
    }

    #[test]
    fn three_pos_switch_middle() {
        let mut io = 0;
        io |= 1 << 5;
        io |= 1 << 6;
        let config = ThreePosSwitchConfig {
            high: InputConfig {
                pin: 5,
                active: Active::High,
            },
            low: InputConfig {
                pin: 6,
                active: Active::High,
            },
        };
        let state = ThreePositionSwitch::decode(io, &config);
        assert_eq!(state, ThreePosSwitchPosition::Middle);
    }
}
