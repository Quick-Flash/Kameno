/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Panic-free forms of `str` operations the games use.

use supren_no_panic::no_panic;
use supren_render::text::PutText;

/// `text.split(sep as char)` for an ASCII `sep`. `str::split`'s searcher
/// keeps index checks the compiler cannot remove.
#[no_panic]
pub fn split_byte(text: &str, sep: u8) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    core::iter::from_fn(move || {
        let current = rest?;
        match current.bytes().position(|b| b == sep) {
            Some(pos) => {
                rest = current.get(pos + 1..);
                current.get(..pos)
            }
            None => {
                rest = None;
                Some(current)
            }
        }
    })
}

/// A value `PutField::field` can append: integers in decimal, text as is.
pub trait Field {
    fn put_to<T: PutText>(self, out: &mut T);
}

macro_rules! unsigned_field {
    ($method:ident, $wide:ty; $($ty:ty),*) => {$(
        impl Field for $ty {
            #[inline]
            #[no_panic]
            fn put_to<T: PutText>(self, out: &mut T) {
                out.$method(self as $wide);
            }
        }
    )*};
}
macro_rules! signed_field {
    ($method:ident, $wide:ty; $($ty:ty),*) => {$(
        impl Field for $ty {
            #[inline]
            #[no_panic]
            fn put_to<T: PutText>(self, out: &mut T) {
                out.$method(self as $wide);
            }
        }
    )*};
}
unsigned_field!(put_u32, u32; u8, u16, u32);
unsigned_field!(put_u64, u64; u64);
#[cfg(target_pointer_width = "32")]
unsigned_field!(put_u32, u32; usize);
#[cfg(target_pointer_width = "64")]
unsigned_field!(put_u64, u64; usize);
signed_field!(put_i32, i32; i8, i16, i32);
signed_field!(put_i64, i64; i64);

impl Field for &str {
    #[inline]
    #[no_panic]
    fn put_to<T: PutText>(self, out: &mut T) {
        out.put(self);
    }
}

impl<F: Field + Copy> Field for &F {
    #[inline]
    #[no_panic]
    fn put_to<T: PutText>(self, out: &mut T) {
        (*self).put_to(out);
    }
}

/// `write!`-style appends without `core::fmt` (whose machinery cannot be
/// proven panic-free).
pub trait PutField: PutText + Sized {
    #[inline]
    #[no_panic]
    fn field<F: Field>(&mut self, value: F) -> &mut Self {
        value.put_to(self);
        self
    }
}

impl<T: PutText> PutField for T {}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    #[test]
    fn fields_preserve_integer_width_and_sign() {
        let mut text = heapless::String::<128>::new();
        text.field(u32::MAX)
            .put(" ")
            .field(i32::MIN)
            .put(" ")
            .field(u64::MAX)
            .put(" ")
            .field(i64::MIN)
            .put(" ")
            .field(usize::MAX);
        assert_eq!(
            text.as_str(),
            std::format!(
                "{} {} {} {} {}",
                u32::MAX,
                i32::MIN,
                u64::MAX,
                i64::MIN,
                usize::MAX
            )
        );
    }

    #[test]
    fn split_byte_matches_str_split() {
        for text in ["", "a", " ", "a b", " a  b ", "one two three"] {
            let expected: Vec<&str> = text.split(' ').collect();
            assert_eq!(
                split_byte(text, b' ').collect::<Vec<_>>(),
                expected,
                "{text:?}"
            );
        }
    }
}
