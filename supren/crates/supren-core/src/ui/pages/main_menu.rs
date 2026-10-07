/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `main_menu` — see `common`'s module doc for the
//! shared visual style.
//!
//! Displays CPU usage as separate per-core totals and aggregate per-task
//! breakdowns over the menu background
//! image, but omits the frame counter, target-FPS, and left-button-state
//! status lines (those are deferred to a later pass).

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use embedded_graphics::prelude::*;
use heapless::String;

use crate::cpu_stats::CpuStats;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{self, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y};

const DATA_TOP: i32 = 46;
const LINE_H: i32 = 12;

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `common::render_static_strip`'s doc comment for
/// the general pattern. Each data line is checked against the current
/// window before drawing — lines whose Y doesn't intersect the window
/// are skipped entirely (cheap integer check).
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn render_strip<D, const TASKS: usize, const CORES: usize>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    cpu_stats: &CpuStats<TASKS, CORES>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;

    common::blit_background_rows_windowed(display, window_y0, window_height);

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        common::draw_title_direct(display, glyph_cache, "CPU USAGE", window_y0, window_height);
    }

    let mut y = DATA_TOP;

    for executor_stat in cpu_stats.executor_stats.iter() {
        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<32> = String::new();
            line.put("CORE ")
                .put_u32(u32::from(executor_stat.core))
                .put("  ")
                .put_u32_width(executor_stat.task_ticks, 6)
                .put(" ")
                .put(&format_percent(executor_stat.total_cpu_percent));
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H;

        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<32> = String::new();
            line.put("  Sched ")
                .put(&format_percent(executor_stat.scheduler_overhead_percent))
                .put("  Idle ")
                .put_u32_width(executor_stat.non_task_ticks, 5);
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H;

        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<48> = String::new();
            line.put("  Migrate ")
                .put_u32_width(executor_stat.migrations_in, 5)
                .put(" Steal ")
                .put_u32_width(executor_stat.tasks_stolen, 5);
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H;
    }

    if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
        let mut line: String<32> = String::new();
        line.put("Audio U")
            .put_u32(cpu_stats.audio_underruns)
            .put(" D")
            .put_u32(cpu_stats.dma_delayed_stops);
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            common::FONT_SMALL_ID,
            &line,
            Point::new(LEFT_X, y),
            common::FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
    }
    y += LINE_H;

    if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
        let mut line: String<48> = String::new();
        line.put("ADC O")
            .put_u32(cpu_stats.adc_dma_overruns)
            .put(" S")
            .put_u32(cpu_stats.adc_stale_blocks)
            .put(" H")
            .put_u32(cpu_stats.adc_handoff_drops);
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            common::FONT_SMALL_ID,
            &line,
            Point::new(LEFT_X, y),
            common::FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
    }
    y += LINE_H;

    y += LINE_H;
    for task_stat in cpu_stats.task_stats.iter() {
        if y - LINE_H < window_y1 && y + LINE_H > window_y0 {
            let mut line: String<48> = String::new();
            line.put_left(task_stat.name, 10)
                .put(" ")
                .put_u32_width(task_stat.avg_runtime_ticks, 5)
                .put(" ")
                .put(&format_percent(task_stat.cpu_percent))
                .put(" x")
                .put_u32(task_stat.run_count)
                .put(" m")
                .put_u32(task_stat.missed_deadlines)
                .put(" g")
                .put_u32(task_stat.migrations);
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                common::FONT_SMALL_ID,
                &line,
                Point::new(LEFT_X, y),
                common::FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
        y += LINE_H;
    }
}

#[no_panic]
fn format_percent(value: f32) -> String<6> {
    let tenths = (value * 10.0) as i32;
    let whole = tenths / 10;
    let frac = (tenths % 10).unsigned_abs();
    let mut s: String<6> = String::new();
    s.put_i32(whole).put(".").put_u32(frac).put("%");
    s
}
