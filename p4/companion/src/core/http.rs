/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sends a file to the frame's upload page (`POST /upload?name=...`), the
//! same request its browser page makes.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// The frame's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

impl Reply {
    pub fn ok(&self) -> bool {
        self.status == 200
    }
}

/// Percent-encodes everything but unreserved characters.
pub fn encode_name(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Uploads `data` as `name`. `progress` gets the bytes sent so far.
pub fn upload(addr: SocketAddr, name: &str, data: &[u8], mut progress: impl FnMut(usize)) -> Result<Reply, String> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| format!("cannot reach the frame: {e}"))?;
    stream.set_write_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
    // The frame verifies firmware and writes the SD card before it answers.
    stream.set_read_timeout(Some(Duration::from_secs(60))).map_err(|e| e.to_string())?;
    let head = format!(
        "POST /upload?name={} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        encode_name(name),
        addr.ip(),
        data.len()
    );
    stream.write_all(head.as_bytes()).map_err(|e| format!("send failed: {e}"))?;
    let mut sent = 0;
    for chunk in data.chunks(16 * 1024) {
        stream.write_all(chunk).map_err(|e| format!("send failed after {sent} bytes: {e}"))?;
        sent += chunk.len();
        progress(sent);
    }
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|e| format!("no answer from the frame: {e}"))?;
    parse_reply(&response).ok_or_else(|| "the frame sent an unreadable answer".into())
}

fn parse_reply(response: &[u8]) -> Option<Reply> {
    let text = String::from_utf8_lossy(response);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    Some(Reply { status, body: body.trim().to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn names_are_encoded() {
        assert_eq!(encode_name("Super Mario (USA).nes"), "Super%20Mario%20%28USA%29.nes");
    }

    #[test]
    fn uploads_like_the_browser_page() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&got[..end]).to_string();
                    let len: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
                    if got.len() >= end + 4 + len {
                        assert!(head.starts_with("POST /upload?name=a%20b.jpg HTTP/1.1"));
                        assert_eq!(&got[end + 4..], &[7u8; 40000][..]);
                        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nstored").unwrap();
                        return;
                    }
                }
            }
        });
        let mut last = 0;
        let reply = upload(addr, "a b.jpg", &[7u8; 40000], |n| last = n).unwrap();
        worker.join().unwrap();
        assert_eq!(reply, Reply { status: 200, body: "stored".into() });
        assert_eq!(last, 40000);
    }
}
