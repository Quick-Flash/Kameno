/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;
use embedded_graphics::image::GetPixel;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::{
    image::ImageRaw,
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};

use crate::io::RadioIOState;
use crate::ui::calibration::{CalibrationStep, CalibrationWizard};

use task_runtime::cpu_monitor::CpuStats;

pub const DISPLAY_WIDTH: i32 = 240;
pub const DISPLAY_HEIGHT: i32 = 320;

const TITLE_FONT: UiFont<'static> = &[&FONT_10X20];
const BODY_FONT: UiFont<'static> = &[&FONT_6X10];

/// Supren's color theme — "Tokyo Night" (the `bg_dark`/Storm variant): a
/// near-black navy background, muted slate-blue chrome (borders), and a
/// single soft-lavender foreground for *all* body text. Unlike a per-region
/// rainbow, real Tokyo Night spends almost the whole screen on `bg`/`fg`/
/// `comment` and reserves its blues/greens/yellows for syntax highlights —
/// so here too, every region shares the same text color, and the palette's
/// blue is reserved solely for headers (`ACCENT_TITLE`) to mark them as
/// distinct without turning the screen into a grab-bag of hues. Color choice
/// is free at render time (only pixel/region count affects cost), so this
/// doesn't trade away any of the cost work above.
pub fn supren_style() -> Style<Rgb565> {
    Style {
        background_color: TOKYO_BG,
        border_color: TOKYO_COMMENT,
        text_color: TOKYO_FG,
        border_width: 1,
        default_font: BODY_FONT,
        default_padding: Size::new(2, 2),
        corner_radius: 6,
    }
}

/// Color for the full-frame canvas clear (`back_fbuf.clear(...)`) —
/// deliberately distinct from (and, for Tokyo Night, darker than)
/// `supren_style().background_color`. Widgets clear their own regions to the
/// style's background, so a matching canvas color would make every region
/// blend into one undifferentiated field; a darker canvas instead lets each
/// widget panel stand out against the backdrop. Paired with `supren_style()`
/// so a future theme picker swaps both together.
pub fn supren_canvas_color() -> Rgb565 {
    TOKYO_BG_CANVAS
}

// Tokyo Night `bg_dark` palette (https://github.com/enkia/tokyo-night-vscode-theme).
// Deliberately small: one background, one foreground, one muted "chrome"
// color for borders/de-emphasis, and a single accent reserved for headers —
// matching how the real theme actually distributes color (mostly bg/fg, with
// brighter hues used sparingly) rather than coloring every region distinctly.
const TOKYO_BG: Rgb565 = rgb565!(0x16161E); // bg_dark — near-black navy
const TOKYO_FG: Rgb565 = rgb565!(0xC0CAF5); // foreground — soft lavender-blue
const TOKYO_COMMENT: Rgb565 = rgb565!(0x565F89); // comment — muted slate-blue chrome
const TOKYO_BLUE: Rgb565 = rgb565!(0x7AA2F7); // sole accent — headers only

// Darker than `TOKYO_BG` on purpose: this is the *canvas* color (the
// full-frame clear), while `TOKYO_BG` is the color each widget clears its
// own region to. Keeping them distinct makes widget panels read as panels —
// separated from, and sitting on top of, the surrounding canvas — instead of
// blending into one undifferentiated field.
const TOKYO_BG_CANVAS: Rgb565 = rgb565!(0x04050A); // near-black — global canvas backdrop

// All body text (names/values/counter/status) shares `supren_style`'s
// `text_color` — no per-region override — so the stats table reads as one
// unified block. Only headers get the accent, marking them as structurally
// different (a title) rather than just "a different color for variety".
const ACCENT_TITLE: Rgb565 = TOKYO_BLUE;

// matrix-gui regions for every widget-rendered page. Coordinates are sized
// for the 240x320 panel (DISPLAY_WIDTH x DISPLAY_HEIGHT); MENU_OVERLAY mirrors
// the geometry the menu overlay used to compute by hand (10px padding, 30px
// top offset, 5 items at 16px each plus a 20px header).
matrix_gui::free_form_region!(
    RegionId,
    (MAIN_MENU_TITLE, 0, 4, 240, 24),
    // Stats table split three ways by how often each part actually changes:
    // task/core *names* are compile-time-fixed (drawn once, never redrawn —
    // same as the static "Settings"/"About" labels); their numeric *values*
    // only change when fresh `CpuStats` arrive (~1 Hz, the cpu_monitor's
    // report interval); the frame *counter* changes every frame. Putting
    // names and values in side-by-side columns also fixes alignment for
    // free — each column is laid out independently, so variable-width names
    // can no longer push the numbers out of line.
    (MAIN_MENU_NAMES, 4, 30, 104, 246),
    (MAIN_MENU_VALUES, 104, 30, 132, 246),
    // Counter/status get the same frequency-split treatment as names/values:
    // the live frame count changes every frame and stays in its own tiny
    // region, while target-fps and button-state (which only change on input
    // or settings updates) live in MAIN_MENU_STATUS so they don't drag a
    // bigger redraw along for the ride each frame.
    (MAIN_MENU_COUNTER, 4, 276, 232, 14),
    (MAIN_MENU_STATUS, 4, 286, 232, 34),
    (CALIBRATION_TITLE, 0, 4, 240, 24),
    (CALIBRATION_BODY, 4, 40, 232, 270),
    (SETTINGS_BODY, 0, 0, 240, 320),
    (ABOUT_BODY, 0, 0, 240, 320),
    (MENU_OVERLAY, 10, 30, 220, 100),
);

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

