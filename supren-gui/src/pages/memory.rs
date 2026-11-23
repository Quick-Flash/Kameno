/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Memory use per region, from the last firmware build's `memory.map`.

use supren_build::MemoryInfo;
use zgui::prelude::*;

/// Regions in the order the card lists them, with the names the card uses.
const REGIONS: [(&str, &str); 4] = [
    ("FLASH", "FLASH"),
    ("RAM", "RAM"),
    ("PERSISTENT_FLASH", "STORAGE"),
    ("BOOT_CONFIG", "BOOT"),
];

#[derive(Clone, Debug, PartialEq)]
struct Region {
    name: &'static str,
    used: u64,
    total: u64,
}

fn regions(summary: Vec<MemoryInfo>) -> Vec<Region> {
    REGIONS
        .iter()
        .filter_map(|(region, name)| {
            let info = summary.iter().find(|m| m.name == *region)?;
            Some(Region {
                name,
                used: info.used,
                total: info.total,
            })
        })
        .collect()
}

fn size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

#[component]
pub fn MemoryCard() -> impl IntoView {
    let loaded = RwSignal::new(None::<Vec<Region>>);
    let jobs = expect_context::<crate::jobs::Jobs>();
    // Reload after every firmware build.
    let reload = zgui::reactive::RenderEffect::new(move |_| {
        jobs.firmware_built.get();
        spawn(async move {
            let summary = blocking(|| {
                supren_build::read_memory_summary(&crate::project_root()).unwrap_or_default()
            })
            .await;
            loaded.set(Some(regions(summary)));
        });
    });
    on_cleanup_local(move || drop(reload));

    view! {
        column(class = "card", style:gap = "14px") {
            text(class = "caption") {"MEMORY · LAST BUILD"}
            for region in move || loaded.get().unwrap_or_default(), key = |r: &Region| r.name {
                column(class = "mem") {
                    row(class = "mem__head") {
                        text(style:font-weight = "500") {{region.name}}
                        text(class = "mono muted") {{format!("{} / {}", size(region.used), size(region.total))}}
                    }
                    box(class = "bar") {
                        box(
                            class = "bar__fill",
                            style:width = format!("{:.1}%", region.used as f64 * 100.0 / region.total.max(1) as f64),
                            style:background-color = if region.used * 5 > region.total * 4 { "#f2a541" } else { "#6aa8ff" }
                        )
                    }
                }
            }
            if move || loaded.get().is_some_and(|r| r.is_empty()) {
                text(class = "muted small") {"No memory.map yet. Build the firmware to see memory use."}
            }
        }
    }
}
