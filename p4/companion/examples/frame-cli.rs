/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's core against a real frame, from a PC on the same network:
//!
//!     cargo run --no-default-features --example frame-cli -- <ip> hello
//!     cargo run --no-default-features --example frame-cli -- <ip> settings
//!     cargo run --no-default-features --example frame-cli -- <ip> set <name> <value>
//!     cargo run --no-default-features --example frame-cli -- <ip> send <file>
//!     cargo run --no-default-features --example frame-cli -- <ip> ls <folder>
//!     cargo run --no-default-features --example frame-cli -- <ip> rm <folder/file>
//!     cargo run --no-default-features --example frame-cli -- <ip> show <album/photo or video>
//!     cargo run --no-default-features --example frame-cli -- <ip> mv <folder/file> <folder/file>
//!     cargo run --no-default-features --example frame-cli -- prepare <photo dir> <out dir>
//!     cargo run --no-default-features --example frame-cli -- convert <video> <out.avi>
//!     cargo run --no-default-features --example frame-cli -- recipe <link, text file or photos>
//!
//! `recipe` prints the recipe found there (for a photo, the reader is
//! downloaded to the temporary folder first). `convert` makes a video the frame plays (for its /PHOTOS), as `send`
//! does with one. `prepare` makes screen-ready JPEGs (1024x600, upright, filled or fitted
//! as the app would) for copying to the card's /PHOTOS by hand.

use kameno_companion::core::{FileKind, Frame, firmware, http, link::Link, photo, rom, scan, sort, video, web};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("prepare") {
        return prepare_dir(args.get(1).ok_or("photo dir")?, args.get(2).ok_or("out dir")?);
    }
    if args.first().map(String::as_str) == Some("convert") {
        return convert(args.get(1).ok_or("video")?, std::path::Path::new(args.get(2).ok_or("out file")?));
    }
    if args.first().map(String::as_str) == Some("recipe") {
        return recipe(&args[1..]);
    }
    let frame = Frame::at(args.first().ok_or("usage: frame-cli <ip> <command>")?.parse().map_err(|e| format!("{e}"))?);
    match args.get(1).map(String::as_str) {
        Some("hello") => {
            let mut link = Link::connect(frame.protocol())?;
            println!("{:?}", link.hello()?);
            println!("{:?}", link.telemetry()?);
        }
        Some("settings") => {
            let s = Link::connect(frame.protocol())?.settings()?;
            for e in &s.entries {
                let group = s.groups.get(&e.group).map_or("?", String::as_str);
                let value = s.values.get(&e.id).map(|v| e.format(v)).unwrap_or_default();
                println!("{group}.{} = {value}", e.name);
            }
        }
        Some("set") => {
            let (name, value) = (args.get(2).ok_or("name")?, args.get(3).ok_or("value")?);
            let mut link = Link::connect(frame.protocol())?;
            let s = link.settings()?;
            let e = s.entries.iter().find(|e| &e.name == name).ok_or("no such setting")?;
            link.set(e.id, &e.parse(value).ok_or("bad value")?)?;
            let s = link.settings()?;
            println!("{name} = {}", e.format(&s.values[&e.id]));
        }
        Some("ls") => {
            for f in Link::connect(frame.protocol())?.list(args.get(2).ok_or("folder")?)? {
                println!("{:>10}  {}", f.size, f.name);
            }
        }
        Some("rm") => Link::connect(frame.protocol())?.delete(args.get(2).ok_or("path")?)?,
        Some("mv") => Link::connect(frame.protocol())?.rename(args.get(2).ok_or("path")?, args.get(3).ok_or("new path")?)?,
        Some("show") => Link::connect(frame.protocol())?.start_game(args.get(2).ok_or("path in /PHOTOS")?)?,
        Some("send") => {
            let path = args.get(2).ok_or("file")?;
            let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("file");
            if FileKind::of(name) == Some(FileKind::Video) {
                let made = std::env::temp_dir().join(format!("kameno-{}.avi", std::process::id()));
                let reply = convert(path, &made).and_then(|()| http::upload_file(frame.http(), args.get(3).map_or("", String::as_str), &video::name(name), &made, |_| {}));
                let _ = std::fs::remove_file(&made);
                println!("{:?}", reply?);
                return Ok(());
            }
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            if rom::is_zip(name) {
                let folder = args.get(3).map_or("", String::as_str);
                return rom::unpack(&bytes, |name, data, _, _| {
                    let reply = http::upload(frame.http(), folder, name, data, |_| {})?;
                    if !reply.ok() {
                        return Err(reply.body);
                    }
                    println!("{name}: {}", reply.body);
                    Ok(())
                });
            }
            let (name, data) = match FileKind::of(name).ok_or("unsupported file type")? {
                FileKind::Photo => photo::prepare(name, &bytes)?,
                FileKind::Firmware => {
                    let info = firmware::check(&bytes)?;
                    println!("firmware for {} chips, {} bytes", info.family(), info.image_len);
                    (name.to_string(), bytes)
                }
                FileKind::Rom | FileKind::Music | FileKind::Recipe | FileKind::Video => (name.to_string(), bytes),
            };
            let folder = args.get(3).map_or("", String::as_str);
            let reply = http::upload(frame.http(), folder, &name, &data, |_| {})?;
            println!("{} {}", reply.status, reply.body);
        }
        _ => return Err("commands: hello, settings, set <name> <value>, send <file> [album or playlist], ls <folder>, rm <path>".into()),
    }
    Ok(())
}

fn convert(input: &str, out: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "android")]
    let mut source = std::fs::File::open(input).map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "android"))]
    let mut source = std::path::PathBuf::from(input);
    let mut last = 0;
    video::convert(&mut source, out, &mut |done| {
        let percent = (done * 100.0) as u32;
        if percent >= last + 10 {
            last = percent;
            println!("{percent} %");
        }
    })
}

fn prepare_dir(input: &str, output: &str) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
    let mut done = 0;
    for entry in std::fs::read_dir(input).map_err(|e| format!("{input}: {e}"))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if FileKind::of(name) != Some(FileKind::Photo) {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        match photo::prepare(name, &bytes) {
            Ok((out_name, jpeg)) => {
                std::fs::write(std::path::Path::new(output).join(&out_name), jpeg).map_err(|e| e.to_string())?;
                println!("{name} -> {out_name}");
                done += 1;
            }
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    println!("{done} photos ready in {output}; copy them to the card's /PHOTOS");
    Ok(())
}

fn recipe(from: &[String]) -> Result<(), String> {
    let first = from.first().ok_or("which recipe?")?;
    let recipe = if first.starts_with("http") {
        let (recipe, picture) = web::recipe(first)?;
        println!("(picture: {} bytes)", picture.map_or(0, |p| p.len()));
        recipe
    } else if FileKind::of(first) == Some(FileKind::Photo) {
        let dir = std::env::temp_dir();
        scan::download(&dir, |_| true)?;
        let start = std::time::Instant::now();
        let open = |from: &String| photo::open(from, &std::fs::read(from).map_err(|e| e.to_string())?);
        let photos = from.iter().map(open).collect::<Result<Vec<_>, _>>()?;
        let (recipe, doubts) = scan::read(&dir, &photos, |at| { eprintln!("{:.1?} {at:?}", start.elapsed()); true })?;
        println!("({:?}; in doubt: {doubts:?})\n", start.elapsed());
        recipe
    } else {
        sort::sort(&String::from_utf8_lossy(&std::fs::read(first).map_err(|e| e.to_string())?), false)
    };
    println!("{}", recipe.text());
    Ok(())
}
