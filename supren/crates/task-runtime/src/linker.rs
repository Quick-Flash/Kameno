/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::task_handle::TaskHandle;

#[inline]
#[supren_no_panic::no_panic]
pub fn all_task_handles() -> &'static [&'static TaskHandle] {
    unsafe extern "Rust" {
        #[link_name = "__start___task_handles"]
        static START: ();
        #[link_name = "__stop___task_handles"]
        static END: ();
    }

    unsafe {
        let start = &START as *const _ as *const &'static TaskHandle;
        let end = &END as *const _ as *const &'static TaskHandle;
        let len = end.offset_from(start) as usize;
        core::slice::from_raw_parts(start, len)
    }
}
