/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photo upload from a phone browser: a tiny HTTP/1.1 server on port 80.
//!
//! `GET /` serves a page with a photo picker; its script POSTs each chosen
//! file's raw bytes to `/upload?name=<file name>` (no multipart parsing on
//! the device). The body streams to the SD owner (`files::upload`), which
//! writes `/PHOTOS/<name>`; the slideshow then shows it.

use embassy_time::{Duration, with_timeout};
use log::{info, warn};
use platform_idf::net::{TcpListener, TcpStream};

const PORT: u16 = 80;
/// Largest request head accepted.
const HEAD_MAX: usize = 2048;
/// Largest upload accepted (matches the slideshow's limit).
const BODY_MAX: usize = 16 * 1024 * 1024;

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Supren photo frame</title>
<style>
body{font-family:system-ui,sans-serif;margin:0;padding:24px;background:#111;color:#eee}
h1{font-size:1.4em;margin:0 0 16px}
label{display:block;padding:28px;border:2px dashed #666;border-radius:14px;text-align:center;font-size:1.2em}
input{display:none}
#log{margin-top:20px;line-height:1.8}
.ok{color:#7c7}.err{color:#e77}
</style></head><body>
<h1>Send photos to the frame</h1>
<label>Tap to choose JPEG photos<input id="f" type="file" accept="image/jpeg" multiple></label>
<div id="log"></div>
<script>
const log=document.getElementById('log');
document.getElementById('f').onchange=async e=>{
 for(const file of e.target.files){
  const row=document.createElement('div');row.textContent=file.name+' ...';log.prepend(row);
  try{
   const r=await fetch('/upload?name='+encodeURIComponent(file.name),{method:'POST',body:file});
   row.textContent=file.name+(r.ok?' sent':' failed ('+r.status+')');row.className=r.ok?'ok':'err';
  }catch(x){row.textContent=file.name+' failed';row.className='err';}
 }
 e.target.value='';
};
</script></body></html>"#;

/// Serve uploads forever (the network must be up).
pub async fn run() {
    let listener = match TcpListener::bind(PORT) {
        Ok(l) => l,
        Err(e) => {
            warn!("upload: listen on port {} failed: {:?}", PORT, e);
            return;
        }
    };
    info!("upload: web page on port {}", PORT);
    loop {
        let mut stream = listener.accept().await;
        // A stalled client must not hold the server forever.
        if with_timeout(Duration::from_secs(120), handle(&mut stream)).await.is_err() {
            warn!("upload: client timed out");
        }
    }
}

/// Response head buffer.
struct Head {
    buf: [u8; 256],
    len: usize,
}

impl core::fmt::Write for Head {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        if let (Some(d), Some(src)) = (self.buf.get_mut(self.len..self.len + n), s.as_bytes().get(..n)) {
            d.copy_from_slice(src);
        }
        self.len += n;
        Ok(())
    }
}

async fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    use core::fmt::Write;
    let mut head = Head { buf: [0; 256], len: 0 };
    let _ = write!(
        head,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(head.buf.get(..head.len).unwrap_or(&[])).await;
    let _ = stream.write_all(body).await;
}

async fn handle(stream: &mut TcpStream) {
    let mut head = [0u8; HEAD_MAX];
    let mut filled = 0usize;
    // Read until the end of the headers.
    let head_end = loop {
        let Some(room) = head.get_mut(filled..) else { return };
        if room.is_empty() {
            respond(stream, "431 Request Header Fields Too Large", "text/plain", b"headers too large").await;
            return;
        }
        match stream.read(room).await {
            Ok(0) | Err(_) => return,
            Ok(n) => filled += n,
        }
        if let Some(pos) = head.get(..filled).and_then(|h| h.windows(4).position(|w| w == b"\r\n\r\n")) {
            break pos + 4;
        }
    };
    let text = core::str::from_utf8(head.get(..head_end).unwrap_or(&[])).unwrap_or("");
    let mut lines = text.split("\r\n");
    let mut request_line = lines.next().unwrap_or("").split(' ');
    let (method, target) = (request_line.next().unwrap_or(""), request_line.next().unwrap_or(""));
    let content_length = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);

    match (method, target.split_once('?').map_or(target, |(p, _)| p)) {
        ("GET", "/") => respond(stream, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()).await,
        ("POST", "/upload") => {
            let mut name = [0u8; crate::files::UPLOAD_NAME_MAX];
            let name_len = file_name(target, &mut name);
            if name_len == 0 || content_length == 0 || content_length > BODY_MAX {
                respond(stream, "400 Bad Request", "text/plain", b"need ?name= and a JPEG body").await;
                return;
            }
            let name = core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("photo.jpg");
            let Some(mut upload) = crate::files::upload(name).await else {
                respond(stream, "503 Service Unavailable", "text/plain", b"no SD card").await;
                return;
            };
            let start = platform_idf::now_us();
            // Body bytes that arrived with the headers.
            let early = head.get(head_end..filled).unwrap_or(&[]);
            let mut received = early.len().min(content_length);
            upload.write(early.get(..received).unwrap_or(&[])).await;
            let mut buf = [0u8; 2048];
            while received < content_length {
                let want = (content_length - received).min(buf.len());
                match stream.read(buf.get_mut(..want).unwrap_or(&mut [])).await {
                    Ok(0) | Err(_) => {
                        warn!("upload: {} cut off after {} bytes", name, received);
                        upload.abort().await;
                        return;
                    }
                    Ok(n) => {
                        upload.write(buf.get(..n).unwrap_or(&[])).await;
                        received += n;
                    }
                }
            }
            let ok = upload.finish().await;
            let ms = platform_idf::now_us().wrapping_sub(start) / 1000;
            info!("upload: {} {} KiB in {} ms ({})", name, received / 1024, ms, if ok { "stored" } else { "failed" });
            if ok {
                respond(stream, "200 OK", "text/plain", b"stored").await;
            } else {
                respond(stream, "500 Internal Server Error", "text/plain", b"could not write the SD card").await;
            }
        }
        _ => respond(stream, "404 Not Found", "text/plain", b"not found").await,
    }
}

/// Extract `name=` from the query, percent-decoded, reduced to a safe FAT
/// name (letters, digits, `.-_ `), with a `.jpg` extension.
fn file_name(target: &str, out: &mut [u8; crate::files::UPLOAD_NAME_MAX]) -> usize {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let value = query.split('&').find_map(|kv| kv.strip_prefix("name=")).unwrap_or("");
    let bytes = value.as_bytes();
    // Leave room for ".jpg".
    let limit = out.len() - 4;
    let mut n = 0usize;
    let mut i = 0usize;
    while i < bytes.len() && n < limit {
        let mut b = bytes.get(i).copied().unwrap_or(0);
        i += 1;
        if b == b'%' {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (bytes.get(i).copied().and_then(hex), bytes.get(i + 1).copied().and_then(hex)) {
                b = (h * 16 + l) as u8;
                i += 2;
            }
        } else if b == b'+' {
            b = b' ';
        }
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b' ');
        if let Some(slot) = out.get_mut(n) {
            *slot = if keep { b } else { b'_' };
            n += 1;
        }
    }
    // Trim leading dots/spaces (hidden or invalid names).
    let start = out.iter().take(n).position(|&c| c != b'.' && c != b' ').unwrap_or(n);
    out.copy_within(start..n, 0);
    n -= start;
    let lower: [u8; 4] = core::array::from_fn(|k| out.get(n.wrapping_sub(4) + k).copied().unwrap_or(0).to_ascii_lowercase());
    let has_ext = n >= 4 && (&lower == b".jpg" || (n >= 5 && out.get(n - 5..n).is_some_and(|e| e.eq_ignore_ascii_case(b".jpeg"))));
    if n > 0 && !has_ext {
        for &c in b".jpg" {
            if let Some(slot) = out.get_mut(n) {
                *slot = c;
                n += 1;
            }
        }
    }
    n
}
