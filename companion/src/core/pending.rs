/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Finished photos and recipes waiting on this device. Each directory holds
//! one upload and its meal photos. Publish it only after all writes succeed.

use super::{FileKind, Frame, http, link::Link, recipe};
use std::fs;
use std::path::Path;

pub fn list(root: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    if !root.try_exists().map_err(|e| e.to_string())? {
        return Ok(names);
    }
    for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') && entry.file_type().map_err(|e| e.to_string())?.is_dir() && matches!(FileKind::of(&name), Some(FileKind::Recipe | FileKind::Photo)) {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn available(name: &str, taken: &[String]) -> Result<String, String> {
    let (stem, ext) = name.rsplit_once('.').ok_or("Missing extension")?;
    if !matches!(ext, "jpg" | "txt") {
        return Err("Expected a prepared photo or recipe".into());
    }
    let stem: String = stem.chars().take(50).map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') { c } else { '_' }).collect();
    let stem = stem.trim();
    let stem = if stem.is_empty() { "Photo" } else { stem };
    (1..=taken.len()+1)
        .map(|n| if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-copy{n}.{ext}") })
        .find(|file| !taken.iter().any(|t| t.eq_ignore_ascii_case(file)))
        .ok_or_else(|| "No free filename".into())
}

pub fn save<'a>(root: &Path, name: &str, data: &[u8], pictures: impl IntoIterator<Item = &'a [u8]>) -> Result<String, String> {
    let name = available(name, &list(root)?)?;
    let stage = root.join(format!("{name}.{}.part", std::process::id()));
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    fs::create_dir(&stage).map_err(|e| e.to_string())?;
    let write = || -> std::io::Result<()> {
        fs::write(stage.join(&name), data)?;
        for (i, jpeg) in pictures.into_iter().enumerate() {
            fs::write(stage.join(format!("meal-{i}.jpg")), jpeg)?;
        }
        fs::rename(&stage, root.join(&name))
    };
    if let Err(e) = write() {
        let _ = fs::remove_dir_all(stage);
        return Err(e.to_string());
    }
    Ok(name)
}

pub fn remove(root: &Path, name: &str) -> Result<(), String> {
    if Path::new(name).file_name().and_then(|s| s.to_str()) != Some(name) {
        return Err("Invalid saved name".into());
    }
    fs::remove_dir_all(root.join(name)).map_err(|e| e.to_string())
}

/// Keep the local copy until every upload has been acknowledged.
pub fn send(root: &Path, saved: &str, frame: Frame) -> Result<(), String> {
    let folder = if FileKind::of(saved) == Some(FileKind::Recipe) { "RECIPES" } else { "PHOTOS" };
    let taken = Link::connect(frame.protocol())?.list(folder)?.into_iter().map(|f| f.name).collect();
    upload(root, saved, frame, taken)
}

fn upload(root: &Path, saved: &str, frame: Frame, mut taken: Vec<String>) -> Result<(), String> {
    let dir = root.join(saved);
    let data = fs::read(dir.join(saved)).map_err(|e| e.to_string())?;
    let dish = FileKind::of(saved) == Some(FileKind::Recipe);
    // A connection may have dropped after the frame stored the file.
    // Resume only if this frame still has exactly the bytes we sent.
    let target = dir.join("target");
    let previous = fs::read_to_string(&target).ok();
    let mut name = None;
    if let Some(remote) = taken.iter().find(|f| previous.as_ref().is_some_and(|p| f.eq_ignore_ascii_case(p))) {
        let bytes = if dish { http::recipe(frame.http(), remote)?.into_bytes() } else { http::photo(frame.http(), remote)? };
        if bytes == data {
            name = Some(remote.clone());
        }
    }
    let name = match name {
        Some(name) => name,
        None => {
            let name = available(saved, &taken)?;
            fs::write(target, &name).map_err(|e| e.to_string())?;
            let reply = http::upload(frame.http(), "", &name, &data, |_| {})?;
            if !reply.ok() {
                return Err(reply.body);
            }
            name
        }
    };
    if dish {
        let mut existing: Vec<_> = taken.iter().filter(|f| recipe::picture_of(&name, f)).cloned().collect();
        for i in 0.. {
            let path = dir.join(format!("meal-{i}.jpg"));
            if !path.try_exists().map_err(|e| e.to_string())? {
                break;
            }
            let jpeg = fs::read(path).map_err(|e| e.to_string())?;
            let mut found = false;
            for (index, file) in existing.iter().enumerate() {
                if http::recipe_picture(frame.http(), file)? == jpeg {
                    existing.remove(index);
                    found = true;
                    break;
                }
            }
            if !found {
                let picture = recipe::picture_name(&name, &taken);
                let reply = http::upload_recipe_picture(frame.http(), &picture, &jpeg)?;
                if !reply.ok() {
                    return Err(reply.body);
                }
                taken.push(picture);
            }
        }
    }
    remove(root, saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener};

    #[test]
    fn saved_files_survive_failed_upload_and_resume() {
        let root = std::env::temp_dir().join(format!("kameno-pending-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        assert!(list(&root).unwrap().is_empty());
        let meal = save(&root, "Soup.txt", b"Soup", [b"first".as_slice(), b"second".as_slice()]).unwrap();
        let photo = save(&root, "../Lake.jpg", b"cropped", []).unwrap();
        assert_eq!(photo, "___Lake.jpg");
        let other = save(&root, "../Lake.jpg", b"another", []).unwrap();
        assert_ne!(photo, other);
        assert!(remove(&root, "..").is_err());
        remove(&root, &other).unwrap();
        assert_eq!(list(&root).unwrap().len(), 2);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut frame = Frame::at(Ipv4Addr::LOCALHOST);
        frame.http_port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for (request, body, status, reply) in [
                ("POST /upload?name=Soup.txt&folder=", "Soup", 200, "stored"),
                ("POST /upload?name=Soup.jpg&recipe=1", "first", 200, "stored"),
                ("POST /upload?name=Soup_2.jpg&recipe=1", "second", 500, "failed"),
                ("GET /recipe?name=Soup.txt", "", 200, "Soup"),
                ("GET /recipe?name=Soup.jpg", "", 200, "first"),
                ("POST /upload?name=Soup_2.jpg&recipe=1", "second", 200, "stored"),
                ("POST /upload?name=___Lake-copy2.jpg&folder=", "cropped", 200, "stored"),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut received = Vec::new();
                while !received.ends_with(format!("\r\n\r\n{body}").as_bytes()) {
                    let mut buf = [0; 512];
                    let n = stream.read(&mut buf).unwrap();
                    assert_ne!(n, 0);
                    received.extend_from_slice(&buf[..n]);
                    if received.windows(4).any(|s| s == b"\r\n\r\n") {
                        assert!(received.starts_with(request.as_bytes()));
                    }
                }
                write!(stream, "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\n\r\n{reply}", reply.len()).unwrap();
            }
        });
        assert!(upload(&root, &meal, frame, Vec::new()).is_err());
        assert_eq!(list(&root).unwrap().len(), 2);
        upload(&root, &meal, frame, vec!["Soup.txt".into(), "Soup.jpg".into()]).unwrap();
        assert_eq!(list(&root).unwrap(), std::slice::from_ref(&photo));
        upload(&root, &photo, frame, vec![photo.clone()]).unwrap();
        server.join().unwrap();
        assert!(list(&root).unwrap().is_empty());
        fs::remove_dir(root).unwrap();
    }
}
