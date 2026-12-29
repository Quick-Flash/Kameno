/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Firmware updates from SD (see `docs/updates.md`). An uploaded `.bin` (a build signed by `update-sign`)
//! is checked while it is written
//! (`files::serve_upload` with [`app_image::Verifier`]) and kept as
//! `/UPDATE/KAMENO.BIN` with a `PENDING` marker; then Kameno restarts into
//! the rescue app (`kameno-rescue`), which checks it again, writes the `ota_0`
//! slot and boots it. Once the new Kameno mounts the card it removes the
//! staged image ([`after_boot`]), which is how it reports a good boot.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_time::{Duration, Timer};
use log::{info, warn};

use crate::storage::card::FatFs;

/// Everything lives in this directory, in 8.3 names the rescue app's FAT
/// reads without long-name support.
pub const DIR: &str = "UPDATE";
pub const IMAGE: &str = "KAMENO.BIN";
pub const PENDING: &str = "PENDING";
/// Radio firmware, sent as `kameno-radio.bin`; Kameno's Wi-Fi task installs it.
pub const RADIO_IMAGE: &str = "RADIO.BIN";
/// No more than the radio's flash slot.
pub const RADIO_MAX: u32 = 2 * 1024 * 1024;
static RADIO_STAGED: AtomicBool = AtomicBool::new(false);
const DONE: &str = "DONE";
const FAILED: &str = "FAILED";
/// Marks that the `update-selftest` build already staged itself once.
const SELFTEST: &str = "SELFTEST";

/// A verified radio firmware file is on the card.
pub fn radio_staged() {
    RADIO_STAGED.store(true, Ordering::Release);
}

/// The staged radio image, once after each upload, checked again as read
/// back from the card.
pub async fn take_radio() -> Option<Vec<u8>> {
    if !RADIO_STAGED.swap(false, Ordering::AcqRel) {
        return None;
    }
    let path = crate::storage::files::Path::join(&[DIR, "", RADIO_IMAGE])?;
    let mut file = Vec::new();
    let (size, _) = crate::storage::files::read_part(&path, 0, &mut []).await.ok()?;
    if size > RADIO_MAX || file.try_reserve_exact(size as usize).is_err() {
        warn!("update: no room for the radio image ({size} bytes)");
        return None;
    }
    file.resize(size as usize, 0);
    let (_, read) = crate::storage::files::read_part(&path, 0, &mut file).await.ok()?;
    let mut check = app_image::Verifier::new(RADIO_MAX);
    check.update(file.get(..read)?);
    match check.finish_radio(&app_image::UPDATE_KEY) {
        Ok(checked) => {
            file.truncate(checked.image_len as usize);
            Some(file)
        }
        Err(e) => {
            warn!("update: the staged radio image is bad: {e:?}");
            None
        }
    }
}

/// Called once the card is mounted: finish a completed install.
pub async fn after_boot(fs: &'static FatFs) {
    let dir = match fs.root_dir().open_dir(DIR).await {
        Ok(dir) => dir,
        Err(_) if cfg!(feature = "update-selftest") => match fs.root_dir().create_dir(DIR).await {
            Ok(dir) => dir,
            Err(_) => return,
        },
        Err(_) => return,
    };
    let installed = dir.open_file(DONE).await.is_ok();
    if installed {
        let _ = dir.remove(IMAGE).await;
        let _ = dir.remove(DONE).await;
        info!("update: installed firmware booted; staged image removed");
    }
    let failed = dir.open_file(FAILED).await.is_ok();
    if failed {
        let _ = dir.remove(FAILED).await;
        warn!("update: the rescue app rejected the last staged image");
    }
    let selftest_ran = dir.open_file(SELFTEST).await.is_ok();
    if cfg!(feature = "update-selftest") {
        if installed || failed {
            info!("update self-test: install {}", if installed { "done (staged, installed by rescue, booted)" } else { "failed in the rescue app" });
        } else if selftest_ran {
            info!("update self-test: already ran; delete /UPDATE/SELFTEST to run it again");
        } else if dir.create_file(SELFTEST).await.is_ok() {
            #[cfg(feature = "update-selftest")]
            selftest::START.signal(());
        }
    } else if selftest_ran {
        let _ = dir.remove(SELFTEST).await;
    }
}

/// `update-selftest`: upload the running image exactly as an HTTP upload
/// would (`files::upload`). The running image carries no signature (only
/// update files do), so it must be refused while it is written: the test
/// passes when nothing is staged. The install path itself is tested with a
/// signed upload.
#[cfg(feature = "update-selftest")]
pub mod selftest {
    use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
    use embassy_sync::signal::Signal;
    use embassy_time::{Duration, Timer};
    use log::{info, warn};

    pub static START: Signal<CriticalSectionRawMutex, ()> = Signal::new();

    pub fn spawn(spawner: embassy_executor::Spawner) {
        crate::diagnostics::task_stats::spawn(spawner, "update_selftest", run().unwrap());
    }

    #[embassy_executor::task]
    async fn run() {
        START.wait().await;
        let Some(len) = app_image::image_len(platform::ota::read_running) else {
            warn!("update self-test: the running partition holds no image");
            return;
        };
        info!("update self-test: staging the running image ({} bytes)", len);
        let mut upload = None;
        for _ in 0..50 {
            upload = crate::storage::files::upload(crate::storage::files::Folder::TOP, "kameno.bin").await;
            if upload.is_some() {
                break;
            }
            Timer::after(Duration::from_millis(200)).await;
        }
        let Some(mut upload) = upload else {
            warn!("update self-test: SD service unavailable");
            return;
        };
        let mut at = 0u32;
        while at < len {
            let spare = upload.spare();
            let n = spare.len().min((len - at) as usize);
            if !platform::ota::read_running(at, spare.get_mut(..n).unwrap_or(&mut [])) {
                warn!("update self-test: flash read failed at {}", at);
                upload.abort().await;
                return;
            }
            upload.commit(n).await;
            at += n as u32;
        }
        let staged = upload.finish().await;
        info!(
            "update self-test: {}",
            if staged { "FAILED: an unsigned image was accepted" } else { "PASSED: unsigned image refused, nothing staged" }
        );
    }
}

/// A verified image is staged: give the HTTP reply time to leave, then
/// restart into the rescue app to install it.
pub async fn install_staged() {
    let (used, size) = platform::core0_stack_used();
    info!("update: image staged; restarting into the rescue app (core 0 stack peak {used}/{size})");
    Timer::after(Duration::from_millis(1500)).await;
    platform::ota::restart_into_rescue();
    warn!("update: no rescue app to install with (old partition layout?)");
}
