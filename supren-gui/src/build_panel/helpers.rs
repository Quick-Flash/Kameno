/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{ScrollHandle, *};

use super::BuildPanel;
use super::build_options::{BoardTarget, DefmtTransport};
use super::task_tab::Msg;

pub fn checkbox_box(checked: bool) -> impl IntoElement {
    div()
        .size(px(14.))
        .rounded_sm()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| {
            el.border_color(rgb(0x1f6feb))
                .bg(rgb(0x1f6feb))
                .text_color(rgb(0xffffff))
                .text_xs()
                .child("✓")
        })
        .when(!checked, |el| {
            el.border_color(rgb(0x30363d)).bg(rgb(0x0d1117))
        })
}

pub fn is_at_bottom(scroll: &ScrollHandle) -> bool {
    let max = scroll.max_offset();
    if max.height <= px(0.) {
        return true;
    }
    max.height + scroll.offset().y < px(50.)
}

pub fn clean_log_line(s: &str) -> String {
    let last = s.split('\r').next_back().unwrap_or(s);
    strip_ansi(last)
}

pub fn strip_ansi(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            if i < bytes.len() && bytes[i] == b'[' {
                i += 1;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                i += 1;
            } else if i < bytes.len() {
                i += 1;
            }
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

pub fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let end = s
            .char_indices()
            .nth(max_chars.saturating_sub(1))
            .map(|(i, _)| i)
            .unwrap_or(s.len());
        format!("{}…", &s[..end])
    }
}

pub fn is_error_filter_line(line: &str) -> bool {
    line.starts_with("error")
        || line.starts_with("warning")
        || line.contains("error[E")
        || line.contains("  --> ")
        || line.starts_with("   = ")
        || line.starts_with("▶")
        || line.starts_with("✓")
        || line.starts_with("✗")
}

pub fn log_color(line: &str) -> Rgba {
    if line.starts_with("error") || line.contains("error[E") {
        rgb(0xf87171)
    } else if line.starts_with("warning") {
        rgb(0xfbbf24)
    } else if line.starts_with("✓") || line.contains("Finished") || line.contains("completed") {
        rgb(0x34d399)
    } else if line.starts_with("▶") || line.starts_with("Compiling") {
        rgb(0x60a5fa)
    } else {
        rgb(0x9ca3af)
    }
}

pub fn format_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{}s", s)
    } else {
        format!("{}m{}s", s / 60, s % 60)
    }
}

pub fn is_firmware_build(cmd: &str) -> bool {
    matches!(
        cmd,
        "build-debug"
            | "build-release"
            | "build-debug-deploy"
            | "build-release-deploy"
            | "build-controller-wiring"
            | "build-controller-wiring-release"
            | "build-controller-wiring-deploy"
            | "build-controller-wiring-release-deploy"
            | "clean-build-debug"
            | "clean-build-release"
            | "clean-build-debug-deploy"
            | "clean-build-release-deploy"
            | "clean-build-controller-wiring"
            | "clean-build-controller-wiring-release"
            | "clean-build-controller-wiring-deploy"
            | "clean-build-controller-wiring-release-deploy"
    )
}

pub fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

pub fn defmt_btn(
    cx: &mut Context<BuildPanel>,
    id: &'static str,
    label: &'static str,
    current: DefmtTransport,
    target: DefmtTransport,
) -> impl IntoElement {
    let active = current == target;
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .when(active, |el| el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff)))
        .when(!active, |el| {
            el.bg(rgb(0x21262d))
                .text_color(rgb(0x8b949e))
                .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.options.defmt = target;
            cx.notify();
        }))
        .child(label)
}

pub fn board_btn(
    cx: &mut Context<BuildPanel>,
    id: &'static str,
    label: &'static str,
    current: BoardTarget,
    target: BoardTarget,
) -> impl IntoElement {
    let active = current == target;
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .when(active, |el| el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff)))
        .when(!active, |el| {
            el.bg(rgb(0x21262d))
                .text_color(rgb(0x8b949e))
                .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.options.board = target;
            cx.notify();
        }))
        .child(label)
}

