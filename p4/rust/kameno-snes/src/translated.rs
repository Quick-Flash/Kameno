/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What a cartridge's processor has of its programs in RISC-V.

use alloc::boxed::Box;

/// A translator, if there is memory for its code. A copy of the chip begins without.
pub(crate) struct Translated<T>(Option<Box<T>>);

impl<T> Translated<T> {
    pub(crate) fn set(&mut self, translator: T) {
        self.0 = Some(Box::new(translator));
    }

    pub(crate) fn get(&mut self) -> Option<&mut T> {
        self.0.as_deref_mut()
    }
}

impl<T> Default for Translated<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Clone for Translated<T> {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl<T> PartialEq for Translated<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> core::fmt::Debug for Translated<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(if self.0.is_some() { "translated" } else { "not translated" })
    }
}
