/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sends a file to the frame's upload page (`POST /upload?name=...`), the
//! same request its browser page makes, fetches its photos
//! (`GET /photo?name=...`), reads recipes back to change them
//! (`GET /recipe?name=...`) and playlists and albums to add to them
//! (`GET /playlist`, `GET /album`), and sets the network it joins
//! (`POST /wifi`).

use std::io::{BufRead, BufReader, Read, Write};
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

/// Uploads `data` as `name`, into the album or playlist `folder` (empty:
/// the main one). `progress` gets the bytes sent so far.
pub fn upload(addr: SocketAddr, folder: &str, name: &str, data: &[u8], progress: impl FnMut(usize)) -> Result<Reply, String> {
    post(addr, &format!("name={}&folder={}", encode_name(name), encode_name(folder)), data, data.len() as u64, progress)
}

pub fn upload_disc(addr: SocketAddr, name: &str, data: impl Read, size: u64, progress: impl FnMut(usize)) -> Result<Reply, String> {
    post(addr, &format!("name={}", encode_name(name)), data, size, progress)
}

/// Uploads the JPEG `data` as `name`, a recipe's picture, next to the
/// recipes (`<recipe file stem>.jpg`, `<stem>_2.jpg`, ...).
pub fn upload_recipe_picture(addr: SocketAddr, name: &str, data: &[u8]) -> Result<Reply, String> {
    post(addr, &format!("name={}&recipe=1", encode_name(name)), data, data.len() as u64, |_| {})
}

/// Uploads the file at `path` as `name` into the album `folder` (empty:
/// none), as it is read.
pub fn upload_file(addr: SocketAddr, folder: &str, name: &str, path: &std::path::Path, progress: impl FnMut(usize)) -> Result<Reply, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    post(addr, &format!("name={}&folder={}", encode_name(name), encode_name(folder)), file, len, progress)
}

/// `POST /upload?<query>` with the `len` bytes of `data`.
fn post(addr: SocketAddr, query: &str, mut data: impl Read, len: u64, mut progress: impl FnMut(usize)) -> Result<Reply, String> {
    // The frame can still be serving a thumbnail or finishing the previous
    // upload. Retry only connection refusal, before writing any request.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match TcpStream::connect_timeout(&addr, deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok(stream) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused && std::time::Instant::now() + Duration::from_millis(150) < deadline => {
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(e) => return Err(format!("cannot reach the frame: {e}")),
        }
    };
    stream.set_write_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
    // The frame verifies firmware and writes the SD card before it answers.
    stream.set_read_timeout(Some(Duration::from_secs(60))).map_err(|e| e.to_string())?;
    let head = format!(
        "POST /upload?{query} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        addr.ip(),
        len
    );
    stream.write_all(head.as_bytes()).map_err(|e| format!("send failed: {e}"))?;
    let mut sent = 0;
    let mut buf = vec![0; 16 * 1024];
    loop {
        let n = data.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        stream.write_all(chunk).map_err(|e| format!("send failed after {sent} bytes: {e}"))?;
        sent += chunk.len();
        progress(sent);
    }
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|e| format!("no answer from the frame: {e}"))?;
    parse_reply(&response).ok_or_else(|| "the frame sent an unreadable answer".into())
}

/// Downloads the frame's photo `name` from its `PHOTOS` folder.
pub fn photo(addr: SocketAddr, name: &str) -> Result<Vec<u8>, String> {
    download(addr, "photo", name)
}

/// Downloads the frame's recipe `name` from its `RECIPES` folder.
pub fn recipe(addr: SocketAddr, name: &str) -> Result<String, String> {
    download(addr, "recipe", name).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Downloads the frame's playlist, album or game group `name` (by its
/// extension).
pub fn list(addr: SocketAddr, name: &str) -> Result<Vec<String>, String> {
    use crate::core::list::{ALBUM, GROUP, is};
    let what = match name {
        _ if is(name, ALBUM) => "album",
        _ if is(name, GROUP) => "group",
        _ => "playlist",
    };
    download(addr, what, name).map(|bytes| crate::core::list::parse(&String::from_utf8_lossy(&bytes)))
}

/// The first picture of the video `name` in the frame's `PHOTOS` folder:
/// only the start of the file is downloaded.
pub fn video_picture(addr: SocketAddr, name: &str) -> Result<Vec<u8>, String> {
    let (mut stream, _) = request(addr, "photo", name)?;
    crate::core::video::first_picture(&mut stream).ok_or_else(|| "no picture in it".into())
}

/// Downloads the picture `name` of a recipe, from the `RECIPES` folder.
pub fn recipe_picture(addr: SocketAddr, name: &str) -> Result<Vec<u8>, String> {
    download(addr, "recipe", name)
}

/// Downloads the PICO-8 cart `name` (`.p8.png`), which is its own picture.
pub fn cart(addr: SocketAddr, name: &str) -> Result<Vec<u8>, String> {
    download(addr, "cart", name)
}

/// What the frame does just now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// The photo or video on screen (empty: another screen), and its album
    /// (empty: all of them).
    pub showing: String,
    pub album: String,
    /// The game that runs, if any.
    pub game: String,
    /// The song, if there is any music.
    pub song: String,
    pub playing: bool,
    pub playlist: String,
    /// What it draws over its photos; empty when switched off.
    pub clock: String,
    pub date: String,
    pub weather: String,
}

