/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The Kameno protocol over TCP (port 5155): the frames Supren's desktop GUI sends
//! over USB, with the same `kameno-protocol` codec.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use kameno_protocol::body::{
    FileEntryBody, FileListBody, FileListDoneBody, GroupInfoBody, Items, PathBody, RenameBody, StartGameBody, StatusBody, ValueBody,
    decode_body, encode_body,
};
use kameno_protocol::codec::decode_hello_resp;
use kameno_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, decode_frame, encode_frame};
use kameno_protocol::messages::{HelloInfo, MessageType};
use kameno_settings_model::Entry;

use super::list;

/// A frame received, owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub msg_type: u8,
    pub payload: Vec<u8>,
}

/// The settings a frame describes, as Supren's desktop GUI loads them.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub groups: BTreeMap<u8, String>,
    pub entries: Vec<Entry>,
    pub values: BTreeMap<u16, Vec<u8>>,
}

/// A file in a directory on the frame's SD card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileInfo {
    pub name: String,
    pub size: u32,
}

pub struct Link {
    stream: TcpStream,
    decoder: CobsDecoder,
    seq: u8,
    pending: Vec<u8>,
}

const TIMEOUT: Duration = Duration::from_secs(5);
/// A large video takes the frame 10 s for each 100 MB.
const DELETE_TIMEOUT: Duration = Duration::from_secs(120);

impl Link {
    /// The frame serves one connection at a time and refuses others, so a
    /// refused connection is tried again for a few seconds.
    pub fn connect(addr: SocketAddr) -> Result<Self, String> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let stream = loop {
            match TcpStream::connect_timeout(&addr, TIMEOUT) {
                Ok(stream) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(150));
                }
                Err(e) => return Err(format!("cannot reach the frame: {e}")),
            }
        };
        Self::over(stream)
    }

    /// A link over a connection already made.
    pub fn over(stream: TcpStream) -> Result<Self, String> {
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
        let deadline = Instant::now() + if msg == MessageType::FileDeleteReq { DELETE_TIMEOUT } else { TIMEOUT };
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

    /// Telemetry as `(id, value)`; ids as in Supren's desktop GUI (0x8001 uptime ms, ...).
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

    /// The files (not folders) in `dir`, such as `PHOTOS`, sorted by name.
    /// A missing folder is an empty one.
    pub fn list(&mut self, dir: &str) -> Result<Vec<FileInfo>, String> {
        Ok(self.entries(dir)?.0)
    }

    /// The files in `dir` and in the folders there (named `folder/file`),
    /// and those folders: albums or playlists.
    pub fn list_all(&mut self, dir: &str) -> Result<(Vec<FileInfo>, Vec<String>), String> {
        let (mut files, mut folders) = self.entries(dir)?;
        folders.retain(|f| list::is_folder(f));
        for folder in &folders {
            for file in self.list(&format!("{dir}/{folder}"))? {
                files.push(FileInfo { name: format!("{folder}/{}", file.name), ..file });
            }
        }
        Ok((files, folders))
    }

    /// The files in `dir` and its folders, sorted by name.
    fn entries(&mut self, dir: &str) -> Result<(Vec<FileInfo>, Vec<String>), String> {
        let mut files = Vec::new();
        let mut folders = Vec::new();
        let mut start_index = 0;
        loop {
            let mut buf = [0u8; MAX_PAYLOAD_SIZE];
            let n = encode_body(&FileListBody { path: dir.as_bytes(), start_index }, &mut buf).ok_or("path too long")?;
            let replies = match self.request(MessageType::FileListReq, &buf[..n], |t| t == MessageType::FileListDone as u8) {
                Ok(replies) => replies,
                // The frame answers FileNotFound for a folder it has not made yet.
                Err(_) if files.is_empty() && start_index == 0 => return Ok((Vec::new(), Vec::new())),
                Err(e) => return Err(e),
            };
            let mut more = None;
            for r in &replies {
                if r.msg_type == MessageType::FileEntry as u8 {
                    let e: FileEntryBody = decode_body(&r.payload).ok_or("unreadable file entry")?;
                    let name = String::from_utf8_lossy(e.name).into_owned();
                    if e.is_dir {
                        folders.push(name);
                    } else {
                        files.push(FileInfo { name, size: e.size });
                    }
                } else if r.msg_type == MessageType::FileListDone as u8 {
                    let done: FileListDoneBody = decode_body(&r.payload).ok_or("unreadable file list")?;
                    more = done.has_more.then_some(done.next_start_index);
                }
            }
            match more {
                Some(next) if next > start_index => start_index = next,
                _ => break,
            }
        }
        files.sort_by_key(|f| f.name.to_lowercase());
        folders.sort_by_key(|f| f.to_lowercase());
        Ok((files, folders))
    }

    /// Deletes `path`, such as `PHOTOS/beach.jpg`.
    pub fn delete(&mut self, path: &str) -> Result<(), String> {
        let mut buf = [0u8; MAX_PAYLOAD_SIZE];
        let n = encode_body(&PathBody { path: path.as_bytes() }, &mut buf).ok_or("path too long")?;
        let replies = self.request(MessageType::FileDeleteReq, &buf[..n], |t| t == MessageType::FileDeleteResp as u8)?;
        status(&replies, "could not delete it")
    }

    /// Renames `from` to `to`, both paths from the card's root, such as
    /// `RECIPES/Chili.jpg` to `RECIPES/Hot_chili.jpg`.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let mut buf = [0u8; MAX_PAYLOAD_SIZE];
        let n = encode_body(&RenameBody { old_path: from.as_bytes(), new_path: to.as_bytes() }, &mut buf).ok_or("path too long")?;
        let replies = self.request(MessageType::FileRenameReq, &buf[..n], |t| t == MessageType::FileRenameResp as u8)?;
        status(&replies, "could not rename it")
    }

    /// Starts the ROM `name` from the frame's `ROMS` folder.
    pub fn start_game(&mut self, name: &str) -> Result<(), String> {
        let mut buf = [0u8; MAX_PAYLOAD_SIZE];
        let body = StartGameBody { name: b"rom", arg: name.as_bytes() };
        let n = encode_body(&body, &mut buf).ok_or("name too long")?;
        let replies = self.request(MessageType::StartGameReq, &buf[..n], |t| t == MessageType::StartGameResp as u8)?;
        status(&replies, "the frame could not start it")
    }
}

