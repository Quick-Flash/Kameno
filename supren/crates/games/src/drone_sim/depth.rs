/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Software Q14 depth; interpolator experiment showed no speed gain.
use supren_no_panic::no_panic;

#[derive(Clone, Copy)]
pub struct Depth {
    value: i32,
    step: i32,
}
impl Depth {
    #[no_panic]
    pub fn new(step: i32) -> Self {
        Self { value: 0, step }
    }
    #[no_panic]
    pub fn start(&mut self, value: i32) {
        self.value = value;
    }
    #[inline(always)]
    #[no_panic]
    pub fn next(&mut self) -> u16 {
        let result = (self.value >> 14) as u16;
        self.value = self.value.wrapping_add(self.step);
        result
    }
}
