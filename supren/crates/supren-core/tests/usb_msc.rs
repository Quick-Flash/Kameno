/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Compile the production transport with controllable SD and USB endpoints.
#![allow(dead_code)]
#[path = "../../../src/tasks/usb_msc.rs"]
mod usb_msc;

mod driver {
    pub mod sd_init {
        use aligned::{A4, Aligned};
        use std::{cell::Cell, future::poll_fn, rc::Rc, task::Poll};

        #[derive(Default)]
        pub struct CardState {
            pub started: Cell<usize>,
            pub finished: Cell<usize>,
            pub ready: Cell<bool>,
        }
        pub struct SdCard(pub Rc<CardState>);
        impl SdCard {
            async fn transfer(&mut self) -> Result<(), ()> {
                self.0.started.set(self.0.started.get() + 1);
                poll_fn(|_| {
                    if self.0.ready.get() {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                })
                .await;
                self.0.finished.set(self.0.finished.get() + 1);
                Ok(())
            }
            pub async fn read<const N: usize>(
                &mut self,
                _: u32,
                _: &mut [Aligned<A4, [u8; N]>],
            ) -> Result<(), ()> {
                self.transfer().await
            }
            pub async fn write<const N: usize>(
                &mut self,
                _: u32,
                _: &[Aligned<A4, [u8; N]>],
            ) -> Result<(), ()> {
                self.transfer().await
            }
        }
        pub fn log_sd_error(_: ()) {}
    }
}
