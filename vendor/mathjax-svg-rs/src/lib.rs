/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub enum HorizontalAlign {
    Left,
    Center,
    Right,
}

pub struct Options {
    pub font_size: f32,
    pub horizontal_align: HorizontalAlign,
}

pub fn render_tex(_value: &str, _options: &Options) -> Result<String, String> {
    Err("math rendering not available".to_string())
}
