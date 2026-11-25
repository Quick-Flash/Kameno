/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The Supren protocol over TCP (port 5155): the frames `supren-gui` sends
//! over USB, with the same `supren-protocol` codec.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use supren_protocol::body::{GroupInfoBody, Items, ValueBody, decode_body, encode_body};
use supren_protocol::codec::decode_hello_resp;
use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, decode_frame, encode_frame};
use supren_protocol::messages::{HelloInfo, MessageType};
use supren_settings_model::Entry;

/// A frame received, owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub msg_type: u8,
    pub payload: Vec<u8>,
}

/// The settings a frame describes, as `supren-gui` loads them.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub groups: BTreeMap<u8, String>,
    pub entries: Vec<Entry>,
    pub values: BTreeMap<u16, Vec<u8>>,
}

pub struct Link {
    stream: TcpStream,
    decoder: CobsDecoder,
    seq: u8,
    pending: Vec<u8>,
}

const TIMEOUT: Duration = Duration::from_secs(5);

impl Link {
    pub fn connect(addr: SocketAddr) -> Result<Self, String> {
        let stream = TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|e| format!("cannot reach the frame: {e}"))?;
        stream.set_read_timeout(Some(Duration::from_millis(200))).map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        Ok(Link { stream, decoder: CobsDecoder::new(), seq: 0, pending: Vec::new() })
    }

    /// Sends a request and collects replies with its sequence number until
    /// `done` accepts one (that one included). An `Error` frame ends it.
    pub fn request(&mut self, msg: MessageType, payload: &[u8], done: impl Fn(u8) -> bool) -> Result<Vec<Reply>, String> {
        self.seq = self.seq.wrapping_add(1);
        let seq = self.seq;
        let mut out = [0u8; MAX_FRAME_SIZE + 8];
        let n = encode_frame(Frame::new(msg as u8, seq, payload), &mut out).map_err(|e| format!("{e:?}"))?;
        self.stream.write_all(&out[..n]).map_err(|e| format!("send failed: {e}"))?;
        let mut replies = Vec::new();
        let deadline = Instant::now() + TIMEOUT;
        loop {
            while let Some(byte) = self.pending.first().copied() {
                self.pending.remove(0);
                if self.decoder.feed(byte).is_none() {
                    continue;
                }
                let frame = decode_frame(self.decoder.buffer_mut()).map(|f| (f.msg_type, f.seq, f.payload.to_vec()));
                self.decoder.clear();
                let Ok((msg_type, got_seq, payload)) = frame else { continue };
                if got_seq != seq {
                    continue;
                }
                if msg_type == MessageType::Error as u8 {
                    return Err(format!("the frame answered with error {}", payload.first().copied().unwrap_or(0)));
                }
                let last = done(msg_type);
                replies.push(Reply { msg_type, payload });
                if last {
                    return Ok(replies);
                }
            }
            if Instant::now() > deadline {
                return Err("the frame stopped answering".into());
            }
            let mut buf = [0u8; 1024];
            match self.stream.read(&mut buf) {
                Ok(0) => return Err("the frame closed the connection".into()),
                Ok(n) => self.pending.extend_from_slice(&buf[..n]),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(format!("connection lost: {e}")),
            }
        }
    }

    pub fn hello(&mut self) -> Result<HelloInfo, String> {
        let replies = self.request(MessageType::HelloReq, &[], |t| t == MessageType::HelloResp as u8)?;
        replies.last().and_then(|r| decode_hello_resp(&r.payload)).ok_or_else(|| "unreadable Hello".into())
    }

    /// Telemetry as `(id, value)`; ids as in `supren-gui` (0x8001 uptime ms, ...).
    pub fn telemetry(&mut self) -> Result<Vec<(u16, u64)>, String> {
        let replies = self.request(MessageType::GetAllTelemetryReq, &[], |t| t == MessageType::GetAllDone as u8)?;
        Ok(values(&replies)
            .into_iter()
            .map(|(id, bytes)| {
                let mut le = [0u8; 8];
                for (d, s) in le.iter_mut().zip(&bytes) {
                    *d = *s;
                }
                (id, u64::from_le_bytes(le))
            })
            .collect())
    }

    /// Schema and current values.
    pub fn settings(&mut self) -> Result<Settings, String> {
        let mut settings = Settings::default();
        for r in self.request(MessageType::GetSchemaReq, &[], |t| t == MessageType::SchemaDone as u8)? {
            if r.msg_type == MessageType::GroupInfo as u8 {
                let body: GroupInfoBody = decode_body(&r.payload).ok_or("unreadable group")?;
                settings.groups.insert(body.entity_group, String::from_utf8_lossy(body.name).into_owned());
            } else if r.msg_type == MessageType::EntityInfo as u8 {
                settings.entries.push(Entry::decode(&r.payload).ok_or("unreadable setting")?);
            }
        }
        let replies = self.request(MessageType::GetAllSettingsReq, &[], |t| t == MessageType::GetAllDone as u8)?;
        settings.values = values(&replies).into_iter().collect();
        Ok(settings)
    }

    /// Writes one setting (live profile), then waits until it is in flash.
    pub fn set(&mut self, id: u16, value: &[u8]) -> Result<(), String> {
        let mut buf = [0u8; MAX_PAYLOAD_SIZE];
        let n = encode_body(&ValueBody { id, value }, &mut buf).ok_or("value too long")?;
        self.request(MessageType::SetReq, &buf[..n], |t| t == MessageType::SetResp as u8)?;
        self.request(MessageType::SyncReq, &[], |t| t == MessageType::SyncResp as u8)?;
        Ok(())
    }
}

