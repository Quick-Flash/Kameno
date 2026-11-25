/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's core against a real frame, from a PC on the same network:
//!
//!     cargo run --no-default-features --example frame-cli -- <ip> hello
//!     cargo run --no-default-features --example frame-cli -- <ip> settings
//!     cargo run --no-default-features --example frame-cli -- <ip> set <name> <value>
//!     cargo run --no-default-features --example frame-cli -- <ip> send <file>

use supren_companion::core::{FileKind, Frame, firmware, http, link::Link, photo};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
                FileKind::Rom => (name.to_string(), bytes),
            };
            let reply = http::upload(frame.http(), &name, &data, |_| {})?;
            println!("{} {}", reply.status, reply.body);
        }
        _ => return Err("commands: hello, settings, set <name> <value>, send <file>".into()),
    }
    Ok(())
}
