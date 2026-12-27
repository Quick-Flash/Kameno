/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The newest signed build, as CI publishes it on GitHub Pages
//! (`build.json` and `kameno-update.bin`), kept in the app's cache so it can
//! be sent while the phone is on the frame's hotspot (no internet there).
//! And the newest app, for a phone to install.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::firmware;

const SITE: &str = "https://quick-flash.github.io/Kameno/";
/// The newest app for Android.
const APK: &str = "https://github.com/Quick-Flash/Kameno/releases/download/app/kameno.apk";
/// Where the newest app is downloaded by hand.
pub const APP_PAGE: &str = "https://quick-flash.github.io/Kameno/app/";
/// This app's build, numbered as the frame's are; `None` in one built by hand.
pub fn app_build() -> Option<u32> {
    option_env!("KAMENO_BUILD")?.parse().ok()
}

/// The signed build is ~3 MB; leave room to grow.
const MAX_FILE: u64 = 16 * 1024 * 1024;
/// The app is ~80 MB.
const MAX_APK: u64 = 256 * 1024 * 1024;

/// A signed build, checked with the frame's own code.
#[derive(Clone, Debug)]
pub struct Build {
    /// CI build number (what the frame reports in its Hello).
    pub number: u32,
    pub bytes: Vec<u8>,
}

/// The app published last.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub number: u32,
    /// SHA-256 of the APK, in lowercase hex.
    sha256: String,
}

/// The newest published build: downloaded if the cache lacks it, else from
/// the cache; offline, the newest one cached. And the newest app, if online.
pub fn newest(cache: &Path) -> (Result<Build, String>, Option<App>) {
    match fetch_published() {
        Ok((n, app)) => (load(cache, n).or_else(|_| download(cache, n)).or_else(|e| newest_cached(cache).ok_or(e)), app),
        Err(e) => (newest_cached(cache).ok_or(e), None),
    }
}

/// Download `app` to `file`, unless it is there already. `progress` hears
/// the part done.
pub fn download_app(app: &App, file: &Path, progress: impl FnMut(f64)) -> Result<(), String> {
    if std::fs::File::open(file).is_ok_and(|f| copy_checked(f, std::io::sink(), app, |_| ()).is_ok()) {
        return Ok(());
    }
    let failed = |e: &dyn std::fmt::Display| format!("Could not download the app: {e}");
    let agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(900)))
        .https_only(true)
        .build()
        .new_agent();
    let mut reply = agent.get(APK).call().map_err(|e| failed(&e))?;
    let size = reply.body().content_length().unwrap_or(MAX_APK).max(1) as f64;
    // Write then rename, so a cut-off download never looks complete.
    let tmp = file.with_extension("part");
    let mut progress = progress;
    let result = std::fs::File::create(&tmp)
        .map_err(|e| failed(&e))
        .and_then(|out| copy_checked(reply.body_mut().as_reader(), out, app, |done| progress(done as f64 / size)))
        .and_then(|()| std::fs::rename(&tmp, file).map_err(|e| failed(&e)));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Copy the APK, and check that it is `app`.
fn copy_checked(from: impl Read, mut to: impl Write, app: &App, mut copied: impl FnMut(u64)) -> Result<(), String> {
    let (mut from, mut hash, mut buf, mut done) = (from.take(MAX_APK), Sha256::new(), vec![0; 64 * 1024], 0);
    loop {
        let n = from.read(&mut buf).map_err(|e| format!("The download stopped: {e}"))?;
        let Some(part) = buf.get(..n).filter(|part| !part.is_empty()) else { break };
        hash.update(part);
        to.write_all(part).map_err(|e| format!("Could not save the app: {e}"))?;
        done += n as u64;
        copied(done);
    }
    // Also while a newer one is being published.
    if format!("{:x}", hash.finalize()) != app.sha256 {
        return Err("The download is not the expected app. Try again in a few minutes.".into());
    }
    Ok(())
}

fn fetch_published() -> Result<(u32, Option<App>), String> {
    let text = ureq::get(&format!("{SITE}build.json"))
        .call()
        .and_then(|r| r.into_body().read_to_string())
        .map_err(|e| format!("could not check for updates: {e}"))?;
    published(&text).ok_or_else(|| "unreadable build.json".into())
}

/// The frame's build and the app from build.json.
fn published(json: &str) -> Option<(u32, Option<App>)> {
    let json: serde_json::Value = serde_json::from_str(json).ok()?;
    let number = |key: &str| json.get(key)?.as_u64()?.try_into().ok();
    let app = number("app_build").zip(json.get("app_sha256").and_then(|s| s.as_str()));
    Some((number("build")?, app.map(|(number, sha256)| App { number, sha256: sha256.into() })))
}

fn path(cache: &Path, number: u32) -> PathBuf {
    cache.join(format!("kameno-{number}.bin"))
}

fn load(cache: &Path, number: u32) -> Result<Build, String> {
    let bytes = std::fs::read(path(cache, number)).map_err(|e| e.to_string())?;
    firmware::check(&bytes)?;
    Ok(Build { number, bytes })
}

fn download(cache: &Path, number: u32) -> Result<Build, String> {
    let bytes = ureq::get(&format!("{SITE}kameno-update.bin"))
        .call()
        .and_then(|r| r.into_body().with_config().limit(MAX_FILE).read_to_vec())
        .map_err(|e| format!("could not download build {number}: {e}"))?;
    firmware::check(&bytes)?;
    // Write then rename, so a cut-off download never looks complete; then
    // drop older builds.
    let tmp = cache.join("kameno-download.tmp");
    std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, path(cache, number))).map_err(|e| e.to_string())?;
    for (n, old) in cached(cache) {
        if n != number {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(Build { number, bytes })
}

fn cached(cache: &Path) -> Vec<(u32, PathBuf)> {
    let Ok(dir) = std::fs::read_dir(cache) else { return Vec::new() };
    dir.filter_map(|e| {
        let path = e.ok()?.path();
        let n = path.file_name()?.to_str()?.strip_prefix("kameno-")?.strip_suffix(".bin")?.parse().ok()?;
        Some((n, path))
    })
    .collect()
}

fn newest_cached(cache: &Path) -> Option<Build> {
    let (n, _) = cached(cache).into_iter().max_by_key(|(n, _)| *n)?;
    load(cache, n).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_build_json() {
        let json = "{\"build\": 671, \"commit\": \"59ed476\", \"date\": \"2026-12-18\"}\n";
        assert_eq!(published(json), Some((671, None)));
        let app = App { number: 670, sha256: "ab".into() };
        assert_eq!(published("{\"build\":671,\"app_build\":670,\"app_sha256\":\"ab\"}"), Some((671, Some(app))));
        assert_eq!(published("{\"commit\": \"x\"}"), None);
    }

    #[test]
    fn only_the_expected_app_passes() {
        let app = App { number: 1, sha256: format!("{:x}", Sha256::digest(b"apk")) };
        let mut out = Vec::new();
        assert_eq!(copy_checked(&b"apk"[..], &mut out, &app, |_| ()), Ok(()));
        assert_eq!(out, b"apk");
        for wrong in [&b"ap"[..], b"apk+", b""] {
            assert!(copy_checked(wrong, Vec::new(), &app, |_| ()).is_err());
        }
    }
}
