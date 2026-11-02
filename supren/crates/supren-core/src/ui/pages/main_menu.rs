/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! CPU usage page: a card per core (total load, scheduler share, load
//! meter), a card of executor and audio/ADC counters, and the per-task
//! breakdown. Built from the shared `widgets`.

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;

use super::widgets::{self, Font, Window};
use crate::cpu_stats::CpuStats;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::theme::theme;

const CORE_CARD_Y: i32 = 36;
const CORE_CARD_H: i32 = 58;
const STATS_CARD_Y: i32 = 100;
const TASKS_CARD_Y: i32 = 140;
/// One `FONT_SMALL` line plus a 1px gap.
const LINE_H: i32 = common::FONT_SMALL_H + 1;

/// Strip entry point: draws whatever of the page falls inside the window
/// `[window_y0, window_y0 + window_height)`.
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
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::header(display, glyph_cache, win, "CPU usage");

    // One card per core, side by side across the 222px content width.
    let gap = 2;
    let card_w = (222 - gap * (CORES as i32 - 1)) / (CORES as i32).max(1);
    for (i, core) in cpu_stats.executor_stats.iter().enumerate() {
        let x = 9 + i as i32 * (card_w + gap);
        widgets::card(display, win, x, CORE_CARD_Y, card_w, CORE_CARD_H);
        let pct = (core.total_cpu_percent + 0.5).max(0.0) as u32;
        let load = widgets::load_color(pct);

        let mut label: String<8> = String::new();
        label.put("Core ").put_u32(u32::from(core.core));
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            x + 7,
            41,
            &label,
            t.muted,
        );
        let mut sched: String<12> = String::new();
        sched
            .put("s ")
            .put(&format_percent(core.scheduler_overhead_percent));
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            x + card_w - 7,
            41,
            &sched,
            t.muted,
        );

        let mut value: String<8> = String::new();
        value.put_u32(pct).put("%");
        let value_color = if pct < 75 { t.text } else { load };
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Big,
            x + 7,
            53,
            &value,
            value_color,
        );
        widgets::meter(display, win, x + 7, 80, card_w - 14, 5, pct, load);
    }

    // Executor and audio/ADC counters.
    widgets::card(display, win, 9, STATS_CARD_Y, 222, 2 * LINE_H + 8);
    let mut migrate: String<40> = String::new();
    migrate.put("Migrate");
    for core in cpu_stats.executor_stats.iter() {
        migrate.put(" ").put_u32(core.migrations_in);
    }
    migrate.put("  Steal");
    for core in cpu_stats.executor_stats.iter() {
        migrate.put(" ").put_u32(core.tasks_stolen);
    }
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        16,
        STATS_CARD_Y + 4,
        &migrate,
        t.text,
    );
    let mut io: String<48> = String::new();
    io.put("Audio U")
        .put_u32(cpu_stats.audio_underruns)
        .put(" D")
        .put_u32(cpu_stats.dma_delayed_stops)
        .put("  ADC O")
        .put_u32(cpu_stats.adc_dma_overruns)
        .put(" S")
        .put_u32(cpu_stats.adc_stale_blocks)
        .put(" H")
        .put_u32(cpu_stats.adc_handoff_drops);
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        16,
        STATS_CARD_Y + 4 + LINE_H,
        &io,
        t.text,
    );

    // Per-task breakdown.
    widgets::card(
        display,
        win,
        9,
        TASKS_CARD_Y,
        222,
        TASKS as i32 * LINE_H + 8,
    );
    for (i, task) in cpu_stats.task_stats.iter().enumerate() {
        let top = TASKS_CARD_Y + 4 + i as i32 * LINE_H;
        if top >= window_y0 + window_height || top + LINE_H <= window_y0 {
            continue;
        }
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            16,
            top,
            task.name,
            t.muted,
        );
        let mut line: String<40> = String::new();
        line.put_u32(task.avg_runtime_ticks)
            .put(" ")
            .put(&format_percent(task.cpu_percent))
            .put(" x")
            .put_u32(task.run_count)
            .put(" m")
            .put_u32(task.missed_deadlines)
            .put(" g")
            .put_u32(task.migrations);
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            224,
            top,
            &line,
            t.text,
        );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu_stats::{ExecutorTotalStats, TaskCpuStats};

    /// Renders the page strip by strip, like the display task, into
    /// `$SUPREN_UI_DUMP/cpu-<theme>.ppm` for eyeballing against the mockups:
    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_cpu_page -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_cpu_page() {
        let mut stats = CpuStats::<12, 2>::new();
        for (i, core) in stats.executor_stats.iter_mut().enumerate() {
            *core = ExecutorTotalStats {
                core: i as u8,
                total_cpu_percent: [42.4, 81.0][i],
                scheduler_overhead_percent: [2.1, 3.4][i],
                migrations_in: [12, 3][i],
                tasks_stolen: [0, 1][i],
                ..ExecutorTotalStats::new()
            };
        }
        let names = [
            "display",
            "adc",
            "crsf",
            "audio",
            "storage",
            "usb",
            "input",
            "telemetry",
            "neopixel",
            "mcp23017",
            "battery",
            "games",
        ];
        for (i, task) in stats.task_stats.iter_mut().enumerate() {
            *task = TaskCpuStats {
                name: names[i],
                cpu_percent: 1.5 * i as f32,
                run_count: 100 * i as u32,
                avg_runtime_ticks: 37 * i as u32,
                ..TaskCpuStats::new()
            };
        }
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        super::super::widgets::dump_page("cpu", |strip, y0| {
            render_strip(strip, &mut cache, &stats, y0, 32);
        });
    }
}