impl Now {
    fn parse(text: &str) -> Self {
        let mut now = Now::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('\t')) {
            match key {
                "showing" => now.showing = value.into(),
                "album" => now.album = value.into(),
                "game" => now.game = value.into(),
                "song" => now.song = value.into(),
                "music" => now.playing = value == "playing",
                "playlist" => now.playlist = value.into(),
                "clock" => now.clock = value.into(),
                "date" => now.date = value.into(),
                "weather" => now.weather = value.into(),
                _ => {}
            }
        }
        now
    }
}

/// Asks what the frame does. `None`: its firmware is too old to tell.
pub fn now(addr: SocketAddr) -> Result<Option<Now>, String> {
    let reply = ask(addr, "GET /now", "")?;
    Ok(reply.ok().then(|| Now::parse(&reply.body)))
}

/// Has the frame do `what` (`remote` in `kameno-app`), such as `next` or
/// `album Nature.album`, and asks what it does then.
pub fn command(addr: SocketAddr, what: &str) -> Result<Now, String> {
    let reply = ask(addr, "POST /do", what)?;
    if reply.ok() { Ok(Now::parse(&reply.body)) } else { Err(reply.body) }
}

/// `GET /<what>?name=<name>`: the file's bytes.
fn download(addr: SocketAddr, what: &str, name: &str) -> Result<Vec<u8>, String> {
    let (mut stream, length) = request(addr, what, name)?;
    let mut body = Vec::new();
    stream.read_to_end(&mut body).map_err(|e| format!("download failed: {e}"))?;
    if length != Some(body.len()) {
        return Err("the download was cut off".into());
    }
    Ok(body)
}

/// Asks for a file: the connection, where its bytes come next, and how many.
fn request(addr: SocketAddr, what: &str, name: &str) -> Result<(impl Read, Option<usize>), String> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| format!("cannot reach the frame: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
    let head = format!("GET /{what}?name={} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", encode_name(name), addr.ip());
    stream.write_all(head.as_bytes()).map_err(|e| format!("send failed: {e}"))?;
    let mut stream = BufReader::new(stream);
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let n = stream.read_until(b'\n', &mut head).map_err(|e| format!("download failed: {e}"))?;
        if n == 0 || head.len() > 8192 {
            return Err("the frame sent an unreadable answer".into());
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse::<u16>().ok()).ok_or("the frame sent an unreadable answer")?;
    if status != 200 {
        let mut body = String::new();
        let _ = stream.read_to_string(&mut body);
        return Err(body.trim().to_string());
    }
    let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|v| v.trim().parse::<usize>().ok());
    Ok((stream, length))
}

/// Has the frame join Wi-Fi network `ssid` with `password` (empty: an
/// open network; an empty `ssid` forgets all networks and the frame makes
/// its own). From its own network the frame joins at once ([`wifi`] tells
/// how that goes); from another it restarts first.
pub fn set_wifi(addr: SocketAddr, ssid: &str, password: &str) -> Result<Reply, String> {
    if ssid.contains('\n') {
        return Err("The network name cannot hold a line break.".into());
    }
    ask(addr, "POST /wifi", &format!("{ssid}\n{password}"))
}

/// How the frame's joining goes, and the networks it sees.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub joining: Joining,
    /// Strongest first; true if it asks for a password.
    pub networks: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Joining {
    /// Nothing asked, or still at it.
    #[default]
    Waiting,
    Joined,
    /// Why not, for the person.
    Failed(String),
}

/// Asks how joining the network last given to [`set_wifi`] goes.
pub fn wifi(addr: SocketAddr) -> Result<Around, String> {
    let reply = ask(addr, "GET /wifi", "")?;
    let mut lines = reply.body.lines();
    let (word, tell) = lines.next().and_then(|l| l.split_once('\t').or(Some((l, "")))).unwrap_or_default();
    let joining = match word {
        _ if !reply.ok() => return Err("this frame's firmware does not list networks".into()),
        "joined" => Joining::Joined,
        "failed" => Joining::Failed(tell.to_string()),
        _ => Joining::Waiting,
    };
    let networks = lines.filter_map(|l| l.split_once('\t')).map(|(lock, name)| (name.to_string(), lock == "1")).collect();
    Ok(Around { joining, networks })
}

