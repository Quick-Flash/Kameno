/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core-1 NES line packer. Packs each NES line as core 0 finishes it, so the
//! strip is ready when its last line is done.

use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Poll};
use task_runtime::task_handle::TaskHandle;

/// Gives the executor a turn without waiting on a timer or wake source.
struct YieldNow(bool);

impl Future for YieldNow {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn nes_pack_task(_handle: &'static TaskHandle) -> impl Future<Output = ()> + Send {
    async move {
        supren_games::nes::mark_line_packer_running();
        loop {
            if !supren_games::nes::pack_next_line() {
                YieldNow(false).await;
            }
        }
    }
}
