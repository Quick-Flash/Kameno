/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;

use crate::io::ButtonAction;
use crate::ui::display::{ACCENT_TITLE, BODY_FONT, DisplayData, TITLE_FONT, panel_bg_style};
use task_runtime::cpu_monitor::CpuStats;

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 24),
    (NAMES, 4, 33, 104, 240),
    (VALUES, 104, 33, 132, 240),
    (COUNTER, 4, 278, 232, 14),
    (STATUS, 4, 288, 232, 28),
);

// Specialized fast formatter for decimal percentages (e.g., "45.6%")
macro_rules! format_percent {
    ($value:expr) => {{
        let tenths = ($value * 10.0) as i32;
        let whole = tenths / 10;
        let frac = tenths % 10;
        let mut s: String<5> = String::new();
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
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "CPU USAGE")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    ui.lazy_draw(NAMES.id(), |ui| {
        ui.draw(&NAMES.rectangle().into_styled(panel_bg_style()))
            .ok();
        let mut names: String<128> = String::new();
        let _ = writeln!(names, "TASK");
        for executor_stat in cpu_stats.executor_stats.iter() {
            let _ = writeln!(names, "CORE {}", executor_stat.core);
            for task_stat in cpu_stats.task_stats.iter() {
                if task_stat.core != executor_stat.core {
                    continue;
                }
                let _ = writeln!(names, "  {}", task_stat.name);
            }
            let _ = writeln!(names, "  Idle");
            let _ = writeln!(names);
        }
        ui.add(
            PlainText::new(NAMES, &names)
                .with_font(BODY_FONT)
                .with_padding(4, 0),
        )
    });

    ui.lazy_draw(VALUES.id(), |ui| {
        ui.draw(&VALUES.rectangle().into_styled(panel_bg_style()))
            .ok();
        let mut values: String<256> = String::new();
        let _ = writeln!(values, "{:>6} {:>6}  {:>5}", "TICKS", "%", "RUNS");
        for executor_stat in cpu_stats.executor_stats.iter() {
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
                let _ = writeln!(
                    values,
                    "{:>6} {:>6}  x{:<4}",
                    task_stat.avg_runtime_ticks,
                    format_percent!(task_stat.cpu_percent),
                    task_stat.run_count
                );
            }
            let _ = writeln!(values, "{:>6}", executor_stat.non_task_ticks);
            let _ = writeln!(values);
        }
        ui.add(
            PlainText::new(VALUES, &values)
                .with_font(BODY_FONT)
                .with_padding(4, 0),
        )
    });

    // COUNTER changes every frame — always draw, never skip.
    ui.draw(&COUNTER.rectangle().into_styled(panel_bg_style()))
        .ok();
    let mut counter: String<32> = String::new();
    let _ = writeln!(counter, "Count: {}", data.counter);
    ui.add(
        PlainText::new(COUNTER, &counter)
            .with_font(BODY_FONT)
            .with_padding(4, 0),
    );

    ui.lazy_draw(STATUS.id(), |ui| {
        ui.draw(&STATUS.rectangle().into_styled(panel_bg_style()))
            .ok();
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
            PlainText::new(STATUS, &status)
                .with_font(BODY_FONT)
                .with_padding(4, 0),
        )
    });
}
