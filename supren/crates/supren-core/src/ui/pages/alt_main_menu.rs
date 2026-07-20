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

use embedded_graphics::prelude::*;
use heapless::String;
use task_runtime::cpu_monitor::CpuStats;

use crate::ui::command_pipeline::render_via_commands;
use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::pages::alt_common::{self, FONT_SMALL, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y};

const DATA_TOP: i32 = 46;
const LINE_H: i32 = 12;

/// Rendering overhaul Phase 3: every line on this page (title + one
/// header/task/idle line at a time) is flushed through its own
/// `render_via_commands` call rather than one call batching the whole
/// page — see `alt_common::render_list`'s doc comment for why (a batched
/// page-worth of text landed ~52KB in an earlier measurement of a much
/// shorter page; per-line calls bound the transient cost to the single
/// longest line instead). Sized against the real measured longest line
/// (a task row, the widest single format string here) — see
/// `main_menu_command_pipeline_tests`.
const MAIN_MENU_MAX_COMMANDS: usize = 440;

#[allow(clippy::too_many_arguments)]
pub fn render<D, const TASKS: usize, const CORES: usize>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    cpu_stats: &CpuStats<TASKS, CORES>,
    force_full: bool,
) -> (i32, i32)
where
    D: RawPixelBytes,
{
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        let title_y0 = (TITLE_Y - TITLE_MARGIN).max(0);
        let data_bottom = data_end_y(cpu_stats);
        (title_y0, data_bottom.min(DISPLAY_HEIGHT))
    };

    alt_common::blit_background_rows(display, y0, y1);
    render_via_commands::<_, MAIN_MENU_MAX_COMMANDS>(
        display,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| alt_common::draw_title_cached(sink, glyph_cache, "CPU USAGE"),
    );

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
        render_via_commands::<_, MAIN_MENU_MAX_COMMANDS>(
            display,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                supren_render::draw_str_cached(
                    sink,
                    glyph_cache,
                    FONT_SMALL,
                    alt_common::FONT_SMALL_ID,
                    &line,
                    Point::new(LEFT_X, y),
                    alt_common::FONT_SMALL_CHAR_W,
                    TEXT_COLOR,
                );
            },
        );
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
            render_via_commands::<_, MAIN_MENU_MAX_COMMANDS>(
                display,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    supren_render::draw_str_cached(
                        sink,
                        glyph_cache,
                        FONT_SMALL,
                        alt_common::FONT_SMALL_ID,
                        &line,
                        Point::new(LEFT_X, y),
                        alt_common::FONT_SMALL_CHAR_W,
                        TEXT_COLOR,
                    );
                },
            );
            y += LINE_H;
        }

        // Idle ticks
        let mut line: String<24> = String::new();
        let _ = write!(line, "  Idle   {:>5}", executor_stat.non_task_ticks);
        render_via_commands::<_, MAIN_MENU_MAX_COMMANDS>(
            display,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                supren_render::draw_str_cached(
                    sink,
                    glyph_cache,
                    FONT_SMALL,
                    alt_common::FONT_SMALL_ID,
                    &line,
                    Point::new(LEFT_X, y),
                    alt_common::FONT_SMALL_CHAR_W,
                    TEXT_COLOR,
                );
            },
        );
        y += LINE_H * 2;
    }

    (y0, y1)
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `alt_common::render_static_strip`'s doc comment for
/// the general pattern. Each data line is checked against the current
/// window before drawing — lines whose Y doesn't intersect the window
/// are skipped entirely (cheap integer check).
#[allow(clippy::too_many_arguments)]
pub fn render_strip<D, const TASKS: usize, const CORES: usize>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    cpu_stats: &CpuStats<TASKS, CORES>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;

    alt_common::blit_background_rows_windowed(display, window_y0, window_height);

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        alt_common::draw_title_direct(display, glyph_cache, "CPU USAGE", window_y0, window_height);
    }

    let mut y = DATA_TOP;

    for executor_stat in cpu_stats.executor_stats.iter() {
        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<48> = String::new();
            let _ = write!(
                line,
                "CORE {}  {:>6} {}",
                executor_stat.core,
                executor_stat.task_ticks,
                format_percent(executor_stat.total_cpu_percent),
            );
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                FONT_SMALL,
                alt_common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                alt_common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H;

        for task_stat in cpu_stats.task_stats.iter() {
            if task_stat.core != executor_stat.core {
                continue;
            }
            if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
                let mut line: String<48> = String::new();
                let _ = write!(
                    line,
                    "  {:<8} {:>5} {} x{}",
                    task_stat.name,
                    task_stat.avg_runtime_ticks,
                    format_percent(task_stat.cpu_percent),
                    task_stat.run_count,
                );
                supren_render::draw_str_cached_direct(
                    display,
                    window_y0,
                    window_height,
                    glyph_cache,
                    FONT_SMALL,
                    alt_common::FONT_SMALL_ID,
                    &line,
                    Point::new(LEFT_X, y),
                    alt_common::FONT_SMALL_CHAR_W,
                    TEXT_COLOR,
                );
            }
            y += LINE_H;
        }

        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<24> = String::new();
            let _ = write!(line, "  Idle   {:>5}", executor_stat.non_task_ticks);
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                FONT_SMALL,
                alt_common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                alt_common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H * 2;
    }
}

