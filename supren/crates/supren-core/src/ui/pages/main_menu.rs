/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;

use crate::io::ButtonAction;
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, DisplayData, MAIN_MENU_COUNTER, MAIN_MENU_NAMES, MAIN_MENU_STATUS,
    MAIN_MENU_TITLE, MAIN_MENU_VALUES, TITLE_FONT,
};
use task_runtime::cpu_monitor::CpuStats;

// Specialized fast formatter for decimal percentages (e.g., "45.6%")
macro_rules! format_percent {
    ($value:expr) => {{
        let tenths = ($value * 10.0) as i32;
        let whole = tenths / 10;
        let frac = tenths % 10;
        let mut s: String<5> = String::new();
        // Manual formatting to avoid write! overhead
        if whole >= 100 {
            let _ = s.push((b'0' + (whole / 100) as u8) as char);
            let _ = s.push((b'0' + ((whole / 10) % 10) as u8) as char);
            let _ = s.push((b'0' + (whole % 10) as u8) as char);
        } else if whole >= 10 {
            let _ = s.push((b'0' + (whole / 10) as u8) as char);
            let _ = s.push((b'0' + (whole % 10) as u8) as char);
        } else {
            let _ = s.push((b'0' + whole as u8) as char);
        }
        let _ = s.push('.');
        let _ = s.push((b'0' + frac as u8) as char);
        let _ = s.push('%');
        s
    }};
}

pub fn render<D, const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>(
    ui: &mut Ui<'_, D, Rgb565>,
    data: &DisplayData<N2, N3>,
    cpu_stats: &CpuStats<TASKS, CORES>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    // Names and values are laid out as two side-by-side columns built in
    // lockstep (one `writeln!` pair per row): names are entirely
    // compile-time-fixed (task/core identities never change at runtime), so
    // the caller draws MAIN_MENU_NAMES exactly once and leaves it alone
    // forever — same treatment as the static "Settings"/"About" labels.
    // Values change only when fresh `CpuStats` arrive (~1 Hz, the
    // cpu_monitor's report rate); the caller marks MAIN_MENU_VALUES dirty
    // only then. Splitting the columns also fixes alignment for free — each
    // is laid out independently, so variable-width names can't shove the
    // numbers out of line the way they did in one combined string.
    let mut names: String<128> = String::new();
    let mut values: String<256> = String::new();

    let _ = writeln!(names, "TASK");
    // `format_percent!` and the raw tick/run counts are all variable-width
    // (1-3 vs. 4-6 digits, "5.0%" vs. "100.0%"...) — right-justify each to a
    // fixed column width so rows line up regardless of magnitude. `{:>N}`
    // pads any `Display` value (including the `heapless::String` that
    // `format_percent!` returns), so this works the same for numbers and
    // pre-formatted strings alike.
    let _ = writeln!(values, "{:>6} {:>6}  {:>5}", "TICKS", "%", "RUNS");
    for executor_stat in cpu_stats.executor_stats.iter() {
        let _ = writeln!(names, "CORE {}", executor_stat.core);
        let _ = writeln!(
            values,
            "{:>6} {:>6}",
            executor_stat.task_ticks,
            format_percent!(executor_stat.total_cpu_percent)
        );

        for task_stat in cpu_stats.task_stats.iter() {
            if task_stat.core != executor_stat.core {
                continue;
            }

            let _ = writeln!(names, "  {}", task_stat.name);
            let _ = writeln!(
                values,
                "{:>6} {:>6}  x{:<4}",
                task_stat.avg_runtime_ticks,
                format_percent!(task_stat.cpu_percent),
                task_stat.run_count
            );
        }
        let _ = writeln!(names, "  Idle");
        let _ = writeln!(values, "{:>6}", executor_stat.non_task_ticks);
        let _ = writeln!(names);
        let _ = writeln!(values);
    }

    // The live frame count is the only thing here that changes every single
    // frame — keep it alone in its own tiny region. Target-fps and
    // button-state only change on settings updates or input events (far
    // rarer), so they go in MAIN_MENU_STATUS instead; lumping them in with
    // the counter would force a region 3x the size to redraw 120x/sec for
    // content that's static almost all the time.
    let mut counter: String<32> = String::new();
    let _ = writeln!(counter, "Count: {}", data.counter);

    let mut status: String<64> = String::new();
    let _ = writeln!(status, "Target: {} FPS", data.target_fps);

    let left_state = match data.io_state.ui.left {
        ButtonAction::None => "left none",
        ButtonAction::Pressed => "left pressed",
        ButtonAction::Released => "left released",
        ButtonAction::Tapped => "left tapped",
        ButtonAction::DoubleTapped => "left double tapped",
        ButtonAction::Held => "left held",
        ButtonAction::HeldRepeating => "left held repeating",
    };
    let _ = writeln!(status, "{left_state}");

    ui.add(
        Label::new(MAIN_MENU_TITLE, "CPU USAGE")
            .with_font(TITLE_FONT)
            .with_align(HorizontalAlign::Center)
            .with_color(ACCENT_TITLE),
    );
    // Names/values/counter/status intentionally do NOT override color here —
    // they fall through to `supren_style`'s shared `text_color`, so the whole
    // stats table reads as one unified block rather than a different hue per
    // region (only the title gets the accent treatment, above).
    ui.add(PlainText::new(MAIN_MENU_NAMES, &names).with_font(BODY_FONT));
    ui.add(PlainText::new(MAIN_MENU_VALUES, &values).with_font(BODY_FONT));
    ui.add(PlainText::new(MAIN_MENU_COUNTER, &counter).with_font(BODY_FONT));
    ui.add(PlainText::new(MAIN_MENU_STATUS, &status).with_font(BODY_FONT));
}
