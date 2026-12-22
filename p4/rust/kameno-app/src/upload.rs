/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! HTTP upload of JPEG photos and game ROMs to the SD owner.

use embassy_time::{Duration, with_timeout};
use log::{info, warn};
use platform::net::{TcpListener, TcpStream};

use crate::files::Kind;

const PORT: u16 = 80;
/// Largest request head accepted.
const HEAD_MAX: usize = 2048;
/// Largest upload accepted (matches the slideshow's limit).
const BODY_MAX: usize = 16 * 1024 * 1024;
/// A client that sends nothing for this long is dropped.
const IDLE: Duration = Duration::from_secs(20);
const HEADER_IDLE: Duration = Duration::from_secs(4);

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Kameno photo frame</title>
<style>
body{font-family:system-ui,sans-serif;margin:0;padding:24px;background:#111;color:#eee}
h1{font-size:1.4em;margin:0 0 16px}
label{display:block;padding:28px;border:2px dashed #666;border-radius:14px;text-align:center;font-size:1.2em}
input{display:block;width:100%;margin-top:12px;font:inherit}
#log{margin-top:20px;line-height:1.8}
.ok{color:#7c7}.err{color:#e77}
</style></head><body>
<h1>Send to the frame</h1>
<input id="a" placeholder="Album or playlist (optional)" autocomplete="off">
<label>Tap to choose photos or game ROMs<input id="f" type="file" accept="image/*,.gb,.gbc,.nes,.gba,.p8,.p8.png,.mp3,.txt,.bin" multiple></label>
<p>Photos your browser can open are resized and converted to JPEG before sending. Game Boy (.gb/.gbc), NES (.nes), GBA (.gba) ROMs and PICO-8 carts (.p8.png, .p8) open in the emulator. MP3s go to the music player, .txt recipes to Recipes; .m3u playlists and .album lists name files already on the frame. Photos and MP3s go into the album or playlist named above (made if new); without one, into the main one. A signed Kameno firmware file (kameno-update.bin) is checked, then installed; the frame restarts.</p>
<p>If the Wi-Fi sign-in window cannot choose files, open this page in your regular browser while connected to the frame.</p>
<div id="log" role="status"></div>
<h1>Frame Wi-Fi</h1>
<form id="w"><input id="ws" placeholder="Network name" autocomplete="off"><input id="wp" type="password" placeholder="Password">
<input type="submit" value="Join this network"></form>
<p>The frame restarts and joins it; if it cannot, it makes its own network again. Send an empty name to go back to its own network.</p>
<script>
document.getElementById('w').onsubmit=async e=>{
 e.preventDefault();
 const r=await fetch('/wifi',{method:'POST',body:document.getElementById('ws').value+'\n'+document.getElementById('wp').value}).catch(()=>null);
 log.textContent=r?await r.text():'The frame did not answer.';
};
const log=document.getElementById('log');
const picker=document.getElementById('f');
async function photoForFrame(file){
 const url=URL.createObjectURL(file);
 try{
  const image=new Image();
  image.src=url;
  await image.decode();
  const scale=Math.min(1,2048/Math.max(image.naturalWidth,image.naturalHeight));
  const canvas=document.createElement('canvas');
  canvas.width=Math.max(1,Math.round(image.naturalWidth*scale));
  canvas.height=Math.max(1,Math.round(image.naturalHeight*scale));
  canvas.getContext('2d').drawImage(image,0,0,canvas.width,canvas.height);
  return await new Promise((resolve,reject)=>{
   canvas.toBlob(blob=>blob?resolve(blob):reject(new Error('could not prepare JPEG')),'image/jpeg',0.9);
  });
 }finally{
  URL.revokeObjectURL(url);
 }
}
function upload(file,name,body,row){
 return new Promise((resolve,reject)=>{
  const req=new XMLHttpRequest();
  req.open('POST','/upload?name='+encodeURIComponent(name)+'&folder='+encodeURIComponent(document.getElementById('a').value.trim()));
  let timer;
  const deadline=message=>{
   clearTimeout(timer);
   timer=setTimeout(()=>{reject(new Error(message));req.abort();},45000);
  };
  req.onloadend=()=>clearTimeout(timer);
  deadline('no response from the frame');

  req.upload.onprogress=e=>{
   deadline('transfer stalled');
   if(e.lengthComputable) row.textContent=file.name+' · '+Math.floor(e.loaded*100/e.total)+'%';
  };
  req.upload.onload=()=>{
   row.textContent=file.name+' · waiting for the frame to save';
   deadline('the frame did not confirm the save');
  };
  req.onload=()=>req.status===200?resolve():reject(new Error(req.responseText||'HTTP '+req.status));
  req.onerror=()=>reject(new Error('connection lost'));
  req.send(body);
 });
}
picker.onchange=async()=>{
 const files=Array.from(picker.files);
 picker.disabled=true;
 for(const file of files){
  const row=document.createElement('div');log.prepend(row);
  try{
   const photo=!/\.(gbc?|nes|gba|bin|mp3|txt|p8)$/i.test(file.name);
   const name=photo&&!/\.jpe?g$/i.test(file.name)
    ? (file.name.replace(/\.[^.]+$/, '')||'Photo')+'.jpg' : file.name;
   row.textContent=file.name+(photo?' · preparing JPEG':' · connecting');
   const body=photo?await photoForFrame(file).catch(()=>{
    throw new Error('this browser could not open the photo');
   }):file;
   row.textContent=file.name+' · connecting';
   await upload(file,name,body,row);
   row.textContent=file.name+(/\.bin$/i.test(file.name)?' · installing; the frame restarts':' · saved');
   row.className='ok';
  }catch(e){
   row.textContent=file.name+' · '+e.message;row.className='err';
  }
 }
 picker.value='';
 picker.disabled=false;
};
</script></body></html>"#;

/// Serve uploads forever (the network must be up).
pub async fn run(captive: bool) {
    let listener = match TcpListener::bind(PORT) {
        Ok(l) => l,
        Err(e) => {
            warn!("upload: listen on port {} failed: {:?}", PORT, e);
            return;
        }
    };
    info!("upload: web page on port {}", PORT);
    // Mobile browsers can open idle sockets and send portal probes while
    // another socket is transferring a file. File writes remain serialized.
    embassy_futures::join::join3(
        serve_client(&listener, captive),
        serve_client(&listener, captive),
        serve_client(&listener, captive),
    ).await;
}

async fn serve_client(listener: &TcpListener, captive: bool) {
    loop {
        let mut stream = listener.accept().await;
        // No overall deadline: a big file over a slow link may take minutes.
        // Stalls are caught per read (`IDLE`), which aborts the upload
        // cleanly instead of abandoning the SD writer mid-file.
        handle(&mut stream, captive).await;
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
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let result = with_timeout(IDLE, async {
        stream.write_all(head.buf.get(..head.len).unwrap_or(&[])).await?;
        stream.write_all(body).await
    }).await;
    if !matches!(result, Ok(Ok(()))) {
        warn!("upload: response {} could not be sent: {:?}", status, result);
    }
}

/// Someone opened the page (or a phone that joined probed it).
pub static USED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

async fn handle(stream: &mut TcpStream, captive: bool) {
    USED.store(true, core::sync::atomic::Ordering::Relaxed);
    let mut head = [0u8; HEAD_MAX];
    let mut filled = 0usize;
    // Read until the end of the headers.
    let head_end = loop {
        let Some(room) = head.get_mut(filled..) else { return };
        if room.is_empty() {
            respond(stream, "431 Request Header Fields Too Large", "text/plain", b"headers too large").await;
            return;
        }
        match with_timeout(HEADER_IDLE, stream.read(room)).await {
            Ok(Ok(n)) if n > 0 => filled += n,
            _ => return,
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
        ("GET", "/") => {
            info!("upload: browser requested the upload page");
            respond(stream, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()).await;
        }
        ("GET" | "HEAD", "/favicon.ico") => respond(stream, "204 No Content", "text/plain", b"").await,
        ("GET", "/photo") => send_file(stream, target, Kind::Photo).await,
        ("GET", "/recipe") => send_file(stream, target, Kind::Recipe).await,
        ("GET", "/playlist") => send_file(stream, target, Kind::Playlist).await,
        ("GET", "/album") => send_file(stream, target, Kind::Album).await,
        ("POST", "/upload") => {
            let mut name = [0u8; crate::files::UPLOAD_NAME_MAX];
            let name_len = file_name(target, &mut name);
            let kind = crate::files::Kind::of(name.get(..name_len).unwrap_or(&[]));
            let limit = size_limit(kind);
            if content_length == 0 || content_length > limit {
                warn!("upload: rejected invalid filename or content length ({})", content_length);
                respond(stream, "400 Bad Request", "text/plain", b"Choose a JPEG (up to 16 MiB), a GB, GBC, or NES ROM (up to 8 MiB), a GBA ROM (up to 16 MiB), an MP3, a .txt recipe (up to 16 KiB), or a Kameno firmware .bin").await;
                return;
            }
            let name = core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("photo.jpg");
            let start = platform::now_us();
            info!("upload: receiving {} ({} bytes)", name, content_length);
            // `recipe=1`: a recipe's picture, kept with the recipes.
            let recipe = kind == Some(Kind::Photo) && target.split(['?', '&']).any(|kv| kv == "recipe=1");
            let started = match recipe {
                true => crate::files::upload_recipe_picture(name).await,
                false => crate::files::upload(folder(target), name).await,
            };
            let Some(mut upload) = started else {
                respond(stream, "503 Service Unavailable", "text/plain", b"SD card is unavailable").await;
                return;
            };
            let mut sd_wait_us = 0;
            // Body bytes that arrived with the headers.
            let early = head.get(head_end..filled).unwrap_or(&[]);
            let mut received = early.len().min(content_length);
            let write_start = platform::now_us();
            upload.write(early.get(..received).unwrap_or(&[])).await;
            sd_wait_us += platform::now_us().wrapping_sub(write_start);
            let mut next_progress = 256 * 1024;
            // Read straight into the upload buffers (no copy).
            while received < content_length {
                let left = content_length - received;
                let spare = upload.spare();
                let want = left.min(spare.len());
                match with_timeout(IDLE, stream.read(spare.get_mut(..want).unwrap_or(&mut []))).await {
                    Ok(Ok(0)) | Ok(Err(_)) | Err(_) => {
                        warn!("upload: {} cut off after {} bytes", name, received);
                        upload.abort().await;
                        return;
                    }
                    Ok(Ok(n)) => {
                        let write_start = platform::now_us();
                        upload.commit(n).await;
                        sd_wait_us += platform::now_us().wrapping_sub(write_start);
                        received += n;
                        if received >= next_progress {
                            info!("upload: {} {}/{} KiB, {} ms waiting on SD",
                                  name, received / 1024, content_length / 1024, sd_wait_us / 1000);
                            next_progress += 256 * 1024;
                        }
                    }
                }
            }
            let finish_start = platform::now_us();
            let ok = upload.finish().await;
            info!("upload: {} SD finalize {} ms", name, platform::now_us().wrapping_sub(finish_start) / 1000);
            let ms = platform::now_us().wrapping_sub(start) / 1000;
            info!(
                "upload: {} {} KiB in {} ms = {} KiB/s ({})",
                name,
                received / 1024,
                ms,
                received as u64 * 1000 / 1024 / ms.max(1),
                if ok { "stored" } else { "failed" }
            );
            let firmware = kind == Some(crate::files::Kind::Firmware);
            match (ok, firmware) {
                (true, false) => respond(stream, "200 OK", "text/plain", b"stored").await,
                (true, true) => respond(stream, "200 OK", "text/plain", b"installing").await,
                (false, false) => respond(stream, "500 Internal Server Error", "text/plain", b"could not write the SD card").await,
                (false, true) => {
                    respond(stream, "422 Unprocessable Content", "text/plain", b"not a Kameno update for this frame: use the signed build (kameno-update.bin) for this chip revision").await
                }
            }
        }
        ("POST", "/wifi") => set_wifi(stream, head.get(head_end..filled).unwrap_or(&[]), content_length).await,
        ("GET" | "HEAD", _) if captive => {
            use core::fmt::Write;
            let mut head = Head { buf: [0; 256], len: 0 };
            let _ = write!(
                head,
                "HTTP/1.1 302 Found\r\nLocation: http://{}/\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                crate::wifi_probe::AP_ADDRESS
            );
            let _ = with_timeout(IDLE, stream.write_all(&head.buf[..head.len])).await;
        }
        _ => respond(stream, "404 Not Found", "text/plain", b"not found").await,
    }
}

/// `POST /wifi`: the body is the network name, a newline, and the
/// password (an empty body forgets the network). Saved, then the frame
/// restarts to join it.
async fn set_wifi(stream: &mut TcpStream, early: &[u8], content_length: usize) {
    let mut body = [0u8; 128];
    let Some(room) = body.get_mut(..content_length) else {
        respond(stream, "400 Bad Request", "text/plain", b"too long").await;
        return;
    };
    let mut got = early.len().min(room.len());
    room[..got].copy_from_slice(&early[..got]);
    while got < room.len() {
        match with_timeout(IDLE, stream.read(&mut room[got..])).await {
            Ok(Ok(n)) if n > 0 => got += n,
            _ => return,
        }
    }
    let text = core::str::from_utf8(room).unwrap_or("");
    let (ssid, password) = text.split_once('\n').unwrap_or((text, ""));
    let mut item = [0u8; crate::tasks::storage::WIFI_MAX];
    let item = match crate::wifi_probe::network_item(ssid.trim_end_matches('\r'), password, &mut item) {
        Ok(item) => item,
        Err(why) => {
            respond(stream, "400 Bad Request", "text/plain", why.as_bytes()).await;
            return;
        }
    };
    if crate::tasks::storage::store_blob(crate::tasks::storage::WIFI_KEY, item).await.is_err() {
        respond(stream, "500 Internal Server Error", "text/plain", b"could not save it").await;
        return;
    }
    info!("upload: Wi-Fi network saved; restarting to join it");
    respond(stream, "200 OK", "text/plain", b"saved: the frame restarts and joins it").await;
    embassy_time::Timer::after_millis(500).await;
    platform::restart();
}

/// One photo download's state, kept out of the HTTP tasks' futures (they
/// live in internal RAM, whose remainder is the main stack).
struct Download {
    path: crate::files::Path,
    head: Head,
    block: crate::files::ReadBlock,
}

/// Allocated in PSRAM on the first download and kept: one download at a time.
static DOWNLOAD: embassy_sync::mutex::Mutex<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, Option<&'static mut Download>> =
    embassy_sync::mutex::Mutex::new(None);

/// Send `/PHOTOS/<name>` for `GET /photo?name=...` (the companion app
/// makes its thumbnails from it), `/RECIPES/<name>` for
/// `GET /recipe?name=...` (to change it), or a playlist or album file for
/// `GET /playlist?name=...` and `GET /album?name=...`.
async fn send_file(stream: &mut TcpStream, target: &str, kind: Kind) {
    use core::fmt::Write;
    let mut guard = DOWNLOAD.lock().await;
    // SAFETY: all-zero bytes are a valid `Download` (arrays and integers).
    let d = guard.get_or_insert_with(|| alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<Download>::new_zeroed().assume_init() }));
    if file_path(target, kind, &mut d.path).is_none() {
        respond(stream, "400 Bad Request", "text/plain", b"name a file in that folder").await;
        return;
    }
    // Whole blocks straight from the card: offsets stay sector-aligned, so
    // the SD driver reads directly into the (cache-line aligned) block.
    let (total, mut len) = match crate::files::read_into(&d.path, 0, &mut d.block).await {
        Ok(first) => first,
        Err(_) => {
            respond(stream, "404 Not Found", "text/plain", b"no such file").await;
            return;
        }
    };
    d.head.len = 0;
    let _ = write!(
        d.head,
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {total}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        if kind == Kind::Photo { "image/jpeg" } else { "text/plain; charset=utf-8" }
    );
    if !matches!(with_timeout(IDLE, stream.write_all(d.head.buf.get(..d.head.len).unwrap_or(&[]))).await, Ok(Ok(()))) {
        return;
    }
    let mut sent = 0u32;
    while len > 0 {
        if !matches!(with_timeout(IDLE, stream.write_all(d.block.bytes().get(..len).unwrap_or(&[]))).await, Ok(Ok(()))) {
            warn!("upload: download cut off after {} of {} bytes", sent, total);
            return;
        }
        sent += len as u32;
        if sent >= total {
            return;
        }
        len = match crate::files::read_into(&d.path, sent, &mut d.block).await {
            Ok((_, len)) => len,
            Err(_) => {
                warn!("upload: download failed at {} of {} bytes", sent, total);
                return;
            }
        };
    }
}

/// `<kind's folder>/<name>` for `?name=<name>`, percent-decoded. Only a
/// file of that kind in that folder: no separators or `..`.
fn file_path(target: &str, kind: Kind, path: &mut crate::files::Path) -> Option<()> {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let value = query.split('&').find_map(|kv| kv.strip_prefix("name="))?.as_bytes();
    let dir = kind.dir().as_bytes();
    path.bytes.get_mut(..dir.len())?.copy_from_slice(dir);
    *path.bytes.get_mut(dir.len())? = b'/';
    path.len = dir.len() + 1;
    let mut i = 0;
    while i < value.len() {
        let mut b = *value.get(i)?;
        i += 1;
        if b == b'%' {
            let hex = |c: u8| (c as char).to_digit(16);
            b = (hex(*value.get(i)?)? * 16 + hex(*value.get(i + 1)?)?) as u8;
            i += 2;
        } else if b == b'+' {
            b = b' ';
        }
        if b == b'/' || b == b'\\' || b == 0 {
            return None;
        }
        *path.bytes.get_mut(path.len)? = b;
        path.len += 1;
    }
    let name = path.bytes.get(dir.len() + 1..path.len)?;
    let ok = !name.is_empty() && name != b".." && Kind::of(name) == Some(kind);
    ok.then_some(())
}

/// The largest accepted upload of `kind`; zero for unsupported files.
pub fn size_limit(kind: Option<crate::files::Kind>) -> usize {
    match kind {
        Some(crate::files::Kind::Photo) => BODY_MAX,
        Some(crate::files::Kind::Firmware) => platform::ota::update_capacity() as usize,
        Some(crate::files::Kind::Music) => 64 * 1024 * 1024,
        Some(crate::files::Kind::Recipe) => frame_ui::screens::recipes::TEXT_MAX,
        Some(crate::files::Kind::Playlist | crate::files::Kind::Album) => 64 * 1024,
        Some(kind) => kind.game().map_or(0, |game| game.rom_limit() as usize),
        None => 0,
    }
}

/// `folder=` from the query (an album or playlist), percent-decoded.
fn folder(target: &str) -> crate::files::Folder {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let value = query.split('&').find_map(|kv| kv.strip_prefix("folder=")).unwrap_or("").as_bytes();
    let mut out = [0u8; crate::files::FOLDER_MAX];
    let (mut n, mut i) = (0, 0);
    while let (Some(&b), Some(slot)) = (value.get(i), out.get_mut(n)) {
        i += 1;
        let hex = |c: Option<&u8>| c.and_then(|&c| (c as char).to_digit(16));
        *slot = match (b, hex(value.get(i)), hex(value.get(i + 1))) {
            (b'%', Some(h), Some(l)) => {
                i += 2;
                (h * 16 + l) as u8
            }
            (b'+', _, _) => b' ',
            (b, _, _) => b,
        };
        n += 1;
    }
    crate::files::Folder::from_name(out.get(..n).unwrap_or(&[]))
}

/// Extract `name=` from the query, percent-decoded, reduced to a safe FAT
/// name (letters, digits, `.-_ ',!`) while preserving the supported extension.
fn file_name(target: &str, out: &mut [u8; crate::files::UPLOAD_NAME_MAX]) -> usize {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let value = query.split('&').find_map(|kv| kv.strip_prefix("name=")).unwrap_or("");
    let (stem, ext) = value.rsplit_once('.').unwrap_or(("", ""));
    let ext_len = ext.len() + 1;
    if crate::files::Kind::of(value.as_bytes()).is_none() {
        return 0;
    }
    let bytes = stem.as_bytes();
    let limit = out.len() - ext_len;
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
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b' ' | b'\'' | b',' | b'!');
        if let Some(slot) = out.get_mut(n) {
            *slot = if keep { b } else { b'_' };
            n += 1;
        }
    }
    // Trim leading dots/spaces (hidden or invalid names).
    let start = out.iter().take(n).position(|&c| c != b'.' && c != b' ').unwrap_or(n);
    out.copy_within(start..n, 0);
    n -= start;
    if n == 0 {
        return 0;
    }
    out[n] = b'.';
    out[n + 1..n + ext_len].copy_from_slice(ext.as_bytes());
    n += ext_len;
    n
}
