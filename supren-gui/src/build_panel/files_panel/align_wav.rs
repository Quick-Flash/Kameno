/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Realigns WAV files already on an SD card (written before `build_wav_bytes`
//! started sector-aligning new files at generation time) so `sd_card_task`'s
//! reads stop spanning two physical sectors. Operates on a plain local
//! folder — the device must already be in USB drive mode so its SD card is
//! mounted as a normal drive; this panel doesn't drive that mode switch
//! itself since it needs no live device connection once mounted.

use gpui::{AppContext, Context};

use super::super::BuildPanel;

#[derive(Clone)]
pub enum AlignWavStatus {
    Running,
    Done {
        aligned: Vec<String>,
        already_aligned: usize,
        errors: Vec<String>,
    },
    Cancelled,
}

pub fn trigger_align_wav(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    let Some(state) = &mut panel.files else {
        return;
    };
    state.align_wav_status = Some(AlignWavStatus::Running);
    cx.notify();

    cx.spawn(async move |this, cx| {
        let status = cx
            .background_spawn(async move {
                let Some(directory) = rfd::FileDialog::new()
                    .set_title("Select the mounted SD card drive")
                    .pick_folder()
                else {
                    return AlignWavStatus::Cancelled;
                };
                run(&directory)
            })
            .await;

        this.update(cx, |panel, cx| {
            if let Some(state) = &mut panel.files {
                state.align_wav_status = Some(status);
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
}

fn run(directory: &std::path::Path) -> AlignWavStatus {
    let mut aligned = Vec::new();
    let mut already_aligned = 0;
    let mut errors = Vec::new();

    for path in collect_wav_files(directory) {
        let display = path
            .strip_prefix(directory)
            .unwrap_or(&path)
            .display()
            .to_string();
        match realign_one(&path) {
            Ok(true) => aligned.push(display),
            Ok(false) => already_aligned += 1,
            Err(error) => errors.push(format!("{display}: {error}")),
        }
    }

    AlignWavStatus::Done {
        aligned,
        already_aligned,
        errors,
    }
}

/// `Ok(true)` if the file was misaligned and got fixed, `Ok(false)` if it was
/// already aligned.
fn realign_one(path: &std::path::Path) -> Result<bool, String> {
    let original = std::fs::read(path).map_err(|error| error.to_string())?;
    let result = wav_header::realign_wav_bytes(&original).map_err(|error| format!("{error:?}"))?;
    if result.bytes == original {
        return Ok(false);
    }
    std::fs::write(path, &result.bytes).map_err(|error| error.to_string())?;
    Ok(true)
}

fn collect_wav_files(path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(path) else {
        return out;
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        if entry_path.is_dir() {
            out.extend(collect_wav_files(&entry_path));
        } else if entry_path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
        {
            out.push(entry_path);
        }
    }
    out
}
