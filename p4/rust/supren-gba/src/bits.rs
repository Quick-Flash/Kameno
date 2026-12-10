/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Bit-field access on instruction words and registers.

use core::ops::Range;

pub(crate) trait Bits: Copy {
    /// Whether bit `index` is set.
    fn has_bit(self, index: usize) -> bool;
    /// Bits `range.start..range.end`, shifted down to bit zero.
    fn bit_range(self, range: Range<usize>) -> Self;
    fn put_bit(&mut self, index: usize, value: bool);
}

macro_rules! impl_bits {
    ($($ty:ty),*) => {$(
        impl Bits for $ty {
            #[inline(always)]
            fn has_bit(self, index: usize) -> bool {
                self >> index & 1 != 0
            }

            #[inline(always)]
            fn bit_range(self, range: Range<usize>) -> Self {
                let width = (range.end - range.start) as u32;
                (self >> range.start) & (<$ty>::MAX >> (<$ty>::BITS - width))
            }

            #[inline(always)]
            fn put_bit(&mut self, index: usize, value: bool) {
                *self = (*self & !(1 << index)) | (<$ty>::from(value) << index);
            }

        }
    )*};
}

impl_bits!(u8, u16, u32, u64);


/// An enum covering every value of a `BITS`-wide field, listed in value
/// order. `from_bits` masks its argument, so the conversion is total.
macro_rules! bit_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident: $bits:literal {
            $($(#[$variant_meta:meta])* $variant:ident = $value:expr),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[repr(u8)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant = $value),*
        }

        impl $name {
            const ALL: [Self; 1 << $bits] = [$(Self::$variant),*];

            /// The variant for the low bits of `value`.
            #[inline(always)]
            #[allow(dead_code)]
            pub(crate) const fn from_bits(value: u32) -> Self {
                Self::ALL[(value & ((1 << $bits) - 1)) as usize]
            }
        }

        const _: () = {
            let mut index = 0;
            while index < $name::ALL.len() {
                assert!($name::ALL[index] as usize == index, "variants must be listed in value order");
                index += 1;
            }
        };
    };
}
pub(crate) use bit_enum;

#[cfg(test)]
mod tests {
    use super::Bits;

    #[test]
    fn fields() {
        let mut word = 0xe59f_1004u32;
        assert!(word.has_bit(31));
        assert_eq!(word.bit_range(28..32), 0xe);
        assert_eq!(word.bit_range(0..32), word);
        word.put_bit(31, false);
        assert!(!word.has_bit(31));
    }
}
