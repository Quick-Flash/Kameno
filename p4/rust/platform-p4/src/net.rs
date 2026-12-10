/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: TCP (PLAN.md Later).

use core::sync::atomic::{AtomicBool, Ordering};

/// Socket-level failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetError(pub i32);

/// `ENOSYS`.
const NOT_SUPPORTED: NetError = NetError(88);

/// A listening TCP socket (never constructed yet).
pub struct TcpListener(());

impl TcpListener {
    /// Listen on `port` on all interfaces.
    pub fn bind(_port: u16) -> Result<Self, NetError> {
        static WARNED: AtomicBool = AtomicBool::new(false);
        if !WARNED.swap(true, Ordering::Relaxed) {
            log::warn!("net: not implemented yet (PLAN.md Later)");
        }
        Err(NOT_SUPPORTED)
    }

    /// Wait for the next client.
    pub async fn accept(&self) -> TcpStream {
        core::future::pending().await
    }
}

/// A connected TCP socket (never constructed yet).
pub struct TcpStream(());

impl TcpStream {
    /// Read some bytes; `Ok(0)` means the peer closed.
    pub async fn read(&mut self, _buf: &mut [u8]) -> Result<usize, NetError> {
        Err(NOT_SUPPORTED)
    }

    /// Queue what fits right now; returns bytes accepted (0 if full).
    pub fn try_write(&mut self, _bytes: &[u8]) -> Result<usize, NetError> {
        Err(NOT_SUPPORTED)
    }

    /// Send all of `bytes`.
    pub async fn write_all(&mut self, _bytes: &[u8]) -> Result<(), NetError> {
        Err(NOT_SUPPORTED)
    }
}
