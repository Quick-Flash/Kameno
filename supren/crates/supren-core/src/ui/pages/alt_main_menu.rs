/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `main_menu` — see `alt_common`'s module doc for the
//! shared visual style.
//!
//! Displays the same CPU-usage statistics as the standard page (per-core
//! executor totals, per-task breakdowns) over the alt-menu background
//! image, but omits the frame counter, target-FPS, and left-button-state
//! status lines (those are deferred to a later pass).

use core::fmt::Write as _;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::text::Text;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use task_runtime::cpu_monitor::CpuStats;

use crate::ui::display::{DISPLAY_HEIGHT, RawPixelBytes};
use crate::ui::pages::alt_common::{self, FONT_SMALL, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y};

const DATA_TOP: i32 = 46;
const LINE_H: i32 = 12;

pub fn render<D, const TASKS: usize, const CORES: usize>(
    display: &mut D,
    cpu_stats: &CpuStats<TASKS, CORES>,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        let title_y0 = (TITLE_Y - TITLE_MARGIN).max(0);
        let data_bottom = data_end_y(cpu_stats);
        (title_y0, data_bottom.min(DISPLAY_HEIGHT))
    };

    alt_common::blit_background_rows(display, y0, y1);
    alt_common::draw_title(display, "CPU USAGE");

    let style = MultiMonoTextStyle::new(FONT_SMALL, TEXT_COLOR);
    let mut y = DATA_TOP;

    for executor_stat in cpu_stats.executor_stats.iter() {
        // Core header: "CORE 0   12345 45.6%"
        let mut line: String<48> = String::new();
        let _ = write!(
            line,
            "CORE {}  {:>6} {}",
            executor_stat.core,
            executor_stat.task_ticks,
            format_percent(executor_stat.total_cpu_percent),
        );
        Text::new(&line, Point::new(LEFT_X, y), style)
            .draw(display)
            .ok();
        y += LINE_H;

        // Per-task rows: "  name   12345 12.3% x1234"
        for task_stat in cpu_stats.task_stats.iter() {
            if task_stat.core != executor_stat.core {
                continue;
            }
            let mut line: String<48> = String::new();
            let _ = write!(
                line,
                "  {:<8} {:>5} {} x{}",
                task_stat.name,
                task_stat.avg_runtime_ticks,
                format_percent(task_stat.cpu_percent),
                task_stat.run_count,
            );
            Text::new(&line, Point::new(LEFT_X, y), style)
                .draw(display)
                .ok();
            y += LINE_H;
        }

        // Idle ticks
        let mut line: String<24> = String::new();
        let _ = write!(line, "  Idle   {:>5}", executor_stat.non_task_ticks);
        Text::new(&line, Point::new(LEFT_X, y), style)
            .draw(display)
            .ok();
        y += LINE_H * 2;
    }

    (y0, y1)
}

/// Pre-compute the pixel row just past the last data line, so the
/// render function can blit only the occupied band.
fn data_end_y<const TASKS: usize, const CORES: usize>(
    cpu_stats: &CpuStats<TASKS, CORES>,
) -> i32 {
    let mut y = DATA_TOP;
    for executor_stat in cpu_stats.executor_stats.iter() {
        y += LINE_H; // core header
        for task_stat in cpu_stats.task_stats.iter() {
            if task_stat.core == executor_stat.core {
                y += LINE_H;
            }
        }
        y += LINE_H * 2; // idle + gap
    }
    // Extend a small margin past the last text baseline for descenders.
    y + LINE_H / 2
}

fn format_percent(value: f32) -> String<6> {
    let tenths = (value * 10.0) as i32;
    let whole = tenths / 10;
    let frac = (tenths % 10).unsigned_abs();
    let mut s: String<6> = String::new();
    let _ = write!(s, "{}.{}%", whole, frac);
    s
}
