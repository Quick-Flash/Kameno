/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The newest signed build, as CI publishes it on GitHub Pages
//! (`build.json` and `kameno-update.bin`), kept in the app's cache so it can
//! be sent while the phone is on the frame's hotspot (no internet there).

use std::path::{Path, PathBuf};

use super::firmware;

const SITE: &str = "https://quick-flash.github.io/Kameno/";
/// Where the newest app is downloaded.
pub const APP_PAGE: &str = "https://quick-flash.github.io/Kameno/app/";
/// This app's build, numbered as the frame's are; `None` in one built by hand.
pub fn app_build() -> Option<u32> {
    option_env!("KAMENO_BUILD")?.parse().ok()
}

/// The signed build is ~3 MB; leave room to grow.
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// A signed build, checked with the frame's own code.
#[derive(Clone, Debug)]
pub struct Build {
    /// CI build number (what the frame reports in its Hello).
    pub number: u32,
    pub bytes: Vec<u8>,
}

/// The newest published build: downloaded if the cache lacks it, else from
/// the cache; offline, the newest one cached.
pub fn newest(cache: &Path) -> Result<Build, String> {
    match fetch_number().and_then(|n| load(cache, n).or_else(|_| download(cache, n))) {
        Ok(build) => Ok(build),
        Err(e) => newest_cached(cache).ok_or(e),
    }
}

fn fetch_number() -> Result<u32, String> {
    let text = ureq::get(&format!("{SITE}build.json"))
        .call()
        .and_then(|r| r.into_body().read_to_string())
        .map_err(|e| format!("could not check for updates: {e}"))?;
    build_number(&text).ok_or_else(|| "unreadable build.json".into())
}

/// `"build": N` from build.json.
fn build_number(json: &str) -> Option<u32> {
    let rest = json.split_once("\"build\"")?.1.trim_start().strip_prefix(':')?.trim_start();
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest.get(..digits)?.parse().ok()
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
    fn reads_build_number() {
        let json = "{\"build\": 671, \"commit\": \"59ed476\", \"date\": \"2026-12-18\"}\n";
        assert_eq!(build_number(json), Some(671));
        assert_eq!(build_number("{\"build\":5}"), Some(5));
        assert_eq!(build_number("{\"commit\": \"x\"}"), None);
    }
}