/// Tells the frame the time, which it takes if it has no internet to ask.
pub fn tell_time(addr: SocketAddr) -> Result<Reply, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?;
    ask(addr, &format!("POST /time?unix={}", now.as_secs()), "")
}

/// A short request (method and path) and its answer.
fn ask(addr: SocketAddr, what: &str, body: &str) -> Result<Reply, String> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| format!("cannot reach the frame: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
    let head = format!(
        "{what} HTTP/1.1\r\nHost: {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        addr.ip(),
        body.len()
    );
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes())).map_err(|e| format!("send failed: {e}"))?;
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
    fn reads_what_the_frame_does() {
        let now = Now::parse("screen\tphotos\nshowing\tSea.jpg\nmusic\tplaying\nsong\tErik Satie - Gymnopedie.mp3\ngame\t\n");
        assert_eq!((now.showing.as_str(), now.game.as_str(), now.playing), ("Sea.jpg", "", true));
        assert_eq!(now.song, "Erik Satie - Gymnopedie.mp3");
    }

    #[test]
    fn upload_waits_for_busy_frame() {
        let addr = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let frame = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let listener = TcpListener::bind(addr).unwrap();
            let (mut stream, _) = listener.accept().unwrap();
            let mut body = Vec::new();
            let mut buf = [0; 512];
            while !body.ends_with(b"test ROM") {
                let n = stream.read(&mut buf).unwrap();
                assert_ne!(n, 0);
                body.extend_from_slice(&buf[..n]);
            }
            assert!(body.starts_with(b"POST /upload?name=test.sfc&folder="));
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nstored").unwrap();
        });
        assert!(upload(addr, "", "test.sfc", b"test ROM", |_| {}).unwrap().ok());
        frame.join().unwrap();
    }

    #[test]
    fn sends_the_network() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let frame = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0; 512];
            while !got.ends_with(b"home\nsecret12") {
                let n = stream.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
            }
            assert!(got.starts_with(b"POST /wifi HTTP/1.1"));
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nsaved").unwrap();
        });
        let reply = set_wifi(addr, "home", "secret12").unwrap();
        assert!(reply.ok());
        assert_eq!(reply.body, "saved");
        frame.join().unwrap();
        assert!(set_wifi(addr, "a\nb", "x").is_err());
    }

    #[test]
    fn lists_the_networks() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for body in ["idle\t\n1\tHome Sweet Home\n0\tCafe", "failed\tThe network refused the password.", "joined\tJoined."] {
                let (mut s, _) = server.accept().unwrap();
                let mut buf = [0u8; 512];
                let n = s.read(&mut buf).unwrap();
                assert!(buf[..n].starts_with(b"GET /wifi HTTP/1.1"));
                s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
            }
        });
        let around = wifi(addr).unwrap();
        assert_eq!(around, Around { joining: Joining::Waiting, networks: vec![("Home Sweet Home".into(), true), ("Cafe".into(), false)] });
        assert_eq!(wifi(addr).unwrap().joining, Joining::Failed("The network refused the password.".into()));
        assert_eq!(wifi(addr).unwrap().joining, Joining::Joined);
        worker.join().unwrap();
    }

    #[test]
    fn names_are_encoded() {
        assert_eq!(encode_name("Super Mario (USA).nes"), "Super%20Mario%20%28USA%29.nes");
    }

    #[test]
    fn downloads_a_photo() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for reply in [&b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc"[..], b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc", b"HTTP/1.1 404 Not Found\r\nContent-Length: 13\r\n\r\nno such photo"] {
                let (mut s, _) = server.accept().unwrap();
                let mut buf = [0u8; 512];
                let n = s.read(&mut buf).unwrap();
                assert!(buf[..n].starts_with(b"GET /photo?name=a%20b.jpg HTTP/1.1"));
                s.write_all(reply).unwrap();
            }
        });
        assert_eq!(photo(addr, "a b.jpg").unwrap(), b"abc");
        assert_eq!(photo(addr, "a b.jpg").unwrap_err(), "the download was cut off");
        assert_eq!(photo(addr, "a b.jpg").unwrap_err(), "no such photo");
        worker.join().unwrap();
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
                        assert!(head.starts_with("POST /upload?name=a%20b.jpg&folder=Nature%20walks HTTP/1.1"));
                        assert_eq!(&got[end + 4..], &[7u8; 40000][..]);
                        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nstored").unwrap();
                        return;
                    }
                }
            }
        });
        let mut last = 0;
        let reply = upload(addr, "Nature walks", "a b.jpg", &[7u8; 40000], |n| last = n).unwrap();
        worker.join().unwrap();
        assert_eq!(reply, Reply { status: 200, body: "stored".into() });
        assert_eq!(last, 40000);
    }
}
