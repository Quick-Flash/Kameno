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
//!     cargo run --no-default-features --example frame-cli -- prepare <photo dir> <out dir>
//!
//! `prepare` makes screen-ready JPEGs (1024x600, upright, filled or fitted
//! as the app would) for copying to the card's /PHOTOS by hand.

use kameno_companion::core::{FileKind, Frame, firmware, http, link::Link, photo};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("prepare") {
        return prepare_dir(args.get(1).ok_or("photo dir")?, args.get(2).ok_or("out dir")?);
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
        Some("send") => {
            let path = args.get(2).ok_or("file")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("file");
            let (name, data) = match FileKind::of(name).ok_or("unsupported file type")? {
                FileKind::Photo => photo::prepare(name, &bytes)?,
                FileKind::Firmware => {
                    let info = firmware::check(&bytes)?;
                    println!("firmware for {} chips, {} bytes", info.family(), info.image_len);
                    (name.to_string(), bytes)
                }
                FileKind::Rom | FileKind::Music | FileKind::Recipe => (name.to_string(), bytes),
            };
            let folder = args.get(3).map_or("", String::as_str);
            let reply = http::upload(frame.http(), folder, &name, &data, |_| {})?;
            println!("{} {}", reply.status, reply.body);
        }
        _ => return Err("commands: hello, settings, set <name> <value>, send <file> [album or playlist], ls <folder>, rm <path>".into()),
    }
    Ok(())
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
