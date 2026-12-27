/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Light or dark: the palette, and the person's choice of it.

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui_ui_tokens::prelude::*;

use super::parts::*;
use super::{State, platform};

/// The zgui components take their colours from the palette
/// (`:root:root` outweighs their own theme).
const LIGHT: &str = ":root:root {
  --bg-top:#f7f5f2; --bg:#ebe7e3; --card:#ffffff; --raised:#e8e4e1; --line:#d3cec9; --text:#1c2233; --dim:#586277;
  --accent:#0b7d60; --on-accent:#ffffff; --danger:#b3261e; --warn:#8a5a00;
  --blue:#0b7286; --green:#24733a; --mint:#0b7d60; --red:#b3323b; --amber:#8a5a00;
  --zui-type-family-sans:Body, 'Noto Sans', sans-serif;
  --zui-color-background:var(--card); --zui-color-foreground:var(--text); --zui-color-popover:var(--card); --zui-color-popover-foreground:var(--text);
  --zui-color-primary:var(--accent); --zui-color-primary-foreground:var(--on-accent); --zui-color-muted:var(--line); --zui-color-muted-foreground:var(--dim);
  --zui-color-border:transparent; --zui-color-input:var(--line); --zui-color-ring:var(--accent); --zui-color-scrim:#000000a8;
}";
/// What differs in the dark.
const DARK: &str = ":root:root {
  --bg-top:#141a2a; --bg:#06080e; --card:#1a202e; --raised:#242c3e; --line:#343e54; --text:#eef2fa; --dim:#a0abc2;
  --accent:#38d6aa; --on-accent:#061814; --danger:#f58080; --warn:#f8c566;
  --blue:#4cc9df; --green:#74d084; --mint:#38d6aa; --red:#f58a90; --amber:#f4b240;
}";

/// The choices, by name.
const LOOKS: [(&str, ColorScheme); 3] = [("Automatic", ColorScheme::System), ("Light", ColorScheme::Light), ("Dark", ColorScheme::Dark)];

fn file() -> std::path::PathBuf {
    platform::data_dir().join("look")
}

/// The look chosen last; at first, the device's own.
fn chosen() -> ColorScheme {
    let kept = std::fs::read_to_string(file()).unwrap_or_default();
    LOOKS.iter().find(|(name, _)| *name == kept).map_or(ColorScheme::System, |(_, look)| *look)
}

fn palette(look: ColorScheme) -> String {
    match look {
        ColorScheme::Light => LIGHT.into(),
        ColorScheme::Dark => format!("{LIGHT}\n{DARK}"),
        ColorScheme::System => format!("{LIGHT}\n@media (prefers-color-scheme: dark) {{ {DARK} }}"),
    }
}

/// Keep the palette as chosen while the calling component lives.
pub fn follow(s: State) {
    s.look.set(chosen());
    let sheet = Stylesheet::install("kameno-palette", &palette(s.look.get_untracked()));
    let following = RenderEffect::new(move |_| {
        let look = s.look.get();
        // The phone's own icons over the app: light ones in the dark.
        #[cfg(target_os = "android")]
        zgui::app::android::system_bar_theme(match look {
            ColorScheme::System => None,
            _ => Some(look == ColorScheme::Dark),
        });
        if let Some(sheet) = &sheet {
            sheet.replace(&palette(look));
        }
    });
    on_cleanup_local(move || drop(following));
}

/// Light, dark, or as the device is.
#[component]
pub fn LookChoice() -> impl IntoView {
    let s = State::current();
    let choose = move |name: &'static str, look: ColorScheme| {
        s.look.set(look);
        if std::fs::write(file(), name).is_err() {
            s.status.set("Could not keep that choice.".into());
        }
    };
    view! {
        row(class = "segments") {
            for l in move || LOOKS.to_vec(), key = |l: &(&'static str, ColorScheme)| l.0.to_string() {
                Tap(class:on = move || s.look.get() == l.1, on:click = move |_| choose(l.0, l.1)) { text {{l.0}} }
            }
        }
    }
}
