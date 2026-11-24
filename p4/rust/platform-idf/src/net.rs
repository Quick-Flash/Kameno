/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TCP over ESP-IDF's lwIP, called directly (no C glue). Sockets are
//! non-blocking and polled from async tasks: a short timer sleep while
//! nothing is ready, so no thread blocks in lwIP on our behalf.

use embassy_time::{Duration, Timer};

// lwIP constants (lwip/sockets.h). ESP-IDF builds lwIP against newlib's
// fcntl.h, so O_NONBLOCK is newlib's 0x4000, not lwIP's fallback 1 (with 1
// the socket silently stays blocking and `accept` parks a worker forever).
const AF_INET: i32 = 2;
const SOCK_STREAM: i32 = 1;
const IPPROTO_TCP: i32 = 6;
const SOL_SOCKET: i32 = 0xfff;
const SO_REUSEADDR: i32 = 0x0004;
const TCP_NODELAY: i32 = 0x01;
const F_GETFL: i32 = 3;
const F_SETFL: i32 = 4;
const O_NONBLOCK: i32 = 0x4000;
const MSG_DONTWAIT: i32 = 0x08;
const EAGAIN: i32 = 11;

/// Poll interval while a socket has nothing to do.
const POLL: Duration = Duration::from_millis(5);

#[repr(C)]
struct SockAddrIn {
    sin_len: u8,
    sin_family: u8,
    sin_port: u16,
    sin_addr: u32,
    sin_zero: [u8; 8],
}

unsafe extern "C" {
    fn lwip_socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn lwip_bind(s: i32, name: *const SockAddrIn, namelen: u32) -> i32;
    fn lwip_listen(s: i32, backlog: i32) -> i32;
    fn lwip_accept(s: i32, addr: *mut SockAddrIn, addrlen: *mut u32) -> i32;
    fn lwip_recv(s: i32, mem: *mut u8, len: usize, flags: i32) -> isize;
    fn lwip_send(s: i32, data: *const u8, size: usize, flags: i32) -> isize;
    fn lwip_close(s: i32) -> i32;
    fn lwip_setsockopt(s: i32, level: i32, optname: i32, optval: *const i32, optlen: u32) -> i32;
    fn lwip_fcntl(s: i32, cmd: i32, val: i32) -> i32;
    fn __errno() -> *mut i32;
}

fn errno() -> i32 {
    // SAFETY: newlib's per-task errno location.
    unsafe { *__errno() }
}

/// Make `fd` non-blocking; false if lwIP refused (the caller must then not
/// use it from an executor worker, where a blocking call stalls the core).
fn set_nonblocking(fd: i32) -> bool {
    // SAFETY: plain lwIP calls on a socket we own.
    unsafe {
        let flags = lwip_fcntl(fd, F_GETFL, 0);
        flags >= 0 && lwip_fcntl(fd, F_SETFL, flags | O_NONBLOCK) == 0 && lwip_fcntl(fd, F_GETFL, 0) & O_NONBLOCK != 0
    }
}

/// Socket-level failure (lwIP errno).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetError(pub i32);

/// A listening TCP socket.
pub struct TcpListener {
    fd: i32,
}

impl TcpListener {
    /// Listen on `port` on all interfaces.
    pub fn bind(port: u16) -> Result<Self, NetError> {
        // SAFETY: plain lwIP calls; `addr` outlives `bind`.
        unsafe {
            let fd = lwip_socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
            if fd < 0 {
                return Err(NetError(errno()));
            }
            let yes = 1i32;
            lwip_setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, 4);
            let addr = SockAddrIn {
                sin_len: core::mem::size_of::<SockAddrIn>() as u8,
                sin_family: AF_INET as u8,
                sin_port: port.to_be(),
                sin_addr: 0,
                sin_zero: [0; 8],
            };
            if lwip_bind(fd, &addr, core::mem::size_of::<SockAddrIn>() as u32) != 0 || lwip_listen(fd, 2) != 0 {
                let e = errno();
                lwip_close(fd);
                return Err(NetError(e));
            }
            if !set_nonblocking(fd) {
                let e = errno();
                lwip_close(fd);
                return Err(NetError(e));
            }
            Ok(Self { fd })
        }
    }

    /// Wait for the next client.
    pub async fn accept(&self) -> TcpStream {
        loop {
            let mut addr = SockAddrIn { sin_len: 0, sin_family: 0, sin_port: 0, sin_addr: 0, sin_zero: [0; 8] };
            let mut len = core::mem::size_of::<SockAddrIn>() as u32;
            // SAFETY: valid out-pointers for this call.
            let fd = unsafe { lwip_accept(self.fd, &mut addr, &mut len) };
            if fd >= 0 {
                if !set_nonblocking(fd) {
                    // SAFETY: closes the socket we just accepted.
                    unsafe { lwip_close(fd) };
                    continue;
                }
                let yes = 1i32;
                // SAFETY: plain lwIP call on the new socket.
                unsafe { lwip_setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, 4) };
                return TcpStream { fd };
            }
            Timer::after(POLL).await;
        }
    }
}

impl Drop for TcpListener {
    fn drop(&mut self) {
        // SAFETY: closes the socket we own.
        unsafe { lwip_close(self.fd) };
    }
}

/// A connected TCP socket.
pub struct TcpStream {
    fd: i32,
}

impl TcpStream {
    /// Read some bytes; `Ok(0)` means the peer closed.
    pub async fn read(&mut self, buf: &mut [u8]) -> Result<usize, NetError> {
        loop {
            // SAFETY: `buf` is valid for its length.
            let n = unsafe { lwip_recv(self.fd, buf.as_mut_ptr(), buf.len(), MSG_DONTWAIT) };
            if n >= 0 {
                return Ok(n as usize);
            }
            let e = errno();
            if e != EAGAIN {
                return Err(NetError(e));
            }
            Timer::after(POLL).await;
        }
    }

    /// Queue what fits right now; returns bytes accepted (0 if full).
    pub fn try_write(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        // SAFETY: `bytes` is valid for its length.
        let n = unsafe { lwip_send(self.fd, bytes.as_ptr(), bytes.len(), MSG_DONTWAIT) };
        if n >= 0 {
            return Ok(n as usize);
        }
        let e = errno();
        if e == EAGAIN { Ok(0) } else { Err(NetError(e)) }
    }

    /// Send all of `bytes`.
    pub async fn write_all(&mut self, mut bytes: &[u8]) -> Result<(), NetError> {
        while !bytes.is_empty() {
            let n = self.try_write(bytes)?;
            if n == 0 {
                Timer::after(Duration::from_millis(1)).await;
            }
            bytes = bytes.get(n..).unwrap_or(&[]);
        }
        Ok(())
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        // SAFETY: closes the socket we own.
        unsafe { lwip_close(self.fd) };
    }
}
