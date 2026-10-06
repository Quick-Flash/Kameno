/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{StickAxisCalibration, StickCalibration};
use supren_no_panic::no_panic;

impl StickAxisCalibration {
    #[no_panic]
    pub fn normalize(self, raw: u16) -> f32 {
        let raw = raw as f32;
        let center = self.center as f32;
        let min = self.min as f32;
        let max = self.max as f32;
        let value = if min <= max {
            if raw < center {
                (raw - center) / (center - min).max(1.0)
            } else {
                (raw - center) / (max - center).max(1.0)
            }
        } else if raw < center {
            (center - raw) / (center - max).max(1.0)
        } else {
            (center - raw) / (min - center).max(1.0)
        };
        value.clamp(-1.0, 1.0)
    }
}

impl StickCalibration {
    #[no_panic]
    pub fn normalize(self, raw: [u16; 4]) -> [f32; 4] {
        core::array::from_fn(|i| self.axes[i].normalize(raw[self.axes[i].source.min(3) as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::StickAxisCalibration;

    #[test]
    fn normalize_handles_reversed_adc_direction() {
        let axis = StickAxisCalibration {
            source: 0,
            min: 3800,
            center: 2000,
            max: 300,
        };

        assert!((axis.normalize(3800) + 1.0).abs() < 0.001);
        assert!(axis.normalize(2000).abs() < 0.001);
        assert!((axis.normalize(300) - 1.0).abs() < 0.001);
    }
}
