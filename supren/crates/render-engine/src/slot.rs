/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/// Owns value initialized directly at final address, without large stack copy.
pub struct InPlaceSlot<T> {
    value: core::mem::MaybeUninit<T>,
    initialized: bool,
}

impl<T> InPlaceSlot<T> {
    pub const fn empty() -> Self {
        Self {
            value: core::mem::MaybeUninit::uninit(),
            initialized: false,
        }
    }

    /// # Safety
    /// Initializer must fully initialize destination before returning. It must
    /// not retain pointer or read/drop old uninitialized storage.
    pub unsafe fn initialize(&mut self, init: impl FnOnce(*mut T)) {
        debug_assert!(!self.initialized);
        init(self.value.as_mut_ptr());
        self.initialized = true;
    }
}

impl<T> InPlaceSlot<T> {
    /// # Safety
    /// `initialize` must have completed on this slot.
    #[inline(always)]
    pub unsafe fn assume_init_ref(&self) -> &T {
        // SAFETY: caller guarantees initialization.
        unsafe { self.value.assume_init_ref() }
    }

    /// # Safety
    /// `initialize` must have completed on this slot.
    #[inline(always)]
    pub unsafe fn assume_init_mut(&mut self) -> &mut T {
        // SAFETY: caller guarantees initialization.
        unsafe { self.value.assume_init_mut() }
    }
}

impl<T> core::ops::Deref for InPlaceSlot<T> {
    type Target = T;
    fn deref(&self) -> &T {
        assert!(self.initialized);
        // SAFETY: successful initializer wrote complete value.
        unsafe { self.value.assume_init_ref() }
    }
}

impl<T> core::ops::DerefMut for InPlaceSlot<T> {
    fn deref_mut(&mut self) -> &mut T {
        assert!(self.initialized);
        // SAFETY: initialized value, accessed through exclusive slot borrow.
        unsafe { self.value.assume_init_mut() }
    }
}

impl<T> Drop for InPlaceSlot<T> {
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
        drop(InPlaceSlot::<Tracked<'_>>::empty());
        assert_eq!(drops.get(), 0);
        let mut slot = InPlaceSlot::<Tracked<'_>>::empty();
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
        let mut slot = InPlaceSlot::<Tracked<'_>>::empty();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            slot.initialize(|_| panic!("constructor failed"));
        }));
        assert!(result.is_err());
        drop(slot);
    }
}