// Parse the defmt table from ELF bytes.
//
// Works around two common issues in projects that mix embassy (defmt 0.3.x) with
// workspace code (defmt 1.0.x):
//   1. Multiple `_defmt_version_` symbols → deduplicate in .strtab before parsing.
//   2. No version symbol despite a .defmt section → clear diagnostic, not a raw error.
pub fn parse_defmt_table(
    bytes: &[u8],
    tx: &std::sync::mpsc::Sender<Msg>,
) -> Option<defmt_decoder::Table> {
    use object::{Object, ObjectSymbol};

    // Pre-flight: count version symbols and check for .defmt section.
    let (has_defmt_section, version_count) = match object::File::parse(bytes) {
        Err(e) => {
            let _ = tx.send(Msg::Line(format!("⚠ Cannot parse ELF: {}", e)));
            return None;
        }
        Ok(elf) => {
            let has_defmt = elf.section_by_name(".defmt").is_some();
            let n = elf
                .symbols()
                .filter(|s| {
                    s.name()
                        .map(|n| {
                            n.starts_with("_defmt_version_ = ")
                                || n.starts_with("\"_defmt_version_ = ")
                        })
                        .unwrap_or(false)
                })
                .count();
            (has_defmt, n)
        }
    };

    if !has_defmt_section && version_count == 0 {
        let _ = tx.send(Msg::Line(
            "⚠ No defmt in ELF — build firmware with +defmt-usb selected".to_string(),
        ));
        return None;
    }

    if has_defmt_section && version_count == 0 {
        // .defmt section present but no _defmt_version_ symbol.
        // Two common causes:
        //   1. strip = true in Cargo.toml removes the entire symbol table — use strip = "debuginfo"
        //   2. The firmware was not built with +defmt-usb selected
        let _ = tx.send(Msg::Line(
            "⚠ .defmt section found but no version symbol in ELF.".to_string(),
        ));
        let _ = tx.send(Msg::Line(
            "  If release build: change strip = true → strip = \"debuginfo\" in Cargo.toml."
                .to_string(),
        ));
        let _ = tx.send(Msg::Line(
            "  Otherwise: select +defmt-usb and rebuild.".to_string(),
        ));
        return None;
    }

    // When there are multiple version symbols (e.g. embassy uses defmt 0.3.x and the
    // workspace uses defmt 1.0.x, both emitting `_defmt_version_ = 4`), deduplicate
    // within .strtab only so we don't corrupt debug sections.
    let owned;
    let src: &[u8] = if version_count > 1 {
        owned = dedup_defmt_version_strtab(bytes).unwrap_or_else(|| bytes.to_vec());
        &owned
    } else {
        bytes
    };

    match defmt_decoder::Table::parse_ignore_version(src) {
        Ok(Some(t)) => {
            let note = if version_count > 1 {
                " (multiple defmt versions merged)"
            } else {
                ""
            };
            let _ = tx.send(Msg::Line(format!("▶ defmt decoding active{}", note)));
            Some(t)
        }
        Ok(None) => {
            let _ = tx.send(Msg::Line(
                "⚠ No defmt in ELF — build firmware with +defmt-usb selected".to_string(),
            ));
            None
        }
        Err(e) => {
            let _ = tx.send(Msg::Line(format!("⚠ defmt decode error: {}", e)));
            None
        }
    }
}

// Deduplicate `_defmt_version_ = ` symbol name strings inside the ELF's .strtab section.
// Renames all but the first occurrence by changing the leading `_` to `X`, making
// defmt-decoder's symbol scanner ignore the duplicates.
//
// Scoped to .strtab only — avoids corrupting .debug_str or .debug_info which may
// contain the same string for unrelated reasons.
pub fn dedup_defmt_version_strtab(elf_bytes: &[u8]) -> Option<Vec<u8>> {
    use object::{Object, ObjectSection};

    let elf = object::File::parse(elf_bytes).ok()?;
    let strtab = elf.section_by_name(".strtab")?;
    let (start, len) = strtab.file_range()?;
    let start = start as usize;
    let end = start + len as usize;

    let mut out = elf_bytes.to_vec();

    for marker in [&b"_defmt_version_ = "[..], &b"\"_defmt_version_ = "[..]] {
        let mut found = false;
        let mut i = start;
        while i + marker.len() <= end {
            if out[i..i + marker.len()] == *marker {
                if found {
                    out[i] = b'X'; // e.g. `_defmt…` → `Xdefmt…`
                } else {
                    found = true;
                }
            }
            i += 1;
        }
    }

    Some(out)
}