/// Pre-compute the pixel row just past the last data line, so the
/// render function can blit only the occupied band.
fn data_end_y<const TASKS: usize, const CORES: usize>(cpu_stats: &CpuStats<TASKS, CORES>) -> i32 {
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

#[cfg(test)]
mod main_menu_command_pipeline_tests {
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::text::Text;
    use lcd_async::raw_framebuf::RawFrameBuf;
    use multi_mono_font::MultiMonoTextStyle;
    use task_runtime::cpu_monitor::{CpuStats, ExecutorTotalStats, TaskCpuStats};

    use super::*;
    use crate::ui::command_pipeline::command_count_for;
    use crate::ui::display::DISPLAY_HEIGHT as FB_H;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

    fn synthetic_stats() -> CpuStats<8, 2> {
        let mut stats: CpuStats<8, 2> = CpuStats::new();
        stats.executor_stats[0] = ExecutorTotalStats {
            core: 0,
            total_cpu_percent: 45.6,
            task_ticks: 123456,
            non_task_ticks: 54321,
        };
        stats.executor_stats[1] = ExecutorTotalStats {
            core: 1,
            total_cpu_percent: 12.3,
            task_ticks: 111,
            non_task_ticks: 222,
        };
        for (i, name) in [
            "usb_serial",
            "mcp23017",
            "neopixel",
            "dfplayer",
            "telemetry",
        ]
        .iter()
        .enumerate()
        {
            stats.task_stats[i] = TaskCpuStats {
                core: 0,
                name,
                cpu_percent: 99.9,
                run_count: 123456,
                avg_runtime_ticks: 12345,
                max_runtime_ticks: 0,
                min_runtime_ticks: 0,
            };
        }
        stats
    }

    /// Every line on this page is now its own `render_via_commands` call
    /// (see `MAIN_MENU_MAX_COMMANDS`'s doc comment) — so the bound to
    /// verify is the single longest line, not the page total. The
    /// per-task row (name + ticks + percent + run count) is the widest
    /// format string here.
    #[test]
    fn main_menu_longest_line_command_count_is_known_and_bounded() {
        const PROBE_CAPACITY: usize = 2048;
        let style = MultiMonoTextStyle::new(FONT_SMALL, TEXT_COLOR);
        let mut line: String<48> = String::new();
        let _ = write!(
            line,
            "  {:<8} {:>5} {} x{}",
            "usb_serial", 12345, "99.9%", 123456
        );
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::new(&line, Point::new(LEFT_X, 100), style)
                .draw(sink)
                .ok();
        });
        assert!(
            count <= MAIN_MENU_MAX_COMMANDS,
            "longest CPU-usage line produced {count} commands — re-measure and update \
             MAIN_MENU_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0, "must have drawn something");
    }

    #[test]
    fn render_matches_direct_draw_pixel_for_pixel() {
        let stats = synthetic_stats();

        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            alt_common::blit_background_rows(&mut fbuf, 0, FB_H);
            alt_common::draw_title(&mut fbuf, "CPU USAGE");
            let style = MultiMonoTextStyle::new(FONT_SMALL, TEXT_COLOR);
            let mut y = DATA_TOP;
            for executor_stat in stats.executor_stats.iter() {
                let mut line: String<48> = String::new();
                let _ = write!(
                    line,
                    "CORE {}  {:>6} {}",
                    executor_stat.core,
                    executor_stat.task_ticks,
                    format_percent(executor_stat.total_cpu_percent),
                );
                Text::new(&line, Point::new(LEFT_X, y), style)
                    .draw(&mut fbuf)
                    .ok();
                y += LINE_H;
                for task_stat in stats.task_stats.iter() {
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
                        .draw(&mut fbuf)
                        .ok();
                    y += LINE_H;
                }
                let mut line: String<24> = String::new();
                let _ = write!(line, "  Idle   {:>5}", executor_stat.non_task_ticks);
                Text::new(&line, Point::new(LEFT_X, y), style)
                    .draw(&mut fbuf)
                    .ok();
                y += LINE_H * 2;
            }
        }

        let mut command_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut command_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            let mut glyph_cache = alt_common::AltGlyphCache::new();
            render(&mut fbuf, &mut glyph_cache, &stats, true);
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "command-pipeline main-menu render must match the direct-draw path exactly"
        );
    }
}
