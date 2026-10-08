/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Panic-free forms of slice and `heapless::Vec` operations the games use.

use supren_no_panic::no_panic;

/// `Vec::remove` that ignores an out-of-range index instead of panicking.
#[no_panic]
pub fn remove_at<T, const N: usize>(items: &mut heapless::Vec<T, N>, index: usize) -> Option<T> {
    (index < items.len()).then(|| items.remove(index))
}

/// `table[index]`, or the default value outside the table.
#[inline]
#[no_panic]
pub fn entry<T: Copy + Default>(table: &[T], index: usize) -> T {
    table.get(index).copied().unwrap_or_default()
}