/// Values in `ValueChunk` and `GetResp` frames.
fn values(replies: &[Reply]) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for r in replies {
        if r.msg_type == MessageType::ValueChunk as u8 {
            out.extend(Items::<ValueBody>::new(&r.payload).map(|v| (v.id, v.value.to_vec())));
        } else if r.msg_type == MessageType::GetResp as u8 {
            out.extend(decode_body::<ValueBody>(&r.payload).map(|v| (v.id, v.value.to_vec())));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use supren_protocol::codec::{VALUE_CHUNK_MAX_SIZE, encode_get_all_done, encode_hello_resp, encode_value_chunk};

    /// A frame that answers Hello and telemetry, one byte at a time.
    fn fake_frame() -> SocketAddr {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut decoder = CobsDecoder::new();
            let mut byte = [0u8];
            let send = |s: &mut TcpStream, t: MessageType, seq: u8, p: &[u8]| {
                let mut out = [0u8; MAX_FRAME_SIZE + 8];
                let n = encode_frame(Frame::new(t as u8, seq, p), &mut out).unwrap();
                for b in &out[..n] {
                    s.write_all(std::slice::from_ref(b)).unwrap();
                }
            };
            while s.read_exact(&mut byte).is_ok() {
                if decoder.feed(byte[0]).is_none() {
                    continue;
                }
                let (t, seq) = { let f = decode_frame(decoder.buffer_mut()).unwrap(); (f.msg_type, f.seq) };
                decoder.clear();
                let mut buf = [0u8; 64];
                if t == MessageType::HelloReq as u8 {
                    let info = HelloInfo { protocol_version: 1, device_id: 0x5034_0001, fw_version: 1, schema_hash: 7 };
                    let n = encode_hello_resp(&info, &mut buf);
                    send(&mut s, MessageType::Error, seq.wrapping_add(9), &[1]); // other request: ignored
                    send(&mut s, MessageType::HelloResp, seq, &buf[..n]);
                } else if t == MessageType::GetAllTelemetryReq as u8 {
                    let mut chunk = [0u8; VALUE_CHUNK_MAX_SIZE];
                    let n = encode_value_chunk(&[(0x8001, &1234u32.to_le_bytes()), (0x8005, &55u32.to_le_bytes())], &mut chunk);
                    send(&mut s, MessageType::ValueChunk, seq, &chunk[..n]);
                    let n = encode_get_all_done(2, &mut buf);
                    send(&mut s, MessageType::GetAllDone, seq, &buf[..n]);
                }
            }
        });
        addr
    }

    #[test]
    fn hello_and_telemetry() {
        let mut link = Link::connect(fake_frame()).unwrap();
        assert_eq!(link.hello().unwrap().device_id, 0x5034_0001);
        assert_eq!(link.telemetry().unwrap(), vec![(0x8001, 1234), (0x8005, 55)]);
    }
}
