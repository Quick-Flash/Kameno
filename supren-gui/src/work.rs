/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Radio work that must finish even when the component that asked for it is gone.
//!
//! A UI task belongs to the component that spawned it and is cancelled with
//! it: a folder row that opens its folder is removed by that very listing, so
//! a listing spawned from the row never lands. Work started here runs on a
//! thread of its own and hands its result to the UI thread when it is done.

use zgui::prelude::*;

/// Runs `work` on a new thread, then `done` with its result on the UI thread.
/// Call on the UI thread.
pub fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + Send + 'static,
) {
    let ui = ui();
    std::thread::spawn(move || {
        let result = work();
        ui.post(move || done(result));
    });
}
