/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(u8)]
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
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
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
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct UIButtonsConfig {
    pub left: InputConfig,
    pub up: InputConfig,
    pub right: InputConfig,
    pub down: InputConfig,
    pub center: InputConfig,
    pub a: InputConfig,
    pub b: InputConfig,
    pub x: InputConfig,
    pub y: InputConfig,
    pub start: InputConfig,
    pub back: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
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
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct TwoPosSwitchConfig {
    pub pin: InputConfig,
}

#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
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
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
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
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct StickAxisCalibration {
    /// Raw ADC channel used for this logical stick axis.
    pub source: u8,
    pub min: u16,
    pub center: u16,
    pub max: u16,
}

impl StickAxisCalibration {
    pub const fn default() -> Self {
        Self {
            source: 0,
            min: 0,
            center: 2048,
            max: 4095,
        }
    }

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

#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct StickCalibration {
    pub axes: [StickAxisCalibration; 4],
}

impl StickCalibration {
    pub const fn default() -> Self {
        Self {
            axes: [StickAxisCalibration::default(); 4],
        }
    }

    pub fn normalize(self, raw: [u16; 4]) -> [f32; 4] {
        core::array::from_fn(|i| self.axes[i].normalize(raw[self.axes[i].source.min(3) as usize]))
    }
}

/// Hardware selection for the ST7789 display. `spi` chooses which SPI controller
/// drives the bus (its sck/mosi pins follow the board's canonical wiring for that
/// controller); `cs`/`dc`/`reset` are independent GPIO lines given as pin numbers.
/// A board may fix any field with `#[readonly]` in its `extend_registry!`.
#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct DisplayPins {
    pub spi: u8,
    pub cs: u8,
    pub dc: u8,
    pub reset: u8,
    /// GPIO driving the display backlight via PWM (dimming). Any GPIO works —
    /// the PWM slice is derived from the pin at board init.
    pub backlight: u8,
}

/// Hardware selection for the MCP23017 GPIO expander. `i2c` chooses which I2C
/// controller drives the bus (its sda/scl pins follow the board's canonical wiring);
/// `inta`/`intb` are the MCP23017 interrupt lines as GPIO pin numbers. Named for the
/// device rather than the bus because the interrupt lines are MCP23017-specific.
#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct Mcp23017Pins {
    pub i2c: u8,
    pub inta: u8,
    pub intb: u8,
    pub inta2: u8,
    pub intb2: u8,
}

/// Hardware selection for the NeoPixel. `pio` chooses which PIO block (0/1/2) drives
/// the single WS2812 `data` line; `data` is the GPIO pin number (PIO can drive any
/// pin, so this menu can be as wide as the board's free-pin budget allows).
#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
pub struct NeoPixelPins {
    pub pio: u8,
    pub data: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, postcard::experimental::max_size::MaxSize)]
#[repr(C)]
pub struct SwitchesConfig<const N2: usize, const N3: usize> {
    pub two_pos: [TwoPosSwitchConfig; N2],
    pub three_pos: [ThreePosSwitchConfig; N3],
}

#[derive(Copy, Clone, Debug, PartialEq, postcard::experimental::max_size::MaxSize)]
#[repr(C)]
pub struct RadioIOConfig<const N2: usize, const N3: usize> {
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
    pub trims: TrimButtonsConfig,
    pub two_pos_count: u8,
    pub three_pos_count: u8,
    pub switches: SwitchesConfig<N2, N3>,
}

// serde_core 1.0.228 lacks const-generic array Serialize/Deserialize, so manual impls.

impl<const N2: usize, const N3: usize> serde::Serialize for SwitchesConfig<N2, N3>
where
    [TwoPosSwitchConfig; N2]: serde::Serialize,
    [ThreePosSwitchConfig; N3]: serde::Serialize,
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("SwitchesConfig", 2)?;
        s.serialize_field("two_pos", &self.two_pos)?;
        s.serialize_field("three_pos", &self.three_pos)?;
        s.end()
    }
}

impl<'de, const N2: usize, const N3: usize> serde::Deserialize<'de> for SwitchesConfig<N2, N3>
where
    [TwoPosSwitchConfig; N2]: serde::Deserialize<'de>,
    [ThreePosSwitchConfig; N3]: serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<const N2: usize, const N3: usize>;
        impl<'de, const N2: usize, const N3: usize> serde::de::Visitor<'de> for V<N2, N3>
        where
            [TwoPosSwitchConfig; N2]: serde::Deserialize<'de>,
            [ThreePosSwitchConfig; N3]: serde::Deserialize<'de>,
        {
            type Value = SwitchesConfig<N2, N3>;
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("struct SwitchesConfig")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let two_pos = seq
                    .next_element::<[TwoPosSwitchConfig; N2]>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
                let three_pos = seq
                    .next_element::<[ThreePosSwitchConfig; N3]>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                Ok(SwitchesConfig { two_pos, three_pos })
            }
        }
        deserializer.deserialize_struct("SwitchesConfig", &["two_pos", "three_pos"], V::<N2, N3>)
    }
}

impl<const N2: usize, const N3: usize> serde::Serialize for RadioIOConfig<N2, N3>
where
    SwitchesConfig<N2, N3>: serde::Serialize,
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("RadioIOConfig", 6)?;
        s.serialize_field("ui", &self.ui)?;
        s.serialize_field("encoder", &self.encoder)?;
        s.serialize_field("trims", &self.trims)?;
        s.serialize_field("two_pos_count", &self.two_pos_count)?;
        s.serialize_field("three_pos_count", &self.three_pos_count)?;
        s.serialize_field("switches", &self.switches)?;
        s.end()
    }
}

impl<'de, const N2: usize, const N3: usize> serde::Deserialize<'de> for RadioIOConfig<N2, N3>
where
    SwitchesConfig<N2, N3>: serde::Deserialize<'de>,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<const N2: usize, const N3: usize>;
        impl<'de, const N2: usize, const N3: usize> serde::de::Visitor<'de> for V<N2, N3>
        where
            SwitchesConfig<N2, N3>: serde::Deserialize<'de>,
        {
            type Value = RadioIOConfig<N2, N3>;
            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("struct RadioIOConfig")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let ui = seq
                    .next_element::<UIButtonsConfig>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
                let encoder = seq
                    .next_element::<EncoderConfig>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                let trims = seq
                    .next_element::<TrimButtonsConfig>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(2, &self))?;
                let two_pos_count = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(3, &self))?;
                let three_pos_count = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(4, &self))?;
                let switches = seq
                    .next_element::<SwitchesConfig<N2, N3>>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(5, &self))?;
                Ok(RadioIOConfig {
                    ui,
                    encoder,
                    trims,
                    two_pos_count,
                    three_pos_count,
                    switches,
                })
            }
        }
        deserializer.deserialize_struct(
            "RadioIOConfig",
            &[
                "ui",
                "encoder",
                "trims",
                "two_pos_count",
                "three_pos_count",
                "switches",
            ],
            V::<N2, N3>,
        )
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
