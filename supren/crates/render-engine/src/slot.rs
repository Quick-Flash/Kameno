/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;

/// Owns value initialized directly at final address, without large stack copy.
pub struct InPlaceSlot<T> {
    value: core::mem::MaybeUninit<T>,
    initialized: bool,
}

impl<T> InPlaceSlot<T> {
    /// An uninitialized slot.
    ///
    /// # Safety
    /// [`initialize`](Self::initialize) must complete before the slot is
    /// dereferenced or borrowed through `assume_init_*`. Requiring that of the
    /// one constructor keeps `Deref` free of an "is it initialized" branch.
    /// Dropping an empty slot is fine.
    #[no_panic]
    pub const unsafe fn empty() -> Self {
        Self {
            value: core::mem::MaybeUninit::uninit(),
            initialized: false,
        }
    }

    /// # Safety
    /// Initializer must fully initialize destination before returning. It must
    /// not retain pointer or read/drop old uninitialized storage.
    #[no_panic]
    pub unsafe fn initialize(&mut self, init: impl FnOnce(*mut T)) {
        debug_assert!(!self.initialized);
        init(self.value.as_mut_ptr());
        self.initialized = true;
    }

    /// Initialize slot by moving in fully constructed value.
    #[inline(always)]
    #[no_panic]
    pub fn initialize_value(&mut self, value: T) {
        debug_assert!(!self.initialized);
        self.value.write(value);
        self.initialized = true;
    }
}

impl<T> InPlaceSlot<T> {
    /// # Safety
    /// `initialize` must have completed on this slot.
    #[inline(always)]
    #[no_panic]
    pub unsafe fn assume_init_ref(&self) -> &T {
        // SAFETY: caller guarantees initialization.
        unsafe { self.value.assume_init_ref() }
    }

    /// # Safety
    /// `initialize` must have completed on this slot.
    #[inline(always)]
    #[no_panic]
    pub unsafe fn assume_init_mut(&mut self) -> &mut T {
        // SAFETY: caller guarantees initialization.
        unsafe { self.value.assume_init_mut() }
    }
}

impl<T> core::ops::Deref for InPlaceSlot<T> {
    type Target = T;
    #[inline(always)]
    #[no_panic]
    fn deref(&self) -> &T {
        debug_assert!(self.initialized);
        // SAFETY: `empty` requires initialization before any dereference.
        unsafe { self.value.assume_init_ref() }
    }
}

impl<T> core::ops::DerefMut for InPlaceSlot<T> {
    #[inline(always)]
    #[no_panic]
    fn deref_mut(&mut self) -> &mut T {
        debug_assert!(self.initialized);
        // SAFETY: `empty` requires initialization before any dereference;
        // the slot is borrowed exclusively.
        unsafe { self.value.assume_init_mut() }
    }
}

impl<T> Drop for InPlaceSlot<T> {
    #[no_panic]
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: value initialized and dropped exactly once.
            unsafe { self.value.assume_init_drop() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    struct Tracked<'a>(&'a Cell<usize>);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn drops_only_initialized_value_once() {
        let drops = Cell::new(0);
        drop(unsafe { InPlaceSlot::<Tracked<'_>>::empty() });
        assert_eq!(drops.get(), 0);
        let mut slot = unsafe { InPlaceSlot::<Tracked<'_>>::empty() };
        unsafe {
            slot.initialize(|destination| destination.write(Tracked(&drops)));
        }
        assert_eq!(drops.get(), 0);
        drop(slot);
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn failed_initializer_leaves_slot_safe_to_drop() {
        extern crate std;
        let mut slot = unsafe { InPlaceSlot::<Tracked<'_>>::empty() };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            slot.initialize(|_| panic!("constructor failed"));
        }));
        assert!(result.is_err());
        drop(slot);
    }
}