/// The status byte of the last reply: 0 is success.
fn status(replies: &[Reply], failed: &str) -> Result<(), String> {
    match replies.last().and_then(|r| decode_body::<StatusBody>(&r.payload)) {
        Some(StatusBody { status: 0 }) => Ok(()),
        _ => Err(failed.into()),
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
pub(super) mod tests {
    use super::*;
    use std::net::TcpListener;
    use kameno_protocol::codec::{
        VALUE_CHUNK_MAX_SIZE, encode_file_entry, encode_file_list_done, encode_file_status_resp, encode_get_all_done,
        encode_hello_resp, encode_value_chunk,
    };

    /// A frame that answers Hello and telemetry, one byte at a time.
    pub fn fake_frame() -> SocketAddr {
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
                let (t, seq, payload) = { let f = decode_frame(decoder.buffer_mut()).unwrap(); (f.msg_type, f.seq, f.payload.to_vec()) };
                decoder.clear();
                let mut buf = [0u8; 128];
                if t == MessageType::HelloReq as u8 {
                    let info = HelloInfo { protocol_version: 1, device_id: 0x5034_0001, fw_version: 1, schema_hash: 7 };
                    let n = encode_hello_resp(&info, &mut buf);
                    send(&mut s, MessageType::Error, seq.wrapping_add(9), &[1]); // other request: ignored
                    send(&mut s, MessageType::HelloResp, seq, &buf[..n]);
                } else if t == MessageType::FileListReq as u8 {
                    // Two pages: b.jpg and a folder, then A.jpg.
                    let page: FileListBody = decode_body(&payload).unwrap();
                    let entries: &[(&str, bool)] = if page.start_index == 0 { &[("b.jpg", false), ("SUB", true)] } else { &[("A.jpg", false)] };
                    for (i, (name, is_dir)) in entries.iter().enumerate() {
                        let n = encode_file_entry(page.start_index + i as u16, *is_dir, 10, name, &mut buf);
                        send(&mut s, MessageType::FileEntry, seq, &buf[..n]);
                    }
                    let n = encode_file_list_done(entries.len() as u16, page.start_index == 0, 2, &mut buf);
                    send(&mut s, MessageType::FileListDone, seq, &buf[..n]);
                } else if t == MessageType::FileDeleteReq as u8 {
                    let path: PathBody = decode_body(&payload).unwrap();
                    let n = encode_file_status_resp(u8::from(path.path != b"PHOTOS/b.jpg"), &mut buf);
                    send(&mut s, MessageType::FileDeleteResp, seq, &buf[..n]);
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

    #[test]
    fn lists_pages_and_deletes() {
        let mut link = Link::connect(fake_frame()).unwrap();
        let names: Vec<_> = link.list("PHOTOS").unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["A.jpg", "b.jpg"]);
        let (files, folders) = link.list_all("PHOTOS").unwrap();
        let names: Vec<_> = files.into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["A.jpg", "b.jpg", "SUB/A.jpg", "SUB/b.jpg"]);
        assert_eq!(folders, ["SUB"]);
        assert!(link.delete("PHOTOS/b.jpg").is_ok());
        assert!(link.delete("PHOTOS/c.jpg").is_err());
    }
}
