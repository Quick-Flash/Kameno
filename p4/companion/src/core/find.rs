/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Finding frames on the phone's own network: every address of its /24 is
//! asked whether the Kameno protocol answers there.

use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use super::{Frame, link::Link};

/// Addresses asked at a time, and how long each has to accept.
const WORKERS: usize = 32;
const PATIENCE: Duration = Duration::from_millis(400);

/// The frames on the phone's network, in order of address; about 4 s.
pub fn frames() -> Vec<Ipv4Addr> {
    let Some(own) = own_address() else { return Vec::new() };
    answering(own, Frame::at(own).tcp_port)
}

/// The phone's address on its network. Nothing is sent: connecting a UDP
/// socket only picks the route.
fn own_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(own) if own.ip().is_private() => Some(*own.ip()),
        _ => None,
    }
}

fn answering(own: Ipv4Addr, port: u16) -> Vec<Ipv4Addr> {
    let [a, b, c, _] = own.octets();
    let next = AtomicU8::new(1);
    let mut found = Vec::new();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Vec::new();
                    while let Ok(host) = next.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |host| host.checked_add(1)) {
                        let ip = Ipv4Addr::new(a, b, c, host);
                        let address = SocketAddr::from((ip, port));
                        // Something else may use the port: say hello, too.
                        if let Ok(stream) = TcpStream::connect_timeout(&address, PATIENCE)
                            && Link::over(stream).and_then(|mut link| link.hello()).is_ok()
                        {
                            found.push(ip);
                        }
                    }
                    found
                })
            })
            .collect();
        for worker in workers {
            found.extend(worker.join().unwrap_or_default());
        }
    });
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_frame_among_its_neighbours() {
        let frame = super::super::link::tests::fake_frame();
        assert_eq!(answering(Ipv4Addr::new(127, 0, 0, 77), frame.port()), [Ipv4Addr::LOCALHOST]);
        assert!(answering(Ipv4Addr::new(127, 0, 0, 77), 1).is_empty());
    }
}
