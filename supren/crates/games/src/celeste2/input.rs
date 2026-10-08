/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Input handling — grapple button buffering, axis turn detection.

use crate::pico8::Pico8;
use supren_no_panic::no_panic;

/// Persistent input state across frames — tracks buffered presses and
/// axis turn detection exactly as the PICO-8 original does.
#[derive(Clone, Copy)]
pub struct InputState {
    pub input_x: i32,
    pub input_jump: bool,
    pub input_jump_pressed: i32,
    pub input_grapple: bool,
    pub input_grapple_pressed: i32,
    pub axis_x_value: i32,
    pub axis_x_turned: bool,
}

impl InputState {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            input_x: 0,
            input_jump: false,
            input_jump_pressed: 0,
            input_grapple: false,
            input_grapple_pressed: 0,
            axis_x_value: 0,
            axis_x_turned: false,
        }
    }

    /// Update input state from current button state — call once per frame.
    #[no_panic]
    pub fn update(&mut self, p8: &dyn Pico8) {
        let prev_x = self.axis_x_value;
        if p8.btn(0) {
            if p8.btn(1) {
                if self.axis_x_turned {
                    self.axis_x_value = prev_x;
                    self.input_x = prev_x;
                } else {
                    self.axis_x_turned = true;
                    self.axis_x_value = -prev_x;
                    self.input_x = -prev_x;
                }
            } else {
                self.axis_x_turned = false;
                self.axis_x_value = -1;
                self.input_x = -1;
            }
        } else if p8.btn(1) {
            self.axis_x_turned = false;
            self.axis_x_value = 1;
            self.input_x = 1;
        } else {
            self.axis_x_turned = false;
            self.axis_x_value = 0;
            self.input_x = 0;
        }

        // jump buffering (4-frame window)
        let jump = p8.btn(4);
        if jump && !self.input_jump {
            self.input_jump_pressed = 4;
        } else {
            self.input_jump_pressed = if jump {
                (self.input_jump_pressed - 1).max(0)
            } else {
                0
            };
        }
        self.input_jump = jump;

        // grapple buffering (4-frame window)
        let grapple = p8.btn(5);
        if grapple && !self.input_grapple {
            self.input_grapple_pressed = 4;
        } else {
            self.input_grapple_pressed = if grapple {
                (self.input_grapple_pressed - 1).max(0)
            } else {
                0
            };
        }
        self.input_grapple = grapple;
    }

    #[no_panic]
    pub fn consume_jump_press(&mut self) -> bool {
        let val = self.input_jump_pressed > 0;
        self.input_jump_pressed = 0;
        val
    }

    #[no_panic]
    pub fn consume_grapple_press(&mut self) -> bool {
        let val = self.input_grapple_pressed > 0;
        self.input_grapple_pressed = 0;
        val
    }
}

impl Default for InputState {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}
