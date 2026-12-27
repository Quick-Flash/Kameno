/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Converting with the ffmpeg installed on this computer.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use frame_video::{FPS_MAX, HEIGHT, PRELOAD_MS, WIDTH};

use super::{LIMIT, TOO_LONG};

/// ffmpeg's scale of JPEG quality, 2 (best) to 31. 7 looks the same and is
/// 40 % larger; 13 is 20 % smaller and shows blocks in fog.
const QUALITY: u32 = 10;

const MISSING: &str = "converting videos needs ffmpeg: install it (Linux: your package manager; Windows: winget install ffmpeg) and try again";

fn tool(name: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window.
        command.creation_flags(0x0800_0000);
    }
    command.stdin(Stdio::null());
    command
}

/// Width, height (as shown, so turned if the file says so) and length in
/// seconds.
fn probe(input: &Path) -> Result<(u32, u32, f64), String> {
    let out = tool("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args(["stream=width,height:stream_side_data=rotation:format=duration", "-of", "default=noprint_wrappers=1"])
        .arg(input)
        .output()
        .map_err(|_| MISSING)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')?.trim().parse::<f64>().ok());
    let (Some(w), Some(h)) = (value("width"), value("height")) else { return Err("not a video this computer can read".into()) };
    let (w, h) = if value("rotation").unwrap_or(0.0).abs() % 180.0 == 90.0 { (h, w) } else { (w, h) };
    Ok((w as u32, h as u32, value("duration").unwrap_or(0.0)))
}

pub fn convert(input: &Path, out: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let (width, height, seconds) = probe(input)?;
    let size = format!("{WIDTH}:{HEIGHT}");
    // JPEG's colours: full range, BT.601.
    let scale = |how: &str| format!("scale={size}:force_original_aspect_ratio={how}:flags=lanczos:out_range=full:out_color_matrix=bt601");
    let place = if super::covers(width, height) {
        format!("{},crop={size}", scale("increase"))
    } else {
        format!("{},pad={size}:-1:-1", scale("decrease"))
    };
    let filter = format!("fps='min({FPS_MAX},source_fps)',{place},setsar=1,hflip,vflip,format=yuvj420p");
    let mut child = tool("ffmpeg")
        .args(["-v", "error", "-y", "-progress", "pipe:1", "-i"])
        .arg(input)
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-vf", &filter])
        .args(["-c:v", "mjpeg", "-q:v", &QUALITY.to_string(), "-trellis", "1"])
        .args(["-c:a", "pcm_s16le", "-ac", "2", "-ar", "44100"])
        .args(["-audio_preload", &(PRELOAD_MS * 1000).to_string(), "-f", "avi"])
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| MISSING)?;
    // Read beside its progress, so that it never waits to complain.
    let complaints = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = e.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        })
    });
    let mut too_long = false;
    for line in child.stdout.take().into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
        match line.split_once('=') {
            Some(("out_time_us", us)) if seconds > 0.0 => {
                progress((us.trim().parse::<f64>().unwrap_or(0.0) / 1e6 / seconds).clamp(0.0, 1.0));
            }
            Some(("total_size", bytes)) if bytes.trim().parse::<u64>().is_ok_and(|n| n > LIMIT) => {
                too_long = true;
                let _ = child.kill();
            }
            _ => {}
        }
    }
    let done = child.wait().map_err(|e| e.to_string())?;
    let complaints = complaints.and_then(|c| c.join().ok()).unwrap_or_default();
    match done.success() {
        _ if too_long || std::fs::metadata(out).is_ok_and(|m| m.len() > LIMIT) => Err(TOO_LONG.into()),
        true => Ok(()),
        false => Err(format!("ffmpeg: {}", complaints.lines().last().unwrap_or("could not convert it"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs ffmpeg; without it there is nothing to test.
    #[test]
    fn makes_what_the_frame_plays() {
        if tool("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("kameno-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (size, sound) in [("640x360", true), ("240x426", false)] {
            let (input, out) = (dir.join("in.mkv"), dir.join("out.avi"));
            let mut c = tool("ffmpeg");
            c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc=size={size}:rate=60:duration=1")]);
            if sound {
                c.args(["-f", "lavfi", "-i", "sine=duration=1"]);
            }
            assert!(c.arg(&input).status().unwrap().success());
            assert!(!super::super::plays(&mut std::fs::File::open(&input).unwrap()));
            let mut last = 0.0;
            super::super::convert(&mut input.clone(), &out, &mut |p| last = p).unwrap();
            assert!(last > 0.9, "{last}");
            let made = std::fs::read(&out).unwrap();
            let (format, frames, samples) = super::super::avi::tests::read(&made);
            assert_eq!((format.width, format.height, format.frame_us), (WIDTH, HEIGHT, 33_333));
            assert_eq!(format.sound_rate, sound.then_some(44_100));
            assert_eq!(frames.len(), 30);
            assert_eq!(samples > 40_000, sound);
            // Made already: only copied.
            let again = dir.join("again.avi");
            super::super::convert(&mut out.clone(), &again, &mut |_| {}).unwrap();
            assert_eq!(std::fs::read(&again).unwrap(), made);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