/// A custom drawable that draws a 1-bit `ImageRaw<BinaryColor>` source asset
/// onto an `Rgb565` target, painting `On` pixels in `color` and skipping `Off`
/// pixels (so the target shows through — i.e. "transparent").
///
/// Lets the existing 1-bit `.raw` assets keep working as placeholders on the
/// new color display until they're replaced with native `Rgb565` artwork.
pub struct TransparentImage<'a> {
    raw: &'a ImageRaw<'a, BinaryColor>,
    pos: Point,
    color: Rgb565,
}

impl<'a> TransparentImage<'a> {
    pub fn new(raw: &'a ImageRaw<BinaryColor>, pos: Point, color: Rgb565) -> Self {
        Self { raw, pos, color }
    }
}

impl<'a> Drawable for TransparentImage<'a> {
    type Color = Rgb565;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let size = self.raw.size();

        for y in 0..size.height as i32 {
            for x in 0..size.width as i32 {
                let p = Point::new(x, y);

                if self.raw.pixel(p) == Some(BinaryColor::On) {
                    Pixel(p + self.pos, self.color).draw(target)?;
                }
            }
        }

        Ok(())
    }
}

/// Display update message
#[derive(Clone, Copy)]
pub struct DisplayData<const N2: usize, const N3: usize> {
    pub counter: u32,
    pub target_fps: u16,
    pub target_frame_us: u64,
    pub io_state: RadioIOState<N2, N3>,
}

pub fn render_startup<D>(
    display: &mut D,
    current_instant_us: u64,
    startup_instant_us: u64,
    animation_time_ms: u16,
) where
    D: DrawTarget<Color = Rgb565>,
{
    const SUPREN_WIDTH: u32 = 94;
    const SUPREN_HEIGHT: u32 = 86;
    const START_Y: i32 = 164;
    const END_Y: i32 = -98;
    const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT as i32) / 2;

    let animation_us = animation_time_ms as u32 * 1000;
    let elapsed_us = current_instant_us.saturating_sub(startup_instant_us) as u32;
    let animation_time_us = elapsed_us.min(animation_us);

    let total_movement = START_Y - END_Y;
    let movement = (total_movement * animation_time_us as i32) / animation_us as i32;
    let current_y = START_Y - movement;

    if current_y <= SUPREN_Y - 10 {
        let raw_supren: ImageRaw<BinaryColor> = ImageRaw::new(
            include_bytes!("../../../../../assets/Supren-v2.raw"),
            SUPREN_WIDTH,
        );

        let supren = TransparentImage::new(
            &raw_supren,
            Point::new((DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2, SUPREN_Y),
            TOKYO_FG,
        );
        supren.draw(display).ok();
    }

    const QUETZAL_WIDTH: u32 = 124;
    const QUETZAL_HEIGHT: u32 = 98;

    Rectangle::new(
        Point::new(0, current_y),
        Size::new(DISPLAY_WIDTH as u32, QUETZAL_HEIGHT - 33),
    )
    .into_styled(PrimitiveStyle::with_fill(supren_canvas_color()))
    .draw(display)
    .ok();

    let raw_quetzal: ImageRaw<BinaryColor> = ImageRaw::new(
        include_bytes!("../../../../../assets/quetzalcoatlus-v2.raw"),
        QUETZAL_WIDTH,
    );

    let quetzal = TransparentImage::new(
        &raw_quetzal,
        Point::new((DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2, current_y),
        TOKYO_FG,
    );
    quetzal.draw(display).ok();
}

pub fn render_main_menu<
    D,
    const TASKS: usize,
    const CORES: usize,
    const N2: usize,
    const N3: usize,
>(
    ui: &mut Ui<'_, D, Rgb565>,
    data: &DisplayData<N2, N3>,
    cpu_stats: &CpuStats<TASKS, CORES>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    use crate::io::ButtonAction;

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

pub fn render_calibration<D>(ui: &mut Ui<'_, D, Rgb565>, wizard: Option<&CalibrationWizard>)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.add(
        Label::new(CALIBRATION_TITLE, "CALIBRATE")
            .with_font(TITLE_FONT)
            .with_align(HorizontalAlign::Center)
            .with_color(ACCENT_TITLE),
    );

    let Some(w) = wizard else {
        return;
    };

    let mut body: String<256> = String::new();

    if w.settling {
        let _ = writeln!(body, "DON'T PRESS");
        let _ = writeln!(body, "ANYTHING");
        let _ = writeln!(body);
        let _ = writeln!(body, "Learning");
        let _ = writeln!(body, "resting state");
    } else {
        let _ = writeln!(
            body,
            "Step {} / {}",
            w.step.index() + 1,
            CalibrationStep::TOTAL
        );
        let _ = writeln!(body);

        let (action, name) = w.step.prompt();
        let _ = writeln!(body, "{action}");
        let _ = writeln!(body, "{name}");
    }

    ui.add(
        PlainText::new(CALIBRATION_BODY, &body)
            .with_font(BODY_FONT)
            .with_align(HorizontalAlign::Center),
    );
}

pub fn render_settings<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.add(
        Label::new(SETTINGS_BODY, "Settings")
            .with_font(TITLE_FONT)
            .with_align(HorizontalAlign::Center)
            .with_color(ACCENT_TITLE),
    );
}

pub fn render_about<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.add(
        Label::new(ABOUT_BODY, "About")
            .with_font(TITLE_FONT)
            .with_align(HorizontalAlign::Center)
            .with_color(ACCENT_TITLE),
    );
}
